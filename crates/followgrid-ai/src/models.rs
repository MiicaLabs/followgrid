//! Model artifact verification: a signed manifest naming every file with its
//! size and SHA-256, checked against a [`TrustAnchor`] of Ed25519 keys.
//!
//! Inference adapters only accept a [`VerifiedModel`], which can be obtained
//! solely by passing [`VerifiedModel::verify`] (or [`VerifiedModel::load_dir`]).
//! The check happens once at load time; files are not re-hashed afterwards.
//!
//! [`TrustAnchor::production`] trusts the Followgrid model signing key; the
//! private half is kept outside the repository. [`TrustAnchor::default`] trusts
//! nothing and rejects every manifest.

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

/// Manifest and detached signature file names inside a model directory.
pub const MANIFEST_FILE: &str = "manifest.json";
pub const SIGNATURE_FILE: &str = "manifest.sig";

/// Id and public half of the key that signs the built-in catalog.
pub const PRODUCTION_KEY_ID: &str = "followgrid-model-1";
pub(crate) const PRODUCTION_PUBLIC_KEY: [u8; 32] = [
    0xe9, 0xc5, 0x63, 0xe2, 0x5c, 0x99, 0x67, 0x3d, 0x51, 0x08, 0xb4, 0x6b, 0x71, 0x65, 0x1c, 0x81,
    0x9d, 0x37, 0x1f, 0x21, 0xc4, 0xfe, 0x3e, 0x7c, 0x27, 0x01, 0xf3, 0xd6, 0xd5, 0x36, 0x41, 0x49,
];

/// Upper bound when reading `manifest.json`, so a hostile directory cannot exhaust memory.
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("expected digest is not 64 hexadecimal characters")]
    InvalidDigest,
    #[error("artifact digest does not match the expected value")]
    DigestMismatch,
    #[error("public key is not a valid Ed25519 key")]
    InvalidPublicKey,
    #[error("signature must be exactly 64 bytes")]
    InvalidSignature,
    #[error("signature verification failed")]
    SignatureMismatch,
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),
    #[error("manifest names unknown signing key `{0}`")]
    UnknownKey(String),
    #[error("signing key `{0}` has expired")]
    ExpiredKey(String),
    #[error("file `{0}` does not have the size listed in the manifest")]
    SizeMismatch(String),
    #[error("could not read the artifact: {0}")]
    Io(#[from] std::io::Error),
}

/// Hash a reader in fixed-size chunks so large model files are never held in memory.
pub fn sha256_hex_reader<R: Read>(mut reader: R) -> Result<String, ModelError> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(followgrid_domain::hex_lower(&hasher.finalize()))
}

/// Compares without short-circuiting on the first differing byte.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn check_digest(actual_hex: &str, expected_hex: &str) -> Result<(), ModelError> {
    let well_formed =
        expected_hex.len() == 64 && expected_hex.bytes().all(|b| b.is_ascii_hexdigit());
    if !well_formed {
        return Err(ModelError::InvalidDigest);
    }
    let expected = expected_hex.to_ascii_lowercase();
    if constant_time_eq(actual_hex.as_bytes(), expected.as_bytes()) {
        Ok(())
    } else {
        Err(ModelError::DigestMismatch)
    }
}

/// Check a stream against a hex SHA-256 (case-insensitive).
pub fn verify_sha256_reader<R: Read>(reader: R, expected_hex: &str) -> Result<(), ModelError> {
    check_digest(&sha256_hex_reader(reader)?, expected_hex)
}

/// Verify a detached Ed25519 signature. Uses strict verification, which also
/// rejects malleable signatures and weak keys.
pub fn verify_signature(
    public_key: &[u8; 32],
    message: &[u8],
    signature: &[u8],
) -> Result<(), ModelError> {
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| ModelError::InvalidPublicKey)?;
    let raw: &[u8; 64] = signature
        .try_into()
        .map_err(|_| ModelError::InvalidSignature)?;
    key.verify_strict(message, &Signature::from_bytes(raw))
        .map_err(|_| ModelError::SignatureMismatch)
}

/// One file of a model, with the size and digest the manifest promises.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFile {
    /// Plain file name inside the model directory; no path separators.
    pub name: String,
    pub size: u64,
    /// Hex SHA-256 of the file.
    pub sha256: String,
}

/// Describes a model; the signature covers [`Self::signing_payload`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    pub name: String,
    pub version: String,
    /// Id of the signing key in the [`TrustAnchor`], so keys can be rotated.
    pub key_id: String,
    pub files: Vec<ModelFile>,
}

