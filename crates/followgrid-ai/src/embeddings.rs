//! Embedding adapters: an ONNX skeleton and a deterministic hash-based mock.

use crate::error::AiError;
use crate::models::VerifiedModel;
use followgrid_domain::{EmbeddingProvider, Result};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// Adapter for an ONNX sentence-embedding model. The ONNX runtime is not
/// linked in this build, so `embed` fails with [`AiError::BackendNotLinked`].
/// It can only be built from a [`VerifiedModel`].
#[derive(Debug)]
pub struct OnnxEmbeddingProvider {
    model: VerifiedModel,
    model_path: PathBuf,
    model_name: String,
    dimensions: usize,
}

impl OnnxEmbeddingProvider {
    pub const BACKEND: &'static str = "onnxruntime";

    /// `file` is the name of the `.onnx` file in the model's manifest.
    pub fn new(
        model: VerifiedModel,
        file: &str,
        dimensions: usize,
    ) -> std::result::Result<Self, AiError> {
        if dimensions == 0 {
            return Err(AiError::InvalidConfig("dimensions must be non-zero"));
        }
        let model_path = model.file_path(file).ok_or(AiError::InvalidConfig(
            "file is not listed in the model manifest",
        ))?;
        Ok(Self {
            model,
            model_path,
            model_name: format!("onnx:{file}"),
            dimensions,
        })
    }

    #[must_use]
    pub fn model(&self) -> &VerifiedModel {
        &self.model
    }

    #[must_use]
    pub fn model_path(&self) -> &std::path::Path {
        &self.model_path
    }
}

impl EmbeddingProvider for OnnxEmbeddingProvider {
    fn model(&self) -> &str {
        &self.model_name
    }

    fn dimensions(&self) -> usize {
        self.dimensions
    }

    fn embed(&self, _text: &str) -> Result<Vec<f32>> {
        Err(AiError::BackendNotLinked {
            backend: Self::BACKEND,
        }
        .into())
    }
}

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
    use crate::models::test_support::verified;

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

    #[test]
    fn onnx_reports_backend_not_linked() {
        let (dir, model) = verified(&[("e5.onnx", b"abc")]);
        let p = OnnxEmbeddingProvider::new(model.clone(), "e5.onnx", 384).unwrap();
        assert_eq!(p.dimensions(), 384);
        assert_eq!(EmbeddingProvider::model(&p), "onnx:e5.onnx");
        assert_eq!(p.model_path(), dir.path().join("e5.onnx"));
        assert!(p.embed("x").is_err());
        assert!(OnnxEmbeddingProvider::new(model, "e5.onnx", 0).is_err());
    }

    #[test]
    fn onnx_rejects_files_outside_the_manifest() {
        let (_dir, model) = verified(&[("e5.onnx", b"abc")]);
        assert!(OnnxEmbeddingProvider::new(model.clone(), "other.onnx", 8).is_err());
        assert!(OnnxEmbeddingProvider::new(model, "../e5.onnx", 8).is_err());
    }
}
