//! Audio garbage collection: retention-policy purges and LRU eviction under a size budget.
//!
//! All decisions use the injected [`Clock`], so runs are deterministic. Database
//! references are removed first (atomically); files are deleted only for hashes
//! that no meeting references anymore.

use crate::actor::StoreHandle;
use crate::blob::FsBlobStore;
use crate::error::Result;
use crate::repo::audio::Orphan;
use crate::repo::erase::ErasureReport;
use followgrid_domain::{Clock, MeetingId, RetentionPolicy};
use std::sync::Arc;

/// A blob file is written before its database row, so a file younger than this may
/// still be about to be registered and is never swept as an orphan.
const ORPHAN_GRACE_MS: i64 = 10 * 60 * 1_000;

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
    blobs: Arc<FsBlobStore>,
    clock: Arc<dyn Clock>,
}

impl Gc {
    pub fn new(store: StoreHandle, blobs: Arc<FsBlobStore>, clock: Arc<dyn Clock>) -> Self {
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
            match self.blobs.delete_blob(&orphan.sha256) {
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
            Some(err) => Err(err),
            None => Ok(report),
        }
    }

    /// Releases a meeting's audio; with `only_if_transcript_complete` it is a no-op until
    /// the transcript is final (checked in the same transaction as the delete).
    fn purge_meeting(&self, id: &MeetingId, only_if_transcript_complete: bool) -> Result<GcReport> {
        let orphans = self
            .store
            .release_meeting_audio(id, only_if_transcript_complete)?;
        self.delete_files(orphans)
    }

    /// Erases a meeting for good: in one transaction its segments, notes, action cards,
    /// audio references, search-index rows and queued outbox payloads; then the files no
    /// other meeting references. Fails with `NotFound` for an unknown meeting.
    ///
    /// If a file cannot be removed the rows are already gone; the error is returned and
    /// [`sweep_orphans`](Self::sweep_orphans) removes what is left later.
    pub fn delete_meeting(&self, id: &MeetingId) -> Result<ErasureReport> {
        let erased = self.store.delete_meeting_rows(id)?;
        // Files first, so a failed checkpoint cannot leave them behind; then the erased text,
        // which stays readable in older WAL frames until the WAL is truncated.
        let files = self.delete_files(erased.orphans);
        let checkpoint = self.store.checkpoint();
        let files = files?;
        checkpoint?;
        Ok(ErasureReport {
            blobs_removed: files.blobs_removed,
            bytes_freed: files.bytes_freed,
            ..erased.report
        })
    }

    /// Removes blob files that no meeting references (leftovers of failed deletions or
    /// crashes). Files younger than ten minutes are spared: they may be written but not
    /// yet registered.
    pub fn sweep_orphans(&self) -> Result<GcReport> {
        let now = self.clock.now_ms();
        let mut orphans = Vec::new();
        for file in self.blobs.list_blobs()? {
            let settled = now.saturating_sub(file.modified_ms) >= ORPHAN_GRACE_MS;
            if settled && !self.store.is_blob_referenced(&file.hash)? {
                orphans.push(Orphan {
                    sha256: file.hash,
                    size_bytes: file.size_bytes,
                });
            }
        }
        self.delete_files(orphans)
    }

    /// Records that transcription is final and, for `ZeroAudio` meetings, purges the
    /// audio right away. `ZeroAudio` audio is never deleted before this has been recorded.
    pub fn complete_transcription(&self, id: &MeetingId) -> Result<GcReport> {
        self.store.set_transcript_complete(id, true)?;
        let zero_audio = self
            .store
            .get_meeting(id)?
            .is_some_and(|m| m.retention == RetentionPolicy::ZeroAudio);
        if zero_audio {
            self.purge_meeting(id, true)
        } else {
            Ok(GcReport::default())
        }
    }

