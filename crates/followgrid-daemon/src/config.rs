//! Configuration and the injectable adapters the daemon is wired from.

use followgrid_ai::{
    E5EmbeddingProvider, SherpaSttConfig, SherpaSttProvider, TrustAnchor, VerifiedModel,
};
use followgrid_audio::capture::mock::Signal;
use followgrid_audio::{
    AudioApp, AudioCapture, CaptureConfig, CaptureMode, default_capture, default_capture_for,
    list_audio_apps,
};
use followgrid_domain::{
    Clock, DomainError, EmbeddingProvider, HttpResponse, NetworkTransport, PolicyProvider,
    RetentionPolicy, SttProvider, SystemClock,
};
use followgrid_os::{
    AppPaths, KeyringSecretStore, NetworkWatcher, PermissionChecker, PlatformNetworkWatcher,
    PlatformPermissionChecker, PlatformPowerWatcher, PowerWatcher, SecretStore, SystemTlsTransport,
    open_settings_url,
};
use followgrid_store::StoreHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub paths: AppPaths,
    /// When set, nothing may leave the machine; see [`crate::DaemonHandle::transport`].
    pub local_strict: bool,
    /// Take the data directory's single-instance lock at start-up (default). Only a
    /// caller that already holds it, or owns a private directory, should turn this off.
    pub instance_lock: bool,
    /// Let the MCP server hand out transcript bodies while Local Strict is on.
    pub mcp_allow_transcripts: bool,
}

impl DaemonConfig {
    #[must_use]
    pub fn new(paths: AppPaths) -> Self {
        Self {
            paths,
            local_strict: false,
            instance_lock: true,
            mcp_allow_transcripts: false,
        }
    }
}

/// Fixed policy for processes that have no daemon (for example the MCP-only CLI).
#[derive(Debug, Clone, Copy, Default)]
pub struct StaticPolicy {
    pub local_strict: bool,
}

impl PolicyProvider for StaticPolicy {
    fn retention_policy(&self) -> RetentionPolicy {
        RetentionPolicy::Keep
    }

    fn local_strict(&self) -> bool {
        self.local_strict
    }
}

/// Runtime policy; read on every outbound call so toggling takes effect immediately.
pub(crate) struct DaemonPolicy {
    local_strict: AtomicBool,
    store: StoreHandle,
}

impl DaemonPolicy {
    pub(crate) fn new(local_strict: bool, store: StoreHandle) -> Self {
        Self {
            local_strict: AtomicBool::new(local_strict),
            store,
        }
    }

    pub(crate) fn set_local_strict(&self, on: bool) {
        self.local_strict.store(on, Ordering::SeqCst);
    }
}

impl PolicyProvider for DaemonPolicy {
    fn retention_policy(&self) -> RetentionPolicy {
        // The user can change it at any time, so it is read from the store on each call.
        self.store
            .audio_settings()
            .map_or(RetentionPolicy::Keep, |s| s.retention)
    }

    fn local_strict(&self) -> bool {
        self.local_strict.load(Ordering::SeqCst)
    }
}

/// Creates capture sessions; lets tests and platforms without a backend plug in another source.
pub trait CaptureFactory: Send + Sync {
    fn create(&self, config: CaptureConfig, mode: CaptureMode) -> Box<dyn AudioCapture>;

    /// Like [`CaptureFactory::create`], recording only the sound of `app` when one is chosen.
    /// A source that ignores the choice keeps the default, which records the whole system.
    fn create_for(
        &self,
        config: CaptureConfig,
        mode: CaptureMode,
        app: Option<&str>,
    ) -> Box<dyn AudioCapture> {
        let _ = app;
        self.create(config, mode)
    }

    /// Apps playing sound now, for the user to choose from.
    fn apps(&self) -> Vec<AudioApp> {
        Vec::new()
    }
}

/// The backend of the running OS (a silent mock where none exists).
#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformCaptureFactory;

impl CaptureFactory for PlatformCaptureFactory {
    fn create(&self, config: CaptureConfig, mode: CaptureMode) -> Box<dyn AudioCapture> {
        default_capture(config, mode)
    }

    fn create_for(
        &self,
        config: CaptureConfig,
        mode: CaptureMode,
        app: Option<&str>,
    ) -> Box<dyn AudioCapture> {
        default_capture_for(config, mode, app)
    }

    fn apps(&self) -> Vec<AudioApp> {
        list_audio_apps()
    }
}

