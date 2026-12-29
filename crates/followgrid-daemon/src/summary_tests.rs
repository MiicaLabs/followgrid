//! The post-call summary: when it is requested, what is sent and what is stored.

use crate::CommandReply;
use crate::config::MockCaptureFactory;
use crate::testutil::{Harness, harness, wait_for};
use followgrid_audio::capture::mock::Signal;
use followgrid_domain::{
    EmbeddingProvider, HttpResponse, MeetingId, MeetingStatus, NetworkTransport, Result,
    SummaryFailure, SummaryState, TranscriptState,
};
use followgrid_os::InMemorySecretStore;
use followgrid_protocol::{
    ApiKey, Command, Event, ExportFormatDto, ExportOptionsDto, MeetingSummaryDto,
};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TRANSCRIPTION: &str = r#"{"segments":[{"start":0.0,"end":1.5,"text":"we ship friday"}]}"#;
const GOOD: &str = r#"{"title":"Friday launch","overview":"Ship on Friday.","decisions":[{"text":"Ship","citations":["S1"]}],
    "action_items":[{"text":"Nobody cited","citations":["S99"]}],"open_questions":[]}"#;

/// Answers chat requests with `chat` and uploads with a transcript; keeps the chat prompts.
struct Models {
    chat: String,
    /// The status chat requests are answered with.
    status: AtomicU16,
    prompts: Mutex<Vec<String>>,
}

