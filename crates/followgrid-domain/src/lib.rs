//! Cœur métier pur de Followgrid : aucune dépendance OS, UI, base de données ou réseau.

pub mod action;
pub mod ai;
pub mod error;
pub mod hex;
pub mod ids;
pub mod markdown;
pub mod meeting;
pub mod passages;
pub mod pdf;
pub mod ports;
pub mod retention;
pub mod summary;

pub use action::{ActionCard, ActionKind, ActionOrigin, ActionState, ApprovalSource};
pub use ai::{SpeechEngine, SummaryEngine, SummaryLanguage, validate_base_url, validate_model};
pub use error::{DomainError, Result};
pub use hex::hex_lower;
pub use ids::{ActionCardId, MeetingId};
pub use markdown::{
    Block, ExportLanguage, ExportOptions, Item, Line, LineKind, build_document, export_file_name,
    export_file_name_as, lines_of, markdown_of, render_markdown, render_markdown_with,
};
pub use meeting::{
    AudioSource, HybridNote, Meeting, MeetingStatus, SummaryFailure, SummaryState,
    TranscriptSegment, TranscriptState,
};
pub use passages::{MAX_GAP_MS, MAX_PASSAGE_CHARS, Passage, passages};
pub use pdf::{pdf_of, pdf_text};
pub use ports::{
    BlobCipher, BlobStore, Chunk, Chunker, Clock, DbOpener, EmbeddingProvider, HttpResponse,
    LlmProvider, NetworkTransport, NoopBlobCipher, PolicyProvider, SampleReader, SttProvider,
    SttRequest, SyncTransport, SystemClock,
};
pub use retention::RetentionPolicy;
pub use summary::{Citation, CitationKind, MeetingSummary, SummaryItem};
