//! BYOK transcription after the call, from per-channel spooled audio.

use crate::config::MockCaptureFactory;
use crate::testutil::{Harness, harness, harness_in, wait_for};
use crate::{CommandReply, Daemon, DaemonConfig};
use followgrid_audio::capture::mock::Signal;
use followgrid_domain::{
    AudioSource, DomainError, HttpResponse, MeetingId, MeetingStatus, NetworkTransport, Result,
    SttProvider, SttRequest, TranscriptSegment,
};
use followgrid_os::{AppPaths, InMemorySecretStore};
use followgrid_protocol::{ApiKey, Command, Event};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REPLY: &str =
    r#"{"text":"hello there","segments":[{"start":0.0,"end":1.5,"text":" hello there"}]}"#;

type Headers = Vec<(String, String)>;

/// Answers every upload with `status`/`body` and keeps what it was sent.
struct Uploads {
    status: u16,
    seen: Mutex<Vec<(String, Headers)>>,
}

impl Uploads {
    fn replying(status: u16) -> Arc<Self> {
        Arc::new(Self {
            status,
            seen: Mutex::default(),
        })
    }

    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

impl NetworkTransport for Uploads {
    fn post_json(&self, _: &str, _: &[(String, String)], _: &str) -> Result<HttpResponse> {
        Err(DomainError::Network("unexpected JSON request".into()))
    }

    fn post_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        _: &[u8],
    ) -> Result<HttpResponse> {
        self.seen
            .lock()
            .unwrap()
            .push((url.into(), headers.to_vec()));
        Ok(HttpResponse {
            status: self.status,
            body: REPLY.into(),
        })
    }
}

fn tone() -> Signal {
    Signal::Sine {
        freq_hz: 440.0,
        amplitude: 0.5,
    }
}

fn configure(h: &Harness, stt_model: Option<&str>) {
    h.handle
        .dispatch(Command::AiSettingsSet {
            speech_engine: if stt_model.is_some() {
                "cloud"
            } else {
                "local"
            }
            .into(),
            summary_engine: "cloud".into(),
            summary_language: "auto".into(),
            base_url: Some("https://api.example.test/v1".into()),
            model: Some("chat-model".into()),
            stt_base_url: stt_model.map(|_| "https://api.example.test/v1".into()),
            stt_model: stt_model.map(Into::into),
        })
        .unwrap();
    for transcription in [false, true] {
        h.handle
            .dispatch(Command::AiKeySet {
                api_key: ApiKey::new("sk-secret"),
                transcription,
            })
            .unwrap();
    }
}

fn byok_harness(uploads: &Arc<Uploads>) -> Harness {
    let transport = Arc::clone(uploads);
    harness(false, move |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: tone(),
            system: tone(),
        });
        a.transport = transport;
        a.secrets = Arc::new(InMemorySecretStore::new());
    })
}

