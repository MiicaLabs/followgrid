//! `followgrid doctor`: local diagnostics that never send anything off the machine.

use followgrid_daemon::models::ModelSetup;
use followgrid_os::{
    AppPaths, KeyringSecretStore, PermissionChecker, PermissionKind, PermissionStatus, Platform,
    PlatformPermissionChecker, SecretStore, settings_url,
};
use followgrid_store::{PlainDbOpener, ReadOnlyStore};
use serde::Serialize;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LOW_DISK_KIB: u64 = 1024 * 1024;
const HOST_NAME: &str = "sh.followgrid.nmh";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
}

impl Check {
    fn new(name: &str, status: Status, detail: impl Into<String>) -> Self {
        Self {
            name: name.to_owned(),
            status,
            detail: detail.into(),
        }
    }

    fn ok(name: &str, detail: impl Into<String>) -> Self {
        Self::new(name, Status::Ok, detail)
    }

    fn warn(name: &str, detail: impl Into<String>) -> Self {
        Self::new(name, Status::Warn, detail)
    }

    fn fail(name: &str, detail: impl Into<String>) -> Self {
        Self::new(name, Status::Fail, detail)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    #[must_use]
    pub fn count(&self, status: Status) -> usize {
        self.checks.iter().filter(|c| c.status == status).count()
    }

    #[must_use]
    pub fn has_failures(&self) -> bool {
        self.count(Status::Fail) > 0
    }

    /// 0 unless a check failed; warnings never fail the run.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        u8::from(self.has_failures())
    }

    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "ok": !self.has_failures(),
            "summary": {
                "ok": self.count(Status::Ok),
                "warn": self.count(Status::Warn),
                "fail": self.count(Status::Fail),
            },
            "checks": self.checks,
        })
    }

    #[must_use]
    pub fn render_text(&self) -> String {
        let width = self.checks.iter().map(|c| c.name.len()).max().unwrap_or(0);
        let mut out = String::new();
        for check in &self.checks {
            let tag = match check.status {
                Status::Ok => " OK ",
                Status::Warn => "WARN",
                Status::Fail => "FAIL",
            };
            let _ = writeln!(out, "[{tag}] {:<width$}  {}", check.name, check.detail);
        }
        let _ = write!(
            out,
            "\n{} ok, {} warning(s), {} failure(s)",
            self.count(Status::Ok),
            self.count(Status::Warn),
            self.count(Status::Fail)
        );
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Writes, reads and deletes a probe secret; may show an OS prompt, so opt-in.
    pub check_keychain: bool,
    pub local_strict: bool,
}

/// Everything the checks read from the outside world, injectable for tests.
pub struct Env<'a> {
    pub permissions: &'a dyn PermissionChecker,
    pub secrets: &'a dyn SecretStore,
    /// Free space in KiB of the volume holding the path, when it can be determined.
    pub free_space_kib: &'a dyn Fn(&Path) -> Option<u64>,
    pub home: Option<PathBuf>,
    pub os: &'a str,
    pub models: &'a ModelSetup,
}

/// Runs against the real machine.
#[must_use]
pub fn run_system(paths: &AppPaths, options: Options) -> Report {
    let env = Env {
        permissions: &PlatformPermissionChecker,
        secrets: &KeyringSecretStore::new(),
        free_space_kib: &df_free_space_kib,
        home: std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from),
        os: std::env::consts::OS,
        models: &ModelSetup::production(paths.models_dir()),
    };
    run(paths, options, &env)
}

#[must_use]
pub fn run(paths: &AppPaths, options: Options, env: &Env<'_>) -> Report {
    let mut checks = vec![check_system()];
    let data_dir = check_data_dir(paths);
    let writable = data_dir.status != Status::Fail;
    checks.push(data_dir);
    checks.push(check_database(paths));
    checks.push(check_disk(paths, env, writable));
    checks.push(check_permission(
        "microphone",
        PermissionKind::Microphone,
        env,
    ));
    checks.push(check_permission(
        "system_audio",
        PermissionKind::SystemAudio,
        env,
    ));
    checks.push(check_keychain(options.check_keychain, env));
    checks.push(check_network_mode(paths, options.local_strict));
    checks.push(check_models(env.models));
    checks.push(check_native_host(env));
    Report { checks }
}

