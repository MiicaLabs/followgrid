//! Single-writer actor: one OS thread owns the write connection and executes
//! jobs sent over a channel, while readers use separate read-only connections.

use crate::connection::{self, PlainDbOpener};
use crate::error::{Result, StoreError};
use crate::private;
use crate::vec;
use followgrid_domain::{Clock, DbOpener, SystemClock};
use rusqlite::{Connection, TransactionBehavior};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

/// Bounded queue: producers block instead of growing memory when the writer lags.
const QUEUE_CAPACITY: usize = 1024;
const MAX_IDLE_READERS: usize = 4;

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

enum Msg {
    Job(Job),
    Shutdown(mpsc::Sender<Result<()>>),
}

/// Injected collaborators of the store.
#[derive(Clone)]
pub struct StoreOptions {
    pub opener: Arc<dyn DbOpener>,
    pub clock: Arc<dyn Clock>,
}

impl Default for StoreOptions {
    fn default() -> Self {
        Self {
            opener: Arc::new(PlainDbOpener),
            clock: Arc::new(SystemClock),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panicking job cannot leave these collections in a broken state.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) struct ReaderPool {
    pub(crate) path: PathBuf,
    pub(crate) opener: Arc<dyn DbOpener>,
    pub(crate) idle: Mutex<Vec<Connection>>,
}

impl ReaderPool {
    pub(crate) fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let pooled = lock(&self.idle).pop();
        let conn = match pooled {
            Some(conn) => conn,
            None => connection::open_reader(&self.path, self.opener.as_ref())?,
        };
        let out = f(&conn);
        let mut idle = lock(&self.idle);
        if idle.len() < MAX_IDLE_READERS {
            idle.push(conn);
        }
        out
    }

    fn clear(&self) {
        lock(&self.idle).clear();
    }
}

struct Shared {
    join: Mutex<Option<JoinHandle<()>>>,
    readers: ReaderPool,
    clock: Arc<dyn Clock>,
    closed: AtomicBool,
    vector_search: bool,
}

impl Drop for Shared {
    fn drop(&mut self) {
        // Every sender is gone by now, so the actor exits on its own; wait for its
        // final checkpoint so the WAL is flushed before the handle disappears.
        if let Some(join) = lock(&self.join).take() {
            let _ = join.join();
        }
    }
}

/// Cheap-to-clone, thread-safe entry point to the database.
///
/// Writes are serialized on the actor thread (each job is one transaction);
/// reads run on the caller's thread over read-only connections.
#[derive(Clone)]
pub struct StoreHandle {
    // Declared before `shared`: the sender must drop first so the last drop can join the actor.
    tx: SyncSender<Msg>,
    shared: Arc<Shared>,
}

impl StoreHandle {
    /// Opens the database at `path` with default collaborators (plain SQLite, system clock).
    pub fn open_default(path: impl AsRef<Path>) -> Result<Self> {
        Self::open(path, StoreOptions::default())
    }

    /// Opens or creates the database, migrates it and starts the writer thread.
    pub fn open(path: impl AsRef<Path>, options: StoreOptions) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            private::create_private_dir_all(parent)?;
        }
        private::ensure_private_file(&path)?;
        // Open and migrate on the caller's thread so failures are reported synchronously.
        let conn = connection::open_writer(&path, options.opener.as_ref())?;
        let vector_search = vec::try_enable(&conn);

        let (tx, rx) = mpsc::sync_channel(QUEUE_CAPACITY);
        let join = thread::Builder::new()
            .name("followgrid-store-writer".to_owned())
            .spawn(move || run_actor(conn, &rx))?;

