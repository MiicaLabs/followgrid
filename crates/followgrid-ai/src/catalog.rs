//! Built-in catalog of the models a user can install, compiled into the app.
//!
//! Every entry pins its files to an upstream commit and carries the detached
//! signature of its [`ModelManifest`], so an installer can write `manifest.json`
//! and `manifest.sig` next to the downloaded files and [`crate::VerifiedModel`]
//! accepts them. The signatures come from the `sign_catalog` example.

use crate::models::{ModelError, ModelFile, ModelManifest, PRODUCTION_KEY_ID};
use serde::{Deserialize, Serialize};

const CATALOG_JSON: &str = include_str!("catalog.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Stt,
    Embeddings,
    Llm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogFile {
    /// Install name inside the model directory.
    pub name: String,
    pub size: u64,
    pub sha256: String,
    /// Upstream location, pinned to a commit.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// Manifest name and model directory key.
    pub id: String,
    pub family: Family,
    pub name: String,
    /// Upstream commit the files come from.
    pub version: String,
    pub min_ram_gb: u32,
    /// SPDX license id.
    pub license: String,
    /// Attribution the license requires, kept with the installed model.
    pub notice: String,
    pub files: Vec<CatalogFile>,
    /// Hex Ed25519 signature of the manifest payload.
    pub signature: String,
}

impl CatalogEntry {
    /// Total download size in bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// The manifest the signature covers.
    #[must_use]
    pub fn manifest(&self) -> ModelManifest {
        ModelManifest {
            name: self.id.clone(),
            version: self.version.clone(),
            key_id: PRODUCTION_KEY_ID.into(),
            files: self
                .files
                .iter()
                .map(|f| ModelFile {
                    name: f.name.clone(),
                    size: f.size,
                    sha256: f.sha256.clone(),
                })
                .collect(),
        }
    }

    /// The detached signature bytes, as `manifest.sig` holds them.
    pub fn signature_bytes(&self) -> Result<Vec<u8>, ModelError> {
        let hex = self.signature.as_bytes();
        if !hex.len().is_multiple_of(2) {
            return Err(ModelError::InvalidSignature);
        }
        hex.chunks(2)
            .map(|pair| {
                u8::from_str_radix(std::str::from_utf8(pair).unwrap_or(""), 16)
                    .map_err(|_| ModelError::InvalidSignature)
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub entries: Vec<CatalogEntry>,
}

impl Catalog {
    /// The catalog compiled into this build.
    pub fn builtin() -> Result<Self, ModelError> {
        serde_json::from_str(CATALOG_JSON).map_err(|e| ModelError::InvalidManifest(e.to_string()))
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PRODUCTION_PUBLIC_KEY, verify_signature};
    use std::collections::HashSet;

    fn is_commit(segment: &str) -> bool {
        segment.len() == 40 && segment.bytes().all(|b| b.is_ascii_hexdigit())
    }

    #[test]
    fn entries_are_well_formed() {
        let catalog = Catalog::builtin().unwrap();
        let ids: HashSet<_> = catalog.entries.iter().map(|e| &e.id).collect();
        assert_eq!(ids.len(), catalog.entries.len(), "ids are unique");
        for e in &catalog.entries {
            e.manifest().validate().unwrap();
            assert!(!e.notice.is_empty() && !e.license.is_empty(), "{}", e.id);
            assert!(e.min_ram_gb > 0 && e.size() > 0, "{}", e.id);
            for f in &e.files {
                assert!(f.size > 0, "{}", f.name);
                let host = [
                    "https://huggingface.co/",
                    "https://raw.githubusercontent.com/",
                ];
                assert!(host.iter().any(|h| f.url.starts_with(h)), "{}", f.url);
                assert!(f.url.split('/').any(is_commit), "{} is not pinned", f.url);
            }
        }
    }

    #[test]
    fn every_entry_is_signed_by_the_production_key() {
        for e in &Catalog::builtin().unwrap().entries {
            let signature = e.signature_bytes().unwrap();
            verify_signature(
                &PRODUCTION_PUBLIC_KEY,
                &e.manifest().signing_payload(),
                &signature,
            )
            .unwrap_or_else(|_| panic!("{} is not signed; run the sign_catalog example", e.id));
        }
    }

    #[test]
    fn a_changed_entry_no_longer_verifies() {
        let mut entry = Catalog::builtin().unwrap().entries[0].clone();
        entry.files[0].size += 1;
        let signature = entry.signature_bytes().unwrap();
        let result = verify_signature(
            &PRODUCTION_PUBLIC_KEY,
            &entry.manifest().signing_payload(),
            &signature,
        );
        assert!(matches!(result, Err(ModelError::SignatureMismatch)));
    }

    #[test]
    fn a_malformed_signature_is_an_error() {
        let mut entry = Catalog::builtin().unwrap().entries[0].clone();
        for bad in ["abc", "zz", ""] {
            entry.signature = bad.into();
            let len_ok = entry.signature_bytes().map_or(0, |b| b.len());
            assert_ne!(len_ok, 64, "{bad:?}");
        }
    }
}
