//! Blocking HTTPS transport implementing the domain [`NetworkTransport`] port.
//!
//! TLS goes through rustls with the platform certificate verifier (Keychain on
//! macOS, the Windows certificate store, the system bundle on Linux), so roots
//! installed by a corporate IT department are honored without extra configuration.
//!
//! Proxy behavior: by default reqwest picks up the standard proxy environment
//! variables (and the system proxy settings on macOS and Windows). That keeps the
//! app working behind a corporate proxy; set [`HttpConfig::use_system_proxy`] to
//! `false` for a direct connection.
//!
//! The client is blocking: do not call it, or drop it, from inside an async
//! runtime thread. Use a blocking worker instead.

use std::io::Read;
use std::time::Duration;

use followgrid_domain::{DomainError, HttpResponse, NetworkTransport, Result};
use reqwest::blocking::{Client, ClientBuilder, RequestBuilder};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, RANGE};
use reqwest::redirect::Policy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpConfig {
    pub connect_timeout: Duration,
    /// Whole-request deadline, including reading the body.
    pub request_timeout: Duration,
    pub use_system_proxy: bool,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(60),
            use_system_proxy: true,
        }
    }
}

/// Two clients: a request to this machine never goes through a proxy, so a proxy cannot
/// receive what Local Strict lets through only because it stays on the machine.
#[derive(Debug)]
pub struct SystemTlsTransport {
    proxied: Client,
    direct: Client,
    /// Follows `https` redirects and has no whole-request deadline, for large files.
    download: Client,
}

#[derive(Clone)]
enum Proxying {
    System,
    Off,
    #[cfg(test)]
    Fixed(Box<reqwest::Proxy>),
}

impl SystemTlsTransport {
    pub fn new() -> Result<Self> {
        Self::with_config(HttpConfig::default())
    }

    pub fn with_config(config: HttpConfig) -> Result<Self> {
        let proxying = if config.use_system_proxy {
            Proxying::System
        } else {
            Proxying::Off
        };
        Self::build(config, proxying)
    }

    fn build(config: HttpConfig, proxying: Proxying) -> Result<Self> {
        Ok(Self {
            proxied: client(config, proxying.clone())?,
            direct: client(config, Proxying::Off)?,
            download: download_client(config, proxying)?,
        })
    }

    fn client_for(&self, url: &str) -> &Client {
        if is_this_machine(url) {
            &self.direct
        } else {
            &self.proxied
        }
    }
}

fn builder(config: HttpConfig, proxying: Proxying) -> ClientBuilder {
    let builder = Client::builder()
        .tls_backend_rustls()
        .connect_timeout(config.connect_timeout)
        .user_agent(concat!("followgrid/", env!("CARGO_PKG_VERSION")));
    match proxying {
        Proxying::System => builder,
        Proxying::Off => builder.no_proxy(),
        #[cfg(test)]
        Proxying::Fixed(proxy) => builder.proxy(*proxy),
    }
}

fn client(config: HttpConfig, proxying: Proxying) -> Result<Client> {
    builder(config, proxying)
        .timeout(config.request_timeout)
        // A redirect would replay the POST body, and the headers, on another host.
        .redirect(Policy::none())
        .build()
        .map_err(network_error)
}

const MAX_REDIRECTS: usize = 5;

/// Whether a download may follow a redirect to `next` after `hops` earlier ones. A download
/// sends only a GET with no credentials, so a redirect leaks nothing; `https` keeps the
/// bytes from being swapped on the way.
fn may_follow(next: &reqwest::Url, hops: usize) -> bool {
    next.scheme() == "https" && hops < MAX_REDIRECTS
}

