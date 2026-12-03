//! Installs a catalog model: downloads its files into a staging directory, checks the signed
//! manifest there, then moves the directory into place with a single rename, so a model
//! directory is either absent or fully verified.
//!
//! A partial download stays in `<models>/staging/<id>/` and the next install resumes it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use followgrid_domain::{DomainError, NetworkTransport};
use thiserror::Error;

use crate::catalog::{CatalogEntry, CatalogFile};
use crate::models::{MANIFEST_FILE, ModelError, SIGNATURE_FILE, TrustAnchor, VerifiedModel};

/// Directory of partial downloads, next to the installed model directories.
pub const STAGING_DIR: &str = "staging";

/// Progress is reported at most once per this many bytes.
const REPORT_EVERY: u64 = 1024 * 1024;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("installation cancelled")]
    Cancelled,
    #[error("the server answered HTTP {0}")]
    Http(u16),
    #[error("{0}")]
    Network(String),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("could not write the model: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Bytes received so far across all files of the model, and the total expected.
    Downloading { done: u64, total: u64 },
    /// Every file is present; checking digests and the signature.
    Verifying,
}

struct Download<'a> {
    transport: &'a dyn NetworkTransport,
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(Step),
    total: u64,
    /// Bytes of the files already complete.
    done: u64,
    reported: u64,
}

impl Download<'_> {
    fn report(&mut self, in_file: u64) {
        let done = self.done + in_file;
        if done.abs_diff(self.reported) >= REPORT_EVERY || done == self.total {
            self.reported = done;
            (self.progress)(Step::Downloading {
                done,
                total: self.total,
            });
        }
    }

    /// Brings `path` to the size the catalog lists, resuming a partial file.
    fn fetch(&mut self, file: &CatalogFile, path: &Path) -> Result<(), InstallError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(InstallError::Cancelled);
        }
        let mut have = fs::metadata(path).map_or(0, |m| m.len());
        if have > file.size {
            fs::remove_file(path)?;
            have = 0;
        }
        if have < file.size {
            self.stream(file, path, have)?;
        }
        if fs::metadata(path).map_or(0, |m| m.len()) != file.size {
            let _ = fs::remove_file(path);
            return Err(ModelError::SizeMismatch(file.name.clone()).into());
        }
        self.done += file.size;
        Ok(())
    }

    fn stream(&mut self, file: &CatalogFile, path: &Path, start: u64) -> Result<(), InstallError> {
        let transport = self.transport;
        let mut out = None;
        let mut failure = None;
        let status = transport.download(&file.url, start, &mut |offset, chunk| {
            let step = if self.cancel.load(Ordering::Relaxed) {
                Err(InstallError::Cancelled)
            } else {
                write_chunk(&mut out, path, offset, chunk).map_err(InstallError::from)
            };
            if let Err(err) = step {
                failure = Some(err);
                return Err(DomainError::Network("download stopped".to_owned()));
            }
            self.report(offset + chunk.len() as u64);
            Ok(())
        });
        if let Some(err) = failure {
            return Err(err);
        }
        match status.map_err(|err| InstallError::Network(err.to_string()))? {
            200 | 206 => Ok(()),
            // The partial file is not a prefix the server accepts; start over next time.
            416 => {
                let _ = fs::remove_file(path);
                Err(InstallError::Http(416))
            }
            other => Err(InstallError::Http(other)),
        }
    }
}

/// Writes `chunk` at `offset`, creating the file on the first chunk. The first offset is
/// where the transport restarted, so a server that ignored `Range` rewrites from zero.
fn write_chunk(out: &mut Option<File>, path: &Path, offset: u64, chunk: &[u8]) -> io::Result<()> {
    let file = match out {
        Some(file) => file,
        None => {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            file.set_len(offset)?;
            file.seek(SeekFrom::Start(offset))?;
            out.insert(file)
        }
    };
    file.write_all(chunk)
}

fn remove_dir_if_exists(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Downloads `entry` into `<models_dir>/<id>/`. Stops between chunks once `cancel` is set,
/// keeping the partial files. Files that fail verification are deleted.
pub fn install_model(
    entry: &CatalogEntry,
    models_dir: &Path,
    transport: &dyn NetworkTransport,
    anchor: &TrustAnchor,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Step),
) -> Result<(), InstallError> {
    let manifest = entry.manifest();
    manifest.validate()?;
    let staging = models_dir.join(STAGING_DIR).join(&entry.id);
    fs::create_dir_all(&staging)?;

    let mut download = Download {
        transport,
        cancel,
        progress,
        total: entry.size(),
        done: 0,
        reported: 0,
    };
    for file in &entry.files {
        download.fetch(file, &staging.join(&file.name))?;
    }

    (download.progress)(Step::Verifying);
    let raw = serde_json::to_vec(&manifest)
        .map_err(|err| ModelError::InvalidManifest(err.to_string()))?;
    fs::write(staging.join(MANIFEST_FILE), raw)?;
    fs::write(staging.join(SIGNATURE_FILE), entry.signature_bytes()?)?;
    if let Err(err) = VerifiedModel::load_dir(&staging, anchor) {
        // A bad file left here would be resumed as complete and fail again.
        let _ = remove_dir_if_exists(&staging);
        return Err(err.into());
    }

    let target = models_dir.join(&entry.id);
    remove_dir_if_exists(&target)?;
    fs::rename(&staging, &target)?;
    Ok(())
}

