//! Search over meetings for the desktop: full text, plus meaning when an embedder is installed.
//!
//! It only reads the store, so the daemon handle runs it on the caller's thread: embedding a
//! query and scanning the vectors must not hold up the loop that drains audio capture.

use crate::error::DaemonError;
use followgrid_domain::EmbeddingProvider;
use followgrid_protocol::{CommandReply, SearchHitDto};
use followgrid_store::{HitSource, SearchHit, StoreError, StoreHandle};
use std::sync::Arc;

const MAX_SEARCH_LIMIT: u32 = 200;

/// Full-text hits, merged with the passages nearest in meaning when an embedder is present.
/// A query that cannot be embedded or searched that way still gets the full-text hits.
fn hits(
    store: &StoreHandle,
    embedder: Option<&Arc<dyn EmbeddingProvider>>,
    query: &str,
    limit: u32,
) -> Result<Vec<SearchHit>, StoreError> {
    if let Some(embedder) = embedder
        && !query.trim().is_empty()
        && let Ok(vector) = embedder.embed_query(query)
        && let Ok(found) = store.search_hybrid(
            query,
            &vector,
            embedder.model(),
            embedder.min_similarity(),
            limit,
        )
    {
        return Ok(found);
    }
    store.search(query, limit)
}

pub(crate) fn search(
    store: &StoreHandle,
    embedder: Option<&Arc<dyn EmbeddingProvider>>,
    query: &str,
    limit: u32,
) -> Result<CommandReply, DaemonError> {
    let limit = limit.min(MAX_SEARCH_LIMIT);
    let mut dtos = Vec::new();
    for hit in hits(store, embedder, query, limit)? {
        let title = match store.get_meeting(&hit.meeting_id)? {
            Some(meeting) => meeting.title,
            None => hit.meeting_id.to_string(),
        };
        dtos.push(SearchHitDto {
            meeting_id: hit.meeting_id.to_string(),
            title,
            source_type: match hit.source {
                HitSource::Transcript => "transcript",
                HitSource::Note => "note",
                HitSource::Title => "title",
                HitSource::Semantic => "semantic",
            }
            .to_owned(),
            timestamp_ms: hit.timestamp_ms,
            snippet: hit.snippet,
        });
    }
    Ok(CommandReply::SearchHits(dtos))
}
