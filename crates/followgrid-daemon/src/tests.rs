use crate::testutil::{Harness, harness, wait_for};
use crate::{CommandReply, Daemon, DaemonConfig, DaemonError, DaemonWarning, LifecycleState};
use followgrid_audio::capture::mock::Signal;
use followgrid_audio::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode};
use followgrid_domain::{
    ActionState, ApprovalSource, AudioSource, DomainError, HttpResponse, MeetingId,
    NetworkTransport,
};
use followgrid_os::{AppPaths, NetworkEvent, PowerEvent};
use followgrid_protocol::{AudioSourceDto, Command, Event, MeetingStatusDto};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::{CaptureFactory, MockCaptureFactory};

fn sine() -> Signal {
    Signal::Sine {
        freq_hz: 440.0,
        amplitude: 0.5,
    }
}

fn tone_harness() -> Harness {
    harness(false, |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: sine(),
            system: sine(),
        });
    })
}

/// Round trip through the loop: everything sent before it has been processed after it.
fn fence(h: &Harness) {
    h.handle.dispatch(Command::AudioTestStop).unwrap();
}

fn start(h: &Harness, title: &str) -> String {
    match h
        .handle
        .dispatch(Command::MeetingStart {
            title: title.to_owned(),
        })
        .unwrap()
    {
        CommandReply::Meeting(m) => m.id,
        other => panic!("unexpected reply {other:?}"),
    }
}

/// Proposes a card through MCP, as an external agent would, and returns its id.
fn propose(h: &Harness, meeting_id: &str) -> String {
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "propose_action_card", "arguments": {
            "meeting_id": meeting_id, "kind": "linear_issue", "title": "Follow up",
            "payload": { "team": "ops" }
        }}
    });
    let response = h
        .handle
        .mcp_server()
        .handle_line(&request.to_string())
        .unwrap();
    response["result"]["structuredContent"]["action_card"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn start_and_shutdown() {
    let h = harness(false, |_| {});
    let handle = h.handle.clone();
    assert_eq!(handle.state(), LifecycleState::Running);
    let root = h.dir.path().join("Followgrid");
    assert!(root.join("followgrid.db").is_file());
    assert!(root.join("blobs/sha256").is_dir());
    let Harness { daemon, .. } = h;
    daemon.shutdown().unwrap();
    assert_eq!(handle.state(), LifecycleState::Stopped);
    assert!(matches!(
        handle.dispatch(Command::AudioTestStop),
        Err(DaemonError::NotRunning(LifecycleState::Stopped))
    ));
}

#[test]
fn dropping_the_daemon_stops_it() {
    let h = harness(false, |_| {});
    let handle = h.handle.clone();
    drop(h.daemon);
    assert_eq!(handle.state(), LifecycleState::Stopped);
}

#[test]
fn start_reports_an_unusable_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("occupied");
    std::fs::write(&file, b"x").unwrap();
    let config = DaemonConfig::new(AppPaths::with_root(file.join("sub")));
    assert!(matches!(Daemon::start(config), Err(DaemonError::Paths(_))));
}

#[test]
fn meeting_lifecycle_commands() {
    let h = tone_harness();
    let events = h.handle.subscribe();
    let id = start(&h, "  Weekly sync  ");
    assert!(h.handle.is_capturing());
    assert_eq!(
        wait_for(&events, |e| match e {
            Event::MeetingStarted { meeting_id } => Some(meeting_id.clone()),
            _ => None,
        }),
        id
    );

    // A second meeting cannot start while one is recording.
    assert!(matches!(
        h.handle.dispatch(Command::MeetingStart {
            title: "again".into()
        }),
        Err(DaemonError::MeetingInProgress(_))
    ));

    h.handle.dispatch(Command::MeetingPause).unwrap();
    assert!(!h.handle.is_capturing());
    h.handle.dispatch(Command::MeetingPause).unwrap();
    assert!(h.handle.is_capturing());

    h.clock.advance(5_000);
    let CommandReply::Meeting(done) = h.handle.dispatch(Command::MeetingStop).unwrap() else {
        panic!("expected a meeting");
    };
    assert_eq!(done.id, id);
    assert_eq!(done.status, MeetingStatusDto::Ready);
    assert_eq!(done.ended_at_ms.unwrap() - done.started_at_ms, 5_000);
    assert!(!h.handle.is_capturing());
    wait_for(&events, |e| {
        matches!(e, Event::MeetingStopped { .. }).then_some(())
    });

    let meetings = h.handle.list_meetings(10).unwrap();
    assert_eq!(meetings.len(), 1);
    assert_eq!(meetings[0].title, "Weekly sync");
    assert!(matches!(
        h.handle.dispatch(Command::MeetingStop),
        Err(DaemonError::NoActiveMeeting)
    ));
    assert!(matches!(
        h.handle.dispatch(Command::MeetingPause),
        Err(DaemonError::NoActiveMeeting)
    ));
}

