//! Local Strict enforcement and local/remote provider selection.
//!
//! The policy is read on every call instead of being cached, so toggling Local
//! Strict at runtime takes effect on the very next request.

use followgrid_domain::{
    DomainError, HttpResponse, LlmProvider, NetworkTransport, PolicyProvider, Result,
};
use std::sync::Arc;

use crate::error::AiError;

/// Answers "may data leave this machine right now?".
#[derive(Clone)]
pub struct NetworkGuard {
    policy: Arc<dyn PolicyProvider>,
}

impl NetworkGuard {
    #[must_use]
    pub fn new(policy: Arc<dyn PolicyProvider>) -> Self {
        Self { policy }
    }

    pub fn check(&self) -> Result<()> {
        if self.policy.local_strict() {
            Err(DomainError::LocalStrictViolation)
        } else {
            Ok(())
        }
    }
}

impl NetworkGuard {
    /// Like [`check`](Self::check), except that a destination on this machine always passes:
    /// a request to a local model server sends nothing anywhere else.
    pub fn check_url(&self, url: &str) -> Result<()> {
        if is_loopback_url(url) {
            Ok(())
        } else {
            self.check()
        }
    }
}

/// Whether `url` is http(s) to `localhost`, `127.0.0.1` or `[::1]`, with no credentials in it.
#[must_use]
pub fn is_loopback_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = match authority.strip_prefix('[') {
        Some(inner) => inner.split_once(']').map(|(host, _)| host),
        None => authority.split(':').next(),
    };
    host.is_some_and(|h| {
        ["localhost", "127.0.0.1", "::1"]
            .iter()
            .any(|loopback| h.eq_ignore_ascii_case(loopback))
    })
}

/// Transport that refuses before any I/O while Local Strict is active.
pub struct GuardedTransport {
    guard: NetworkGuard,
    inner: Arc<dyn NetworkTransport>,
}

impl GuardedTransport {
    #[must_use]
    pub fn new(policy: Arc<dyn PolicyProvider>, inner: Arc<dyn NetworkTransport>) -> Self {
        Self {
            guard: NetworkGuard::new(policy),
            inner,
        }
    }
}

impl NetworkTransport for GuardedTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<HttpResponse> {
        self.guard.check_url(url)?;
        self.inner.post_json(url, headers, body)
    }

    fn post_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<HttpResponse> {
        self.guard.check_url(url)?;
        self.inner.post_bytes(url, headers, body)
    }

    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse> {
        self.guard.check_url(url)?;
        self.inner.get(url, headers)
    }
}

/// Which side of the trust boundary a provider sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Local,
    Remote,
}

/// Picks between an on-device provider and a remote (BYOK) one.
///
/// Remote is never selected while Local Strict is active, even when no local
/// provider exists: the request fails instead of silently leaving the machine.
pub struct ProviderRouter<P: ?Sized> {
    policy: Arc<dyn PolicyProvider>,
    local: Option<Arc<P>>,
    remote: Option<Arc<P>>,
    prefer_remote: bool,
}

/// Router over language-model providers.
pub type LlmRouter = ProviderRouter<dyn LlmProvider>;

impl<P: ?Sized> ProviderRouter<P> {
    /// Prefers the local provider whenever one is configured.
    #[must_use]
    pub fn new(
        policy: Arc<dyn PolicyProvider>,
        local: Option<Arc<P>>,
        remote: Option<Arc<P>>,
    ) -> Self {
        Self {
            policy,
            local,
            remote,
            prefer_remote: false,
        }
    }

    /// Try the remote provider first when Local Strict allows it.
    #[must_use]
    pub fn prefer_remote(mut self) -> Self {
        self.prefer_remote = true;
        self
    }

    /// Resolve the provider for one request.
    pub fn select(&self) -> Result<(Route, Arc<P>)> {
        let local = self.local.as_ref().map(|p| (Route::Local, Arc::clone(p)));
        if self.policy.local_strict() {
            return local.ok_or(DomainError::LocalStrictViolation);
        }
        let remote = self.remote.as_ref().map(|p| (Route::Remote, Arc::clone(p)));
        let picked = if self.prefer_remote {
            remote.or(local)
        } else {
            local.or(remote)
        };
        picked.ok_or_else(|| AiError::NoProvider.into())
    }
}

