//! Meetings, transcript segments and hybrid notes.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use crate::read_only::ReadOnlyStore;
use followgrid_domain::{
    AudioSource, HybridNote, Meeting, MeetingId, MeetingStatus, RetentionPolicy, SummaryFailure,
    SummaryState, TranscriptSegment, TranscriptState,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// Upper bound of any page the store returns, whatever the caller asks for.
pub const MAX_PAGE_LIMIT: u32 = 200;

pub(crate) fn clamp_limit(limit: u32) -> u32 {
    limit.min(MAX_PAGE_LIMIT)
}

struct MeetingRow {
    id: String,
    title: String,
    status: String,
    started_at_ms: i64,
    ended_at_ms: Option<i64>,
    retention: String,
    transcript_state: String,
    summary_state: String,
    voices_mixed: bool,
    capture_app: Option<String>,
    transcript_engine: Option<String>,
    summary_failure: Option<String>,
}

impl MeetingRow {
    const COLUMNS: &'static str = "id, title, status, started_at_ms, ended_at_ms, retention, \
                                   transcript_state, summary_state, voices_mixed, capture_app, transcript_engine, summary_failure";

    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            title: row.get(1)?,
            status: row.get(2)?,
            started_at_ms: row.get(3)?,
            ended_at_ms: row.get(4)?,
            retention: row.get(5)?,
            transcript_state: row.get(6)?,
            summary_state: row.get(7)?,
            voices_mixed: row.get(8)?,
            capture_app: row.get(9)?,
            transcript_engine: row.get(10)?,
            summary_failure: row.get(11)?,
        })
    }

    fn into_domain(self) -> Result<Meeting> {
        Ok(Meeting {
            id: MeetingId::new(self.id)?,
            title: self.title,
            status: MeetingStatus::parse(&self.status)?,
            started_at_ms: self.started_at_ms,
            ended_at_ms: self.ended_at_ms,
            retention: RetentionPolicy::from_db_string(&self.retention)?,
            transcript_state: TranscriptState::parse(&self.transcript_state)?,
            summary_state: SummaryState::parse(&self.summary_state)?,
            voices_mixed: self.voices_mixed,
            capture_app: self.capture_app,
            transcript_engine: self.transcript_engine,
            summary_failure: self
                .summary_failure
                .as_deref()
                .map(SummaryFailure::parse)
                .transpose()?,
        })
    }
}

fn upsert_meeting(conn: &Connection, m: &Meeting, now_ms: i64) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO meetings
            (id, title, status, started_at_ms, ended_at_ms, retention, transcript_state,
             summary_state, voices_mixed, capture_app, transcript_engine, summary_failure,
             created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)
         ON CONFLICT (id) DO UPDATE SET
            status = excluded.status,
            started_at_ms = excluded.started_at_ms,
            ended_at_ms = excluded.ended_at_ms,
            retention = excluded.retention,
            transcript_state = excluded.transcript_state,
            summary_state = excluded.summary_state,
            voices_mixed = excluded.voices_mixed,
            capture_app = excluded.capture_app,
            transcript_engine = excluded.transcript_engine,
            summary_failure = excluded.summary_failure,
            version = version + 1,
            updated_at_ms = excluded.updated_at_ms",
    )?
    .execute(params![
        m.id.as_str(),
        m.title,
        m.status.as_str(),
        m.started_at_ms,
        m.ended_at_ms,
        m.retention.to_db_string(),
        m.transcript_state.as_str(),
        m.summary_state.as_str(),
        m.voices_mixed,
        m.capture_app,
        m.transcript_engine,
        m.summary_failure.map(SummaryFailure::as_str),
        now_ms,
    ])?;
    Ok(())
}

/// Closes meetings a crash left in `recording`. One being transcribed (`processing` or
/// `preparing`) may resume, so it is left for the caller to settle.
fn fail_open_meetings(conn: &Connection, now_ms: i64) -> Result<usize> {
    Ok(conn
        .prepare_cached(
            "UPDATE meetings SET status = 'failed', ended_at_ms = COALESCE(ended_at_ms, ?1),
                transcript_state = 'failed', summary_state = 'empty',
                version = version + 1, updated_at_ms = ?1
             WHERE status = 'recording'",
        )?
        .execute([now_ms])?)
}