impl Models {
    fn replying(chat: &str) -> Arc<Self> {
        Arc::new(Self {
            chat: chat.to_owned(),
            status: AtomicU16::new(200),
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
            status: self.status.load(Ordering::SeqCst),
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
    daemon_with(models, live, None)
}

fn daemon_with(
    models: &Arc<Models>,
    live: bool,
    embedder: Option<Arc<dyn EmbeddingProvider>>,
) -> Harness {
    let transport = Arc::clone(models);
    harness(false, move |a| {
        a.embedder = embedder;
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

/// Saves the endpoint with this summary engine; a speech model also transcribes in the cloud.
fn configure(h: &Harness, summary: &str, url: &str, stt_model: Option<&str>) {
    h.handle
        .dispatch(Command::AiSettingsSet {
            speech_engine: if stt_model.is_some() {
                "cloud"
            } else {
                "local"
            }
            .into(),
            summary_engine: summary.into(),
            summary_language: "auto".into(),
            base_url: Some(url.into()),
            model: Some("chat-model".into()),
            stt_base_url: stt_model.map(|_| url.into()),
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

fn states(h: &Harness, id: &MeetingId) -> (TranscriptState, SummaryState) {
    let meeting = h.handle.shared.store.get_meeting(id).unwrap().unwrap();
    (meeting.transcript_state, meeting.summary_state)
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
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "call".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    crate::testutil::wait_for_spool(h, &m.id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    crate::testutil::wait_ready(h, &m.id);
    MeetingId::new(m.id).unwrap()
}

#[test]
fn a_live_transcript_is_summarized_with_valid_citations_only() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let id = live_call(&h);

    wait_until("the summary", || summary(&h, &id).is_some());
    let stored = summary(&h, &id).unwrap();
    assert_eq!((stored.version, stored.model.as_str()), (1, "chat-model"));
    assert_eq!(stored.overview, "Ship on Friday.");
    assert_eq!(stored.decisions.len(), 1);
    assert_eq!(stored.decisions[0].citations[0].kind, "segment");
    // The entry citing a reference nobody listed is dropped.
    assert!(stored.action_items.is_empty());
    let request: serde_json::Value =
        serde_json::from_str(&models.prompts.lock().unwrap()[0]).unwrap();
    assert!(
        request["messages"][0]["content"]
            .as_str()
            .unwrap()
            .ends_with("Write in the language of the meeting.")
    );
    assert!(
        request["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("we ship friday")
    );
    // The suggested title replaces the one the call started with.
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(meeting.title, "Friday launch");
}

#[test]
fn a_summary_is_written_again_on_request_once_the_call_is_ready() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let id = live_call(&h);
    crate::testutil::wait_ready(&h, id.as_str());
    let again = || {
        h.handle.dispatch(Command::MeetingSummarize {
            meeting_id: id.to_string(),
        })
    };
    let CommandReply::Meeting(m) = again().unwrap() else {
        panic!("expected a meeting");
    };
    assert_eq!(m.status, followgrid_protocol::MeetingStatusDto::Preparing);
    crate::testutil::wait_ready(&h, id.as_str());
    assert_eq!(summary(&h, &id).unwrap().version, 2);
    assert_eq!(states(&h, &id).1, SummaryState::Done);
    assert!(
        h.handle
            .dispatch(Command::MeetingSummarize {
                meeting_id: "m-unknown".into(),
            })
            .is_err()
    );
}

#[test]
fn an_uploaded_call_is_summarized_once_its_transcript_is_stored() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    configure(
        &h,
        "cloud",
        "https://api.example.test/v1",
        Some("whisper-1"),
    );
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

    // `ready` comes once the summary is stored.
    crate::testutil::wait_ready(&h, id.as_str());
    assert!(summary(&h, &id).is_some());
    assert!(models.prompts.lock().unwrap()[0].contains("we ship friday"));
}

#[test]
fn the_summary_is_stored_before_the_meeting_turns_ready_and_each_step_is_announced() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let rx = h.handle.subscribe();
    let id = live_call(&h);

    // No wait: `ready` comes after the summary.
    assert!(summary(&h, &id).is_some());
    assert_eq!(states(&h, &id), (TranscriptState::Done, SummaryState::Done));
    let updates = rx
        .try_iter()
        .filter(|e| matches!(e, Event::MeetingUpdated { meeting_id } if *meeting_id == id.as_str()))
        .count();
    // The transcript, the summary and `ready` are each announced.
    assert!(updates >= 3, "{updates} updates");
}

#[test]
fn nothing_is_requested_for_the_local_profile_or_an_empty_meeting() {
    // The local profile never sends a transcript anywhere.
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "off", "https://api.example.test/v1", None);
    let id = live_call(&h);
    assert_eq!((models.requests(), summary(&h, &id)), (0, None));
    assert_eq!(
        states(&h, &id),
        (TranscriptState::Done, SummaryState::Unavailable)
    );

    // A byok profile with no transcript has nothing to summarize.
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    configure(&h, "cloud", "https://api.example.test/v1", None);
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
    crate::testutil::wait_ready(&h, &m.id);
    assert_eq!(models.requests(), 0);
    let id = MeetingId::new(m.id).unwrap();
    assert_eq!(summary(&h, &id), None);
    // No speech provider: the transcript was never possible, and nothing was left to summarize.
    assert_eq!(
        states(&h, &id),
        (TranscriptState::Unavailable, SummaryState::Empty)
    );
}

#[test]
fn a_bad_reply_leaves_a_warning_and_no_summary() {
    let models = Models::replying("I cannot do that.");
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let events = h.handle.subscribe();
    let id = live_call(&h);
    wait_for(&events, |e| match e {
        Event::Warning(w) if w.code == "summary_failed" => Some(()),
        _ => None,
    });
    assert_eq!(summary(&h, &id), None);
    assert_eq!(
        states(&h, &id),
        (TranscriptState::Done, SummaryState::Failed)
    );
    // Asked twice: the first answer may have been a hiccup.
    assert_eq!(models.requests(), 2);
}

#[test]
fn a_failed_summary_says_why_and_the_next_run_clears_it() {
    let models = Models::replying(GOOD);
    models.status.store(401, Ordering::SeqCst);
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let id = live_call(&h);
    crate::testutil::wait_ready(&h, id.as_str());
    let failure = || {
        h.handle
            .shared
            .store
            .get_meeting(&id)
            .unwrap()
            .unwrap()
            .summary_failure
    };
    assert_eq!(states(&h, &id).1, SummaryState::Failed);
    assert_eq!(failure(), Some(SummaryFailure::Credentials));

    models.status.store(200, Ordering::SeqCst);
    h.handle
        .dispatch(Command::MeetingSummarize {
            meeting_id: id.to_string(),
        })
        .unwrap();
    crate::testutil::wait_ready(&h, id.as_str());
    assert_eq!(states(&h, &id).1, SummaryState::Done);
    assert_eq!(failure(), None);
}

#[test]
fn a_call_without_a_transcript_is_summarized_from_its_notes() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, false);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let CommandReply::Meeting(m) = h
        .handle
        .dispatch(Command::MeetingStart {
            title: "notes only".into(),
        })
        .unwrap()
    else {
        panic!("expected a meeting");
    };
    h.handle
        .dispatch(Command::NoteUpsert {
            meeting_id: m.id.clone(),
            timestamp_ms: Some(0),
            tag: None,
            doc_json: "{\"type\":\"doc\"}".into(),
            content_md: "Ship the beta on Friday".into(),
        })
        .unwrap();
    h.handle.dispatch(Command::MeetingStop).unwrap();
    crate::testutil::wait_ready(&h, &m.id);
    let id = MeetingId::new(m.id).unwrap();
    assert_eq!(models.requests(), 1);
    assert!(models.prompts.lock().unwrap()[0].contains("Ship the beta on Friday"));
    assert!(summary(&h, &id).is_some());
    assert_eq!(
        states(&h, &id),
        (TranscriptState::Unavailable, SummaryState::Done)
    );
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
    configure(&h, "cloud", "https://api.example.test/v1", None);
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
fn an_export_with_options_lists_only_validated_cards_in_the_chosen_language() {
    use followgrid_domain::{
        ActionCard, ActionCardId, ActionKind, ActionOrigin, ActionState, AudioSource,
        TranscriptSegment,
    };
    use followgrid_protocol::{ExportLanguageDto, ExportOptionsDto};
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
            TranscriptSegment::new(id.clone(), AudioSource::Mic, 12_000, 12_500, "hello", None)
                .unwrap(),
        ])
        .unwrap();
    for (n, state, title) in [
        (1, ActionState::Executed, "Sent"),
        (2, ActionState::PendingReview, "Waiting"),
    ] {
        let mut card = ActionCard::new_draft(
            ActionCardId::new(format!("a-{n}")).unwrap(),
            id.clone(),
            ActionKind::LinearIssue,
            ActionOrigin::Ai,
            title,
            "{}",
        );
        card.state = state;
        store.insert_action_card(&card).unwrap();
    }
    let export = |options| {
        let CommandReply::Markdown(text) = h
            .handle
            .dispatch(Command::ExportMarkdown {
                meeting_id: id.to_string(),
                options: Some(options),
            })
            .unwrap()
        else {
            panic!("expected markdown");
        };
        text
    };
    let chosen = export(ExportOptionsDto {
        actions: true,
        transcript: false,
        timestamps: false,
        language: ExportLanguageDto::Fr,
        ..ExportOptionsDto::default()
    });
    assert!(chosen.contains("## Actions validées\n\n- [x] Tâche Linear · Sent\n"));
    assert!(!chosen.contains("Waiting") && !chosen.contains("hello"));
    // Without the switch the cards are not even read into the file.
    let plain = export(ExportOptionsDto::default());
    assert!(!plain.contains("Sent") && plain.contains("**You:** hello"));
}

#[test]
fn a_meeting_saves_as_pdf_and_docx_files_that_keep_their_extension_when_the_name_is_taken() {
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
    let said = followgrid_domain::TranscriptSegment::new(
        MeetingId::new(&m.id).unwrap(),
        followgrid_domain::AudioSource::System,
        12_000,
        12_500,
        "hi 日",
        None,
    )
    .unwrap();
    h.handle.shared.store.insert_segments(vec![said]).unwrap();
    let options = ExportOptionsDto {
        language: followgrid_protocol::ExportLanguageDto::Fr,
        ..ExportOptionsDto::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let save = |format| {
        h.handle
            .export_to(&m.id, dir.path(), options, format)
            .unwrap()
    };
    let (pdf, again) = (save(ExportFormatDto::Pdf), save(ExportFormatDto::Pdf));
    let docx = save(ExportFormatDto::Docx);
    let name = |path: &std::path::Path| path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name(&pdf).ends_with(" Weekly.pdf"));
    assert!(name(&again).ends_with(" Weekly (2).pdf"));
    assert!(name(&docx).ends_with(" Weekly.docx"));
    let (pdf, docx) = (std::fs::read(&pdf).unwrap(), std::fs::read(&docx).unwrap());
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(docx.starts_with(b"PK\x03\x04"));
    // The preview says what the files say: every line of it, and in DOCX nothing else.
    let preview = |format| h.handle.export_preview(&m.id, options, format).unwrap();
    let docx = String::from_utf8_lossy(&docx);
    let lines = preview(ExportFormatDto::Docx);
    for line in &lines {
        assert!(docx.contains(&format!("{}</w:t>", line.text)), "{line:?}");
    }
    assert_eq!(docx.matches("</w:t>").count(), lines.len());
    let said = preview(ExportFormatDto::Pdf).pop().unwrap().text;
    assert_eq!(said, "[0:12] Participants à l'appel: hi ?");
    assert!(String::from_utf8_lossy(&pdf).contains("Participants \\340 l'appel: hi ?"));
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
                options: None,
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
        options: None,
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

    let first = h
        .handle
        .export_to(
            &m.id,
            &vault,
            ExportOptionsDto::default(),
            ExportFormatDto::Md,
        )
        .unwrap();
    let second = h
        .handle
        .export_to(
            &m.id,
            &vault,
            ExportOptionsDto::default(),
            ExportFormatDto::Md,
        )
        .unwrap();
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
            options: None,
        })
        .unwrap()
    else {
        panic!("expected markdown");
    };
    assert_eq!(std::fs::read_to_string(&first).unwrap(), expected);
    // Nothing landed beside the folder.
    assert_eq!(std::fs::read_dir(outer.path()).unwrap().count(), 1);

    assert!(
        h.handle
            .export_to(
                "m_nobody",
                &vault,
                ExportOptionsDto::default(),
                ExportFormatDto::Md
            )
            .is_err()
    );
    assert!(
        h.handle
            .export_to(
                "bad id",
                &vault,
                ExportOptionsDto::default(),
                ExportFormatDto::Md
            )
            .is_err()
    );
    assert!(
        h.handle
            .export_to(
                &m.id,
                &outer.path().join("gone"),
                ExportOptionsDto::default(),
                ExportFormatDto::Md
            )
            .is_err()
    );
    assert_eq!(std::fs::read_dir(&vault).unwrap().count(), 2);
}

/// Gives every text the same vector, so a query is close to every passage whatever its words.
struct Fixed {
    fails: bool,
}

impl EmbeddingProvider for Fixed {
    fn model(&self) -> &str {
        "fixed"
    }
    fn dimensions(&self) -> usize {
        2
    }
    fn embed(&self, _: &str) -> Result<Vec<f32>> {
        if self.fails {
            Err(followgrid_domain::DomainError::Storage("model gone".into()))
        } else {
            Ok(vec![1.0, 0.0])
        }
    }
    fn min_similarity(&self) -> f32 {
        0.5
    }
}

fn passages_of(h: &Harness) -> Vec<String> {
    h.handle
        .shared
        .store
        .search_semantic(&[1.0, 0.0], "fixed", -1.0, 50)
        .unwrap()
        .into_iter()
        .map(|hit| hit.text)
        .collect()
}

fn search(h: &Harness, query: &str) -> Vec<followgrid_protocol::SearchHitDto> {
    let CommandReply::SearchHits(hits) = h
        .handle
        .dispatch(Command::SearchMeetings {
            query: query.into(),
            limit: 10,
        })
        .unwrap()
    else {
        panic!("expected hits");
    };
    hits
}

#[test]
fn a_live_transcript_is_indexed_and_found_by_meaning_not_by_its_words() {
    let models = Models::replying(GOOD);
    let h = daemon_with(&models, true, Some(Arc::new(Fixed { fails: false })));
    let id = live_call(&h);
    wait_until("the passages", || !passages_of(&h).is_empty());
    // The live model repeats its phrase as long as the call runs: one passage of repeats.
    let passages = passages_of(&h);
    assert_eq!(passages.len(), 1);
    assert!(
        passages[0].split(' ').count().is_multiple_of(3)
            && passages[0].starts_with("we ship friday")
    );

    // No word of the query is in the transcript: only the vectors can match.
    let hits = search(&h, "zzz unrelated");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (hits[0].source_type.as_str(), hits[0].meeting_id.as_str()),
        ("semantic", id.as_str())
    );
    assert_eq!(hits[0].title, "call");
    assert!(hits[0].snippet.starts_with("we ship friday"));
    // A blank query searches nothing, and a word that is there still finds its text hit too.
    assert!(search(&h, "   ").is_empty());
    assert!(
        search(&h, "friday")
            .iter()
            .any(|hit| hit.source_type == "transcript")
    );
}

