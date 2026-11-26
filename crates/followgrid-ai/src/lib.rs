//! AI provider adapters for Followgrid: Local Strict routing, speech-to-text
//! and embedding skeletons, an OpenAI-compatible BYOK client and model
//! artifact verification.
//!
//! Native inference runtimes are not linked here; their adapters return
//! [`AiError::BackendNotLinked`] until a build wires them in.

pub mod byok;
pub mod embeddings;
pub mod error;
pub mod models;
pub mod router;
pub mod stt;

pub use byok::{OpenAiCompatProvider, SecretProvider};
pub use embeddings::{MockEmbeddingProvider, OnnxEmbeddingProvider};
pub use error::AiError;
pub use models::{ModelError, ModelFile, ModelManifest, TrustAnchor, TrustedKey, VerifiedModel};
pub use router::{GuardedTransport, LlmRouter, NetworkGuard, ProviderRouter, Route};
pub use stt::{MockSttProvider, SherpaSttConfig, SherpaSttProvider, VadConfig};