/// Deletes the installed model and any partial download of it.
pub fn remove_model(entry: &CatalogEntry, models_dir: &Path) -> io::Result<()> {
    remove_dir_if_exists(&models_dir.join(&entry.id))?;
    remove_dir_if_exists(&models_dir.join(STAGING_DIR).join(&entry.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Family;
    use crate::models::{PRODUCTION_KEY_ID, TrustedKey, test_support::signing_key};
    use ed25519_dalek::Signer;
    use followgrid_domain::Result;
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::sync::Mutex;

    const MODEL: &[u8] = b"0123456789abcdef";
    const TOKENS: &[u8] = b"a b c";

    fn url(name: &str) -> String {
        format!("https://models.test/{name}")
    }

    fn entry(files: &[(&str, &[u8])]) -> CatalogEntry {
        let mut entry = CatalogEntry {
            id: "test-model".into(),
            family: Family::Stt,
            name: "Test model".into(),
            version: "v1".into(),
            min_ram_gb: 1,
            license: "MIT".into(),
            notice: String::new(),
            files: files
                .iter()
                .map(|(name, data)| CatalogFile {
                    name: (*name).into(),
                    size: data.len() as u64,
                    sha256: followgrid_domain::hex_lower(&Sha256::digest(data)),
                    url: url(name),
                })
                .collect(),
            signature: String::new(),
        };
        let signature = signing_key().sign(&entry.manifest().signing_payload());
        entry.signature = followgrid_domain::hex_lower(&signature.to_bytes());
        entry
    }

    fn anchor() -> TrustAnchor {
        TrustAnchor::with_keys(vec![TrustedKey {
            id: PRODUCTION_KEY_ID.into(),
            public_key: signing_key().verifying_key().to_bytes(),
            expires_at: None,
        }])
    }

    /// Serves bodies in 4-byte chunks and records `(url, start)` of each request.
    struct Fake<'a> {
        bodies: HashMap<String, Vec<u8>>,
        honour_range: bool,
        /// Set once the first chunk went out, like a user pressing cancel mid-download.
        cancel_after_first_chunk: Option<&'a AtomicBool>,
        calls: Mutex<Vec<(String, u64)>>,
    }

    impl<'a> Fake<'a> {
        fn serving(files: &[(&str, &[u8])]) -> Self {
            Self {
                bodies: files.iter().map(|(n, d)| (url(n), d.to_vec())).collect(),
                honour_range: true,
                cancel_after_first_chunk: None,
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<(String, u64)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl NetworkTransport for Fake<'_> {
        fn post_json(
            &self,
            _url: &str,
            _headers: &[(String, String)],
            _body: &str,
        ) -> Result<followgrid_domain::HttpResponse> {
            Err(DomainError::Network("not served".to_owned()))
        }

        fn download(
            &self,
            url: &str,
            start: u64,
            sink: &mut dyn FnMut(u64, &[u8]) -> Result<()>,
        ) -> Result<u16> {
            self.calls.lock().unwrap().push((url.to_owned(), start));
            let Some(body) = self.bodies.get(url) else {
                return Ok(404);
            };
            let (status, from) = if start > 0 && self.honour_range {
                (206, start as usize)
            } else {
                (200, 0)
            };
            for (i, chunk) in body[from..].chunks(4).enumerate() {
                sink((from + i * 4) as u64, chunk)?;
                if let Some(flag) = self.cancel_after_first_chunk {
                    flag.store(true, Ordering::Relaxed);
                }
            }
            Ok(status)
        }
    }

    fn install(
        entry: &CatalogEntry,
        dir: &Path,
        fake: &Fake,
        cancel: &AtomicBool,
    ) -> (std::result::Result<(), InstallError>, Vec<Step>) {
        let mut steps = Vec::new();
        let result = install_model(entry, dir, fake, &anchor(), cancel, &mut |s| steps.push(s));
        (result, steps)
    }

    fn files() -> [(&'static str, &'static [u8]); 2] {
        [("model.bin", MODEL), ("tokens.txt", TOKENS)]
    }

    #[test]
    fn a_clean_install_verifies_and_moves_the_directory_into_place() {
        let dir = tempfile::tempdir().unwrap();
        let (entry, fake) = (entry(&files()), Fake::serving(&files()));
        let (result, steps) = install(&entry, dir.path(), &fake, &AtomicBool::new(false));
        result.unwrap();

        let target = dir.path().join("test-model");
        assert_eq!(fs::read(target.join("model.bin")).unwrap(), MODEL);
        assert_eq!(fs::read(target.join("tokens.txt")).unwrap(), TOKENS);
        VerifiedModel::load_dir(&target, &anchor()).unwrap();
        assert!(!dir.path().join(STAGING_DIR).join("test-model").exists());
        let total = (MODEL.len() + TOKENS.len()) as u64;
        assert!(steps.contains(&Step::Downloading { done: total, total }));
        assert_eq!(steps.last(), Some(&Step::Verifying));
    }

    #[test]
    fn a_partial_file_is_resumed_with_a_range_start() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join(STAGING_DIR).join("test-model");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("model.bin"), &MODEL[..5]).unwrap();
        let (entry, fake) = (entry(&files()), Fake::serving(&files()));
        install(&entry, dir.path(), &fake, &AtomicBool::new(false))
            .0
            .unwrap();

        assert_eq!(fake.calls()[0], (url("model.bin"), 5));
        let installed = dir.path().join("test-model").join("model.bin");
        assert_eq!(fs::read(installed).unwrap(), MODEL);
    }

    #[test]
    fn a_server_that_ignores_range_rewrites_the_file_from_zero() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join(STAGING_DIR).join("test-model");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("model.bin"), &MODEL[..5]).unwrap();
        let (entry, mut fake) = (entry(&files()), Fake::serving(&files()));
        fake.honour_range = false;
        install(&entry, dir.path(), &fake, &AtomicBool::new(false))
            .0
            .unwrap();

        let installed = dir.path().join("test-model").join("model.bin");
        assert_eq!(fs::read(installed).unwrap(), MODEL);
    }

    #[test]
    fn a_complete_staged_file_is_not_downloaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join(STAGING_DIR).join("test-model");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("model.bin"), MODEL).unwrap();
        let (entry, fake) = (entry(&files()), Fake::serving(&files()));
        install(&entry, dir.path(), &fake, &AtomicBool::new(false))
            .0
            .unwrap();

        assert_eq!(fake.calls(), vec![(url("tokens.txt"), 0)]);
    }

    #[test]
    fn a_wrong_digest_installs_nothing_and_deletes_the_staged_files() {
        let dir = tempfile::tempdir().unwrap();
        let entry = entry(&files());
        let fake = Fake::serving(&[("model.bin", b"0123456789abcdeX"), ("tokens.txt", TOKENS)]);
        let (result, _) = install(&entry, dir.path(), &fake, &AtomicBool::new(false));

        assert!(matches!(
            result,
            Err(InstallError::Model(ModelError::DigestMismatch))
        ));
        assert!(!dir.path().join("test-model").exists());
        assert!(!dir.path().join(STAGING_DIR).join("test-model").exists());
    }

    #[test]
    fn a_wrong_size_installs_nothing_and_deletes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let entry = entry(&files());
        let fake = Fake::serving(&[("model.bin", &MODEL[..8]), ("tokens.txt", TOKENS)]);
        let (result, _) = install(&entry, dir.path(), &fake, &AtomicBool::new(false));

        assert!(matches!(
            result,
            Err(InstallError::Model(ModelError::SizeMismatch(name))) if name == "model.bin"
        ));
        assert!(!dir.path().join("test-model").exists());
        let staged = dir.path().join(STAGING_DIR).join("test-model");
        assert!(!staged.join("model.bin").exists());
    }

    #[test]
    fn a_signature_that_does_not_verify_installs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut entry = entry(&files());
        entry.signature = "00".repeat(64);
        let fake = Fake::serving(&files());
        let (result, _) = install(&entry, dir.path(), &fake, &AtomicBool::new(false));

        assert!(matches!(
            result,
            Err(InstallError::Model(ModelError::SignatureMismatch))
        ));
        assert!(!dir.path().join("test-model").exists());
    }

    #[test]
    fn cancelling_keeps_the_partial_file_for_a_later_resume() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let (entry, mut fake) = (entry(&files()), Fake::serving(&files()));
        fake.cancel_after_first_chunk = Some(&cancel);
        let (result, _) = install(&entry, dir.path(), &fake, &cancel);

        assert!(matches!(result, Err(InstallError::Cancelled)));
        let staged = dir.path().join(STAGING_DIR).join("test-model");
        assert_eq!(fs::read(staged.join("model.bin")).unwrap(), &MODEL[..4]);
        assert!(!dir.path().join("test-model").exists());
    }

    #[test]
    fn an_error_status_fails_the_install() {
        let dir = tempfile::tempdir().unwrap();
        let (entry, fake) = (entry(&files()), Fake::serving(&[]));
        let (result, _) = install(&entry, dir.path(), &fake, &AtomicBool::new(false));

        assert!(matches!(result, Err(InstallError::Http(404))));
    }

    #[test]
    fn removing_deletes_the_model_and_its_partial_download() {
        let dir = tempfile::tempdir().unwrap();
        let (entry, fake) = (entry(&files()), Fake::serving(&files()));
        install(&entry, dir.path(), &fake, &AtomicBool::new(false))
            .0
            .unwrap();
        let staged = dir.path().join(STAGING_DIR).join("test-model");
        fs::create_dir_all(&staged).unwrap();

        remove_model(&entry, dir.path()).unwrap();
        assert!(!dir.path().join("test-model").exists());
        assert!(!staged.exists());
        remove_model(&entry, dir.path()).unwrap();
    }
}
