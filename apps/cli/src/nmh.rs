//! Chrome native messaging framing and the request handler of `followgrid-nmh`.
//!
//! Each message is UTF-8 JSON preceded by its byte length as a native-endian `u32`.
//! Anything other than framed messages on stdout would corrupt the stream.

use serde_json::{Value, json};
use std::io::{self, ErrorKind, Read, Write};
use thiserror::Error;

/// Chrome allows far more inbound, but nothing legitimate here comes close to this.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Error)]
pub enum NmhError {
    #[error("i/o error: {0}")]
    Io(#[from] io::Error),
    #[error("stream ended inside the 4-byte length header")]
    TruncatedHeader,
    #[error("stream ended after {got} of {expected} message bytes")]
    TruncatedBody { expected: usize, got: usize },
    #[error("message of {len} bytes exceeds the {max} byte limit")]
    TooLarge { len: usize, max: usize },
    #[error("message is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
}

/// Reads until `buf` is full or the stream ends; returns how many bytes arrived.
fn read_fully<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(filled)
}

/// Next message, or `None` when the stream closes cleanly between messages.
///
/// [`NmhError::InvalidJson`] leaves the stream positioned at the next frame, so a
/// caller may keep going; every other error means the framing can no longer be trusted.
pub fn read_message<R: Read>(reader: &mut R) -> Result<Option<Value>, NmhError> {
    let mut header = [0u8; 4];
    match read_fully(reader, &mut header)? {
        0 => return Ok(None),
        4 => {}
        _ => return Err(NmhError::TruncatedHeader),
    }
    let len = u32::from_ne_bytes(header) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(NmhError::TooLarge {
            len,
            max: MAX_MESSAGE_BYTES,
        });
    }
    let mut body = vec![0u8; len];
    let got = read_fully(reader, &mut body)?;
    if got < len {
        return Err(NmhError::TruncatedBody { expected: len, got });
    }
    Ok(Some(serde_json::from_slice(&body)?))
}

pub fn write_message<W: Write>(writer: &mut W, message: &Value) -> Result<(), NmhError> {
    let body = serde_json::to_vec(message)?;
    if body.len() > MAX_MESSAGE_BYTES {
        return Err(NmhError::TooLarge {
            len: body.len(),
            max: MAX_MESSAGE_BYTES,
        });
    }
    // The cast cannot truncate: the length is at most MAX_MESSAGE_BYTES.
    let header = (body.len() as u32).to_ne_bytes();
    writer.write_all(&header)?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}

/// What the handler may report about the world.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub version: &'a str,
    /// Whether the resident app could be reached. There is no local channel to it yet,
    /// so the binary always passes `false`.
    pub daemon_reachable: bool,
}

fn failure(id: &Value, code: &str, message: &str) -> Value {
    json!({ "id": id, "ok": false, "error": { "code": code, "message": message } })
}

/// Turns one request into its response; never panics on hostile input.
#[must_use]
pub fn handle_request(request: &Value, ctx: &Context<'_>) -> Value {
    let id = request.get("id").filter(|v| v.is_string()).cloned();
    let (Some(id), Some(kind)) = (id, request.get("type").and_then(Value::as_str)) else {
        return failure(
            &Value::Null,
            "bad_request",
            "expected { id: string, type: string, payload? }",
        );
    };
    match kind {
        "ping" => {
            json!({ "id": id, "ok": true, "payload": { "pong": true, "version": ctx.version } })
        }
        "status" => {
            let daemon = if ctx.daemon_reachable {
                "reachable"
            } else {
                "unreachable"
            };
            json!({ "id": id, "ok": true, "payload": { "daemon": daemon, "version": ctx.version } })
        }
        other => failure(
            &id,
            "unsupported",
            &format!("unsupported request type: {other}"),
        ),
    }
}

/// Answers requests until the browser closes the pipe.
pub fn serve<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    ctx: &Context<'_>,
) -> Result<(), NmhError> {
    loop {
        match read_message(reader) {
            Ok(Some(request)) => write_message(writer, &handle_request(&request, ctx))?,
            Ok(None) => return Ok(()),
            // The frame was consumed intact, so the stream is still usable.
            Err(NmhError::InvalidJson(err)) => {
                let message = format!("message is not valid JSON: {err}");
                write_message(writer, &failure(&Value::Null, "bad_request", &message))?;
            }
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests;
