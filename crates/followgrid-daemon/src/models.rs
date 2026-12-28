//! Downloading catalog models and the providers loaded from them. Nothing is loaded at startup:
//! the speech model is verified and loaded for each transcription and dropped after it, and the
//! embedding model is kept only a short while after its last use.

use crate::error::DaemonError;
use crate::event_loop::EventHub;
use followgrid_ai::{
    Catalog, CatalogEntry, E5EmbeddingProvider, Family, InstallError, STAGING_DIR, SherpaSttConfig,
    SherpaSttProvider, Step, TrustAnchor, VerifiedModel, install_model, remove_model,
};
use followgrid_domain::{EmbeddingProvider, NetworkTransport, SttProvider};
use followgrid_protocol::{Event, ModelDto, ModelStateDto};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long the embedding model stays loaded after its last use, so a burst of searches loads it
/// once.
const EMBEDDER_IDLE: Duration = Duration::from_secs(60);

/// Builds a provider from a model directory that has just been verified.
pub trait ModelLoader: Send + Sync {
    fn stt(&self, model: VerifiedModel) -> Option<Arc<dyn SttProvider>>;
    fn embedder(&self, model: &VerifiedModel) -> Option<Arc<dyn EmbeddingProvider>>;
}

/// The speech and embedding runtimes shipped with the app.
pub struct RuntimeLoader;

impl ModelLoader for RuntimeLoader {
    fn stt(&self, model: VerifiedModel) -> Option<Arc<dyn SttProvider>> {
        let config = SherpaSttConfig::new(&model);
        let provider = SherpaSttProvider::new(model, config).ok()?;
        Some(Arc::new(provider))
    }

    fn embedder(&self, model: &VerifiedModel) -> Option<Arc<dyn EmbeddingProvider>> {
        let provider = E5EmbeddingProvider::new(model).ok()?;
        Some(Arc::new(provider))
    }
}

/// Where models live and how they are trusted and loaded.
#[derive(Clone)]
pub struct ModelSetup {
    pub catalog: Catalog,
    pub anchor: TrustAnchor,
    /// Holds `<id>/` for each installed model and `staging/<id>/` for partial downloads.
    pub dir: PathBuf,
    pub loader: Arc<dyn ModelLoader>,
    /// Total memory of this machine in whole GB, `None` when it could not be read.
    pub ram_gb: Option<u32>,
}

impl ModelSetup {
    /// The catalog compiled into this build, trusted by the production key. A build whose
    /// embedded catalog does not parse (a test guards it) lists no models.
    #[must_use]
    pub fn production(dir: PathBuf) -> Self {
        Self {
            catalog: Catalog::builtin().unwrap_or(Catalog {
                entries: Vec::new(),
            }),
            anchor: TrustAnchor::production(),
            dir,
            loader: Arc::new(RuntimeLoader),
            ram_gb: followgrid_os::total_ram_bytes().map(ram_to_gb),
        }
    }

    /// The model of its family with the largest memory need this machine meets; the first
    /// listed wins a tie. None of them is recommended when the memory is unknown, and a language
    /// model never is: nothing runs one yet.
    fn recommended(&self, entry: &CatalogEntry) -> bool {
        let Some(ram) = self.ram_gb else { return false };
        if entry.family == Family::Llm {
            return false;
        }
        self.catalog
            .entries
            .iter()
            .rev()
            .filter(|e| e.family == entry.family && e.min_ram_gb <= ram)
            .max_by_key(|e| e.min_ram_gb)
            .is_some_and(|best| best.id == entry.id)
    }

    /// The first installed model of `family`, in catalog order, that verifies and loads.
    fn load<T>(&self, family: Family, build: impl Fn(VerifiedModel) -> Option<T>) -> Option<T> {
        self.catalog
            .entries
            .iter()
            .filter(|entry| entry.family == family)
            .find_map(|entry| {
                let model =
                    VerifiedModel::load_dir(&self.dir.join(&entry.id), &self.anchor).ok()?;
                build(model)
            })
    }

    #[must_use]
    pub fn load_stt(&self) -> Option<Arc<dyn SttProvider>> {
        self.load(Family::Stt, |model| self.loader.stt(model))
    }

    /// Whether an installed speech model passes verification. Hashes its files, loads nothing.
    #[must_use]
    pub fn has_verified_stt(&self) -> bool {
        self.load(Family::Stt, |_| Some(())).is_some()
    }

    #[must_use]
    pub fn load_embedder(&self) -> Option<Arc<dyn EmbeddingProvider>> {
        self.load(Family::Embeddings, |model| self.loader.embedder(&model))
    }
}

struct Running {
    id: String,
    cancel: Arc<AtomicBool>,
}

struct Cached {
    provider: Arc<dyn EmbeddingProvider>,
    used: Instant,
}

