//! The post-call summary: when it is requested, what is sent and what is stored.

use crate::CommandReply;
use crate::config::MockCaptureFactory;
use crate::testutil::{Harness, harness, wait_for};
use followgrid_audio::capture::mock::Signal;
use followgrid_domain::{HttpResponse, MeetingId, MeetingStatus, NetworkTransport, Result};
use followgrid_os::InMemorySecretStore;
use followgrid_protocol::{ApiKey, Command, Event, MeetingSummaryDto};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TRANSCRIPTION: &str = r#"{"segments":[{"start":0.0,"end":1.5,"text":"we ship friday"}]}"#;
const GOOD: &str = r#"{"overview":"Ship on Friday.","decisions":[{"text":"Ship","citations":["S1"]}],
    "action_items":[{"text":"Nobody cited","citations":["S99"]}],"open_questions":[]}"#;

/// Answers chat requests with `chat` and uploads with a transcript; keeps the chat prompts.
struct Models {
    chat: String,
    prompts: Mutex<Vec<String>>,
}

impl Models {
    fn replying(chat: &str) -> Arc<Self> {
        Arc::new(Self {
            chat: chat.to_owned(),
            prompts: Mutex::default(),
        })
    }

    fn requests(&self) -> usize {
        self.prompts.lock().unwrap().len()
    }
}

impl NetworkTransport for Models {
    fn post_json(&self, _: &str, _: &[(String, String)], body: &str) -> Result<HttpResponse> {
        self.prompts.lock().unwrap().push(body.to_owned());
        let reply = serde_json::json!({"choices": [{"message": {"content": self.chat}}]});
        Ok(HttpResponse {
            status: 200,
            body: reply.to_string(),
        })
    }

    fn post_bytes(&self, _: &str, _: &[(String, String)], _: &[u8]) -> Result<HttpResponse> {
        Ok(HttpResponse {
            status: 200,
            body: TRANSCRIPTION.into(),
        })
    }
}

fn tone() -> Signal {
    Signal::Sine {
        freq_hz: 440.0,
        amplitude: 0.5,
    }
}

/// A daemon whose live speech model hears "we ship friday", unless `live` is off.
fn daemon(models: &Arc<Models>, live: bool) -> Harness {
    let transport = Arc::clone(models);
    harness(false, move |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: tone(),
            system: Signal::Silence,
        });
        a.transport = transport;
        a.secrets = Arc::new(InMemorySecretStore::new());
        if live {
            a.stt = Some(Arc::new(followgrid_ai::MockSttProvider::new(
                "we ship friday",
            )));
        }
    })
}

