//! Metadata of audio blobs held in the content-addressed store.
//!
//! These rows drive garbage collection; the bytes themselves live in
//! [`FsBlobStore`](crate::FsBlobStore).

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use followgrid_domain::{MeetingId, RetentionPolicy};
use rusqlite::{Connection, OptionalExtension, params};

/// Encoding of a stored blob; mirrors the `audio_blobs.codec` CHECK constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    Opus,
    PcmS16le,
}

impl AudioCodec {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opus => "opus",
            Self::PcmS16le => "pcm_s16le",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "opus" => Ok(Self::Opus),
            "pcm_s16le" => Ok(Self::PcmS16le),
            other => Err(StoreError::InvalidData(format!(
                "unknown audio codec {other}"
            ))),
        }
    }
}

/// One stored blob attributed to a meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlob {
    pub meeting_id: MeetingId,
    /// SHA-256 (hex) of the plaintext, i.e. the blob store address.
    pub sha256: String,
    pub size_bytes: u64,
    pub codec: AudioCodec,
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_encrypted: bool,
    pub created_at_ms: i64,
    pub last_accessed_ms: i64,
}

/// A blob whose last database reference was just removed; its file can be deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Orphan {
    pub sha256: String,
    pub size_bytes: u64,
}

/// What retention needs to know about a meeting that still has audio.
#[derive(Debug, Clone)]
pub(crate) struct AudioOwner {
    pub meeting_id: MeetingId,
    pub retention: RetentionPolicy,
    pub ended_at_ms: Option<i64>,
    pub transcript_complete: bool,
}

fn to_i64(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| StoreError::InvalidData(format!("size {value} out of range")))
}

fn to_u64(value: i64) -> Result<u64> {
    u64::try_from(value).map_err(|_| StoreError::InvalidData(format!("negative size {value}")))
}

fn register(conn: &Connection, b: &AudioBlob) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO audio_blobs
            (meeting_id, sha256, size_bytes, codec, start_ms, end_ms, is_encrypted,
             created_at_ms, last_accessed_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (meeting_id, sha256) DO UPDATE SET
            size_bytes = excluded.size_bytes,
            codec = excluded.codec,
            start_ms = excluded.start_ms,
            end_ms = excluded.end_ms,
            is_encrypted = excluded.is_encrypted,
            last_accessed_ms = excluded.last_accessed_ms",
    )?
    .execute(params![
        b.meeting_id.as_str(),
        b.sha256,
        to_i64(b.size_bytes)?,
        b.codec.as_str(),
        b.start_ms,
        b.end_ms,
        b.is_encrypted,
        b.created_at_ms,
        b.last_accessed_ms,
    ])?;
    Ok(())
}

fn list(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<AudioBlob>> {
    let rows = conn
        .prepare_cached(
            "SELECT sha256, size_bytes, codec, start_ms, end_ms, is_encrypted, created_at_ms,
                    last_accessed_ms
             FROM audio_blobs WHERE meeting_id = ?1 ORDER BY start_ms, id",
        )?
        .query_map([meeting_id.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(
            |(sha256, size, codec, start_ms, end_ms, is_encrypted, created, accessed)| {
                Ok(AudioBlob {
                    meeting_id: meeting_id.clone(),
                    sha256,
                    size_bytes: to_u64(size)?,
                    codec: AudioCodec::parse(&codec)?,
                    start_ms,
                    end_ms,
                    is_encrypted,
                    created_at_ms: created,
                    last_accessed_ms: accessed,
                })
            },
        )
        .collect()
}

fn is_referenced(conn: &Connection, sha256: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM audio_blobs WHERE sha256 = ?1)",
        [sha256],
        |r| r.get(0),
    )?)
}