/// Names, versions and key ids go into a newline-separated signing payload.
fn check_text(field: &str, value: &str) -> Result<(), ModelError> {
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(ModelError::InvalidManifest(format!(
            "{field} must be non-empty text without control characters"
        )));
    }
    Ok(())
}

fn check_file_name(name: &str) -> Result<(), ModelError> {
    check_text("file name", name)?;
    let traversal = matches!(name, "." | "..") || name.contains(['/', '\\', ':']);
    if traversal {
        return Err(ModelError::InvalidManifest(format!(
            "file name `{name}` is not a plain file name"
        )));
    }
    Ok(())
}

impl ModelManifest {
    /// Structural checks that need no key and no file I/O.
    pub fn validate(&self) -> Result<(), ModelError> {
        check_text("name", &self.name)?;
        check_text("version", &self.version)?;
        check_text("key id", &self.key_id)?;
        if self.files.is_empty() {
            return Err(ModelError::InvalidManifest("file list is empty".into()));
        }
        let mut seen = HashSet::new();
        for file in &self.files {
            check_file_name(&file.name)?;
            if !seen.insert(file.name.as_str()) {
                return Err(ModelError::InvalidManifest(format!(
                    "file `{}` is listed twice",
                    file.name
                )));
            }
            if file.size == 0 {
                return Err(ModelError::InvalidManifest(format!(
                    "file `{}` has size 0",
                    file.name
                )));
            }
            let hex = file.sha256.len() == 64 && file.sha256.bytes().all(|b| b.is_ascii_hexdigit());
            if !hex {
                return Err(ModelError::InvalidDigest);
            }
        }
        Ok(())
    }

    /// Canonical bytes that get signed. Fields are newline-separated and
    /// [`Self::validate`] rejects control characters, so the encoding is unambiguous.
    #[must_use]
    pub fn signing_payload(&self) -> Vec<u8> {
        let mut out = format!(
            "followgrid-model-v2\n{}\n{}\n{}",
            self.name, self.version, self.key_id
        );
        for f in &self.files {
            out.push_str(&format!(
                "\n{}\n{}\n{}",
                f.name,
                f.size,
                f.sha256.to_ascii_lowercase()
            ));
        }
        out.into_bytes()
    }
}

/// A public key trusted to sign manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub id: String,
    pub public_key: [u8; 32],
    /// Unix time (seconds) from which the key is no longer accepted; `None` never expires.
    pub expires_at: Option<u64>,
}

/// The signing keys this build trusts. Rotation works by listing the new key
/// next to the old one (optionally with an expiry) while manifests name the key
/// they were signed with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustAnchor {
    keys: Vec<TrustedKey>,
}

impl TrustAnchor {
    /// Trust exactly `keys`. The [`Default`] anchor trusts nothing.
    #[must_use]
    pub fn with_keys(keys: Vec<TrustedKey>) -> Self {
        Self { keys }
    }

    /// The anchor of released builds: the Followgrid model signing key.
    #[must_use]
    pub fn production() -> Self {
        Self::with_keys(vec![TrustedKey {
            id: PRODUCTION_KEY_ID.into(),
            public_key: PRODUCTION_PUBLIC_KEY,
            expires_at: None,
        }])
    }

    fn key(&self, id: &str, now_unix: u64) -> Result<&TrustedKey, ModelError> {
        let key = self
            .keys
            .iter()
            .find(|k| k.id == id)
            .ok_or_else(|| ModelError::UnknownKey(id.to_owned()))?;
        if key.expires_at.is_some_and(|t| now_unix >= t) {
            return Err(ModelError::ExpiredKey(id.to_owned()));
        }
        Ok(key)
    }
}

/// A model directory whose manifest signature and file contents were checked.
/// There is no other way to build one, so holding it proves verification ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedModel {
    manifest: ModelManifest,
    dir: PathBuf,
}

impl VerifiedModel {
    /// Validate `manifest`, check its signature against the key it names, then
    /// check size and digest of every listed file under `dir`. The signature goes
    /// first so unauthenticated manifests cost no file I/O.
    pub fn verify(
        manifest: ModelManifest,
        signature: &[u8],
        dir: impl Into<PathBuf>,
        anchor: &TrustAnchor,
        now_unix: u64,
    ) -> Result<Self, ModelError> {
        manifest.validate()?;
        let key = anchor.key(&manifest.key_id, now_unix)?;
        verify_signature(&key.public_key, &manifest.signing_payload(), signature)?;
        let dir = dir.into();
        for file in &manifest.files {
            let handle = File::open(dir.join(&file.name))?;
            if handle.metadata()?.len() != file.size {
                return Err(ModelError::SizeMismatch(file.name.clone()));
            }
            verify_sha256_reader(handle, &file.sha256)?;
        }
        Ok(Self { manifest, dir })
    }

