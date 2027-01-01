use std::collections::BTreeSet;

use followgrid_protocol::{ApiKey, AudioSourceDto, Command, PermissionKindDto};
use serde_json::Value;

use crate::commands::is_allowed;

const CONF: &str = include_str!("../tauri.conf.json");
const POPOVER_CAP: &str = include_str!("../capabilities/popover.json");
const MAIN_CAP: &str = include_str!("../capabilities/main.json");
const INFO_PLIST: &str = include_str!("../Info.plist");
const ENTITLEMENTS: &str = include_str!("../entitlements.plist");
/// Generated from the protocol crate; used to check the test below lists every command.
const COMMAND_TYPES: &str =
    include_str!("../../../../packages/protocol-ts/src/generated/Command.ts");

fn parse(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap())
        .collect()
}

fn csp_directives(csp: &str) -> Vec<(&str, Vec<&str>)> {
    csp.split(';')
        .map(str::trim)
        .filter(|directive| !directive.is_empty())
        .map(|directive| {
            let mut parts = directive.split_whitespace();
            (parts.next().unwrap(), parts.collect())
        })
        .collect()
}

#[test]
fn frozen_identifiers_and_window_labels() {
    let conf = parse(CONF);
    assert_eq!(conf["identifier"], "sh.followgrid.desktop");
    let windows = conf["app"]["windows"].as_array().unwrap();
    let labels: Vec<_> = windows
        .iter()
        .map(|window| window["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["popover", "main"]);
    let main = &windows[1];
    assert_eq!(main["create"], false);
    assert_eq!(main["visible"], false);
    let popover = &windows[0];
    assert_eq!(popover["decorations"], false);
    assert_eq!(popover["alwaysOnTop"], true);
    assert_eq!(popover["skipTaskbar"], true);
    // A menu bar panel: narrow, its height set by the page, with the system's shadow.
    assert_eq!(popover["width"], 300);
    assert_eq!(popover["resizable"], false);
    assert_eq!(popover["shadow"], true);
}

#[test]
fn release_csp_is_strict_and_local() {
    let conf = parse(CONF);
    let csp = conf["app"]["security"]["csp"].as_str().unwrap();
    assert!(!csp.contains("unsafe-eval"));
    assert!(!csp.contains("unsafe-inline"));
    let directives = csp_directives(csp);
    for (name, sources) in &directives {
        for source in sources {
            let remote = source.starts_with("https:")
                || source.starts_with("wss:")
                || source.starts_with("ws:")
                || (source.starts_with("http://")
                    && !matches!(
                        *source,
                        "http://ipc.localhost" | "http://followgrid-audio.localhost"
                    ))
                || *source == "*";
            assert!(!remote, "{name} allows remote source {source}");
        }
    }
    let lookup = |wanted: &str| {
        directives
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, sources)| sources.clone())
    };
    assert_eq!(lookup("object-src"), Some(vec!["'none'"]));
    assert_eq!(lookup("frame-src"), Some(vec!["'none'"]));
    assert_eq!(lookup("script-src"), Some(vec!["'self'"]));
    assert_eq!(
        lookup("connect-src"),
        Some(vec!["ipc:", "http://ipc.localhost"])
    );
    // Audio comes from the app's own scheme and nowhere else.
    assert_eq!(
        lookup("media-src"),
        Some(vec![
            "followgrid-audio:",
            "http://followgrid-audio.localhost"
        ])
    );
    assert_eq!(lookup("default-src"), Some(vec!["'self'"]));
}

#[test]
fn dev_csp_only_adds_the_local_dev_server() {
    let conf = parse(CONF);
    let csp = conf["app"]["security"]["devCsp"].as_str().unwrap();
    assert!(!csp.contains("unsafe-eval"));
    for (_, sources) in csp_directives(csp) {
        for source in sources {
            if source.contains("://") {
                assert!(
                    source.contains("localhost"),
                    "dev CSP allows non-local source {source}"
                );
            }
        }
    }
}

#[test]
fn capabilities_target_one_window_each() {
    let popover = parse(POPOVER_CAP);
    let main = parse(MAIN_CAP);
    assert_eq!(strings(&popover["windows"]), ["popover"]);
    assert_eq!(strings(&main["windows"]), ["main"]);
}