impl LlmProvider for ProviderRouter<dyn LlmProvider> {
    fn name(&self) -> &'static str {
        "router"
    }

    fn complete(&self, system: &str, user: &str) -> Result<String> {
        let (_, provider) = self.select()?;
        provider.complete(system, user)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::RetentionPolicy;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Default)]
    struct TogglePolicy(AtomicBool);

    impl TogglePolicy {
        fn set(&self, on: bool) {
            self.0.store(on, Ordering::SeqCst);
        }
    }

    impl PolicyProvider for TogglePolicy {
        fn retention_policy(&self) -> RetentionPolicy {
            RetentionPolicy::Keep
        }
        fn local_strict(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    #[derive(Default)]
    struct CountingTransport(AtomicUsize);

    impl NetworkTransport for CountingTransport {
        fn post_json(&self, _: &str, _: &[(String, String)], _: &str) -> Result<HttpResponse> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(HttpResponse {
                status: 200,
                body: "{}".into(),
            })
        }

        fn post_bytes(&self, _: &str, _: &[(String, String)], _: &[u8]) -> Result<HttpResponse> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(HttpResponse {
                status: 200,
                body: "{}".into(),
            })
        }
    }

    struct FixedLlm(&'static str, AtomicUsize);

    impl FixedLlm {
        fn new(name: &'static str) -> Arc<Self> {
            Arc::new(Self(name, AtomicUsize::new(0)))
        }
        fn calls(&self) -> usize {
            self.1.load(Ordering::SeqCst)
        }
    }

    impl LlmProvider for FixedLlm {
        fn name(&self) -> &'static str {
            self.0
        }
        fn complete(&self, _: &str, _: &str) -> Result<String> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Ok(self.0.to_owned())
        }
    }

    #[test]
    fn local_strict_lets_only_this_machine_through() {
        let policy = Arc::new(TogglePolicy::default());
        policy.set(true);
        let inner = Arc::new(CountingTransport::default());
        let t = GuardedTransport::new(policy, inner.clone());
        let local = [
            "http://localhost:11434/v1/chat/completions",
            "http://127.0.0.1:8080/v1",
            "http://[::1]:8080/v1",
            "HTTP://LOCALHOST/v1",
            "https://127.0.0.1/v1?x=1",
        ];
        for url in local {
            assert!(t.post_json(url, &[], "{}").is_ok(), "{url}");
            assert!(t.post_bytes(url, &[], b"x").is_ok(), "{url}");
        }
        assert_eq!(inner.0.load(Ordering::SeqCst), local.len() * 2);

        let remote = [
            "https://example.test/v1",
            "http://localhost.example.test/v1",
            "http://127.0.0.1.example.test/v1",
            "http://127.0.0.1@evil.test/v1",
            "http://user:pw@localhost/v1",
            "http://evil.test/localhost",
            "http://evil.test/?h=127.0.0.1",
            "ftp://localhost/v1",
            "localhost:11434/v1",
            "http://127.0.0.2/v1",
            "",
        ];
        for url in remote {
            assert_eq!(
                t.post_json(url, &[], "{}"),
                Err(DomainError::LocalStrictViolation),
                "{url}"
            );
            assert_eq!(
                t.post_bytes(url, &[], b"x"),
                Err(DomainError::LocalStrictViolation),
                "{url}"
            );
        }
        assert_eq!(inner.0.load(Ordering::SeqCst), local.len() * 2);
    }

    #[test]
    fn guarded_transport_refuses_raw_bodies_under_local_strict_too() {
        let policy = Arc::new(TogglePolicy::default());
        policy.set(true);
        let inner = Arc::new(CountingTransport::default());
        let t = GuardedTransport::new(policy.clone(), inner.clone());
        assert_eq!(
            t.post_bytes("https://example.test", &[], b"x"),
            Err(DomainError::LocalStrictViolation)
        );
        assert_eq!(inner.0.load(Ordering::SeqCst), 0);
        policy.set(false);
        assert!(t.post_bytes("https://example.test", &[], b"x").is_ok());
        assert_eq!(inner.0.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn guarded_transport_never_reaches_inner_under_local_strict() {
        let policy = Arc::new(TogglePolicy::default());
        policy.set(true);
        let inner = Arc::new(CountingTransport::default());
        let t = GuardedTransport::new(policy, inner.clone());
        for _ in 0..3 {
            assert_eq!(
                t.post_json("https://example.test", &[], "{}"),
                Err(DomainError::LocalStrictViolation)
            );
        }
        assert_eq!(inner.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn guarded_transport_reacts_to_runtime_toggle() {
        let policy = Arc::new(TogglePolicy::default());
        let inner = Arc::new(CountingTransport::default());
        let t = GuardedTransport::new(policy.clone(), inner.clone());

        assert!(t.post_json("u", &[], "{}").is_ok());
        policy.set(true);
        assert_eq!(
            t.post_json("u", &[], "{}"),
            Err(DomainError::LocalStrictViolation)
        );
        policy.set(false);
        assert!(t.post_json("u", &[], "{}").is_ok());
        assert_eq!(inner.0.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn router_prefers_local_and_falls_back_to_remote() {
        let policy = Arc::new(TogglePolicy::default());
        let local = FixedLlm::new("local");
        let remote = FixedLlm::new("remote");

        let both = LlmRouter::new(policy.clone(), Some(local.clone()), Some(remote.clone()));
        assert_eq!(both.complete("s", "p").unwrap(), "local");

        let remote_only = LlmRouter::new(policy.clone(), None, Some(remote.clone()));
        assert_eq!(remote_only.select().unwrap().0, Route::Remote);

        let neither = LlmRouter::new(policy.clone(), None, None);
        assert!(matches!(neither.select(), Err(DomainError::Provider(_))));

        let remote_first = LlmRouter::new(policy, Some(local), Some(remote)).prefer_remote();
        assert_eq!(remote_first.select().unwrap().0, Route::Remote);
    }

    #[test]
    fn router_never_selects_remote_under_local_strict() {
        let policy = Arc::new(TogglePolicy::default());
        policy.set(true);
        let local = FixedLlm::new("local");
        let remote = FixedLlm::new("remote");

        // Even when remote is preferred, strict mode wins.
        let router = LlmRouter::new(policy.clone(), Some(local.clone()), Some(remote.clone()))
            .prefer_remote();
        assert_eq!(router.complete("s", "p").unwrap(), "local");

        let remote_only = LlmRouter::new(policy, None, Some(remote.clone()));
        assert_eq!(
            remote_only.complete("s", "p"),
            Err(DomainError::LocalStrictViolation)
        );
        assert_eq!(remote.calls(), 0);
    }

    #[test]
    fn router_toggle_takes_effect_immediately() {
        let policy = Arc::new(TogglePolicy::default());
        let local = FixedLlm::new("local");
        let remote = FixedLlm::new("remote");
        let router = LlmRouter::new(policy.clone(), Some(local), Some(remote)).prefer_remote();

        assert_eq!(router.complete("s", "p").unwrap(), "remote");
        policy.set(true);
        assert_eq!(router.complete("s", "p").unwrap(), "local");
        policy.set(false);
        assert_eq!(router.complete("s", "p").unwrap(), "remote");
    }
}