/// Deterministic generated audio.
#[derive(Debug, Clone, Copy)]
pub struct MockCaptureFactory {
    pub mic: Signal,
    pub system: Signal,
}

impl CaptureFactory for MockCaptureFactory {
    fn create(&self, config: CaptureConfig, mode: CaptureMode) -> Box<dyn AudioCapture> {
        Box::new(followgrid_audio::capture::mock::MockCapture::new(
            config,
            mode,
            self.mic,
            self.system,
        ))
    }
}

/// Builds the TLS client on first use, so a daemon that never goes online never pays for it.
struct LazyTlsTransport {
    inner: OnceLock<Result<SystemTlsTransport, String>>,
}

impl NetworkTransport for LazyTlsTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> followgrid_domain::Result<HttpResponse> {
        let built = self
            .inner
            .get_or_init(|| SystemTlsTransport::new().map_err(|err| err.to_string()));
        match built {
            Ok(transport) => transport.post_json(url, headers, body),
            Err(message) => Err(DomainError::Network(message.clone())),
        }
    }

    fn post_bytes(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> followgrid_domain::Result<HttpResponse> {
        let built = self
            .inner
            .get_or_init(|| SystemTlsTransport::new().map_err(|err| err.to_string()));
        match built {
            Ok(transport) => transport.post_bytes(url, headers, body),
            Err(message) => Err(DomainError::Network(message.clone())),
        }
    }
}

pub type OpenUrl = Arc<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>;

/// Everything the daemon talks to the outside world through.
#[derive(Clone)]
pub struct Adapters {
    pub clock: Arc<dyn Clock>,
    pub capture: Arc<dyn CaptureFactory>,
    /// Raw transport; the daemon always wraps it in the Local Strict guard.
    pub transport: Arc<dyn NetworkTransport>,
    pub stt: Option<Arc<dyn SttProvider>>,
    /// Embeds a finished call's passages and search queries; `None` until a model is installed.
    pub embedder: Option<Arc<dyn EmbeddingProvider>>,
    pub power_watcher: Arc<dyn PowerWatcher>,
    pub network_watcher: Arc<dyn NetworkWatcher>,
    pub permissions: Arc<dyn PermissionChecker>,
    /// Holds the BYOK API key; nothing else in the daemon stores a secret.
    pub secrets: Arc<dyn SecretStore>,
    /// Opens a system settings deep link; replaced in tests so none spawns a process.
    pub open_url: OpenUrl,
    /// Pump interval while audio is being captured.
    pub tick: Duration,
}

impl Adapters {
    /// Production wiring: OS capture, system TLS, platform watchers, and the local
    /// speech model when one is installed under `<models>/stt`.
    #[must_use]
    pub fn production(paths: &AppPaths) -> Self {
        let stt_dir = paths.models_dir().join("stt");
        let stt: Option<Arc<dyn SttProvider>> = if stt_dir.is_dir() {
            // The default trust anchor is empty, so no model verifies and STT stays `None`
            // until a signing key is provisioned.
            VerifiedModel::load_dir(&stt_dir, &TrustAnchor::default())
                .ok()
                .and_then(|model| {
                    let config = SherpaSttConfig::new(&model);
                    SherpaSttProvider::new(model, config).ok()
                })
                .map(|p| Arc::new(p) as Arc<dyn SttProvider>)
        } else {
            None
        };
        // Same as the speech model: the default trust anchor is empty, so this stays `None`
        // until a signing key is provisioned.
        let embedder: Option<Arc<dyn EmbeddingProvider>> = VerifiedModel::load_dir(
            &paths.models_dir().join("embeddings"),
            &TrustAnchor::default(),
        )
        .ok()
        .and_then(|model| E5EmbeddingProvider::new(&model).ok())
        .map(|p| Arc::new(p) as Arc<dyn EmbeddingProvider>);
        Self {
            clock: Arc::new(SystemClock),
            capture: Arc::new(PlatformCaptureFactory),
            transport: Arc::new(LazyTlsTransport {
                inner: OnceLock::new(),
            }),
            stt,
            embedder,
            power_watcher: Arc::new(PlatformPowerWatcher),
            network_watcher: Arc::new(PlatformNetworkWatcher),
            permissions: Arc::new(PlatformPermissionChecker),
            secrets: Arc::new(KeyringSecretStore::new()),
            open_url: Arc::new(open_settings_url),
            tick: Duration::from_millis(50),
        }
    }
}