#[test]
fn rejects_bad_titles() {
    let h = harness(false, |_| {});
    for title in ["", "   ", &"x".repeat(201)] {
        assert!(matches!(
            h.handle.dispatch(Command::MeetingStart {
                title: title.to_owned()
            }),
            Err(DaemonError::InvalidArgument { field: "title", .. })
        ));
    }
}

#[test]
fn notes_and_search() {
    let h = harness(false, |_| {});
    let id = start(&h, "Planning");
    h.handle
        .dispatch(Command::NoteUpsert {
            meeting_id: id.clone(),
            timestamp_ms: 1_500,
            doc_json: "{\"type\":\"doc\"}".into(),
            content_md: "Discuss the quarterly budget".into(),
        })
        .unwrap();
    h.handle.dispatch(Command::MeetingStop).unwrap();

    let CommandReply::SearchHits(hits) = h
        .handle
        .dispatch(Command::SearchMeetings {
            query: "budget".into(),
            limit: 5,
        })
        .unwrap()
    else {
        panic!("expected hits");
    };
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].meeting_id, id);
    assert_eq!(hits[0].source_type, "note");
    assert_eq!(hits[0].timestamp_ms, 1_500);

    let CommandReply::SearchHits(none) = h
        .handle
        .dispatch(Command::SearchMeetings {
            query: "nothing-like-this".into(),
            limit: 5,
        })
        .unwrap()
    else {
        panic!("expected hits");
    };
    assert!(none.is_empty());
}

#[test]
fn note_requires_an_existing_meeting_and_valid_json() {
    let h = harness(false, |_| {});
    let note = |meeting_id: &str, doc: &str| Command::NoteUpsert {
        meeting_id: meeting_id.to_owned(),
        timestamp_ms: 0,
        doc_json: doc.to_owned(),
        content_md: "x".into(),
    };
    assert!(matches!(
        h.handle.dispatch(note("ghost", "{}")),
        Err(DaemonError::NotFound {
            entity: "meeting",
            ..
        })
    ));
    let id = start(&h, "m");
    assert!(matches!(
        h.handle.dispatch(note(&id, "nope")),
        Err(DaemonError::Domain(_))
    ));
    assert!(matches!(
        h.handle.dispatch(note("bad id", "{}")),
        Err(DaemonError::Domain(DomainError::InvalidId(_)))
    ));
}

#[test]
fn approve_and_reject_through_the_state_machine() {
    let h = harness(false, |_| {});
    let events = h.handle.subscribe();
    let meeting = start(&h, "Deal review");
    let approved = propose(&h, &meeting);
    let rejected_id = propose(&h, &meeting);

    let CommandReply::ActionCard(card) = h
        .handle
        .dispatch(Command::ActionApprove {
            action_id: approved.clone(),
        })
        .unwrap()
    else {
        panic!("expected a card");
    };
    assert_eq!(card.state, followgrid_protocol::ActionStateDto::Approved);
    wait_for(&events, |e| match e {
        Event::ActionStateChanged { action_id } if *action_id == approved => Some(()),
        _ => None,
    });

    let CommandReply::ActionCard(card) = h
        .handle
        .dispatch(Command::ActionReject {
            action_id: rejected_id.clone(),
        })
        .unwrap()
    else {
        panic!("expected a card");
    };
    assert_eq!(card.state, followgrid_protocol::ActionStateDto::Rejected);

    // A rejected card cannot be approved afterwards.
    assert!(matches!(
        h.handle.dispatch(Command::ActionApprove {
            action_id: rejected_id
        }),
        Err(DaemonError::Domain(DomainError::InvalidTransition { .. }))
    ));
    assert!(matches!(
        h.handle.dispatch(Command::ActionApprove {
            action_id: "missing".into()
        }),
        Err(DaemonError::NotFound { .. })
    ));
}

