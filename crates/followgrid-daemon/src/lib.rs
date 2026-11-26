//! Local orchestration for Followgrid: the single place where storage, audio, AI and OS
//! adapters are wired together behind the command/event contract used by the UIs.
//!
//! Humans stay in the loop: only a desktop-originated command can approve an action
//! card. The MCP server can propose cards for review and nothing more.

pub mod config;
pub mod error;
pub mod event_loop;
pub mod lifecycle;
pub mod mcp;

mod orchestrator;

pub use config::{
    Adapters, CaptureFactory, DaemonConfig, MockCaptureFactory, PlatformCaptureFactory,
};
pub use error::{DaemonError, DaemonWarning};
pub use event_loop::EventHub;
pub use lifecycle::{CaptureGate, Lifecycle, LifecycleState};
pub use mcp::McpServer;

use config::DaemonPolicy;
use event_loop::{Bridge, LoopMsg, Warnings};
use followgrid_ai::GuardedTransport;
use followgrid_domain::{ApprovalSource, NetworkTransport, PolicyProvider};
use followgrid_os::{NetworkHub, PowerHub};
use followgrid_protocol::{ActionCardDto, Command, Event, MeetingDto, SearchHitDto};
use followgrid_store::{FsBlobStore, Gc, StoreHandle, StoreOptions};
use orchestrator::{Orchestrator, Status};
use serde::Serialize;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

/// Reply to a dispatched [`Command`].
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum CommandReply {
    Ack,
    Meeting(MeetingDto),
    Meetings(Vec<MeetingDto>),
    ActionCard(ActionCardDto),
    SearchHits(Vec<SearchHitDto>),
}

struct Shared {
    tx: Sender<LoopMsg>,
    hub: EventHub,
    lifecycle: Lifecycle,
    status: Arc<Status>,
    warnings: Warnings,
    policy: Arc<DaemonPolicy>,
    transport: Arc<dyn NetworkTransport>,
    store: StoreHandle,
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

    /// Most recent meetings first.
    pub fn list_meetings(&self, limit: u32) -> Result<Vec<MeetingDto>, DaemonError> {
        let meetings = self.shared.store.list_meetings(limit)?;
        Ok(meetings.iter().map(MeetingDto::from).collect())
    }

    /// MCP server bound to this daemon's store and event hub.
    #[must_use]
    pub fn mcp_server(&self) -> McpServer {
        McpServer::new(
            self.shared.store.clone(),
            Arc::clone(&self.shared.clock),
            self.shared.hub.clone(),
        )
    }

    /// The only outbound path: refuses every request while Local Strict is on.
    #[must_use]
    pub fn transport(&self) -> Arc<dyn NetworkTransport> {
        Arc::clone(&self.shared.transport)
    }

    #[must_use]
    pub fn local_strict(&self) -> bool {
        self.shared.policy.local_strict()
    }

    pub fn set_local_strict(&self, on: bool) {
        self.shared.policy.set_local_strict(on);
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
        config.paths.ensure_dirs()?;
        let store = StoreHandle::open(
            config.paths.db_path(),
            StoreOptions {
                clock: Arc::clone(&adapters.clock),
                ..StoreOptions::default()
            },
        )?;
        match Self::wire(&config, adapters, &store) {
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
    ) -> Result<Self, DaemonError> {
        let lifecycle = Lifecycle::new();
        let policy = Arc::new(DaemonPolicy::new(config.local_strict));
        let guarded: Arc<dyn NetworkTransport> = Arc::new(GuardedTransport::new(
            Arc::clone(&policy) as Arc<dyn PolicyProvider>,
            adapters.transport,
        ));
        let blobs = Arc::new(FsBlobStore::new(config.paths.root()));
        let gc = Gc::new(store.clone(), blobs, Arc::clone(&adapters.clock));
        let hub = EventHub::new();
        let warnings = Warnings::default();
        let status = Arc::new(Status::default());
        // Only policy-driven purges run here: the CLI starts a daemon too, so nothing
        // that assumes sole ownership of the data directory may run at startup.
        if let Err(err) = gc.purge_expired() {
            warnings.push(DaemonWarning::Maintenance(err.to_string()));
        }

        let orchestrator = Orchestrator::new(
            store.clone(),
            gc,
            Arc::clone(&adapters.clock),
            adapters.capture,
            adapters.stt,
            hub.clone(),
            warnings.clone(),
            Arc::clone(&status),
        );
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
            store: store.clone(),
            clock: adapters.clock,
            power,
            network,
        });
        Ok(Self {
            handle: DaemonHandle { shared },
            worker: Some(worker),
            _bridge: bridge,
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
mod tests;
#[cfg(test)]
mod testutil;
