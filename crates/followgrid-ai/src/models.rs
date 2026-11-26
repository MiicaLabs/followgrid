//! Model artifact verification: SHA-256 integrity and Ed25519 detached
//! signatures over a manifest.

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use thiserror::Error;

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
    #[error("could not read the artifact: {0}")]
    Io(#[from] std::io::Error),
}

/// Lowercase hexadecimal encoding.
#[must_use]
pub fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    out
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_encode(&Sha256::digest(bytes))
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
    Ok(hex_encode(&hasher.finalize()))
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

/// Check `bytes` against a hex SHA-256 (case-insensitive).
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), ModelError> {
    check_digest(&sha256_hex(bytes), expected_hex)
}

/// Streaming variant of [`verify_sha256`].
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

/// Describes one model artifact; the signature covers [`Self::signing_payload`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    pub name: String,
    pub version: String,
    /// Lowercase hex SHA-256 of the artifact.
    pub sha256: String,
}

impl ModelManifest {
    /// Canonical bytes that get signed. Newline-separated fields are unambiguous
    /// as long as names and versions contain no newline.
    #[must_use]
    pub fn signing_payload(&self) -> Vec<u8> {
        format!(
            "followgrid-model-v1\n{}\n{}\n{}",
            self.name,
            self.version,
            self.sha256.to_ascii_lowercase()
        )
        .into_bytes()
    }

    /// Check the manifest signature, then stream the artifact against its digest.
    /// The signature goes first so unauthenticated manifests cost no file I/O.
    pub fn verify<R: Read>(
        &self,
        artifact: R,
        signature: &[u8],
        public_key: &[u8; 32],
    ) -> Result<(), ModelError> {
        verify_signature(public_key, &self.signing_payload(), signature)?;
        verify_sha256_reader(artifact, &self.sha256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Cursor;

    // SHA-256 of "abc".
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn manifest(sha256: &str) -> ModelManifest {
        ModelManifest {
            name: "embed-small".into(),
            version: "1.0.0".into(),
            sha256: sha256.into(),
        }
    }

    #[test]
    fn hashes_match_known_vector() {
        assert_eq!(sha256_hex(b"abc"), ABC);
        assert_eq!(sha256_hex_reader(Cursor::new(b"abc")).unwrap(), ABC);
        assert_eq!(hex_encode(&[0x00, 0xab, 0xff]), "00abff");
    }

    #[test]
    fn streaming_handles_multi_chunk_input() {
        let data = vec![0x5a_u8; 200_000];
        assert_eq!(
            sha256_hex_reader(Cursor::new(&data)).unwrap(),
            sha256_hex(&data)
        );
    }

    #[test]
    fn digest_verification() {
        assert!(verify_sha256(b"abc", ABC).is_ok());
        assert!(verify_sha256(b"abc", &ABC.to_ascii_uppercase()).is_ok());
        assert!(matches!(
            verify_sha256(b"abd", ABC),
            Err(ModelError::DigestMismatch)
        ));
        assert!(matches!(
            verify_sha256(b"abc", "abc"),
            Err(ModelError::InvalidDigest)
        ));
        assert!(matches!(
            verify_sha256_reader(Cursor::new(b"abd"), ABC),
            Err(ModelError::DigestMismatch)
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
        let sk = key();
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
    fn manifest_verifies_signature_and_artifact() {
        let sk = key();
        let pk = sk.verifying_key().to_bytes();
        let m = manifest(ABC);
        let sig = sk.sign(&m.signing_payload()).to_bytes();

        assert!(m.verify(Cursor::new(b"abc"), &sig, &pk).is_ok());
        assert!(matches!(
            m.verify(Cursor::new(b"tampered"), &sig, &pk),
            Err(ModelError::DigestMismatch)
        ));

        // A manifest edited after signing must be rejected before any hashing.
        let mut forged = m.clone();
        forged.version = "9.9.9".into();
        assert!(matches!(
            forged.verify(Cursor::new(b"abc"), &sig, &pk),
            Err(ModelError::SignatureMismatch)
        ));
    }

    #[test]
    fn manifest_serde_round_trip() {
        let m = manifest(ABC);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<ModelManifest>(&json).unwrap(), m);
    }
}
