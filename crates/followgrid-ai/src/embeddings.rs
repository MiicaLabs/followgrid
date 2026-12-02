//! A deterministic hash-based embedder for tests; the real one is [`crate::e5`].

use crate::error::AiError;
use followgrid_domain::{EmbeddingProvider, Result};
use sha2::{Digest, Sha256};

/// Maps text to a unit-length vector derived from SHA-256, so equal inputs
/// always give equal vectors and different inputs almost surely differ.
#[derive(Debug, Clone, Copy)]
pub struct MockEmbeddingProvider {
    dimensions: usize,
}

impl MockEmbeddingProvider {
    pub fn new(dimensions: usize) -> std::result::Result<Self, AiError> {
        if dimensions == 0 {
            return Err(AiError::InvalidConfig("dimensions must be non-zero"));
        }
        Ok(Self { dimensions })
    }
}

impl EmbeddingProvider for MockEmbeddingProvider {
    fn model(&self) -> &str {
        "mock-sha256"
    }

    fn dimensions(&self) -> usize {
        self.dimensions
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let mut v: Vec<f32> = (0..self.dimensions as u32)
            .map(|i| {
                let mut h = Sha256::new();
                h.update(i.to_le_bytes());
                h.update(text.as_bytes());
                let d = h.finalize();
                let n = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                (f64::from(n) / f64::from(u32::MAX) * 2.0 - 1.0) as f32
            })
            .collect();
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for x in &mut v {
                *x /= norm;
            }
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_is_deterministic_and_normalised() {
        let p = MockEmbeddingProvider::new(32).unwrap();
        let a = p.embed("budget review").unwrap();
        assert_eq!(a, p.embed("budget review").unwrap());
        assert_ne!(a, p.embed("roadmap").unwrap());
        assert_eq!(a.len(), 32);
        assert_eq!(p.model(), "mock-sha256");
        // A query is embedded like a passage unless a model says otherwise, and nothing is
        // filtered out by default.
        assert_eq!(p.embed_query("budget review").unwrap(), a);
        assert_eq!(p.min_similarity(), 0.0);
        let norm: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
    }
}