fn spool_dir(h: &Harness) -> PathBuf {
    h.dir.path().join("Followgrid").join("spool")
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn start(h: &Harness) -> MeetingId {
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "call".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    MeetingId::new(m.id).unwrap()
}

fn status(h: &Harness, id: &MeetingId) -> MeetingStatus {
    h.handle
        .shared
        .store
        .get_meeting(id)
        .unwrap()
        .unwrap()
        .status
}

/// Starts a call, waits until both channels have audio on disk, and stops it.
fn record_and_stop(h: &Harness) -> MeetingId {
    let id = start(h);
    wait_until("spooled audio", || {
        let dir = spool_dir(h).join(id.as_str());
        dir.join("mic.pcm").is_file() && dir.join("system.pcm").is_file()
    });
    h.handle.dispatch(Command::MeetingStop).unwrap();
    id
}

#[test]
fn a_stopped_call_is_uploaded_per_channel_and_ends_ready() {
    let uploads = Uploads::replying(200);
    let h = byok_harness(&uploads);
    configure(&h, Some("whisper-1"));
    let id = record_and_stop(&h);

    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    let segments = h.handle.shared.store.list_segments(&id).unwrap();
    let mut sources: Vec<_> = segments.iter().map(|s| s.source).collect();
    sources.sort_by_key(|s| s.as_str());
    assert_eq!(sources, [AudioSource::Mic, AudioSource::System]);
    assert!(segments.iter().all(|s| s.text == "hello there"));
    // The transcript is credited to the endpoint's host alone.
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(
        meeting.transcript_engine.as_deref(),
        Some("cloud:api.example.test")
    );
    assert!(
        segments
            .iter()
            .all(|s| (s.start_ms, s.end_ms) == (0, 1_500))
    );

    let seen = uploads.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    for (url, headers) in seen.iter() {
        assert_eq!(url, "https://api.example.test/v1/audio/transcriptions");
        assert!(headers.contains(&("Authorization".into(), "Bearer sk-secret".into())));
    }
    drop(seen);
    assert!(!spool_dir(&h).join(id.as_str()).exists());
}

#[test]
fn a_failed_upload_leaves_no_transcript_and_keeps_the_spool_for_another_try() {
    let uploads = Uploads::replying(500);
    let h = byok_harness(&uploads);
    configure(&h, Some("whisper-1"));
    let events = h.handle.subscribe();
    let id = record_and_stop(&h);

    wait_for(&events, |e| match e {
        Event::Warning(w) if w.code == "transcription_failed" => Some(()),
        _ => None,
    });
    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    assert!(h.handle.shared.store.list_segments(&id).unwrap().is_empty());
    assert!(spool_dir(&h).join(id.as_str()).exists());
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(
        meeting.transcript_state,
        followgrid_domain::TranscriptState::Failed
    );
    // No transcript, so the audio is still there for a retention policy to act on later.
    assert!(
        !h.handle
            .shared
            .store
            .list_audio_blobs(&id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_kept_spool_goes_with_the_audio_retention_and_with_the_meeting() {
    let uploads = Uploads::replying(500);
    let h = byok_harness(&uploads);
    configure(&h, Some("whisper-1"));
    let settings = |retention: &str| {
        h.handle
            .dispatch(Command::AudioSettingsSet {
                retention: retention.to_owned(),
                budget_gb: None,
            })
            .unwrap();
    };
    settings("days:1");
    let expiring = record_and_stop(&h);
    crate::testutil::wait_ready(&h, expiring.as_str());
    settings("keep");
    let deleted = record_and_stop(&h);
    crate::testutil::wait_ready(&h, deleted.as_str());
    assert!(spool_dir(&h).join(expiring.as_str()).exists());

    h.clock.advance(2 * 24 * 3_600_000);
    settings("keep");
    assert!(!spool_dir(&h).join(expiring.as_str()).exists());
    assert!(spool_dir(&h).join(deleted.as_str()).exists());
    h.handle
        .dispatch(Command::DeleteMeeting {
            meeting_id: deleted.to_string(),
        })
        .unwrap();
    assert!(!spool_dir(&h).join(deleted.as_str()).exists());
}

#[test]
fn a_call_recorded_without_a_speech_model_is_transcribed_once_one_is_set_up() {
    use followgrid_domain::TranscriptState;
    let uploads = Uploads::replying(200);
    let h = byok_harness(&uploads);
    configure(&h, None);
    let transcribe = |id: &MeetingId| {
        h.handle.dispatch(Command::MeetingTranscribe {
            meeting_id: id.to_string(),
        })
    };
    let separated = record_and_stop(&h);
    crate::testutil::wait_ready(&h, separated.as_str());
    let mixed = record_and_stop(&h);
    crate::testutil::wait_ready(&h, mixed.as_str());
    // Still no engine: refused, and the audio stays.
    assert!(transcribe(&separated).is_err());
    assert!(spool_dir(&h).join(separated.as_str()).exists());

    configure(&h, Some("whisper-1"));
    transcribe(&separated).unwrap();
    crate::testutil::wait_ready(&h, separated.as_str());
    let meeting = h
        .handle
        .shared
        .store
        .get_meeting(&separated)
        .unwrap()
        .unwrap();
    assert_eq!(meeting.transcript_state, TranscriptState::Done);
    assert!(!meeting.voices_mixed);
    let mut sources: Vec<_> = h
        .handle
        .shared
        .store
        .list_segments(&separated)
        .unwrap()
        .iter()
        .map(|s| s.source)
        .collect();
    sources.dedup();
    assert_eq!(sources.len(), 2);
    assert!(!spool_dir(&h).join(separated.as_str()).exists());
    // A transcript is never made twice.
    assert!(transcribe(&separated).is_err());

    // Without its spool, the call is transcribed from the recording, voices mixed.
    std::fs::remove_dir_all(spool_dir(&h).join(mixed.as_str())).unwrap();
    transcribe(&mixed).unwrap();
    crate::testutil::wait_ready(&h, mixed.as_str());
    let meeting = h.handle.shared.store.get_meeting(&mixed).unwrap().unwrap();
    assert_eq!(meeting.transcript_state, TranscriptState::Done);
    assert!(meeting.voices_mixed);
    let segments = h.handle.shared.store.list_segments(&mixed).unwrap();
    assert!(!segments.is_empty());
    assert!(segments.iter().all(|s| s.source == AudioSource::System));
}

#[test]
fn the_local_engine_uses_the_installed_model_and_uploads_nothing() {
    let uploads = Uploads::replying(200);
    let transport = Arc::clone(&uploads);
    let h = harness(false, move |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: tone(),
            system: Signal::Silence,
        });
        a.transport = transport;
        a.stt = Some(Arc::new(followgrid_ai::MockSttProvider::new("local words")));
    });
    configure(&h, Some("whisper-1"));
    // The endpoint can transcribe, but the engine chosen is this machine.
    h.handle
        .dispatch(Command::AiSettingsSet {
            speech_engine: "local".into(),
            summary_engine: "cloud".into(),
            summary_language: "auto".into(),
            base_url: None,
            model: None,
            stt_base_url: None,
            stt_model: None,
        })
        .unwrap();
    let id = record_and_stop(&h);

    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    let segments = h.handle.shared.store.list_segments(&id).unwrap();
    assert!(!segments.is_empty());
    assert!(segments.iter().all(|s| s.text == "local words"));
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(meeting.transcript_engine.as_deref(), Some("local"));
    assert_eq!(uploads.count(), 0);
    assert!(!spool_dir(&h).join(id.as_str()).exists());
}

#[test]
fn without_a_speech_model_the_call_is_spooled_for_later() {
    let uploads = Uploads::replying(200);
    let h = byok_harness(&uploads);
    configure(&h, None);
    let events = h.handle.subscribe();
    let id = start(&h);
    wait_for(&events, |e| match e {
        Event::Warning(w) if w.code == "no_stt_provider" => Some(()),
        _ => None,
    });
    h.handle.dispatch(Command::MeetingStop).unwrap();
    crate::testutil::wait_ready(&h, id.as_str());
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(
        meeting.transcript_state,
        followgrid_domain::TranscriptState::Unavailable
    );
    assert!(
        spool_dir(&h)
            .join(id.as_str())
            .read_dir()
            .unwrap()
            .next()
            .is_some()
    );
    assert_eq!(uploads.count(), 0);
}

#[test]
fn a_meeting_being_transcribed_cannot_be_deleted_and_a_ready_one_can() {
    let uploads = Uploads::replying(200);
    let h = byok_harness(&uploads);
    configure(&h, Some("whisper-1"));
    let id = record_and_stop(&h);
    let delete = || {
        h.handle.dispatch(Command::DeleteMeeting {
            meeting_id: id.to_string(),
        })
    };
    // The worker may already be done, and then the first attempt succeeds.
    if let Err(err) = delete() {
        assert!(
            matches!(
                err,
                crate::DaemonError::InvalidArgument {
                    field: "meeting_id",
                    ..
                }
            ),
            "{err}"
        );
        wait_until("the meeting to be ready", || {
            status(&h, &id) == MeetingStatus::Ready
        });
        delete().unwrap();
    }
    assert!(!spool_dir(&h).join(id.as_str()).exists());
}

#[test]
fn leftover_spool_files_are_removed_at_startup() {
    let uploads = Uploads::replying(200);
    let h = byok_harness(&uploads);
    let Harness { daemon, dir, .. } = h;
    daemon.shutdown().unwrap();

    let leftover = dir.path().join("Followgrid").join("spool").join("m_old");
    std::fs::create_dir_all(&leftover).unwrap();
    std::fs::write(leftover.join("mic.pcm"), [0u8; 64]).unwrap();

    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let adapters = crate::Adapters::production(&paths);
    let restarted = Daemon::start_with(DaemonConfig::new(paths), adapters).unwrap();
    assert!(!leftover.exists());
    restarted.shutdown().unwrap();
}

/// Decodes each chunk after a pause and logs what it was asked for, across daemons.
struct Logging {
    calls: Arc<Mutex<Vec<(String, AudioSource, i64)>>>,
    delay: Duration,
}

impl SttProvider for Logging {
    fn name(&self) -> &'static str {
        "logging"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        std::thread::sleep(self.delay);
        self.calls.lock().unwrap().push((
            request.meeting_id.to_string(),
            request.source,
            request.offset_ms,
        ));
        Ok(vec![TranscriptSegment::new(
            request.meeting_id.clone(),
            request.source,
            request.offset_ms,
            request.offset_ms + 500,
            "words".to_owned(),
            None,
        )?])
    }
}

