//! Audio garbage collection: retention-policy purges and LRU eviction under a size budget.
//!
//! All decisions use the injected [`Clock`], so runs are deterministic. Database
//! references are removed first (atomically); files are deleted only for hashes
//! that no meeting references anymore.

use crate::actor::StoreHandle;
use crate::error::Result;
use crate::repo::audio::Orphan;
use followgrid_domain::{BlobStore, Clock, MeetingId, RetentionPolicy};
use std::sync::Arc;

/// What a GC pass removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GcReport {
    pub blobs_removed: usize,
    pub bytes_freed: u64,
}

impl GcReport {
    fn absorb(&mut self, other: Self) {
        self.blobs_removed += other.blobs_removed;
        self.bytes_freed += other.bytes_freed;
    }
}

/// Garbage collector bound to a store, a blob store and a clock.
pub struct Gc {
    store: StoreHandle,
    blobs: Arc<dyn BlobStore>,
    clock: Arc<dyn Clock>,
}

impl Gc {
    pub fn new(store: StoreHandle, blobs: Arc<dyn BlobStore>, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            blobs,
            clock,
        }
    }

    /// Deletes the files of orphaned blobs, continuing past failures so one bad file
    /// does not keep the rest around; the first error is returned afterwards.
    fn delete_files(&self, orphans: Vec<Orphan>) -> Result<GcReport> {
        let mut report = GcReport::default();
        let mut first_error = None;
        for orphan in orphans {
            match self.blobs.delete(&orphan.sha256) {
                Ok(()) => {
                    report.blobs_removed += 1;
                    report.bytes_freed += orphan.size_bytes;
                }
                Err(err) => {
                    first_error.get_or_insert(err);
                }
            }
        }
        match first_error {
            Some(err) => Err(err.into()),
            None => Ok(report),
        }
    }

    fn purge_meeting(&self, id: &MeetingId) -> Result<GcReport> {
        let orphans = self.store.release_meeting_audio(id)?;
        self.delete_files(orphans)
    }

    /// Records that transcription is final and, for `ZeroAudio` meetings, purges the
    /// audio right away.
    pub fn complete_transcription(&self, id: &MeetingId) -> Result<GcReport> {
        self.store.set_transcript_complete(id, true)?;
        let zero_audio = self
            .store
            .get_meeting(id)?
            .is_some_and(|m| m.retention == RetentionPolicy::ZeroAudio);
        if zero_audio {
            self.purge_meeting(id)
        } else {
            Ok(GcReport::default())
        }
    }

    /// Applies every meeting's retention policy to its audio (`ZeroAudio` once the
    /// transcript is complete, `Days(n)` once `n` days passed since the meeting ended).
    pub fn purge_expired(&self) -> Result<GcReport> {
        let now = self.clock.now_ms();
        let mut total = GcReport::default();
        for owner in self.store.audio_owners()? {
            // A meeting that has not ended is still producing audio.
            let Some(ended_at) = owner.ended_at_ms else {
                continue;
            };
            let age_ms = now.saturating_sub(ended_at);
            if owner
                .retention
                .should_purge_audio(age_ms, owner.transcript_complete)
            {
                total.absorb(self.purge_meeting(&owner.meeting_id)?);
            }
        }
        Ok(total)
    }

    /// Evicts least-recently-used blobs until stored audio fits in `budget_bytes`.
    pub fn evict_lru(&self, budget_bytes: u64) -> Result<GcReport> {
        let evicted = self.store.evict_lru_rows(budget_bytes)?;
        self.delete_files(evicted)
    }

    /// Retention purge followed by LRU eviction when a budget is given.
    pub fn run(&self, budget_bytes: Option<u64>) -> Result<GcReport> {
        let mut total = self.purge_expired()?;
        if let Some(budget) = budget_bytes {
            total.absorb(self.evict_lru(budget)?);
        }
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AudioBlob;
    use crate::blob::FsBlobStore;
    use crate::testutil::{FakeClock, meeting, store_with_clock};
    use followgrid_domain::Meeting;
    use tempfile::TempDir;

    const DAY_MS: i64 = 86_400_000;

    struct Fixture {
        _dir: TempDir,
        store: StoreHandle,
        blobs: Arc<FsBlobStore>,
        clock: Arc<FakeClock>,
        gc: Gc,
    }

    fn fixture() -> Fixture {
        let clock = FakeClock::new(100 * DAY_MS);
        let (dir, store) = store_with_clock(clock.clone());
        let blobs = Arc::new(FsBlobStore::new(dir.path().join("data")));
        let gc = Gc::new(store.clone(), blobs.clone(), clock.clone());
        Fixture {
            _dir: dir,
            store,
            blobs,
            clock,
            gc,
        }
    }

    impl Fixture {
        fn meeting(&self, id: &str, retention: RetentionPolicy, ended_at: Option<i64>) -> Meeting {
            let mut m = meeting(id, 0, retention);
            if let Some(end) = ended_at {
                m.stop(end).unwrap();
            }
            self.store.upsert_meeting(&m).unwrap();
            m
        }

        /// Stores real bytes and registers them for `meeting_id`.
        fn audio(&self, meeting_id: &MeetingId, content: &[u8], accessed: i64) -> String {
            let hash = self.blobs.put(content).unwrap();
            self.store
                .register_audio_blob(&AudioBlob {
                    meeting_id: meeting_id.clone(),
                    sha256: hash.clone(),
                    size_bytes: content.len() as u64,
                    start_ms: 0,
                    end_ms: 1,
                    is_encrypted: false,
                    created_at_ms: 0,
                    last_accessed_ms: accessed,
                })
                .unwrap();
            hash
        }
    }

    #[test]
    fn lru_evicts_oldest_until_budget_fits() {
        let f = fixture();
        let m = f.meeting("m1", RetentionPolicy::Keep, Some(1));
        let old = f.audio(&m.id, &[1; 100], 10);
        let mid = f.audio(&m.id, &[2; 100], 20);
        let new = f.audio(&m.id, &[3; 100], 30);

        let none = f.gc.evict_lru(300).unwrap();
        assert_eq!(none, GcReport::default());

        let report = f.gc.evict_lru(150).unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 2,
                bytes_freed: 200
            }
        );
        assert!(!f.blobs.exists(&old));
        assert!(!f.blobs.exists(&mid));
        assert!(f.blobs.exists(&new));
        assert_eq!(f.store.list_audio_blobs(&m.id).unwrap().len(), 1);
    }

    #[test]
    fn touching_a_blob_protects_it() {
        let f = fixture();
        let m = f.meeting("m1", RetentionPolicy::Keep, Some(1));
        let old = f.audio(&m.id, &[1; 100], 10);
        let newer = f.audio(&m.id, &[2; 100], 20);
        f.clock.set(200 * DAY_MS);
        f.store.touch_audio_blob(&old).unwrap();

        f.gc.evict_lru(100).unwrap();
        assert!(f.blobs.exists(&old));
        assert!(!f.blobs.exists(&newer));
    }

    #[test]
    fn lru_spares_recording_meetings_and_shared_blobs_count_once() {
        let f = fixture();
        let live = f.meeting("live", RetentionPolicy::Keep, None);
        let done = f.meeting("done", RetentionPolicy::Keep, Some(1));
        let live_hash = f.audio(&live.id, &[9; 100], 1);
        // Same bytes referenced by two meetings: stored (and counted) once.
        let shared = f.audio(&done.id, &[5; 100], 2);
        f.audio(&live.id, &[5; 100], 3);

        let report = f.gc.evict_lru(0).unwrap();
        // `shared` is also referenced by a recording meeting, so nothing may go.
        assert_eq!(report, GcReport::default());
        assert!(f.blobs.exists(&live_hash));
        assert!(f.blobs.exists(&shared));
    }

    #[test]
    fn zero_audio_purges_when_transcription_completes() {
        let f = fixture();
        let m = f.meeting("m1", RetentionPolicy::ZeroAudio, Some(1));
        let keep = f.meeting("k1", RetentionPolicy::Keep, Some(1));
        let h = f.audio(&m.id, &[1; 64], 1);
        let kept = f.audio(&keep.id, &[2; 64], 1);

        // Not purged before the transcript is final, even by a full pass.
        assert_eq!(f.gc.run(None).unwrap(), GcReport::default());
        assert!(f.blobs.exists(&h));

        let report = f.gc.complete_transcription(&m.id).unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 1,
                bytes_freed: 64
            }
        );
        assert!(!f.blobs.exists(&h));
        assert!(f.store.list_audio_blobs(&m.id).unwrap().is_empty());

        // Other policies are untouched by that completion.
        let none = f.gc.complete_transcription(&keep.id).unwrap();
        assert_eq!(none, GcReport::default());
        assert!(f.blobs.exists(&kept));
    }

    #[test]
    fn zero_audio_keeps_files_still_used_elsewhere() {
        let f = fixture();
        let zero = f.meeting("z", RetentionPolicy::ZeroAudio, Some(1));
        let other = f.meeting("o", RetentionPolicy::Keep, Some(1));
        let h = f.audio(&zero.id, &[4; 10], 1);
        f.audio(&other.id, &[4; 10], 1);

        let report = f.gc.complete_transcription(&zero.id).unwrap();
        assert_eq!(report, GcReport::default());
        assert!(f.blobs.exists(&h));
        assert_eq!(f.store.list_audio_blobs(&other.id).unwrap().len(), 1);
    }

    #[test]
    fn days_policy_uses_the_injected_clock() {
        let f = fixture();
        let ended = 100 * DAY_MS;
        let m = f.meeting("m1", RetentionPolicy::Days(30), Some(ended));
        let live = f.meeting("live", RetentionPolicy::Days(1), None);
        let h = f.audio(&m.id, &[1; 32], 1);
        let live_hash = f.audio(&live.id, &[2; 32], 1);

        f.clock.set(ended + 29 * DAY_MS);
        assert_eq!(f.gc.purge_expired().unwrap(), GcReport::default());
        assert!(f.blobs.exists(&h));

        f.clock.set(ended + 30 * DAY_MS);
        let report = f.gc.run(None).unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 1,
                bytes_freed: 32
            }
        );
        assert!(!f.blobs.exists(&h));
        // Meetings that never ended are not aged out.
        assert!(f.blobs.exists(&live_hash));
    }

    #[test]
    fn run_combines_retention_and_budget() {
        let f = fixture();
        let zero = f.meeting("z", RetentionPolicy::ZeroAudio, Some(1));
        let keep = f.meeting("k", RetentionPolicy::Keep, Some(1));
        f.audio(&zero.id, &[1; 50], 1);
        f.store.set_transcript_complete(&zero.id, true).unwrap();
        f.audio(&keep.id, &[2; 50], 5);
        f.audio(&keep.id, &[3; 50], 6);

        let report = f.gc.run(Some(50)).unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 2,
                bytes_freed: 100
            }
        );
    }
}