fn check_system() -> Check {
    Check::ok(
        "system",
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    )
}

fn check_data_dir(paths: &AppPaths) -> Check {
    let root = paths.root();
    // Diagnosing must not change an existing directory (`ensure_dirs` resets its mode).
    if !root.is_dir()
        && let Err(err) = paths.ensure_dirs()
    {
        return Check::fail("data_dir", err.to_string());
    }
    let probe = root.join(format!(".doctor-probe-{}", std::process::id()));
    let outcome = fs::write(&probe, b"probe").and_then(|()| fs::remove_file(&probe));
    match outcome {
        Ok(()) => Check::ok("data_dir", format!("{} (writable)", root.display())),
        Err(err) => Check::fail(
            "data_dir",
            format!("{} is not writable: {err}", root.display()),
        ),
    }
}

fn check_database(paths: &AppPaths) -> Check {
    let path = paths.db_path();
    if !path.is_file() {
        return Check::warn(
            "database",
            format!(
                "not created yet at {} (created on first start)",
                path.display()
            ),
        );
    }
    // Read-only on purpose: diagnosing must not migrate or otherwise change user data.
    let conn = match followgrid_store::connection::open_reader(&path, &PlainDbOpener) {
        Ok(conn) => conn,
        Err(err) => {
            return Check::fail("database", format!("cannot open {}: {err}", path.display()));
        }
    };
    let version = match followgrid_store::migrate::schema_version(&conn) {
        Ok(v) => v,
        Err(err) => return Check::fail("database", format!("cannot read schema version: {err}")),
    };
    let latest = followgrid_store::migrate::LATEST_VERSION;
    if version > latest {
        return Check::fail(
            "database",
            format!(
                "schema version {version} is newer than the supported {latest}; upgrade Followgrid"
            ),
        );
    }
    let integrity = conn.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0));
    match integrity {
        Ok(result) if result == "ok" => {}
        Ok(result) => {
            return Check::fail("database", format!("integrity check failed: {result}"));
        }
        Err(err) => return Check::fail("database", format!("integrity check failed: {err}")),
    }
    let detail = format!("schema v{version}, integrity ok, storage mode standard");
    if version < latest {
        Check::warn(
            "database",
            format!("{detail}; migration to v{latest} pending (runs at next start)"),
        )
    } else {
        Check::ok("database", detail)
    }
}

fn check_disk(paths: &AppPaths, env: &Env<'_>, data_dir_ok: bool) -> Check {
    let free = data_dir_ok
        .then(|| (env.free_space_kib)(paths.root()))
        .flatten();
    match free {
        None => Check::ok("disk_space", "unknown"),
        Some(kib) if kib < LOW_DISK_KIB => Check::warn(
            "disk_space",
            format!("{} free; recordings need room to grow", human_kib(kib)),
        ),
        Some(kib) => Check::ok("disk_space", format!("{} free", human_kib(kib))),
    }
}

fn human_kib(kib: u64) -> String {
    const GIB: u64 = 1024 * 1024;
    if kib >= GIB {
        format!("{:.1} GiB", kib as f64 / GIB as f64)
    } else {
        format!("{} MiB", kib / 1024)
    }
}

/// Available KiB from `df -kP`: the column before Capacity, which ends in `%`. Counting from
/// the left would break on a device name with spaces.
#[must_use]
pub fn parse_df_available_kib(output: &str) -> Option<u64> {
    let fields: Vec<&str> = output.lines().nth(1)?.split_whitespace().collect();
    let capacity = fields.iter().position(|field| field.ends_with('%'))?;
    fields.get(capacity.checked_sub(1)?)?.parse().ok()
}

fn df_free_space_kib(path: &Path) -> Option<u64> {
    let output = Command::new("df").arg("-kP").arg(path).output().ok()?;
    if !output.status.success() {
        return None;
    }
    parse_df_available_kib(&String::from_utf8_lossy(&output.stdout))
}

