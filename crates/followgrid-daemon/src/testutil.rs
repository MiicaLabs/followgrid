//! Shared fixtures for unit tests.

use crate::config::MockCaptureFactory;
use crate::{Adapters, Daemon, DaemonConfig, DaemonHandle};
use followgrid_audio::capture::mock::Signal;
use followgrid_domain::Clock;
use followgrid_os::AppPaths;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// Manually advanced clock.
#[derive(Debug)]
pub(crate) struct FakeClock(AtomicI64);

impl FakeClock {
    pub(crate) fn new(now_ms: i64) -> Arc<Self> {
        Arc::new(Self(AtomicI64::new(now_ms)))
    }

    pub(crate) fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub(crate) struct Harness {
    pub dir: TempDir,
    pub daemon: Daemon,
    pub handle: DaemonHandle,
    pub clock: Arc<FakeClock>,
}

impl Harness {
    /// Most recent meetings first.
    pub(crate) fn meetings(&self) -> Vec<followgrid_domain::Meeting> {
        self.handle.shared.store.list_meetings(10).unwrap()
    }
}

pub(crate) fn harness(local_strict: bool, tweak: impl FnOnce(&mut Adapters)) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let clock = FakeClock::new(1_700_000_000_000);
    let mut adapters = Adapters::production(&paths);
    adapters.clock = clock.clone();
    adapters.tick = Duration::from_millis(5);
    // Never open real audio hardware from a test: it may be missing or need a permission.
    adapters.capture = Arc::new(MockCaptureFactory {
        mic: Signal::Silence,
        system: Signal::Silence,
    });
    // Never touch the user's keychain from a test: macOS asks them to confirm each access.
    adapters.secrets = Arc::new(followgrid_os::InMemorySecretStore::new());
    tweak(&mut adapters);
    let mut config = DaemonConfig::new(paths);
    config.local_strict = local_strict;
    let daemon = Daemon::start_with(config, adapters).unwrap();
    let handle = daemon.handle();
    Harness {
        dir,
        daemon,
        handle,
        clock,
    }
}

/// Waits for the first event matching `pred`.
pub(crate) fn wait_for<T>(
    rx: &Receiver<followgrid_protocol::Event>,
    mut pred: impl FnMut(&followgrid_protocol::Event) -> Option<T>,
) -> T {
    // Long enough for a busy CI machine; a passing test never waits this long.
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = rx.recv_timeout(left).expect("timed out waiting for event");
        if let Some(found) = pred(&event) {
            return found;
        }
    }
}
