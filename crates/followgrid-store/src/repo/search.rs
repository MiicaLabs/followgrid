//! Full-text search over transcript segments and notes (FTS5, BM25 ranking).
//!
//! The two sources live in separate FTS indexes, so their raw BM25 scores come from
//! different corpora (different document counts and term frequencies) and cannot be
//! compared. Each source is ranked on its own and the lists are merged with
//! reciprocal rank fusion, which uses positions only.

use crate::actor::StoreHandle;
use crate::error::Result;
use crate::read_only::ReadOnlyStore;
use followgrid_domain::MeetingId;
use rusqlite::{Connection, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitSource {
    Transcript,
    Note,
}

/// One search result, ready to deep-link at `timestamp_ms`.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub meeting_id: MeetingId,
    pub source: HitSource,
    /// Matching text with matches wrapped in `[` `]`.
    pub snippet: String,
    pub timestamp_ms: i64,
    /// BM25 score within the hit's own source; lower is more relevant. Not comparable
    /// across sources: the order of the returned hits comes from rank fusion.
    pub rank: f64,
}

/// Turns free text into an FTS5 query: every word becomes a quoted literal, so user
/// input can never be parsed as FTS syntax. Returns `None` when nothing searchable remains.
fn to_match_expression(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|w| w.replace('"', ""))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("\"{w}\""))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// Damping constant of reciprocal rank fusion; 60 is the value from the original paper.
const RRF_K: f64 = 60.0;

const TRANSCRIPT_SQL: &str = "SELECT s.meeting_id, snippet(transcript_fts, 0, '[', ']', '…', 12),
            s.start_ms, bm25(transcript_fts) AS score
     FROM transcript_fts JOIN transcript_segments s ON s.id = transcript_fts.rowid
     WHERE transcript_fts MATCH ?1 ORDER BY score, s.meeting_id, s.start_ms LIMIT ?2";

const NOTES_SQL: &str = "SELECT n.meeting_id, snippet(notes_fts, 0, '[', ']', '…', 12),
            n.timestamp_ms, bm25(notes_fts) AS score
     FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
     WHERE notes_fts MATCH ?1 ORDER BY score, n.meeting_id, n.timestamp_ms LIMIT ?2";

/// The best `limit` hits of one source, best first.
fn search_source(
    conn: &Connection,
    sql: &str,
    source: HitSource,
    expr: &str,
    limit: u32,
) -> Result<Vec<SearchHit>> {
    let rows = conn
        .prepare_cached(sql)?
        .query_map(params![expr, limit], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, f64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(meeting_id, snippet, timestamp_ms, rank)| {
            Ok(SearchHit {
                meeting_id: MeetingId::new(meeting_id)?,
                source,
                snippet,
                timestamp_ms,
                rank,
            })
        })
        .collect()
}

/// Reciprocal rank fusion: a hit scores `1 / (K + position)` in its source list, so the
/// best hit of each source competes on equal terms; ties go to transcripts.
fn fuse(transcript: Vec<SearchHit>, notes: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    let scored = |hits: Vec<SearchHit>| {
        hits.into_iter()
            .enumerate()
            .map(|(i, hit)| (1.0 / (RRF_K + (i + 1) as f64), hit))
            .collect::<Vec<_>>()
    };
    let mut all = scored(transcript);
    all.extend(scored(notes));
    // Stable sort: equal scores keep the transcript-then-notes order.
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|(_, hit)| hit).take(limit).collect()
}

fn search(conn: &Connection, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
    let Some(expr) = to_match_expression(query) else {
        return Ok(Vec::new());
    };
    let transcript = search_source(conn, TRANSCRIPT_SQL, HitSource::Transcript, &expr, limit)?;
    let notes = search_source(conn, NOTES_SQL, HitSource::Note, &expr, limit)?;
    Ok(fuse(transcript, notes, limit as usize))
}

/// The best `limit` note hits only, for callers that must not see transcript positions.
fn search_notes(conn: &Connection, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
    let Some(expr) = to_match_expression(query) else {
        return Ok(Vec::new());
    };
    search_source(conn, NOTES_SQL, HitSource::Note, &expr, limit)
}

impl StoreHandle {
    /// Searches transcripts and notes; all words must match. Best hits first, with the
    /// two sources merged by rank (see the module docs).
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search(c, query, limit))
    }
}