/// No whole-request deadline, since a model is gigabytes. TCP keepalive ends a connection
/// whose peer is gone; a peer that stays connected and silent is not detected.
fn download_client(config: HttpConfig, proxying: Proxying) -> Result<Client> {
    builder(config, proxying)
        .timeout(None)
        .tcp_keepalive(Duration::from_secs(30))
        .redirect(Policy::custom(|attempt| {
            if may_follow(attempt.url(), attempt.previous().len()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(network_error)
}

/// `localhost`, `127.0.0.1` or `[::1]`, the hosts Local Strict treats as this machine.
fn is_this_machine(url: &str) -> bool {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| matches!(h, "localhost" | "127.0.0.1" | "[::1]"))
        })
        .unwrap_or(false)
}

/// Drops the URL from the message: query strings can carry credentials.
fn network_error(err: reqwest::Error) -> DomainError {
    if err.is_timeout() {
        return DomainError::timed_out();
    }
    DomainError::Network(err.without_url().to_string())
}

fn build_headers(headers: &[(String, String)]) -> Result<HeaderMap> {
    let mut map = HeaderMap::new();
    map.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    for (name, value) in headers {
        let name =
            HeaderName::from_bytes(name.as_bytes()).map_err(|_| DomainError::InvalidValue {
                field: "header name",
                value: name.clone(),
            })?;
        // The value may be a token, so it is not echoed back.
        let value = HeaderValue::from_str(value).map_err(|_| DomainError::InvalidValue {
            field: "header value",
            value: name.to_string(),
        })?;
        map.insert(name, value);
    }
    Ok(map)
}

impl SystemTlsTransport {
    fn send(request: RequestBuilder, headers: &[(String, String)]) -> Result<HttpResponse> {
        let response = request
            .headers(build_headers(headers)?)
            .send()
            .map_err(network_error)?;
        let status = response.status().as_u16();
        let body = response.text().map_err(network_error)?;
        Ok(HttpResponse { status, body })
    }
}

impl NetworkTransport for SystemTlsTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<HttpResponse> {
        Self::send(
            self.client_for(url)
                .post(url)
                .body(body.as_bytes().to_vec()),
            headers,
        )
    }

    /// A `Content-Type` among `headers` replaces the JSON default.
    fn post_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<HttpResponse> {
        Self::send(self.client_for(url).post(url).body(body.to_vec()), headers)
    }

    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse> {
        Self::send(self.client_for(url).get(url), headers)
    }

    fn download(
        &self,
        url: &str,
        start: u64,
        sink: &mut dyn FnMut(u64, &[u8]) -> Result<()>,
    ) -> Result<u16> {
        let mut request = self.download.get(url);
        if start > 0 {
            request = request.header(RANGE, format!("bytes={start}-"));
        }
        let mut response = request.send().map_err(network_error)?;
        let status = response.status().as_u16();
        let mut offset = match status {
            200 => 0,
            206 => start,
            _ => return Ok(status),
        };
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let read = response
                .read(&mut chunk)
                .map_err(|err| DomainError::Network(err.to_string()))?;
            if read == 0 {
                return Ok(status);
            }
            sink(offset, &chunk[..read])?;
            offset += read as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    fn direct() -> SystemTlsTransport {
        SystemTlsTransport::with_config(HttpConfig {
            use_system_proxy: false,
            request_timeout: Duration::from_secs(5),
            ..HttpConfig::default()
        })
        .unwrap()
    }

    /// Serves one request, replies with `status`/`reply`, and hands back the raw request.
    fn serve_once(status: &str, reply: &'static str) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/echo", listener.local_addr().unwrap());
        let status = status.to_owned();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 1024];
            loop {
                let n = stream.read(&mut buf).unwrap();
                raw.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&raw).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if body.len() >= len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            tx.send(String::from_utf8_lossy(&raw).into_owned()).unwrap();
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        (url, rx)
    }

    #[test]
    fn post_json_roundtrip() {
        let (url, rx) = serve_once("200 OK", r#"{"ok":true}"#);
        let headers = vec![("Authorization".to_owned(), "Bearer t0ken".to_owned())];
        let resp = direct().post_json(&url, &headers, r#"{"a":1}"#).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, r#"{"ok":true}"#);

        let request = rx.recv().unwrap();
        let lower = request.to_ascii_lowercase();
        assert!(request.starts_with("POST /v1/echo HTTP/1.1"));
        assert!(lower.contains("authorization: bearer t0ken"));
        assert!(lower.contains("content-type: application/json"));
        assert!(lower.contains("user-agent: followgrid/"));
        assert!(request.ends_with(r#"{"a":1}"#));
    }

    #[test]
    fn post_bytes_sends_the_body_with_the_given_content_type() {
        let (url, rx) = serve_once("200 OK", "{}");
        let headers = vec![("Content-Type".to_owned(), "audio/wav".to_owned())];
        let resp = direct().post_bytes(&url, &headers, b"RIFFdata").unwrap();
        assert_eq!(resp.status, 200);

        let request = rx.recv().unwrap();
        let lower = request.to_ascii_lowercase();
        assert!(lower.contains("content-type: audio/wav"));
        assert!(!lower.contains("application/json"));
        assert!(request.ends_with("RIFFdata"));
    }

    #[test]
    fn get_sends_the_headers_without_a_body() {
        let (url, rx) = serve_once("200 OK", r#"{"data":[]}"#);
        let headers = vec![("Authorization".to_owned(), "Bearer t0ken".to_owned())];
        let resp = direct().get(&url, &headers).unwrap();
        assert_eq!(resp.body, r#"{"data":[]}"#);

        let request = rx.recv().unwrap();
        assert!(request.starts_with("GET /v1/echo HTTP/1.1"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer t0ken")
        );
        assert!(request.ends_with("\r\n\r\n"));
    }

    #[test]
    fn this_machine_bypasses_the_proxy_and_other_hosts_do_not() {
        let (proxy_url, proxy_rx) = serve_once("200 OK", "via proxy");
        let proxy = reqwest::Proxy::all(proxy_url.trim_end_matches("/v1/echo")).unwrap();
        let transport = SystemTlsTransport::build(
            HttpConfig {
                request_timeout: Duration::from_secs(5),
                ..HttpConfig::default()
            },
            Proxying::Fixed(Box::new(proxy)),
        )
        .unwrap();

        let (local_url, local_rx) = serve_once("200 OK", "direct");
        assert_eq!(
            transport.post_json(&local_url, &[], "{}").unwrap().body,
            "direct"
        );
        assert!(local_rx.recv().unwrap().starts_with("POST /v1/echo"));
        assert!(proxy_rx.try_recv().is_err());

        let remote = transport.post_json("http://api.example.test/v1/echo", &[], "{}");
        assert_eq!(remote.unwrap().body, "via proxy");
        assert!(proxy_rx.recv().unwrap().contains("api.example.test"));
    }

    #[test]
    fn only_the_hosts_local_strict_trusts_count_as_this_machine() {
        for url in [
            "http://localhost:1/x",
            "http://127.0.0.1/x",
            "http://[::1]:8080/x",
            "http://LOCALHOST/x",
        ] {
            assert!(is_this_machine(url), "{url}");
        }
        for url in [
            "http://localhost.example.test/x",
            "http://127.0.0.1@evil.test/x",
            "http://[::1]evil.test/x",
            "http://127.0.0.2/x",
            "https://api.example.test/x",
            "not a url",
        ] {
            assert!(!is_this_machine(url), "{url}");
        }
    }

    #[test]
    fn error_status_is_returned_not_raised() {
        let (url, _rx) = serve_once("429 Too Many Requests", "slow down");
        let resp = direct().post_json(&url, &[], "{}").unwrap();
        assert_eq!(resp.status, 429);
        assert_eq!(resp.body, "slow down");
    }

    /// Local Strict checks only the first URL, so following a redirect would let a server on
    /// this machine send the request on to another host.
    #[test]
    fn a_redirect_is_returned_not_followed() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let status = format!(
            "307 Temporary Redirect\r\nLocation: http://{}/",
            elsewhere.local_addr().unwrap()
        );
        type Call = fn(&SystemTlsTransport, &str) -> Result<HttpResponse>;
        let calls: [Call; 3] = [
            |transport, url| transport.post_json(url, &[], "{}"),
            |transport, url| transport.post_bytes(url, &[], b"{}"),
            |transport, url| transport.get(url, &[]),
        ];
        let transport = direct();
        for call in calls {
            let (url, _rx) = serve_once(&status, "");
            assert_eq!(call(&transport, &url).unwrap().status, 307);
            // A followed redirect would have connected before the call returned.
            let err = elsewhere.accept().unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
        }
    }

    #[test]
    fn unreachable_address_is_a_network_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        let err = direct().post_json(&url, &[], "{}").unwrap_err();
        assert!(matches!(err, DomainError::Network(_)), "{err:?}");
    }

    #[test]
    fn a_server_that_never_answers_is_a_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        thread::spawn(move || {
            let _held = listener.accept();
            thread::sleep(Duration::from_secs(3));
        });
        let transport = SystemTlsTransport::with_config(HttpConfig {
            use_system_proxy: false,
            request_timeout: Duration::from_millis(300),
            ..HttpConfig::default()
        })
        .unwrap();
        let err = transport.post_json(&url, &[], "{}").unwrap_err();
        assert!(err.is_timeout(), "{err:?}");
    }

    #[test]
    fn invalid_header_is_rejected_without_echoing_the_value() {
        let headers = vec![("X-Token".to_owned(), "bad\nvalue".to_owned())];
        let err = direct()
            .post_json("http://127.0.0.1:1/", &headers, "{}")
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidValue { .. }));
        assert!(!format!("{err}").contains("bad"));
    }

    /// Serves one request and answers with whatever `reply` builds from its raw head.
    fn serve_with(reply: impl FnOnce(&str) -> String + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 1024];
            while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
            }
            let response = reply(&String::from_utf8_lossy(&raw));
            stream.write_all(response.as_bytes()).unwrap();
        });
        url
    }

    fn reply(status: &str, extra: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
            body.len()
        )
    }

    /// Status, offset of the first chunk and every byte received.
    fn fetch(url: &str, start: u64) -> (u16, Option<u64>, Vec<u8>) {
        let (mut first, mut bytes) = (None, Vec::new());
        let status = direct()
            .download(url, start, &mut |offset, chunk| {
                first.get_or_insert(offset);
                bytes.extend_from_slice(chunk);
                Ok(())
            })
            .unwrap();
        (status, first, bytes)
    }

    #[test]
    fn download_streams_the_whole_body_from_offset_zero() {
        let url = serve_with(|head| {
            assert!(!head.to_ascii_lowercase().contains("range:"));
            reply("200 OK", "", "0123456789")
        });
        assert_eq!(fetch(&url, 0), (200, Some(0), b"0123456789".to_vec()));
    }

    #[test]
    fn download_resumes_with_a_range_header() {
        let url = serve_with(|head| {
            assert!(head.to_ascii_lowercase().contains("range: bytes=4-"));
            reply("206 Partial Content", "", "456789")
        });
        assert_eq!(fetch(&url, 4), (206, Some(4), b"456789".to_vec()));
    }

    #[test]
    fn a_server_that_ignores_range_restarts_at_offset_zero() {
        let url = serve_with(|_| reply("200 OK", "", "0123456789"));
        assert_eq!(fetch(&url, 4), (200, Some(0), b"0123456789".to_vec()));
    }

    #[test]
    fn download_returns_an_error_status_without_calling_the_sink() {
        let url = serve_with(|_| reply("404 Not Found", "", "nope"));
        assert_eq!(fetch(&url, 0), (404, None, Vec::new()));
    }

    #[test]
    fn download_does_not_follow_a_redirect_to_http() {
        let url = serve_with(|_| reply("302 Found", "Location: http://127.0.0.1:1/x\r\n", ""));
        assert_eq!(fetch(&url, 0), (302, None, Vec::new()));
    }

    #[test]
    fn a_failing_sink_stops_the_download() {
        let url = serve_with(|_| reply("200 OK", "", "0123456789"));
        let err = direct()
            .download(&url, 0, &mut |_, _| {
                Err(DomainError::Network("disk full".to_owned()))
            })
            .unwrap_err();
        assert!(matches!(err, DomainError::Network(m) if m == "disk full"));
    }

    #[test]
    fn only_https_redirects_within_the_limit_are_followed() {
        let https = reqwest::Url::parse("https://cdn.example.test/x").unwrap();
        let http = reqwest::Url::parse("http://cdn.example.test/x").unwrap();
        assert!(may_follow(&https, 0));
        assert!(may_follow(&https, MAX_REDIRECTS - 1));
        assert!(!may_follow(&https, MAX_REDIRECTS));
        assert!(!may_follow(&http, 0));
    }
}
