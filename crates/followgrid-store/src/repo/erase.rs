//! Erasure of a meeting: one transaction removes it and everything derived from it.
//!
//! Files in the blob store are removed by the caller after the commit (see
//! [`Gc::delete_meeting`](crate::Gc::delete_meeting)), since a file cannot be rolled back.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use crate::repo::audio::{Orphan, release_meeting};
use followgrid_domain::MeetingId;
use rusqlite::{Connection, params};

/// What an erasure removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ErasureReport {
    pub segments: usize,
    pub notes: usize,
    pub action_cards: usize,
    /// References to audio blobs (the meeting's rows, not the files).
    pub audio_refs: usize,
    pub outbox_entries: usize,
    /// Embedding rows, when the optional vector table exists.
    pub vectors: usize,
    /// Files deleted from the blob store because nothing references them anymore.
    pub blobs_removed: usize,
    pub bytes_freed: u64,
}

pub(crate) struct Erased {
    pub report: ErasureReport,
    /// Blobs no remaining meeting references; their files can be deleted.
    pub orphans: Vec<Orphan>,
}

fn count(conn: &Connection, sql: &str, id: &MeetingId) -> Result<usize> {
    let n: i64 = conn.query_row(sql, [id.as_str()], |r| r.get(0))?;
    usize::try_from(n).map_err(|_| StoreError::InvalidData(format!("bad row count {n}")))
}

/// Chunk ids of the vector table start with `<meeting id>:`.
fn delete_vectors(conn: &Connection, id: &MeetingId) -> Result<usize> {
    let present: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'search_vec')",
        [],
        |r| r.get(0),
    )?;
    if !present {
        return Ok(0);
    }
    let chunks = conn
        .prepare(
            "SELECT chunk_id FROM search_vec
             WHERE substr(chunk_id, 1, length(?1) + 1) = ?1 || ':'",
        )?
        .query_map([id.as_str()], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for chunk in &chunks {
        conn.execute("DELETE FROM search_vec WHERE chunk_id = ?1", [chunk])?;
    }
    Ok(chunks.len())
}

fn erase(conn: &Connection, id: &MeetingId) -> Result<Erased> {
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
    // Outbox first: its link to the cards disappears with them. Entries are matched by
    // entity (the meeting or one of its cards) and by a payload that carries the meeting
    // id as a whole JSON string. Every state goes, since delivered payloads hold the data too.
    let outbox_entries = conn.execute(
        "DELETE FROM sync_outbox
         WHERE entity_id = ?1
            OR entity_id IN (SELECT id FROM action_cards WHERE meeting_id = ?1)
            OR instr(payload_json, '\"' || ?1 || '\"') > 0",
        [id.as_str()],
    )?;
    let vectors = delete_vectors(conn, id)?;
    let audio_refs = count(
        conn,
        "SELECT count(*) FROM audio_blobs WHERE meeting_id = ?1",
        id,
    )?;
    let orphans = release_meeting(conn, id, false)?;
    // The full-text indexes follow through their delete triggers.
    let segments = conn.execute(
        "DELETE FROM transcript_segments WHERE meeting_id = ?1",
        params![id.as_str()],
    )?;
    let notes = conn.execute("DELETE FROM notes WHERE meeting_id = ?1", [id.as_str()])?;
    let action_cards = conn.execute(
        "DELETE FROM action_cards WHERE meeting_id = ?1",
        [id.as_str()],
    )?;
    conn.execute("DELETE FROM meetings WHERE id = ?1", [id.as_str()])?;
    let report = ErasureReport {
        segments,
        notes,
        action_cards,
        audio_refs,
        outbox_entries,
        vectors,
        ..ErasureReport::default()
    };
    Ok(Erased { report, orphans })
}

