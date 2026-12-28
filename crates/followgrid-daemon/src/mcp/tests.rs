use super::{McpServer, StoreProposalSink};
use crate::config::ReadOnlyPolicy;
use crate::event_loop::EventHub;
use crate::testutil::FakeClock;
use followgrid_domain::{
    ActionOrigin, ActionState, ApprovalSource, AudioSource, DomainError, HybridNote, Meeting,
    MeetingId, RetentionPolicy, TranscriptSegment,
};
use followgrid_protocol::Event;
use followgrid_store::{ReadOnlyStore, StoreError, StoreHandle};
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use tempfile::TempDir;

struct Fixture {
    _dir: TempDir,
    store: StoreHandle,
    hub: EventHub,
    server: McpServer,
    db_path: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("followgrid.db");
    let store = StoreHandle::open_default(&db_path).unwrap();
    let id = MeetingId::new("m1").unwrap();
    store
        .upsert_meeting(&Meeting::start(
            id.clone(),
            "Roadmap review",
            1_000,
            RetentionPolicy::Keep,
        ))
        .unwrap();
    store
        .insert_segments(vec![
            TranscriptSegment::new(
                id.clone(),
                AudioSource::System,
                61_000,
                64_000,
                "we ship friday",
                None,
            )
            .unwrap(),
        ])
        .unwrap();
    store
        .upsert_note(
            &HybridNote::new(id, 2_000, "{\"type\":\"doc\"}", "Landing page is blocked").unwrap(),
        )
        .unwrap();
    let hub = EventHub::new();
    let proposals = StoreProposalSink::new(store.clone(), FakeClock::new(5_000), hub.clone());
    let reads = ReadOnlyStore::open_default(&db_path).unwrap();
    let server = McpServer::new(
        reads.clone(),
        Arc::new(proposals),
        Arc::new(ReadOnlyPolicy {
            store: reads,
            forced: false,
        }),
        false,
    );
    Fixture {
        _dir: dir,
        store,
        hub,
        server,
        db_path,
    }
}

fn read_only_server(f: &Fixture, local_strict: bool, allow_transcripts: bool) -> McpServer {
    McpServer::read_only(
        ReadOnlyStore::open_default(&f.db_path).unwrap(),
        local_strict,
        allow_transcripts,
    )
}

/// Sends every line through `serve` and returns the parsed output lines.
fn exchange(server: &McpServer, lines: &[Value]) -> Vec<Value> {
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let mut out = Vec::new();
    server.serve(Cursor::new(input), &mut out).unwrap();
    String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn call(server: &McpServer, name: &str, arguments: Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    });
    exchange(server, &[request]).remove(0)
}

#[test]
fn initialize_negotiates_and_notifications_get_no_reply() {
    let f = fixture();
    let out = exchange(
        &f.server,
        &[
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-03-26","capabilities":{},
                "clientInfo":{"name":"test","version":"0"}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"ping"}),
        ],
    );
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["id"], 1);
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(out[0]["result"]["serverInfo"]["name"], "followgrid");
    assert!(out[0]["result"]["capabilities"]["tools"].is_object());
    assert_eq!(out[1], json!({"jsonrpc":"2.0","id":2,"result":{}}));
}

#[test]
fn unsupported_protocol_version_falls_back_to_ours() {
    let f = fixture();
    let out = exchange(
        &f.server,
        &[
            json!({"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"1999-01-01"}}),
        ],
    );
    assert_eq!(out[0]["id"], "a");
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-06-18");
}

#[test]
fn lists_exactly_the_read_and_propose_tools() {
    let f = fixture();
    let out = exchange(
        &f.server,
        &[json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})],
    );
    let names: Vec<&str> = out[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "search_meetings",
            "list_meetings",
            "get_meeting",
            "propose_action_card"
        ]
    );
    for tool in out[0]["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object");
    }
}

#[test]
fn unknown_method_is_32601_and_notifications_stay_silent() {
    let f = fixture();
    let out = exchange(
        &f.server,
        &[
            json!({"jsonrpc":"2.0","id":3,"method":"resources/subscribe"}),
            json!({"jsonrpc":"2.0","method":"whatever/else"}),
        ],
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["id"], 3);
    assert_eq!(out[0]["error"]["code"], -32601);
}

