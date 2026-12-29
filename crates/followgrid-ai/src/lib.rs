//! AI provider adapters for Followgrid: Local Strict routing, local speech-to-text (sherpa-onnx)
//! and sentence embeddings (tract), an OpenAI-compatible BYOK client and model artifact
//! verification.

pub mod byok;
pub mod byok_stt;
pub mod catalog;
pub mod chunker;
pub mod e5;
pub mod embeddings;
pub mod error;
pub mod gemini_stt;
pub mod install;
pub mod models;
pub mod router;
pub mod stt;
pub mod summary;

pub use byok::{OpenAiCompatProvider, SecretProvider, list_models};
pub use byok_stt::{OpenAiCompatSttProvider, byok_stt_provider};
pub use catalog::{Catalog, CatalogEntry, CatalogFile, Family};
pub use chunker::{ChunkPlanner, FakeChunker, SherpaChunker, ensure_vad_file};
pub use e5::E5EmbeddingProvider;
pub use embeddings::MockEmbeddingProvider;
pub use error::AiError;
pub use gemini_stt::GeminiSttProvider;
pub use install::{InstallError, STAGING_DIR, Step, install_model, remove_model};
pub use models::{ModelError, ModelFile, ModelManifest, TrustAnchor, TrustedKey, VerifiedModel};
pub use router::{
    GuardedTransport, LlmRouter, NetworkGuard, ProviderRouter, Route, is_loopback_url,
};
pub use stt::{MockSttProvider, SherpaSttConfig, SherpaSttProvider, VadConfig};
pub use summary::{SummaryPrompt, build_prompt, parse_reply};