#[test]
fn capabilities_list_exact_permissions_without_blanket_defaults() {
    for raw in [POPOVER_CAP, MAIN_CAP] {
        let permissions = parse(raw)["permissions"].clone();
        let permissions = strings(&permissions);
        assert!(permissions.contains(&"allow-dispatch"));
        assert!(
            permissions
                .iter()
                .all(|permission| !permission.ends_with(":default")),
            "blanket default permission in {permissions:?}"
        );
    }
}

#[test]
fn popover_lacks_main_only_permissions() {
    let popover = parse(POPOVER_CAP);
    let main = parse(MAIN_CAP);
    let popover = strings(&popover["permissions"]);
    let main = strings(&main["permissions"]);
    assert!(main.contains(&"core:window:allow-close"));
    assert!(!popover.contains(&"core:window:allow-close"));
    assert!(popover.contains(&"core:window:allow-hide"));
    assert!(!main.contains(&"core:window:allow-hide"));
}

#[test]
fn windows_are_transparent_with_native_effects_and_only_main_may_drag() {
    let conf = parse(CONF);
    assert_eq!(conf["app"]["macOSPrivateApi"], true);
    for window in conf["app"]["windows"].as_array().unwrap() {
        assert_eq!(window["transparent"], true, "{window}");
        assert!(window["windowEffects"]["effects"].is_array(), "{window}");
    }
    let (popover, main) = (parse(POPOVER_CAP), parse(MAIN_CAP));
    assert!(strings(&main["permissions"]).contains(&"core:window:allow-start-dragging"));
    assert!(!strings(&popover["permissions"]).contains(&"core:window:allow-start-dragging"));
}

#[test]
fn only_the_popover_may_open_the_main_window_fit_itself_and_word_the_tray() {
    let (popover, main) = (parse(POPOVER_CAP), parse(MAIN_CAP));
    let (popover, main) = (
        strings(&popover["permissions"]),
        strings(&main["permissions"]),
    );
    for permission in ["allow-popover-open", "allow-popover-fit", "allow-tray-menu"] {
        assert!(popover.contains(&permission), "{permission}");
        assert!(!main.contains(&permission), "{permission}");
    }
    // Nothing else came with them: no core permission beyond events and hiding itself.
    let core: Vec<_> = popover.iter().filter(|p| p.starts_with("core:")).collect();
    assert_eq!(
        core,
        [
            &"core:event:allow-listen",
            &"core:event:allow-unlisten",
            &"core:window:allow-hide"
        ]
    );
}

#[test]
fn only_main_may_export_to_a_folder_and_no_window_gets_the_plugins_commands() {
    let popover = parse(POPOVER_CAP);
    let main = parse(MAIN_CAP);
    let popover = strings(&popover["permissions"]);
    let main = strings(&main["permissions"]);
    assert!(main.contains(&"allow-export-file"));
    assert!(!popover.contains(&"allow-export-file"));
    assert!(main.contains(&"allow-export-preview"));
    assert!(!popover.contains(&"allow-export-preview"));
    assert!(main.contains(&"allow-export-destinations"));
    assert!(!popover.contains(&"allow-export-destinations"));
    // The folder picker is opened by the shell, so no window may call the plugin directly.
    for permission in main.iter().chain(&popover) {
        assert!(
            !permission.starts_with("dialog:") && !permission.starts_with("fs:"),
            "{permission}"
        );
    }
}

