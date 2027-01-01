use crate::testutil::{Harness, harness, wait_for};
use crate::{CommandReply, Daemon, DaemonConfig, DaemonError, DaemonWarning, LifecycleState};
use followgrid_audio::capture::mock::Signal;
use followgrid_audio::{
    AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode, DeviceEvent,
};
use followgrid_domain::{
    ActionState, ApprovalSource, AudioSource, DomainError, HttpResponse, MeetingId,
    NetworkTransport,
};
use followgrid_os::{
    AppPaths, FixedPermissionChecker, NetworkEvent, PermissionKind, PermissionStatus, Platform,
    PowerEvent, settings_url,
};
use followgrid_protocol::{
    AudioSourceDto, Command, Event, MeetingStatusDto, PermissionKindDto, PermissionStatusDto,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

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
fn pausing_and_resuming_announce_the_user_pause() {
    let h = tone_harness();
    let events = h.handle.subscribe();
    assert!(matches!(
        h.handle.dispatch(Command::MeetingPause),
        Err(DaemonError::NoActiveMeeting)
    ));
    let id = start(&h, "pausable");
    for expected in [true, false] {
        h.handle.dispatch(Command::MeetingPause).unwrap();
        wait_for(&events, |e| match e {
            Event::MeetingPaused { meeting_id, paused }
                if *meeting_id == id && *paused == expected =>
            {
                Some(())
            }
            _ => None,
        });
    }
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

#[test]
fn capture_get_reports_the_running_meeting_and_its_pause() {
    let h = tone_harness();
    let capture = || match h.handle.dispatch(Command::CaptureGet).unwrap() {
        CommandReply::Capture(capture) => capture,
        other => panic!("expected a capture, got {other:?}"),
    };
    assert_eq!(capture(), None);
    let id = start(&h, "reopened");
    let running = capture().expect("a running meeting");
    assert_eq!(
        (running.meeting.id.as_str(), running.paused),
        (id.as_str(), false)
    );
    h.handle.dispatch(Command::MeetingPause).unwrap();
    assert!(capture().expect("a paused meeting").paused);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert_eq!(capture(), None);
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
            Event::MeetingStarted { meeting_id, title } => {
                Some((meeting_id.clone(), title.clone()))
            }
            _ => None,
        }),
        (id.clone(), "Weekly sync".to_owned())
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
    // The worker takes every call, if only to summarize its notes.
    assert_eq!(done.status, MeetingStatusDto::Preparing);
    assert_eq!(done.ended_at_ms.unwrap() - done.started_at_ms, 5_000);
    assert!(!h.handle.is_capturing());
    wait_for(&events, |e| {
        matches!(e, Event::MeetingStopped { .. }).then_some(())
    });

    let meetings = h.meetings();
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
            timestamp_ms: Some(1_500),
            tag: None,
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
        timestamp_ms: Some(0),
        tag: None,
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
        let meetings = self.meetings();
        let request = json!({
            "jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": { "name": "get_meeting", "arguments": { "meeting_id": meetings[0].id.as_str() } }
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
            source: Some(AudioSourceDto::Mic),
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
fn audio_test_without_a_source_meters_both_streams() {
    let h = tone_harness();
    let events = h.handle.subscribe();
    h.handle
        .dispatch(Command::AudioTestStart { source: None })
        .unwrap();
    let mut seen = Vec::new();
    while seen.len() < 2 {
        let source = wait_for(&events, |e| match e {
            Event::AudioLevel(l) if l.rms > 0.3 => Some(l.source),
            _ => None,
        });
        if !seen.contains(&source) {
            seen.push(source);
        }
    }
    assert!(seen.contains(&AudioSourceDto::Mic) && seen.contains(&AudioSourceDto::System));
    h.handle.dispatch(Command::AudioTestStop).unwrap();
}

#[test]
fn permissions_get_returns_the_injected_statuses() {
    let h = harness(false, |a| {
        a.permissions = Arc::new(
            FixedPermissionChecker::default()
                .with(PermissionKind::Microphone, PermissionStatus::Denied)
                .with(PermissionKind::SystemAudio, PermissionStatus::Granted),
        );
    });
    let CommandReply::Permissions(list) = h.handle.dispatch(Command::PermissionsGet).unwrap()
    else {
        panic!("expected permissions");
    };
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].kind, PermissionKindDto::Microphone);
    assert_eq!(list[0].status, PermissionStatusDto::Denied);
    assert_eq!(list[1].kind, PermissionKindDto::SystemAudio);
    assert_eq!(list[1].status, PermissionStatusDto::Granted);
    assert_eq!(
        list[0].settings_url.as_deref(),
        settings_url(Platform::current(), PermissionKind::Microphone)
    );
}

#[test]
fn permission_settings_open_hands_the_fixed_url_to_the_opener() {
    let opened = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&opened);
    let h = harness(false, |a| {
        a.open_url = Arc::new(move |url| {
            sink.lock().unwrap().push(url.to_owned());
            Ok(())
        });
    });
    let result = h.handle.dispatch(Command::PermissionSettingsOpen {
        kind: PermissionKindDto::Microphone,
    });
    match settings_url(Platform::current(), PermissionKind::Microphone) {
        Some(url) => {
            assert!(matches!(result, Ok(CommandReply::Ack)));
            assert_eq!(*opened.lock().unwrap(), vec![url.to_owned()]);
        }
        None => {
            assert!(matches!(result, Err(DaemonError::NoSettingsPane)));
            assert!(opened.lock().unwrap().is_empty());
        }
    }
}

