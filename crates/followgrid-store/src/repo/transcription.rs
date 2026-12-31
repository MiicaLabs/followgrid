//! The state of a transcription run: a resume point per channel and decoded text kept hidden
//! until the whole run is published.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use followgrid_domain::{AudioSource, MeetingId, TranscriptSegment};
use rusqlite::{Connection, params};

/// Where a channel's run stands, in samples of the spooled 16 kHz audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelProgress {
    pub source: AudioSource,
    /// First sample not yet decoded.
    pub next_sample: u64,
    pub total_samples: u64,
}

fn save_chunk(
    conn: &Connection,
    id: &MeetingId,
    source: AudioSource,
    segments: &[TranscriptSegment],
    progress: (u64, u64),
) -> Result<()> {
    let to_i64 =
        |n: u64| i64::try_from(n).map_err(|_| StoreError::InvalidData(format!("sample index {n}")));
    let (next_sample, total_samples) = (to_i64(progress.0)?, to_i64(progress.1)?);
    let mut insert = conn.prepare_cached(
        "INSERT INTO pending_segments (meeting_id, source, start_ms, end_ms, text, confidence)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for s in segments {
        insert.execute(params![
            id.as_str(),
            s.source.as_str(),
            s.start_ms,
            s.end_ms,
            s.text,
            s.confidence.map(f64::from),
        ])?;
    }
    conn.execute(
        "INSERT INTO transcription_progress (meeting_id, source, next_sample, total_samples)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (meeting_id, source) DO UPDATE SET
            next_sample = excluded.next_sample, total_samples = excluded.total_samples",
        params![id.as_str(), source.as_str(), next_sample, total_samples],
    )?;
    Ok(())
}

