//! Versioned post-call summaries; the body is stored as the JSON the caller validated.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use crate::read_only::ReadOnlyStore;
use followgrid_domain::MeetingId;
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSummary {
    pub version: u32,
    pub created_at_ms: i64,
    pub model: String,
    /// The transcript was trimmed to fit the request.
    pub truncated: bool,
    pub content_json: String,
}

fn insert(
    conn: &Connection,
    id: &MeetingId,
    model: &str,
    truncated: bool,
    content_json: &str,
    now_ms: i64,
) -> Result<u32> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
        [id.as_str()],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(StoreError::NotFound {
            entity: "meeting",
            id: id.to_string(),
        });
    }
    let version: u32 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM meeting_summaries WHERE meeting_id = ?1",
        [id.as_str()],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO meeting_summaries (meeting_id, version, created_at_ms, model, truncated, content_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id.as_str(), version, now_ms, model, truncated, content_json],
    )?;
    Ok(version)
}

fn latest(conn: &Connection, id: &MeetingId) -> Result<Option<StoredSummary>> {
    Ok(conn
        .query_row(
            "SELECT version, created_at_ms, model, truncated, content_json
             FROM meeting_summaries WHERE meeting_id = ?1 ORDER BY version DESC LIMIT 1",
            [id.as_str()],
            |r| {
                Ok(StoredSummary {
                    version: r.get(0)?,
                    created_at_ms: r.get(1)?,
                    model: r.get(2)?,
                    truncated: r.get(3)?,
                    content_json: r.get(4)?,
                })
            },
        )
        .optional()?)
}

impl StoreHandle {
    /// Stores a new version after the existing ones and returns its number; fails with
    /// `NotFound` when the meeting does not exist.
    pub fn insert_summary(
        &self,
        meeting_id: &MeetingId,
        model: &str,
        truncated: bool,
        content_json: &str,
    ) -> Result<u32> {
        let (id, model, content) = (
            meeting_id.clone(),
            model.to_owned(),
            content_json.to_owned(),
        );
        let now = self.now_ms();
        self.write(move |c| insert(c, &id, &model, truncated, &content, now))
    }

    /// The highest version of the meeting's summary, if any.
    pub fn latest_summary(&self, meeting_id: &MeetingId) -> Result<Option<StoredSummary>> {
        self.read(|c| latest(c, meeting_id))
    }
}

impl ReadOnlyStore {
    /// The highest version of the meeting's summary, if any.
    pub fn latest_summary(&self, meeting_id: &MeetingId) -> Result<Option<StoredSummary>> {
        self.read(|c| latest(c, meeting_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::RetentionPolicy;

    fn id(raw: &str) -> MeetingId {
        MeetingId::new(raw).unwrap()
    }

    #[test]
    fn versions_count_up_and_the_latest_wins() {
        let (_dir, store, clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        assert_eq!(store.latest_summary(&id("m1")).unwrap(), None);

        assert_eq!(
            store
                .insert_summary(&id("m1"), "model-a", false, "{\"v\":1}")
                .unwrap(),
            1
        );
        clock.set(2_000_000);
        assert_eq!(
            store
                .insert_summary(&id("m1"), "model-b", true, "{\"v\":2}")
                .unwrap(),
            2
        );

        let latest = store.latest_summary(&id("m1")).unwrap().unwrap();
        assert_eq!(
            latest,
            StoredSummary {
                version: 2,
                created_at_ms: 2_000_000,
                model: "model-b".into(),
                truncated: true,
                content_json: "{\"v\":2}".into(),
            }
        );
    }

    #[test]
    fn a_read_only_store_reads_the_latest_summary() {
        let (dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        store
            .insert_summary(&id("m1"), "model-a", false, "{\"v\":1}")
            .unwrap();
        let ro = ReadOnlyStore::open_default(dir.path().join("followgrid.db")).unwrap();
        assert_eq!(
            ro.latest_summary(&id("m1")).unwrap(),
            store.latest_summary(&id("m1")).unwrap()
        );
        assert_eq!(ro.latest_summary(&id("nope")).unwrap(), None);
    }

    #[test]
    fn an_unknown_meeting_has_none_and_takes_none() {
        let (_dir, store, _clock) = store();
        assert_eq!(store.latest_summary(&id("nope")).unwrap(), None);
        let err = store
            .insert_summary(&id("nope"), "m", false, "{}")
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { .. }), "{err:?}");
    }

    #[test]
    fn erasing_a_meeting_removes_only_its_summaries() {
        let (_dir, store, _clock) = store();
        for m in ["gone", "stay"] {
            store
                .upsert_meeting(&meeting(m, 0, RetentionPolicy::Keep))
                .unwrap();
            store.insert_summary(&id(m), "model", false, "{}").unwrap();
        }
        store.delete_meeting_rows(&id("gone")).unwrap();
        assert_eq!(store.latest_summary(&id("gone")).unwrap(), None);
        assert!(store.latest_summary(&id("stay")).unwrap().is_some());
    }
}
