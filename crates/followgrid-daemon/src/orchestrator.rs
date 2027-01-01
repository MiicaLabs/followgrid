//! Command handling and audio wiring. Owned by the event-loop thread, so it needs no locks.

use crate::CommandReply;
use crate::config::{CaptureFactory, OpenUrl};
use crate::error::{DaemonError, DaemonWarning};
use crate::event_loop::{EventHub, Warnings};
use crate::lifecycle::CaptureGate;
use crate::llm::{ProfileStt, Step, key_marker, settle_legacy_key};
use crate::models::ModelService;
use crate::playback::{HEADER_BYTES, MeetingAudio};
use crate::postcall::{Preparation, Progress, SpeechProviders, Worker};
use crate::recorder::Recorder;
use crate::spool::Spool;
use followgrid_audio::capture::mock::{MockCapture, Signal};
use followgrid_audio::{
    AudioCapture, CaptureConfig, CaptureError, CaptureKind, CaptureMode, Level, level::LevelMeter,
};
use followgrid_domain::{
    ActionCardId, ApprovalSource, AudioSource, Chunker, Citation, CitationKind, Clock, DomainError,
    HybridNote, LlmProvider, Meeting, MeetingId, MeetingSummary, RetentionPolicy, SpeechEngine,
    SummaryEngine, SummaryItem, SummaryLanguage, validate_base_url, validate_model,
};
use followgrid_os::{
    NetworkEvent, PermissionChecker, PermissionKind, PermissionStatus, Platform, PowerEvent,
    SecretStore, settings_url,
};
use followgrid_protocol::{
    ActionCardDto, AiSettingsDto, ApiKey, AudioLevelEvent, AudioSettingsDto, CaptureDto,
    CitationDto, Command, DeletionSummaryDto, Event, MeetingDto, MeetingSummaryDto, NoteDto,
    PermissionDto, PermissionKindDto, PermissionStatusDto, SegmentDto, SummaryItemDto,
    SyncEnvelope, SyncKind, Warning,
};
use followgrid_store::{
    ActionTransition, AiSettings, AudioSettings, ErasureReport, FsBlobStore, Gc, MAX_PAGE_LIMIT,
    NewOutboxEntry, OutboxKind, StoreError, StoreHandle, StoredSummary,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

const MAX_TITLE_CHARS: usize = 200;
const MAX_APP_ID_CHARS: usize = 256;
const MAX_RETENTION_DAYS: u32 = 3650;
const MAX_BUDGET_GB: u32 = 10_000;
const MAX_API_KEY_BYTES: usize = 4096;
const BYTES_PER_GB: u64 = 1_000_000_000;
const MAINTENANCE_EVERY_MS: i64 = 3_600_000;

/// A meeting title, trimmed: 1 to [`MAX_TITLE_CHARS`] characters.
fn valid_title(title: &str) -> Result<&str, DaemonError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(DaemonError::InvalidArgument {
            field: "title",
            reason: format!("must be 1 to {MAX_TITLE_CHARS} characters"),
        });
    }
    Ok(title)
}

fn settings_dto(settings: AudioSettings) -> AudioSettingsDto {
    AudioSettingsDto {
        retention: settings.retention.to_db_string(),
        budget_gb: settings.budget_gb,
    }
}

/// The stored body is read back through the same types it was written from.
fn summary_dto(stored: &StoredSummary) -> Result<MeetingSummaryDto, DaemonError> {
    let body: MeetingSummary = serde_json::from_str(&stored.content_json)?;
    let items = |list: Vec<SummaryItem>| -> Vec<SummaryItemDto> {
        list.into_iter()
            .map(|item| SummaryItemDto {
                text: item.text,
                citations: item.citations.iter().map(citation_dto).collect(),
                noted: item.noted,
            })
            .collect()
    };
    Ok(MeetingSummaryDto {
        version: stored.version,
        created_at_ms: stored.created_at_ms,
        model: stored.model.clone(),
        truncated: stored.truncated,
        overview: body.overview,
        decisions: items(body.decisions),
        action_items: items(body.action_items),
        open_questions: items(body.open_questions),
    })
}

fn citation_dto(citation: &Citation) -> CitationDto {
    let kind = match citation.kind {
        CitationKind::Segment => "segment",
        CitationKind::Note => "note",
    };
    CitationDto {
        kind: kind.to_owned(),
        at_ms: citation.at_ms,
    }
}

/// Bounds the work of one pump so a backend that never reports "empty" cannot stall commands.
const MAX_FRAMES_PER_PUMP: usize = 8;
const STT_RATE_HZ: u32 = 16_000;
/// Audio gathered per write to the spool.
const STT_CHUNK_SAMPLES: usize = 3 * STT_RATE_HZ as usize;
/// A hole in the capture shorter than this (one 20 ms frame) is not worth splitting a block for.
const STT_GAP_SAMPLES: u64 = (STT_RATE_HZ / 50) as u64;
const OUTBOX_MAX_ATTEMPTS: u32 = 5;

/// Process-unique id; the pid keeps ids from separate processes (app and CLI) apart.
pub(crate) fn new_id(prefix: &str, now_ms: i64) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "{prefix}-{:x}-{:x}-{:x}",
        now_ms.max(0),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// The `action_dispatch` entry of an approved card; its key makes a repeat a no-op.
fn dispatch_entry(
    card: &followgrid_domain::ActionCard,
    now_ms: i64,
) -> Result<NewOutboxEntry, StoreError> {
    let key = format!("action:{}:v{}", card.id, card.version);
    let envelope = SyncEnvelope::new(
        key.clone(),
        SyncKind::ActionDispatch,
        card.id.to_string(),
        card.version,
        card.payload_json.clone(),
        now_ms,
    );
    Ok(NewOutboxEntry {
        kind: OutboxKind::ActionDispatch,
        entity_id: card.id.to_string(),
        idempotency_key: key,
        target: card.kind.as_str().to_owned(),
        payload_json: serde_json::to_string(&envelope)
            .map_err(|err| StoreError::InvalidData(err.to_string()))?,
        max_attempts: OUTBOX_MAX_ATTEMPTS,
    })
}

fn erasure_summary(report: &ErasureReport) -> DeletionSummaryDto {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    DeletionSummaryDto {
        segments: count(report.segments),
        notes: count(report.notes),
        action_cards: count(report.action_cards),
        audio_refs: count(report.audio_refs),
        outbox_entries: count(report.outbox_entries),
        vectors: count(report.vectors),
        blobs_removed: count(report.blobs_removed),
        bytes_freed: report.bytes_freed,
    }
}

/// State read from other threads without a round trip through the loop.
#[derive(Default)]
pub(crate) struct Status {
    capturing: AtomicBool,
    /// A meeting is open (recording or paused); transcription waits while it is.
    recording: AtomicBool,
    network: AtomicU8,
}

impl Status {
    pub(crate) fn is_capturing(&self) -> bool {
        self.capturing.load(Ordering::SeqCst)
    }

