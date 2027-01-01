//! Local orchestration for Followgrid: the single place where storage, audio, AI and OS
//! adapters are wired together behind the command/event contract used by the UIs.
//!
//! Humans stay in the loop: only a desktop-originated command can approve an action
//! card. The MCP server can propose cards for review and nothing more.

pub mod config;
mod docx;
mod echo_lines;
pub mod error;
pub mod event_loop;
mod export;
mod index_job;
pub mod lifecycle;
mod llm;
pub mod mcp;
pub mod models;
mod playback;
mod postcall;
mod search;

mod orchestrator;
mod recorder;
mod spool;
mod summary_job;

pub use config::{
    Adapters, CaptureFactory, DaemonConfig, MockCaptureFactory, PlatformCaptureFactory,
};
pub use error::{DaemonError, DaemonWarning};
pub use event_loop::EventHub;
pub use followgrid_domain::Line;
pub use lifecycle::{CaptureGate, Lifecycle, LifecycleState};
pub use mcp::McpServer;

use config::DaemonPolicy;
use event_loop::{Bridge, LoopMsg, Warnings};
use followgrid_ai::GuardedTransport;
use followgrid_domain::{ApprovalSource, LlmProvider, MeetingId, NetworkTransport, PolicyProvider};
use followgrid_os::{InstanceLock, NetworkHub, PowerHub, SecretStore};
use followgrid_protocol::{Command, Event};
use followgrid_store::{FsBlobStore, Gc, ReadOnlyStore, StoreHandle, StoreOptions};
use llm::{CachedSecrets, ProfileLlm, ProfileStt};
use mcp::StoreProposalSink;
use models::ModelService;
use orchestrator::{Orchestrator, Status};
pub use playback::{MeetingAudio, WAV_MIME};
use spool::Spool;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

pub use followgrid_protocol::CommandReply;

struct Shared {
    tx: Sender<LoopMsg>,
    hub: EventHub,
    lifecycle: Lifecycle,
    status: Arc<Status>,
    warnings: Warnings,
    policy: Arc<DaemonPolicy>,
    transport: Arc<dyn NetworkTransport>,
    llm: Arc<dyn LlmProvider>,
    store: StoreHandle,
    blobs: Arc<FsBlobStore>,
    read_store: ReadOnlyStore,
    models: Arc<ModelService>,
    mcp_allow_transcripts: bool,
    clock: Arc<dyn followgrid_domain::Clock>,
    power: Arc<PowerHub>,
    network: Arc<NetworkHub>,
}

/// Cheap to clone and safe to share between threads.
#[derive(Clone)]
pub struct DaemonHandle {
    shared: Arc<Shared>,
}

impl DaemonHandle {
    /// Runs a command as the desktop UI would. Blocks until the daemon replied.
    pub fn dispatch(&self, cmd: Command) -> Result<CommandReply, DaemonError> {
        self.dispatch_from(ApprovalSource::DesktopUi, cmd)
    }

    /// Runs a command on behalf of another origin. Approvals from anything but the
    /// desktop UI are refused by the domain state machine.
    pub fn dispatch_from(
        &self,
        origin: ApprovalSource,
        cmd: Command,
    ) -> Result<CommandReply, DaemonError> {
        let state = self.shared.lifecycle.state();
        if state != LifecycleState::Running {
            return Err(DaemonError::NotRunning(state));
        }
        // A search only reads, and embedding the query takes a while: answer it here.
        if let Command::SearchMeetings { query, limit } = &cmd {
            return search::search(
                &self.shared.store,
                self.shared.models.embedder().as_ref(),
                query,
                *limit,
            );
        }
        let (reply, answer) = mpsc::channel();
        self.shared
            .tx
            .send(LoopMsg::Command {
                origin,
                command: cmd,
                reply,
            })
            .map_err(|_| DaemonError::NotRunning(self.shared.lifecycle.state()))?;
        answer
            .recv()
            .map_err(|_| DaemonError::NotRunning(self.shared.lifecycle.state()))?
    }

    /// Every subscriber receives every event; a dropped receiver is forgotten.
    #[must_use]
    pub fn subscribe(&self) -> Receiver<Event> {
        self.shared.hub.subscribe()
    }

    /// `true` while a meeting is recording and not paused (by the user or by sleep).
    #[must_use]
    pub fn is_capturing(&self) -> bool {
        self.shared.status.is_capturing()
    }

    #[must_use]
    pub fn state(&self) -> LifecycleState {
        self.shared.lifecycle.state()
    }

    /// MCP server of the process that owns the data directory: it reads through a
    /// read-only handle and hands proposed cards to this daemon's store.
    #[must_use]
    pub fn mcp_server(&self) -> McpServer {
        let proposals = StoreProposalSink::new(
            self.shared.store.clone(),
            Arc::clone(&self.shared.clock),
            self.shared.hub.clone(),
        );
        McpServer::new(
            self.shared.read_store.clone(),
            Arc::new(proposals),
            Arc::clone(&self.shared.policy) as Arc<dyn PolicyProvider>,
            self.shared.mcp_allow_transcripts,
        )
    }

