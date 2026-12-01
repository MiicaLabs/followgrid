//! Per-user data directory layout.
//!
//! ```text
//! <root>/followgrid.db
//! <root>/blobs/sha256/
//! <root>/models/
//! <root>/logs/
//! ```
//!
//! The root is `~/Library/Application Support/Followgrid` on macOS and
//! `%LOCALAPPDATA%\Followgrid` on Windows. Linux is only a development target and
//! uses `$XDG_DATA_HOME` or `~/.local/share`. These names are part of the on-disk
//! contract and must not change.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use followgrid_domain::DomainError;
use thiserror::Error;

const APP_DIR: &str = "Followgrid";
const DB_FILE: &str = "followgrid.db";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Error)]
pub enum PathsError {
    #[error("cannot locate the data directory: environment variable {0} is not set")]
    MissingEnv(&'static str),
    #[error("cannot create {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl From<PathsError> for DomainError {
    fn from(err: PathsError) -> Self {
        DomainError::Storage(err.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    root: PathBuf,
}

impl AppPaths {
    /// Resolves the root for the running OS from the process environment.
    pub fn from_env() -> Result<Self, PathsError> {
        Self::resolve(Platform::current(), |name| std::env::var_os(name))
    }

    /// Resolves the root with an injected environment lookup, so callers and tests
    /// never have to mutate the process environment. Empty values count as unset.
    pub fn resolve(
        platform: Platform,
        lookup: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, PathsError> {
        let get = |name: &'static str| {
            lookup(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .ok_or(PathsError::MissingEnv(name))
        };
        let root = match platform {
            Platform::MacOs => get("HOME")?
                .join("Library")
                .join("Application Support")
                .join(APP_DIR),
            Platform::Windows => get("LOCALAPPDATA")?.join(APP_DIR),
            Platform::Linux => match get("XDG_DATA_HOME") {
                Ok(base) => base.join(APP_DIR),
                Err(_) => get("HOME")?.join(".local").join("share").join(APP_DIR),
            },
        };
        Ok(Self { root })
    }

    /// Uses `root` as is, for tests and portable setups.
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join(DB_FILE)
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.root.join("blobs").join("sha256")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    /// Temporary per-channel audio of a call that is waiting for its upload.
    pub fn spool_dir(&self) -> PathBuf {
        self.root.join("spool")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Creates every directory of the layout; safe to call on each start.
    pub fn ensure_dirs(&self) -> Result<(), PathsError> {
        for dir in [
            self.root.clone(),
            self.blobs_dir(),
            self.models_dir(),
            self.logs_dir(),
        ] {
            create_private_dir(&dir).map_err(|source| PathsError::Io { path: dir, source })?;
        }
        Ok(())
    }
}

/// Creates `dir` (and missing parents) and, on unix, restricts `dir` itself to
/// its owner (mode 0700) even when it already existed with looser permissions.
/// Windows relies on the per-user ACL of `%LOCALAPPDATA%`.
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), OsString::from(*v)))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn macos_layout() {
        let paths = AppPaths::resolve(Platform::MacOs, env(&[("HOME", "/Users/ana")])).unwrap();
        assert_eq!(
            paths.root(),
            Path::new("/Users/ana/Library/Application Support/Followgrid")
        );
        assert!(paths.db_path().ends_with("Followgrid/followgrid.db"));
        assert!(paths.blobs_dir().ends_with("Followgrid/blobs/sha256"));
        assert!(paths.models_dir().ends_with("Followgrid/models"));
        assert!(paths.logs_dir().ends_with("Followgrid/logs"));
    }

    #[test]
    fn windows_uses_localappdata() {
        let paths = AppPaths::resolve(
            Platform::Windows,
            env(&[("LOCALAPPDATA", "C:/Users/ana/AppData/Local")]),
        )
        .unwrap();
        assert_eq!(
            paths.root(),
            Path::new("C:/Users/ana/AppData/Local").join("Followgrid")
        );
    }

    #[test]
    fn linux_prefers_xdg_then_home() {
        let xdg = AppPaths::resolve(
            Platform::Linux,
            env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/ana")]),
        )
        .unwrap();
        assert_eq!(xdg.root(), Path::new("/data/Followgrid"));

        let home = AppPaths::resolve(
            Platform::Linux,
            env(&[("XDG_DATA_HOME", ""), ("HOME", "/home/ana")]),
        )
        .unwrap();
        assert_eq!(home.root(), Path::new("/home/ana/.local/share/Followgrid"));
    }

    #[test]
    fn missing_env_is_a_typed_error() {
        let err = AppPaths::resolve(Platform::MacOs, env(&[])).unwrap_err();
        assert!(matches!(err, PathsError::MissingEnv("HOME")));
        let err = AppPaths::resolve(Platform::Windows, env(&[("LOCALAPPDATA", "")])).unwrap_err();
        assert!(matches!(err, PathsError::MissingEnv("LOCALAPPDATA")));
    }

    #[test]
    fn ensure_dirs_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::with_root(tmp.path().join("Followgrid"));
        paths.ensure_dirs().unwrap();
        paths.ensure_dirs().unwrap();
        assert!(paths.blobs_dir().is_dir());
        assert!(paths.models_dir().is_dir());
        assert!(paths.logs_dir().is_dir());
        assert!(!paths.db_path().exists());
    }

    #[cfg(unix)]
    #[test]
    fn ensure_dirs_restricts_the_data_dir_to_the_owner() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Followgrid");
        // A pre-existing directory with loose permissions gets tightened.
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let paths = AppPaths::with_root(&root);
        paths.ensure_dirs().unwrap();
        assert_eq!(mode(&root), 0o700);
        assert_eq!(mode(&paths.models_dir()), 0o700);
        assert_eq!(mode(&paths.logs_dir()), 0o700);
        assert_eq!(mode(&paths.blobs_dir()), 0o700);
    }

    #[test]
    fn ensure_dirs_reports_the_failing_path() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("occupied");
        std::fs::write(&file, b"x").unwrap();
        let err = AppPaths::with_root(file.join("sub"))
            .ensure_dirs()
            .unwrap_err();
        assert!(matches!(err, PathsError::Io { .. }));
    }
}
