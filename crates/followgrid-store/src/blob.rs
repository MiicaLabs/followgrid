//! Content-addressed blob store on the filesystem.
//!
//! Layout: `<root>/blobs/sha256/<first two hex>/<full hash>`. The address is the
//! SHA-256 of the *plaintext*; stored bytes may be encrypted by an injected cipher
//! (the hash is bound to the ciphertext as associated data).

use crate::error::{Result, StoreError};
use crate::private;
use followgrid_domain::{BlobCipher, BlobStore, DomainError, NoopBlobCipher};
use sha2::{Digest, Sha256};
use std::collections::hash_map::RandomState;
use std::fs::{self, File};
use std::hash::BuildHasher;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

const RETRIES: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_millis(20);
const TMP_SUFFIX: &str = "tmp";

/// Distinguishes concurrent writers of the same hash within one process.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// A blob file found on disk.
pub(crate) struct BlobFile {
    pub hash: String,
    /// Size of the stored (possibly encrypted) bytes.
    pub size_bytes: u64,
    pub modified_ms: i64,
}

/// Unique across processes (pid), threads and restarts (random part), so two writers
/// of the same hash, even from separate processes, never share a temporary file.
fn tmp_file_name(name: &str) -> String {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let random = RandomState::new().hash_one(seq);
    format!(
        "{name}.{:x}-{random:016x}-{seq:x}.{TMP_SUFFIX}",
        std::process::id()
    )
}

/// Lowercase hex SHA-256 of `data`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for byte in digest.iter() {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

fn is_valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Transient failures worth retrying. `PermissionDenied` and the raw codes 32/33
/// (Windows `ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`) cover a file briefly
/// held open by an antivirus or indexer.
fn is_transient(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        ErrorKind::Interrupted
            | ErrorKind::WouldBlock
            | ErrorKind::TimedOut
            | ErrorKind::ResourceBusy
            | ErrorKind::PermissionDenied
    ) || matches!(err.raw_os_error(), Some(32 | 33))
}

/// Runs `op`, retrying transient I/O failures a few times with a short pause.
fn retry_io<T>(mut op: impl FnMut() -> io::Result<T>, delay: Duration) -> io::Result<T> {
    let mut attempt = 0;
    loop {
        match op() {
            Err(err) if attempt < RETRIES && is_transient(&err) => {
                attempt += 1;
                thread::sleep(delay);
            }
            other => return other,
        }
    }
}

/// Best-effort: makes the rename itself durable. Not supported on every platform.
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

/// Writes `bytes` next to `target` and renames into place, so readers never see a partial file.
fn write_atomic(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "blob path has no parent"))?;
    private::create_private_dir_all(dir)?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "blob path has no file name"))?;
    // Same directory as the target so the rename never crosses a volume.
    let tmp = dir.join(tmp_file_name(name));
    let result = (|| {
        let mut file = private::create_new_private_file(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, target)
    })();
    match result {
        Ok(()) => {
            sync_dir(dir);
            Ok(())
        }
        Err(err) => {
            let _ = fs::remove_file(&tmp);
            Err(err)
        }
    }
}

/// Filesystem-backed [`BlobStore`] with atomic writes and deduplication.
pub struct FsBlobStore {
    root: PathBuf,
    cipher: Arc<dyn BlobCipher>,
}