fn configure(h: &Harness, profile: &str, url: &str, stt_model: Option<&str>) {
    h.handle
        .dispatch(Command::AiSettingsSet {
            profile: profile.into(),
            base_url: Some(url.into()),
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

fn summary(h: &Harness, id: &MeetingId) -> Option<MeetingSummaryDto> {
    let reply = h
        .handle
        .dispatch(Command::MeetingSummaryGet {
            meeting_id: id.to_string(),
        })
        .unwrap();
    match reply {
        CommandReply::MeetingSummary(found) => found,
        other => panic!("unexpected reply: {other:?}"),
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Records a call with the live model until a transcript line exists, then stops it.
fn live_call(h: &Harness) -> MeetingId {
    let events = h.handle.subscribe();
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "call".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    wait_for(&events, |e| match e {
        Event::TranscriptDelta(_) => Some(()),
        _ => None,
    });
    h.handle.dispatch(Command::MeetingStop).unwrap();
    MeetingId::new(m.id).unwrap()
}

#[test]
fn a_live_transcript_is_summarized_with_valid_citations_only() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "byok", "https://api.example.test/v1", None);
    let id = live_call(&h);

    wait_until("the summary", || summary(&h, &id).is_some());
    let stored = summary(&h, &id).unwrap();
    assert_eq!((stored.version, stored.model.as_str()), (1, "chat-model"));
    assert_eq!(stored.overview, "Ship on Friday.");
    assert_eq!(stored.decisions.len(), 1);
    assert_eq!(stored.decisions[0].citations[0].kind, "segment");
    // The entry citing a reference nobody listed is dropped.
    assert!(stored.action_items.is_empty());
    assert!(models.prompts.lock().unwrap()[0].contains("we ship friday"));
}

#[test]
fn an_uploaded_call_is_summarized_once_its_transcript_is_stored() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    configure(&h, "byok", "https://api.example.test/v1", Some("whisper-1"));
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "call".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    let id = MeetingId::new(m.id).unwrap();
    let spooled = h
        .dir
        .path()
        .join("Followgrid")
        .join("spool")
        .join(id.as_str());
    wait_until("spooled audio", || spooled.join("mic.pcm").is_file());
    h.handle.dispatch(Command::MeetingStop).unwrap();

    wait_until("the summary", || summary(&h, &id).is_some());
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(meeting.status, MeetingStatus::Ready);
    assert!(models.prompts.lock().unwrap()[0].contains("we ship friday"));
}

#[test]
fn nothing_is_requested_for_the_local_profile_or_an_empty_meeting() {
    // The local profile never sends a transcript anywhere.
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "local", "https://api.example.test/v1", None);
    let id = live_call(&h);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((models.requests(), summary(&h, &id)), (0, None));

    // A byok profile with no transcript has nothing to summarize.
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    configure(&h, "byok", "https://api.example.test/v1", None);
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "silent".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle.dispatch(Command::MeetingStop).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(models.requests(), 0);
    assert_eq!(summary(&h, &MeetingId::new(m.id).unwrap()), None);
}

#[test]
fn a_bad_reply_leaves_a_warning_and_no_summary() {
    let models = Models::replying("I cannot do that.");
    let h = daemon(&models, true);
    configure(&h, "byok", "https://api.example.test/v1", None);
    let events = h.handle.subscribe();
    let id = live_call(&h);
    wait_for(&events, |e| match e {
        Event::Warning(w) if w.code == "summary_failed" => Some(()),
        _ => None,
    });
    assert_eq!(summary(&h, &id), None);
}

#[test]
fn local_strict_keeps_the_transcript_home_without_a_warning() {
    let models = Models::replying(GOOD);
    let transport = Arc::clone(&models);
    let h = harness(true, move |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: tone(),
            system: Signal::Silence,
        });
        a.transport = transport;
        a.secrets = Arc::new(InMemorySecretStore::new());
        a.stt = Some(Arc::new(followgrid_ai::MockSttProvider::new(
            "we ship friday",
        )));
    });
    configure(&h, "byok", "https://api.example.test/v1", None);
    let id = live_call(&h);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((models.requests(), summary(&h, &id)), (0, None));
    assert!(
        h.handle
            .shared
            .warnings
            .snapshot()
            .iter()
            .all(|w| w.code() != "summary_failed")
    );
}

#[test]
fn the_command_returns_the_latest_version_and_nothing_for_an_unknown_meeting() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    let id = MeetingId::new("m_unknown").unwrap();
    assert_eq!(summary(&h, &id), None);

    let store = &h.handle.shared.store;
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart { title: "x".into() })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let id = MeetingId::new(m.id).unwrap();
    let body = |overview: &str| {
        format!(
            r#"{{"overview":"{overview}","decisions":[],"action_items":[],"open_questions":[]}}"#
        )
    };
    store
        .insert_summary(&id, "a", false, &body("first"))
        .unwrap();
    store
        .insert_summary(&id, "b", true, &body("second"))
        .unwrap();
    let latest = summary(&h, &id).unwrap();
    assert_eq!(
        (latest.version, latest.overview.as_str(), latest.truncated),
        (2, "second", true)
    );

    // A body this build cannot read is an error, not a crash.
    store.insert_summary(&id, "c", false, "not json").unwrap();
    assert!(
        h.handle
            .dispatch(Command::MeetingSummaryGet {
                meeting_id: id.to_string(),
            })
            .is_err()
    );
}

