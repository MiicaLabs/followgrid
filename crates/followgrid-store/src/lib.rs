//! Local persistence for Followgrid: SQLite (WAL, single-writer actor, FTS5) and a
//! content-addressed filesystem blob store with retention-driven garbage collection.
//!
//! Depends only on `followgrid-domain`; encryption and key handling are injected
//! through the `DbOpener` and `BlobCipher` ports.

pub mod actor;
pub mod blob;
pub mod connection;
pub mod error;
pub mod gc;
pub mod migrate;
mod private;
pub mod read_only;
pub mod repo;

#[cfg(test)]
mod testutil;

pub use actor::{StoreHandle, StoreOptions};
pub use blob::{FsBlobStore, sha256_hex};
pub use connection::PlainDbOpener;
pub use error::{Result, StoreError};
pub use gc::{Gc, GcReport};
pub use read_only::ReadOnlyStore;
pub use repo::actions::{ActionTransition, Approval};
pub use repo::audio::{AudioBlob, AudioCodec};
pub use repo::erase::ErasureReport;
pub use repo::meetings::MAX_PAGE_LIMIT;
pub use repo::outbox::{
    EnqueueOutcome, NewOutboxEntry, OutboxEntry, OutboxId, OutboxKind, OutboxState,
};
pub use repo::passages::{NewPassage, SemanticHit};
pub use repo::search::{HitSource, SearchHit};
pub use repo::settings::{AiSettings, AudioSettings};
pub use repo::summaries::StoredSummary;
pub use repo::transcription::ChannelProgress;
