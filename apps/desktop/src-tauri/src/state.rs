use std::sync::{Mutex, PoisonError};

use followgrid_daemon::{Daemon, DaemonError, DaemonHandle};

/// Daemon owned by the app: the handle serves commands, the daemon itself is kept
/// so it can be shut down gracefully when the app exits.
pub struct AppState {
    handle: DaemonHandle,
    daemon: Mutex<Option<Daemon>>,
}

impl AppState {
    pub fn new(daemon: Daemon) -> Self {
        Self {
            handle: daemon.handle(),
            daemon: Mutex::new(Some(daemon)),
        }
    }

    pub fn handle(&self) -> DaemonHandle {
        self.handle.clone()
    }

    /// Stops the daemon once; later calls are no-ops.
    pub fn shutdown(&self) -> Result<(), DaemonError> {
        let daemon = self
            .daemon
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match daemon {
            Some(daemon) => daemon.shutdown(),
            None => Ok(()),
        }
    }
}