#[test]
fn segments_come_back_in_order_with_their_channel() {
    use followgrid_domain::{AudioSource, TranscriptSegment};
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart { title: "x".into() })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let id = MeetingId::new(m.id).unwrap();
    let line = |source, start, text: &str| {
        TranscriptSegment::new(id.clone(), source, start, start + 500, text, None).unwrap()
    };
    h.handle
        .shared
        .store
        .insert_segments(vec![
            line(AudioSource::System, 2_000, "second"),
            line(AudioSource::Mic, 1_000, "first"),
        ])
        .unwrap();
    let CommandReply::Segments(found) = h
        .handle
        .dispatch(Command::ListSegments {
            meeting_id: id.to_string(),
        })
        .unwrap()
    else {
        panic!("expected segments");
    };
    let seen: Vec<_> = found
        .iter()
        .map(|s| (s.start_ms, s.text.as_str()))
        .collect();
    assert_eq!(seen, [(1_000, "first"), (2_000, "second")]);
    assert_eq!(found[0].source, followgrid_protocol::AudioSourceDto::Mic);
}

#[test]
fn a_meeting_exports_as_markdown_and_a_corrupt_summary_only_costs_the_summary() {
    use followgrid_domain::{AudioSource, HybridNote, TranscriptSegment};
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "Weekly".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let id = MeetingId::new(m.id).unwrap();
    let store = &h.handle.shared.store;
    store
        .insert_segments(vec![
            TranscriptSegment::new(
                id.clone(),
                AudioSource::Mic,
                12_000,
                12_500,
                "we ship friday",
                None,
            )
            .unwrap(),
        ])
        .unwrap();
    store
        .upsert_note(&HybridNote {
            meeting_id: id.clone(),
            timestamp_ms: 65_000,
            doc_json: "{}".into(),
            content_md: "Pricing".into(),
            tag: None,
        })
        .unwrap();
    let export = || {
        let CommandReply::Markdown(text) = h
            .handle
            .dispatch(Command::ExportMarkdown {
                meeting_id: id.to_string(),
            })
            .unwrap()
        else {
            panic!("expected markdown");
        };
        text
    };
    let plain = export();
    assert!(plain.starts_with("# Weekly\n"));
    assert!(!plain.contains("## Summary"));
    assert!(plain.contains(&format!("- [1:05](followgrid://play/{id}?t=65) Pricing")));
    assert!(plain.contains(&format!(
        "[0:12](followgrid://play/{id}?t=12) **You:** we ship friday"
    )));

    let body = r#"{"overview":"Ship Friday.","decisions":[{"text":"Ship","citations":[{"kind":"segment","at_ms":12000}]}],"action_items":[],"open_questions":[]}"#;
    store.insert_summary(&id, "model", false, body).unwrap();
    let with = export();
    assert!(with.contains("## Summary\n\nShip Friday."));
    assert!(with.contains(&format!("- Ship [0:12](followgrid://play/{id}?t=12)")));

    // A newer version this build cannot read leaves the rest of the export intact.
    store
        .insert_summary(&id, "model", false, "not json")
        .unwrap();
    assert_eq!(export(), plain);

    let unknown = h.handle.dispatch(Command::ExportMarkdown {
        meeting_id: "m_nobody".into(),
    });
    assert!(unknown.is_err());
}

#[test]
fn a_meeting_is_saved_into_a_folder_under_a_name_that_stays_inside_it() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "../../evil/name".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let outer = tempfile::tempdir().unwrap();
    let vault = outer.path().join("vault");
    std::fs::create_dir(&vault).unwrap();

    let first = h.handle.export_markdown_to(&m.id, &vault).unwrap();
    let second = h.handle.export_markdown_to(&m.id, &vault).unwrap();
    assert_eq!(first.parent(), Some(vault.as_path()));
    assert!(
        first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with(" evil name.md")
    );
    assert!(
        second
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with(" evil name (2).md")
    );
    let CommandReply::Markdown(expected) = h
        .handle
        .dispatch(Command::ExportMarkdown {
            meeting_id: m.id.clone(),
        })
        .unwrap()
    else {
        panic!("expected markdown");
    };
    assert_eq!(std::fs::read_to_string(&first).unwrap(), expected);
    // Nothing landed beside the folder.
    assert_eq!(std::fs::read_dir(outer.path()).unwrap().count(), 1);

    assert!(h.handle.export_markdown_to("m_nobody", &vault).is_err());
    assert!(h.handle.export_markdown_to("bad id", &vault).is_err());
    assert!(
        h.handle
            .export_markdown_to(&m.id, &outer.path().join("gone"))
            .is_err()
    );
    assert_eq!(std::fs::read_dir(&vault).unwrap().count(), 2);
}
