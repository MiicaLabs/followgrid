use super::*;
use ed25519_dalek::{Signer, SigningKey};
use followgrid_ai::models::{MANIFEST_FILE, PRODUCTION_KEY_ID, SIGNATURE_FILE};
use followgrid_ai::{Catalog, CatalogEntry, CatalogFile, Family, TrustAnchor, TrustedKey};
use followgrid_domain::hex_lower;
use followgrid_os::{FixedPermissionChecker, InMemorySecretStore, Secret, SecretError};
use followgrid_store::StoreHandle;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;

fn granted() -> FixedPermissionChecker {
    FixedPermissionChecker::default()
        .with(PermissionKind::Microphone, PermissionStatus::Granted)
        .with(PermissionKind::SystemAudio, PermissionStatus::Granted)
}

struct Fixture {
    dir: TempDir,
    paths: AppPaths,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::with_root(dir.path().join("Followgrid"));
    Fixture { dir, paths }
}

fn free_gib(_: &Path) -> Option<u64> {
    Some(50 * 1024 * 1024)
}

fn run_with(
    f: &Fixture,
    options: Options,
    permissions: &dyn PermissionChecker,
    secrets: &dyn SecretStore,
) -> Report {
    let env = Env {
        permissions,
        secrets,
        free_space_kib: &free_gib,
        home: Some(f.dir.path().join("home")),
        os: "macos",
        models: &ModelSetup::production(f.paths.models_dir()),
    };
    run(&f.paths, options, &env)
}

fn check<'a>(report: &'a Report, name: &str) -> &'a Check {
    report.checks.iter().find(|c| c.name == name).unwrap()
}

#[test]
fn fresh_root_passes_with_warnings_only() {
    let f = fixture();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert!(!report.has_failures(), "{}", report.render_text());
    assert_eq!(report.exit_code(), 0);
    assert_eq!(check(&report, "data_dir").status, Status::Ok);
    assert_eq!(check(&report, "database").status, Status::Warn);
    assert_eq!(check(&report, "local_models").status, Status::Warn);
    assert!(f.paths.root().is_dir());
    // The probe file is cleaned up.
    let leftovers = fs::read_dir(f.paths.root())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with(".doctor-probe"))
        .count();
    assert_eq!(leftovers, 0);
}

#[cfg(unix)]
#[test]
fn an_existing_data_dir_is_probed_but_left_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let f = fixture();
    fs::create_dir(f.paths.root()).unwrap();
    fs::set_permissions(f.paths.root(), fs::Permissions::from_mode(0o755)).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "data_dir").status, Status::Ok);
    let mode = fs::metadata(f.paths.root()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(fs::read_dir(f.paths.root()).unwrap().count(), 0);
}

#[test]
fn healthy_database_reports_its_schema_version() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    let store = StoreHandle::open_default(f.paths.db_path()).unwrap();
    store.shutdown().unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    let db = check(&report, "database");
    assert_eq!(db.status, Status::Ok, "{}", db.detail);
    let expected = format!("schema v{}", followgrid_store::migrate::LATEST_VERSION);
    assert!(db.detail.contains(&expected), "{}", db.detail);
}

#[test]
fn schema_from_a_newer_build_fails() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    let conn = rusqlite::Connection::open(f.paths.db_path()).unwrap();
    conn.execute_batch("PRAGMA user_version = 99; CREATE TABLE t(x);")
        .unwrap();
    drop(conn);
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "database").status, Status::Fail);
    assert_eq!(report.exit_code(), 1);
}

#[test]
fn corrupt_database_fails() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    fs::write(f.paths.db_path(), vec![0x42u8; 4096]).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "database").status, Status::Fail);
}

#[test]
fn unwritable_data_dir_fails() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, b"x").unwrap();
    let f = Fixture {
        paths: AppPaths::with_root(blocker.join("Followgrid")),
        dir,
    };
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "data_dir").status, Status::Fail);
    assert_eq!(check(&report, "disk_space").detail, "unknown");
    assert_eq!(report.exit_code(), 1);
}