/// One value of every `Command` variant.
fn all_commands() -> Vec<Command> {
    vec![
        Command::MeetingStart {
            title: "Standup".into(),
        },
        Command::MeetingPause,
        Command::MeetingStop,
        Command::CaptureGet,
        Command::NoteUpsert {
            meeting_id: "m1".into(),
            timestamp_ms: Some(0),
            tag: None,
            doc_json: "{}".into(),
            content_md: String::new(),
        },
        Command::ActionApprove {
            action_id: "a1".into(),
        },
        Command::ActionReject {
            action_id: "a1".into(),
        },
        Command::SearchMeetings {
            query: String::new(),
            limit: 10,
        },
        Command::DeleteMeeting {
            meeting_id: "m1".into(),
        },
        Command::ListMeetings {
            limit: 10,
            offset: 0,
        },
        Command::ListActionCards {
            meeting_id: "m1".into(),
        },
        Command::ListNotes {
            meeting_id: "m1".into(),
        },
        Command::ListSegments {
            meeting_id: "m1".into(),
        },
        Command::ExportMarkdown {
            meeting_id: "m1".into(),
            options: None,
        },
        Command::MeetingSummaryGet {
            meeting_id: "m1".into(),
        },
        Command::AudioTestStart {
            source: Some(AudioSourceDto::Mic),
        },
        Command::AudioTestStop,
        Command::AudioSettingsGet,
        Command::AudioSettingsSet {
            retention: "keep".into(),
            budget_gb: None,
        },
        Command::AudioAppsGet,
        Command::AudioAppSet { app: None },
        Command::AiSettingsGet,
        Command::AiSettingsSet {
            speech_engine: "local".into(),
            summary_engine: "off".into(),
            summary_language: "auto".into(),
            base_url: None,
            model: None,
            stt_base_url: None,
            stt_model: None,
        },
        Command::LocalStrictSet { on: true },
        Command::AiKeySet {
            api_key: ApiKey::new("sk-test"),
            transcription: false,
        },
        Command::AiKeyClear {
            transcription: false,
        },
        Command::AiModelsList {
            transcription: false,
        },
        Command::ModelsList,
        Command::ModelInstall { id: "m".into() },
        Command::ModelCancel { id: "m".into() },
        Command::ModelDelete { id: "m".into() },
        Command::PermissionsGet,
        Command::PermissionSettingsOpen {
            kind: PermissionKindDto::Microphone,
        },
        Command::MeetingTranscribe {
            meeting_id: "m".into(),
        },
        Command::MeetingSummarize {
            meeting_id: "m".into(),
        },
        Command::MeetingRename {
            meeting_id: "m".into(),
            title: "t".into(),
        },
    ]
}

/// Expected `(main, popover)` permissions. No wildcard arm: a new variant fails to compile
/// here until someone decides which window may send it.
fn expected(command: &Command) -> (bool, bool) {
    match command {
        Command::MeetingStart { .. }
        | Command::MeetingPause
        | Command::MeetingStop
        | Command::CaptureGet => (true, true),
        Command::NoteUpsert { .. }
        | Command::ActionApprove { .. }
        | Command::ActionReject { .. }
        | Command::SearchMeetings { .. }
        | Command::DeleteMeeting { .. }
        | Command::ListMeetings { .. }
        | Command::ListActionCards { .. }
        | Command::ListNotes { .. }
        | Command::ListSegments { .. }
        | Command::ExportMarkdown { .. }
        | Command::MeetingSummaryGet { .. }
        | Command::AudioTestStart { .. }
        | Command::AudioTestStop
        | Command::AudioSettingsGet
        | Command::AudioSettingsSet { .. }
        | Command::AudioAppsGet
        | Command::AudioAppSet { .. }
        | Command::AiSettingsGet
        | Command::AiSettingsSet { .. }
        | Command::LocalStrictSet { .. }
        | Command::AiKeySet { .. }
        | Command::AiKeyClear { .. }
        | Command::AiModelsList { .. }
        | Command::ModelsList
        | Command::ModelInstall { .. }
        | Command::ModelCancel { .. }
        | Command::ModelDelete { .. }
        | Command::PermissionsGet
        | Command::PermissionSettingsOpen { .. }
        | Command::MeetingTranscribe { .. }
        | Command::MeetingSummarize { .. }
        | Command::MeetingRename { .. } => (true, false),
    }
}