    pub(crate) fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst)
    }

    /// `None` until the first network event.
    pub(crate) fn network_online(&self) -> Option<bool> {
        match self.network.load(Ordering::SeqCst) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }
}

struct Sink<'a> {
    hub: &'a EventHub,
    warnings: &'a Warnings,
}

impl Sink<'_> {
    /// Tells every subscriber and keeps the warning for windows that open later.
    fn warn(&self, warning: DaemonWarning) {
        // Stored first: a client that reads the list on this event must find the warning in it.
        let event = Event::Warning(Warning::from(&warning));
        self.warnings.push(warning);
        self.hub.publish(&event);
    }
}

#[derive(Default)]
struct Meters(Vec<(AudioSource, LevelMeter)>);

impl Meters {
    fn push(&mut self, source: AudioSource, samples: &[f32]) -> Level {
        let index = self.0.iter().position(|(s, _)| *s == source);
        let index = index.unwrap_or_else(|| {
            self.0.push((source, LevelMeter::new(0.8)));
            self.0.len() - 1
        });
        self.0[index].1.push(samples)
    }
}

fn permission_kind(kind: PermissionKindDto) -> PermissionKind {
    match kind {
        PermissionKindDto::Microphone => PermissionKind::Microphone,
        PermissionKindDto::SystemAudio => PermissionKind::SystemAudio,
    }
}

fn emit_level(hub: &EventHub, source: AudioSource, level: Level) {
    hub.publish(&Event::AudioLevel(AudioLevelEvent {
        source: source.into(),
        rms: level.rms,
        peak: level.peak,
    }));
}

/// Pulls whatever each source has ready as runs of contiguous samples with the capture
/// index of their first sample; a gap in the capture (a lost device, a ring overrun) starts a
/// new run.
fn drain(capture: &mut dyn AudioCapture) -> Vec<(AudioSource, u64, Vec<f32>)> {
    let sources = capture.sources().to_vec();
    let mut out = Vec::new();
    for source in sources {
        let mut run: Option<(u64, Vec<f32>)> = None;
        for _ in 0..MAX_FRAMES_PER_PUMP {
            let Ok(Some(frame)) = capture.next_frame(source) else {
                break;
            };
            let samples = frame.data.to_f32();
            match &mut run {
                Some((start, buf)) if *start + buf.len() as u64 == frame.start_sample => {
                    buf.extend_from_slice(&samples);
                }
                _ => {
                    out.extend(run.take().map(|(start, buf)| (source, start, buf)));
                    run = Some((frame.start_sample, samples.into_owned()));
                }
            }
        }
        out.extend(run.map(|(start, buf)| (source, start, buf)));
    }
    out
}

/// Decimates each channel to 16 kHz mono and keeps it in the spool, block by block, for the
/// transcription that runs after the call.
struct ChannelWriter {
    spool: Arc<Spool>,
    meeting_id: MeetingId,
    decimation: usize,
    lanes: Vec<Lane>,
    failed: bool,
}

struct Lane {
    source: AudioSource,
    /// Capture-rate samples not yet forming a whole decimation step.
    carry: Vec<f32>,
    block: Vec<f32>,
    emitted: u64,
    /// Capture index the next run should start at if nothing was missed.
    next_start: u64,
}

impl ChannelWriter {
    /// `None` when the capture rate is not an integer multiple of the speech rate.
    fn new(spool: Arc<Spool>, meeting_id: MeetingId, capture_rate_hz: u32) -> Option<Self> {
        if capture_rate_hz < STT_RATE_HZ || !capture_rate_hz.is_multiple_of(STT_RATE_HZ) {
            return None;
        }
        Some(Self {
            spool,
            meeting_id,
            decimation: (capture_rate_hz / STT_RATE_HZ) as usize,
            lanes: Vec::new(),
            failed: false,
        })
    }

    fn push(&mut self, source: AudioSource, start_sample: u64, samples: &[f32], sink: &Sink<'_>) {
        if self.failed {
            return;
        }
        let index = self.lanes.iter().position(|l| l.source == source);
        let index = index.unwrap_or_else(|| {
            self.lanes.push(Lane {
                source,
                carry: Vec::new(),
                block: Vec::new(),
                emitted: 0,
                next_start: 0,
            });
            self.lanes.len() - 1
        });
        let decimation = self.decimation;
        let lane = &mut self.lanes[index];
        // A run that starts before the expected index is a restarted capture, not a gap.
        let gap = start_sample.saturating_sub(lane.next_start) / decimation as u64;
        lane.next_start = start_sample + samples.len() as u64;
        if gap > STT_GAP_SAMPLES {
            // Audio before the hole must not be written together with audio after it.
            lane.carry.clear();
            if !lane.block.is_empty() {
                self.write_block(index, sink);
            }
            self.lanes[index].emitted += gap;
        }
        let lane = &mut self.lanes[index];
        lane.carry.extend_from_slice(samples);
        let whole = lane.carry.len() / decimation * decimation;
        // Averaging each group is a crude low-pass that avoids aliasing speech energy.
        lane.block.extend(
            lane.carry[..whole]
                .chunks_exact(decimation)
                .map(|g| g.iter().sum::<f32>() / g.len() as f32),
        );
        lane.carry.drain(..whole);
        if lane.block.len() >= STT_CHUNK_SAMPLES {
            self.write_block(index, sink);
        }
    }

    fn flush(&mut self, sink: &Sink<'_>) {
        for index in 0..self.lanes.len() {
            if !self.failed && !self.lanes[index].block.is_empty() {
                self.write_block(index, sink);
            }
        }
    }

    fn write_block(&mut self, index: usize, sink: &Sink<'_>) {
        let lane = &mut self.lanes[index];
        let block = std::mem::take(&mut lane.block);
        let offset_ms = i64::try_from(lane.emitted * 1_000 / u64::from(STT_RATE_HZ)).unwrap_or(0);
        lane.emitted += block.len() as u64;
        if let Err(err) = self
            .spool
            .write(&self.meeting_id, lane.source, offset_ms, &block)
        {
            // One report is enough; every later block would fail the same way.
            self.failed = true;
            sink.warn(DaemonWarning::Transcription(format!(
                "spool write failed: {err}"
            )));
        }
    }
}

pub(crate) struct Session {
    meeting: Meeting,
    capture: Box<dyn AudioCapture>,
    gate: CaptureGate,
    meters: Meters,
    /// Keeps the audio for the transcription after the call; `None` without a speech provider.
    writer: Option<ChannelWriter>,
    recorder: Option<Recorder>,
    position: Position,
}

/// How much audio the capture delivered, which is the recording timeline: time while the
/// capture is paused does not count.
struct Position {
    rate_hz: u32,
    samples: Vec<(AudioSource, u64)>,
}

impl Position {
    fn new(rate_hz: u32) -> Self {
        Self {
            rate_hz,
            samples: Vec::new(),
        }
    }

