//! The work after a stopped call, on one worker thread, in three steps: transcribe, summarize,
//! index. Each spooled channel is cut at its pauses by the chunker and each chunk goes to the
//! speech provider. Decoded text stays hidden until the whole run is published, and a resume
//! point is saved with every chunk, so a quit or a crash costs at most the chunk being decoded.
//! The meeting turns `ready` only once every step is over, and each step is announced.

use crate::echo_lines::echoed_lines;
use crate::error::DaemonWarning;
use crate::event_loop::{EventHub, Warnings};
use crate::index_job::IndexJob;
use crate::llm::ProfileStt;
use crate::models::ModelService;
use crate::orchestrator::Status;
use crate::spool::{Spool, SpoolReader};
use crate::summary_job::SummaryJob;
use followgrid_audio::EchoMask;
use followgrid_domain::{
    AudioSource, Chunker, DomainError, LlmProvider, Meeting, MeetingId, MeetingStatus,
    SpeechEngine, SttProvider, SttRequest, SummaryFailure, SummaryState, TranscriptState,
};
use followgrid_protocol::{Event, PreparationDto, PreparationStageDto, Warning};
use followgrid_store::{Gc, StoreHandle};
use std::io;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Spool samples per millisecond (16 kHz).
const SAMPLES_PER_MS: u64 = 16;
/// How often a paused run checks whether it may go on.
const RECORDING_POLL: Duration = Duration::from_millis(100);
/// The least time between two progress announcements of a transcription.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

/// The speech provider of the engine the user chose: the installed local model, or the cloud
/// endpoint with a speech model. Read when a call starts and again when its transcription runs.
pub(crate) struct SpeechProviders {
    pub(crate) store: StoreHandle,
    pub(crate) models: Arc<ModelService>,
    pub(crate) byok: Arc<ProfileStt>,
}

impl SpeechProviders {
    fn engine(&self) -> SpeechEngine {
        // A setting that cannot be read transcribes nothing rather than guess.
        self.store
            .ai_settings()
            .map_or(SpeechEngine::Off, |s| s.speech)
    }

    /// Whether a provider is in force, without loading the local model.
    pub(crate) fn available(&self) -> bool {
        match self.engine() {
            SpeechEngine::Local => self.models.stt_installed(),
            SpeechEngine::Cloud => self.byok.available(),
            SpeechEngine::Off => false,
        }
    }

    /// What a transcript made now is credited to: `local`, or `cloud:` and the endpoint's host.
    fn engine_label(&self) -> Option<String> {
        match self.engine() {
            SpeechEngine::Local => Some("local".to_owned()),
            SpeechEngine::Cloud => {
                let url = self.store.ai_settings().ok()?.stt_base_url?;
                endpoint_host(&url).map(|host| format!("cloud:{host}"))
            }
            SpeechEngine::Off => None,
        }
    }

    pub(crate) fn current(&self) -> Option<Arc<dyn SttProvider>> {
        match self.engine() {
            SpeechEngine::Local => self.models.stt(),
            SpeechEngine::Cloud => self
                .byok
                .available()
                .then(|| Arc::clone(&self.byok) as Arc<dyn SttProvider>),
            SpeechEngine::Off => None,
        }
    }
}

/// The host of an endpoint URL: no scheme, credentials, path, query or fragment.
fn endpoint_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    (!host.is_empty()).then_some(host)
}

/// Where the run being decoded stands, in samples of the spooled 16 kHz audio over every channel.
struct Run {
    id: MeetingId,
    stage: PreparationStageDto,
    total: u64,
    done: u64,
    /// `done` when this run began: audio decoded by an earlier launch says nothing about speed.
    base: u64,
    started: Instant,
    /// Time spent waiting for a recording to end, which is not decoding speed.
    waited: Duration,
}

/// Progress of the run in flight, read by the orchestrator and written by the worker. In memory
/// only: a resumed run measures its own speed from scratch.
#[derive(Default)]
pub(crate) struct Progress(Mutex<Option<Run>>);

