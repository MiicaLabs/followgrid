//! Single-instance guard: an exclusive advisory lock on `<data_dir>/followgrid.lock`.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

const LOCK_FILE: &str = "followgrid.lock";

#[derive(Debug, Error)]
pub enum LockError {
    /// Another process holds the lock for this data directory.
    #[error("another Followgrid instance is already running")]
    AlreadyRunning,
    #[error("instance lock i/o error: {0}")]
    Io(#[from] io::Error),
}

/// Holds the data directory's instance lock until dropped.
///
/// The operating system releases the lock when the process exits, so a crash never
/// leaves a stale lock behind.
#[derive(Debug)]
pub struct InstanceLock {
    // Closing the file releases the lock.
    _file: File,
    path: PathBuf,
}

impl InstanceLock {
    /// Takes the lock, creating `data_dir` and the lock file if needed, and records the
    /// current process id in the file for diagnostics.
    pub fn acquire(data_dir: &Path) -> Result<Self, LockError> {
        fs::create_dir_all(data_dir)?;
        let path = data_dir.join(LOCK_FILE);
        // No truncation on open: the previous owner's pid stays readable until we hold the lock.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LockError::AlreadyRunning),
            Err(TryLockError::Error(err)) => return Err(LockError::Io(err)),
        }
        file.set_len(0)?;
        write!(file, "{}", std::process::id())?;
        file.flush()?;
        Ok(Self { _file: file, path })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_fails_until_the_first_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let first = InstanceLock::acquire(dir.path()).unwrap();
        assert!(matches!(
            InstanceLock::acquire(dir.path()),
            Err(LockError::AlreadyRunning)
        ));
        drop(first);
        assert!(InstanceLock::acquire(dir.path()).is_ok());
    }

    #[test]
    fn records_the_pid_and_creates_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("b");
        let lock = InstanceLock::acquire(&nested).unwrap();
        assert_eq!(lock.path(), nested.join("followgrid.lock"));
        let pid = fs::read_to_string(lock.path()).unwrap();
        assert_eq!(pid, std::process::id().to_string());
    }

    #[test]
    fn different_directories_do_not_contend() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let _la = InstanceLock::acquire(a.path()).unwrap();
        assert!(InstanceLock::acquire(b.path()).is_ok());
    }
}
