//! Tool catalogue and handlers. Nothing here can approve, reject or execute an action.

use super::rpc::{INVALID_PARAMS, RpcError};
use super::{McpServer, Proposal};
use crate::error::DaemonError;
use followgrid_domain::{ActionKind, MeetingId};
use followgrid_protocol::{ActionCardDto, MeetingDto};
use followgrid_store::HitSource;
use serde_json::{Map, Value, json};

const MAX_PAYLOAD_BYTES: usize = 64 * 1024;
const MAX_TITLE_CHARS: usize = 200;
const MAX_QUOTE_CHARS: usize = 2_000;
const TRANSCRIPTS_WITHHELD: &str = "transcript text is not served while Local Strict is on; \
    start the MCP server with --mcp-allow-transcripts to allow it";

/// Outcome of a tool run: `Err` carries a message the model can act on (`isError`).
type ToolResult = Result<Value, String>;

pub(super) fn definitions() -> Value {
    json!([
        {
            "name": "search_meetings",
            "description": "Full-text search over meeting transcripts and notes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 10 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "list_meetings",
            "description": "Most recent meetings first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 }
                }
            }
        },
        {
            "name": "get_meeting",
            "description": "One meeting with its notes and action cards, optionally its transcript.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "meeting_id": { "type": "string" },
                    "include_transcript": { "type": "boolean", "default": false },
                    "segment_limit": { "type": "integer", "minimum": 1, "maximum": 1000, "default": 200 }
                },
                "required": ["meeting_id"]
            }
        },
        {
            "name": "propose_action_card",
            "description": "Propose a follow-up action. The card is created for human review and \
                            cannot be approved or executed through this interface.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "meeting_id": { "type": "string" },
                    "kind": {
                        "type": "string",
                        "enum": ["gmail_draft", "hubspot_note", "linear_issue", "webhook"]
                    },
                    "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                    "payload": { "type": "object" },
                    "source_quote": { "type": "string", "maxLength": MAX_QUOTE_CHARS },
                    "source_ts_ms": { "type": "integer", "minimum": 0 }
                },
                "required": ["meeting_id", "kind", "title"]
            }
        }
    ])
}

/// `Err(RpcError)` is a protocol failure (unknown tool); a tool failure is `Ok(Err(msg))`.
pub(super) fn call(server: &McpServer, name: &str, args: &Value) -> Result<ToolResult, RpcError> {
    let args = args
        .as_object()
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "arguments must be an object"))?;
    let outcome = match name {
        "search_meetings" => search_meetings(server, args),
        "list_meetings" => list_meetings(server, args),
        "get_meeting" => get_meeting(server, args),
        "propose_action_card" => propose_action_card(server, args),
        other => {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("Unknown tool: {other}"),
            ));
        }
    };
    Ok(outcome)
}

fn required_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("`{key}` is required and must be a non-empty string"))
}

fn bounded_u32(args: &Map<String, Value>, key: &str, default: u32, max: u32) -> u32 {
    args.get(key)
        .and_then(Value::as_u64)
        .map_or(default, |v| u32::try_from(v).unwrap_or(max))
        .clamp(1, max)
}

fn meeting_id(args: &Map<String, Value>) -> Result<MeetingId, String> {
    MeetingId::new(required_str(args, "meeting_id")?).map_err(|e| e.to_string())
}

fn store_failure(err: impl Into<DaemonError>) -> String {
    err.into().to_string()
}

fn search_meetings(server: &McpServer, args: &Map<String, Value>) -> ToolResult {
    let query = required_str(args, "query")?;
    let limit = bounded_u32(args, "limit", 10, 50);
    // Where a word occurs in a transcript is transcript content: it follows the same rule as
    // `get_meeting`, so withheld transcripts are not searched at all.
    let hits = if server.transcripts_withheld() {
        server.store.search_notes(query, limit)
    } else {
        server.store.search(query, limit)
    }
    .map_err(store_failure)?;
    let hits: Vec<Value> = hits
        .iter()
        .map(|hit| {
            json!({
                "meeting_id": hit.meeting_id.as_str(),
                "source_type": match hit.source {
                    HitSource::Transcript => "transcript",
                    HitSource::Note => "note",
                    HitSource::Title => "title",
                    HitSource::Semantic => "semantic",
                },
                "timestamp_ms": hit.timestamp_ms,
                "snippet": hit.snippet.as_str(),
                "deep_link": hit.meeting_id.play_link(seconds(hit.timestamp_ms)),
            })
        })
        .collect();
    Ok(json!({ "hits": hits }))
}