type Calls = Arc<Mutex<Vec<(String, AudioSource, i64)>>>;

/// A daemon over `dir` whose local model logs into `calls`, with one-second chunks.
fn logging_harness(dir: tempfile::TempDir, calls: &Calls, delay_ms: u64) -> Harness {
    let calls = Arc::clone(calls);
    harness_in(dir, false, move |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: tone(),
            system: tone(),
        });
        a.stt = Some(Arc::new(Logging {
            calls,
            delay: Duration::from_millis(delay_ms),
        }));
        a.chunker = Arc::new(followgrid_ai::FakeChunker {
            chunk_samples: 16_000,
        });
    })
}

/// Waits until the mic channel of a meeting holds `seconds` of audio in the spool.
fn wait_for_spool_seconds(h: &Harness, id: &MeetingId, seconds: u64) {
    let file = spool_dir(h).join(id.as_str()).join("mic.pcm");
    wait_until("spooled seconds", || {
        std::fs::metadata(&file).is_ok_and(|m| m.len() >= seconds * 32_000)
    });
}

fn progress(h: &Harness, id: &MeetingId) -> usize {
    h.handle
        .shared
        .store
        .transcription_progress(id)
        .unwrap()
        .len()
}

#[test]
fn decoded_text_stays_hidden_until_the_whole_run_is_published() {
    let calls = Calls::default();
    let h = logging_harness(tempfile::tempdir().unwrap(), &calls, 20);
    let id = start(&h);
    wait_for_spool_seconds(&h, &id, 10);
    h.handle.dispatch(Command::MeetingStop).unwrap();

    wait_until("a first decoded chunk", || progress(&h, &id) > 0);
    assert_eq!(status(&h, &id), MeetingStatus::Preparing);
    assert!(h.handle.shared.store.list_segments(&id).unwrap().is_empty());
    // The list says how far the run is while it goes, and nothing once it is over.
    let row = listed(&h, &id);
    if row.status == followgrid_protocol::MeetingStatusDto::Preparing {
        let report = row.preparation.expect("a run in flight reports");
        assert!(report.total_ms > 0 && report.done_ms <= report.total_ms);
    }

    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    assert!(!h.handle.shared.store.list_segments(&id).unwrap().is_empty());
    assert_eq!(progress(&h, &id), 0);
    assert!(listed(&h, &id).preparation.is_none());
}

