//! Owner-only permissions for everything the store creates. Enforced on unix; elsewhere
//! the per-user profile directory already restricts access.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::path::Path;

/// Like `create_dir_all`, but directories it creates are `0700` on unix.
/// Directories that already exist keep their permissions.
pub fn create_private_dir_all(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

fn private_options() -> OpenOptions {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

/// Creates a new file (failing if it exists), `0600` on unix.
pub(crate) fn create_new_private_file(path: &Path) -> io::Result<File> {
    private_options().write(true).create_new(true).open(path)
}

/// Makes sure `path` exists without touching its content, `0600` on unix when created.
/// SQLite gives its `-wal` and `-shm` files the mode of the database file.
pub(crate) fn ensure_private_file(path: &Path) -> io::Result<()> {
    private_options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    Ok(())
}