fn progress(conn: &Connection, id: &MeetingId) -> Result<Vec<ChannelProgress>> {
    let rows = conn
        .prepare_cached(
            "SELECT source, next_sample, total_samples FROM transcription_progress
             WHERE meeting_id = ?1 ORDER BY source",
        )?
        .query_map([id.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(source, next, total)| {
            Ok(ChannelProgress {
                source: AudioSource::parse(&source)?,
                next_sample: u64::try_from(next)
                    .map_err(|_| StoreError::InvalidData("negative resume point".into()))?,
                total_samples: u64::try_from(total)
                    .map_err(|_| StoreError::InvalidData("negative channel length".into()))?,
            })
        })
        .collect()
}

fn pending(conn: &Connection, id: &MeetingId) -> Result<Vec<(i64, TranscriptSegment)>> {
    let rows = conn
        .prepare_cached(
            "SELECT id, source, start_ms, end_ms, text, confidence
             FROM pending_segments WHERE meeting_id = ?1 ORDER BY id",
        )?
        .query_map([id.as_str()], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<f32>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(row, source, start_ms, end_ms, text, confidence)| {
            let segment = TranscriptSegment {
                meeting_id: id.clone(),
                source: AudioSource::parse(&source)?,
                start_ms,
                end_ms,
                text,
                confidence,
            };
            Ok((row, segment))
        })
        .collect()
}

fn publish(conn: &Connection, id: &MeetingId, left_out: &[i64]) -> Result<usize> {
    for row in left_out {
        conn.execute(
            "DELETE FROM pending_segments WHERE id = ?1 AND meeting_id = ?2",
            params![row, id.as_str()],
        )?;
    }
    let moved = conn.execute(
        "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text, confidence)
         SELECT meeting_id, source, start_ms, end_ms, text, confidence
         FROM pending_segments WHERE meeting_id = ?1 ORDER BY id",
        [id.as_str()],
    )?;
    discard(conn, id)?;
    Ok(moved)
}

fn discard(conn: &Connection, id: &MeetingId) -> Result<()> {
    conn.execute(
        "DELETE FROM pending_segments WHERE meeting_id = ?1",
        [id.as_str()],
    )?;
    conn.execute(
        "DELETE FROM transcription_progress WHERE meeting_id = ?1",
        [id.as_str()],
    )?;
    Ok(())
}

impl StoreHandle {
    /// Keeps one decoded chunk's segments out of sight and moves the channel's resume point, in
    /// one transaction: a crash leaves either both or neither.
    pub fn save_chunk(
        &self,
        meeting_id: &MeetingId,
        source: AudioSource,
        segments: Vec<TranscriptSegment>,
        next_sample: u64,
        total_samples: u64,
    ) -> Result<()> {
        let id = meeting_id.clone();
        self.write(move |c| save_chunk(c, &id, source, &segments, (next_sample, total_samples)))
    }

    /// The resume point of every channel that has one.
    pub fn transcription_progress(&self, meeting_id: &MeetingId) -> Result<Vec<ChannelProgress>> {
        self.read(|c| progress(c, meeting_id))
    }

    /// The segments decoded so far, each with the key that `publish_transcript` leaves it out by.
    pub fn pending_segments(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<(i64, TranscriptSegment)>> {
        self.read(|c| pending(c, meeting_id))
    }

    /// Makes every pending segment but `left_out` part of the transcript and clears the run's
    /// state, in one transaction; returns how many segments were published.
    pub fn publish_transcript(&self, meeting_id: &MeetingId, left_out: Vec<i64>) -> Result<usize> {
        let id = meeting_id.clone();
        self.write(move |c| publish(c, &id, &left_out))
    }

    /// Forgets the pending segments and the resume points of a run that will not finish.
    pub fn discard_transcription(&self, meeting_id: &MeetingId) -> Result<()> {
        let id = meeting_id.clone();
        self.write(move |c| discard(c, &id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::RetentionPolicy;

    fn segment(id: &MeetingId, source: AudioSource, start: i64, text: &str) -> TranscriptSegment {
        TranscriptSegment::new(
            id.clone(),
            source,
            start,
            start + 500,
            text.to_owned(),
            None,
        )
        .unwrap()
    }

    #[test]
    fn a_segment_left_out_is_not_published() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let id = MeetingId::new("m1").unwrap();
        let segments = vec![
            segment(&id, AudioSource::Mic, 0, "echo"),
            segment(&id, AudioSource::Mic, 900, "voice"),
        ];
        store
            .save_chunk(&id, AudioSource::Mic, segments, 10, 10)
            .unwrap();
        let pending = store.pending_segments(&id).unwrap();
        assert_eq!(pending[1].1.text, "voice");
        assert_eq!(
            store.publish_transcript(&id, vec![pending[0].0]).unwrap(),
            1
        );
        assert!(store.pending_segments(&id).unwrap().is_empty());
    }

    #[test]
    fn a_chunk_is_hidden_from_readers_and_search_until_the_run_is_published() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let id = MeetingId::new("m1").unwrap();
        store
            .save_chunk(
                &id,
                AudioSource::Mic,
                vec![segment(&id, AudioSource::Mic, 0, "bonjour tout le monde")],
                480_000,
                960_000,
            )
            .unwrap();
        store
            .save_chunk(
                &id,
                AudioSource::Mic,
                vec![segment(&id, AudioSource::Mic, 30_000, "la suite")],
                960_000,
                960_000,
            )
            .unwrap();

        assert!(store.list_segments(&id).unwrap().is_empty());
        let hits = store.search("bonjour", 5).unwrap();
        assert!(hits.is_empty());
        // One resume point per channel, always the latest.
        assert_eq!(
            store.transcription_progress(&id).unwrap(),
            [ChannelProgress {
                source: AudioSource::Mic,
                next_sample: 960_000,
                total_samples: 960_000
            }]
        );

        assert_eq!(store.publish_transcript(&id, Vec::new()).unwrap(), 2);
        let texts: Vec<_> = store
            .list_segments(&id)
            .unwrap()
            .into_iter()
            .map(|s| s.text)
            .collect();
        assert_eq!(texts, ["bonjour tout le monde", "la suite"]);
        assert!(!store.search("bonjour", 5).unwrap().is_empty());
        assert!(store.transcription_progress(&id).unwrap().is_empty());
        // Nothing is left pending, so a second publish moves nothing.
        assert_eq!(store.publish_transcript(&id, Vec::new()).unwrap(), 0);
        assert_eq!(store.list_segments(&id).unwrap().len(), 2);
    }

    #[test]
    fn a_chunk_for_an_unknown_meeting_stores_nothing() {
        let (_dir, store, _clock) = store();
        let id = MeetingId::new("ghost").unwrap();
        let err = store.save_chunk(
            &id,
            AudioSource::Mic,
            vec![segment(&id, AudioSource::Mic, 0, "x")],
            1,
            1,
        );
        assert!(err.is_err());
        assert!(store.transcription_progress(&id).unwrap().is_empty());
    }

    #[test]
    fn discarding_forgets_everything_and_publishes_nothing() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let id = MeetingId::new("m1").unwrap();
        store
            .save_chunk(
                &id,
                AudioSource::System,
                vec![segment(&id, AudioSource::System, 0, "perdu")],
                10,
                20,
            )
            .unwrap();
        store.discard_transcription(&id).unwrap();
        assert!(store.transcription_progress(&id).unwrap().is_empty());
        assert_eq!(store.publish_transcript(&id, Vec::new()).unwrap(), 0);
        assert!(store.list_segments(&id).unwrap().is_empty());
    }

    #[test]
    fn deleting_a_meeting_removes_its_pending_rows() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let id = MeetingId::new("m1").unwrap();
        store
            .save_chunk(
                &id,
                AudioSource::Mic,
                vec![segment(&id, AudioSource::Mic, 0, "x")],
                1,
                2,
            )
            .unwrap();
        store.delete_meeting_rows(&id).unwrap();
        assert!(store.transcription_progress(&id).unwrap().is_empty());
        let pending = store
            .read(|c| {
                Ok(
                    c.query_row("SELECT count(*) FROM pending_segments", [], |r| {
                        r.get::<_, i64>(0)
                    })?,
                )
            })
            .unwrap();
        assert_eq!(pending, 0);
    }
}