fn listed(h: &Harness, id: &MeetingId) -> followgrid_protocol::MeetingDto {
    let CommandReply::Meetings(meetings) = h
        .handle
        .dispatch(Command::ListMeetings {
            limit: 10,
            offset: 0,
        })
        .unwrap()
    else {
        panic!("expected meetings");
    };
    meetings.into_iter().find(|m| m.id == id.as_str()).unwrap()
}

#[test]
fn a_quit_mid_run_resumes_at_the_next_launch_without_redoing_a_chunk() {
    let calls = Calls::default();
    let h = logging_harness(tempfile::tempdir().unwrap(), &calls, 30);
    let id = start(&h);
    wait_for_spool_seconds(&h, &id, 20);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    wait_until("a first decoded chunk", || progress(&h, &id) > 0);

    let Harness { daemon, dir, .. } = h;
    daemon.shutdown().unwrap();
    let after_quit = calls.lock().unwrap().len();

    let store = followgrid_store::StoreHandle::open_default(
        AppPaths::with_root(dir.path().join("Followgrid")).db_path(),
    )
    .unwrap();
    assert_eq!(
        store.get_meeting(&id).unwrap().unwrap().status,
        MeetingStatus::Preparing
    );
    assert!(store.list_segments(&id).unwrap().is_empty());
    store.shutdown().unwrap();

    let h = logging_harness(dir, &calls, 1);
    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    let log = calls.lock().unwrap().clone();
    assert!(log.len() > after_quit, "the run went on after the restart");
    // Every chunk of every channel was decoded exactly once, across both launches.
    let mut seen: Vec<_> = log
        .iter()
        .map(|(id, source, offset)| format!("{id}/{}/{offset}", source.as_str()))
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), log.len());
    let segments = h.handle.shared.store.list_segments(&id).unwrap();
    assert_eq!(segments.len(), log.len());
    assert!(!spool_dir(&h).join(id.as_str()).exists());
}