#[test]
fn an_uploaded_call_is_indexed_too() {
    let models = Models::replying(GOOD);
    let h = daemon_with(&models, false, Some(Arc::new(Fixed { fails: false })));
    configure(
        &h,
        "cloud",
        "https://api.example.test/v1",
        Some("whisper-1"),
    );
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
    wait_until("the passages", || !passages_of(&h).is_empty());
    // Both channels carry the same words, and close segments of both channels share a passage.
    let passages = passages_of(&h);
    assert_eq!(passages.len(), 1);
    assert!(passages[0].starts_with("we ship friday"));
}

#[test]
fn without_an_embedder_nothing_is_indexed_and_search_is_full_text_only() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    live_call(&h);
    std::thread::sleep(Duration::from_millis(300));
    assert!(passages_of(&h).is_empty());
    assert!(
        h.handle
            .warnings()
            .iter()
            .all(|w| w.code() != "indexing_failed")
    );
    assert!(search(&h, "zzz unrelated").is_empty());
    assert_eq!(search(&h, "friday")[0].source_type, "transcript");
}

#[test]
fn a_failing_embedder_warns_once_and_leaves_the_call_and_the_search_intact() {
    let models = Models::replying(GOOD);
    let h = daemon_with(&models, true, Some(Arc::new(Fixed { fails: true })));
    let id = live_call(&h);
    wait_until("the warning", || {
        h.handle
            .warnings()
            .iter()
            .any(|w| w.code() == "indexing_failed")
    });
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(meeting.status, MeetingStatus::Ready);
    assert!(!h.handle.shared.store.list_segments(&id).unwrap().is_empty());
    assert!(passages_of(&h).is_empty());
    // The query cannot be embedded either: the full-text hits are still returned.
    assert_eq!(search(&h, "friday")[0].source_type, "transcript");
    assert!(search(&h, "zzz unrelated").is_empty());
}

