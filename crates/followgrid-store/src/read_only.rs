//! Read-only view of an existing database, for processes that must not own the writer
//! (a viewer or a CLI running next to the daemon).
//!
//! A separate type instead of a mode flag: it holds no writer, so write methods do not
//! exist on it and calling one is a compile error. Underneath, every connection is opened
//! `SQLITE_OPEN_READ_ONLY` with `query_only`, so it cannot create, migrate or modify files.

use crate::actor::ReaderPool;
use crate::connection::{self, PlainDbOpener};
use crate::error::Result;
use crate::migrate;
use followgrid_domain::DbOpener;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Cheap-to-clone, thread-safe read-only handle. Read methods live next to their
/// read-write twins on [`StoreHandle`](crate::StoreHandle) in `repo/`.
#[derive(Clone)]
pub struct ReadOnlyStore {
    readers: Arc<ReaderPool>,
}

impl ReadOnlyStore {
    /// Opens the database at `path` with plain SQLite.
    pub fn open_default(path: impl AsRef<Path>) -> Result<Self> {
        Self::open(path, Arc::new(PlainDbOpener))
    }

    /// Opens an existing database without creating files or running migrations.
    ///
    /// Fails if the file is missing or its schema version is not exactly the one this
    /// build expects ([`StoreError::SchemaTooNew`](crate::StoreError::SchemaTooNew) /
    /// [`StoreError::SchemaTooOld`](crate::StoreError::SchemaTooOld)).
    pub fn open(path: impl AsRef<Path>, opener: Arc<dyn DbOpener>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        // Explicit so a missing file is an I/O error, not an opaque SQLite one.
        std::fs::metadata(&path)?;
        let conn = connection::open_reader(&path, opener.as_ref())?;
        migrate::require_current(&conn)?;
        Ok(Self {
            readers: Arc::new(ReaderPool {
                path,
                opener,
                idle: Mutex::new(vec![conn]),
            }),
        })
    }

    pub(crate) fn read<T>(&self, f: impl FnOnce(&rusqlite::Connection) -> Result<T>) -> Result<T> {
        self.readers.with(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoreError;
    use crate::testutil::{meeting, store};
    use followgrid_domain::RetentionPolicy;

    #[test]
    fn reads_while_a_writer_is_active_and_sees_new_writes() {
        let (dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();

        let ro = ReadOnlyStore::open_default(dir.path().join("followgrid.db")).unwrap();
        assert_eq!(ro.get_meeting(&m.id).unwrap().unwrap().id, m.id);

        store
            .upsert_meeting(&meeting("m2", 1, RetentionPolicy::Keep))
            .unwrap();
        assert_eq!(ro.list_meetings_page(10, 0).unwrap().len(), 2);
        assert!(ro.search("anything", 5).unwrap().is_empty());
    }

    #[test]
    fn connections_reject_writes() {
        let (dir, _store, _clock) = store();
        let ro = ReadOnlyStore::open_default(dir.path().join("followgrid.db")).unwrap();
        let err = ro
            .read(|c| Ok(c.execute("DELETE FROM meetings", [])?))
            .unwrap_err();
        assert!(matches!(err, StoreError::Sqlite(_)));
    }

    #[test]
    fn missing_file_fails_and_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope.db");
        assert!(matches!(
            ReadOnlyStore::open_default(&path),
            Err(StoreError::Io(_))
        ));
        assert!(!path.exists());
    }

    #[test]
    fn wrong_schema_version_is_refused_without_migrating() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.db");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", migrate::LATEST_VERSION - 1)
            .unwrap();
        assert!(matches!(
            ReadOnlyStore::open_default(&path),
            Err(StoreError::SchemaTooOld { .. })
        ));
        conn.pragma_update(None, "user_version", migrate::LATEST_VERSION + 1)
            .unwrap();
        assert!(matches!(
            ReadOnlyStore::open_default(&path),
            Err(StoreError::SchemaTooNew { .. })
        ));
        assert_eq!(
            migrate::schema_version(&conn).unwrap(),
            migrate::LATEST_VERSION + 1
        );
    }
}