#[test]
fn a_preparing_meeting_without_its_audio_keeps_a_failed_transcript_and_a_spooled_one_resumes() {
    let calls = Calls::default();
    let h = logging_harness(tempfile::tempdir().unwrap(), &calls, 1);
    let Harness { daemon, dir, .. } = h;
    daemon.shutdown().unwrap();

    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let store = followgrid_store::StoreHandle::open_default(paths.db_path()).unwrap();
    let meeting = |id: &str, started: i64| {
        let mut m = followgrid_domain::Meeting::start(
            MeetingId::new(id).unwrap(),
            id.to_owned(),
            started,
            followgrid_domain::RetentionPolicy::Keep,
        );
        m.stop(started + 1_000).unwrap();
        m.status = MeetingStatus::Preparing;
        m
    };
    store.upsert_meeting(&meeting("lost", 1_000)).unwrap();
    store.upsert_meeting(&meeting("kept", 2_000)).unwrap();
    store.shutdown().unwrap();
    let spooled = paths.spool_dir().join("kept");
    std::fs::create_dir_all(&spooled).unwrap();
    std::fs::write(spooled.join("mic.pcm"), vec![1u8; 64_000]).unwrap();

    let h = logging_harness(dir, &calls, 1);
    let lost = MeetingId::new("lost").unwrap();
    let kept = MeetingId::new("kept").unwrap();
    wait_until("the meeting without audio to be ready", || {
        status(&h, &lost) == MeetingStatus::Ready
    });
    let lost = h.handle.shared.store.get_meeting(&lost).unwrap().unwrap();
    assert_eq!(
        lost.transcript_state,
        followgrid_domain::TranscriptState::Failed
    );
    wait_until("the spooled meeting to be ready", || {
        status(&h, &kept) == MeetingStatus::Ready
    });
    assert!(
        !h.handle
            .shared
            .store
            .list_segments(&kept)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn what_the_microphone_heard_from_the_speakers_is_not_transcribed_as_the_user() {
    let calls = Calls::default();
    let Harness { daemon, dir, .. } = logging_harness(tempfile::tempdir().unwrap(), &calls, 1);
    daemon.shutdown().unwrap();

    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let store = followgrid_store::StoreHandle::open_default(paths.db_path()).unwrap();
    let id = MeetingId::new("video").unwrap();
    let mut meeting = followgrid_domain::Meeting::start(
        id.clone(),
        "video".to_owned(),
        1_000,
        followgrid_domain::RetentionPolicy::Keep,
    );
    meeting.stop(21_000).unwrap();
    meeting.status = MeetingStatus::Preparing;
    store.upsert_meeting(&meeting).unwrap();
    store.shutdown().unwrap();
    // 20 s of a tone whose loudness changes every 100 ms, five times softer in the microphone.
    let pcm = |gain: f32| -> Vec<u8> {
        (0..320_000_usize)
            .flat_map(|i| {
                let loudness = ((i / 1_600) * 7 % 11) as f32 / 11.0;
                let phase = std::f32::consts::TAU * 600.0 * (i % 16_000) as f32 / 16_000.0;
                ((gain * loudness * phase.sin() * 20_000.0) as i16).to_le_bytes()
            })
            .collect()
    };
    let spooled = paths.spool_dir().join("video");
    std::fs::create_dir_all(&spooled).unwrap();
    std::fs::write(spooled.join("mic.pcm"), pcm(0.2)).unwrap();
    std::fs::write(spooled.join("system.pcm"), pcm(1.0)).unwrap();

    let log = Arc::clone(&calls);
    let h = harness_in(dir, false, move |a| {
        a.stt = Some(Arc::new(Logging {
            calls: log,
            delay: Duration::ZERO,
        }));
        a.chunker = Arc::new(crate::testutil::NonSilentChunker);
    });
    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    let calls = calls.lock().unwrap();
    assert!(!calls.is_empty());
    assert!(calls.iter().all(|call| call.1 == AudioSource::System));
}

#[test]
fn decoding_waits_while_a_meeting_is_recorded_and_calls_run_in_order() {
    let calls = Calls::default();
    let h = logging_harness(tempfile::tempdir().unwrap(), &calls, 20);
    let first = start(&h);
    wait_for_spool_seconds(&h, &first, 20);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    wait_until("a decoded chunk", || !calls.lock().unwrap().is_empty());

    let second = start(&h);
    // A decode already under way may finish; after that nothing advances while recording.
    std::thread::sleep(Duration::from_millis(200));
    let before = calls.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(calls.lock().unwrap().len(), before);
    assert_eq!(status(&h, &first), MeetingStatus::Preparing);

    wait_for_spool_seconds(&h, &second, 5);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    wait_until("both meetings to be ready", || {
        status(&h, &first) == MeetingStatus::Ready && status(&h, &second) == MeetingStatus::Ready
    });
    let log = calls.lock().unwrap().clone();
    let last_first = log.iter().rposition(|c| c.0 == first.as_str()).unwrap();
    let first_second = log.iter().position(|c| c.0 == second.as_str()).unwrap();
    assert!(
        last_first < first_second,
        "the first call finishes before the second starts"
    );
}