#[test]
fn audio_test_and_meeting_exclude_each_other() {
    let h = tone_harness();
    start(&h, "busy");
    assert!(matches!(
        h.handle.dispatch(Command::AudioTestStart {
            source: Some(AudioSourceDto::System)
        }),
        Err(DaemonError::CaptureBusy)
    ));
    h.handle.dispatch(Command::MeetingStop).unwrap();

    h.handle
        .dispatch(Command::AudioTestStart {
            source: Some(AudioSourceDto::System),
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
            Event::MeetingStarted { meeting_id, .. } => Some(meeting_id.clone()),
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

/// Lists one app, "present", and records it; the app "gone" has no audio process.
struct AppFactory;

struct AppGone;

impl AudioCapture for AppGone {
    fn start(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::AppNotRunning)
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

impl CaptureFactory for AppFactory {
    fn create(&self, config: CaptureConfig, mode: CaptureMode) -> Box<dyn AudioCapture> {
        self.create_for(config, mode, None)
    }

    fn create_for(
        &self,
        config: CaptureConfig,
        mode: CaptureMode,
        app: Option<&str>,
    ) -> Box<dyn AudioCapture> {
        if app == Some("gone") {
            return Box::new(AppGone);
        }
        let silence = followgrid_audio::capture::mock::Signal::Silence;
        Box::new(followgrid_audio::capture::mock::MockCapture::new(
            config, mode, silence, silence,
        ))
    }

    fn apps(&self) -> Vec<followgrid_audio::AudioApp> {
        vec![followgrid_audio::AudioApp {
            id: "present".into(),
            name: "Present".into(),
        }]
    }
}

fn audio_apps(h: &Harness) -> followgrid_protocol::AudioAppsDto {
    let CommandReply::AudioApps(apps) = h.handle.dispatch(Command::AudioAppsGet).unwrap() else {
        panic!("expected the apps");
    };
    apps
}

#[test]
fn the_chosen_app_is_stored_listed_and_required_to_start() {
    let h = harness(false, |a| a.capture = Arc::new(AppFactory));
    let apps = audio_apps(&h);
    assert_eq!(apps.apps.len(), 1);
    assert_eq!(apps.selected, None);

    let choose = |app: Option<&str>| Command::AudioAppSet {
        app: app.map(str::to_owned),
    };
    h.handle.dispatch(choose(Some("  gone "))).unwrap();
    assert_eq!(audio_apps(&h).selected.as_deref(), Some("gone"));
    let err = h
        .handle
        .dispatch(Command::MeetingStart { title: "x".into() })
        .unwrap_err();
    assert!(matches!(
        err,
        DaemonError::Capture(CaptureError::AppNotRunning)
    ));
    assert!(h.meetings().is_empty());
    assert!(!h.handle.is_capturing());

    // An app that is there records; back to the whole system, the same start works too.
    h.handle.dispatch(choose(Some("present"))).unwrap();
    start(&h, "one app");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    h.handle.dispatch(choose(None)).unwrap();
    assert_eq!(audio_apps(&h).selected, None);
    start(&h, "whole system");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    // The meeting keeps the app's name, not its id; the whole system names none.
    let by_title = |title: &str| h.meetings().into_iter().find(|m| m.title == title).unwrap();
    assert_eq!(by_title("one app").capture_app.as_deref(), Some("Present"));
    assert_eq!(by_title("whole system").capture_app, None);
}

#[test]
fn an_empty_or_oversized_app_id_is_refused() {
    let h = harness(false, |a| a.capture = Arc::new(AppFactory));
    for app in ["".to_owned(), "   ".to_owned(), "x".repeat(300)] {
        assert!(matches!(
            h.handle.dispatch(Command::AudioAppSet { app: Some(app) }),
            Err(DaemonError::InvalidArgument { field: "app", .. })
        ));
    }
    assert_eq!(audio_apps(&h).selected, None);
}

#[test]
fn stub_backend_falls_back_to_the_mock_with_a_warning() {
    let h = harness(false, |a| a.capture = Arc::new(StubFactory));
    start(&h, "fallback");
    assert!(h.handle.is_capturing());
    assert!(
        h.handle
            .warnings()
            .iter()
            .any(|w| matches!(w, DaemonWarning::CaptureFallback { .. }))
    );
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

fn warning_code(e: &Event) -> Option<String> {
    match e {
        Event::Warning(w) => Some(w.code.clone()),
        _ => None,
    }
}

/// Waits for a warning with this code, skipping the others a meeting start may also raise.
fn wait_for_warning(events: &std::sync::mpsc::Receiver<Event>, code: &str) {
    wait_for(events, |e| warning_code(e).filter(|c| c == code));
}

#[test]
fn fallback_is_published_as_a_warning_event() {
    let h = harness(false, |a| a.capture = Arc::new(StubFactory));
    let events = h.handle.subscribe();
    start(&h, "fallback");
    wait_for_warning(&events, "capture_fallback");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    start(&h, "again");
    // Stored once, published again for the second meeting.
    wait_for_warning(&events, "capture_fallback");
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
    assert!(h.meetings().is_empty());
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
    h.handle.set_local_strict(false).unwrap();
    h.handle
        .transport()
        .post_json("https://example.invalid", &[], "{}")
        .unwrap();
    assert_eq!(inner.0.load(Ordering::SeqCst), 1);
    h.handle.set_local_strict(true).unwrap();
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
    let id = start(&h, "stt");
    crate::testutil::wait_for_spool(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    crate::testutil::wait_ready(&h, &id);
    let segments = h
        .handle
        .shared
        .store
        .list_segments(&followgrid_domain::MeetingId::new(&id).unwrap())
        .unwrap();
    assert!(
        segments
            .iter()
            .any(|s| s.source == AudioSource::Mic && s.text == "hello world")
    );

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

/// Deletes a stopped meeting; the daemon refuses while it is still being prepared.
fn delete_when_ready(h: &Harness, id: &str) -> CommandReply {
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match h.handle.dispatch(Command::DeleteMeeting {
            meeting_id: id.to_owned(),
        }) {
            Ok(reply) => return reply,
            Err(err) => assert!(Instant::now() < deadline, "{err}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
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
    let search = |query: &str| {
        let CommandReply::SearchHits(hits) = h
            .handle
            .dispatch(Command::SearchMeetings {
                query: query.into(),
                limit: 5,
            })
            .unwrap()
        else {
            panic!("expected hits");
        };
        hits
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
            timestamp_ms: Some(12_000),
            tag: None,
            doc_json: "{}".into(),
            content_md: "confidential figures".into(),
        })
        .unwrap();
    let card = propose(&h, &id);
    h.handle
        .dispatch(Command::ActionApprove { action_id: card })
        .unwrap();

    // The title and the note are both searchable until the meeting goes.
    assert_eq!(search("erase")[0].source_type, "title");
    assert_eq!(search("confidential")[0].source_type, "note");

    let CommandReply::MeetingDeleted(summary) = delete_when_ready(&h, &id) else {
        panic!("expected a deletion summary");
    };
    assert_eq!(
        (summary.notes, summary.action_cards, summary.outbox_entries),
        (1, 1, 1)
    );
    assert!(list_ids(&h, 10, 0).is_empty());
    assert!(search("confidential").is_empty());
    assert!(search("erase").is_empty());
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

#[test]
fn a_meeting_left_recording_by_a_crash_is_failed_at_startup() {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    paths.ensure_dirs().unwrap();
    let store = followgrid_store::StoreHandle::open(
        paths.db_path(),
        followgrid_store::StoreOptions::default(),
    )
    .unwrap();
    let meeting = followgrid_domain::Meeting::start(
        MeetingId::new("m-crashed").unwrap(),
        "crashed",
        1_000,
        followgrid_domain::RetentionPolicy::Keep,
    );
    store.upsert_meeting(&meeting).unwrap();
    store.shutdown().unwrap();

    let daemon = Daemon::start_with(
        DaemonConfig::new(paths.clone()),
        crate::Adapters::production(&paths),
    )
    .unwrap();
    let CommandReply::Meetings(meetings) = daemon
        .handle()
        .dispatch(Command::ListMeetings {
            limit: 10,
            offset: 0,
        })
        .unwrap()
    else {
        panic!("expected meetings");
    };
    assert_eq!(meetings[0].status, MeetingStatusDto::Failed);
    daemon.shutdown().unwrap();
}

#[test]
fn startup_removes_stale_tmp_files_and_old_orphan_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    paths.ensure_dirs().unwrap();
    let blobs = followgrid_store::FsBlobStore::new(paths.root());
    let hash = blobs.put_blob(b"orphaned audio").unwrap();
    let orphan = blobs.blob_path(&hash).unwrap();
    let tmp = orphan.with_extension("tmp");
    std::fs::write(&tmp, b"half written").unwrap();
    // Older than the sweep's grace period, which spares files that may not be registered yet.
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&orphan)
        .unwrap()
        .set_modified(old)
        .unwrap();

    let daemon = Daemon::start_with(
        DaemonConfig::new(paths.clone()),
        crate::Adapters::production(&paths),
    )
    .unwrap();
    assert!(!orphan.exists());
    assert!(!tmp.exists());
    daemon.shutdown().unwrap();
}

/// A capture that records nothing and reports the device events it is given.
struct Scripted {
    running: bool,
    events: Arc<Mutex<Vec<DeviceEvent>>>,
}

impl AudioCapture for Scripted {
    fn start(&mut self) -> Result<(), CaptureError> {
        self.running = true;
        Ok(())
    }
    fn stop(&mut self) -> Result<(), CaptureError> {
        self.running = false;
        Ok(())
    }
    fn is_running(&self) -> bool {
        self.running
    }
    fn sources(&self) -> &[AudioSource] {
        &[AudioSource::Mic, AudioSource::System]
    }
    fn next_frame(&mut self, _: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        Ok(None)
    }
    fn poll_devices(&mut self, _: Instant) -> Vec<DeviceEvent> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }
}

struct ScriptedFactory(Arc<Mutex<Vec<DeviceEvent>>>);

impl CaptureFactory for ScriptedFactory {
    fn create(&self, _: CaptureConfig, _: CaptureMode) -> Box<dyn AudioCapture> {
        Box::new(Scripted {
            running: false,
            events: self.0.clone(),
        })
    }
}

#[test]
fn the_latest_lost_or_restored_state_of_a_source_replaces_the_stored_one() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let h = harness(false, |a| {
        a.capture = Arc::new(ScriptedFactory(events.clone()))
    });
    let subscription = h.handle.subscribe();
    start(&h, "device change");
    // No speech model is installed in the test harness, and the meeting says so.
    assert_eq!(wait_for(&subscription, warning_code), "no_stt_provider");

    events
        .lock()
        .unwrap()
        .push(DeviceEvent::Lost(AudioSource::Mic));
    assert_eq!(wait_for(&subscription, warning_code), "capture_source_lost");
    events
        .lock()
        .unwrap()
        .push(DeviceEvent::Restored(AudioSource::Mic));
    assert_eq!(
        wait_for(&subscription, warning_code),
        "capture_source_restored"
    );

    let stored = h.handle.warnings();
    assert!(!stored.contains(&DaemonWarning::CaptureSourceLost(AudioSource::Mic)));
    assert!(stored.contains(&DaemonWarning::CaptureSourceRestored(AudioSource::Mic)));

    events
        .lock()
        .unwrap()
        .push(DeviceEvent::Lost(AudioSource::Mic));
    assert_eq!(wait_for(&subscription, warning_code), "capture_source_lost");
    let stored = h.handle.warnings();
    assert!(stored.contains(&DaemonWarning::CaptureSourceLost(AudioSource::Mic)));
    assert!(!stored.contains(&DaemonWarning::CaptureSourceRestored(AudioSource::Mic)));
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

#[test]
fn notes_are_listed_and_search_hits_carry_the_meeting_title() {
    let h = harness(false, |_| {});
    let id = start(&h, "Quarterly planning");
    for text in ["first draft", "second draft"] {
        h.handle
            .dispatch(Command::NoteUpsert {
                meeting_id: id.clone(),
                timestamp_ms: Some(5_000),
                tag: None,
                doc_json: "{}".into(),
                content_md: text.into(),
            })
            .unwrap();
    }
    h.handle.dispatch(Command::MeetingStop).unwrap();

    let CommandReply::Notes(notes) = h
        .handle
        .dispatch(Command::ListNotes {
            meeting_id: id.clone(),
        })
        .unwrap()
    else {
        panic!("expected notes");
    };
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].content_md, "second draft");

    let search = |query: &str| {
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
    };
    // A title is found like any other text: by whole word, ignoring case, once.
    let by_title = search("QUARTERLY");
    assert_eq!(by_title[0].source_type, "title");
    assert_eq!(by_title[0].title, "Quarterly planning");
    assert_eq!(by_title.len(), 1);
    assert_eq!(search("second")[0].title, "Quarterly planning");
}

/// A capture that starts once and refuses to start again, as a headset gone after sleep would.
struct StartsOnce {
    running: bool,
    started: bool,
}

impl AudioCapture for StartsOnce {
    fn start(&mut self) -> Result<(), CaptureError> {
        if std::mem::replace(&mut self.started, true) {
            return Err(CaptureError::NoDevice(AudioSource::Mic));
        }
        self.running = true;
        Ok(())
    }
    fn stop(&mut self) -> Result<(), CaptureError> {
        self.running = false;
        Ok(())
    }
    fn is_running(&self) -> bool {
        self.running
    }
    fn sources(&self) -> &[AudioSource] {
        &[AudioSource::Mic, AudioSource::System]
    }
    fn next_frame(&mut self, _: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        Ok(None)
    }
}

struct StartsOnceFactory;

impl CaptureFactory for StartsOnceFactory {
    fn create(&self, _: CaptureConfig, _: CaptureMode) -> Box<dyn AudioCapture> {
        Box::new(StartsOnce {
            running: false,
            started: false,
        })
    }
}

#[test]
fn a_capture_that_cannot_restart_after_wake_is_published_as_a_warning() {
    let h = harness(false, |a| a.capture = Arc::new(StartsOnceFactory));
    let events = h.handle.subscribe();
    start(&h, "wake");
    h.handle.power_hub().broadcast(PowerEvent::Sleep);
    h.handle.power_hub().broadcast(PowerEvent::Wake);
    wait_for_warning(&events, "capture_resume_failed");
    h.handle.dispatch(Command::MeetingStop).unwrap();
}

/// A capture whose microphone hands out the queued frames, one source of audio with a hole in it.
struct Framed {
    running: bool,
    frames: Vec<AudioFrame>,
}

impl AudioCapture for Framed {
    fn start(&mut self) -> Result<(), CaptureError> {
        self.running = true;
        Ok(())
    }
    fn stop(&mut self) -> Result<(), CaptureError> {
        self.running = false;
        Ok(())
    }
    fn is_running(&self) -> bool {
        self.running
    }
    fn sources(&self) -> &[AudioSource] {
        &[AudioSource::Mic, AudioSource::System]
    }
    fn next_frame(&mut self, source: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        if source != AudioSource::Mic || self.frames.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.frames.remove(0)))
    }
}

struct FramedFactory;

impl CaptureFactory for FramedFactory {
    fn create(&self, _: CaptureConfig, _: CaptureMode) -> Box<dyn AudioCapture> {
        let frame = |start_sample| AudioFrame {
            source: AudioSource::Mic,
            seq: 0,
            start_sample,
            data: followgrid_audio::FrameData::F32(vec![0.1; 960]),
        };
        // One 20 ms frame, then 30 s of nothing, then another frame (48 kHz).
        Box::new(Framed {
            running: false,
            frames: vec![frame(0), frame(960 + 30 * 48_000)],
        })
    }
}

#[test]
fn a_gap_in_the_capture_moves_later_transcript_segments_forward() {
    let h = harness(false, |a| {
        a.capture = Arc::new(FramedFactory);
        a.stt = Some(Arc::new(followgrid_ai::MockSttProvider::new("hello")));
        a.chunker = Arc::new(crate::testutil::NonSilentChunker);
    });
    let id = start(&h, "gap");
    crate::testutil::wait_for_spool(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    crate::testutil::wait_ready(&h, &id);
    let starts: Vec<i64> = h
        .handle
        .shared
        .store
        .list_segments(&followgrid_domain::MeetingId::new(&id).unwrap())
        .unwrap()
        .iter()
        .map(|s| s.start_ms)
        .collect();
    assert_eq!(starts, [0, 30_020]);
}

fn audio_rows(h: &Harness, id: &str) -> Vec<followgrid_store::AudioBlob> {
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid"));
    followgrid_store::StoreHandle::open_default(paths.db_path())
        .unwrap()
        .list_audio_blobs(&MeetingId::new(id).unwrap())
        .unwrap()
}

/// Waits for the first stored chunk (30 s of audio, which the mock produces within a second).
fn wait_for_audio(h: &Harness, id: &str) {
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while audio_rows(h, id).is_empty() {
        assert!(Instant::now() < deadline, "no audio was stored");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn a_meeting_keeps_its_audio_across_a_pause() {
    let h = tone_harness();
    let id = start(&h, "recorded");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingPause).unwrap();
    h.handle.dispatch(Command::MeetingPause).unwrap();
    h.handle.dispatch(Command::MeetingStop).unwrap();

    let rows = audio_rows(&h, &id);
    assert_eq!(rows[0].start_ms, 0);
    for pair in rows.windows(2) {
        assert_eq!(pair[0].end_ms, pair[1].start_ms);
    }
    for row in &rows {
        assert_eq!(row.codec, followgrid_store::AudioCodec::PcmS16le);
        // 48 kHz, 16-bit mono.
        assert_eq!(row.size_bytes, (row.end_ms - row.start_ms) as u64 * 96);
    }
    assert!(
        h.handle
            .warnings()
            .iter()
            .all(|w| w.code() != "audio_not_saved")
    );
}

#[test]
fn a_silent_meeting_stores_no_audio_and_still_finishes() {
    let h = harness(false, |_| {});
    let id = start(&h, "silent");
    std::thread::sleep(std::time::Duration::from_millis(100));
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert!(audio_rows(&h, &id).is_empty());
    assert_eq!(list_ids(&h, 10, 0), [id]);
}

#[test]
fn a_blob_store_that_cannot_write_is_reported_once() {
    let h = tone_harness();
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid"));
    // Make the blob directory impossible to create.
    let blobs = paths.root().join("blobs");
    std::fs::remove_dir_all(&blobs).unwrap();
    std::fs::write(&blobs, b"x").unwrap();
    let events = h.handle.subscribe();
    let id = start(&h, "no space");
    wait_for(&events, |e| match e {
        Event::Warning(w) if w.code == "audio_not_saved" => Some(()),
        _ => None,
    });
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let again = events
        .try_iter()
        .filter(|e| matches!(e, Event::Warning(w) if w.code == "audio_not_saved"))
        .count();
    assert_eq!(again, 0);
    assert!(audio_rows(&h, &id).is_empty());
    assert_eq!(list_ids(&h, 10, 0), [id]);
}

#[test]
fn deleting_a_meeting_removes_its_audio_files() {
    let h = tone_harness();
    let id = start(&h, "erase audio");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid"));
    let files: Vec<_> = audio_rows(&h, &id)
        .iter()
        .map(|r| paths.blobs_dir().join(&r.sha256[..2]).join(&r.sha256))
        .collect();
    assert!(!files.is_empty() && files.iter().all(|f| f.is_file()));

    delete_when_ready(&h, &id);
    assert!(audio_rows(&h, &id).is_empty());
    assert!(files.iter().all(|f| !f.exists()));
}

fn set_audio(
    h: &Harness,
    retention: &str,
    budget_gb: Option<u32>,
) -> Result<CommandReply, DaemonError> {
    h.handle.dispatch(Command::AudioSettingsSet {
        retention: retention.to_owned(),
        budget_gb,
    })
}

fn stored_retention(h: &Harness, id: &str) -> followgrid_domain::RetentionPolicy {
    let paths = AppPaths::with_root(h.dir.path().join("Followgrid"));
    followgrid_store::StoreHandle::open_default(paths.db_path())
        .unwrap()
        .get_meeting(&MeetingId::new(id).unwrap())
        .unwrap()
        .unwrap()
        .retention
}

#[test]
fn audio_settings_default_then_validated() {
    let h = harness(false, |_| {});
    let get = |h: &Harness| h.handle.dispatch(Command::AudioSettingsGet).unwrap();
    let dto = |retention: &str, budget_gb| {
        CommandReply::AudioSettings(followgrid_protocol::AudioSettingsDto {
            retention: retention.to_owned(),
            budget_gb,
        })
    };
    assert_eq!(get(&h), dto("keep", None));

    assert_eq!(
        set_audio(&h, "days:30", Some(5)).unwrap(),
        dto("days:30", Some(5))
    );
    for (retention, budget) in [
        ("days:0", None),
        ("days:99999", None),
        ("days:x", None),
        ("bogus", None),
        ("keep", Some(0)),
        ("keep", Some(10_001)),
    ] {
        assert!(
            matches!(
                set_audio(&h, retention, budget),
                Err(DaemonError::InvalidArgument { .. })
            ),
            "{retention} {budget:?}"
        );
    }
    // Rejected writes leave the previous value in place.
    assert_eq!(get(&h), dto("days:30", Some(5)));
}

#[test]
fn a_new_meeting_takes_the_current_retention_and_old_ones_keep_theirs() {
    let h = harness(false, |_| {});
    let first = start(&h, "keep it");
    h.handle.dispatch(Command::MeetingStop).unwrap();

    set_audio(&h, "days:7", None).unwrap();
    let second = start(&h, "week");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    set_audio(&h, "zero_audio", None).unwrap();
    let third = start(&h, "none");
    h.handle.dispatch(Command::MeetingStop).unwrap();

    use followgrid_domain::RetentionPolicy as R;
    assert_eq!(stored_retention(&h, &first), R::Keep);
    assert_eq!(stored_retention(&h, &second), R::Days(7));
    assert_eq!(stored_retention(&h, &third), R::ZeroAudio);
}

/// A tone capture with the given speech provider, retention `zero_audio`, one stored blob.
fn zero_audio_harness(stt: Option<Arc<dyn followgrid_domain::SttProvider>>) -> Harness {
    let h = harness(false, |a| {
        a.capture = Arc::new(MockCaptureFactory {
            mic: sine(),
            system: sine(),
        });
        a.stt = stt;
    });
    set_audio(&h, "zero_audio", None).unwrap();
    h
}

#[test]
fn zero_audio_removes_the_audio_once_it_is_transcribed() {
    let h = zero_audio_harness(Some(Arc::new(followgrid_ai::MockSttProvider::new("hi"))));
    let id = start(&h, "ephemeral");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while !audio_rows(&h, &id).is_empty() {
        assert!(Instant::now() < deadline, "the audio was never purged");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn zero_audio_keeps_the_audio_when_no_provider_transcribed_it() {
    let h = zero_audio_harness(None);
    let id = start(&h, "no stt");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert!(!audio_rows(&h, &id).is_empty());
}

struct FailingStt;

impl followgrid_domain::SttProvider for FailingStt {
    fn name(&self) -> &'static str {
        "failing-stt"
    }

    fn transcribe(
        &self,
        _: &followgrid_domain::SttRequest<'_>,
    ) -> followgrid_domain::Result<Vec<followgrid_domain::TranscriptSegment>> {
        Err(DomainError::InvalidValue {
            field: "stt",
            value: "boom".into(),
        })
    }
}

#[test]
fn zero_audio_keeps_the_audio_when_transcription_failed() {
    let h = zero_audio_harness(Some(Arc::new(FailingStt)));
    let id = start(&h, "stt fails");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert!(!audio_rows(&h, &id).is_empty());
}

#[test]
fn days_retention_purges_without_a_restart() {
    let h = tone_harness();
    set_audio(&h, "days:1", Some(1)).unwrap();
    let id = start(&h, "one day");
    wait_for_audio(&h, &id);
    h.handle.dispatch(Command::MeetingStop).unwrap();
    // Well under the 1 GB budget and younger than a day: nothing is removed.
    fence(&h);
    assert!(!audio_rows(&h, &id).is_empty());

    h.clock.advance(2 * 86_400_000);
    // The loop checks for due maintenance after handling a message, so the second round trip
    // returns only once the pass triggered by the first has finished.
    fence(&h);
    fence(&h);
    assert!(audio_rows(&h, &id).is_empty());
}

fn live_note(meeting_id: &str, text: &str) -> Command {
    Command::NoteUpsert {
        meeting_id: meeting_id.to_owned(),
        timestamp_ms: None,
        tag: None,
        doc_json: "{}".into(),
        content_md: text.into(),
    }
}

fn note_offsets(h: &Harness, id: &str) -> Vec<i64> {
    let CommandReply::Notes(notes) = h
        .handle
        .dispatch(Command::ListNotes {
            meeting_id: id.to_owned(),
        })
        .unwrap()
    else {
        panic!("expected notes");
    };
    notes.iter().map(|n| n.timestamp_ms).collect()
}

#[test]
fn live_notes_get_distinct_offsets_from_the_recording_start() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    // The meeting note keeps offset 0; live notes must never replace it.
    h.handle
        .dispatch(Command::NoteUpsert {
            meeting_id: id.clone(),
            timestamp_ms: Some(0),
            tag: None,
            doc_json: "{}".into(),
            content_md: "meeting note".into(),
        })
        .unwrap();
    h.handle.dispatch(live_note(&id, "a")).unwrap();
    h.handle.dispatch(live_note(&id, "b")).unwrap();

    let offsets = note_offsets(&h, &id);
    assert_eq!(offsets.len(), 3);
    assert_eq!(offsets[0], 0);
    assert!(offsets[1] >= 1 && offsets[2] > offsets[1]);
    // An offset, not an epoch: far below any wall-clock value.
    assert!(offsets[2] < 3_600_000);
}

#[test]
fn live_note_needs_the_active_meeting() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert!(matches!(
        h.handle.dispatch(live_note(&id, "late")),
        Err(DaemonError::NoActiveMeeting)
    ));
}

fn marker(meeting_id: &str, timestamp_ms: Option<i64>) -> Command {
    Command::NoteUpsert {
        meeting_id: meeting_id.to_owned(),
        timestamp_ms,
        tag: Some("marker".into()),
        doc_json: "{}".into(),
        content_md: "Marker".into(),
    }
}

fn tagged(meeting_id: &str, tag: &str, timestamp_ms: Option<i64>) -> Command {
    Command::NoteUpsert {
        meeting_id: meeting_id.to_owned(),
        timestamp_ms,
        tag: Some(tag.into()),
        doc_json: "{}".into(),
        content_md: "Ship Friday".into(),
    }
}

#[test]
fn a_note_carries_a_known_kind_and_only_live() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    h.handle.dispatch(tagged(&id, "decision", None)).unwrap();
    assert!(h.handle.dispatch(tagged(&id, "important", None)).is_err());
    assert!(
        h.handle
            .dispatch(tagged(&id, "decision", Some(5_000)))
            .is_err()
    );

    let notes = listed_notes(&h, &id);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].tag.as_deref(), Some("decision"));
    assert!(notes[0].timestamp_ms >= 1);
}