impl Progress {
    fn with<T>(&self, f: impl FnOnce(&mut Option<Run>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn begin(&self, id: &MeetingId, total: u64, done: u64) {
        let run = Run {
            id: id.clone(),
            stage: PreparationStageDto::Transcribing,
            total,
            done,
            base: done,
            started: Instant::now(),
            waited: Duration::ZERO,
        };
        self.with(|slot| *slot = Some(run));
    }

    fn advance(&self, samples: u64) {
        self.with(|slot| {
            if let Some(run) = slot {
                run.done = (run.done + samples).min(run.total);
            }
        });
    }

    fn wait(&self, spent: Duration) {
        self.with(|slot| {
            if let Some(run) = slot {
                run.waited += spent;
            }
        });
    }

    /// Moves the run of `id` to a later step; one with nothing to decode starts there.
    fn enter(&self, id: &MeetingId, stage: PreparationStageDto) {
        self.with(|slot| match slot {
            Some(run) if run.id == *id => run.stage = stage,
            _ => {
                *slot = Some(Run {
                    id: id.clone(),
                    stage,
                    total: 0,
                    done: 0,
                    base: 0,
                    started: Instant::now(),
                    waited: Duration::ZERO,
                });
            }
        });
    }

    fn end(&self) {
        self.with(|slot| *slot = None);
    }

    /// The progress of `id` when it is the run in flight.
    pub(crate) fn of(&self, id: &MeetingId) -> Option<PreparationDto> {
        self.with(|slot| {
            slot.as_ref()
                .filter(|run| run.id == *id)
                .map(|run| run.report(Instant::now()))
        })
    }
}

impl Run {
    fn report(&self, now: Instant) -> PreparationDto {
        let ms = |samples: u64| i64::try_from(samples / SAMPLES_PER_MS).unwrap_or(i64::MAX);
        let decoded = self.done.saturating_sub(self.base);
        let working = now
            .saturating_duration_since(self.started)
            .saturating_sub(self.waited)
            .as_secs_f64();
        // No estimate until a chunk of this run is decoded: before that there is no speed.
        let transcribing = self.stage == PreparationStageDto::Transcribing;
        let eta_ms = (transcribing && decoded > 0 && working > 0.0).then(|| {
            let left = self.total.saturating_sub(self.done) as f64;
            (left / (decoded as f64 / working) * 1_000.0).round() as i64
        });
        PreparationDto {
            stage: self.stage,
            done_ms: ms(self.done),
            total_ms: ms(self.total),
            eta_ms,
        }
    }
}

/// How a run ended without failing.
enum Outcome {
    Done,
    /// The daemon is shutting down; the state is saved and the next launch resumes.
    Interrupted,
}

pub(crate) struct Worker {
    pub(crate) store: StoreHandle,
    pub(crate) gc: Gc,
    pub(crate) spool: Arc<Spool>,
    pub(crate) chunker: Arc<dyn Chunker>,
    pub(crate) providers: Arc<SpeechProviders>,
    pub(crate) models: Arc<ModelService>,
    pub(crate) llm: Arc<dyn LlmProvider>,
    pub(crate) hub: EventHub,
    pub(crate) warnings: Warnings,
    pub(crate) status: Arc<Status>,
    pub(crate) progress: Arc<Progress>,
}

/// Handle on the worker thread. Calls queue in order; stopping it leaves the call being decoded,
/// and every call still queued, `preparing` with their state saved.
pub(crate) struct Preparation {
    jobs: Option<Sender<MeetingId>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Preparation {
    pub(crate) fn start(worker: Worker) -> io::Result<Self> {
        let (jobs, queue) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("followgrid-postcall".into())
            .spawn(move || worker.run_queue(&queue, &flag))?;
        Ok(Self {
            jobs: Some(jobs),
            stop,
            thread: Some(thread),
        })
    }

    /// `false` when the worker is gone.
    pub(crate) fn enqueue(&self, id: MeetingId) -> bool {
        self.jobs.as_ref().is_some_and(|jobs| jobs.send(id).is_ok())
    }

    /// Stops after the chunk being decoded and waits for the thread.
    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Worker {
    fn run_queue(&self, queue: &Receiver<MeetingId>, stop: &AtomicBool) {
        while let Ok(id) = queue.recv() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            self.run(&id, stop);
        }
    }

    /// Transcribes, summarizes and indexes one meeting, then ends it `ready`, unless the daemon
    /// is stopping: the next launch resumes from the step it was at.
    fn run(&self, id: &MeetingId, stop: &AtomicBool) {
        let Ok(Some(meeting)) = self.store.get_meeting(id) else {
            return;
        };
        if meeting.status != MeetingStatus::Preparing {
            return;
        }
        let mut transcript = meeting.transcript_state;
        if transcript == TranscriptState::Pending {
            transcript = match self.transcribe(id, stop) {
                Ok(Outcome::Interrupted) => {
                    self.progress.end();
                    return;
                }
                Ok(Outcome::Done) => match self.store.publish_transcript(id, self.echoes(id)) {
                    Ok(_) => {
                        if let Err(err) = self.gc.complete_transcription(id) {
                            self.warn(DaemonWarning::Maintenance(err.to_string()));
                        }
                        TranscriptState::Done
                    }
                    Err(err) => {
                        self.fail(id, err.to_string());
                        TranscriptState::Failed
                    }
                },
                Err(message) => {
                    self.fail(id, message);
                    TranscriptState::Failed
                }
            };
            // A failed run keeps its audio, so it can be transcribed again.
            if transcript == TranscriptState::Done
                && let Err(err) = self.spool.remove(id)
            {
                self.warn(DaemonWarning::Maintenance(err.to_string()));
            }
            // Announced with the summary under way, so the transcript shows at once.
            self.progress.enter(id, PreparationStageDto::Summarizing);
            let engine = self.providers.engine_label();
            self.update(id, |m| {
                m.transcript_state = transcript;
                if transcript == TranscriptState::Done {
                    m.transcript_engine = engine;
                }
            });
        }
        let (summary, failure) = if meeting.summary_state == SummaryState::Pending {
            let Some(outcome) = self.summarize(id, stop) else {
                self.progress.end();
                return;
            };
            outcome
        } else {
            // A resumed run whose summary was already written only indexes again.
            (meeting.summary_state, meeting.summary_failure)
        };
        let embedder = (transcript == TranscriptState::Done)
            .then(|| self.models.embedder())
            .flatten();
        if let Some(embedder) = embedder {
            self.progress.enter(id, PreparationStageDto::Indexing);
            self.updated(id);
            let job = IndexJob {
                store: self.store.clone(),
                embedder,
                hub: self.hub.clone(),
                warnings: self.warnings.clone(),
            };
            let meeting_id = id.clone();
            if until_stopped(stop, move || job.run(&meeting_id)).is_none() {
                self.progress.end();
                return;
            }
        }
        self.progress.end();
        self.update(id, |m| {
            m.summary_state = summary;
            m.summary_failure = failure;
            m.status = MeetingStatus::Ready;
        });
    }

    /// Writes the summary and records how it went; `None` when the daemon stopped meanwhile.
    fn summarize(
        &self,
        id: &MeetingId,
        stop: &AtomicBool,
    ) -> Option<(SummaryState, Option<SummaryFailure>)> {
        self.progress.enter(id, PreparationStageDto::Summarizing);
        let job = SummaryJob {
            store: self.store.clone(),
            llm: Arc::clone(&self.llm),
            hub: self.hub.clone(),
            warnings: self.warnings.clone(),
        };
        let meeting_id = id.clone();
        let (summary, failure) = until_stopped(stop, move || job.run(&meeting_id))?;
        self.update(id, |m| {
            m.summary_state = summary;
            m.summary_failure = failure;
        });
        Some((summary, failure))
    }

    /// Applies `change` to the meeting as stored now, so an edit made meanwhile is kept, and
    /// announces it.
    fn update(&self, id: &MeetingId, change: impl FnOnce(&mut Meeting)) {
        match self.store.get_meeting(id) {
            Ok(Some(mut meeting)) => {
                change(&mut meeting);
                if let Err(err) = self.store.upsert_meeting(&meeting) {
                    self.warn(DaemonWarning::Maintenance(err.to_string()));
                }
            }
            Ok(None) => return,
            Err(err) => self.warn(DaemonWarning::Maintenance(err.to_string())),
        }
        self.updated(id);
    }

    fn updated(&self, id: &MeetingId) {
        self.hub.publish(&Event::MeetingUpdated {
            meeting_id: id.to_string(),
        });
    }

    /// Decodes every channel from its resume point. A failure is the caller's to report.
    fn transcribe(&self, id: &MeetingId, stop: &AtomicBool) -> Result<Outcome, String> {
        let provider = self
            .providers
            .current()
            .ok_or("no speech provider is available")?;
        let saved = self
            .store
            .transcription_progress(id)
            .map_err(|e| e.to_string())?;
        let mut channels = Vec::new();
        for source in self.spool.channels(id) {
            let total = self
                .spool
                .len_samples(id, source)
                .map_err(|e| e.to_string())?;
            let from = saved
                .iter()
                .find(|p| p.source == source)
                .map_or(0, |p| p.next_sample.min(total));
            channels.push((source, from, total));
        }
        self.progress.begin(
            id,
            channels.iter().map(|c| c.2).sum(),
            channels.iter().map(|c| c.1).sum(),
        );
        for (source, from, total) in channels {
            if from >= total {
                continue;
            }
            let echo = match source {
                AudioSource::Mic => self.spool.echo(id).map_err(|e| e.to_string())?,
                AudioSource::System => EchoMask::default(),
            };
            let mut position = from;
            let mut reader = SpoolReader {
                spool: &self.spool,
                id,
                source,
                echo,
            };
            let mut interrupted = false;
            let mut announced = Instant::now();
            self.chunker
                .run(&mut reader, from, &mut |chunk| {
                    if !self.wait_turn(stop) {
                        interrupted = true;
                        return Ok(ControlFlow::Break(()));
                    }
                    let end = chunk.start_sample + chunk.samples.len() as u64;
                    let request = SttRequest {
                        meeting_id: id,
                        source,
                        offset_ms: i64::try_from(chunk.start_sample / SAMPLES_PER_MS)
                            .unwrap_or(i64::MAX),
                        samples: &chunk.samples,
                    };
                    let segments = provider.transcribe(&request)?;
                    self.store
                        .save_chunk(id, source, segments, end, total)
                        .map_err(|e| DomainError::Storage(e.to_string()))?;
                    self.progress.advance(end.saturating_sub(position));
                    position = end;
                    if announced.elapsed() >= PROGRESS_EVERY {
                        self.updated(id);
                        announced = Instant::now();
                    }
                    Ok(ControlFlow::Continue(()))
                })
                .map_err(|e| e.to_string())?;
            if interrupted {
                return Ok(Outcome::Interrupted);
            }
            // The channel is finished even when its tail held no speech.
            self.store
                .save_chunk(id, source, Vec::new(), total, total)
                .map_err(|e| e.to_string())?;
            self.progress.advance(total.saturating_sub(position));
        }
        Ok(Outcome::Done)
    }

    /// The decoded lines that only repeat the speakers. When that cannot be told, every line is
    /// kept: one said twice is better than one lost.
    fn echoes(&self, id: &MeetingId) -> Vec<i64> {
        let found = self
            .spool
            .echo(id)
            .map_err(|e| e.to_string())
            .and_then(|echo| {
                let lines = self.store.pending_segments(id).map_err(|e| e.to_string())?;
                Ok(echoed_lines(&lines, &echo))
            });
        found.unwrap_or_else(|err| {
            self.warn(DaemonWarning::Maintenance(err));
            Vec::new()
        })
    }

    /// Waits while a meeting is being recorded, so a decode never competes with the capture.
    /// `false` when the daemon is stopping.
    fn wait_turn(&self, stop: &AtomicBool) -> bool {
        let began = Instant::now();
        while self.status.is_recording() && !stop.load(Ordering::SeqCst) {
            std::thread::sleep(RECORDING_POLL);
        }
        self.progress.wait(began.elapsed());
        !stop.load(Ordering::SeqCst)
    }

    /// Forgets what a failed run decoded and reports it once.
    fn fail(&self, id: &MeetingId, message: String) {
        if let Err(err) = self.store.discard_transcription(id) {
            self.warn(DaemonWarning::Maintenance(err.to_string()));
        }
        self.warn(DaemonWarning::Transcription(message));
    }

    fn warn(&self, warning: DaemonWarning) {
        // Stored first: a client that reads the list on this event must find the warning in it.
        let event = Event::Warning(Warning::from(&warning));
        self.warnings.push(warning);
        self.hub.publish(&event);
    }
}

/// Runs `job` on a thread of its own and waits for it, giving up when the daemon stops: a slow
/// model must not hold up a quit. `None` when stopped, or when the thread could not start.
fn until_stopped<T: Send + 'static>(
    stop: &AtomicBool,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (done, result) = channel();
    std::thread::Builder::new()
        .name("followgrid-postcall-step".into())
        .spawn(move || {
            let _ = done.send(job());
        })
        .ok()?;
    loop {
        match result.recv_timeout(RECORDING_POLL) {
            Ok(value) => return Some(value),
            Err(RecvTimeoutError::Timeout) if !stop.load(Ordering::SeqCst) => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = 16_000;

    fn run(total: u64, done: u64, base: u64, working_s: u64, waited_s: u64) -> Run {
        let now = Instant::now();
        Run {
            id: MeetingId::new("m1").unwrap(),
            stage: PreparationStageDto::Transcribing,
            total,
            done,
            base,
            started: now - Duration::from_secs(working_s + waited_s),
            waited: Duration::from_secs(waited_s),
        }
    }

    #[test]
    fn done_and_total_are_milliseconds_of_audio_over_both_channels() {
        // Two channels of 10 s each, 5 s decoded on one of them.
        let report = run(20 * SECOND, 5 * SECOND, 0, 10, 0).report(Instant::now());
        assert_eq!((report.done_ms, report.total_ms), (5_000, 20_000));
    }

    #[test]
    fn there_is_no_estimate_before_the_first_chunk_of_the_run() {
        let report = run(20 * SECOND, 0, 0, 30, 0).report(Instant::now());
        assert_eq!(report.eta_ms, None);
    }

    #[test]
    fn the_estimate_follows_the_speed_of_this_run() {
        // 5 s of audio in 10 s of work: 15 s left takes 30 s.
        let report = run(20 * SECOND, 5 * SECOND, 0, 10, 0).report(Instant::now());
        let eta = report.eta_ms.unwrap();
        assert!((29_900..=30_100).contains(&eta), "{eta}");
    }

    #[test]
    fn audio_decoded_by_an_earlier_launch_does_not_count_in_the_speed() {
        // 8 s were already done at the start; 2 more in 4 s of work: 10 s left takes 20 s.
        let report = run(20 * SECOND, 10 * SECOND, 8 * SECOND, 4, 0).report(Instant::now());
        let eta = report.eta_ms.unwrap();
        assert!((19_900..=20_100).contains(&eta), "{eta}");
    }

    #[test]
    fn time_spent_waiting_for_a_recording_is_not_decoding_time() {
        // 10 s of wall time, 6 of them waiting: the speed is 5 s of audio per 4 s of work.
        let report = run(20 * SECOND, 5 * SECOND, 0, 4, 6).report(Instant::now());
        let eta = report.eta_ms.unwrap();
        assert!((11_900..=12_100).contains(&eta), "{eta}");
    }

    #[test]
    fn only_the_run_in_flight_reports_and_it_is_gone_once_it_ends() {
        let progress = Progress::default();
        let id = MeetingId::new("m1").unwrap();
        let other = MeetingId::new("m2").unwrap();
        assert!(progress.of(&id).is_none());
        progress.begin(&id, 10 * SECOND, 0);
        progress.advance(3 * SECOND);
        assert_eq!(progress.of(&id).unwrap().done_ms, 3_000);
        assert!(progress.of(&other).is_none());
        progress.end();
        assert!(progress.of(&id).is_none());
    }
}

#[cfg(test)]
mod engine_tests {
    use super::endpoint_host;

    #[test]
    fn the_host_is_all_that_is_kept_of_an_endpoint() {
        assert_eq!(
            endpoint_host("https://api.example.test/v1"),
            Some("api.example.test")
        );
        assert_eq!(
            endpoint_host("http://user:key@host:8080/v1?x=1#y"),
            Some("host:8080")
        );
        assert_eq!(endpoint_host("host.test"), Some("host.test"));
        assert_eq!(endpoint_host("https:///v1"), None);
    }
}
