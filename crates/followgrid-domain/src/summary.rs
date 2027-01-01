//! Structured post-call summary.

use serde::{Deserialize, Serialize};

/// What a summary entry points back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CitationKind {
    Segment,
    Note,
}

/// A transcript segment or note an entry comes from; `at_ms` is the segment's `start_ms`
/// or the note's `timestamp_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub kind: CitationKind,
    pub at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryItem {
    pub text: String,
    pub citations: Vec<Citation>,
    /// Written by the user as a marker in their notes, not by the model.
    #[serde(default)]
    pub noted: bool,
}

/// The four fixed sections of a summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeetingSummary {
    pub overview: String,
    pub decisions: Vec<SummaryItem>,
    pub action_items: Vec<SummaryItem>,
    pub open_questions: Vec<SummaryItem>,
}
