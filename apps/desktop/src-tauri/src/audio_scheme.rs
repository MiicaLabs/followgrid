//! The `followgrid-audio` scheme: the main window's player reads a meeting's audio from here.
//!
//! Answers `GET` and `HEAD` on `/<meeting id>` with HTTP ranges. Any other window, method or
//! id gets an error with no detail: audio never goes into a message.

use followgrid_daemon::MeetingAudio;
use tauri::http::{Method, Request, Response, StatusCode, header};

pub(crate) const SCHEME: &str = "followgrid-audio";

/// The most one answer carries; the player asks again as it plays.
const MAX_SLICE: u64 = 4 * 1024 * 1024;

/// What the handler needs from a meeting's audio.
pub(crate) trait Track {
    fn len(&self) -> u64;
    fn read(&self, start: u64, end: u64) -> Result<Vec<u8>, ()>;
}

impl Track for MeetingAudio {
    fn len(&self) -> u64 {
        MeetingAudio::len(self)
    }

    fn read(&self, start: u64, end: u64) -> Result<Vec<u8>, ()> {
        MeetingAudio::read(self, start, end).map_err(|_| ())
    }
}

pub(crate) enum Lookup {
    BadId,
    Failed,
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = code;
    response
}

/// The inclusive byte range a `Range` header asks for, capped at one slice; `Err` when it cannot
/// be satisfied or is not a single `bytes` range.
fn parse_range(value: &str, len: u64) -> Result<(u64, u64), ()> {
    let spec = value.strip_prefix("bytes=").ok_or(())?;
    if spec.contains(',') {
        return Err(());
    }
    let (from, to) = spec.split_once('-').ok_or(())?;
    let (start, end) = if from.is_empty() {
        let suffix: u64 = to.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        (len.saturating_sub(suffix), len - 1)
    } else {
        let start: u64 = from.parse().map_err(|_| ())?;
        let end = if to.is_empty() {
            len - 1
        } else {
            to.parse::<u64>().map_err(|_| ())?.min(len - 1)
        };
        (start, end)
    };
    if start >= len || start > end {
        return Err(());
    }
    Ok((start, end.min(start + MAX_SLICE - 1)))
}