impl FsBlobStore {
    /// Plaintext store rooted at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_cipher(root, Arc::new(NoopBlobCipher))
    }

    pub fn with_cipher(root: impl Into<PathBuf>, cipher: Arc<dyn BlobCipher>) -> Self {
        Self {
            root: root.into(),
            cipher,
        }
    }

    /// `true` when stored bytes are actually encrypted.
    #[must_use]
    pub fn is_encrypting(&self) -> bool {
        self.cipher.is_encrypting()
    }

    fn blobs_dir(&self) -> PathBuf {
        self.root.join("blobs").join("sha256")
    }

    /// Location of a blob; rejects anything that is not a lowercase 64-char hex hash.
    pub fn blob_path(&self, hash: &str) -> Result<PathBuf> {
        if !is_valid_hash(hash) {
            return Err(StoreError::InvalidData(format!(
                "invalid blob hash: {hash}"
            )));
        }
        Ok(self.blobs_dir().join(&hash[..2]).join(hash))
    }

    /// Stores `data` and returns its hash; a no-op when the content is already present.
    pub fn put_blob(&self, data: &[u8]) -> Result<String> {
        let hash = sha256_hex(data);
        let path = self.blob_path(&hash)?;
        if path.is_file() {
            return Ok(hash);
        }
        let sealed = self.cipher.encrypt(data, hash.as_bytes())?;
        retry_io(|| write_atomic(&path, &sealed), RETRY_DELAY)?;
        Ok(hash)
    }

    /// Reads, decrypts and verifies a blob against its address.
    pub fn get_blob(&self, hash: &str) -> Result<Vec<u8>> {
        let path = self.blob_path(hash)?;
        let sealed = retry_io(|| fs::read(&path), RETRY_DELAY).map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                StoreError::NotFound {
                    entity: "blob",
                    id: hash.to_owned(),
                }
            } else {
                StoreError::Io(err)
            }
        })?;
        let plain = self.cipher.decrypt(&sealed, hash.as_bytes())?;
        if sha256_hex(&plain) != hash {
            return Err(StoreError::Corrupt(hash.to_owned()));
        }
        Ok(plain)
    }

    /// Removes a blob; deleting a missing blob is not an error.
    pub fn delete_blob(&self, hash: &str) -> Result<()> {
        let path = self.blob_path(hash)?;
        match retry_io(|| fs::remove_file(&path), RETRY_DELAY) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    /// Every well-formed blob file on disk (temporary files are skipped).
    pub(crate) fn list_blobs(&self) -> Result<Vec<BlobFile>> {
        let mut blobs = Vec::new();
        let Ok(shards) = fs::read_dir(self.blobs_dir()) else {
            return Ok(blobs);
        };
        for shard in shards {
            let shard = shard?.path();
            if !shard.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&shard)? {
                let entry = entry?;
                let name = entry.file_name();
                let Some(hash) = name.to_str().filter(|n| is_valid_hash(n)) else {
                    continue;
                };
                // A file removed since the listing is simply gone.
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                let modified_ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
                blobs.push(BlobFile {
                    hash: hash.to_owned(),
                    size_bytes: meta.len(),
                    modified_ms,
                });
            }
        }
        Ok(blobs)
    }

    /// Deletes leftover `*.tmp` files from interrupted writes. Run at startup, before
    /// any writer is active, since it cannot tell a stale file from one in progress.
    pub fn sweep_tmp(&self) -> Result<usize> {
        let mut removed = 0;
        let Ok(shards) = fs::read_dir(self.blobs_dir()) else {
            return Ok(0);
        };
        for shard in shards {
            let shard = shard?.path();
            if !shard.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&shard)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == TMP_SUFFIX) {
                    fs::remove_file(&path)?;
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }
}

impl BlobStore for FsBlobStore {
    fn put(&self, data: &[u8]) -> followgrid_domain::Result<String> {
        self.put_blob(data).map_err(DomainError::from)
    }

    fn get(&self, hash: &str) -> followgrid_domain::Result<Vec<u8>> {
        self.get_blob(hash).map_err(DomainError::from)
    }

    fn exists(&self, hash: &str) -> bool {
        self.blob_path(hash).is_ok_and(|p| p.is_file())
    }