    /// Applies every meeting's retention policy to its audio (`ZeroAudio` once the
    /// transcript is complete, `Days(n)` once `n` days passed since the meeting ended).
    /// A failing meeting does not block the others; the first error is returned afterwards.
    pub fn purge_expired(&self) -> Result<GcReport> {
        let now = self.clock.now_ms();
        let mut total = GcReport::default();
        let mut first_error = None;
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
                let zero_audio = owner.retention == RetentionPolicy::ZeroAudio;
                match self.purge_meeting(&owner.meeting_id, zero_audio) {
                    Ok(report) => total.absorb(report),
                    Err(err) => {
                        first_error.get_or_insert(err);
                    }
                }
            }
        }
        match first_error {
            Some(err) => Err(err),
            None => Ok(total),
        }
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
    use crate::blob::FsBlobStore;
    use crate::testutil::{FakeClock, meeting, store_with_clock};
    use crate::{AudioBlob, AudioCodec};
    use followgrid_domain::{BlobStore, HybridNote, Meeting};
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
                    codec: AudioCodec::Opus,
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
    fn lru_evicts_nothing_when_the_live_recording_alone_is_over_budget() {
        let f = fixture();
        let live = f.meeting("live", RetentionPolicy::Keep, None);
        let done = f.meeting("done", RetentionPolicy::Keep, Some(1));
        let live_hash = f.audio(&live.id, &[9; 300], 1);
        let old = f.audio(&done.id, &[1; 100], 2);

        // 400 bytes stored, budget 250: the 300 live bytes can never go, so removing the
        // 100 old bytes would not reach the budget either.
        assert_eq!(f.gc.evict_lru(250).unwrap(), GcReport::default());
        assert!(f.blobs.exists(&live_hash));
        assert!(f.blobs.exists(&old));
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
    fn purge_expired_continues_past_a_file_that_cannot_be_deleted() {
        let f = fixture();
        let a = f.meeting("a", RetentionPolicy::Days(1), Some(0));
        let b = f.meeting("b", RetentionPolicy::Days(1), Some(0));
        let stuck = f.audio(&a.id, &[1; 32], 1);
        let fine = f.audio(&b.id, &[2; 32], 1);
        // A non-empty directory where the file should be makes its removal fail.
        let path = f.blobs.blob_path(&stuck).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("x"), b"x").unwrap();

        assert!(f.gc.purge_expired().is_err());
        assert!(!f.blobs.exists(&fine));
        assert!(f.store.list_audio_blobs(&b.id).unwrap().is_empty());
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

    #[test]
    fn zero_audio_is_never_purged_before_its_transcript_is_complete() {
        let f = fixture();
        let open = f.meeting("open", RetentionPolicy::ZeroAudio, Some(1));
        let done = f.meeting("done", RetentionPolicy::ZeroAudio, Some(1));
        let open_hash = f.audio(&open.id, &[1; 8], 1);
        let done_hash = f.audio(&done.id, &[2; 8], 1);
        f.store.set_transcript_complete(&done.id, true).unwrap();

        f.clock.set(10_000 * DAY_MS);
        let report = f.gc.run(None).unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 1,
                bytes_freed: 8
            }
        );
        assert!(f.blobs.exists(&open_hash));
        assert!(!f.blobs.exists(&done_hash));
    }

    #[test]
    fn deleting_a_meeting_leaves_none_of_its_text_in_the_wal() {
        let f = fixture();
        let gone = f.meeting("gone", RetentionPolicy::Keep, Some(1));
        f.store
            .upsert_note(&HybridNote::new(gone.id.clone(), 4, "{}", "zebracrossing").unwrap())
            .unwrap();
        // Keeps the database open so SQLite does not remove the WAL by itself.
        let _witness = rusqlite::Connection::open(f._dir.path().join("followgrid.db")).unwrap();
        let wal = f._dir.path().join("followgrid.db-wal");
        let holds_word = || {
            std::fs::read(&wal)
                .unwrap_or_default()
                .windows(13)
                .any(|bytes| bytes == b"zebracrossing")
        };
        assert!(holds_word());

        f.gc.delete_meeting(&gone.id).unwrap();
        assert!(!holds_word());
    }

    #[test]
    fn delete_meeting_erases_rows_and_files_but_keeps_shared_blobs() {
        let f = fixture();
        let gone = f.meeting("gone", RetentionPolicy::Keep, Some(1));
        let other = f.meeting("other", RetentionPolicy::Keep, Some(1));
        let own = f.audio(&gone.id, &[1; 10], 1);
        let shared = f.audio(&gone.id, &[2; 20], 1);
        f.audio(&other.id, &[2; 20], 1);
        f.store
            .upsert_note(&HybridNote::new(gone.id.clone(), 4, "{}", "private words").unwrap())
            .unwrap();

        let report = f.gc.delete_meeting(&gone.id).unwrap();
        assert_eq!(
            report,
            ErasureReport {
                notes: 1,
                audio_refs: 2,
                blobs_removed: 1,
                bytes_freed: 10,
                ..ErasureReport::default()
            }
        );
        assert!(f.store.get_meeting(&gone.id).unwrap().is_none());
        assert!(f.store.list_audio_blobs(&gone.id).unwrap().is_empty());
        assert!(f.store.search("private", 5).unwrap().is_empty());
        assert!(!f.blobs.exists(&own));
        assert!(f.blobs.exists(&shared));
        assert_eq!(f.store.list_audio_blobs(&other.id).unwrap().len(), 1);

        // Erasing the last holder removes the shared file too; unknown ids are reported.
        let report = f.gc.delete_meeting(&other.id).unwrap();
        assert_eq!(report.blobs_removed, 1);
        assert!(!f.blobs.exists(&shared));
        assert!(matches!(
            f.gc.delete_meeting(&other.id),
            Err(crate::StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn sweep_removes_unreferenced_files_only_once_settled() {
        let f = fixture();
        let m = f.meeting("m1", RetentionPolicy::Keep, Some(1));
        let kept = f.audio(&m.id, &[1; 10], 1);
        let stray = f.blobs.put(&[9; 30]).unwrap();

        // Both files were just written: the stray one may still be about to be registered.
        let written = f.blobs.list_blobs().unwrap()[0].modified_ms;
        f.clock.set(written + 60_000);
        assert_eq!(f.gc.sweep_orphans().unwrap(), GcReport::default());
        assert!(f.blobs.exists(&stray));

        f.clock.set(written + ORPHAN_GRACE_MS + 60_000);
        let report = f.gc.sweep_orphans().unwrap();
        assert_eq!(
            report,
            GcReport {
                blobs_removed: 1,
                bytes_freed: 30
            }
        );
        assert!(!f.blobs.exists(&stray));
        assert!(f.blobs.exists(&kept));
        assert_eq!(f.gc.sweep_orphans().unwrap(), GcReport::default());
    }
}
