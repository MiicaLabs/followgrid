//! AI provider adapters for Followgrid: Local Strict routing, speech-to-text
//! and embedding skeletons, an OpenAI-compatible BYOK client and model
//! artifact verification.
//!
//! The sherpa-onnx speech runtime is linked; the ONNX embedding runtime is not, and its
//! adapter returns [`AiError::BackendNotLinked`] until a build wires it in.

pub mod byok;
pub mod byok_stt;
pub mod embeddings;
pub mod error;
pub mod models;
pub mod router;
pub mod stt;
pub mod summary;

pub use byok::{OpenAiCompatProvider, SecretProvider};
pub use byok_stt::OpenAiCompatSttProvider;
pub use embeddings::{MockEmbeddingProvider, OnnxEmbeddingProvider};
pub use error::AiError;
pub use models::{ModelError, ModelFile, ModelManifest, TrustAnchor, TrustedKey, VerifiedModel};
pub use router::{
    GuardedTransport, LlmRouter, NetworkGuard, ProviderRouter, Route, is_loopback_url,
};
pub use stt::{MockSttProvider, SherpaSttConfig, SherpaSttProvider, VadConfig};
pub use summary::{SummaryPrompt, build_prompt, parse_reply};
