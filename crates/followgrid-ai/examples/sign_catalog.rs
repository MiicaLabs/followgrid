//! Rewrites the signatures of `src/catalog.json` from the model signing key.
//!
//! `FOLLOWGRID_MODEL_SIGNING_KEY` holds the 32-byte Ed25519 seed as 64 hex characters:
//! `FOLLOWGRID_MODEL_SIGNING_KEY=$(openssl pkey -in key.pem -outform DER | tail -c 32 | xxd -p -c 64) \
//!  cargo run -p followgrid-ai --example sign_catalog`
//! Run it after any change to a catalog entry; Ed25519 signatures are deterministic, so an
//! unchanged catalog is rewritten byte for byte.

use ed25519_dalek::{Signer, SigningKey};
use followgrid_ai::Catalog;
use followgrid_domain::hex_lower;

const CATALOG_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/catalog.json");

fn seed_from_env() -> Result<[u8; 32], String> {
    let hex = std::env::var("FOLLOWGRID_MODEL_SIGNING_KEY")
        .map_err(|_| "FOLLOWGRID_MODEL_SIGNING_KEY is not set")?;
    let bytes = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2).unwrap_or(""), 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| "FOLLOWGRID_MODEL_SIGNING_KEY is not hexadecimal")?;
    bytes
        .try_into()
        .map_err(|_| "FOLLOWGRID_MODEL_SIGNING_KEY must be 64 hex characters".to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = SigningKey::from_bytes(&seed_from_env()?);
    let mut catalog: Catalog = serde_json::from_str(&std::fs::read_to_string(CATALOG_PATH)?)?;
    for entry in &mut catalog.entries {
        let signature = key.sign(&entry.manifest().signing_payload());
        entry.signature = hex_lower(&signature.to_bytes());
    }
    std::fs::write(CATALOG_PATH, serde_json::to_string_pretty(&catalog)? + "\n")?;
    println!("signed {} entries", catalog.entries.len());
    Ok(())
}
