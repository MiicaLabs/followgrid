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
    harness_in(tempfile::tempdir().unwrap(), local_strict, tweak)
}

/// Like [`harness`], over a data directory that may already hold a daemon's files.
pub(crate) fn harness_in(
    dir: TempDir,
    local_strict: bool,
    tweak: impl FnOnce(&mut Adapters),
) -> Harness {
    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    let clock = FakeClock::new(1_700_000_000_000);
    let mut adapters = Adapters::production(&paths);
    adapters.clock = clock.clone();
    adapters.tick = Duration::from_millis(5);
    // Tones are not speech, so a real VAD would cut nothing: one chunk per channel instead.
    adapters.chunker = Arc::new(followgrid_ai::FakeChunker {
        chunk_samples: 600 * 16_000,
    });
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

/// Emits each run of non-zero samples as a chunk, like a VAD that hears every sound.
pub(crate) struct NonSilentChunker;

impl followgrid_domain::Chunker for NonSilentChunker {
    fn run(
        &self,
        reader: &mut dyn followgrid_domain::SampleReader,
        from: u64,
        emit: &mut dyn FnMut(
            followgrid_domain::Chunk,
        ) -> followgrid_domain::Result<std::ops::ControlFlow<()>>,
    ) -> followgrid_domain::Result<()> {
        let mut all = Vec::new();
        loop {
            let block = reader.read(from + all.len() as u64, 160_000)?;
            if block.is_empty() {
                break;
            }
            all.extend(block);
        }
        let mut at = 0;
        while at < all.len() {
            if all[at] == 0.0 {
                at += 1;
                continue;
            }
            let end = all[at..]
                .iter()
                .position(|s| *s == 0.0)
                .map_or(all.len(), |n| at + n);
            let chunk = followgrid_domain::Chunk {
                start_sample: from + at as u64,
                samples: all[at..end].to_vec(),
            };
            if emit(chunk)?.is_break() {
                break;
            }
            at = end;
        }
        Ok(())
    }
}

/// Waits until the meeting has left `processing` for `ready`.
pub(crate) fn wait_ready(h: &Harness, id: &str) {
    let id = followgrid_domain::MeetingId::new(id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = h
            .handle
            .shared
            .store
            .get_meeting(&id)
            .unwrap()
            .unwrap()
            .status;
        if status == followgrid_domain::MeetingStatus::Ready {
            return;
        }
        assert!(Instant::now() < deadline, "the meeting never became ready");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Waits until a channel of the meeting has audio in the spool.
pub(crate) fn wait_for_spool(h: &Harness, id: &str) {
    let file = h
        .dir
        .path()
        .join("Followgrid")
        .join("spool")
        .join(id)
        .join("mic.pcm");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !file.is_file() {
        assert!(Instant::now() < deadline, "no audio reached the spool");
        std::thread::sleep(Duration::from_millis(10));
    }
}