/// Embeds passages fine but gives a query no direction, which cannot be searched with.
struct BlankQueries;

impl EmbeddingProvider for BlankQueries {
    fn model(&self) -> &str {
        "fixed"
    }
    fn dimensions(&self) -> usize {
        2
    }
    fn embed(&self, _: &str) -> Result<Vec<f32>> {
        Ok(vec![1.0, 0.0])
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
        Ok(vec![0.0, 0.0])
    }
}

#[test]
fn a_query_that_cannot_be_searched_by_meaning_falls_back_to_full_text() {
    let models = Models::replying(GOOD);
    let h = daemon_with(&models, true, Some(Arc::new(BlankQueries)));
    live_call(&h);
    wait_until("the passages", || !passages_of(&h).is_empty());
    let hits = search(&h, "friday");
    assert_eq!(hits[0].source_type, "transcript");
    assert!(hits.iter().all(|hit| hit.source_type != "semantic"));
}

/// Embeds a query only when told to, and says when it has started.
struct Gated {
    started: std::sync::mpsc::Sender<()>,
    release: Mutex<std::sync::mpsc::Receiver<()>>,
}

impl EmbeddingProvider for Gated {
    fn model(&self) -> &str {
        "fixed"
    }
    fn dimensions(&self) -> usize {
        2
    }
    fn embed(&self, _: &str) -> Result<Vec<f32>> {
        Ok(vec![1.0, 0.0])
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
        let _ = self.started.send(());
        let _ = self.release.lock().unwrap().recv();
        Ok(vec![1.0, 0.0])
    }
}

