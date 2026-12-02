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

use std::time::Duration;

use followgrid_domain::{DomainError, HttpResponse, NetworkTransport, Result};
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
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
}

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
            proxied: client(config, proxying)?,
            direct: client(config, Proxying::Off)?,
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

fn client(config: HttpConfig, proxying: Proxying) -> Result<Client> {
    let builder = Client::builder()
        .tls_backend_rustls()
        .connect_timeout(config.connect_timeout)
        .timeout(config.request_timeout)
        // A redirect would replay the POST body, and the headers, on another host.
        .redirect(Policy::none())
        .user_agent(concat!("followgrid/", env!("CARGO_PKG_VERSION")));
    let builder = match proxying {
        Proxying::System => builder,
        Proxying::Off => builder.no_proxy(),
        #[cfg(test)]
        Proxying::Fixed(proxy) => builder.proxy(*proxy),
    };
    builder.build().map_err(network_error)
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

    #[test]
    fn unreachable_address_is_a_network_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        let err = direct().post_json(&url, &[], "{}").unwrap_err();
        assert!(matches!(err, DomainError::Network(_)), "{err:?}");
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
}