    /// Verify the model in `dir`, reading [`MANIFEST_FILE`] and [`SIGNATURE_FILE`]
    /// from it, against the current time.
    pub fn load_dir(dir: &Path, anchor: &TrustAnchor) -> Result<Self, ModelError> {
        let mut raw = Vec::new();
        File::open(dir.join(MANIFEST_FILE))?
            .take(MAX_MANIFEST_BYTES)
            .read_to_end(&mut raw)?;
        let manifest: ModelManifest =
            serde_json::from_slice(&raw).map_err(|e| ModelError::InvalidManifest(e.to_string()))?;
        // A signature is 64 bytes; reading one more makes an oversized file fail the length check.
        let mut signature = Vec::new();
        File::open(dir.join(SIGNATURE_FILE))?
            .take(65)
            .read_to_end(&mut signature)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Self::verify(manifest, &signature, dir, anchor, now)
    }

    #[must_use]
    pub fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Path of a file listed in the manifest, or `None` for any other name.
    #[must_use]
    pub fn file_path(&self, name: &str) -> Option<PathBuf> {
        self.manifest
            .files
            .iter()
            .any(|f| f.name == name)
            .then(|| self.dir.join(name))
    }
}

/// Fixtures for tests of the adapters that require a [`VerifiedModel`].
#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    pub const KEY_ID: &str = "test-key-1";

    pub fn signing_key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    pub fn anchor() -> TrustAnchor {
        TrustAnchor::with_keys(vec![TrustedKey {
            id: KEY_ID.into(),
            public_key: signing_key().verifying_key().to_bytes(),
            expires_at: None,
        }])
    }

    pub fn manifest(files: &[(&str, &[u8])]) -> ModelManifest {
        ModelManifest {
            name: "test-model".into(),
            version: "1.0.0".into(),
            key_id: KEY_ID.into(),
            files: files
                .iter()
                .map(|(name, data)| ModelFile {
                    name: (*name).into(),
                    size: data.len() as u64,
                    sha256: followgrid_domain::hex_lower(&Sha256::digest(data)),
                })
                .collect(),
        }
    }

    pub fn sign(m: &ModelManifest) -> Vec<u8> {
        signing_key().sign(&m.signing_payload()).to_bytes().to_vec()
    }

    /// A verified model with the given files written to a temp directory.
    pub fn verified(files: &[(&str, &[u8])]) -> (tempfile::TempDir, VerifiedModel) {
        let dir = tempfile::tempdir().unwrap();
        for (name, data) in files {
            std::fs::write(dir.path().join(name), data).unwrap();
        }
        let m = manifest(files);
        let model = VerifiedModel::verify(m.clone(), &sign(&m), dir.path(), &anchor(), 0).unwrap();
        (dir, model)
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{KEY_ID, anchor, manifest, sign, signing_key, verified};
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Cursor;

    // SHA-256 of "abc".
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn production_anchor_trusts_only_its_key() {
        assert!(VerifyingKey::from_bytes(&PRODUCTION_PUBLIC_KEY).is_ok());
        let anchor = TrustAnchor::production();
        assert!(anchor.key(PRODUCTION_KEY_ID, 0).is_ok());
        assert!(anchor.key("other", 0).is_err());
        assert!(TrustAnchor::default().key(PRODUCTION_KEY_ID, 0).is_err());
    }

    #[test]
    fn hashes_match_known_vector() {
        assert_eq!(sha256_hex_reader(Cursor::new(b"abc")).unwrap(), ABC);
    }

    #[test]
    fn streaming_handles_multi_chunk_input() {
        let data = vec![0x5a_u8; 200_000];
        assert_eq!(
            sha256_hex_reader(Cursor::new(&data)).unwrap(),
            followgrid_domain::hex_lower(&Sha256::digest(&data))
        );
    }

    #[test]
    fn digest_verification() {
        assert!(verify_sha256_reader(Cursor::new(b"abc"), ABC).is_ok());
        assert!(verify_sha256_reader(Cursor::new(b"abc"), &ABC.to_ascii_uppercase()).is_ok());
        assert!(matches!(
            verify_sha256_reader(Cursor::new(b"abd"), ABC),
            Err(ModelError::DigestMismatch)
        ));
        assert!(matches!(
            verify_sha256_reader(Cursor::new(b"abc"), "abc"),
            Err(ModelError::InvalidDigest)
        ));
    }

    #[test]
    fn constant_time_eq_checks_length_and_content() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn signature_round_trip_and_tamper_detection() {
        let sk = signing_key();
        let pk = sk.verifying_key().to_bytes();
        let sig = sk.sign(b"payload").to_bytes();

        assert!(verify_signature(&pk, b"payload", &sig).is_ok());
        assert!(matches!(
            verify_signature(&pk, b"payload!", &sig),
            Err(ModelError::SignatureMismatch)
        ));
        assert!(matches!(
            verify_signature(&pk, b"payload", &sig[..63]),
            Err(ModelError::InvalidSignature)
        ));
        let other = SigningKey::from_bytes(&[9u8; 32])
            .verifying_key()
            .to_bytes();
        assert!(matches!(
            verify_signature(&other, b"payload", &sig),
            Err(ModelError::SignatureMismatch)
        ));
    }

    #[test]
    fn manifest_serde_round_trip() {
        let m = manifest(&[("model.onnx", b"abc")]);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<ModelManifest>(&json).unwrap(), m);
    }

    #[test]
    fn validate_accepts_a_well_formed_manifest() {
        assert!(
            manifest(&[("a.onnx", b"abc"), ("b.txt", b"x")])
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn validate_rejects_malformed_manifests() {
        let good = manifest(&[("a.onnx", b"abc")]);
        let mut cases = Vec::new();
        let mut m = good.clone();
        m.version.clear();
        cases.push(("empty version", m));
        let mut m = good.clone();
        m.version = "1\n2".into();
        cases.push(("newline in version", m));
        let mut m = good.clone();
        m.key_id.clear();
        cases.push(("empty key id", m));
        let mut m = good.clone();
        m.files.clear();
        cases.push(("no files", m));
        let mut m = good.clone();
        m.files[0].size = 0;
        cases.push(("zero size", m));
        let mut m = good.clone();
        m.files[0].sha256 = "abc".into();
        cases.push(("short digest", m));
        let mut m = good.clone();
        m.files[0].sha256 = "z".repeat(64);
        cases.push(("non-hex digest", m));
        let mut m = good.clone();
        m.files.push(m.files[0].clone());
        cases.push(("duplicate file", m));
        for bad in [
            "../evil",
            "/etc/passwd",
            "sub/a",
            "a\\b",
            "..",
            ".",
            "C:x",
            "",
        ] {
            let mut m = good.clone();
            m.files[0].name = bad.into();
            cases.push(("bad file name", m));
        }
        for (why, m) in cases {
            assert!(m.validate().is_err(), "{why}: {m:?}");
        }
    }

    #[test]
    fn verifies_signature_and_every_file() {
        let (_dir, model) = verified(&[("a.onnx", b"abc"), ("tokens.txt", b"hello")]);
        assert_eq!(model.manifest().files.len(), 2);
        assert!(model.file_path("a.onnx").unwrap().is_file());
        assert_eq!(model.file_path("other"), None);
    }

    #[test]
    fn tampered_file_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.onnx"), b"abc").unwrap();
        let m = manifest(&[("a.onnx", b"abc")]);
        let sig = sign(&m);

        // Same length, different content: caught by the digest.
        std::fs::write(dir.path().join("a.onnx"), b"abd").unwrap();
        let err = VerifiedModel::verify(m.clone(), &sig, dir.path(), &anchor(), 0).unwrap_err();
        assert!(matches!(err, ModelError::DigestMismatch));

        // Different length: caught by the size check.
        std::fs::write(dir.path().join("a.onnx"), b"abcd").unwrap();
        let err = VerifiedModel::verify(m, &sig, dir.path(), &anchor(), 0).unwrap_err();
        assert!(matches!(err, ModelError::SizeMismatch(_)));
    }

    #[test]
    fn manifest_edited_after_signing_is_rejected_before_file_io() {
        let m = manifest(&[("a.onnx", b"abc")]);
        let sig = sign(&m);
        let mut forged = m;
        forged.version = "9.9.9".into();
        // The directory does not exist: a signature failure must come first.
        let err = VerifiedModel::verify(forged, &sig, "/nonexistent", &anchor(), 0).unwrap_err();
        assert!(matches!(err, ModelError::SignatureMismatch));
    }

    #[test]
    fn signature_from_the_wrong_key_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.onnx"), b"abc").unwrap();
        let m = manifest(&[("a.onnx", b"abc")]);
        let sig = SigningKey::from_bytes(&[9u8; 32])
            .sign(&m.signing_payload())
            .to_bytes();
        let err = VerifiedModel::verify(m, &sig, dir.path(), &anchor(), 0).unwrap_err();
        assert!(matches!(err, ModelError::SignatureMismatch));
    }

    #[test]
    fn empty_anchor_rejects_every_manifest() {
        let m = manifest(&[("a.onnx", b"abc")]);
        let sig = sign(&m);
        let err = VerifiedModel::verify(m, &sig, "/x", &TrustAnchor::default(), 0).unwrap_err();
        assert!(matches!(err, ModelError::UnknownKey(_)));
    }

    #[test]
    fn rotated_key_is_selected_by_id_and_expired_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.onnx"), b"abc").unwrap();
        let new_sk = SigningKey::from_bytes(&[11u8; 32]);
        let anchor = TrustAnchor::with_keys(vec![
            TrustedKey {
                id: KEY_ID.into(),
                public_key: signing_key().verifying_key().to_bytes(),
                expires_at: Some(1_000),
            },
            TrustedKey {
                id: "test-key-2".into(),
                public_key: new_sk.verifying_key().to_bytes(),
                expires_at: None,
            },
        ]);

        // Signed with the old key: fine before expiry, refused after.
        let old = manifest(&[("a.onnx", b"abc")]);
        let old_sig = sign(&old);
        assert!(VerifiedModel::verify(old.clone(), &old_sig, dir.path(), &anchor, 999).is_ok());
        let err = VerifiedModel::verify(old, &old_sig, dir.path(), &anchor, 1_000).unwrap_err();
        assert!(matches!(err, ModelError::ExpiredKey(id) if id == KEY_ID));

        // Signed with the new key and naming it: fine after the old key expired.
        let mut new = manifest(&[("a.onnx", b"abc")]);
        new.key_id = "test-key-2".into();
        let new_sig = new_sk.sign(&new.signing_payload()).to_bytes();
        assert!(VerifiedModel::verify(new.clone(), &new_sig, dir.path(), &anchor, 5_000).is_ok());

        // Naming the new key but signing with the old one is a signature failure.
        let mut mixed = new;
        mixed.key_id = "test-key-2".into();
        let err = VerifiedModel::verify(mixed.clone(), &sign(&mixed), dir.path(), &anchor, 0)
            .unwrap_err();
        assert!(matches!(err, ModelError::SignatureMismatch));
    }

    #[test]
    fn path_traversal_names_never_reach_the_filesystem() {
        let outer = tempfile::tempdir().unwrap();
        std::fs::write(outer.path().join("secret.bin"), b"abc").unwrap();
        let inner = outer.path().join("model");
        std::fs::create_dir(&inner).unwrap();
        let mut m = manifest(&[("secret.bin", b"abc")]);
        m.files[0].name = "../secret.bin".into();
        let err = VerifiedModel::verify(m.clone(), &sign(&m), &inner, &anchor(), 0).unwrap_err();
        assert!(matches!(err, ModelError::InvalidManifest(_)));
    }

    #[test]
    fn load_dir_reads_manifest_and_signature_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.onnx"), b"abc").unwrap();
        let m = manifest(&[("a.onnx", b"abc")]);
        std::fs::write(
            dir.path().join(MANIFEST_FILE),
            serde_json::to_vec(&m).unwrap(),
        )
        .unwrap();
        std::fs::write(dir.path().join(SIGNATURE_FILE), sign(&m)).unwrap();

        assert!(VerifiedModel::load_dir(dir.path(), &anchor()).is_ok());
        assert!(matches!(
            VerifiedModel::load_dir(dir.path(), &TrustAnchor::default()),
            Err(ModelError::UnknownKey(_))
        ));
        std::fs::write(dir.path().join(SIGNATURE_FILE), [0u8; 200]).unwrap();
        assert!(matches!(
            VerifiedModel::load_dir(dir.path(), &anchor()),
            Err(ModelError::InvalidSignature)
        ));
        assert!(matches!(
            VerifiedModel::load_dir(Path::new("/nonexistent"), &anchor()),
            Err(ModelError::Io(_))
        ));
    }
}