pub(crate) fn respond(
    window: &str,
    request: &Request<Vec<u8>>,
    find: impl Fn(&str) -> Result<Option<Box<dyn Track>>, Lookup>,
) -> Response<Vec<u8>> {
    if window != crate::windows::MAIN {
        return status(StatusCode::FORBIDDEN);
    }
    let head = request.method() == Method::HEAD;
    if !head && request.method() != Method::GET {
        return status(StatusCode::METHOD_NOT_ALLOWED);
    }
    let id = request.uri().path().trim_matches('/');
    let track = match find(id) {
        Ok(Some(track)) => track,
        Ok(None) => return status(StatusCode::NOT_FOUND),
        Err(Lookup::BadId) => return status(StatusCode::BAD_REQUEST),
        Err(Lookup::Failed) => return status(StatusCode::INTERNAL_SERVER_ERROR),
    };
    let len = track.len();
    let asked = request
        .headers()
        .get(header::RANGE)
        .map(|v| v.to_str().unwrap_or_default());
    let (start, end) = match asked {
        Some(value) => match parse_range(value, len) {
            Ok(range) => range,
            Err(()) => {
                let mut response = status(StatusCode::RANGE_NOT_SATISFIABLE);
                response.headers_mut().insert(
                    header::CONTENT_RANGE,
                    format!("bytes */{len}")
                        .parse()
                        .unwrap_or_else(|_| header::HeaderValue::from_static("bytes */0")),
                );
                return response;
            }
        },
        None => (0, (len - 1).min(MAX_SLICE - 1)),
    };
    let partial = asked.is_some() || end + 1 < len;
    let body = if head {
        Vec::new()
    } else {
        match track.read(start, end + 1) {
            Ok(bytes) => bytes,
            Err(()) => return status(StatusCode::INTERNAL_SERVER_ERROR),
        }
    };
    let mut response = Response::new(body);
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static(followgrid_daemon::WAV_MIME),
    );
    headers.insert(
        header::ACCEPT_RANGES,
        header::HeaderValue::from_static("bytes"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_LENGTH, (end + 1 - start).into());
    if partial && let Ok(value) = format!("bytes {start}-{end}/{len}").parse() {
        headers.insert(header::CONTENT_RANGE, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track whose byte `i` is `i % 251`.
    struct Counting(u64);

    impl Track for Counting {
        fn len(&self) -> u64 {
            self.0
        }

        fn read(&self, start: u64, end: u64) -> Result<Vec<u8>, ()> {
            Ok((start..end).map(|i| (i % 251) as u8).collect())
        }
    }

    fn find(id: &str) -> Result<Option<Box<dyn Track>>, Lookup> {
        match id {
            "m-1" => Ok(Some(Box::new(Counting(1_000)))),
            "big" => Ok(Some(Box::new(Counting(MAX_SLICE * 2 + 10)))),
            "broken" => Err(Lookup::Failed),
            "bad-id" => Err(Lookup::BadId),
            _ => Ok(None),
        }
    }

    fn get(window: &str, method: Method, id: &str, range: Option<&str>) -> Response<Vec<u8>> {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{SCHEME}://localhost/{id}"));
        if let Some(range) = range {
            request = request.header(header::RANGE, range);
        }
        respond(window, &request.body(Vec::new()).unwrap(), find)
    }

    fn header_of(response: &Response<Vec<u8>>, name: header::HeaderName) -> String {
        response.headers()[name].to_str().unwrap().to_owned()
    }

    #[test]
    fn a_whole_small_track_is_a_200_with_its_type_and_length() {
        let r = get("main", Method::GET, "m-1", None);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.body().len(), 1_000);
        assert_eq!(header_of(&r, header::CONTENT_TYPE), "audio/wav");
        assert_eq!(header_of(&r, header::ACCEPT_RANGES), "bytes");
        assert_eq!(header_of(&r, header::CONTENT_LENGTH), "1000");
    }

    #[test]
    fn closed_open_ended_and_suffix_ranges() {
        let r = get("main", Method::GET, "m-1", Some("bytes=10-19"));
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(r.body(), &(10..20).map(|i| i as u8).collect::<Vec<_>>());
        assert_eq!(header_of(&r, header::CONTENT_RANGE), "bytes 10-19/1000");

        let r = get("main", Method::GET, "m-1", Some("bytes=990-"));
        assert_eq!(header_of(&r, header::CONTENT_RANGE), "bytes 990-999/1000");

        let r = get("main", Method::GET, "m-1", Some("bytes=-4"));
        assert_eq!(header_of(&r, header::CONTENT_RANGE), "bytes 996-999/1000");

        // An end past the file is clamped to its last byte.
        let r = get("main", Method::GET, "m-1", Some("bytes=995-5000"));
        assert_eq!(header_of(&r, header::CONTENT_RANGE), "bytes 995-999/1000");
    }

    #[test]
    fn a_long_track_is_answered_in_slices() {
        let r = get("main", Method::GET, "big", Some("bytes=0-"));
        assert_eq!(r.body().len() as u64, MAX_SLICE);
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        let r = get("main", Method::GET, "big", None);
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(r.body().len() as u64, MAX_SLICE);
    }

    #[test]
    fn unsatisfiable_or_unreadable_ranges_are_a_416() {
        for range in [
            "bytes=1000-",
            "bytes=20-10",
            "bytes=-0",
            "bytes=0-1,5-6",
            "items=0-1",
            "bytes=a-b",
        ] {
            let r = get("main", Method::GET, "m-1", Some(range));
            assert_eq!(r.status(), StatusCode::RANGE_NOT_SATISFIABLE, "{range}");
            assert_eq!(header_of(&r, header::CONTENT_RANGE), "bytes */1000");
        }
    }

    #[test]
    fn head_has_the_headers_and_no_body() {
        let r = get("main", Method::HEAD, "m-1", Some("bytes=0-9"));
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert!(r.body().is_empty());
        assert_eq!(header_of(&r, header::CONTENT_LENGTH), "10");
    }

    #[test]
    fn only_the_main_window_a_get_and_a_known_meeting_are_served() {
        assert_eq!(
            get("popover", Method::GET, "m-1", None).status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            get("other", Method::GET, "m-1", None).status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            get("main", Method::POST, "m-1", None).status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        assert_eq!(
            get("main", Method::GET, "nope", None).status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            get("main", Method::GET, "bad-id", None).status(),
            StatusCode::BAD_REQUEST
        );
        let broken = get("main", Method::GET, "broken", None);
        assert_eq!(broken.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(broken.body().is_empty());
    }
}
