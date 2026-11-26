//! Shared helpers for unit tests.

use crate::actor::{StoreHandle, StoreOptions};
use crate::{AudioBlob, AudioCodec};
use followgrid_domain::{Clock, Meeting, MeetingId, RetentionPolicy};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tempfile::TempDir;

/// Manually advanced clock.
#[derive(Debug)]
pub struct FakeClock(AtomicI64);

impl FakeClock {
    pub fn new(now_ms: i64) -> Arc<Self> {
        Arc::new(Self(AtomicI64::new(now_ms)))
    }

    pub fn set(&self, now_ms: i64) {
        self.0.store(now_ms, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub fn store_with_clock(clock: Arc<FakeClock>) -> (TempDir, StoreHandle) {
    let dir = tempfile::tempdir().unwrap();
    let options = StoreOptions {
        clock,
        ..StoreOptions::default()
    };
    let handle = StoreHandle::open(dir.path().join("followgrid.db"), options).unwrap();
    (dir, handle)
}

/// Fresh store in a temp dir with a controllable clock starting at 1_000_000.
pub fn store() -> (TempDir, StoreHandle, Arc<FakeClock>) {
    let clock = FakeClock::new(1_000_000);
    let (dir, handle) = store_with_clock(clock.clone());
    (dir, handle, clock)
}

pub fn meeting(id: &str, started_at_ms: i64, retention: RetentionPolicy) -> Meeting {
    Meeting::start(
        MeetingId::new(id).unwrap(),
        format!("Meeting {id}"),
        started_at_ms,
        retention,
    )
}

/// Blob whose hash is `sha_char` repeated 64 times.
pub fn audio_blob(meeting_id: &str, sha_char: char, size: u64, accessed: i64) -> AudioBlob {
    AudioBlob {
        meeting_id: MeetingId::new(meeting_id).unwrap(),
        sha256: sha_char.to_string().repeat(64),
        size_bytes: size,
        codec: AudioCodec::Opus,
        start_ms: 0,
        end_ms: 1_000,
        is_encrypted: false,
        created_at_ms: 1,
        last_accessed_ms: accessed,
    }
}