#[test]
fn malformed_input_gets_protocol_errors() {
    let f = fixture();
    let mut out = Vec::new();
    f.server
        .serve(
            Cursor::new("not json\n\n[1,2]\n{\"jsonrpc\":\"2.0\",\"id\":[1],\"method\":\"ping\"}\n{\"id\":4,\"method\":\"ping\"}\n"),
            &mut out,
        )
        .unwrap();
    let replies: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let codes: Vec<i64> = replies
        .iter()
        .map(|r| r["error"]["code"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, [-32700, -32600, -32600, -32600]);
    assert_eq!(replies[0]["id"], Value::Null);
}

#[test]
fn reads_meetings_notes_and_transcript() {
    let f = fixture();
    let list = call(&f.server, "list_meetings", json!({}));
    assert_eq!(list["result"]["isError"], false);
    assert_eq!(
        list["result"]["structuredContent"]["meetings"][0]["title"],
        "Roadmap review"
    );
    // The text block mirrors the structured result for clients that only read content.
    let text = list["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        list["result"]["structuredContent"]
    );

    let one = call(
        &f.server,
        "get_meeting",
        json!({"meeting_id":"m1","include_transcript":true}),
    );
    let data = &one["result"]["structuredContent"];
    assert_eq!(data["notes"][0]["content_md"], "Landing page is blocked");
    assert_eq!(data["transcript"][0]["source"], "others");
    assert_eq!(data["transcript_truncated"], false);

    let search = call(&f.server, "search_meetings", json!({"query":"friday"}));
    let hit = &search["result"]["structuredContent"]["hits"][0];
    assert_eq!(hit["meeting_id"], "m1");
    assert_eq!(hit["deep_link"], "followgrid://play/m1?t=61");
}

#[test]
fn tool_failures_are_reported_in_band() {
    let f = fixture();
    for (name, args) in [
        ("get_meeting", json!({"meeting_id":"ghost"})),
        ("get_meeting", json!({})),
        ("search_meetings", json!({"query":"  "})),
        (
            "propose_action_card",
            json!({"meeting_id":"m1","kind":"rm_rf","title":"x"}),
        ),
        (
            "propose_action_card",
            json!({"meeting_id":"ghost","kind":"webhook","title":"x"}),
        ),
        (
            "propose_action_card",
            json!({"meeting_id":"m1","kind":"webhook","title":"x","payload":"str"}),
        ),
    ] {
        let reply = call(&f.server, name, args);
        assert_eq!(reply["result"]["isError"], true, "{name}: {reply}");
        assert!(reply.get("error").is_none());
    }
}

#[test]
fn unknown_tool_is_invalid_params() {
    let f = fixture();
    for name in ["approve_action_card", "execute_action", "delete_meeting"] {
        let reply = call(&f.server, name, json!({"action_id":"a"}));
        assert_eq!(reply["error"]["code"], -32602, "{name}");
    }
    let missing = exchange(
        &f.server,
        &[json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}})],
    );
    assert_eq!(missing[0]["error"]["code"], -32602);
}

#[test]
fn proposals_stop_at_pending_review_and_cannot_be_approved() {
    let f = fixture();
    let events = f.hub.subscribe();
    // `state` and `approved` hints are not part of the schema and must change nothing.
    let reply = call(
        &f.server,
        "propose_action_card",
        json!({
            "meeting_id": "m1", "kind": "gmail_draft", "title": "Email the client",
            "payload": {"to": "a@example.com"}, "source_quote": "we ship friday",
            "source_ts_ms": 61_000, "state": "approved", "approved": true
        }),
    );
    let card = &reply["result"]["structuredContent"]["action_card"];
    assert_eq!(reply["result"]["isError"], false);
    assert_eq!(card["state"], "pending_review");
    assert_eq!(card["source_quote"], "we ship friday");

    let id = followgrid_domain::ActionCardId::new(card["id"].as_str().unwrap()).unwrap();
    let stored = f.store.get_action_card(&id).unwrap().unwrap();
    assert_eq!(stored.origin, ActionOrigin::Mcp);
    assert_eq!(stored.state, ActionState::PendingReview);
    assert_eq!(stored.version, 2);
    assert_eq!(stored.source_ts_ms, Some(61_000));
    assert!(matches!(
        events.try_recv().unwrap(),
        Event::ActionStateChanged { action_id } if action_id == id.to_string()
    ));

    // Even straight at the store, an MCP-sourced approval is refused by the domain.
    let err = f
        .store
        .approve_action_card(&id, ApprovalSource::Mcp, |_| Err(StoreError::Closed))
        .unwrap_err();
    assert!(matches!(
        err,
        StoreError::Domain(DomainError::ApprovalNotAllowed(_))
    ));
    assert_eq!(
        f.store.get_action_card(&id).unwrap().unwrap().state,
        ActionState::PendingReview
    );
}

#[test]
fn transcript_is_capped() {
    let f = fixture();
    let id = MeetingId::new("m1").unwrap();
    let many: Vec<_> = (0..5)
        .map(|i| {
            TranscriptSegment::new(
                id.clone(),
                AudioSource::Mic,
                i * 10,
                i * 10 + 5,
                format!("line {i}"),
                None,
            )
            .unwrap()
        })
        .collect();
    f.store.insert_segments(many).unwrap();
    let reply = call(
        &f.server,
        "get_meeting",
        json!({"meeting_id":"m1","include_transcript":true,"segment_limit":2}),
    );
    let data = &reply["result"]["structuredContent"];
    assert_eq!(data["transcript"].as_array().unwrap().len(), 2);
    assert_eq!(data["transcript_truncated"], true);
}