        let shared = Shared {
            join: Mutex::new(Some(join)),
            readers: ReaderPool {
                path,
                opener: options.opener,
                idle: Mutex::new(Vec::new()),
            },
            clock: options.clock,
            closed: AtomicBool::new(false),
            vector_search,
        };
        Ok(Self {
            tx,
            shared: Arc::new(shared),
        })
    }

    /// Runs `f` inside one `BEGIN IMMEDIATE` transaction on the writer thread.
    ///
    /// A panic in `f` is reported as [`StoreError::WriterPanicked`], its transaction is
    /// rolled back and the writer keeps serving later jobs.
    pub(crate) fn write<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        let (reply_tx, reply_rx) = mpsc::channel();
        let job: Job = Box::new(move |conn| {
            let outcome = catch_unwind(AssertUnwindSafe(|| in_transaction(conn, f)));
            let result = outcome.unwrap_or_else(|payload| {
                // Unwinding drops the transaction guard, which rolls back; this only
                // guarantees no write lock outlives a job that bypassed the guard.
                if !conn.is_autocommit() {
                    let _ = conn.execute_batch("ROLLBACK");
                }
                Err(StoreError::WriterPanicked(panic_message(payload.as_ref())))
            });
            let _ = reply_tx.send(result);
        });
        self.tx
            .send(Msg::Job(job))
            .map_err(|_| StoreError::Closed)?;
        reply_rx.recv().map_err(|_| StoreError::Closed)?
    }

    /// Runs `f` on a pooled read-only connection, never touching the writer queue.
    pub(crate) fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        if self.shared.closed.load(Ordering::SeqCst) {
            return Err(StoreError::Closed);
        }
        self.shared.readers.with(f)
    }

    pub(crate) fn now_ms(&self) -> i64 {
        self.shared.clock.now_ms()
    }

    /// `true` when the optional vector index extension was detected at open time.
    #[must_use]
    pub fn vector_search_available(&self) -> bool {
        self.shared.vector_search
    }

    /// Flushes the WAL into the main file and truncates it, as shutdown does. Run after an
    /// erasure so deleted data does not linger in the WAL.
    pub fn checkpoint(&self) -> Result<()> {
        if self.shared.closed.load(Ordering::SeqCst) {
            return Err(StoreError::Closed);
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        let job: Job = Box::new(move |conn| {
            let _ = reply_tx.send(checkpoint(conn));
        });
        self.tx
            .send(Msg::Job(job))
            .map_err(|_| StoreError::Closed)?;
        reply_rx.recv().map_err(|_| StoreError::Closed)?
    }

    /// Drains queued writes, checkpoints the WAL (`TRUNCATE`) and joins the writer thread.
    ///
    /// Later calls on any clone return [`StoreError::Closed`]; calling it twice is a no-op.
    pub fn shutdown(&self) -> Result<()> {
        if self.shared.closed.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(Msg::Shutdown(reply_tx))
            .map_err(|_| StoreError::Closed)?;
        let outcome = reply_rx.recv().map_err(|_| StoreError::Closed)?;
        self.shared.readers.clear();
        if let Some(join) = lock(&self.shared.join).take() {
            let _ = join.join();
        }
        outcome
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_owned())
}

fn in_transaction<T>(conn: &mut Connection, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let value = f(&tx)?;
    tx.commit()?;
    Ok(value)
}

/// Truncates the WAL. `busy` in the pragma's result means a reader blocked it, so retry once and
/// then report it: the WAL still holds data that may have just been erased.
fn checkpoint(conn: &Connection) -> Result<()> {
    for _ in 0..2 {
        let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
        if busy == 0 {
            return Ok(());
        }
    }
    Err(StoreError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
        Some("wal checkpoint blocked by a reader".to_owned()),
    )))
}