impl ReadOnlyStore {
    /// Same as [`StoreHandle::search`].
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search(c, query, limit))
    }

    /// Searches notes only; the full `limit` of note hits, never transcript hits.
    pub fn search_notes(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search_notes(c, query, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::{AudioSource, HybridNote, RetentionPolicy, TranscriptSegment};

    #[test]
    fn match_expression_neutralizes_syntax() {
        assert_eq!(to_match_expression("  "), None);
        assert_eq!(to_match_expression("\" * -"), None);
        assert_eq!(
            to_match_expression("budget OR \"q3\"").as_deref(),
            Some("\"budget\" \"OR\" \"q3\"")
        );
    }

    #[test]
    fn finds_transcript_and_notes_with_timestamps() {
        let (_dir, store, _clock) = store();
        let m1 = meeting("m1", 0, RetentionPolicy::Keep);
        let m2 = meeting("m2", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m1).unwrap();
        store.upsert_meeting(&m2).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(
                    m1.id.clone(),
                    AudioSource::Mic,
                    12_000,
                    15_000,
                    "We should review the budget tomorrow",
                    None,
                )
                .unwrap(),
                TranscriptSegment::new(
                    m1.id.clone(),
                    AudioSource::System,
                    20_000,
                    22_000,
                    "Unrelated chatter",
                    None,
                )
                .unwrap(),
            ])
            .unwrap();
        store
            .upsert_note(
                &HybridNote::new(m2.id.clone(), 7_000, "{}", "Budget approved by finance").unwrap(),
            )
            .unwrap();

        let hits = store.search("budget", 10).unwrap();
        assert_eq!(hits.len(), 2);
        let transcript = hits
            .iter()
            .find(|h| h.source == HitSource::Transcript)
            .unwrap();
        assert_eq!(transcript.meeting_id, m1.id);
        assert_eq!(transcript.timestamp_ms, 12_000);
        assert!(transcript.snippet.contains("[budget]"));
        let note = hits.iter().find(|h| h.source == HitSource::Note).unwrap();
        assert_eq!(
            (note.meeting_id.clone(), note.timestamp_ms),
            (m2.id.clone(), 7_000)
        );

        // Case-insensitive, all words must match, hostile input is harmless.
        assert_eq!(store.search("BUDGET tomorrow", 10).unwrap().len(), 1);
        assert!(store.search("budget chatter", 10).unwrap().is_empty());
        assert!(store.search("\"unbalanced AND (", 10).unwrap().is_empty());
        assert!(store.search("", 10).unwrap().is_empty());
        assert_eq!(store.search("budget", 1).unwrap().len(), 1);
    }

    #[test]
    fn sources_are_fused_by_rank_not_by_raw_score() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let segment = |start, text: &str| {
            TranscriptSegment::new(m.id.clone(), AudioSource::Mic, start, start + 1, text, None)
                .unwrap()
        };
        // The term is rare in the transcript index (strong BM25 score) but the only
        // document of the notes index (score near zero): raw scores would bury the note.
        let mut segments: Vec<_> = (0..12).map(|i| segment(i, "filler words")).collect();
        segments.extend((20..23).map(|i| segment(i, "quarterly budget")));
        store.insert_segments(segments).unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 5, "{}", "budget note").unwrap())
            .unwrap();

        let hits = store.search("budget", 2).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].source, HitSource::Transcript);
        assert_eq!(hits[1].source, HitSource::Note);
        assert!(hits[1].rank > hits[0].rank, "raw scores differ in scale");

        let all = store.search("budget", 10).unwrap();
        assert_eq!(all.len(), 4);
        let sources: Vec<_> = all.iter().map(|h| h.source).collect();
        assert_eq!(sources[..2], [HitSource::Transcript, HitSource::Note]);
    }

    #[test]
    fn index_follows_updates_and_deletes() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let note = |md: &str| HybridNote::new(m.id.clone(), 1, "{}", md).unwrap();
        store.upsert_note(&note("alpha plan")).unwrap();
        assert_eq!(store.search("alpha", 5).unwrap().len(), 1);
        store.upsert_note(&note("beta plan")).unwrap();
        assert!(store.search("alpha", 5).unwrap().is_empty());
        assert_eq!(store.search("beta", 5).unwrap().len(), 1);

        store
            .write(|c| {
                c.execute("DELETE FROM meetings WHERE id = 'm1'", [])?;
                Ok(())
            })
            .unwrap();
        assert!(store.search("beta", 5).unwrap().is_empty());
    }

    #[test]
    fn accent_insensitive() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(
                    m.id.clone(),
                    AudioSource::Mic,
                    0,
                    1,
                    "réunion équipe",
                    None,
                )
                .unwrap(),
            ])
            .unwrap();
        assert_eq!(store.search("reunion", 5).unwrap().len(), 1);
    }
}