fn unfinished_transcriptions(conn: &Connection) -> Result<Vec<Meeting>> {
    let sql = format!(
        "SELECT {} FROM meetings WHERE status IN ('processing', 'preparing')
         ORDER BY started_at_ms, id",
        MeetingRow::COLUMNS
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([], MeetingRow::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(MeetingRow::into_domain).collect()
}

fn get_meeting(conn: &Connection, id: &MeetingId) -> Result<Option<Meeting>> {
    let sql = format!("SELECT {} FROM meetings WHERE id = ?1", MeetingRow::COLUMNS);
    conn.prepare_cached(&sql)?
        .query_row([id.as_str()], MeetingRow::read)
        .optional()?
        .map(MeetingRow::into_domain)
        .transpose()
}

fn list_meetings(conn: &Connection, limit: u32, offset: u32) -> Result<Vec<Meeting>> {
    let sql = format!(
        "SELECT {} FROM meetings ORDER BY started_at_ms DESC, id LIMIT ?1 OFFSET ?2",
        MeetingRow::COLUMNS
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([clamp_limit(limit), offset], MeetingRow::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(MeetingRow::into_domain).collect()
}

fn insert_segments(conn: &Connection, segments: &[TranscriptSegment]) -> Result<usize> {
    let mut stmt = conn.prepare_cached(
        "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text, confidence)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for s in segments {
        stmt.execute(params![
            s.meeting_id.as_str(),
            s.source.as_str(),
            s.start_ms,
            s.end_ms,
            s.text,
            s.confidence.map(f64::from),
        ])?;
    }
    Ok(segments.len())
}

fn list_segments(conn: &Connection, id: &MeetingId) -> Result<Vec<TranscriptSegment>> {
    let rows = conn
        .prepare_cached(
            "SELECT source, start_ms, end_ms, text, confidence FROM transcript_segments
             WHERE meeting_id = ?1 ORDER BY start_ms, id",
        )?
        .query_map([id.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<f64>>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(source, start, end, text, confidence)| {
            // Narrowing is intended: confidence is stored as a double but modeled as f32.
            #[allow(clippy::cast_possible_truncation)]
            let confidence = confidence.map(|c| c as f32);
            Ok(TranscriptSegment::new(
                id.clone(),
                AudioSource::parse(&source)?,
                start,
                end,
                text,
                confidence,
            )?)
        })
        .collect()
}

fn upsert_note(conn: &Connection, n: &HybridNote, now_ms: i64) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO notes (meeting_id, timestamp_ms, doc_json, content_md, tag, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (meeting_id, timestamp_ms) DO UPDATE SET
            doc_json = excluded.doc_json,
            content_md = excluded.content_md,
            tag = excluded.tag,
            version = version + 1,
            updated_at_ms = excluded.updated_at_ms",
    )?
    .execute(params![
        n.meeting_id.as_str(),
        n.timestamp_ms,
        n.doc_json,
        n.content_md,
        n.tag,
        now_ms
    ])?;
    Ok(())
}

fn note_from_parts(
    meeting_id: &MeetingId,
    (timestamp_ms, doc_json, content_md, tag): (i64, String, String, Option<String>),
) -> Result<HybridNote> {
    let note = HybridNote::new(meeting_id.clone(), timestamp_ms, doc_json, content_md)?;
    Ok(match tag {
        Some(tag) => note.with_tag(&tag)?,
        None => note,
    })
}

fn get_note(conn: &Connection, id: &MeetingId, timestamp_ms: i64) -> Result<Option<HybridNote>> {
    conn.prepare_cached(
        "SELECT timestamp_ms, doc_json, content_md, tag FROM notes
         WHERE meeting_id = ?1 AND timestamp_ms = ?2",
    )?
    .query_row(params![id.as_str(), timestamp_ms], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .optional()?
    .map(|parts| note_from_parts(id, parts))
    .transpose()
}

fn list_notes(conn: &Connection, id: &MeetingId) -> Result<Vec<HybridNote>> {
    let rows = conn
        .prepare_cached(
            "SELECT timestamp_ms, doc_json, content_md, tag FROM notes
             WHERE meeting_id = ?1 ORDER BY timestamp_ms",
        )?
        .query_map([id.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|parts| note_from_parts(id, parts))
        .collect()
}

/// Sets the title; `custom` says the user typed it. A suggested title never replaces a typed one.
fn set_title(
    conn: &Connection,
    id: &MeetingId,
    title: &str,
    custom: bool,
    now_ms: i64,
) -> Result<bool> {
    Ok(conn.execute(
        "UPDATE meetings SET title = ?2, title_custom = ?3,
            version = version + 1, updated_at_ms = ?4
         WHERE id = ?1 AND (?3 OR title_custom = 0)",
        params![id.as_str(), title, custom, now_ms],
    )? > 0)
}

fn set_transcript_complete(
    conn: &Connection,
    id: &MeetingId,
    complete: bool,
    now_ms: i64,
) -> Result<()> {
    let changed = conn.execute(
        "UPDATE meetings SET transcript_complete = ?2, updated_at_ms = ?3 WHERE id = ?1",
        params![id.as_str(), complete, now_ms],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            entity: "meeting",
            id: id.to_string(),
        });
    }
    Ok(())
}

impl StoreHandle {
    /// Inserts a meeting or updates its mutable fields. The title and the transcript-complete flag
    /// are kept: they change only through their own calls.
    pub fn upsert_meeting(&self, meeting: &Meeting) -> Result<()> {
        let meeting = meeting.clone();
        let now = self.now_ms();
        self.write(move |c| upsert_meeting(c, &meeting, now))
    }

    /// Marks every meeting still `recording` as failed and returns how many. Only for the
    /// process that owns the data directory, at startup: a live recording would be cut off.
    pub fn fail_open_meetings(&self) -> Result<usize> {
        let now = self.now_ms();
        self.write(move |c| fail_open_meetings(c, now))
    }

    pub fn get_meeting(&self, id: &MeetingId) -> Result<Option<Meeting>> {
        self.read(|c| get_meeting(c, id))
    }

    /// Meetings stopped but not yet transcribed (`processing` or `preparing`), oldest first.
    pub fn unfinished_transcriptions(&self) -> Result<Vec<Meeting>> {
        self.read(unfinished_transcriptions)
    }

    /// Most recent meetings first; `limit` is capped at [`MAX_PAGE_LIMIT`].
    pub fn list_meetings(&self, limit: u32) -> Result<Vec<Meeting>> {
        self.list_meetings_page(limit, 0)
    }

    /// A page of meetings, most recent first; `limit` is capped at [`MAX_PAGE_LIMIT`].
    pub fn list_meetings_page(&self, limit: u32, offset: u32) -> Result<Vec<Meeting>> {
        self.read(|c| list_meetings(c, limit, offset))
    }

    /// Appends segments atomically; returns how many were stored.
    pub fn insert_segments(&self, segments: Vec<TranscriptSegment>) -> Result<usize> {
        self.write(move |c| insert_segments(c, &segments))
    }

    /// Segments of a meeting in chronological order.
    pub fn list_segments(&self, meeting_id: &MeetingId) -> Result<Vec<TranscriptSegment>> {
        self.read(|c| list_segments(c, meeting_id))
    }

    /// One note per `(meeting, timestamp)`; re-saving replaces its content. The timestamp
    /// is an offset in ms from the start of the audio recording, not an epoch time.
    pub fn upsert_note(&self, note: &HybridNote) -> Result<()> {
        let note = note.clone();
        let now = self.now_ms();
        self.write(move |c| upsert_note(c, &note, now))
    }

    pub fn get_note(
        &self,
        meeting_id: &MeetingId,
        timestamp_ms: i64,
    ) -> Result<Option<HybridNote>> {
        self.read(|c| get_note(c, meeting_id, timestamp_ms))
    }

    pub fn list_notes(&self, meeting_id: &MeetingId) -> Result<Vec<HybridNote>> {
        self.read(|c| list_notes(c, meeting_id))
    }

    /// The user's title for a meeting, kept from then on; `false` when no such meeting exists.
    pub fn rename_meeting(&self, id: &MeetingId, title: &str) -> Result<bool> {
        self.titled(id, title, true)
    }

    /// A suggested title, applied only while the user has not typed one; says whether it was.
    pub fn suggest_title(&self, id: &MeetingId, title: &str) -> Result<bool> {
        self.titled(id, title, false)
    }

    fn titled(&self, id: &MeetingId, title: &str, custom: bool) -> Result<bool> {
        let (id, title) = (id.clone(), title.to_owned());
        let now = self.now_ms();
        self.write(move |c| set_title(c, &id, &title, custom, now))
    }

    /// Marks transcription as final (or not); required before zero-audio purge applies.
    pub fn set_transcript_complete(&self, meeting_id: &MeetingId, complete: bool) -> Result<()> {
        let id = meeting_id.clone();
        let now = self.now_ms();
        self.write(move |c| set_transcript_complete(c, &id, complete, now))
    }
}

impl ReadOnlyStore {
    pub fn get_meeting(&self, id: &MeetingId) -> Result<Option<Meeting>> {
        self.read(|c| get_meeting(c, id))
    }

    pub fn list_meetings_page(&self, limit: u32, offset: u32) -> Result<Vec<Meeting>> {
        self.read(|c| list_meetings(c, limit, offset))
    }

    pub fn list_segments(&self, meeting_id: &MeetingId) -> Result<Vec<TranscriptSegment>> {
        self.read(|c| list_segments(c, meeting_id))
    }

    pub fn get_note(
        &self,
        meeting_id: &MeetingId,
        timestamp_ms: i64,
    ) -> Result<Option<HybridNote>> {
        self.read(|c| get_note(c, meeting_id, timestamp_ms))
    }

    pub fn list_notes(&self, meeting_id: &MeetingId) -> Result<Vec<HybridNote>> {
        self.read(|c| list_notes(c, meeting_id))
    }
}

#[cfg(test)]
mod tests {
    use crate::testutil::{meeting, store};
    use followgrid_domain::{
        AudioSource, HybridNote, MeetingId, MeetingStatus, RetentionPolicy, SummaryFailure,
        TranscriptSegment,
    };

    #[test]
    fn meeting_round_trip_and_update() {
        let (_dir, store, _clock) = store();
        let mut m = meeting("m1", 1_000, RetentionPolicy::Days(7));
        store.upsert_meeting(&m).unwrap();
        assert_eq!(store.get_meeting(&m.id).unwrap(), Some(m.clone()));

        m.stop(5_000).unwrap();
        store.upsert_meeting(&m).unwrap();
        let loaded = store.get_meeting(&m.id).unwrap().unwrap();
        assert_eq!(loaded.status, MeetingStatus::Processing);
        assert_eq!(loaded.ended_at_ms, Some(5_000));

        assert!(
            store
                .get_meeting(&MeetingId::new("zzz").unwrap())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn the_capture_app_and_engine_are_kept_and_a_meeting_without_them_reads_none() {
        let (_dir, store, _clock) = store();
        let mut m = meeting("m1", 1_000, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let fresh = store.get_meeting(&m.id).unwrap().unwrap();
        assert_eq!((fresh.capture_app, fresh.transcript_engine), (None, None));

        m.capture_app = Some("Zoom".to_owned());
        m.transcript_engine = Some("local".to_owned());
        store.upsert_meeting(&m).unwrap();
        let loaded = store.get_meeting(&m.id).unwrap().unwrap();
        assert_eq!(loaded.capture_app.as_deref(), Some("Zoom"));
        assert_eq!(loaded.transcript_engine.as_deref(), Some("local"));
    }

    #[test]
    fn the_summary_failure_is_kept_and_cleared() {
        let (_dir, store, _clock) = store();
        let mut m = meeting("m1", 1_000, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        assert_eq!(
            store.get_meeting(&m.id).unwrap().unwrap().summary_failure,
            None
        );

        m.summary_failure = Some(SummaryFailure::Timeout);
        store.upsert_meeting(&m).unwrap();
        let loaded = store.get_meeting(&m.id).unwrap().unwrap();
        assert_eq!(loaded.summary_failure, Some(SummaryFailure::Timeout));

        m.summary_failure = None;
        store.upsert_meeting(&m).unwrap();
        assert_eq!(
            store.get_meeting(&m.id).unwrap().unwrap().summary_failure,
            None
        );
    }

    #[test]
    fn a_typed_title_outlives_suggestions_and_later_saves() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 1_000, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        assert!(store.suggest_title(&m.id, "Suggested").unwrap());
        assert_eq!(
            store.get_meeting(&m.id).unwrap().unwrap().title,
            "Suggested"
        );

        assert!(store.rename_meeting(&m.id, "Typed").unwrap());
        assert!(!store.suggest_title(&m.id, "Again").unwrap());
        // A save from a copy read before the rename keeps the typed title.
        store.upsert_meeting(&m).unwrap();
        assert_eq!(store.get_meeting(&m.id).unwrap().unwrap().title, "Typed");

        let missing = MeetingId::new("zzz").unwrap();
        assert!(!store.rename_meeting(&missing, "x").unwrap());
    }

    #[test]
    fn a_meeting_left_recording_is_failed_and_one_being_transcribed_is_kept() {
        let (_dir, store, _clock) = store();
        let open = meeting("open", 1_000, RetentionPolicy::Keep);
        store.upsert_meeting(&open).unwrap();
        let mut stuck = meeting("stuck", 2_000, RetentionPolicy::Keep);
        stuck.stop(3_000).unwrap();
        store.upsert_meeting(&stuck).unwrap();
        let mut done = meeting("done", 4_000, RetentionPolicy::Keep);
        done.stop(5_000).unwrap();
        done.status = MeetingStatus::Ready;
        store.upsert_meeting(&done).unwrap();

        let mut preparing = meeting("preparing", 6_000, RetentionPolicy::Keep);
        preparing.stop(7_000).unwrap();
        preparing.status = MeetingStatus::Preparing;
        store.upsert_meeting(&preparing).unwrap();

        assert_eq!(store.fail_open_meetings().unwrap(), 1);
        let loaded = store.get_meeting(&open.id).unwrap().unwrap();
        assert_eq!(loaded.status, MeetingStatus::Failed);
        assert!(loaded.ended_at_ms.is_some());
        let stuck = store.get_meeting(&stuck.id).unwrap().unwrap();
        assert_eq!(stuck.status, MeetingStatus::Processing);
        let pending: Vec<_> = store
            .unfinished_transcriptions()
            .unwrap()
            .into_iter()
            .map(|m| (m.id.to_string(), m.status))
            .collect();
        assert_eq!(
            pending,
            [
                ("stuck".to_owned(), MeetingStatus::Processing),
                ("preparing".to_owned(), MeetingStatus::Preparing)
            ]
        );
        let untouched = store.get_meeting(&done.id).unwrap().unwrap();
        assert_eq!(untouched.status, MeetingStatus::Ready);
    }

    #[test]
    fn list_is_newest_first_and_limited() {
        let (_dir, store, _clock) = store();
        for (id, at) in [("a", 10), ("b", 30), ("c", 20)] {
            store
                .upsert_meeting(&meeting(id, at, RetentionPolicy::Keep))
                .unwrap();
        }
        let ids: Vec<_> = store
            .list_meetings(2)
            .unwrap()
            .into_iter()
            .map(|m| m.id.to_string())
            .collect();
        assert_eq!(ids, ["b", "c"]);
    }

    #[test]
    fn pages_walk_the_list_and_are_bounded() {
        let (_dir, store, _clock) = store();
        for at in 0..5 {
            store
                .upsert_meeting(&meeting(&format!("m{at}"), at, RetentionPolicy::Keep))
                .unwrap();
        }
        let ids = |limit, offset| {
            store
                .list_meetings_page(limit, offset)
                .unwrap()
                .into_iter()
                .map(|m| m.id.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(2, 0), ["m4", "m3"]);
        assert_eq!(ids(2, 2), ["m2", "m1"]);
        assert_eq!(ids(2, 4), ["m0"]);
        assert!(ids(2, 9).is_empty());
        assert_eq!(ids(u32::MAX, 0).len(), 5);

        for at in 5..(i64::from(super::MAX_PAGE_LIMIT) + 20) {
            store
                .upsert_meeting(&meeting(&format!("m{at}"), at, RetentionPolicy::Keep))
                .unwrap();
        }
        assert_eq!(ids(u32::MAX, 0).len(), super::MAX_PAGE_LIMIT as usize);
    }

    #[test]
    fn segments_round_trip_and_fk_is_enforced() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        let seg = |start, text: &str| {
            TranscriptSegment::new(
                m.id.clone(),
                AudioSource::System,
                start,
                start + 5,
                text,
                Some(0.5),
            )
            .unwrap()
        };

        // No parent meeting yet: the foreign key must reject the insert.
        assert!(store.insert_segments(vec![seg(0, "orphan")]).is_err());

        store.upsert_meeting(&m).unwrap();
        assert_eq!(
            store
                .insert_segments(vec![seg(10, "second"), seg(0, "first")])
                .unwrap(),
            2
        );
        let listed = store.list_segments(&m.id).unwrap();
        assert_eq!(listed, vec![seg(0, "first"), seg(10, "second")]);
    }

    #[test]
    fn failed_batch_leaves_nothing_behind() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let ghost = MeetingId::new("ghost").unwrap();
        let good =
            TranscriptSegment::new(m.id.clone(), AudioSource::Mic, 0, 1, "ok", None).unwrap();
        let bad = TranscriptSegment::new(ghost, AudioSource::Mic, 0, 1, "bad", None).unwrap();
        assert!(store.insert_segments(vec![good, bad]).is_err());
        assert!(store.list_segments(&m.id).unwrap().is_empty());
    }

    #[test]
    fn notes_upsert_replaces_content() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let note = |md: &str| HybridNote::new(m.id.clone(), 42, "{\"type\":\"doc\"}", md).unwrap();
        store.upsert_note(&note("v1")).unwrap();
        store.upsert_note(&note("v2")).unwrap();
        assert_eq!(store.get_note(&m.id, 42).unwrap(), Some(note("v2")));
        assert_eq!(store.list_notes(&m.id).unwrap().len(), 1);
        assert!(store.get_note(&m.id, 43).unwrap().is_none());
    }

    #[test]
    fn tagged_note_round_trips_and_untagging_replaces_the_tag() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 1_000, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let plain = HybridNote::new(m.id.clone(), 7, "{}", "Marker").unwrap();
        let marker = plain.clone().with_tag("marker").unwrap();
        store.upsert_note(&marker).unwrap();
        assert_eq!(store.list_notes(&m.id).unwrap(), vec![marker]);
        store.upsert_note(&plain).unwrap();
        assert_eq!(store.get_note(&m.id, 7).unwrap(), Some(plain));
    }

    #[test]
    fn transcript_flag_survives_meeting_upsert() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::ZeroAudio);
        store.upsert_meeting(&m).unwrap();
        let complete = || {
            store
                .read(|c| {
                    Ok(c.query_row(
                        "SELECT transcript_complete FROM meetings WHERE id = ?1",
                        [m.id.as_str()],
                        |r| r.get::<_, bool>(0),
                    )?)
                })
                .unwrap()
        };
        assert!(!complete());
        store.set_transcript_complete(&m.id, true).unwrap();
        store.upsert_meeting(&m).unwrap();
        assert!(complete());
        let ghost = MeetingId::new("ghost").unwrap();
        assert!(store.set_transcript_complete(&ghost, true).is_err());
    }
}