#[test]
fn permission_states_map_to_statuses() {
    let f = fixture();
    let perms = FixedPermissionChecker::default()
        .with(PermissionKind::Microphone, PermissionStatus::Denied)
        .with(PermissionKind::SystemAudio, PermissionStatus::NotDetermined);
    let report = run_with(&f, Options::default(), &perms, &InMemorySecretStore::new());
    let mic = check(&report, "microphone");
    assert_eq!(mic.status, Status::Fail);
    assert!(mic.detail.contains("Privacy_Microphone"));
    assert_eq!(check(&report, "system_audio").status, Status::Warn);
    assert_eq!(report.exit_code(), 1);

    let perms = FixedPermissionChecker::default()
        .with(PermissionKind::Microphone, PermissionStatus::Unsupported)
        .with(PermissionKind::SystemAudio, PermissionStatus::Granted);
    let report = run_with(&f, Options::default(), &perms, &InMemorySecretStore::new());
    assert_eq!(check(&report, "microphone").status, Status::Warn);
    assert!(!report.has_failures());
}

struct CountingSecrets {
    inner: InMemorySecretStore,
    calls: AtomicUsize,
}

impl SecretStore for CountingSecrets {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.get(key)
    }
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.set(key, value)
    }
    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.delete(key)
    }
}

#[test]
fn keychain_is_never_touched_by_default() {
    let f = fixture();
    let secrets = CountingSecrets {
        inner: InMemorySecretStore::new(),
        calls: AtomicUsize::new(0),
    };
    let report = run_with(&f, Options::default(), &granted(), &secrets);
    assert_eq!(secrets.calls.load(Ordering::SeqCst), 0);
    assert!(
        check(&report, "keychain")
            .detail
            .contains("--check-keychain")
    );
}

#[test]
fn keychain_probe_round_trips_and_cleans_up() {
    let f = fixture();
    let secrets = CountingSecrets {
        inner: InMemorySecretStore::new(),
        calls: AtomicUsize::new(0),
    };
    let options = Options {
        check_keychain: true,
        ..Options::default()
    };
    let report = run_with(&f, options, &granted(), &secrets);
    assert_eq!(check(&report, "keychain").status, Status::Ok);
    assert_eq!(secrets.calls.load(Ordering::SeqCst), 3);
    let key = format!("doctor-probe-{}", std::process::id());
    assert!(secrets.inner.get(&key).unwrap().is_none());
}

struct BrokenSecrets;

impl SecretStore for BrokenSecrets {
    fn get(&self, _: &str) -> Result<Option<Secret>, SecretError> {
        Err(SecretError::Unavailable("locked".into()))
    }
    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("locked".into()))
    }
    fn delete(&self, _: &str) -> Result<(), SecretError> {
        Ok(())
    }
}

#[test]
fn unavailable_keychain_fails_when_requested() {
    let f = fixture();
    let options = Options {
        check_keychain: true,
        ..Options::default()
    };
    let report = run_with(&f, options, &granted(), &BrokenSecrets);
    assert_eq!(check(&report, "keychain").status, Status::Fail);
    assert_eq!(report.exit_code(), 1);
}

#[test]
fn network_mode_reflects_local_strict() {
    let f = fixture();
    let options = Options {
        local_strict: true,
        ..Options::default()
    };
    let report = run_with(&f, options, &granted(), &InMemorySecretStore::new());
    assert!(
        check(&report, "network_mode")
            .detail
            .contains("Local Strict on")
    );
}

#[test]
fn network_mode_reads_the_setting_stored_by_the_app() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    let store = StoreHandle::open_default(f.paths.db_path()).unwrap();
    store.set_local_strict(true).unwrap();
    store.shutdown().unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert!(
        check(&report, "network_mode")
            .detail
            .contains("Local Strict on")
    );
}

#[test]
fn network_mode_does_not_claim_off_when_the_setting_is_unreadable() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    fs::write(f.paths.db_path(), vec![0x42u8; 4096]).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    let network = check(&report, "network_mode");
    assert_eq!(network.status, Status::Warn);
    assert!(network.detail.contains("unknown"), "{}", network.detail);
}

#[test]
fn a_model_folder_the_daemon_cannot_verify_does_not_count() {
    let f = fixture();
    f.paths.ensure_dirs().unwrap();
    fs::create_dir(f.paths.models_dir().join("parakeet-tdt-0.6b-v3-int8")).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "local_models").status, Status::Warn);
}