#[test]
fn a_search_waiting_on_its_query_embedding_does_not_hold_up_the_daemon() {
    let (started_tx, started) = std::sync::mpsc::channel();
    let (release_tx, release) = std::sync::mpsc::channel();
    let models = Models::replying(GOOD);
    let h = daemon_with(
        &models,
        false,
        Some(Arc::new(Gated {
            started: started_tx,
            release: Mutex::new(release),
        })),
    );
    let searching = {
        let handle = h.handle.clone();
        std::thread::spawn(move || {
            handle.dispatch(Command::SearchMeetings {
                query: "anything".into(),
                limit: 5,
            })
        })
    };
    started.recv_timeout(Duration::from_secs(5)).unwrap();

    // The search is stuck inside the embedder; another command must still be answered.
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = h.handle.clone();
    std::thread::spawn(move || {
        let _ = tx.send(handle.dispatch(Command::AudioSettingsGet).is_ok());
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));

    release_tx.send(()).unwrap();
    assert!(matches!(
        searching.join().unwrap().unwrap(),
        CommandReply::SearchHits(_)
    ));
}

#[test]
fn an_embedding_model_directory_that_does_not_verify_leaves_semantic_search_off() {
    let dir = tempfile::tempdir().unwrap();
    let paths = followgrid_os::AppPaths::with_root(dir.path().join("Followgrid"));
    assert!(crate::Adapters::production(&paths).embedder.is_none());
    let models = paths.models_dir().join("multilingual-e5-small");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("manifest.json"), "{}").unwrap();
    std::fs::write(models.join("model.onnx"), "not signed").unwrap();
    // The default trust anchor trusts no key, so nothing in the directory is ever loaded.
    assert!(crate::Adapters::production(&paths).embedder.is_none());
}

#[test]
fn a_typed_title_survives_a_new_summary() {
    let models = Models::replying(GOOD);
    let h = daemon(&models, true);
    configure(&h, "cloud", "https://api.example.test/v1", None);
    let id = live_call(&h);
    wait_until("the summary", || summary(&h, &id).is_some());

    let rename = |title: &str| {
        h.handle.dispatch(Command::MeetingRename {
            meeting_id: id.to_string(),
            title: title.into(),
        })
    };
    assert!(rename("   ").is_err());
    let CommandReply::Meeting(renamed) = rename("  Board review ").unwrap() else {
        panic!("expected the meeting");
    };
    assert_eq!(renamed.title, "Board review");

    h.handle
        .dispatch(Command::MeetingSummarize {
            meeting_id: id.to_string(),
        })
        .unwrap();
    wait_until("the second summary", || {
        summary(&h, &id).is_some_and(|s| s.version == 2)
    });
    crate::testutil::wait_ready(&h, &id.to_string());
    let meeting = h.handle.shared.store.get_meeting(&id).unwrap().unwrap();
    assert_eq!(meeting.title, "Board review");
}
