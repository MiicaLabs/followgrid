//! Local MCP server: JSON-RPC 2.0, one message per line, over any `BufRead`/`Write` pair.
//!
//! The server reads through a [`ReadOnlyStore`], so it never owns the writer. It can only
//! hand *proposed* action cards to a [`ProposalSink`]; approving or executing an action
//! is not reachable from here: it requires the desktop UI.

mod proposals;
mod rpc;
mod tools;

pub use proposals::{DesktopRequired, Proposal, ProposalError, ProposalSink, StoreProposalSink};

use crate::config::ReadOnlyPolicy;
use followgrid_domain::PolicyProvider;
use followgrid_store::ReadOnlyStore;
use rpc::{INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR, RpcError};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::Arc;

const SUPPORTED_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

pub struct McpServer {
    pub(crate) store: ReadOnlyStore,
    pub(crate) proposals: Arc<dyn ProposalSink>,
    pub(crate) policy: Arc<dyn PolicyProvider>,
    pub(crate) allow_transcripts: bool,
}

impl McpServer {
    /// While Local Strict is on, transcript text is withheld unless `allow_transcripts`.
    #[must_use]
    pub fn new(
        store: ReadOnlyStore,
        proposals: Arc<dyn ProposalSink>,
        policy: Arc<dyn PolicyProvider>,
        allow_transcripts: bool,
    ) -> Self {
        Self {
            store,
            proposals,
            policy,
            allow_transcripts,
        }
    }

    /// For a process that does not own the data directory: reads only, and every proposal
    /// is refused, since only the desktop app can approve one. Local Strict applies when
    /// `local_strict` is set or the desktop app has it on.
    #[must_use]
    pub fn read_only(store: ReadOnlyStore, local_strict: bool, allow_transcripts: bool) -> Self {
        let policy = ReadOnlyPolicy {
            store: store.clone(),
            forced: local_strict,
        };
        Self::new(
            store,
            Arc::new(DesktopRequired),
            Arc::new(policy),
            allow_transcripts,
        )
    }

    /// Transcript bodies must not leave: Local Strict is on and nobody opted in.
    pub(crate) fn transcripts_withheld(&self) -> bool {
        self.policy.local_strict() && !self.allow_transcripts
    }

    /// Serves requests until the reader reaches end of input.
    ///
    /// Only protocol messages are written to `writer`; nothing is logged there.
    pub fn serve<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> io::Result<()> {
        for line in reader.lines() {
            let line = line?;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_line(line) {
                writeln!(writer, "{response}")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    /// Handles one message; `None` for notifications and client responses.
    pub fn handle_line(&self, line: &str) -> Option<Value> {
        let Ok(Value::Object(message)) = serde_json::from_str::<Value>(line) else {
            let kind = if serde_json::from_str::<Value>(line).is_err() {
                (PARSE_ERROR, "Parse error")
            } else {
                (INVALID_REQUEST, "Invalid Request")
            };
            return Some(rpc::failure(&Value::Null, &RpcError::new(kind.0, kind.1)));
        };
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str);
        let Some(method) = method else {
            // A response to something we never asked: ignore it.
            if message.contains_key("result") || message.contains_key("error") {
                return None;
            }
            return Some(rpc::failure(
                &id.unwrap_or(Value::Null),
                &RpcError::new(INVALID_REQUEST, "Invalid Request"),
            ));
        };
        let id_is_valid = id.as_ref().is_none_or(|v| v.is_string() || v.is_number());
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || !id_is_valid {
            return Some(rpc::failure(
                &id.unwrap_or(Value::Null),
                &RpcError::new(INVALID_REQUEST, "Invalid Request"),
            ));
        }
        let params = message.get("params").unwrap_or(&Value::Null);
        let outcome = self.route(method, params);
        // Notifications never get a reply, not even an error.
        let id = id?;
        Some(match outcome {
            Ok(result) => rpc::success(&id, result),
            Err(error) => rpc::failure(&id, &error),
        })
    }

    fn route(&self, method: &str, params: &Value) -> Result<Value, RpcError> {
        match method {
            "initialize" => Ok(initialize(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools::definitions() })),
            "tools/call" => self.call_tool(params),
            _ => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {method}"),
            )),
        }
    }

    fn call_tool(&self, params: &Value) -> Result<Value, RpcError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::new(INVALID_PARAMS, "tools/call requires a tool name"))?;
        let empty = json!({});
        let arguments = params.get("arguments").unwrap_or(&empty);
        let outcome = tools::call(self, name, arguments)?;
        Ok(match outcome {
            Ok(value) => json!({
                "content": [{ "type": "text", "text": value.to_string() }],
                "structuredContent": value,
                "isError": false,
            }),
            Err(message) => json!({
                "content": [{ "type": "text", "text": message }],
                "isError": true,
            }),
        })
    }
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|v| SUPPORTED_VERSIONS.contains(v))
        .unwrap_or(SUPPORTED_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "followgrid", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "Read meetings, notes and transcripts. propose_action_card only drafts \
                         a card for review; a person approves it in the Followgrid desktop app.",
    })
}

#[cfg(test)]
mod tests;