impl StoreHandle {
    /// Deletes the meeting and all its dependents in one transaction; fails with
    /// `NotFound` when the meeting does not exist.
    pub(crate) fn delete_meeting_rows(&self, id: &MeetingId) -> Result<Erased> {
        let id = id.clone();
        self.write(move |c| erase(c, &id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{audio_blob, meeting, store};
    use crate::{NewOutboxEntry, OutboxKind, OutboxState};
    use followgrid_domain::{
        ActionCard, ActionCardId, ActionKind, ActionOrigin, ApprovalSource, AudioSource,
        HybridNote, RetentionPolicy, TranscriptSegment,
    };

    fn rows(store: &StoreHandle, table: &str) -> i64 {
        store
            .read(|c| Ok(c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?))
            .unwrap()
    }

    fn populate(store: &StoreHandle, id: &str, word: &str) {
        let m = meeting(id, 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let seg = |start, text: String| {
            TranscriptSegment::new(m.id.clone(), AudioSource::Mic, start, start + 1, text, None)
                .unwrap()
        };
        store
            .insert_segments(vec![
                seg(0, format!("{word} one")),
                seg(5, format!("{word} two")),
            ])
            .unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 3, "{}", format!("{word} note")).unwrap())
            .unwrap();
        let card = ActionCard::new_draft(
            ActionCardId::new(format!("card-{id}")).unwrap(),
            m.id.clone(),
            ActionKind::Webhook,
            ActionOrigin::Ai,
            "Send",
            "{}",
        );
        store.insert_action_card(&card).unwrap();
        store
            .update_action_state(&card.id, crate::ActionTransition::SubmitForReview)
            .unwrap();
        store
            .approve_action_card(&card.id, ApprovalSource::DesktopUi, |c| {
                Ok(NewOutboxEntry {
                    kind: OutboxKind::ActionDispatch,
                    entity_id: c.id.to_string(),
                    idempotency_key: format!("action:{}:v{}", c.id, c.version),
                    target: "webhook".into(),
                    payload_json: "{}".into(),
                    max_attempts: 5,
                })
            })
            .unwrap();
        store
            .enqueue_outbox(NewOutboxEntry {
                kind: OutboxKind::EntitySync,
                entity_id: format!("sync-{id}"),
                idempotency_key: format!("sync:{id}"),
                target: "mirror".into(),
                payload_json: format!("{{\"meeting_id\":\"{id}\"}}"),
                max_attempts: 5,
            })
            .unwrap();
    }

    #[test]
    fn removes_the_meeting_and_every_dependent() {
        let (_dir, store, _clock) = store();
        populate(&store, "gone", "secret");
        populate(&store, "stay", "public");
        store
            .register_audio_blob(&audio_blob("gone", 'a', 10, 1))
            .unwrap();
        store
            .register_audio_blob(&audio_blob("gone", 'b', 20, 1))
            .unwrap();
        store
            .register_audio_blob(&audio_blob("stay", 'b', 20, 1))
            .unwrap();
        assert_eq!(store.search("secret", 10).unwrap().len(), 3);

        let id = MeetingId::new("gone").unwrap();
        let erased = store.delete_meeting_rows(&id).unwrap();
        assert_eq!(
            erased.report,
            ErasureReport {
                segments: 2,
                notes: 1,
                action_cards: 1,
                audio_refs: 2,
                outbox_entries: 2,
                ..ErasureReport::default()
            }
        );
        // 'b' is still used by the other meeting, only 'a' is orphaned.
        let orphans: Vec<_> = erased.orphans.iter().map(|o| o.sha256.clone()).collect();
        assert_eq!(orphans, ["a".repeat(64)]);

        assert!(store.get_meeting(&id).unwrap().is_none());
        assert!(store.search("secret", 10).unwrap().is_empty());
        for (table, left) in [
            ("meetings", 1),
            ("transcript_segments", 2),
            ("notes", 1),
            ("action_cards", 1),
            ("audio_blobs", 1),
            ("sync_outbox", 2),
        ] {
            assert_eq!(rows(&store, table), left, "{table}");
        }
        assert_eq!(store.search("public", 10).unwrap().len(), 3);
        let left = store.list_outbox(OutboxState::Pending, 10).unwrap();
        assert!(left.iter().all(|e| e.entity_id.ends_with("stay")));
    }

    #[test]
    fn unknown_meeting_is_not_found_and_nothing_changes() {
        let (_dir, store, _clock) = store();
        populate(&store, "stay", "public");
        let ghost = MeetingId::new("ghost").unwrap();
        assert!(matches!(
            store.delete_meeting_rows(&ghost),
            Err(StoreError::NotFound { .. })
        ));
        assert_eq!(rows(&store, "meetings"), 1);
        assert_eq!(rows(&store, "sync_outbox"), 2);
    }

    #[test]
    fn id_that_prefixes_another_does_not_touch_its_outbox() {
        let (_dir, store, _clock) = store();
        populate(&store, "m1", "one");
        populate(&store, "m10", "ten");
        store
            .delete_meeting_rows(&MeetingId::new("m1").unwrap())
            .unwrap();
        let left = store.list_outbox(OutboxState::Pending, 10).unwrap();
        assert_eq!(left.len(), 2);
        assert!(left.iter().all(|e| e.entity_id.ends_with("m10")));
    }

    #[test]
    fn vector_rows_of_the_meeting_are_removed() {
        let (_dir, store, _clock) = store();
        populate(&store, "gone", "secret");
        populate(&store, "stay", "public");
        // Stands in for the extension-backed table: only the chunk id column matters here.
        store
            .write(|c| {
                c.execute_batch(
                    "CREATE TABLE search_vec (chunk_id TEXT PRIMARY KEY, embedding BLOB);
                     INSERT INTO search_vec (chunk_id) VALUES ('gone:0'), ('gone:1'), ('stay:0'), ('gone2:0');",
                )?;
                Ok(())
            })
            .unwrap();
        let erased = store
            .delete_meeting_rows(&MeetingId::new("gone").unwrap())
            .unwrap();
        assert_eq!(erased.report.vectors, 2);
        assert_eq!(rows(&store, "search_vec"), 2);
    }
}