#[test]
fn a_finished_meeting_takes_a_tagged_note_at_a_chosen_moment() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    h.handle.dispatch(Command::MeetingStop).unwrap();

    h.handle
        .dispatch(tagged(&id, "decision", Some(5_000)))
        .unwrap();
    // The same moment again takes the next free one, and 0 is left to the meeting note.
    h.handle
        .dispatch(tagged(&id, "action", Some(5_000)))
        .unwrap();
    h.handle.dispatch(tagged(&id, "question", Some(0))).unwrap();
    assert!(
        h.handle
            .dispatch(tagged(&id, "decision", Some(-1)))
            .is_err()
    );
    assert!(h.handle.dispatch(tagged(&id, "nope", Some(9))).is_err());

    let notes = listed_notes(&h, &id);
    let moments: Vec<_> = notes
        .iter()
        .map(|n| (n.timestamp_ms, n.tag.as_deref()))
        .collect();
    assert_eq!(
        moments,
        [
            (1, Some("question")),
            (5_000, Some("decision")),
            (5_001, Some("action"))
        ]
    );
}

fn listed_notes(h: &Harness, id: &str) -> Vec<followgrid_protocol::NoteDto> {
    let CommandReply::Notes(notes) = h
        .handle
        .dispatch(Command::ListNotes {
            meeting_id: id.to_owned(),
        })
        .unwrap()
    else {
        panic!("expected notes");
    };
    notes
}