#[test]
fn only_the_desktop_ui_can_approve() {
    let h = harness(false, |_| {});
    let meeting = start(&h, "Security");
    let id = propose(&h, &meeting);
    for origin in [ApprovalSource::Mcp, ApprovalSource::Daemon] {
        let err = h
            .handle
            .dispatch_from(
                origin,
                Command::ActionApprove {
                    action_id: id.clone(),
                },
            )
            .unwrap_err();
        assert!(
            matches!(err, DaemonError::Domain(DomainError::ApprovalNotAllowed(_))),
            "{err:?}"
        );
    }
    let card = h.mcp_card(&id);
    assert_eq!(card, ActionState::PendingReview);
    h.handle
        .dispatch(Command::ActionApprove {
            action_id: id.clone(),
        })
        .unwrap();
    assert_eq!(h.mcp_card(&id), ActionState::Approved);
}

impl Harness {
    /// State of a card as an MCP client sees it.
    fn mcp_card(&self, id: &str) -> ActionState {
        let meetings = self.handle.list_meetings(10).unwrap();
        let request = json!({
            "jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": { "name": "get_meeting", "arguments": { "meeting_id": meetings[0].id } }
        });
        let response = self
            .handle
            .mcp_server()
            .handle_line(&request.to_string())
            .unwrap();
        let actions = response["result"]["structuredContent"]["actions"]
            .as_array()
            .unwrap()
            .clone();
        let card = actions.iter().find(|c| c["id"] == id).unwrap();
        ActionState::parse(card["state"].as_str().unwrap()).unwrap()
    }
}

#[test]
fn approval_is_queued_for_dispatch_once() {
    let h = harness(false, |_| {});
    let meeting = start(&h, "Outbox");
    let id = propose(&h, &meeting);
    // A repeated approval (double click, retry after a timeout) is not queued twice.
    for _ in 0..2 {
        let CommandReply::ActionCard(card) = h
            .handle
            .dispatch(Command::ActionApprove {
                action_id: id.clone(),
            })
            .unwrap()
        else {
            panic!("expected a card");
        };
        assert_eq!(card.state, followgrid_protocol::ActionStateDto::Approved);
    }
    let Harness { daemon, dir, .. } = h;
    daemon.shutdown().unwrap();
    let store = followgrid_store::StoreHandle::open_default(
        dir.path().join("Followgrid").join("followgrid.db"),
    )
    .unwrap();
    let pending = store
        .list_outbox(followgrid_store::OutboxState::Pending, 10)
        .unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].entity_id, id);
    assert_eq!(pending[0].target, "linear_issue");
    assert_eq!(
        pending[0].kind,
        followgrid_store::OutboxKind::ActionDispatch
    );
}

#[test]
fn audio_test_emits_levels() {
    let h = tone_harness();
    let events = h.handle.subscribe();
    h.handle
        .dispatch(Command::AudioTestStart {
            source: AudioSourceDto::Mic,
        })
        .unwrap();
    let level = wait_for(&events, |e| match e {
        Event::AudioLevel(l) => Some(l.clone()),
        _ => None,
    });
    assert_eq!(level.source, AudioSourceDto::Mic);
    assert!(level.rms > 0.3 && level.peak <= 0.51, "{level:?}");
    h.handle.dispatch(Command::AudioTestStop).unwrap();
    // The test never counts as a recording.
    assert!(!h.handle.is_capturing());
}

#[test]
fn audio_test_and_meeting_exclude_each_other() {
    let h = tone_harness();
    start(&h, "busy");
    assert!(matches!(
        h.handle.dispatch(Command::AudioTestStart {
            source: AudioSourceDto::System
        }),
        Err(DaemonError::CaptureBusy)
    ));
    h.handle.dispatch(Command::MeetingStop).unwrap();

    h.handle
        .dispatch(Command::AudioTestStart {
            source: AudioSourceDto::System,
        })
        .unwrap();
    // Starting a meeting takes over the input.
    start(&h, "takeover");
    assert!(h.handle.is_capturing());
}

#[test]
fn events_reach_every_subscriber_and_dead_ones_are_dropped() {
    let h = harness(false, |_| {});
    let a = h.handle.subscribe();
    let b = h.handle.subscribe();
    drop(h.handle.subscribe());
    assert_eq!(h.handle.shared.hub.subscriber_count(), 3);

    let id = start(&h, "fanout");
    for rx in [&a, &b] {
        wait_for(rx, |e| match e {
            Event::MeetingStarted { meeting_id } => Some(meeting_id.clone()),
            _ => None,
        });
    }
    assert_eq!(h.handle.shared.hub.subscriber_count(), 2);
    drop(a);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert_eq!(h.handle.shared.hub.subscriber_count(), 1);
    wait_for(&b, |e| {
        matches!(e, Event::MeetingStopped { meeting_id } if *meeting_id == id).then_some(())
    });
}