    /// The only outbound path: refuses every request while Local Strict is on.
    #[must_use]
    pub fn transport(&self) -> Arc<dyn NetworkTransport> {
        Arc::clone(&self.shared.transport)
    }

    /// The language model of the saved AI profile; it fails with no network I/O while the
    /// profile is `local`, incomplete or without a key, and under Local Strict.
    #[must_use]
    pub fn llm(&self) -> Arc<dyn LlmProvider> {
        Arc::clone(&self.shared.llm)
    }

    /// The meeting's audio as a WAV for the player; `None` when none can be played.
    pub fn meeting_audio(&self, id: &str) -> Result<Option<MeetingAudio>, DaemonError> {
        let id = MeetingId::new(id)?;
        MeetingAudio::open(&self.shared.store, Arc::clone(&self.shared.blobs), &id)
    }

    /// Saves the meeting as a new file in `dir`, in `format`, and returns its path. The folder is a
    /// parameter of this method, not of a command, so a webview never chooses where to write.
    pub fn export_to(
        &self,
        id: &str,
        dir: &std::path::Path,
        options: followgrid_protocol::ExportOptionsDto,
        format: followgrid_protocol::ExportFormatDto,
    ) -> Result<std::path::PathBuf, DaemonError> {
        let id = MeetingId::new(id)?;
        let (name, bytes) = export::file(&self.shared.store, &id, &options.into(), format)?;
        export::write_new(dir, &name, &bytes)
    }

    /// What [`Self::export_to`] would write in a PDF or DOCX file, line by line.
    pub fn export_preview(
        &self,
        id: &str,
        options: followgrid_protocol::ExportOptionsDto,
        format: followgrid_protocol::ExportFormatDto,
    ) -> Result<Vec<Line>, DaemonError> {
        let id = MeetingId::new(id)?;
        export::preview(&self.shared.store, &id, &options.into(), format)
    }

    #[must_use]
    pub fn local_strict(&self) -> bool {
        self.shared.policy.local_strict()
    }

    pub fn set_local_strict(&self, on: bool) -> Result<(), DaemonError> {
        Ok(self.shared.store.set_local_strict(on)?)
    }

    /// Degraded-mode conditions seen so far (for example a capture fallback).
    #[must_use]
    pub fn warnings(&self) -> Vec<DaemonWarning> {
        self.shared.warnings.snapshot()
    }

    /// Hub native watchers publish sleep/wake into.
    #[must_use]
    pub fn power_hub(&self) -> Arc<PowerHub> {
        Arc::clone(&self.shared.power)
    }

    /// Hub native watchers publish connectivity changes into.
    #[must_use]
    pub fn network_hub(&self) -> Arc<NetworkHub> {
        Arc::clone(&self.shared.network)
    }

    /// `None` until the first network event.
    #[must_use]
    pub fn network_online(&self) -> Option<bool> {
        self.shared.status.network_online()
    }
}

pub struct Daemon {
    handle: DaemonHandle,
    worker: Option<JoinHandle<()>>,
    // The OS hubs hold observers weakly; this keeps the bridge alive.
    _bridge: Arc<Bridge>,
    // Declared last so the lock outlives the store shutdown in `stop`.
    _lock: Option<InstanceLock>,
}

impl Daemon {
    /// Ensures the data directories, opens the store, wires the production adapters
    /// and starts the event loop thread.
    pub fn start(config: DaemonConfig) -> Result<Self, DaemonError> {
        let adapters = Adapters::production(&config.paths);
        Self::start_with(config, adapters)
    }

    /// Like [`Daemon::start`] with explicit adapters (tests, alternative platforms).
    pub fn start_with(config: DaemonConfig, adapters: Adapters) -> Result<Self, DaemonError> {
        // The data directory holds recordings and transcripts: `ensure_dirs` makes it owner-only.
        let root = config.paths.root();
        config.paths.ensure_dirs()?;
        // Taken before the store opens: a second writer on this directory must not get that far.
        let lock = if config.instance_lock {
            Some(InstanceLock::acquire(root)?)
        } else {
            None
        };
        let store = StoreHandle::open(
            config.paths.db_path(),
            StoreOptions {
                clock: Arc::clone(&adapters.clock),
                ..StoreOptions::default()
            },
        )?;
        match Self::wire(&config, adapters, &store, lock) {
            Ok(daemon) => Ok(daemon),
            Err(err) => {
                let _ = store.shutdown();
                Err(err)
            }
        }
    }

