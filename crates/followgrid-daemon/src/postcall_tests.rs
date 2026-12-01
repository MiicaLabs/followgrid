//! BYOK transcription after the call, from per-channel spooled audio.

use crate::config::MockCaptureFactory;
use crate::testutil::{Harness, harness, wait_for};
use crate::{CommandReply, Daemon, DaemonConfig};
use followgrid_audio::capture::mock::Signal;
use followgrid_domain::{
    AudioSource, DomainError, HttpResponse, MeetingId, MeetingStatus, NetworkTransport, Result,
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
            profile: "byok".into(),
            base_url: Some("https://api.example.test/v1".into()),
            model: Some("chat-model".into()),
            stt_model: stt_model.map(Into::into),
        })
        .unwrap();
    h.handle
        .dispatch(Command::AiKeySet {
            api_key: ApiKey::new("sk-secret"),
        })
        .unwrap();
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
fn a_failed_upload_leaves_no_transcript_no_spool_and_a_warning() {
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
    assert!(!spool_dir(&h).join(id.as_str()).exists());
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
fn a_local_model_wins_and_nothing_is_spooled_or_uploaded() {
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
    let events = h.handle.subscribe();
    let id = start(&h);
    wait_for(&events, |e| match e {
        Event::TranscriptDelta(d) => Some(d.text.clone()),
        _ => None,
    });
    h.handle.dispatch(Command::MeetingStop).unwrap();

    assert_eq!(status(&h, &id), MeetingStatus::Ready);
    assert!(!spool_dir(&h).exists());
    assert_eq!(uploads.count(), 0);
}

#[test]
fn without_a_speech_model_nothing_is_spooled() {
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
    assert_eq!(status(&h, &id), MeetingStatus::Ready);
    assert!(!spool_dir(&h).exists());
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
    // The worker may already be done; only a refusal while `processing` is guaranteed.
    if status(&h, &id) == MeetingStatus::Processing {
        assert!(delete().is_err());
    }
    wait_until("the meeting to be ready", || {
        status(&h, &id) == MeetingStatus::Ready
    });
    delete().unwrap();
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