#[test]
fn sleep_pauses_capture_and_wake_resumes_it() {
    let h = tone_harness();
    start(&h, "lid");
    assert!(h.handle.is_capturing());

    h.handle.power_hub().broadcast(PowerEvent::Sleep);
    fence(&h);
    assert!(!h.handle.is_capturing());

    h.handle.power_hub().broadcast(PowerEvent::Wake);
    fence(&h);
    assert!(h.handle.is_capturing());
}

#[test]
fn wake_does_not_undo_a_user_pause() {
    let h = tone_harness();
    start(&h, "manual");
    h.handle.dispatch(Command::MeetingPause).unwrap();
    h.handle.power_hub().broadcast(PowerEvent::Sleep);
    h.handle.power_hub().broadcast(PowerEvent::Wake);
    fence(&h);
    assert!(!h.handle.is_capturing());
    h.handle.dispatch(Command::MeetingPause).unwrap();
    assert!(h.handle.is_capturing());
}

#[test]
fn sleep_without_a_meeting_is_harmless() {
    let h = harness(false, |_| {});
    h.handle.power_hub().broadcast(PowerEvent::Sleep);
    h.handle.power_hub().broadcast(PowerEvent::Wake);
    fence(&h);
    assert!(!h.handle.is_capturing());
}

#[test]
fn network_events_are_tracked() {
    let h = harness(false, |_| {});
    assert_eq!(h.handle.network_online(), None);
    h.handle.network_hub().broadcast(NetworkEvent::Offline);
    fence(&h);
    assert_eq!(h.handle.network_online(), Some(false));
    h.handle.network_hub().broadcast(NetworkEvent::Online);
    fence(&h);
    assert_eq!(h.handle.network_online(), Some(true));
}

struct Unimplemented;

impl AudioCapture for Unimplemented {
    fn start(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::NotImplemented { backend: "stub" })
    }
    fn stop(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::NotRunning)
    }
    fn is_running(&self) -> bool {
        false
    }
    fn sources(&self) -> &[AudioSource] {
        &[]
    }
    fn next_frame(&mut self, _: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        Err(CaptureError::NotRunning)
    }
}

struct StubFactory;

impl CaptureFactory for StubFactory {
    fn create(&self, _: CaptureConfig, _: CaptureMode) -> Box<dyn AudioCapture> {
        Box::new(Unimplemented)
    }
}

struct DeniedFactory;

struct Denied;

impl AudioCapture for Denied {
    fn start(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::PermissionDenied)
    }
    fn stop(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::NotRunning)
    }
    fn is_running(&self) -> bool {
        false
    }
    fn sources(&self) -> &[AudioSource] {
        &[]
    }
    fn next_frame(&mut self, _: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        Err(CaptureError::NotRunning)
    }
}

impl CaptureFactory for DeniedFactory {
    fn create(&self, _: CaptureConfig, _: CaptureMode) -> Box<dyn AudioCapture> {
        Box::new(Denied)
    }
}