    fn wire(
        config: &DaemonConfig,
        adapters: Adapters,
        store: &StoreHandle,
        lock: Option<InstanceLock>,
    ) -> Result<Self, DaemonError> {
        let lifecycle = Lifecycle::new();
        if config.local_strict {
            store.set_local_strict(true)?;
        }
        let policy = Arc::new(DaemonPolicy::new(store.clone()));
        // The store has just migrated the database, so the schema check cannot fail on version.
        let read_store = ReadOnlyStore::open_default(config.paths.db_path())?;
        let guarded = Arc::new(GuardedTransport::new(
            Arc::clone(&policy) as Arc<dyn PolicyProvider>,
            Arc::clone(&adapters.transport),
        ));
        let secrets: Arc<dyn SecretStore> =
            Arc::new(CachedSecrets::new(adapters.secrets, store.clone()));
        let llm: Arc<dyn LlmProvider> = Arc::new(ProfileLlm::new(
            store.clone(),
            Arc::clone(&secrets),
            Arc::clone(&guarded),
        ));
        let byok_stt = Arc::new(ProfileStt::new(
            store.clone(),
            Arc::clone(&secrets),
            Arc::clone(&guarded),
        ));
        let spool = Arc::new(Spool::new(config.paths.spool_dir()));
        let blobs = Arc::new(FsBlobStore::new(config.paths.root()));
        let gc = Gc::new(
            store.clone(),
            Arc::clone(&blobs),
            Arc::clone(&adapters.clock),
        );
        let hub = EventHub::new();
        let warnings = Warnings::default();
        let status = Arc::new(Status::default());
        // Only the desktop app starts a daemon, and it owns the data directory: a meeting still
        // marked `recording` was cut short by a crash.
        if let Err(err) = store.fail_open_meetings() {
            warnings.push(DaemonWarning::Maintenance(err.to_string()));
        }
        // Leftovers of a crash or a failed erasure. `sweep_tmp` cannot tell a stale file from one
        // being written, so both run before the orchestrator (and its recorder) exists.
        if let Err(err) = blobs.sweep_tmp() {
            warnings.push(DaemonWarning::Maintenance(err.to_string()));
        }
        if let Err(err) = gc.sweep_orphans() {
            warnings.push(DaemonWarning::Maintenance(err.to_string()));
        }
        let models = ModelService::new(
            adapters.models,
            adapters.transport,
            hub.clone(),
            adapters.stt,
            adapters.embedder,
        );
        if let Err(err) = store.settle_legacy_profile(models.stt_installed()) {
            warnings.push(DaemonWarning::Maintenance(err.to_string()));
        }
        let mut orchestrator = Orchestrator::new(
            store.clone(),
            gc,
            Arc::clone(&blobs),
            Arc::clone(&adapters.clock),
            adapters.capture,
            Arc::clone(&models),
            byok_stt,
            adapters.chunker,
            Arc::clone(&llm),
            spool,
            adapters.permissions,
            secrets,
            adapters.open_url,
            hub.clone(),
            warnings.clone(),
            Arc::clone(&status),
        )?;
        orchestrator.resume_transcriptions();
        orchestrator.maintain();
        let (tx, rx) = mpsc::channel();
        let worker = event_loop::spawn(orchestrator, rx, adapters.tick)?;

        let power = Arc::new(PowerHub::new());
        let network = Arc::new(NetworkHub::new());
        let bridge = Arc::new(Bridge { tx: tx.clone() });
        power.subscribe(bridge.clone());
        network.subscribe(bridge.clone());
        if let Err(err) = adapters.power_watcher.start(Arc::clone(&power)) {
            warnings.push(DaemonWarning::PowerEvents(err));
        }
        if let Err(err) = adapters.network_watcher.start(Arc::clone(&network)) {
            warnings.push(DaemonWarning::NetworkEvents(err));
        }

        lifecycle.transition(LifecycleState::Running)?;
        let shared = Arc::new(Shared {
            tx,
            hub,
            lifecycle,
            status,
            warnings,
            policy,
            transport: guarded,
            llm,
            store: store.clone(),
            blobs,
            read_store,
            models,
            mcp_allow_transcripts: config.mcp_allow_transcripts,
            clock: adapters.clock,
            power,
            network,
        });
        Ok(Self {
            handle: DaemonHandle { shared },
            worker: Some(worker),
            _bridge: bridge,
            _lock: lock,
        })
    }

    #[must_use]
    pub fn handle(&self) -> DaemonHandle {
        self.handle.clone()
    }

    /// Closes any open meeting, stops the loop, checkpoints the WAL and joins the threads.
    pub fn shutdown(mut self) -> Result<(), DaemonError> {
        self.stop()
    }

    fn stop(&mut self) -> Result<(), DaemonError> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        let shared = &self.handle.shared;
        // A failed transition only means an earlier attempt already got past this point.
        let _ = shared.lifecycle.transition(LifecycleState::Stopping);
        let (ack, acked) = mpsc::channel();
        if shared.tx.send(LoopMsg::Shutdown(ack)).is_ok() {
            let _ = acked.recv();
        }
        let joined = worker.join();
        let stored = shared.store.shutdown();
        let _ = shared.lifecycle.transition(LifecycleState::Stopped);
        joined.map_err(|_| DaemonError::WorkerPanicked)?;
        stored.map_err(DaemonError::from)
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod ai_tests;
#[cfg(test)]
mod models_tests;
#[cfg(test)]
mod postcall_tests;
#[cfg(test)]
mod summary_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod testutil;
