//! Ordered schema migrations driven by `PRAGMA user_version`.

use crate::error::{Result, StoreError};
use rusqlite::{Connection, TransactionBehavior};

/// One schema step; `version` is the `user_version` the database has afterwards.
pub(crate) struct Migration {
    pub version: u32,
    pub sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("migrations/0002_codec_lease.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("migrations/0003_settings.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("migrations/0004_note_tag.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("migrations/0005_summaries.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("migrations/0006_title_search.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("migrations/0007_passages.sql"),
    },
];

/// Highest schema version this build understands.
pub const LATEST_VERSION: u32 = 7;

/// Reads the database's current schema version.
pub fn schema_version(conn: &Connection) -> Result<u32> {
    let raw: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    u32::try_from(raw).map_err(|_| StoreError::InvalidData(format!("bad user_version {raw}")))
}

/// Brings the database to [`LATEST_VERSION`]; idempotent.
///
/// Fails with [`StoreError::SchemaTooNew`] when the database was written by a newer build.
pub fn migrate(conn: &mut Connection) -> Result<u32> {
    apply(conn, MIGRATIONS)
}

pub(crate) fn apply(conn: &mut Connection, migrations: &[Migration]) -> Result<u32> {
    let latest = migrations.last().map_or(0, |m| m.version);
    guard_downgrade(conn, latest)?;
    for migration in migrations {
        // Re-read under the write lock so two processes cannot apply the same step.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if schema_version(&tx)? >= migration.version {
            continue;
        }
        tx.execute_batch(migration.sql)?;
        tx.pragma_update(None, "user_version", migration.version)?;
        tx.commit()?;
    }
    Ok(latest)
}

/// Requires the schema to be exactly [`LATEST_VERSION`] without ever modifying it.
pub(crate) fn require_current(conn: &Connection) -> Result<()> {
    let found = schema_version(conn)?;
    match found.cmp(&LATEST_VERSION) {
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(StoreError::SchemaTooNew {
            found,
            supported: LATEST_VERSION,
        }),
        std::cmp::Ordering::Less => Err(StoreError::SchemaTooOld {
            found,
            expected: LATEST_VERSION,
        }),
    }
}

fn guard_downgrade(conn: &Connection, latest: u32) -> Result<()> {
    let found = schema_version(conn)?;
    if found > latest {
        return Err(StoreError::SchemaTooNew {
            found,
            supported: latest,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLES: [&str; 6] = [
        "meetings",
        "transcript_segments",
        "notes",
        "action_cards",
        "audio_blobs",
        "sync_outbox",
    ];

    #[test]
    fn applies_and_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut conn).unwrap(), LATEST_VERSION);
        assert_eq!(schema_version(&conn).unwrap(), LATEST_VERSION);
        assert_eq!(migrate(&mut conn).unwrap(), LATEST_VERSION);
        for table in TABLES {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
    }

    #[test]
    fn migrations_are_ordered_and_contiguous() {
        for (i, m) in MIGRATIONS.iter().enumerate() {
            assert_eq!(m.version as usize, i + 1);
        }
        assert_eq!(MIGRATIONS.last().map(|m| m.version), Some(LATEST_VERSION));
    }

    #[test]
    fn refuses_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn.pragma_update(None, "user_version", LATEST_VERSION + 1)
            .unwrap();
        let err = migrate(&mut conn).unwrap_err();
        assert!(matches!(
            err,
            StoreError::SchemaTooNew { found, supported }
                if found == LATEST_VERSION + 1 && supported == LATEST_VERSION
        ));
    }

    #[test]
    fn failed_step_rolls_back() {
        let mut conn = Connection::open_in_memory().unwrap();
        let broken = [Migration {
            version: 1,
            sql: "CREATE TABLE t (a); THIS IS NOT SQL;",
        }];
        assert!(apply(&mut conn, &broken).is_err());
        assert_eq!(schema_version(&conn).unwrap(), 0);
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn foreign_keys_cascade_and_reject_orphans() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&mut conn).unwrap();
        let orphan = conn.execute(
            "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
             VALUES ('nope', 'me', 0, 1, 'x')",
            [],
        );
        assert!(orphan.is_err());
        conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'ready', 0, 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
             VALUES ('m1', 'me', 0, 1, 'hello')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM meetings WHERE id = 'm1'", [])
            .unwrap();
        let left: i64 = conn
            .query_row("SELECT count(*) FROM transcript_segments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        // Cascaded deletes must also clear the search index.
        let hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM transcript_fts WHERE transcript_fts MATCH 'hello'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(hits, 0);
    }

    #[test]
    fn upgrading_from_schema_5_indexes_the_titles_already_stored() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..5]).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), 5);
        conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 'Réunion budget', 'ready', 0, 0, 0)",
            [],
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let found: String = conn
            .query_row(
                "SELECT meeting_id FROM meetings_fts WHERE meetings_fts MATCH 'reunion'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(found, "m1");
    }

    #[test]
    fn upgrading_from_schema_6_adds_passages_that_go_with_their_meeting() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        apply(&mut conn, &MIGRATIONS[..6]).unwrap();
        conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'ready', 0, 0, 0)",
            [],
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO passages (meeting_id, start_ms, end_ms, text, model, embedding)
             VALUES ('m1', 0, 1, 'x', 'm', x'00000000')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM meetings WHERE id = 'm1'", [])
            .unwrap();
        let left: i64 = conn
            .query_row("SELECT count(*) FROM passages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn check_constraints_reject_bad_enums() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        let bad = conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'bogus', 0, 0, 0)",
            [],
        );
        assert!(bad.is_err());
        let bad_retention = conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, retention, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'ready', 0, 'days:x', 0, 0)",
            [],
        );
        assert!(bad_retention.is_err());
    }

    #[test]
    fn upgrade_from_v1_keeps_rows_and_defaults_codec_to_opus() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..1]).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), 1);
        conn.execute_batch(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'ready', 0, 0, 0);
             INSERT INTO audio_blobs (meeting_id, sha256, size_bytes, start_ms, end_ms,
                                      created_at_ms, last_accessed_ms)
             VALUES ('m1', replace(hex(zeroblob(32)), '0', 'a'), 1, 0, 1, 0, 0);
             INSERT INTO sync_outbox (kind, entity_id, idempotency_key, target, payload_json,
                                      next_retry_ms, created_at_ms, updated_at_ms)
             VALUES ('entity_sync', 'e', 'k', 't', '{}', 0, 0, 0);",
        )
        .unwrap();
        assert_eq!(migrate(&mut conn).unwrap(), LATEST_VERSION);
        let codec: String = conn
            .query_row("SELECT codec FROM audio_blobs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(codec, "opus");
        let lease: Option<i64> = conn
            .query_row("SELECT claimed_until FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(lease, None);
        let bad = conn.execute("UPDATE audio_blobs SET codec = 'mp3'", []);
        assert!(bad.is_err());
        assert!(
            conn.execute("UPDATE audio_blobs SET codec = NULL", [])
                .is_err()
        );
    }

    #[test]
    fn upgrade_from_v3_leaves_existing_notes_untagged() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..3]).unwrap();
        conn.execute_batch(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
             VALUES ('m1', 't', 'ready', 0, 0, 0);
             INSERT INTO notes (meeting_id, timestamp_ms, doc_json, content_md, updated_at_ms)
             VALUES ('m1', 0, '{}', 'old', 0);",
        )
        .unwrap();
        assert_eq!(migrate(&mut conn).unwrap(), LATEST_VERSION);
        let tag: Option<String> = conn
            .query_row("SELECT tag FROM notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(tag, None);
    }

    #[test]
    fn outbox_kind_is_frozen() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        let insert = |kind: &str| {
            conn.execute(
                "INSERT INTO sync_outbox (kind, entity_id, idempotency_key, target, payload_json,
                                          next_retry_ms, created_at_ms, updated_at_ms)
                 VALUES (?1, 'e', ?1, 't', '{}', 0, 0, 0)",
                [kind],
            )
        };
        assert!(insert("action_dispatch").is_ok());
        assert!(insert("entity_sync").is_ok());
        assert!(insert("sync").is_err());
    }
}