    fn delete(&self, hash: &str) -> followgrid_domain::Result<()> {
        self.delete_blob(hash).map_err(DomainError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Not secure; only proves bytes on disk differ from plaintext and round-trip.
    struct XorCipher(u8);

    impl BlobCipher for XorCipher {
        fn encrypt(&self, plaintext: &[u8], _aad: &[u8]) -> followgrid_domain::Result<Vec<u8>> {
            Ok(plaintext.iter().map(|b| b ^ self.0).collect())
        }
        fn decrypt(&self, ciphertext: &[u8], aad: &[u8]) -> followgrid_domain::Result<Vec<u8>> {
            self.encrypt(ciphertext, aad)
        }
        fn is_encrypting(&self) -> bool {
            true
        }
    }

    struct FailingCipher;

    impl BlobCipher for FailingCipher {
        fn encrypt(&self, _: &[u8], _: &[u8]) -> followgrid_domain::Result<Vec<u8>> {
            Err(DomainError::Storage("no key".into()))
        }
        fn decrypt(&self, _: &[u8], _: &[u8]) -> followgrid_domain::Result<Vec<u8>> {
            Err(DomainError::Storage("no key".into()))
        }
        fn is_encrypting(&self) -> bool {
            true
        }
    }

    fn files_under(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    out.extend(files_under(&p));
                } else {
                    out.push(p);
                }
            }
        }
        out
    }

    #[test]
    fn hash_is_known_sha256() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn round_trip_layout_and_exists() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path());
        let hash = store.put(b"hello audio").unwrap();
        assert_eq!(hash, sha256_hex(b"hello audio"));
        let expected = dir.path().join("blobs/sha256").join(&hash[..2]).join(&hash);
        assert!(expected.is_file());
        assert!(store.exists(&hash));
        assert_eq!(store.get(&hash).unwrap(), b"hello audio");
        store.delete(&hash).unwrap();
        assert!(!store.exists(&hash));
        store.delete(&hash).unwrap();
        assert!(matches!(
            store.get_blob(&hash),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn dedupes_identical_content() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path());
        let a = store.put(b"same").unwrap();
        let b = store.put(b"same").unwrap();
        assert_eq!(a, b);
        assert_eq!(files_under(dir.path()).len(), 1);
    }

    #[test]
    fn rejects_malformed_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path());
        for bad in [
            "",
            "../../etc/passwd",
            &"A".repeat(64),
            &"g".repeat(64),
            &"a".repeat(63),
        ] {
            assert!(store.blob_path(bad).is_err(), "{bad}");
            assert!(!store.exists(bad));
        }
    }

    #[test]
    fn cipher_round_trip_encrypts_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::with_cipher(dir.path(), Arc::new(XorCipher(0x5a)));
        assert!(store.is_encrypting());
        let hash = store.put(b"secret audio").unwrap();
        // Address stays the plaintext hash, content on disk is not the plaintext.
        assert_eq!(hash, sha256_hex(b"secret audio"));
        let raw = fs::read(store.blob_path(&hash).unwrap()).unwrap();
        assert_ne!(raw, b"secret audio");
        assert_eq!(store.get(&hash).unwrap(), b"secret audio");

        // A store without the right cipher must detect it instead of returning garbage.
        let plain_view = FsBlobStore::new(dir.path());
        assert!(matches!(
            plain_view.get_blob(&hash),
            Err(StoreError::Corrupt(_))
        ));
    }

    #[test]
    fn failed_encrypt_leaves_no_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::with_cipher(dir.path(), Arc::new(FailingCipher));
        assert!(store.put(b"x").is_err());
        assert!(files_under(dir.path()).is_empty());
    }

    #[test]
    fn interrupted_write_is_invisible_and_swept() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path());
        let hash = sha256_hex(b"payload");
        let path = store.blob_path(&hash).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Simulates a crash after a partial tmp write: the final path must not exist.
        let stale = path.parent().unwrap().join(format!("{hash}.tmp"));
        fs::write(&stale, b"pay").unwrap();
        assert!(!store.exists(&hash));
        assert!(matches!(
            store.get_blob(&hash),
            Err(StoreError::NotFound { .. })
        ));

        assert_eq!(store.sweep_tmp().unwrap(), 1);
        assert!(!stale.exists());

        store.put(b"payload").unwrap();
        assert_eq!(store.get(&hash).unwrap(), b"payload");
        let leftovers = files_under(dir.path())
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == TMP_SUFFIX))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn failed_write_cleans_its_tmp_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("shard").join("blob");
        fs::create_dir_all(&target).unwrap(); // a directory in the way makes the rename fail
        assert!(write_atomic(&target, b"data").is_err());
        let tmp_files: Vec<_> = files_under(&dir.path().join("shard"));
        assert!(tmp_files.is_empty(), "{tmp_files:?}");
    }

    #[test]
    fn concurrent_puts_of_same_content_are_safe() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(FsBlobStore::new(dir.path()));
        let data = vec![7_u8; 64 * 1024];
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let store = Arc::clone(&store);
                let data = data.clone();
                thread::spawn(move || store.put(&data).unwrap())
            })
            .collect();
        let hashes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(hashes.windows(2).all(|w| w[0] == w[1]));
        assert_eq!(store.get(&hashes[0]).unwrap(), data);
        assert_eq!(files_under(dir.path()).len(), 1);
    }

    #[test]
    fn retries_transient_errors_only() {
        let calls = Cell::new(0);
        let ok = retry_io(
            || {
                calls.set(calls.get() + 1);
                if calls.get() < 3 {
                    Err(io::Error::from(ErrorKind::Interrupted))
                } else {
                    Ok(7)
                }
            },
            Duration::from_millis(1),
        );
        assert_eq!(ok.unwrap(), 7);
        assert_eq!(calls.get(), 3);

        calls.set(0);
        let always: io::Result<()> = retry_io(
            || {
                calls.set(calls.get() + 1);
                Err(io::Error::from(ErrorKind::TimedOut))
            },
            Duration::from_millis(1),
        );
        assert!(always.is_err());
        assert_eq!(calls.get(), 1 + RETRIES);

        calls.set(0);
        let fatal: io::Result<()> = retry_io(
            || {
                calls.set(calls.get() + 1);
                Err(io::Error::from(ErrorKind::NotFound))
            },
            Duration::from_millis(1),
        );
        assert!(fatal.is_err());
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn retries_lock_and_sharing_violations() {
        let denied = || io::Error::from(ErrorKind::PermissionDenied);
        // Windows ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
        let raw = |code| io::Error::from_raw_os_error(code);
        for make in [&denied as &dyn Fn() -> io::Error, &|| raw(32), &|| raw(33)] {
            let calls = Cell::new(0);
            let out: io::Result<()> = retry_io(
                || {
                    calls.set(calls.get() + 1);
                    Err(make())
                },
                Duration::from_millis(1),
            );
            assert!(out.is_err());
            assert_eq!(calls.get(), 1 + RETRIES);
        }
        assert!(!is_transient(&raw(2)));
    }

    #[test]
    fn temp_names_are_unique_and_carry_the_pid() {
        let names: std::collections::HashSet<_> = (0..100).map(|_| tmp_file_name("blob")).collect();
        assert_eq!(names.len(), 100);
        let pid = format!(".{:x}-", std::process::id());
        assert!(
            names
                .iter()
                .all(|n| n.contains(&pid) && n.ends_with(".tmp"))
        );
    }

    #[test]
    fn lists_only_well_formed_blob_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path());
        assert!(store.list_blobs().unwrap().is_empty());
        let hash = store.put(b"listed").unwrap();
        let shard = store
            .blob_path(&hash)
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        fs::write(shard.join(format!("{hash}.1.tmp")), b"partial").unwrap();
        fs::write(shard.join("not-a-hash"), b"x").unwrap();

        let listed = store.list_blobs().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].hash, hash);
        assert_eq!(listed[0].size_bytes, 6);
        assert!(listed[0].modified_ms > 0);
    }

    #[cfg(unix)]
    #[test]
    fn blob_files_and_directories_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::new(dir.path().join("data"));
        let path = store.blob_path(&store.put(b"private").unwrap()).unwrap();
        assert_eq!(mode(&path), 0o600);
        for ancestor in path.ancestors().skip(1).take(4) {
            assert_eq!(mode(ancestor), 0o700, "{}", ancestor.display());
        }
    }
}