fn check_permission(name: &str, kind: PermissionKind, env: &Env<'_>) -> Check {
    let hint = settings_url(platform(env.os), kind)
        .map(|url| format!(" (open {url})"))
        .unwrap_or_default();
    match env.permissions.status(kind) {
        PermissionStatus::Granted => Check::ok(name, "granted"),
        PermissionStatus::Denied => Check::fail(name, format!("denied{hint}")),
        PermissionStatus::NotDetermined => Check::warn(
            name,
            format!("not determined yet; the system will ask on first use{hint}"),
        ),
        PermissionStatus::Unsupported => Check::warn(name, "cannot be queried on this platform"),
    }
}

fn platform(os: &str) -> Platform {
    match os {
        "macos" => Platform::MacOs,
        "windows" => Platform::Windows,
        _ => Platform::Linux,
    }
}

fn check_keychain(enabled: bool, env: &Env<'_>) -> Check {
    if !enabled {
        return Check::ok(
            "keychain",
            "skipped (pass --check-keychain; it may show a system prompt)",
        );
    }
    let key = format!("doctor-probe-{}", std::process::id());
    let outcome = (|| {
        env.secrets.set(&key, "probe")?;
        let read = env.secrets.get(&key);
        // Always clean up, even when the read failed.
        let removed = env.secrets.delete(&key);
        let value = read?;
        removed?;
        Ok::<_, followgrid_os::SecretError>(value)
    })();
    match outcome {
        Ok(Some(secret)) if secret.expose() == "probe" => {
            Check::ok("keychain", "set, get and delete succeeded")
        }
        Ok(_) => Check::fail("keychain", "stored value did not read back"),
        Err(err) => Check::fail("keychain", err.to_string()),
    }
}

/// Local Strict is on when the flag is passed or the app stored it.
fn check_network_mode(paths: &AppPaths, flag: bool) -> Check {
    let path = paths.db_path();
    let strict = match path.try_exists() {
        _ if flag => Ok(true),
        // No database yet: the default applies.
        Ok(false) => Ok(false),
        _ => ReadOnlyStore::open_default(&path).and_then(|store| store.local_strict()),
    };
    match strict {
        Ok(true) => Check::ok(
            "network_mode",
            "Local Strict on: no meeting data is sent off this machine; model downloads still run",
        ),
        Ok(false) => Check::ok(
            "network_mode",
            "Local Strict off: outbound only through the guarded transport",
        ),
        Err(err) => Check::warn(
            "network_mode",
            format!("Local Strict unknown: cannot read the stored setting: {err}"),
        ),
    }
}

fn check_models(models: &ModelSetup) -> Check {
    let dir = &models.dir;
    // The daemon's own verification: a folder it cannot verify is no model at all.
    if models.has_verified_stt() {
        Check::ok(
            "local_models",
            format!("verified speech model in {}", dir.display()),
        )
    } else {
        Check::warn(
            "local_models",
            format!(
                "no usable speech model in {} (transcription is unavailable)",
                dir.display()
            ),
        )
    }
}

/// Where Chrome looks for the host manifest, when it is a plain file on this OS.
#[must_use]
pub fn native_host_manifest_path(home: &Path, os: &str) -> Option<PathBuf> {
    let base = match os {
        "macos" => home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts"),
        "linux" => home.join(".config/google-chrome/NativeMessagingHosts"),
        _ => return None,
    };
    Some(base.join(format!("{HOST_NAME}.json")))
}

fn check_native_host(env: &Env<'_>) -> Check {
    let name = "native_host";
    let Some(path) = env
        .home
        .as_deref()
        .and_then(|home| native_host_manifest_path(home, env.os))
    else {
        return Check::ok(
            name,
            "manifest location unknown on this platform (optional)",
        );
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return Check::ok(
            name,
            format!("not installed at {} (optional)", path.display()),
        );
    };
    let manifest: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => {
            return Check::warn(name, format!("{} is not valid JSON: {err}", path.display()));
        }
    };
    if manifest["name"] != HOST_NAME {
        return Check::warn(
            name,
            format!("{} does not declare {HOST_NAME}", path.display()),
        );
    }
    match manifest["path"].as_str().map(Path::new) {
        Some(binary) if binary.is_absolute() && binary.is_file() => {
            Check::ok(name, format!("{} -> {}", path.display(), binary.display()))
        }
        _ => Check::warn(
            name,
            format!("{} must point to an existing absolute path", path.display()),
        ),
    }
}

#[cfg(test)]
mod tests;
