use super::*;
use std::io::Cursor;

fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_ne_bytes().to_vec();
    out.extend_from_slice(body);
    out
}

const CTX: Context<'static> = Context {
    version: "9.9.9",
    daemon_reachable: false,
};

#[test]
fn round_trips_a_message() {
    let message = json!({ "id": "1", "type": "ping", "payload": { "é": "ü" } });
    let mut wire = Vec::new();
    write_message(&mut wire, &message).unwrap();
    assert_eq!(&wire[..4], (wire.len() as u32 - 4).to_ne_bytes());
    let mut reader = Cursor::new(wire);
    assert_eq!(read_message(&mut reader).unwrap(), Some(message));
    assert_eq!(read_message(&mut reader).unwrap(), None);
}

#[test]
fn reads_consecutive_frames() {
    let mut wire = frame(br#"{"a":1}"#);
    wire.extend(frame(br#"{"b":2}"#));
    let mut reader = Cursor::new(wire);
    assert_eq!(read_message(&mut reader).unwrap(), Some(json!({"a":1})));
    assert_eq!(read_message(&mut reader).unwrap(), Some(json!({"b":2})));
    assert_eq!(read_message(&mut reader).unwrap(), None);
}

#[test]
fn empty_stream_is_a_clean_end() {
    assert_eq!(read_message(&mut Cursor::new(Vec::new())).unwrap(), None);
}

#[test]
fn truncated_header_is_an_error() {
    for len in 1..4 {
        let err = read_message(&mut Cursor::new(vec![1u8; len])).unwrap_err();
        assert!(matches!(err, NmhError::TruncatedHeader), "{len}");
    }
}

#[test]
fn truncated_body_is_an_error() {
    let mut wire = frame(br#"{"a":1}"#);
    wire.truncate(wire.len() - 2);
    let err = read_message(&mut Cursor::new(wire)).unwrap_err();
    assert!(matches!(
        err,
        NmhError::TruncatedBody {
            expected: 7,
            got: 5
        }
    ));
}

#[test]
fn oversize_incoming_is_rejected_before_reading_the_body() {
    let header = ((MAX_MESSAGE_BYTES + 1) as u32).to_ne_bytes().to_vec();
    let err = read_message(&mut Cursor::new(header)).unwrap_err();
    assert!(matches!(err, NmhError::TooLarge { .. }));
    let huge = u32::MAX.to_ne_bytes().to_vec();
    assert!(matches!(
        read_message(&mut Cursor::new(huge)).unwrap_err(),
        NmhError::TooLarge { .. }
    ));
    // Exactly at the limit is fine.
    let mut body = br#"{"p":""#.to_vec();
    body.resize(MAX_MESSAGE_BYTES - 2, b'x');
    body.extend_from_slice(br#""}"#);
    assert_eq!(body.len(), MAX_MESSAGE_BYTES);
    assert!(
        read_message(&mut Cursor::new(frame(&body)))
            .unwrap()
            .is_some()
    );
}

#[test]
fn oversize_outgoing_is_rejected_and_nothing_is_written() {
    let message = json!({ "payload": "x".repeat(MAX_MESSAGE_BYTES) });
    let mut wire = Vec::new();
    let err = write_message(&mut wire, &message).unwrap_err();
    assert!(matches!(err, NmhError::TooLarge { .. }));
    assert!(wire.is_empty());
}

#[test]
fn invalid_json_and_invalid_utf8_are_typed_errors() {
    for body in [&b"{nope"[..], &[0xff, 0xfe, b'{'][..], &b""[..]] {
        let err = read_message(&mut Cursor::new(frame(body))).unwrap_err();
        assert!(matches!(err, NmhError::InvalidJson(_)), "{body:?}");
    }
}

fn run(requests: &[Value]) -> Vec<Value> {
    let mut input = Vec::new();
    for request in requests {
        write_message(&mut input, request).unwrap();
    }
    let mut out = Vec::new();
    serve(&mut Cursor::new(input), &mut out, &CTX).unwrap();
    let mut reader = Cursor::new(out);
    std::iter::from_fn(|| read_message(&mut reader).unwrap()).collect()
}

#[test]
fn ping_status_and_unsupported() {
    let replies = run(&[
        json!({ "id": "a", "type": "ping", "payload": { "extensionVersion": "0.1.0" } }),
        json!({ "id": "b", "type": "status" }),
        json!({ "id": "c", "type": "launch_missiles" }),
    ]);
    assert_eq!(
        replies[0],
        json!({ "id": "a", "ok": true, "payload": { "pong": true, "version": "9.9.9" } })
    );
    assert_eq!(
        replies[1],
        json!({ "id": "b", "ok": true, "payload": { "daemon": "unreachable", "version": "9.9.9" } })
    );
    assert_eq!(replies[2]["ok"], false);
    assert_eq!(replies[2]["id"], "c");
    assert_eq!(replies[2]["error"]["code"], "unsupported");
    assert!(replies[2].get("payload").is_none());
}

#[test]
fn status_can_report_a_reachable_daemon() {
    let ctx = Context {
        daemon_reachable: true,
        ..CTX
    };
    let reply = handle_request(&json!({ "id": "x", "type": "status" }), &ctx);
    assert_eq!(reply["payload"]["daemon"], "reachable");
}

#[test]
fn malformed_requests_get_bad_request() {
    for request in [
        json!([1, 2]),
        json!("ping"),
        json!({ "type": "ping" }),
        json!({ "id": 5, "type": "ping" }),
        json!({ "id": "a" }),
        json!({ "id": "a", "type": 3 }),
    ] {
        let reply = handle_request(&request, &CTX);
        assert_eq!(reply["ok"], false, "{request}");
        assert_eq!(reply["error"]["code"], "bad_request", "{request}");
        assert_eq!(reply["id"], Value::Null);
    }
}

#[test]
fn serve_survives_invalid_json_but_stops_on_broken_framing() {
    let mut input = frame(b"{broken");
    write_message(&mut input, &json!({ "id": "a", "type": "ping" })).unwrap();
    let mut out = Vec::new();
    serve(&mut Cursor::new(input), &mut out, &CTX).unwrap();
    let mut reader = Cursor::new(out);
    let first = read_message(&mut reader).unwrap().unwrap();
    assert_eq!(first["error"]["code"], "bad_request");
    let second = read_message(&mut reader).unwrap().unwrap();
    assert_eq!(second["payload"]["pong"], true);

    let mut out = Vec::new();
    let err = serve(&mut Cursor::new(vec![9, 9]), &mut out, &CTX).unwrap_err();
    assert!(matches!(err, NmhError::TruncatedHeader));
    assert!(out.is_empty());
}

#[test]
fn clean_eof_ends_serve_without_output() {
    let mut out = Vec::new();
    serve(&mut Cursor::new(Vec::new()), &mut out, &CTX).unwrap();
    assert!(out.is_empty());
}
