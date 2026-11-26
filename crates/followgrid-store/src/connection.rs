//! Connection setup shared by the writer and the read-only readers.

use crate::error::{Result, StoreError};
use crate::migrate;
use followgrid_domain::DbOpener;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use std::time::Duration;

const BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);

/// Default opener: plain SQLite, no extra statements.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlainDbOpener;

impl DbOpener for PlainDbOpener {
    fn init_statements(&self, _path: &Path) -> followgrid_domain::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn storage_mode(&self) -> &'static str {
        "standard"
    }
}

/// Runs the opener's statements first: keying pragmas must precede any other access.
fn apply_opener(conn: &Connection, path: &Path, opener: &dyn DbOpener) -> Result<()> {
    for statement in opener.init_statements(path)? {
        conn.execute_batch(&statement)?;
    }
    Ok(())
}

/// Opens (creating if needed) the writable connection, applies pragmas and migrations.
pub fn open_writer(path: &Path, opener: &dyn DbOpener) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    apply_opener(&conn, path, opener)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::InvalidData(format!(
            "WAL journal mode unavailable (got {mode})"
        )));
    }
    // secure_delete overwrites erased content so a deleted meeting does not linger in free pages.
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA secure_delete = ON;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;",
    )?;
    migrate::migrate(&mut conn)?;
    Ok(conn)
}

/// Opens a read-only connection; it can never block or be blocked by the writer.
pub fn open_reader(path: &Path, opener: &dyn DbOpener) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    apply_opener(&conn, path, opener)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    conn.execute_batch("PRAGMA query_only = ON; PRAGMA temp_store = MEMORY;")?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Recording(Mutex<Vec<&'static str>>);

    impl DbOpener for Recording {
        fn init_statements(&self, _path: &Path) -> followgrid_domain::Result<Vec<String>> {
            self.0.lock().unwrap().push("init");
            Ok(vec!["PRAGMA user_version = 0;".to_owned()])
        }
        fn storage_mode(&self) -> &'static str {
            "test"
        }
    }

    #[test]
    fn writer_applies_pragmas_and_opener_hook() {
        let dir = tempfile::tempdir().unwrap();
        let opener = Recording(Mutex::new(Vec::new()));
        let conn = open_writer(&dir.path().join("db.sqlite"), &opener).unwrap();
        assert_eq!(opener.0.lock().unwrap().len(), 1);
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        let sync: i64 = conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sync, 1);
        let secure: i64 = conn
            .query_row("PRAGMA secure_delete", [], |r| r.get(0))
            .unwrap();
        assert_eq!(secure, 1);
    }

    #[test]
    fn reader_rejects_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        drop(open_writer(&path, &PlainDbOpener).unwrap());
        let reader = open_reader(&path, &PlainDbOpener).unwrap();
        assert!(reader.execute("DELETE FROM meetings", []).is_err());
    }
}