    fn push(&mut self, source: AudioSource, len: usize) {
        let len = len as u64;
        match self.samples.iter_mut().find(|(s, _)| *s == source) {
            Some((_, total)) => *total += len,
            None => self.samples.push((source, len)),
        }
    }

    fn ms(&self) -> i64 {
        let longest = self.samples.iter().map(|(_, n)| *n).max().unwrap_or(0);
        i64::try_from(longest * 1_000 / u64::from(self.rate_hz.max(1))).unwrap_or(i64::MAX)
    }
}

impl Session {
    fn ingest(&mut self, sink: &Sink<'_>) {
        for (source, start_sample, samples) in drain(self.capture.as_mut()) {
            emit_level(sink.hub, source, self.meters.push(source, &samples));
            self.position.push(source, samples.len());
            if let Some(writer) = &mut self.writer {
                writer.push(source, start_sample, &samples, sink);
            }
            self.record(sink, |r| r.push(source, start_sample, &samples));
        }
    }

    /// Runs one recorder step; a failure stops the recording for this meeting and is reported once.
    fn record(&mut self, sink: &Sink<'_>, step: impl FnOnce(&mut Recorder) -> Result<(), String>) {
        if let Some(Err(err)) = self.recorder.as_mut().map(step) {
            self.recorder = None;
            sink.warn(DaemonWarning::AudioNotSaved(err));
        }
    }

    /// Writes the tail of the recording once the meeting is over.
    fn finish_recording(&mut self, sink: &Sink<'_>) {
        if let Some(Err(err)) = self.recorder.take().map(Recorder::finish) {
            sink.warn(DaemonWarning::AudioNotSaved(err));
        }
    }

    fn flush(&mut self, sink: &Sink<'_>) {
        if let Some(writer) = &mut self.writer {
            writer.flush(sink);
        }
        self.record(sink, Recorder::flush);
    }

    /// Makes the capture state match the gate; pending audio is kept before pausing.
    fn sync_capture(&mut self, sink: &Sink<'_>) -> Result<(), CaptureError> {
        let want = self.gate.should_capture();
        let running = self.capture.is_running();
        if want && !running {
            self.capture.start()?;
        } else if !want && running {
            self.ingest(sink);
            self.flush(sink);
            self.capture.stop()?;
        }
        Ok(())
    }
}

pub(crate) struct AudioTest {
    capture: Box<dyn AudioCapture>,
    meters: Meters,
}

pub(crate) struct Orchestrator {
    store: StoreHandle,
    gc: Gc,
    blobs: Arc<FsBlobStore>,
    clock: Arc<dyn Clock>,
    factory: Arc<dyn CaptureFactory>,
    models: Arc<ModelService>,
    byok_stt: Arc<ProfileStt>,
    speech: Arc<SpeechProviders>,
    preparation: Preparation,
    progress: Arc<Progress>,
    spool: Arc<Spool>,
    permissions: Arc<dyn PermissionChecker>,
    secrets: Arc<dyn SecretStore>,
    open_url: OpenUrl,
    hub: EventHub,
    warnings: Warnings,
    status: Arc<Status>,
    session: Option<Session>,
    test: Option<AudioTest>,
    last_maintenance_ms: i64,
}