#[test]
fn stub_backend_falls_back_to_the_mock_with_a_warning() {
    let h = harness(false, |a| a.capture = Arc::new(StubFactory));
    start(&h, "fallback");
    assert!(h.handle.is_capturing());
    assert!(matches!(
        h.handle.warnings().as_slice(),
        [.., DaemonWarning::CaptureFallback { .. }]
    ));
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

fn warning_code(e: &Event) -> Option<String> {
    match e {
        Event::Warning(w) => Some(w.code.clone()),
        _ => None,
    }
}

#[test]
fn fallback_is_published_as_a_warning_event() {
    let h = harness(false, |a| a.capture = Arc::new(StubFactory));
    let events = h.handle.subscribe();
    start(&h, "fallback");
    assert_eq!(wait_for(&events, warning_code), "capture_fallback");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    start(&h, "again");
    // Stored once, published again for the second meeting.
    assert_eq!(wait_for(&events, warning_code), "capture_fallback");
    let stored = h.handle.warnings();
    assert_eq!(
        stored
            .iter()
            .filter(|w| matches!(w, DaemonWarning::CaptureFallback { .. }))
            .count(),
        1
    );
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

#[test]
fn simulated_capture_is_published_as_a_warning_event() {
    let h = tone_harness();
    let events = h.handle.subscribe();
    start(&h, "simulated");
    assert_eq!(wait_for(&events, warning_code), "capture_simulated");
    assert!(
        h.handle
            .warnings()
            .contains(&DaemonWarning::CaptureSimulated)
    );
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

#[test]
fn permission_denied_is_a_typed_error_and_leaves_no_meeting() {
    let h = harness(false, |a| a.capture = Arc::new(DeniedFactory));
    let err = h
        .handle
        .dispatch(Command::MeetingStart { title: "x".into() })
        .unwrap_err();
    assert!(matches!(
        err,
        DaemonError::Capture(CaptureError::PermissionDenied)
    ));
    assert!(h.handle.list_meetings(10).unwrap().is_empty());
    assert!(!h.handle.is_capturing());
}

#[derive(Default)]
struct CountingTransport(AtomicUsize);

impl NetworkTransport for CountingTransport {
    fn post_json(
        &self,
        _: &str,
        _: &[(String, String)],
        _: &str,
    ) -> followgrid_domain::Result<HttpResponse> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(HttpResponse {
            status: 200,
            body: "{}".into(),
        })
    }
}

#[test]
fn local_strict_blocks_outbound_requests() {
    let inner = Arc::new(CountingTransport::default());
    let h = harness(true, |a| a.transport = inner.clone());
    assert!(h.handle.local_strict());
    let err = h
        .handle
        .transport()
        .post_json("https://example.invalid", &[], "{}")
        .unwrap_err();
    assert_eq!(err, DomainError::LocalStrictViolation);
    assert_eq!(inner.0.load(Ordering::SeqCst), 0);

    // The policy is read per call, so the toggle applies immediately.
    h.handle.set_local_strict(false);
    h.handle
        .transport()
        .post_json("https://example.invalid", &[], "{}")
        .unwrap();
    assert_eq!(inner.0.load(Ordering::SeqCst), 1);
    h.handle.set_local_strict(true);
    assert!(
        h.handle
            .transport()
            .post_json("https://example.invalid", &[], "{}")
            .is_err()
    );
    assert_eq!(inner.0.load(Ordering::SeqCst), 1);
}

#[test]
fn shutdown_closes_an_open_meeting() {
    let h = tone_harness();
    let id = start(&h, "interrupted");
    let Harness { daemon, dir, .. } = h;
    daemon.shutdown().unwrap();

    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let store = followgrid_store::StoreHandle::open_default(paths.db_path()).unwrap();
    let saved = store
        .get_meeting(&MeetingId::new(id).unwrap())
        .unwrap()
        .unwrap();
    assert_ne!(saved.status, followgrid_domain::MeetingStatus::Recording);
    assert!(saved.ended_at_ms.is_some());
}

#[test]
fn transcribes_captured_audio_when_a_provider_is_configured() {
    let h = harness(false, |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: sine(),
            system: Signal::Silence,
        });
        a.stt = Some(Arc::new(followgrid_ai::MockSttProvider::new("hello world")));
    });
    let events = h.handle.subscribe();
    let id = start(&h, "stt");
    let delta = wait_for(&events, |e| match e {
        Event::TranscriptDelta(d) if d.source == AudioSourceDto::Mic => Some(d.clone()),
        _ => None,
    });
    assert_eq!(delta.text, "hello world");
    assert_eq!(delta.meeting_id, id);
    assert!(delta.is_final);
    h.handle.dispatch(Command::MeetingStop).unwrap();

    let CommandReply::SearchHits(hits) = h
        .handle
        .dispatch(Command::SearchMeetings {
            query: "hello".into(),
            limit: 5,
        })
        .unwrap()
    else {
        panic!("expected hits");
    };
    assert!(hits.iter().any(|hit| hit.source_type == "transcript"));
}

#[test]
fn replies_serialize_with_a_kind_tag() {
    assert_eq!(
        serde_json::to_value(CommandReply::Ack).unwrap(),
        json!({ "kind": "ack" })
    );
    let value = serde_json::to_value(CommandReply::SearchHits(Vec::new())).unwrap();
    assert_eq!(value, json!({ "kind": "search_hits", "data": [] }));
    let _: Value = value;
}

#[test]
fn handle_is_send_sync_static() {
    fn check<T: Send + Sync + 'static>() {}
    check::<crate::DaemonHandle>();
    check::<crate::DaemonError>();
}