#[test]
fn markers_are_tagged_live_notes_at_distinct_offsets() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    h.handle.dispatch(live_note(&id, "typed")).unwrap();
    h.handle.dispatch(marker(&id, None)).unwrap();
    h.handle.dispatch(marker(&id, None)).unwrap();

    let notes = listed_notes(&h, &id);
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[0].tag, None);
    assert!(
        notes[1..]
            .iter()
            .all(|n| n.tag.as_deref() == Some("marker"))
    );
    assert!(notes[1].timestamp_ms >= 1 && notes[2].timestamp_ms > notes[1].timestamp_ms);
}

#[test]
fn marker_needs_the_active_meeting() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    h.handle.dispatch(Command::MeetingStop).unwrap();
    assert!(matches!(
        h.handle.dispatch(marker(&id, None)),
        Err(DaemonError::NoActiveMeeting)
    ));
}

#[test]
fn marker_with_an_explicit_timestamp_is_rejected_and_writes_nothing() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    assert!(matches!(
        h.handle.dispatch(marker(&id, Some(0))),
        Err(DaemonError::Domain(_))
    ));
    assert!(listed_notes(&h, &id).is_empty());
}

#[test]
fn unknown_tag_is_rejected() {
    let h = harness(false, |_| {});
    let id = start(&h, "m");
    let mut command = marker(&id, None);
    if let Command::NoteUpsert { tag, .. } = &mut command {
        *tag = Some("bookmark".into());
    }
    assert!(matches!(
        h.handle.dispatch(command),
        Err(DaemonError::Domain(_))
    ));
    assert!(listed_notes(&h, &id).is_empty());
}