fn command_type(command: &Command) -> String {
    serde_json::to_value(command).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn command_list_covers_every_protocol_variant() {
    let listed: BTreeSet<String> = all_commands().iter().map(command_type).collect();
    let generated: BTreeSet<String> = COMMAND_TYPES
        .split("\"type\": \"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect();
    assert_eq!(listed, generated);
}

#[test]
fn every_command_is_classified_per_window() {
    for command in all_commands() {
        let (main, popover) = expected(&command);
        assert_eq!(is_allowed("main", &command), main, "main: {command:?}");
        assert_eq!(
            is_allowed("popover", &command),
            popover,
            "popover: {command:?}"
        );
    }
}

#[test]
fn unknown_windows_may_send_nothing() {
    for command in all_commands() {
        for label in ["other", "", "Main", "popover2"] {
            assert!(!is_allowed(label, &command), "{label:?}: {command:?}");
        }
    }
}

#[test]
fn popover_cannot_read_or_delete_meetings() {
    let list = Command::ListMeetings {
        limit: 10,
        offset: 0,
    };
    let cards = Command::ListActionCards {
        meeting_id: "m1".into(),
    };
    let delete = Command::DeleteMeeting {
        meeting_id: "m1".into(),
    };
    for command in [&list, &cards, &delete] {
        assert!(is_allowed("main", command));
        assert!(!is_allowed("popover", command));
    }
}

#[test]
fn only_main_may_open_system_settings() {
    let open = Command::PermissionSettingsOpen {
        kind: PermissionKindDto::SystemAudio,
    };
    assert!(is_allowed("main", &open));
    assert!(!is_allowed("popover", &open));
}

#[test]
fn only_main_may_manage_the_ai_profile_and_key() {
    let commands = [
        Command::AiSettingsGet,
        Command::AiSettingsSet {
            speech_engine: "local".into(),
            summary_engine: "off".into(),
            summary_language: "auto".into(),
            base_url: Some("https://api.example.com/v1".into()),
            model: Some("gpt-x".into()),
            stt_base_url: None,
            stt_model: None,
        },
        Command::LocalStrictSet { on: true },
        Command::AiKeySet {
            api_key: ApiKey::new("sk-test"),
            transcription: false,
        },
        Command::AiKeyClear {
            transcription: false,
        },
        Command::AiModelsList {
            transcription: false,
        },
    ];
    for command in &commands {
        assert!(is_allowed("main", command), "main: {command:?}");
        assert!(!is_allowed("popover", command), "popover: {command:?}");
    }
}

#[test]
fn command_debug_never_prints_the_api_key() {
    let command = Command::AiKeySet {
        api_key: ApiKey::new("sk-hunter2"),
        transcription: true,
    };
    assert!(!format!("{command:?}").contains("hunter2"));
}

#[test]
fn macos_bundle_declares_audio_permissions() {
    assert!(INFO_PLIST.contains("<key>NSMicrophoneUsageDescription</key>"));
    assert!(INFO_PLIST.contains("<key>NSAudioCaptureUsageDescription</key>"));
    assert!(ENTITLEMENTS.contains("<key>com.apple.security.device.audio-input</key>"));
    let conf = parse(CONF);
    assert_eq!(
        conf["bundle"]["macOS"]["entitlements"],
        "entitlements.plist"
    );
}

#[test]
fn only_main_may_search_or_review_actions() {
    let approve = Command::ActionApprove {
        action_id: "a1".into(),
    };
    let reject = Command::ActionReject {
        action_id: "a1".into(),
    };
    let search = Command::SearchMeetings {
        query: String::new(),
        limit: 10,
    };
    for command in [&approve, &reject, &search] {
        assert!(is_allowed("main", command));
        assert!(!is_allowed("popover", command));
    }
    let start = Command::MeetingStart {
        title: "Standup".into(),
    };
    assert!(is_allowed("popover", &start));
    assert!(is_allowed("popover", &Command::MeetingStop));
    assert!(!is_allowed("other", &start));
}

#[test]
fn only_the_main_window_may_take_a_play_link() {
    let (main, popover) = (parse(MAIN_CAP), parse(POPOVER_CAP));
    assert!(strings(&main["permissions"]).contains(&"allow-take-play-link"));
    assert!(!strings(&popover["permissions"]).contains(&"allow-take-play-link"));
}

#[test]
fn the_play_link_scheme_is_registered_and_no_plugin_script_permission_is_granted() {
    let conf = parse(CONF);
    assert_eq!(
        strings(&conf["plugins"]["deep-link"]["desktop"]["schemes"]),
        ["followgrid"]
    );
    for raw in [POPOVER_CAP, MAIN_CAP] {
        let capability = parse(raw);
        let permissions = strings(&capability["permissions"]);
        assert!(permissions.iter().all(|p| !p.starts_with("deep-link:")));
    }
}
