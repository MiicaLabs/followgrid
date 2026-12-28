//! Configuration and the injectable adapters the daemon is wired from.

use crate::models::ModelSetup;
use followgrid_audio::capture::mock::Signal;
use followgrid_audio::{
    AudioApp, AudioCapture, CaptureConfig, CaptureMode, default_capture, default_capture_for,
    list_audio_apps,
};
use followgrid_domain::{
    Chunker, Clock, DomainError, EmbeddingProvider, HttpResponse, NetworkTransport, PolicyProvider,
    RetentionPolicy, SttProvider, SystemClock,
};
use followgrid_os::{
    AppPaths, KeyringSecretStore, NetworkWatcher, PermissionChecker, PlatformNetworkWatcher,
    PlatformPermissionChecker, PlatformPowerWatcher, PowerWatcher, SecretStore, SystemTlsTransport,
    open_settings_url,
};
use followgrid_store::{ReadOnlyStore, StoreHandle};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub paths: AppPaths,
    /// Turns Local Strict on at start-up, where it stays until the user lifts it; see
    /// [`crate::DaemonHandle::transport`].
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

/// Policy of a read-only process: the desktop app's stored setting, which `forced` can only
/// tighten. Read on every call so a change applies to a process that is already running.
pub(crate) struct ReadOnlyPolicy {
    pub(crate) store: ReadOnlyStore,
    pub(crate) forced: bool,
}

impl PolicyProvider for ReadOnlyPolicy {
    fn retention_policy(&self) -> RetentionPolicy {
        RetentionPolicy::Keep
    }

    fn local_strict(&self) -> bool {
        // A setting that cannot be read keeps everything on this machine.
        self.forced || self.store.local_strict().unwrap_or(true)
    }
}

/// Runtime policy, read from the store on every outbound call so a change applies at once.
pub(crate) struct DaemonPolicy {
    store: StoreHandle,
}

impl DaemonPolicy {
    pub(crate) fn new(store: StoreHandle) -> Self {
        Self { store }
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
        // A setting that cannot be read keeps everything on this machine.
        self.store.local_strict().unwrap_or(true)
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

    fn get(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> followgrid_domain::Result<HttpResponse> {
        match self.built() {
            Ok(transport) => transport.get(url, headers),
            Err(message) => Err(DomainError::Network(message.clone())),
        }
    }

    fn download(
        &self,
        url: &str,
        start: u64,
        sink: &mut dyn FnMut(u64, &[u8]) -> followgrid_domain::Result<()>,
    ) -> followgrid_domain::Result<u16> {
        match self.built() {
            Ok(transport) => transport.download(url, start, sink),
            Err(message) => Err(DomainError::Network(message.clone())),
        }
    }
}

impl LazyTlsTransport {
    fn built(&self) -> &Result<SystemTlsTransport, String> {
        self.inner
            .get_or_init(|| SystemTlsTransport::new().map_err(|err| err.to_string()))
    }
}

/// The Silero chunker, built on first use so that creating the adapters touches no file.
struct LazyChunker {
    dir: std::path::PathBuf,
    inner: OnceLock<Result<followgrid_ai::SherpaChunker, String>>,
}

impl Chunker for LazyChunker {
    fn run(
        &self,
        reader: &mut dyn followgrid_domain::SampleReader,
        from: u64,
        emit: &mut dyn FnMut(
            followgrid_domain::Chunk,
        ) -> followgrid_domain::Result<std::ops::ControlFlow<()>>,
    ) -> followgrid_domain::Result<()> {
        let built = self.inner.get_or_init(|| {
            let file = followgrid_ai::ensure_vad_file(&self.dir).map_err(|e| e.to_string())?;
            followgrid_ai::SherpaChunker::new(&file, &followgrid_ai::VadConfig::default())
                .map_err(|e| e.to_string())
        });
        match built {
            Ok(chunker) => chunker.run(reader, from, emit),
            Err(message) => Err(DomainError::Provider(message.clone())),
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
    /// A speech provider used instead of the installed model; production leaves it `None`.
    pub stt: Option<Arc<dyn SttProvider>>,
    /// Cuts each spooled channel at its pauses before it is transcribed.
    pub chunker: Arc<dyn Chunker>,
    /// An embedding provider used instead of the installed model; production leaves it `None`.
    pub embedder: Option<Arc<dyn EmbeddingProvider>>,
    /// Catalog, trust and install directory behind the model commands; an install or a delete
    /// reloads `stt` and `embedder` from it.
    pub models: ModelSetup,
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
    /// Production wiring: OS capture, system TLS, platform watchers, and the models installed
    /// under `<models>/<id>/`, loaded on demand once they verify against the production key.
    #[must_use]
    pub fn production(paths: &AppPaths) -> Self {
        let models = ModelSetup::production(paths.models_dir());
        let chunker = Arc::new(LazyChunker {
            dir: paths.root().join("vad"),
            inner: OnceLock::new(),
        });
        Self {
            clock: Arc::new(SystemClock),
            capture: Arc::new(PlatformCaptureFactory),
            transport: Arc::new(LazyTlsTransport {
                inner: OnceLock::new(),
            }),
            stt: None,
            chunker,
            embedder: None,
            models,
            power_watcher: Arc::new(PlatformPowerWatcher),
            network_watcher: Arc::new(PlatformNetworkWatcher),
            permissions: Arc::new(PlatformPermissionChecker),
            secrets: Arc::new(KeyringSecretStore::new()),
            open_url: Arc::new(open_settings_url),
            tick: Duration::from_millis(50),
        }
    }
}
