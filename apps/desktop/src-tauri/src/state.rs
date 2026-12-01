use std::sync::{Mutex, PoisonError};

use followgrid_daemon::{Daemon, DaemonError, DaemonHandle};
use followgrid_os::InstanceLock;

use crate::pending::Pending;

/// Daemon owned by the app: the handle serves commands, the daemon itself is kept
/// so it can be shut down gracefully when the app exits. The instance lock is held
/// for the life of the state and declared last, so it is released after the daemon.
pub struct AppState {
    handle: DaemonHandle,
    pub pending: Pending,
    daemon: Mutex<Option<Daemon>>,
    _lock: InstanceLock,
}

impl AppState {
    pub fn new(daemon: Daemon, lock: InstanceLock) -> Self {
        Self {
            handle: daemon.handle(),
            pending: Pending::default(),
            daemon: Mutex::new(Some(daemon)),
            _lock: lock,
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