#[test]
fn local_strict_withholds_transcripts_unless_the_user_opted_in() {
    let f = fixture();
    let args = json!({"meeting_id":"m1","include_transcript":true});

    let strict = read_only_server(&f, true, false);
    let refused = call(&strict, "get_meeting", args.clone());
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    // Without the transcript, the same meeting is still readable.
    let plain = call(&strict, "get_meeting", json!({"meeting_id":"m1"}));
    assert_eq!(plain["result"]["isError"], false, "{plain}");
    // Where a word occurs in the transcript is transcript content too: those hits are left out.
    let sources = |server: &McpServer| -> Vec<String> {
        let reply = call(server, "search_meetings", json!({"query":"friday"}));
        reply["result"]["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["source_type"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(!sources(&strict).iter().any(|s| s == "transcript"));
    // A title is not transcript content: it is searched only together with the transcript here,
    // like the rest of the fused list, so withheld transcripts leave only note hits.
    let title_search = |server: &McpServer| -> Vec<String> {
        let reply = call(server, "search_meetings", json!({"query":"roadmap"}));
        reply["result"]["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["source_type"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(title_search(&strict).is_empty());
    assert_eq!(title_search(&read_only_server(&f, true, true)), ["title"]);

    let opted_in = read_only_server(&f, true, true);
    assert!(sources(&opted_in).iter().any(|s| s == "transcript"));
    let allowed = call(&opted_in, "get_meeting", args.clone());
    assert_eq!(allowed["result"]["isError"], false, "{allowed}");

    let open = read_only_server(&f, false, false);
    assert_eq!(call(&open, "get_meeting", args)["result"]["isError"], false);
}

#[test]
fn the_stored_local_strict_setting_applies_to_a_running_server() {
    let f = fixture();
    let running = read_only_server(&f, false, false);
    let opted_in = read_only_server(&f, false, true);
    let served = |server: &McpServer| {
        let reply = call(
            server,
            "get_meeting",
            json!({"meeting_id":"m1","include_transcript":true}),
        );
        let search = call(server, "search_meetings", json!({"query":"friday"}));
        let hit = search["result"]["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["source_type"] == "transcript");
        (reply["result"]["isError"] == false, hit)
    };

    assert_eq!(served(&running), (true, true));
    f.store.set_local_strict(true).unwrap();
    assert_eq!(served(&running), (false, false));
    assert_eq!(served(&opted_in), (true, true));
    f.store.set_local_strict(false).unwrap();
    assert_eq!(served(&running), (true, true));

    // A setting that cannot be read counts as on.
    rusqlite::Connection::open(&f.db_path)
        .unwrap()
        .execute_batch("DROP TABLE settings")
        .unwrap();
    assert_eq!(served(&running), (false, false));
}

#[test]
fn a_proposal_timestamp_must_be_a_non_negative_integer() {
    let f = fixture();
    let propose = |ts: Value| {
        call(
            &f.server,
            "propose_action_card",
            json!({"meeting_id":"m1","kind":"webhook","title":"x","source_ts_ms": ts}),
        )
    };
    for bad in [json!(-1), json!("5"), json!(1.5), json!(true)] {
        let reply = propose(bad.clone());
        assert_eq!(reply["result"]["isError"], true, "{bad}: {reply}");
    }
    let id = MeetingId::new("m1").unwrap();
    assert!(f.store.list_action_cards(&id).unwrap().is_empty());
    assert_eq!(propose(json!(0))["result"]["isError"], false);
    assert_eq!(propose(Value::Null)["result"]["isError"], false);
    assert_eq!(f.store.list_action_cards(&id).unwrap().len(), 2);
}

#[test]
fn a_strict_search_returns_the_full_limit_of_note_hits() {
    let f = fixture();
    for (i, id) in ["m2", "m3"].into_iter().enumerate() {
        let id = MeetingId::new(id).unwrap();
        f.store
            .upsert_meeting(&Meeting::start(
                id.clone(),
                id.as_str(),
                1_000,
                RetentionPolicy::Keep,
            ))
            .unwrap();
        f.store
            .insert_segments(vec![
                TranscriptSegment::new(
                    id.clone(),
                    AudioSource::Mic,
                    1_000,
                    2_000,
                    "the launch moves",
                    None,
                )
                .unwrap(),
            ])
            .unwrap();
        f.store
            .upsert_note(&HybridNote::new(id, 3_000 + i as i64, "{}", "launch note").unwrap())
            .unwrap();
    }
    let sources = |server: &McpServer| -> Vec<String> {
        let reply = call(
            server,
            "search_meetings",
            json!({"query":"launch","limit":2}),
        );
        reply["result"]["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["source_type"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        sources(&read_only_server(&f, true, false)),
        ["note", "note"]
    );
    assert!(sources(&read_only_server(&f, true, true)).contains(&"transcript".to_owned()));
}

#[test]
fn a_read_only_server_refuses_proposals_without_the_desktop() {
    let f = fixture();
    let server = read_only_server(&f, false, false);
    let reply = call(
        &server,
        "propose_action_card",
        json!({"meeting_id":"m1","kind":"webhook","title":"x"}),
    );
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert!(
        reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("desktop app must be running")
    );
    assert!(f.store.list_meetings(10).unwrap().len() == 1);
}
