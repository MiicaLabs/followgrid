//! Transcript passages and their embedding vectors, searched by cosine similarity.
//!
//! Vectors are L2-normalised when stored, so the similarity of two vectors is their dot
//! product. A search reads every vector of the model and keeps the best: fine for one person's
//! history (about 1.5 KB per passage at 384 dimensions), and an index is the upgrade if it grows.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use followgrid_domain::MeetingId;
use rusqlite::{Connection, params};

/// A passage to store with its vector.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPassage {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub embedding: Vec<f32>,
}

/// A stored passage close to a query vector.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticHit {
    pub meeting_id: MeetingId,
    pub start_ms: i64,
    pub text: String,
    /// Cosine similarity with the query, at most 1.
    pub similarity: f32,
}

/// The unit vector in the direction of `v`; refuses an empty, non-finite or zero vector.
fn normalized(v: &[f32]) -> Result<Vec<f32>> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if v.is_empty() || !norm.is_finite() || norm == 0.0 {
        return Err(StoreError::InvalidData(
            "an embedding must be non-empty, finite and not all zero".to_owned(),
        ));
    }
    Ok(v.iter().map(|x| x / norm).collect())
}

fn encode(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn dot_with(bytes: &[u8], query: &[f32]) -> Option<f32> {
    (bytes.len() == query.len() * 4).then(|| {
        bytes
            .chunks_exact(4)
            .zip(query)
            .map(|(chunk, q)| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) * q)
            .sum()
    })
}

fn replace(
    conn: &Connection,
    id: &MeetingId,
    model: &str,
    passages: &[(NewPassage, Vec<f32>)],
) -> Result<usize> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
        [id.as_str()],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(StoreError::NotFound {
            entity: "meeting",
            id: id.to_string(),
        });
    }
    conn.execute("DELETE FROM passages WHERE meeting_id = ?1", [id.as_str()])?;
    let mut insert = conn.prepare_cached(
        "INSERT INTO passages (meeting_id, start_ms, end_ms, text, model, embedding)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (passage, unit) in passages {
        insert.execute(params![
            id.as_str(),
            passage.start_ms,
            passage.end_ms,
            passage.text,
            model,
            encode(unit),
        ])?;
    }
    Ok(passages.len())
}

/// The `limit` stored passages of `model` nearest to the unit vector `query`, best first, with
/// a similarity of at least `min_similarity`. Rows whose vector has another length are skipped.
fn nearest(
    conn: &Connection,
    query: &[f32],
    model: &str,
    min_similarity: f32,
    limit: usize,
) -> Result<Vec<SemanticHit>> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT meeting_id, start_ms, text, embedding FROM passages WHERE model = ?1",
    )?;
    let mut rows = stmt.query([model])?;
    let mut best: Vec<SemanticHit> = Vec::new();
    while let Some(row) = rows.next()? {
        let bytes: Vec<u8> = row.get(3)?;
        let Some(similarity) = dot_with(&bytes, query) else {
            continue;
        };
        if similarity < min_similarity {
            continue;
        }
        best.push(SemanticHit {
            meeting_id: MeetingId::new(row.get::<_, String>(0)?)?,
            start_ms: row.get(1)?,
            text: row.get(2)?,
            similarity,
        });
        // Keep the list short while scanning.
        if best.len() >= limit * 4 {
            rank(&mut best, limit);
        }
    }
    rank(&mut best, limit);
    Ok(best)
}

fn rank(hits: &mut Vec<SemanticHit>, limit: usize) {
    hits.sort_by(|a, b| {
        b.similarity
            .total_cmp(&a.similarity)
            .then_with(|| a.meeting_id.as_str().cmp(b.meeting_id.as_str()))
            .then_with(|| a.start_ms.cmp(&b.start_ms))
    });
    hits.truncate(limit);
}

/// Hits of [`StoreHandle::search_semantic`] for a query vector already read from the caller.
pub(crate) fn search(
    conn: &Connection,
    query: &[f32],
    model: &str,
    min_similarity: f32,
    limit: usize,
) -> Result<Vec<SemanticHit>> {
    nearest(conn, &normalized(query)?, model, min_similarity, limit)
}

impl StoreHandle {
    /// Replaces the meeting's passages by `passages`, in one transaction; `NotFound` for an
    /// unknown meeting. Vectors are normalised; one that is empty, not finite or all zero
    /// refuses the whole call and leaves the old passages in place.
    pub fn replace_passages(
        &self,
        meeting_id: &MeetingId,
        model: &str,
        passages: Vec<NewPassage>,
    ) -> Result<usize> {
        let id = meeting_id.clone();
        let model = model.to_owned();
        let prepared = passages
            .into_iter()
            .map(|p| normalized(&p.embedding).map(|unit| (p, unit)))
            .collect::<Result<Vec<_>>>()?;
        self.write(move |c| replace(c, &id, &model, &prepared))
    }

