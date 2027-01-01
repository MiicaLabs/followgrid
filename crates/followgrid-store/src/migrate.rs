//! Ordered schema migrations driven by `PRAGMA user_version`.

use crate::error::{Result, StoreError};
use rusqlite::{Connection, TransactionBehavior};

/// One schema step; `version` is the `user_version` the database has afterwards.
pub(crate) struct Migration {
    pub version: u32,
    pub sql: &'static str,
    /// A table rebuild: applied with foreign keys off (the pragma does nothing inside a
    /// transaction, and a `DROP TABLE` with them on cascades into the child tables), then
    /// checked with `foreign_key_check` before it commits.
    pub rebuilds_table: bool,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("migrations/0001_init.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 2,
        sql: include_str!("migrations/0002_codec_lease.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 3,
        sql: include_str!("migrations/0003_settings.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 4,
        sql: include_str!("migrations/0004_note_tag.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 5,
        sql: include_str!("migrations/0005_summaries.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 6,
        sql: include_str!("migrations/0006_title_search.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 7,
        sql: include_str!("migrations/0007_passages.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 8,
        sql: include_str!("migrations/0008_preparing_status.sql"),
        rebuilds_table: true,
    },
    Migration {
        version: 9,
        sql: include_str!("migrations/0009_transcription_resume.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 10,
        sql: include_str!("migrations/0010_meeting_states.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 11,
        sql: include_str!("migrations/0011_voices_mixed.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 12,
        sql: include_str!("migrations/0012_title_custom.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 13,
        sql: include_str!("migrations/0013_capture_app.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 14,
        sql: include_str!("migrations/0014_transcript_engine.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 15,
        sql: include_str!("migrations/0015_summary_failure.sql"),
        rebuilds_table: false,
    },
    Migration {
        version: 16,
        sql: include_str!("migrations/0016_transcription_provider.sql"),
        rebuilds_table: false,
    },
];

/// Highest schema version this build understands.
pub const LATEST_VERSION: u32 = 16;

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
        if schema_version(conn)? >= migration.version {
            continue;
        }
        if !migration.rebuilds_table {
            apply_one(conn, migration)?;
            continue;
        }
        let were_on: bool = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        conn.pragma_update(None, "foreign_keys", false)?;
        let applied = apply_one(conn, migration);
        // Restored whatever happened, before the error is reported.
        let restored = conn.pragma_update(None, "foreign_keys", were_on);
        applied?;
        restored?;
    }
    Ok(latest)
}

fn apply_one(conn: &mut Connection, migration: &Migration) -> Result<()> {
    // Re-read under the write lock so two processes cannot apply the same step.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if schema_version(&tx)? >= migration.version {
        return Ok(());
    }
    tx.execute_batch(migration.sql)?;
    if migration.rebuilds_table {
        let broken: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })?;
        if broken > 0 {
            return Err(StoreError::InvalidData(format!(
                "migration {} left {broken} rows breaking a foreign key",
                migration.version
            )));
        }
    }
    tx.pragma_update(None, "user_version", migration.version)?;
    tx.commit()?;
    Ok(())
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
            rebuilds_table: false,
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
    fn upgrading_from_schema_9_infers_each_meeting_s_transcript_and_summary_state() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..9]).unwrap();
        for (id, status) in [
            ("summarized", "ready"),
            ("transcribed", "ready"),
            ("silent", "ready"),
            ("crashed", "failed"),
            ("waiting", "preparing"),
        ] {
            conn.execute(
                "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
                 VALUES (?1, 't', ?2, 0, 0, 0)",
                [id, status],
            )
            .unwrap();
        }
        for id in ["summarized", "transcribed"] {
            conn.execute(
                "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
                 VALUES (?1, 'me', 0, 1, 'bonjour')",
                [id],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO meeting_summaries (meeting_id, version, created_at_ms, model, content_json)
             VALUES ('summarized', 1, 0, 'm', '{}')",
            [],
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let states = |id: &str| -> (String, String) {
            conn.query_row(
                "SELECT transcript_state, summary_state FROM meetings WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
        };
        for (id, transcript, summary) in [
            ("summarized", "done", "done"),
            ("transcribed", "done", "unavailable"),
            ("silent", "unavailable", "empty"),
            ("crashed", "failed", "empty"),
            ("waiting", "pending", "pending"),
        ] {
            assert_eq!(
                states(id),
                (transcript.to_owned(), summary.to_owned()),
                "{id}"
            );
        }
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
    fn upgrading_from_schema_15_keeps_a_speech_model_on_the_endpoint_it_used() {
        let upgraded = |rows: &[(&str, &str)]| {
            let mut conn = Connection::open_in_memory().unwrap();
            apply(&mut conn, &MIGRATIONS[..15]).unwrap();
            for (key, value) in rows {
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                    [key, value],
                )
                .unwrap();
            }
            migrate(&mut conn).unwrap();
            let read = |key: &str| {
                use rusqlite::OptionalExtension;
                conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                    r.get::<_, String>(0)
                })
                .optional()
                .unwrap()
            };
            (
                read("byok_stt_base_url"),
                read("byok_key_inherit"),
                read("speech_engine"),
            )
        };
        let url = ("byok_base_url", "https://api.example.com/v1");
        assert_eq!(
            upgraded(&[
                url,
                ("byok_stt_model", "whisper-1"),
                ("speech_engine", "local")
            ]),
            (
                Some(url.1.to_owned()),
                Some("1".to_owned()),
                Some("local".to_owned())
            )
        );
        // No speech model, no transcription endpoint: nobody is given a provider they did not pick.
        assert_eq!(upgraded(&[url]), (None, Some("1".to_owned()), None));
        assert_eq!(upgraded(&[]), (None, None, None));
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

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    /// A version-7 database with two meetings and a row in every table that references them.
    fn populated_version_7() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        apply(&mut conn, &MIGRATIONS[..7]).unwrap();
        for (id, title) in [("m1", "Réunion budget"), ("m2", "Point équipe")] {
            conn.execute(
                "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, 'ready', 0, 0, 0)",
                [id, title],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
                 VALUES (?1, 'me', 0, 1, 'bonjour a tous')",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO notes (meeting_id, timestamp_ms, doc_json, content_md, updated_at_ms)
                 VALUES (?1, 0, '{}', 'note', 0)",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO action_cards (id, meeting_id, kind, state, title, payload_json, origin,
                                           created_at_ms, updated_at_ms)
                 VALUES ('c-' || ?1, ?1, 'webhook', 'draft', 't', '{}', 'ai', 0, 0)",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO audio_blobs (meeting_id, sha256, size_bytes, start_ms, end_ms,
                                          created_at_ms, last_accessed_ms)
                 VALUES (?1, ?2, 1, 0, 1, 0, 0)",
                [id, &"a".repeat(64)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO meeting_summaries (meeting_id, version, created_at_ms, model, content_json)
                 VALUES (?1, 1, 0, 'm', '{}')",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO passages (meeting_id, start_ms, end_ms, text, model, embedding)
                 VALUES (?1, 0, 1, 'x', 'm', x'00000000')",
                [id],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn upgrading_from_schema_7_keeps_every_row_and_adds_the_preparing_status() {
        let mut conn = populated_version_7();
        migrate(&mut conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), LATEST_VERSION);

        for table in [
            "meetings",
            "transcript_segments",
            "notes",
            "action_cards",
            "audio_blobs",
            "meeting_summaries",
            "passages",
        ] {
            assert_eq!(count(&conn, table), 2, "rows of {table}");
        }
        let broken: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(broken, 0);
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
        let foreign_keys: bool = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert!(foreign_keys, "foreign keys are on again");

        // The new status is accepted, an unknown one still is not.
        conn.execute(
            "UPDATE meetings SET status = 'preparing' WHERE id = 'm1'",
            [],
        )
        .unwrap();
        assert!(
            conn.execute("UPDATE meetings SET status = 'nope' WHERE id = 'm1'", [])
                .is_err()
        );

        // Title search still finds, follows a rename and forgets a deleted meeting.
        let find = |conn: &Connection, word: &str| -> i64 {
            conn.query_row(
                "SELECT count(*) FROM meetings_fts WHERE meetings_fts MATCH ?1",
                [word],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(find(&conn, "budget"), 1);
        conn.execute("UPDATE meetings SET title = 'Revue' WHERE id = 'm1'", [])
            .unwrap();
        assert_eq!((find(&conn, "budget"), find(&conn, "revue")), (0, 1));
        conn.execute("DELETE FROM meetings WHERE id = 'm1'", [])
            .unwrap();
        assert_eq!(find(&conn, "revue"), 0);
        // The cascade still reaches every child table.
        for table in [
            "transcript_segments",
            "notes",
            "action_cards",
            "audio_blobs",
            "passages",
        ] {
            assert_eq!(count(&conn, table), 1, "rows of {table} after the delete");
        }
        conn.execute(
            "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
                      VALUES ('m3', 'neuf', 'preparing', 0, 0, 0)",
            [],
        )
        .unwrap();
        assert_eq!(find(&conn, "neuf"), 1);

        // A second run changes nothing.
        assert_eq!(migrate(&mut conn).unwrap(), LATEST_VERSION);
        assert_eq!(count(&conn, "meetings"), 2);
    }

    #[test]
    fn a_rebuild_that_breaks_a_foreign_key_rolls_back_and_restores_the_pragma() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let broken = [Migration {
            version: 1,
            sql: "CREATE TABLE p (id INTEGER PRIMARY KEY);
                  CREATE TABLE c (p_id INTEGER REFERENCES p (id));
                  INSERT INTO c VALUES (42);",
            rebuilds_table: true,
        }];
        assert!(apply(&mut conn, &broken).is_err());
        assert_eq!(schema_version(&conn).unwrap(), 0);
        let foreign_keys: bool = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert!(foreign_keys);
    }
}