fn run_actor(mut conn: Connection, rx: &Receiver<Msg>) {
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Job(job) => job(&mut conn),
            Msg::Shutdown(reply) => {
                let _ = reply.send(checkpoint(&conn));
                return;
            }
        }
    }
    // All handles dropped without an explicit shutdown: still leave a clean WAL.
    let _ = checkpoint(&conn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::{AudioSource, MeetingId, RetentionPolicy, TranscriptSegment};
    use std::fs;

    #[test]
    fn handle_is_send_sync_clone() {
        fn assert_traits<T: Send + Sync + Clone>() {}
        assert_traits::<StoreHandle>();
    }

    #[test]
    fn concurrent_senders_are_serialized() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();

        let writers: Vec<_> = (0..8)
            .map(|t| {
                let store = store.clone();
                let id = m.id.clone();
                thread::spawn(move || {
                    for i in 0..50 {
                        let seg = TranscriptSegment::new(
                            id.clone(),
                            AudioSource::Mic,
                            i64::from(t) * 1_000 + i,
                            i64::from(t) * 1_000 + i + 1,
                            format!("t{t} i{i}"),
                            None,
                        )
                        .unwrap();
                        store.insert_segments(vec![seg]).unwrap();
                        // Reads interleave with writes without blocking on the writer.
                        store.list_segments(&id).unwrap();
                    }
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        assert_eq!(store.list_segments(&m.id).unwrap().len(), 400);
    }

    #[test]
    fn shutdown_drains_queue_checkpoints_and_closes() {
        let (dir, store, _clock) = store();
        let db = dir.path().join("followgrid.db");
        let wal = dir.path().join("followgrid.db-wal");
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();

        // An external connection keeps the database open so SQLite does not
        // delete the WAL on close; this isolates the explicit checkpoint.
        let witness = Connection::open(&db).unwrap();
        let big = "x".repeat(2_000);
        let segs: Vec<_> = (0..20)
            .map(|i| {
                TranscriptSegment::new(m.id.clone(), AudioSource::Mic, i, i, big.clone(), None)
                    .unwrap()
            })
            .collect();
        store.insert_segments(segs).unwrap();
        assert!(
            fs::metadata(&wal).unwrap().len() > 0,
            "WAL should hold frames before shutdown"
        );

        // Queue a write from another thread right before shutdown; it must not be lost.
        let late = {
            let store = store.clone();
            let id = m.id.clone();
            thread::spawn(move || {
                let seg =
                    TranscriptSegment::new(id, AudioSource::Mic, 99, 99, "late", None).unwrap();
                store.insert_segments(vec![seg])
            })
        };
        let late_result = late.join().unwrap();
        assert!(late_result.is_ok());

        store.shutdown().unwrap();
        assert_eq!(
            fs::metadata(&wal).map_or(0, |md| md.len()),
            0,
            "WAL truncated by shutdown"
        );
        let count: i64 = witness
            .query_row("SELECT count(*) FROM transcript_segments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 21);

        // Idempotent, and every clone now reports Closed.
        store.shutdown().unwrap();
        let clone = store.clone();
        assert!(matches!(clone.upsert_meeting(&m), Err(StoreError::Closed)));
        assert!(matches!(clone.get_meeting(&m.id), Err(StoreError::Closed)));
    }

    #[test]
    fn checkpoint_truncates_the_wal_while_open() {
        let (dir, store, _clock) = store();
        let wal = dir.path().join("followgrid.db-wal");
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        // Keeps the database open so SQLite does not remove the WAL by itself.
        let _witness = Connection::open(dir.path().join("followgrid.db")).unwrap();
        assert!(fs::metadata(&wal).unwrap().len() > 0);
        store.checkpoint().unwrap();
        assert_eq!(fs::metadata(&wal).map_or(0, |md| md.len()), 0);
        store.shutdown().unwrap();
        assert!(matches!(store.checkpoint(), Err(StoreError::Closed)));
    }

    #[test]
    fn a_checkpoint_blocked_by_a_reader_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("t.db");
        let writer = Connection::open(&db).unwrap();
        writer.busy_timeout(std::time::Duration::ZERO).unwrap();
        writer
            .execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES (1);")
            .unwrap();

        // A reader holds an old snapshot, so frames written after it cannot be truncated away.
        let reader = Connection::open(&db).unwrap();
        reader.execute_batch("BEGIN").unwrap();
        reader
            .query_row("SELECT count(*) FROM t", [], |r| r.get::<_, i64>(0))
            .unwrap();
        writer.execute("INSERT INTO t VALUES (2)", []).unwrap();
        assert!(matches!(
            checkpoint(&writer),
            Err(StoreError::Sqlite(rusqlite::Error::SqliteFailure(e, _)))
                if e.code == rusqlite::ErrorCode::DatabaseBusy
        ));

        reader.execute_batch("COMMIT").unwrap();
        checkpoint(&writer).unwrap();
    }

    #[test]
    fn a_panicking_job_is_reported_and_the_writer_survives() {
        let (_dir, store, _clock) = store();
        let err = store
            .write(|c| -> Result<()> {
                c.execute(
                    "INSERT INTO meetings (id, title, status, started_at_ms, created_at_ms, updated_at_ms)
                     VALUES ('half', 't', 'ready', 0, 0, 0)",
                    [],
                )?;
                panic!("job exploded");
            })
            .unwrap_err();
        assert!(matches!(&err, StoreError::WriterPanicked(m) if m.contains("job exploded")));

        // The half-done insert was rolled back and the lock released.
        let half = MeetingId::new("half").unwrap();
        assert!(store.get_meeting(&half).unwrap().is_none());
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        assert_eq!(store.get_meeting(&m.id).unwrap(), Some(m));
        store.shutdown().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn files_and_directories_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;

        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("nested").join("data");
        let db = data.join("followgrid.db");
        let store = StoreHandle::open_default(&db).unwrap();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        assert_eq!(mode(&data), 0o700);
        assert_eq!(mode(data.parent().unwrap()), 0o700);
        assert_eq!(mode(&db), 0o600);
        // Sidecar files exist while the store is open and inherit the database mode.
        assert_eq!(mode(&data.join("followgrid.db-wal")), 0o600);
        assert_eq!(mode(&data.join("followgrid.db-shm")), 0o600);
        store.shutdown().unwrap();
    }

    #[test]
    fn dropping_last_handle_flushes_the_wal() {
        let (dir, store, _clock) = store();
        let wal = dir.path().join("followgrid.db-wal");
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let witness = Connection::open(dir.path().join("followgrid.db")).unwrap();
        drop(store);
        assert_eq!(fs::metadata(&wal).map_or(0, |md| md.len()), 0);
        drop(witness);
    }

    #[test]
    fn reopen_keeps_data_and_refuses_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let m = meeting("m1", 5, RetentionPolicy::Keep);
        {
            let store = StoreHandle::open_default(&path).unwrap();
            store.upsert_meeting(&m).unwrap();
            store.shutdown().unwrap();
        }
        {
            let store = StoreHandle::open_default(&path).unwrap();
            assert_eq!(store.get_meeting(&m.id).unwrap(), Some(m));
            assert!(!store.vector_search_available());
            store.shutdown().unwrap();
        }
        let raw = Connection::open(&path).unwrap();
        raw.pragma_update(None, "user_version", crate::migrate::LATEST_VERSION + 1)
            .unwrap();
        drop(raw);
        let err = StoreHandle::open_default(&path).err().unwrap();
        assert!(matches!(err, StoreError::SchemaTooNew { .. }));
    }
}