    /// The passages of `model` nearest to `query`, best first; see the module docs.
    pub fn search_semantic(
        &self,
        query: &[f32],
        model: &str,
        min_similarity: f32,
        limit: usize,
    ) -> Result<Vec<SemanticHit>> {
        self.read(|c| search(c, query, model, min_similarity, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::RetentionPolicy;

    fn id(raw: &str) -> MeetingId {
        MeetingId::new(raw).unwrap()
    }

    fn passage(start_ms: i64, text: &str, embedding: &[f32]) -> NewPassage {
        NewPassage {
            start_ms,
            end_ms: start_ms + 1_000,
            text: text.to_owned(),
            embedding: embedding.to_vec(),
        }
    }

    fn with_meetings(names: &[&str]) -> (tempfile::TempDir, StoreHandle) {
        let (dir, store, _clock) = store();
        for name in names {
            store
                .upsert_meeting(&meeting(name, 0, RetentionPolicy::Keep))
                .unwrap();
        }
        (dir, store)
    }

    #[test]
    fn the_nearest_passage_comes_first_and_vectors_are_normalised() {
        let (_dir, store) = with_meetings(&["a", "b"]);
        store
            .replace_passages(
                &id("a"),
                "m1",
                vec![
                    passage(0, "east", &[10.0, 0.0]),
                    passage(5, "north", &[0.0, 3.0]),
                ],
            )
            .unwrap();
        store
            .replace_passages(&id("b"), "m1", vec![passage(9, "northeast", &[1.0, 1.0])])
            .unwrap();
        let hits = store.search_semantic(&[0.0, 2.0], "m1", -1.0, 10).unwrap();
        let seen: Vec<_> = hits
            .iter()
            .map(|h| (h.meeting_id.as_str(), h.text.as_str()))
            .collect();
        assert_eq!(seen, [("a", "north"), ("b", "northeast"), ("a", "east")]);
        assert!((hits[0].similarity - 1.0).abs() < 1e-6);
        assert!((hits[1].similarity - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!(hits[2].similarity.abs() < 1e-6);
        assert_eq!(hits[0].start_ms, 5);
    }

    #[test]
    fn replacing_replaces_and_a_bad_vector_changes_nothing() {
        let (_dir, store) = with_meetings(&["a"]);
        store
            .replace_passages(&id("a"), "m1", vec![passage(0, "old", &[1.0, 0.0])])
            .unwrap();
        store
            .replace_passages(&id("a"), "m1", vec![passage(1, "new", &[1.0, 0.0])])
            .unwrap();
        let texts = |store: &StoreHandle| -> Vec<String> {
            store
                .search_semantic(&[1.0, 0.0], "m1", -1.0, 10)
                .unwrap()
                .into_iter()
                .map(|h| h.text)
                .collect()
        };
        assert_eq!(texts(&store), ["new"]);
        for bad in [
            vec![],
            vec![0.0, 0.0],
            vec![f32::NAN, 1.0],
            vec![f32::INFINITY, 1.0],
        ] {
            let err = store
                .replace_passages(&id("a"), "m1", vec![passage(2, "bad", &bad)])
                .unwrap_err();
            assert!(matches!(err, StoreError::InvalidData(_)), "{bad:?}");
        }
        assert_eq!(texts(&store), ["new"]);
        assert!(store.search_semantic(&[0.0, 0.0], "m1", -1.0, 5).is_err());
        assert!(matches!(
            store.replace_passages(&id("nobody"), "m1", Vec::new()),
            Err(StoreError::NotFound { .. })
        ));
        // An empty list clears the meeting's passages.
        store.replace_passages(&id("a"), "m1", Vec::new()).unwrap();
        assert!(texts(&store).is_empty());
    }

    #[test]
    fn another_model_or_another_vector_length_is_never_returned() {
        let (_dir, store) = with_meetings(&["a", "b", "c"]);
        store
            .replace_passages(&id("a"), "m1", vec![passage(0, "same", &[1.0, 0.0])])
            .unwrap();
        store
            .replace_passages(&id("b"), "m2", vec![passage(0, "other model", &[1.0, 0.0])])
            .unwrap();
        store
            .replace_passages(&id("c"), "m1", vec![passage(0, "three", &[1.0, 0.0, 0.0])])
            .unwrap();
        let hits = store.search_semantic(&[1.0, 0.0], "m1", -1.0, 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "same");
        assert!(
            store
                .search_semantic(&[1.0, 0.0], "m3", -1.0, 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn the_threshold_and_the_limit_cut_the_results() {
        let (_dir, store) = with_meetings(&["a"]);
        let many: Vec<_> = (0..40)
            .map(|i| passage(i, &format!("p{i}"), &[1.0, i as f32 / 10.0]))
            .collect();
        store.replace_passages(&id("a"), "m1", many).unwrap();
        let top = store.search_semantic(&[1.0, 0.0], "m1", -1.0, 3).unwrap();
        let texts: Vec<_> = top.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts, ["p0", "p1", "p2"]);
        let close = store.search_semantic(&[1.0, 0.0], "m1", 0.99, 40).unwrap();
        assert!(close.len() < 40 && close.iter().all(|h| h.similarity >= 0.99));
        assert!(
            store
                .search_semantic(&[1.0, 0.0], "m1", -1.0, 0)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_deleted_meeting_leaves_no_passage() {
        let (_dir, store) = with_meetings(&["gone", "stay"]);
        for name in ["gone", "stay"] {
            store
                .replace_passages(&id(name), "m1", vec![passage(0, name, &[1.0, 0.0])])
                .unwrap();
        }
        store.delete_meeting_rows(&id("gone")).unwrap();
        let hits = store.search_semantic(&[1.0, 0.0], "m1", -1.0, 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].meeting_id.as_str(), "stay");
        let rows: i64 = store
            .read(|c| Ok(c.query_row("SELECT count(*) FROM passages", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(rows, 1);
    }
}