fn seconds(ms: i64) -> u32 {
    u32::try_from((ms / 1_000).max(0)).unwrap_or(u32::MAX)
}

fn list_meetings(server: &McpServer, args: &Map<String, Value>) -> ToolResult {
    let limit = bounded_u32(args, "limit", 20, 100);
    let meetings = server
        .store
        .list_meetings_page(limit, 0)
        .map_err(store_failure)?;
    let meetings: Vec<MeetingDto> = meetings.iter().map(MeetingDto::from).collect();
    Ok(json!({ "meetings": meetings }))
}

fn get_meeting(server: &McpServer, args: &Map<String, Value>) -> ToolResult {
    let id = meeting_id(args)?;
    let want_transcript = args
        .get("include_transcript")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if want_transcript && server.transcripts_withheld() {
        return Err(TRANSCRIPTS_WITHHELD.to_owned());
    }
    let meeting = server
        .store
        .get_meeting(&id)
        .map_err(store_failure)?
        .ok_or_else(|| format!("meeting not found: {id}"))?;
    let notes: Vec<Value> = server
        .store
        .list_notes(&id)
        .map_err(store_failure)?
        .iter()
        .map(|n| json!({ "timestamp_ms": n.timestamp_ms, "content_md": n.content_md }))
        .collect();
    let actions: Vec<ActionCardDto> = server
        .store
        .list_action_cards(&id)
        .map_err(store_failure)?
        .iter()
        .map(ActionCardDto::from)
        .collect();
    let mut out = json!({
        "meeting": MeetingDto::from(&meeting),
        "deep_link": id.play_link(0),
        "notes": notes,
        "actions": actions,
    });
    if want_transcript {
        let limit = bounded_u32(args, "segment_limit", 200, 1_000) as usize;
        let segments = server.store.list_segments(&id).map_err(store_failure)?;
        let truncated = segments.len() > limit;
        out["transcript"] = segments
            .iter()
            .take(limit)
            .map(|s| {
                json!({
                    "source": s.source.as_str(),
                    "start_ms": s.start_ms,
                    "end_ms": s.end_ms,
                    "text": s.text,
                })
            })
            .collect();
        out["transcript_truncated"] = Value::Bool(truncated);
    }
    Ok(out)
}

fn propose_action_card(server: &McpServer, args: &Map<String, Value>) -> ToolResult {
    let meeting_id = meeting_id(args)?;
    let kind = ActionKind::parse(required_str(args, "kind")?).map_err(|e| e.to_string())?;
    let title = required_str(args, "title")?;
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(format!(
            "`title` is limited to {MAX_TITLE_CHARS} characters"
        ));
    }
    let payload = match args.get("payload") {
        None | Some(Value::Null) => json!({}),
        Some(p @ Value::Object(_)) => p.clone(),
        Some(_) => return Err("`payload` must be a JSON object".to_owned()),
    };
    let payload_json = payload.to_string();
    if payload_json.len() > MAX_PAYLOAD_BYTES {
        return Err(format!("`payload` is limited to {MAX_PAYLOAD_BYTES} bytes"));
    }
    let quote = args
        .get("source_quote")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if quote
        .as_deref()
        .is_some_and(|q| q.chars().count() > MAX_QUOTE_CHARS)
    {
        return Err(format!(
            "`source_quote` is limited to {MAX_QUOTE_CHARS} characters"
        ));
    }
    let source_ts_ms = match args.get("source_ts_ms") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_i64()
                .filter(|ms| *ms >= 0)
                .ok_or("`source_ts_ms` must be a non-negative integer")?,
        ),
    };
    server
        .store
        .get_meeting(&meeting_id)
        .map_err(store_failure)?
        .ok_or_else(|| format!("meeting not found: {meeting_id}"))?;

    // `state` and any approval hint in the arguments are ignored on purpose: the sink only
    // creates proposals.
    let card = server
        .proposals
        .propose(Proposal {
            meeting_id,
            kind,
            title: title.to_owned(),
            payload_json,
            source_quote: quote,
            source_ts_ms,
        })
        .map_err(|err| err.to_string())?;
    Ok(json!({
        "action_card": ActionCardDto::from(&card),
        "next_step": "A person must approve this card in the Followgrid desktop app.",
    }))
}
