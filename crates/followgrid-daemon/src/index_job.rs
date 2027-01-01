//! Indexing of a finished call: its transcript is cut into passages, each embedded and stored so
//! a search can find it by meaning.

use crate::error::DaemonWarning;
use crate::event_loop::{EventHub, Warnings};
use followgrid_domain::{EmbeddingProvider, MeetingId, passages};
use followgrid_protocol::{Event, Warning};
use followgrid_store::{NewPassage, StoreError, StoreHandle};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct IndexJob {
    pub(crate) store: StoreHandle,
    pub(crate) embedder: Arc<dyn EmbeddingProvider>,
    pub(crate) hub: EventHub,
    pub(crate) warnings: Warnings,
}

impl IndexJob {
    /// Runs the job on a thread of its own: embedding a long call takes a while and must not hold
    /// up the transcript, the summary or the daemon.
    pub(crate) fn spawn(&self, meeting_id: MeetingId) {
        let job = self.clone();
        let spawned = std::thread::Builder::new()
            .name("followgrid-index".into())
            .spawn(move || job.run(&meeting_id));
        if let Err(err) = spawned {
            self.warn(err.to_string());
        }
    }

    fn run(&self, meeting_id: &MeetingId) {
        match self.index(meeting_id) {
            Ok(()) => {}
            // A meeting erased meanwhile has nothing left to index.
            Err(Failure::Skipped) => {}
            Err(Failure::Reported(message)) => self.warn(message),
        }
    }

    /// Replaces the meeting's passages by those of its transcript as it stands now.
    pub(crate) fn index(&self, meeting_id: &MeetingId) -> Result<(), Failure> {
        let segments = self
            .store
            .list_segments(meeting_id)
            .map_err(Failure::from)?;
        let stored = passages(&segments)
            .into_iter()
            .map(|passage| {
                let embedding = self
                    .embedder
                    .embed(&passage.text)
                    .map_err(|err| Failure::Reported(err.to_string()))?;
                Ok(NewPassage {
                    start_ms: passage.start_ms,
                    end_ms: passage.end_ms,
                    text: passage.text,
                    embedding,
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        self.store
            .replace_passages(meeting_id, self.embedder.model(), stored)
            .map_err(Failure::from)?;
        Ok(())
    }

    fn warn(&self, message: String) {
        let warning = DaemonWarning::Indexing(message);
        // Stored first: a client that reads the list on this event must find the warning in it.
        let event = Event::Warning(Warning::from(&warning));
        self.warnings.push(warning);
        self.hub.publish(&event);
    }
}

#[derive(Debug)]
pub(crate) enum Failure {
    Skipped,
    Reported(String),
}

impl From<StoreError> for Failure {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotFound { .. } => Self::Skipped,
            other => Self::Reported(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_ai::MockEmbeddingProvider;
    use followgrid_domain::{AudioSource, Meeting, RetentionPolicy, TranscriptSegment};

    fn job() -> (tempfile::TempDir, IndexJob, MeetingId) {
        let dir = tempfile::tempdir().unwrap();
        let store = StoreHandle::open_default(dir.path().join("db.sqlite")).unwrap();
        let id = MeetingId::new("m-1").unwrap();
        store
            .upsert_meeting(&Meeting::start(id.clone(), "t", 0, RetentionPolicy::Keep))
            .unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(id.clone(), AudioSource::Mic, 0, 500, "first", None)
                    .unwrap(),
                TranscriptSegment::new(id.clone(), AudioSource::Mic, 90_000, 91_000, "later", None)
                    .unwrap(),
            ])
            .unwrap();
        let job = IndexJob {
            store,
            embedder: Arc::new(MockEmbeddingProvider::new(16).unwrap()),
            hub: EventHub::new(),
            warnings: Warnings::default(),
        };
        (dir, job, id)
    }

    fn stored(job: &IndexJob) -> Vec<String> {
        let query = job.embedder.embed("first").unwrap();
        job.store
            .search_semantic(&query, job.embedder.model(), -1.0, 50)
            .unwrap()
            .into_iter()
            .map(|hit| hit.text)
            .collect()
    }

    #[test]
    fn indexing_again_replaces_the_passages_instead_of_adding_to_them() {
        let (_dir, job, id) = job();
        job.index(&id).unwrap();
        let mut first = stored(&job);
        first.sort();
        assert_eq!(first, ["first", "later"]);
        job.index(&id).unwrap();
        let mut again = stored(&job);
        again.sort();
        assert_eq!(again, first);
        // The nearest passage to a text is the passage with that text.
        let query = job.embedder.embed("later").unwrap();
        let nearest = job
            .store
            .search_semantic(&query, job.embedder.model(), -1.0, 1)
            .unwrap();
        assert_eq!(nearest[0].text, "later");
    }

    #[test]
    fn an_erased_meeting_is_skipped_without_a_warning() {
        let (_dir, job, _id) = job();
        job.run(&MeetingId::new("gone").unwrap());
        assert!(job.warnings.snapshot().is_empty());
        assert!(stored(&job).is_empty());
    }
}
