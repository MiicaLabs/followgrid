use followgrid_protocol::Command;
use serde_json::Value;

use crate::commands::is_allowed;

const CONF: &str = include_str!("../tauri.conf.json");
const POPOVER_CAP: &str = include_str!("../capabilities/popover.json");
const MAIN_CAP: &str = include_str!("../capabilities/main.json");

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
                || (source.starts_with("http://") && *source != "http://ipc.localhost")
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