/// Deletes a meeting's blob rows and returns the hashes nothing else references anymore.
///
/// With `only_if_transcript_complete`, nothing is released unless the meeting's
/// transcript is final; the check shares the transaction with the delete.
pub(crate) fn release_meeting(
    conn: &Connection,
    meeting_id: &MeetingId,
    only_if_transcript_complete: bool,
) -> Result<Vec<Orphan>> {
    if only_if_transcript_complete {
        let complete: Option<bool> = conn
            .query_row(
                "SELECT transcript_complete FROM meetings WHERE id = ?1",
                [meeting_id.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        if complete != Some(true) {
            return Ok(Vec::new());
        }
    }
    let held = conn
        .prepare_cached("SELECT sha256, size_bytes FROM audio_blobs WHERE meeting_id = ?1")?
        .query_map([meeting_id.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    conn.execute(
        "DELETE FROM audio_blobs WHERE meeting_id = ?1",
        [meeting_id.as_str()],
    )?;
    let mut orphans = Vec::new();
    for (sha256, size) in held {
        if !is_referenced(conn, &sha256)? {
            orphans.push(Orphan {
                sha256,
                size_bytes: to_u64(size)?,
            });
        }
    }
    Ok(orphans)
}

/// Drops least-recently-used blobs (all references to a hash at once) until the
/// distinct stored bytes fit in `budget_bytes`. Blobs of meetings still recording are kept.
fn evict_lru(conn: &Connection, budget_bytes: u64) -> Result<Vec<Orphan>> {
    let total: i64 = conn.query_row(
        "SELECT COALESCE(SUM(size), 0) FROM (SELECT MAX(size_bytes) AS size FROM audio_blobs GROUP BY sha256)",
        [],
        |r| r.get(0),
    )?;
    let mut total = to_u64(total)?;
    if total <= budget_bytes {
        return Ok(Vec::new());
    }
    let candidates = conn
        .prepare_cached(
            "SELECT sha256, MAX(size_bytes) AS size, MAX(last_accessed_ms) AS accessed
             FROM audio_blobs
             WHERE sha256 NOT IN (
                SELECT b.sha256 FROM audio_blobs b JOIN meetings m ON m.id = b.meeting_id
                WHERE m.status = 'recording')
             GROUP BY sha256
             ORDER BY accessed ASC, sha256 ASC",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Protected blobs (still recording) cannot go. If they alone are over budget, evicting
    // everything else would not fit it either and only destroys history.
    let evictable = candidates
        .iter()
        .try_fold(0_u64, |sum, (_, size)| to_u64(*size).map(|s| sum + s))?;
    if total.saturating_sub(evictable) > budget_bytes {
        return Ok(Vec::new());
    }
    let mut evicted = Vec::new();
    for (sha256, size) in candidates {
        if total <= budget_bytes {
            break;
        }
        conn.execute("DELETE FROM audio_blobs WHERE sha256 = ?1", [&sha256])?;
        let size = to_u64(size)?;
        total = total.saturating_sub(size);
        evicted.push(Orphan {
            sha256,
            size_bytes: size,
        });
    }
    Ok(evicted)
}

fn owners(conn: &Connection) -> Result<Vec<AudioOwner>> {
    let rows = conn
        .prepare_cached(
            "SELECT DISTINCT m.id, m.retention, m.ended_at_ms, m.transcript_complete
             FROM meetings m JOIN audio_blobs b ON b.meeting_id = m.id ORDER BY m.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(id, retention, ended_at_ms, transcript_complete)| {
            Ok(AudioOwner {
                meeting_id: MeetingId::new(id)?,
                retention: RetentionPolicy::from_db_string(&retention)?,
                ended_at_ms,
                transcript_complete,
            })
        })
        .collect()
}

impl StoreHandle {
    /// Records (or refreshes) a blob reference; the meeting must exist.
    pub fn register_audio_blob(&self, blob: &AudioBlob) -> Result<()> {
        let blob = blob.clone();
        self.write(move |c| register(c, &blob))
    }

    pub fn list_audio_blobs(&self, meeting_id: &MeetingId) -> Result<Vec<AudioBlob>> {
        self.read(|c| list(c, meeting_id))
    }

    /// Marks every reference to `sha256` as used now, protecting it from LRU eviction.
    pub fn touch_audio_blob(&self, sha256: &str) -> Result<()> {
        let sha256 = sha256.to_owned();
        let now = self.now_ms();
        self.write(move |c| {
            c.execute(
                "UPDATE audio_blobs SET last_accessed_ms = ?2 WHERE sha256 = ?1",
                params![sha256, now],
            )?;
            Ok(())
        })
    }

    /// Whether any meeting still references the blob with this hash.
    pub(crate) fn is_blob_referenced(&self, sha256: &str) -> Result<bool> {
        self.read(|c| is_referenced(c, sha256))
    }

    pub(crate) fn release_meeting_audio(
        &self,
        meeting_id: &MeetingId,
        only_if_transcript_complete: bool,
    ) -> Result<Vec<Orphan>> {
        let id = meeting_id.clone();
        self.write(move |c| release_meeting(c, &id, only_if_transcript_complete))
    }

    pub(crate) fn evict_lru_rows(&self, budget_bytes: u64) -> Result<Vec<Orphan>> {
        self.write(move |c| evict_lru(c, budget_bytes))
    }

    pub(crate) fn audio_owners(&self) -> Result<Vec<AudioOwner>> {
        self.read(owners)
    }
}

#[cfg(test)]
mod tests {
    use crate::testutil::{audio_blob as blob, meeting, store};
    use followgrid_domain::RetentionPolicy;

    #[test]
    fn register_list_touch() {
        let (_dir, store, clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let b = blob("m1", 'a', 100, 5);
        store.register_audio_blob(&b).unwrap();
        store.register_audio_blob(&b).unwrap();
        assert_eq!(
            store.list_audio_blobs(&b.meeting_id).unwrap(),
            vec![b.clone()]
        );

        clock.set(9_999);
        store.touch_audio_blob(&b.sha256).unwrap();
        assert_eq!(
            store.list_audio_blobs(&b.meeting_id).unwrap()[0].last_accessed_ms,
            9_999
        );
    }

    #[test]
    fn codec_round_trips_and_is_validated() {
        use super::AudioCodec;
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let mut pcm = blob("m1", 'a', 10, 1);
        pcm.codec = AudioCodec::PcmS16le;
        store.register_audio_blob(&pcm).unwrap();
        assert_eq!(
            store.list_audio_blobs(&pcm.meeting_id).unwrap()[0].codec,
            AudioCodec::PcmS16le
        );
        // Re-registering the same hash refreshes the codec.
        pcm.codec = AudioCodec::Opus;
        store.register_audio_blob(&pcm).unwrap();
        assert_eq!(
            store.list_audio_blobs(&pcm.meeting_id).unwrap()[0].codec,
            AudioCodec::Opus
        );
        assert!(AudioCodec::parse("mp3").is_err());
        for c in [AudioCodec::Opus, AudioCodec::PcmS16le] {
            assert_eq!(AudioCodec::parse(c.as_str()).unwrap(), c);
        }
    }

    #[test]
    fn guarded_release_waits_for_the_transcript() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::ZeroAudio);
        store.upsert_meeting(&m).unwrap();
        store.register_audio_blob(&blob("m1", 'a', 10, 1)).unwrap();

        assert!(store.release_meeting_audio(&m.id, true).unwrap().is_empty());
        assert_eq!(store.list_audio_blobs(&m.id).unwrap().len(), 1);

        store.set_transcript_complete(&m.id, true).unwrap();
        assert_eq!(store.release_meeting_audio(&m.id, true).unwrap().len(), 1);
        assert!(store.list_audio_blobs(&m.id).unwrap().is_empty());

        // An unguarded release ignores the flag.
        store.set_transcript_complete(&m.id, false).unwrap();
        store.register_audio_blob(&blob("m1", 'b', 10, 1)).unwrap();
        assert_eq!(store.release_meeting_audio(&m.id, false).unwrap().len(), 1);
    }

    #[test]
    fn rejects_unknown_meeting_and_bad_hash() {
        let (_dir, store, _clock) = store();
        assert!(
            store
                .register_audio_blob(&blob("ghost", 'a', 1, 0))
                .is_err()
        );
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let mut bad = blob("m1", 'a', 1, 0);
        bad.sha256 = "short".into();
        assert!(store.register_audio_blob(&bad).is_err());
    }
}
