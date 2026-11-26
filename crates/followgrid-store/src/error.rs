//! Typed errors for the storage layer.

use followgrid_domain::DomainError;
use thiserror::Error;

/// Everything that can go wrong in the store.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// The database was migrated by a newer application; opening it would risk data loss.
    #[error(
        "database schema version {found} is newer than the supported version {supported}; \
         upgrade the application before opening this database"
    )]
    SchemaTooNew { found: u32, supported: u32 },
    /// A read-only open found a database that has not been migrated to this build's schema.
    #[error(
        "database schema version {found} is older than the required version {expected}; \
         start the application once to migrate it"
    )]
    SchemaTooOld { found: u32, expected: u32 },
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("{entity} not found: {id}")]
    NotFound { entity: &'static str, id: String },
    /// A row changed (or was in an unexpected state) between read and write.
    #[error("{entity} {id} was modified concurrently or is in an unexpected state")]
    Conflict { entity: &'static str, id: String },
    #[error("invalid data: {0}")]
    InvalidData(String),
    /// Stored bytes do not hash to their address.
    #[error("blob integrity check failed for {0}")]
    Corrupt(String),
    /// A write job panicked; its transaction was rolled back and the writer keeps serving.
    #[error("a store write job panicked: {0}")]
    WriterPanicked(String),
    /// The writer actor has been shut down.
    #[error("store is closed")]
    Closed,
}

/// Standard result of this crate.
pub type Result<T> = std::result::Result<T, StoreError>;

impl From<StoreError> for DomainError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Domain(inner) => inner,
            other => Self::Storage(other.to_string()),
        }
    }
}