/// Loads providers on demand, plus the one install that may run at a time.
pub(crate) struct ModelService {
    setup: ModelSetup,
    /// The raw transport: an install sends only a GET for a compiled-in URL, so it does not go
    /// through the Local Strict guard.
    transport: Arc<dyn NetworkTransport>,
    hub: EventHub,
    /// Providers used instead of the installed models; production has none.
    fixed_stt: Option<Arc<dyn SttProvider>>,
    fixed_embedder: Option<Arc<dyn EmbeddingProvider>>,
    embedder: Mutex<Option<Cached>>,
    /// Families whose installed model failed its last load.
    failed: Mutex<Vec<Family>>,
    running: Mutex<Option<Running>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whole GB, rounded to the nearest, so a 16 GB machine that reports slightly less still counts.
pub(crate) fn ram_to_gb(bytes: u64) -> u32 {
    const GIB: u64 = 1 << 30;
    u32::try_from(bytes.saturating_add(GIB / 2) / GIB).unwrap_or(u32::MAX)
}

fn family_name(family: Family) -> &'static str {
    match family {
        Family::Stt => "stt",
        Family::Embeddings => "embeddings",
        Family::Llm => "llm",
    }
}

impl ModelService {
    pub(crate) fn new(
        setup: ModelSetup,
        transport: Arc<dyn NetworkTransport>,
        hub: EventHub,
        stt: Option<Arc<dyn SttProvider>>,
        embedder: Option<Arc<dyn EmbeddingProvider>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            setup,
            transport,
            hub,
            fixed_stt: stt,
            fixed_embedder: embedder,
            embedder: Mutex::new(None),
            failed: Mutex::new(Vec::new()),
            running: Mutex::new(None),
        })
    }

    /// Verifies and loads the installed speech model. Nothing keeps it: it leaves memory when the
    /// caller drops it.
    pub(crate) fn stt(&self) -> Option<Arc<dyn SttProvider>> {
        if let Some(stt) = &self.fixed_stt {
            return Some(Arc::clone(stt));
        }
        self.track(Family::Stt, self.setup.load_stt())
    }

    /// Whether a speech model is installed, without loading it.
    pub(crate) fn stt_installed(&self) -> bool {
        self.fixed_stt.is_some() || self.installed(Family::Stt)
    }

    /// The embedding model, loaded on first use and dropped once idle for [`EMBEDDER_IDLE`].
    pub(crate) fn embedder(self: &Arc<Self>) -> Option<Arc<dyn EmbeddingProvider>> {
        if let Some(embedder) = &self.fixed_embedder {
            return Some(Arc::clone(embedder));
        }
        // Held while loading, so concurrent searches load the model once.
        let mut cached = lock(&self.embedder);
        if let Some(cached) = cached.as_mut() {
            cached.used = Instant::now();
            return Some(Arc::clone(&cached.provider));
        }
        let provider = self.track(Family::Embeddings, self.setup.load_embedder())?;
        *cached = Some(Cached {
            provider: Arc::clone(&provider),
            used: Instant::now(),
        });
        drop(cached);
        self.drop_when_idle();
        Some(provider)
    }

    fn drop_when_idle(self: &Arc<Self>) {
        let service = Arc::downgrade(self);
        let spawned = thread::Builder::new()
            .name("model-idle".to_owned())
            .spawn(move || {
                let mut wait = EMBEDDER_IDLE;
                loop {
                    thread::sleep(wait);
                    let Some(service) = service.upgrade() else {
                        return;
                    };
                    let mut cached = lock(&service.embedder);
                    match cached.as_ref().map(|c| c.used.elapsed()) {
                        Some(idle) if idle < EMBEDDER_IDLE => wait = EMBEDDER_IDLE - idle,
                        _ => {
                            *cached = None;
                            return;
                        }
                    }
                }
            });
        // Without the thread nothing would ever drop the model, so do not keep it.
        if spawned.is_err() {
            *lock(&self.embedder) = None;
        }
    }

    /// Records whether the installed model of `family` failed to load.
    fn track<T>(&self, family: Family, loaded: Option<T>) -> Option<T> {
        let failed = loaded.is_none() && self.installed(family);
        let mut list = lock(&self.failed);
        list.retain(|f| *f != family);
        if failed {
            list.push(family);
        }
        loaded
    }

    fn installed(&self, family: Family) -> bool {
        self.setup
            .catalog
            .entries
            .iter()
            .any(|e| e.family == family && self.setup.dir.join(&e.id).is_dir())
    }

    /// Clears what is known of `family` after an install or a delete.
    fn forget(&self, family: Family) {
        lock(&self.failed).retain(|f| *f != family);
        if family == Family::Embeddings {
            *lock(&self.embedder) = None;
        }
    }

    /// Loads a newly installed model once and drops it, so one that cannot load shows at once.
    fn check(&self, family: Family) {
        self.forget(family);
        match family {
            Family::Stt => {
                self.stt();
            }
            Family::Embeddings => {
                self.track(Family::Embeddings, self.setup.load_embedder());
            }
            Family::Llm => {}
        }
    }

    fn entry(&self, id: &str) -> Result<&CatalogEntry, DaemonError> {
        self.setup
            .catalog
            .get(id)
            .ok_or_else(|| DaemonError::NotFound {
                entity: "model",
                id: id.to_owned(),
            })
    }

    pub(crate) fn list(&self) -> Vec<ModelDto> {
        let running = lock(&self.running).as_ref().map(|r| r.id.clone());
        let failed = lock(&self.failed).clone();
        self.setup
            .catalog
            .entries
            .iter()
            // Nothing runs a language model yet: one is listed only once downloaded, to delete it.
            .filter(|entry| entry.family != Family::Llm || self.setup.dir.join(&entry.id).is_dir())
            .map(|entry| {
                let installed = self.setup.dir.join(&entry.id).is_dir();
                ModelDto {
                    id: entry.id.clone(),
                    family: family_name(entry.family).to_owned(),
                    name: entry.name.clone(),
                    size_bytes: entry.size(),
                    min_ram_gb: entry.min_ram_gb,
                    license: entry.license.clone(),
                    recommended: self.setup.recommended(entry),
                    installed,
                    load_failed: installed && failed.contains(&entry.family),
                    installing: running.as_deref() == Some(entry.id.as_str()),
                    downloaded_bytes: self.downloaded_bytes(entry),
                }
            })
            .collect()
    }

    /// Bytes already staged by an interrupted install.
    fn downloaded_bytes(&self, entry: &CatalogEntry) -> u64 {
        let staging = self.setup.dir.join(STAGING_DIR).join(&entry.id);
        fs::read_dir(staging).map_or(0, |files| {
            files
                .flatten()
                .filter_map(|file| file.metadata().ok())
                .map(|meta| meta.len())
                .sum()
        })
    }

    /// Starts the download on a worker thread; progress and the outcome arrive as events.
    pub(crate) fn install(self: &Arc<Self>, id: &str) -> Result<(), DaemonError> {
        let entry = self.entry(id)?.clone();
        if entry.family == Family::Llm {
            return Err(DaemonError::InvalidArgument {
                field: "id",
                reason: "nothing runs a language model yet".to_owned(),
            });
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut running = lock(&self.running);
            if running.is_some() {
                return Err(DaemonError::InvalidArgument {
                    field: "id",
                    reason: "another model is being installed".to_owned(),
                });
            }
            *running = Some(Running {
                id: entry.id.clone(),
                cancel: Arc::clone(&cancel),
            });
        }
        let service = Arc::clone(self);
        thread::Builder::new()
            .name("model-install".to_owned())
            .spawn(move || service.run(&entry, &cancel))
            .map_err(|err| {
                *lock(&self.running) = None;
                DaemonError::from(err)
            })?;
        Ok(())
    }

    fn run(&self, entry: &CatalogEntry, cancel: &AtomicBool) {
        let total = entry.size();
        let publish = |state, done, error| {
            self.hub.publish(&Event::ModelProgress {
                id: entry.id.clone(),
                done,
                total,
                state,
                error,
            });
        };
        let result = install_model(
            entry,
            &self.setup.dir,
            self.transport.as_ref(),
            &self.setup.anchor,
            cancel,
            &mut |step| match step {
                Step::Downloading { done, .. } => publish(ModelStateDto::Downloading, done, None),
                Step::Verifying => publish(ModelStateDto::Verifying, total, None),
            },
        );
        let (state, done, error) = match result {
            Ok(()) => {
                self.check(entry.family);
                (ModelStateDto::Installed, total, None)
            }
            Err(InstallError::Cancelled) => {
                (ModelStateDto::Cancelled, self.downloaded_bytes(entry), None)
            }
            Err(err) => (
                ModelStateDto::Failed,
                self.downloaded_bytes(entry),
                Some(err.to_string()),
            ),
        };
        // Cleared before the last event, so a client reacting to it can start the next install.
        *lock(&self.running) = None;
        publish(state, done, error);
    }

    /// Stops the running install of `id`; its partial files are kept for a later resume.
    pub(crate) fn cancel(&self, id: &str) -> Result<(), DaemonError> {
        let entry = self.entry(id)?;
        if let Some(running) = lock(&self.running).as_ref().filter(|r| r.id == entry.id) {
            running.cancel.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub(crate) fn delete(&self, id: &str) -> Result<(), DaemonError> {
        let entry = self.entry(id)?;
        // Held across the removal so an install cannot start on the files being deleted.
        let running = lock(&self.running);
        if running.as_ref().is_some_and(|r| r.id == entry.id) {
            return Err(DaemonError::InvalidArgument {
                field: "id",
                reason: "the model is being installed".to_owned(),
            });
        }
        remove_model(entry, &self.setup.dir)?;
        self.forget(entry.family);
        drop(running);
        Ok(())
    }
}
