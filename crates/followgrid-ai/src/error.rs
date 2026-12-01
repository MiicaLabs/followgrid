//! Errors of the AI adapters and their mapping onto the domain error.

use followgrid_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AiError {
    /// The native runtime for this adapter is not part of the build.
    #[error("backend `{backend}` is not linked in this build")]
    BackendNotLinked { backend: &'static str },
    #[error("invalid configuration: {0}")]
    InvalidConfig(&'static str),
    /// A file the adapter needs is not in the verified model manifest.
    #[error("the model does not list the required file `{0}`")]
    MissingModelFile(&'static str),
    /// The native runtime refused to load or run the model.
    #[error("the speech runtime failed: {0}")]
    Runtime(&'static str),
    #[error("no API key available: {0}")]
    MissingSecret(String),
    #[error("provider rejected the credentials (HTTP {status})")]
    Unauthorized { status: u16 },
    #[error("provider rate limit reached")]
    RateLimited,
    #[error("provider returned HTTP {status}: {message}")]
    HttpStatus { status: u16, message: String },
    #[error("unexpected provider response: {0}")]
    BadResponse(String),
    #[error("no provider is available for this request")]
    NoProvider,
}

impl From<AiError> for DomainError {
    fn from(err: AiError) -> Self {
        DomainError::Provider(err.to_string())
    }
}