impl Orchestrator {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        store: StoreHandle,
        gc: Gc,
        blobs: Arc<FsBlobStore>,
        clock: Arc<dyn Clock>,
        factory: Arc<dyn CaptureFactory>,
        models: Arc<ModelService>,
        byok_stt: Arc<ProfileStt>,
        chunker: Arc<dyn Chunker>,
        llm: Arc<dyn LlmProvider>,
        spool: Arc<Spool>,
        permissions: Arc<dyn PermissionChecker>,
        secrets: Arc<dyn SecretStore>,
        open_url: OpenUrl,
        hub: EventHub,
        warnings: Warnings,
        status: Arc<Status>,
    ) -> std::io::Result<Self> {
        let speech = Arc::new(SpeechProviders {
            store: store.clone(),
            models: Arc::clone(&models),
            byok: Arc::clone(&byok_stt),
        });
        let progress = Arc::new(Progress::default());
        let preparation = Preparation::start(Worker {
            store: store.clone(),
            gc: Gc::new(store.clone(), Arc::clone(&blobs), Arc::clone(&clock)),
            spool: Arc::clone(&spool),
            chunker,
            providers: Arc::clone(&speech),
            models: Arc::clone(&models),
            llm,
            hub: hub.clone(),
            warnings: warnings.clone(),
            status: Arc::clone(&status),
            progress: Arc::clone(&progress),
        })?;
        Ok(Self {
            store,
            gc,
            blobs,
            factory,
            models,
            byok_stt,
            speech,
            preparation,
            progress,
            spool,
            permissions,
            secrets,
            open_url,
            hub,
            warnings,
            status,
            last_maintenance_ms: clock.now_ms(),
            clock,
            session: None,
            test: None,
        })
    }

    fn sink(&self) -> Sink<'_> {
        Sink {
            hub: &self.hub,
            warnings: &self.warnings,
        }
    }

    pub(crate) fn is_pumping(&self) -> bool {
        self.test.is_some()
            || self
                .session
                .as_ref()
                .is_some_and(|s| s.capture.is_running())
    }

    fn refresh_status(&self) {
        let capturing = self
            .session
            .as_ref()
            .is_some_and(|s| s.capture.is_running() && s.gate.should_capture());
        self.status.capturing.store(capturing, Ordering::SeqCst);
        self.status
            .recording
            .store(self.session.is_some(), Ordering::SeqCst);
    }

    pub(crate) fn handle_command(
        &mut self,
        origin: ApprovalSource,
        command: Command,
    ) -> Result<CommandReply, DaemonError> {
        match command {
            Command::MeetingStart { title } => self.start_meeting(&title),
            Command::MeetingPause => self.toggle_pause(),
            Command::MeetingStop => self.stop_meeting(),
            Command::CaptureGet => Ok(CommandReply::Capture(self.session.as_ref().map(|s| {
                CaptureDto {
                    meeting: MeetingDto::from(&s.meeting),
                    paused: s.gate.user_paused(),
                    elapsed_ms: s.position.ms(),
                }
            }))),
            Command::NoteUpsert {
                meeting_id,
                timestamp_ms,
                tag,
                doc_json,
                content_md,
            } => self.upsert_note(&meeting_id, timestamp_ms, tag, doc_json, content_md),
            Command::ActionApprove { action_id } => self.approve_action(&action_id, origin),
            Command::ActionReject { action_id } => self.reject_action(&action_id),
            Command::SearchMeetings { query, limit } => {
                crate::search::search(&self.store, self.models.embedder().as_ref(), &query, limit)
            }
            Command::DeleteMeeting { meeting_id } => self.delete_meeting(&meeting_id),
            Command::MeetingTranscribe { meeting_id } => self.transcribe_again(&meeting_id),
            Command::MeetingSummarize { meeting_id } => self.summarize_again(&meeting_id),
            Command::MeetingRename { meeting_id, title } => {
                self.rename_meeting(&meeting_id, &title)
            }
            Command::ListMeetings { limit, offset } => {
                let meetings = self.store.list_meetings_page(limit, offset)?;
                Ok(CommandReply::Meetings(
                    meetings
                        .iter()
                        .map(|m| MeetingDto {
                            preparation: self.progress.of(&m.id),
                            ..MeetingDto::from(m)
                        })
                        .collect(),
                ))
            }
            Command::ListActionCards { meeting_id } => {
                let id = MeetingId::new(meeting_id)?;
                let cards = self.store.list_action_cards_page(&id, MAX_PAGE_LIMIT, 0)?;
                Ok(CommandReply::ActionCards(
                    cards.iter().map(ActionCardDto::from).collect(),
                ))
            }
            Command::ListNotes { meeting_id } => {
                let id = MeetingId::new(meeting_id)?;
                let notes = self.store.list_notes(&id)?;
                Ok(CommandReply::Notes(
                    notes.iter().map(NoteDto::from).collect(),
                ))
            }
            Command::ExportMarkdown {
                meeting_id,
                options,
            } => {
                let id = MeetingId::new(meeting_id)?;
                let options = options.map(Into::into).unwrap_or_default();
                let (_, text) = crate::export::markdown(&self.store, &id, &options)?;
                Ok(CommandReply::Markdown(text))
            }
            Command::ListSegments { meeting_id } => {
                let id = MeetingId::new(meeting_id)?;
                let segments = self.store.list_segments(&id)?;
                Ok(CommandReply::Segments(
                    segments.iter().map(SegmentDto::from).collect(),
                ))
            }
            Command::MeetingSummaryGet { meeting_id } => {
                let id = MeetingId::new(meeting_id)?;
                self.store
                    .latest_summary(&id)?
                    .map(|stored| summary_dto(&stored))
                    .transpose()
                    .map(CommandReply::MeetingSummary)
            }
            Command::AudioSettingsGet => {
                let settings = self.store.audio_settings()?;
                Ok(CommandReply::AudioSettings(settings_dto(settings)))
            }
            Command::AudioSettingsSet {
                retention,
                budget_gb,
            } => self.set_audio_settings(&retention, budget_gb),
            Command::AudioAppsGet => self.audio_apps_reply(),
            Command::AudioAppSet { app } => self.set_capture_app(app),
            Command::AiSettingsGet => self.ai_settings_reply(),
            Command::AiSettingsSet {
                speech_engine,
                summary_engine,
                summary_language,
                base_url,
                model,
                stt_base_url,
                stt_model,
            } => self.set_ai_settings(
                [&speech_engine, &summary_engine, &summary_language],
                (base_url, model),
                (stt_base_url, stt_model),
            ),
            Command::LocalStrictSet { on } => {
                self.store.set_local_strict(on)?;
                self.ai_settings_reply()
            }
            Command::AiKeySet {
                api_key,
                transcription,
            } => self.set_ai_key(Step::of(transcription), &api_key),
            Command::AiKeyClear { transcription } => self.clear_ai_key(Step::of(transcription)),
            Command::AiModelsList { transcription } => Ok(CommandReply::AiModels(
                self.byok_stt.list_models(Step::of(transcription))?,
            )),
            Command::ModelsList => Ok(CommandReply::Models(self.models.list())),
            Command::ModelInstall { id } => self.models.install(&id).map(|()| CommandReply::Ack),
            Command::ModelCancel { id } => self.models.cancel(&id).map(|()| CommandReply::Ack),
            Command::ModelDelete { id } => self.models.delete(&id).map(|()| CommandReply::Ack),
            Command::AudioTestStart { source } => self.start_audio_test(source.map(Into::into)),
            Command::PermissionsGet => Ok(CommandReply::Permissions(self.permission_states())),
            Command::PermissionSettingsOpen { kind } => self.open_permission_settings(kind),
            Command::AudioTestStop => {
                self.stop_audio_test();
                Ok(CommandReply::Ack)
            }
        }
    }

    /// Records a degraded-mode warning and tells every subscriber, so each meeting's windows show it.
    fn warn(&self, warning: DaemonWarning) {
        self.sink().warn(warning);
    }

    /// Starts the platform backend; where none can run, records silence from the mock and
    /// reports the downgrade instead of failing the meeting.
    fn open_capture(
        &self,
        mode: CaptureMode,
        app: Option<&str>,
    ) -> Result<(Box<dyn AudioCapture>, CaptureConfig), DaemonError> {
        let config = CaptureConfig::default();
        let mut capture = self.factory.create_for(config, mode, app);
        match capture.start() {
            Ok(()) => {
                if capture.kind() == CaptureKind::Simulated {
                    self.warn(DaemonWarning::CaptureSimulated);
                }
                Ok((capture, config))
            }
            Err(err @ (CaptureError::NotImplemented { .. } | CaptureError::Unsupported { .. })) => {
                self.warn(DaemonWarning::CaptureFallback {
                    reason: err.to_string(),
                });
                let mut mock = MockCapture::new(config, mode, Signal::Silence, Signal::Silence);
                mock.start()?;
                Ok((Box::new(mock), config))
            }
            Err(err) => Err(err.into()),
        }
    }

    fn start_meeting(&mut self, title: &str) -> Result<CommandReply, DaemonError> {
        if let Some(active) = &self.session {
            return Err(DaemonError::MeetingInProgress(
                active.meeting.id.to_string(),
            ));
        }
        let title = valid_title(title)?;
        self.stop_audio_test();
        let now = self.clock.now_ms();
        let id = MeetingId::new(new_id("m", now))?;
        let retention = self.store.audio_settings()?.retention;
        let mut meeting = Meeting::start(id.clone(), title, now, retention);
        // The chosen app is read now, so a recording uses the choice made before it started.
        let app = self.store.capture_app()?;
        meeting.capture_app = app.as_deref().map(|id| {
            let apps = self.factory.apps();
            apps.into_iter()
                .find(|a| a.id == id)
                .map_or_else(|| id.to_owned(), |a| a.name)
        });
        let (mut capture, config) = self.open_capture(CaptureMode::DualStream, app.as_deref())?;
        let rate_hz = config.sample_rate_hz;
        if let Err(err) = self.store.upsert_meeting(&meeting) {
            let _ = capture.stop();
            return Err(err.into());
        }
        // Each channel is kept in the spool and transcribed after the call, by the local model
        // when one is installed and otherwise by a BYOK profile with a speech model. It is kept
        // without either, so the call can be transcribed once one is set up.
        if !self.speech.available() {
            self.warn(DaemonWarning::NoSttProvider);
        }
        let writer = ChannelWriter::new(Arc::clone(&self.spool), id.clone(), config.sample_rate_hz);
        let recorder = Recorder::new(
            config,
            Arc::clone(&self.blobs),
            self.store.clone(),
            Arc::clone(&self.clock),
            id.clone(),
        )
        .map_err(|err| self.warn(DaemonWarning::AudioNotSaved(err)))
        .ok();
        let dto = MeetingDto::from(&meeting);
        self.session = Some(Session {
            meeting,
            capture,
            gate: CaptureGate::default(),
            meters: Meters::default(),
            writer,
            recorder,
            position: Position::new(rate_hz),
        });
        self.refresh_status();
        self.hub.publish(&Event::MeetingStarted {
            meeting_id: id.to_string(),
            title: dto.title.clone(),
        });
        Ok(CommandReply::Meeting(dto))
    }

    fn audio_apps_reply(&self) -> Result<CommandReply, DaemonError> {
        let apps = self
            .factory
            .apps()
            .into_iter()
            .map(|app| followgrid_protocol::AudioAppDto {
                id: app.id,
                name: app.name,
            })
            .collect();
        Ok(CommandReply::AudioApps(followgrid_protocol::AudioAppsDto {
            apps,
            selected: self.store.capture_app()?,
        }))
    }

    /// Stores the app to record, from the next meeting on; `None` records the whole system.
    fn set_capture_app(&self, app: Option<String>) -> Result<CommandReply, DaemonError> {
        let app = app.map(|app| app.trim().to_owned());
        if let Some(app) = &app
            && (app.is_empty() || app.chars().count() > MAX_APP_ID_CHARS)
        {
            return Err(DaemonError::InvalidArgument {
                field: "app",
                reason: format!("must be 1 to {MAX_APP_ID_CHARS} characters"),
            });
        }
        self.store.set_capture_app(app)?;
        Ok(CommandReply::Ack)
    }

    /// Pauses a running meeting, or resumes one the user paused.
    fn toggle_pause(&mut self) -> Result<CommandReply, DaemonError> {
        let sink = Sink {
            hub: &self.hub,
            warnings: &self.warnings,
        };
        let session = self.session.as_mut().ok_or(DaemonError::NoActiveMeeting)?;
        let meeting_id = session.meeting.id.to_string();
        let pause = !session.gate.user_paused();
        session.gate.set_user_paused(pause);
        let synced = session.sync_capture(&sink);
        if synced.is_err() {
            // Keep the gate truthful when the backend refused to resume.
            session.gate.set_user_paused(!pause);
        }
        self.refresh_status();
        synced?;
        self.hub.publish(&Event::MeetingPaused {
            meeting_id,
            paused: pause,
        });
        Ok(CommandReply::Ack)
    }

    fn stop_meeting(&mut self) -> Result<CommandReply, DaemonError> {
        let mut session = self.session.take().ok_or(DaemonError::NoActiveMeeting)?;
        {
            let sink = self.sink();
            if session.capture.is_running() {
                session.ingest(&sink);
            }
            session.flush(&sink);
            session.finish_recording(&sink);
        }
        // A capture that already stopped (paused, asleep) reports `NotRunning`; that is fine.
        let _ = session.capture.stop();
        self.refresh_status();

        use followgrid_domain::{MeetingStatus, SummaryState, TranscriptState};
        let mut meeting = session.meeting;
        meeting.stop(self.clock.now_ms())?;
        meeting.transcript_state = match &session.writer {
            Some(writer) if !writer.failed && self.speech.available() => TranscriptState::Pending,
            Some(writer) if !writer.failed => TranscriptState::Unavailable,
            broken => {
                // A spool missing blocks would transcribe as gaps; the recording replaces it.
                if broken.is_some()
                    && let Err(err) = self.spool.remove(&meeting.id)
                {
                    self.warn(DaemonWarning::Maintenance(err.to_string()));
                }
                TranscriptState::Failed
            }
        };
        // The notes alone can be summarized, so the worker takes every call.
        meeting.summary_state = SummaryState::Pending;
        meeting.summary_failure = None;
        meeting.status = MeetingStatus::Preparing;
        self.store.upsert_meeting(&meeting)?;
        if !self.preparation.enqueue(meeting.id.clone()) {
            self.warn(DaemonWarning::Transcription(
                "the transcription worker is not running".to_owned(),
            ));
            if meeting.transcript_state == TranscriptState::Pending {
                meeting.transcript_state = TranscriptState::Failed;
            }
            meeting.summary_state = SummaryState::Empty;
            meeting.status = MeetingStatus::Ready;
            self.store.upsert_meeting(&meeting)?;
        }
        self.maintain();
        self.hub.publish(&Event::MeetingStopped {
            meeting_id: meeting.id.to_string(),
        });
        Ok(CommandReply::Meeting(MeetingDto::from(&meeting)))
    }

    fn upsert_note(
        &self,
        meeting_id: &str,
        timestamp_ms: Option<i64>,
        tag: Option<String>,
        doc_json: String,
        content_md: String,
    ) -> Result<CommandReply, DaemonError> {
        let id = MeetingId::new(meeting_id)?;
        // The meeting being recorded takes tagged notes at its live position only.
        let live = self.session.as_ref().is_some_and(|s| s.meeting.id == id);
        if let (Some(_), Some(ms), true) = (&tag, timestamp_ms, live) {
            return Err(DomainError::InvalidValue {
                field: "timestamp_ms",
                value: ms.to_string(),
            }
            .into());
        }
        if self.store.get_meeting(&id)?.is_none() {
            return Err(DaemonError::NotFound {
                entity: "meeting",
                id: id.to_string(),
            });
        }
        let timestamp_ms = match timestamp_ms {
            // A tagged note never replaces another one, so it takes the next free millisecond.
            Some(ms) if tag.is_some() && ms >= 0 => self.free_offset(&id, ms.max(1))?,
            Some(ms) => ms,
            None => self.live_note_offset(&id)?,
        };
        let mut note = HybridNote::new(id, timestamp_ms, doc_json, content_md)?;
        if let Some(tag) = tag {
            note = note.with_tag(&tag)?;
        }
        self.store.upsert_note(&note)?;
        Ok(CommandReply::Ack)
    }

    /// Offset of a note taken now. 0 belongs to the meeting note, and a note never replaces
    /// another one taken at the same position.
    fn live_note_offset(&self, id: &MeetingId) -> Result<i64, DaemonError> {
        let session = self
            .session
            .as_ref()
            .filter(|s| s.meeting.id == *id)
            .ok_or(DaemonError::NoActiveMeeting)?;
        self.free_offset(id, session.position.ms().max(1))
    }

    /// The first offset from `from` on that holds no note.
    fn free_offset(&self, id: &MeetingId, from: i64) -> Result<i64, DaemonError> {
        let mut offset = from;
        while self.store.get_note(id, offset)?.is_some() {
            offset += 1;
        }
        Ok(offset)
    }

    /// Only an approval from the desktop UI passes the domain check; every other origin
    /// is refused before anything is persisted. The card and its dispatch entry are
    /// written in one transaction, so a repeated approval changes nothing.
    fn approve_action(
        &self,
        action_id: &str,
        origin: ApprovalSource,
    ) -> Result<CommandReply, DaemonError> {
        let id = ActionCardId::new(action_id)?;
        let now = self.clock.now_ms();
        let approval = self
            .store
            .approve_action_card(&id, origin, move |card| dispatch_entry(card, now))?;
        self.hub.publish(&Event::ActionStateChanged {
            action_id: id.to_string(),
        });
        Ok(CommandReply::ActionCard(ActionCardDto::from(
            &approval.card,
        )))
    }

    fn reject_action(&self, action_id: &str) -> Result<CommandReply, DaemonError> {
        let id = ActionCardId::new(action_id)?;
        let card = self
            .store
            .update_action_state(&id, ActionTransition::Reject)?;
        self.hub.publish(&Event::ActionStateChanged {
            action_id: id.to_string(),
        });
        Ok(CommandReply::ActionCard(ActionCardDto::from(&card)))
    }

    /// Permanent erasure; the meeting being recorded cannot be deleted.
    /// A meeting that is neither recorded nor prepared, to run part of its post-call work again.
    fn settled_meeting(&self, meeting_id: &str) -> Result<followgrid_domain::Meeting, DaemonError> {
        use followgrid_domain::MeetingStatus;
        let id = MeetingId::new(meeting_id)?;
        let meeting = self
            .store
            .get_meeting(&id)?
            .ok_or_else(|| DaemonError::NotFound {
                entity: "meeting",
                id: id.to_string(),
            })?;
        if !matches!(meeting.status, MeetingStatus::Ready | MeetingStatus::Failed) {
            return Err(DaemonError::InvalidArgument {
                field: "meeting_id",
                reason: "the meeting is still being recorded or prepared".to_owned(),
            });
        }
        Ok(meeting)
    }

    /// Hands `meeting`, its pending steps set, to the post-call worker.
    fn prepare_again(
        &self,
        mut meeting: followgrid_domain::Meeting,
    ) -> Result<CommandReply, DaemonError> {
        let previous = meeting.status;
        meeting.status = followgrid_domain::MeetingStatus::Preparing;
        self.store.upsert_meeting(&meeting)?;
        if !self.preparation.enqueue(meeting.id.clone()) {
            meeting.status = previous;
            self.store.upsert_meeting(&meeting)?;
            return Err(DaemonError::InvalidArgument {
                field: "meeting_id",
                reason: "the post-call worker is not running".to_owned(),
            });
        }
        self.hub.publish(&Event::MeetingUpdated {
            meeting_id: meeting.id.to_string(),
        });
        Ok(CommandReply::Meeting(MeetingDto::from(&meeting)))
    }

    /// Transcribes a call whose transcript failed or could not be made, then summarizes it again.
    fn transcribe_again(&self, meeting_id: &str) -> Result<CommandReply, DaemonError> {
        use followgrid_domain::{SummaryState, TranscriptState};
        let mut meeting = self.settled_meeting(meeting_id)?;
        let invalid = |reason: &str| DaemonError::InvalidArgument {
            field: "meeting_id",
            reason: reason.to_owned(),
        };
        if !matches!(
            meeting.transcript_state,
            TranscriptState::Failed | TranscriptState::Unavailable
        ) {
            return Err(invalid("the meeting already has a transcript"));
        }
        if !self.speech.available() {
            return Err(invalid("no speech engine is available"));
        }
        self.store.discard_transcription(&meeting.id)?;
        if self.spool.channels(&meeting.id).is_empty() {
            if !self.spool_recording(&meeting.id)? {
                return Err(invalid("no audio is left to transcribe"));
            }
            meeting.voices_mixed = true;
        }
        meeting.transcript_state = TranscriptState::Pending;
        meeting.summary_state = SummaryState::Pending;
        meeting.summary_failure = None;
        self.prepare_again(meeting)
    }

    /// Writes the summary again, from the transcript or from the notes alone.
    fn rename_meeting(
        &mut self,
        meeting_id: &str,
        title: &str,
    ) -> Result<CommandReply, DaemonError> {
        let id = MeetingId::new(meeting_id)?;
        let title = valid_title(title)?;
        let not_found = || DaemonError::NotFound {
            entity: "meeting",
            id: id.to_string(),
        };
        if !self.store.rename_meeting(&id, title)? {
            return Err(not_found());
        }
        // The recording copy is what the popover shows.
        if let Some(session) = self.session.as_mut().filter(|s| s.meeting.id == id) {
            session.meeting.title = title.to_owned();
        }
        self.hub.publish(&Event::MeetingUpdated {
            meeting_id: id.to_string(),
        });
        let meeting = self.store.get_meeting(&id)?.ok_or_else(not_found)?;
        Ok(CommandReply::Meeting(MeetingDto::from(&meeting)))
    }

    fn summarize_again(&self, meeting_id: &str) -> Result<CommandReply, DaemonError> {
        let mut meeting = self.settled_meeting(meeting_id)?;
        meeting.summary_state = followgrid_domain::SummaryState::Pending;
        meeting.summary_failure = None;
        self.prepare_again(meeting)
    }

    /// Spools the recorded track, where both voices are mixed, as one channel; `false` when no
    /// recording is left.
    // shortcut: runs on the command thread (a few seconds for an hour of audio); move it to the
    // worker if long recordings make the app stall.
    fn spool_recording(&self, id: &MeetingId) -> Result<bool, DaemonError> {
        let Some(audio) = MeetingAudio::open(&self.store, Arc::clone(&self.blobs), id)? else {
            return Ok(false);
        };
        let step = (audio.rate_hz() / STT_RATE_HZ) as usize;
        if step == 0 || !audio.rate_hz().is_multiple_of(STT_RATE_HZ) {
            return Ok(false);
        }
        let block_bytes = (STT_CHUNK_SAMPLES * step * 2) as u64;
        let mut at = HEADER_BYTES;
        let mut offset_ms = 0;
        while at < audio.len() {
            let end = (at + block_bytes).min(audio.len());
            let bytes = audio.read(at, end)?;
            // Averaging each group is a crude low-pass, as for the live channels.
            let block: Vec<f32> = bytes
                .chunks_exact(2 * step)
                .map(|group| {
                    group
                        .chunks_exact(2)
                        .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0)
                        .sum::<f32>()
                        / step as f32
                })
                .collect();
            if let Err(err) = self.spool.write(id, AudioSource::System, offset_ms, &block) {
                let _ = self.spool.remove(id);
                return Err(err.into());
            }
            offset_ms +=
                i64::try_from(block.len() as u64 * 1_000 / u64::from(STT_RATE_HZ)).unwrap_or(0);
            at = end;
        }
        Ok(true)
    }

    fn delete_meeting(&self, meeting_id: &str) -> Result<CommandReply, DaemonError> {
        let id = MeetingId::new(meeting_id)?;
        if self.session.as_ref().is_some_and(|s| s.meeting.id == id) {
            return Err(DaemonError::InvalidArgument {
                field: "meeting_id",
                reason: "the meeting is still being recorded".to_owned(),
            });
        }
        // The upload after a call writes the meeting back when it ends.
        if self.store.get_meeting(&id)?.is_some_and(|m| {
            matches!(
                m.status,
                followgrid_domain::MeetingStatus::Processing
                    | followgrid_domain::MeetingStatus::Preparing
            )
        }) {
            return Err(DaemonError::InvalidArgument {
                field: "meeting_id",
                reason: "the meeting is still being transcribed".to_owned(),
            });
        }
        let report = self.gc.delete_meeting(&id)?;
        self.spool
            .remove(&id)
            .map_err(|err| DomainError::Storage(err.to_string()))?;
        Ok(CommandReply::MeetingDeleted(erasure_summary(&report)))
    }

    fn set_audio_settings(
        &mut self,
        retention: &str,
        budget_gb: Option<u32>,
    ) -> Result<CommandReply, DaemonError> {
        let invalid = |field, reason: &str| DaemonError::InvalidArgument {
            field,
            reason: reason.to_owned(),
        };
        let retention = RetentionPolicy::from_db_string(retention)
            .map_err(|_| invalid("retention", "must be keep, days:<n> or zero_audio"))?;
        if let RetentionPolicy::Days(n) = retention
            && !(1..=MAX_RETENTION_DAYS).contains(&n)
        {
            return Err(invalid("retention", "days must be 1 to 3650"));
        }
        if budget_gb.is_some_and(|gb| !(1..=MAX_BUDGET_GB).contains(&gb)) {
            return Err(invalid("budget_gb", "must be 1 to 10000"));
        }
        let settings = AudioSettings {
            retention,
            budget_gb,
        };
        self.store.set_audio_settings(settings)?;
        self.maintain();
        Ok(CommandReply::AudioSettings(settings_dto(settings)))
    }

    /// Answered from the marker saved with the key, never from the keychain: opening the panel
    /// must not make the system ask to unlock it.
    fn ai_settings_reply(&self) -> Result<CommandReply, DaemonError> {
        let settings = self.store.ai_settings()?;
        let stored = |step: Step, url: Option<&str>| -> Result<bool, DaemonError> {
            Ok(key_marker(&self.store, &step.account(url))?.unwrap_or(false))
        };
        let key_stored = stored(Step::Summary, settings.base_url.as_deref())?;
        let stt_key_stored = match settings.stt_base_url.as_deref() {
            Some(url) => stored(Step::Transcription, Some(url))?,
            None => false,
        };
        Ok(CommandReply::AiSettings(AiSettingsDto {
            speech_engine: settings.speech.to_db_string().to_owned(),
            summary_engine: settings.summary.to_db_string().to_owned(),
            summary_language: settings.summary_language.to_db_string().to_owned(),
            local_strict: self.store.local_strict()?,
            base_url: settings.base_url,
            model: settings.model,
            stt_base_url: settings.stt_base_url,
            stt_model: settings.stt_model,
            key_stored,
            stt_key_stored,
        }))
    }

    /// Saves the engines and each endpoint given by its URL; without it the stored one is kept.
    /// Validation errors never echo the input, which may carry credentials.
    fn set_ai_settings(
        &self,
        [speech, summary, language]: [&str; 3],
        (base_url, model): (Option<String>, Option<String>),
        (stt_base_url, stt_model): (Option<String>, Option<String>),
    ) -> Result<CommandReply, DaemonError> {
        let invalid = |field, reason: &str| DaemonError::InvalidArgument {
            field,
            reason: reason.to_owned(),
        };
        let speech = SpeechEngine::from_db_string(speech)
            .map_err(|_| invalid("speech_engine", "must be local, cloud or off"))?;
        let summary = SummaryEngine::from_db_string(summary)
            .map_err(|_| invalid("summary_engine", "must be off or cloud"))?;
        let summary_language = SummaryLanguage::from_db_string(language)
            .map_err(|_| invalid("summary_language", "must be auto, fr or en"))?;
        let current = self.store.ai_settings()?;
        let endpoint = |[url_field, model_field]: [&'static str; 2],
                        url: Option<String>,
                        model: Option<String>,
                        kept: (Option<String>, Option<String>)| {
            let Some(url) = url else {
                return Ok(kept);
            };
            let url = validate_base_url(&url).map_err(|_| {
                invalid(
                    url_field,
                    "must be an https URL (http only for localhost) without credentials, query or fragment",
                )
            })?;
            let model = model
                .as_deref()
                .ok_or_else(|| invalid(model_field, "required with its URL"))?;
            let model = validate_model(model)
                .map_err(|_| invalid(model_field, "must be 1 to 200 characters"))?;
            Ok::<_, DaemonError>((Some(url), Some(model)))
        };
        let (base_url, model) = endpoint(
            ["base_url", "model"],
            base_url,
            model,
            (current.base_url, current.model),
        )?;
        let (stt_base_url, stt_model) = endpoint(
            ["stt_base_url", "stt_model"],
            stt_base_url,
            stt_model,
            (current.stt_base_url, current.stt_model),
        )?;
        if summary == SummaryEngine::Cloud && base_url.is_none() {
            return Err(invalid("base_url", "required for a cloud engine"));
        }
        // Settle the keys of earlier versions while the endpoints they belong to are in place.
        settle_legacy_key(&self.store, self.secrets.as_ref())?;
        self.store.set_ai_settings(AiSettings {
            speech,
            summary,
            summary_language,
            base_url,
            model,
            stt_base_url,
            stt_model,
        })?;
        self.ai_settings_reply()
    }

    /// The keychain account of a step, under the endpoint saved for it.
    fn key_account_of(&self, step: Step) -> Result<String, DaemonError> {
        let settings = self.store.ai_settings()?;
        let url = match step {
            Step::Summary => settings.base_url,
            Step::Transcription => settings.stt_base_url,
        };
        Ok(step.account(url.as_deref()))
    }

    fn set_ai_key(&self, step: Step, key: &ApiKey) -> Result<CommandReply, DaemonError> {
        // A pasted key often carries a trailing newline.
        let key = key.expose().trim();
        if key.is_empty() || key.len() > MAX_API_KEY_BYTES {
            return Err(DaemonError::InvalidArgument {
                field: "api_key",
                reason: format!("must be 1 to {MAX_API_KEY_BYTES} bytes"),
            });
        }
        settle_legacy_key(&self.store, self.secrets.as_ref())?;
        let account = self.key_account_of(step)?;
        self.secrets.set(&account, key).map_err(DomainError::from)?;
        self.ai_settings_reply()
    }

    fn clear_ai_key(&self, step: Step) -> Result<CommandReply, DaemonError> {
        settle_legacy_key(&self.store, self.secrets.as_ref())?;
        let account = self.key_account_of(step)?;
        self.secrets.delete(&account).map_err(DomainError::from)?;
        self.ai_settings_reply()
    }

    /// Applies retention and the optional disk budget; a failure is reported, never fatal.
    pub(crate) fn maintain(&mut self) {
        self.last_maintenance_ms = self.clock.now_ms();
        let result = self.store.audio_settings().and_then(|s| {
            self.gc
                .run(s.budget_gb.map(|gb| u64::from(gb) * BYTES_PER_GB))
        });
        if let Err(err) = result {
            self.warn(DaemonWarning::Maintenance(err.to_string()));
        }
        self.sweep_spools();
    }

    /// Drops the spool of a meeting that is gone, transcribed, or whose audio retention ran out.
    fn sweep_spools(&self) {
        let now = self.clock.now_ms();
        let result = self.spool.retain(|id| match self.store.get_meeting(id) {
            Ok(Some(m)) => {
                m.transcript_state != followgrid_domain::TranscriptState::Done
                    && !m.ended_at_ms.is_some_and(|end| {
                        m.retention
                            .should_purge_audio(now.saturating_sub(end), false)
                    })
            }
            Ok(None) => false,
            // Unsure: keep it, the next sweep decides.
            Err(_) => true,
        });
        if let Err(err) = result {
            self.warn(DaemonWarning::Maintenance(err.to_string()));
        }
    }

    /// Runs [`maintain`](Self::maintain) when an hour passed, so `days:<n>` fires in a long-lived app.
    pub(crate) fn maintain_if_due(&mut self) {
        if self.clock.now_ms().saturating_sub(self.last_maintenance_ms) >= MAINTENANCE_EVERY_MS {
            self.maintain();
        }
    }

    fn permission_states(&self) -> Vec<PermissionDto> {
        [
            PermissionKindDto::Microphone,
            PermissionKindDto::SystemAudio,
        ]
        .into_iter()
        .map(|kind| {
            let os_kind = permission_kind(kind);
            PermissionDto {
                kind,
                status: match self.permissions.status(os_kind) {
                    PermissionStatus::Granted => PermissionStatusDto::Granted,
                    PermissionStatus::Denied => PermissionStatusDto::Denied,
                    PermissionStatus::NotDetermined => PermissionStatusDto::NotDetermined,
                    PermissionStatus::Unsupported => PermissionStatusDto::Unsupported,
                },
                settings_url: settings_url(Platform::current(), os_kind).map(String::from),
            }
        })
        .collect()
    }

    fn open_permission_settings(
        &self,
        kind: PermissionKindDto,
    ) -> Result<CommandReply, DaemonError> {
        let url = settings_url(Platform::current(), permission_kind(kind))
            .ok_or(DaemonError::NoSettingsPane)?;
        (self.open_url)(url).map_err(DaemonError::SettingsOpen)?;
        Ok(CommandReply::Ack)
    }

    /// `None` tests the microphone and the system audio together, as a meeting records them.
    fn start_audio_test(
        &mut self,
        source: Option<AudioSource>,
    ) -> Result<CommandReply, DaemonError> {
        if self.session.is_some() {
            return Err(DaemonError::CaptureBusy);
        }
        self.stop_audio_test();
        let mode = match source {
            Some(AudioSource::Mic) => CaptureMode::Mic,
            Some(AudioSource::System) => CaptureMode::System,
            None => CaptureMode::DualStream,
        };
        let (capture, _) = self.open_capture(mode, None)?;
        self.test = Some(AudioTest {
            capture,
            meters: Meters::default(),
        });
        Ok(CommandReply::Ack)
    }

    fn stop_audio_test(&mut self) {
        if let Some(mut test) = self.test.take() {
            let _ = test.capture.stop();
        }
    }

    /// One capture cycle: levels for the UI and, in a meeting, audio for recognition.
    pub(crate) fn pump(&mut self) {
        let sink = Sink {
            hub: &self.hub,
            warnings: &self.warnings,
        };
        let mut device_events = Vec::new();
        if let Some(session) = self.session.as_mut().filter(|s| s.capture.is_running()) {
            session.ingest(&sink);
            device_events = session.capture.poll_devices(Instant::now());
        }
        if let Some(test) = &mut self.test {
            for (source, _, samples) in drain(test.capture.as_mut()) {
                emit_level(sink.hub, source, test.meters.push(source, &samples));
            }
        }
        for event in device_events {
            self.warn(event.into());
        }
    }

    pub(crate) fn on_power(&mut self, event: PowerEvent) {
        let asleep = event == PowerEvent::Sleep;
        if asleep {
            self.stop_audio_test();
        }
        let sink = Sink {
            hub: &self.hub,
            warnings: &self.warnings,
        };
        if let Some(session) = self.session.as_mut() {
            session.gate.set_asleep(asleep);
            if let Err(err) = session.sync_capture(&sink) {
                sink.warn(DaemonWarning::CaptureResume(err.to_string()));
            }
        }
        self.refresh_status();
    }

    pub(crate) fn on_network(&self, event: NetworkEvent) {
        let value = match event {
            NetworkEvent::Online => 1,
            NetworkEvent::Offline => 2,
        };
        self.status.network.store(value, Ordering::SeqCst);
    }

    /// Final cleanup before the thread exits: an open meeting is closed, not abandoned.
    pub(crate) fn finish(&mut self) {
        self.stop_audio_test();
        if self.session.is_some() {
            let _ = self.stop_meeting();
        }
        self.refresh_status();
        // After the call just stopped is queued: it resumes at the next launch.
        self.preparation.stop();
    }

    /// At startup: a meeting left being prepared resumes at the step it was at. One whose
    /// audio was still to be transcribed but is no longer spooled keeps a failed transcript.
    pub(crate) fn resume_transcriptions(&mut self) {
        use followgrid_domain::{MeetingStatus, TranscriptState};
        let unfinished = self
            .store
            .unfinished_transcriptions()
            .unwrap_or_else(|err| {
                self.warn(DaemonWarning::Maintenance(err.to_string()));
                Vec::new()
            });
        for mut meeting in unfinished {
            if meeting.transcript_state == TranscriptState::Pending
                && self.spool.channels(&meeting.id).is_empty()
            {
                meeting.transcript_state = TranscriptState::Failed;
                let _ = self.store.discard_transcription(&meeting.id);
            }
            meeting.status = MeetingStatus::Preparing;
            match self.store.upsert_meeting(&meeting) {
                Ok(()) => {
                    self.preparation.enqueue(meeting.id);
                }
                Err(err) => self.warn(DaemonWarning::Maintenance(err.to_string())),
            }
        }
        self.sweep_spools();
    }
}

#[cfg(test)]
mod position_tests {
    use super::*;

    #[test]
    fn position_follows_delivered_audio_not_the_clock() {
        let mut p = Position::new(48_000);
        assert_eq!(p.ms(), 0);
        p.push(AudioSource::Mic, 48_000);
        // A second source delivering the same stretch does not double the time.
        p.push(AudioSource::System, 48_000);
        p.push(AudioSource::Mic, 24_000);
        assert_eq!(p.ms(), 1_500);
    }
}