#[test]
fn an_installed_speech_model_that_verifies_counts() {
    let f = fixture();
    let weights = b"fake weights";
    let key = SigningKey::from_bytes(&[9u8; 32]);
    let entry = CatalogEntry {
        id: "test-stt".into(),
        family: Family::Stt,
        name: "test-stt".into(),
        version: "v1".into(),
        min_ram_gb: 1,
        license: "MIT".into(),
        notice: String::new(),
        files: vec![CatalogFile {
            name: "weights.bin".into(),
            size: weights.len() as u64,
            sha256: hex_lower(&Sha256::digest(weights)),
            url: "https://models.test/weights.bin".into(),
        }],
        signature: String::new(),
    };
    let manifest = entry.manifest();
    let dir = f.paths.models_dir().join(&entry.id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("weights.bin"), weights).unwrap();
    fs::write(
        dir.join(MANIFEST_FILE),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(
        dir.join(SIGNATURE_FILE),
        key.sign(&manifest.signing_payload()).to_bytes(),
    )
    .unwrap();

    let mut models = ModelSetup::production(f.paths.models_dir());
    models.catalog = Catalog {
        entries: vec![entry],
    };
    models.anchor = TrustAnchor::with_keys(vec![TrustedKey {
        id: PRODUCTION_KEY_ID.into(),
        public_key: key.verifying_key().to_bytes(),
        expires_at: None,
    }]);
    let permissions = granted();
    let secrets = InMemorySecretStore::new();
    let env = Env {
        permissions: &permissions,
        secrets: &secrets,
        free_space_kib: &free_gib,
        home: None,
        os: "macos",
        models: &models,
    };
    let report = run(&f.paths, Options::default(), &env);
    let found = check(&report, "local_models");
    assert_eq!(found.status, Status::Ok, "{}", found.detail);
}

#[test]
fn low_disk_warns_and_unknown_is_not_a_failure() {
    let f = fixture();
    let env = |free: &'static dyn Fn(&Path) -> Option<u64>| {
        let perms = granted();
        let secrets = InMemorySecretStore::new();
        let env = Env {
            permissions: &perms,
            secrets: &secrets,
            free_space_kib: free,
            home: None,
            os: "linux",
            models: &ModelSetup::production(f.paths.models_dir()),
        };
        run(&f.paths, Options::default(), &env)
    };
    let low = env(&|_| Some(10 * 1024));
    assert_eq!(check(&low, "disk_space").status, Status::Warn);
    let unknown = env(&|_| None);
    assert_eq!(check(&unknown, "disk_space").detail, "unknown");
    assert!(!unknown.has_failures());
}

#[test]
fn parses_df_output() {
    let out = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 971350180 700000000 123456789 85% /System/Volumes/Data\n";
    assert_eq!(parse_df_available_kib(out), Some(123_456_789));
    // A device name with a space shifts every column after it; counting from the left reads Used.
    let spaced = "Filesystem 1024-blocks Used Available Capacity Mounted on\n//nas/Shared Docs 500 100 400 20% /Volumes/Shared\n";
    assert_eq!(parse_df_available_kib(spaced), Some(400));
    assert_eq!(parse_df_available_kib(""), None);
    assert_eq!(parse_df_available_kib("header only\n"), None);
    assert_eq!(parse_df_available_kib("h\nfs 1 2 notanumber\n"), None);
}

#[test]
fn native_host_manifest_states() {
    let f = fixture();
    let home = f.dir.path().join("home");
    let manifest = native_host_manifest_path(&home, "macos").unwrap();
    assert!(manifest.ends_with("NativeMessagingHosts/sh.followgrid.nmh.json"));
    assert!(native_host_manifest_path(&home, "windows").is_none());

    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "native_host").status, Status::Ok);
    assert!(
        check(&report, "native_host")
            .detail
            .contains("not installed")
    );

    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    let binary = f.dir.path().join("followgrid-nmh");
    fs::write(&binary, b"").unwrap();
    let valid = json!({ "name": HOST_NAME, "path": binary, "type": "stdio" });
    fs::write(&manifest, valid.to_string()).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "native_host").status, Status::Ok);

    let relative = json!({ "name": HOST_NAME, "path": "followgrid-nmh" });
    fs::write(&manifest, relative.to_string()).unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "native_host").status, Status::Warn);

    fs::write(&manifest, "{").unwrap();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    assert_eq!(check(&report, "native_host").status, Status::Warn);
}

#[test]
fn renders_text_and_json() {
    let f = fixture();
    let report = run_with(
        &f,
        Options::default(),
        &granted(),
        &InMemorySecretStore::new(),
    );
    let text = report.render_text();
    assert!(text.contains("[ OK ] system"));
    assert!(text.contains("[WARN] database"));
    assert!(text.lines().last().unwrap().contains("failure(s)"));

    let value = report.to_json();
    assert_eq!(value["ok"], true);
    assert_eq!(value["summary"]["fail"], 0);
    let checks = value["checks"].as_array().unwrap();
    assert_eq!(checks.len(), report.checks.len());
    assert_eq!(checks[0]["status"], "ok");
    assert_eq!(checks[0]["name"], "system");
}