fn list_ids(h: &Harness, limit: u32, offset: u32) -> Vec<String> {
    let CommandReply::Meetings(meetings) = h
        .handle
        .dispatch(Command::ListMeetings { limit, offset })
        .unwrap()
    else {
        panic!("expected meetings");
    };
    meetings.into_iter().map(|m| m.id).collect()
}

#[test]
fn list_commands_page_newest_first() {
    let h = harness(false, |_| {});
    let mut ids = Vec::new();
    for title in ["one", "two", "three"] {
        h.clock.advance(1_000);
        ids.push(start(&h, title));
        h.handle.dispatch(Command::MeetingStop).unwrap();
    }
    ids.reverse();
    assert_eq!(list_ids(&h, 2, 0), ids[..2]);
    assert_eq!(list_ids(&h, 2, 2), ids[2..]);
    assert_eq!(list_ids(&h, u32::MAX, 0), ids);

    let newest = &ids[0];
    let first = propose(&h, newest);
    h.clock.advance(1_000);
    let second = propose(&h, newest);
    let CommandReply::ActionCards(cards) = h
        .handle
        .dispatch(Command::ListActionCards {
            meeting_id: newest.clone(),
        })
        .unwrap()
    else {
        panic!("expected cards");
    };
    let listed: Vec<_> = cards.iter().map(|c| c.id.clone()).collect();
    assert_eq!(listed, [second, first]);
    assert!(matches!(
        h.handle.dispatch(Command::ListActionCards {
            meeting_id: "bad id".into()
        }),
        Err(DaemonError::Domain(DomainError::InvalidId(_)))
    ));
}

#[test]
fn delete_meeting_erases_what_it_owns() {
    let h = harness(false, |_| {});
    let id = start(&h, "Erase me");
    let delete = |id: &str| {
        h.handle.dispatch(Command::DeleteMeeting {
            meeting_id: id.to_owned(),
        })
    };
    // A meeting being recorded cannot be erased.
    assert!(matches!(
        delete(&id),
        Err(DaemonError::InvalidArgument {
            field: "meeting_id",
            ..
        })
    ));
    h.handle.dispatch(Command::MeetingStop).unwrap();

    h.handle
        .dispatch(Command::NoteUpsert {
            meeting_id: id.clone(),
            timestamp_ms: 12_000,
            doc_json: "{}".into(),
            content_md: "confidential figures".into(),
        })
        .unwrap();
    let card = propose(&h, &id);
    h.handle
        .dispatch(Command::ActionApprove { action_id: card })
        .unwrap();

    let CommandReply::MeetingDeleted(summary) = delete(&id).unwrap() else {
        panic!("expected a deletion summary");
    };
    assert_eq!(
        (summary.notes, summary.action_cards, summary.outbox_entries),
        (1, 1, 1)
    );
    assert!(list_ids(&h, 10, 0).is_empty());
    let CommandReply::SearchHits(hits) = h
        .handle
        .dispatch(Command::SearchMeetings {
            query: "confidential".into(),
            limit: 5,
        })
        .unwrap()
    else {
        panic!("expected hits");
    };
    assert!(hits.is_empty());
    assert!(matches!(
        delete(&id),
        Err(DaemonError::NotFound {
            entity: "meeting",
            ..
        })
    ));
}

#[cfg(unix)]
#[test]
fn data_directory_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let h = harness(false, |_| {});
    let root = h.dir.path().join("Followgrid");
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&root.join("followgrid.db")), 0o600);
}

#[test]
fn a_second_daemon_on_the_same_directory_is_refused_until_the_first_stops() {
    let h = harness(false, |_| {});
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid"));
    let start = || {
        Daemon::start_with(
            DaemonConfig::new(paths.clone()),
            crate::Adapters::production(&paths),
        )
    };

    assert!(matches!(start(), Err(DaemonError::AlreadyRunning)));

    h.daemon.shutdown().unwrap();
    start()
        .expect("the lock is released with the first daemon")
        .shutdown()
        .unwrap();
}

#[test]
fn a_caller_that_holds_the_lock_can_start_without_taking_it() {
    let h = harness(false, |_| {});
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid-other"));
    let _held = followgrid_os::InstanceLock::acquire(paths.root()).unwrap();
    let mut config = DaemonConfig::new(paths.clone());
    config.instance_lock = false;
    Daemon::start_with(config, crate::Adapters::production(&paths))
        .expect("the caller already owns the directory")
        .shutdown()
        .unwrap();
}
