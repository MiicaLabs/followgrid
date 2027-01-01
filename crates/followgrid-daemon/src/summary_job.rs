//! The post-call summary: one request to the user's model once a transcript is complete.

use crate::error::DaemonWarning;
use crate::event_loop::{EventHub, Warnings};
use followgrid_ai::{build_prompt, parse_reply};
use followgrid_domain::{AiProfile, DomainError, LlmProvider, MeetingId};
use followgrid_protocol::{Event, Warning};
use followgrid_store::{StoreError, StoreHandle};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct SummaryJob {
    pub(crate) store: StoreHandle,
    pub(crate) llm: Arc<dyn LlmProvider>,
    pub(crate) hub: EventHub,
    pub(crate) warnings: Warnings,
}

impl SummaryJob {
    /// Runs the job on a thread of its own: a slow model must not hold up the daemon.
    pub(crate) fn spawn(&self, meeting_id: MeetingId) {
        let job = self.clone();
        let spawned = std::thread::Builder::new()
            .name("followgrid-summary".into())
            .spawn(move || job.run(&meeting_id));
        if let Err(err) = spawned {
            self.warn(err.to_string());
        }
    }

    fn run(&self, meeting_id: &MeetingId) {
        match self.summarize(meeting_id) {
            Ok(()) => {}
            // Local Strict is a choice the user made, and a meeting erased meanwhile has
            // nothing left to summarize: neither is a failure to report.
            Err(Failure::Skipped) => {}
            Err(Failure::Reported(message)) => self.warn(message),
        }
    }

    fn summarize(&self, meeting_id: &MeetingId) -> Result<(), Failure> {
        let settings = self.store.ai_settings().map_err(Failure::from)?;
        if settings.profile != AiProfile::Byok {
            return Err(Failure::Skipped);
        }
        let segments = self
            .store
            .list_segments(meeting_id)
            .map_err(Failure::from)?;
        if segments.is_empty() {
            return Err(Failure::Skipped);
        }
        let notes = self.store.list_notes(meeting_id).map_err(Failure::from)?;
        let prompt = build_prompt(&segments, &notes);
        let reply = self.llm.complete(&prompt.text).map_err(Failure::from)?;
        let summary = parse_reply(&reply, &prompt).map_err(Failure::from)?;
        let content =
            serde_json::to_string(&summary).map_err(|e| Failure::Reported(e.to_string()))?;
        let model = settings.model.unwrap_or_default();
        self.store
            .insert_summary(meeting_id, &model, prompt.truncated, &content)
            .map_err(Failure::from)?;
        Ok(())
    }

    fn warn(&self, message: String) {
        let warning = DaemonWarning::Summary(message);
        // Stored first: a client that reads the list on this event must find the warning in it.
        let event = Event::Warning(Warning::from(&warning));
        self.warnings.push(warning);
        self.hub.publish(&event);
    }
}

enum Failure {
    Skipped,
    Reported(String),
}

impl From<DomainError> for Failure {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::LocalStrictViolation => Self::Skipped,
            other => Self::Reported(other.to_string()),
        }
    }
}

impl From<StoreError> for Failure {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotFound { .. } => Self::Skipped,
            other => Self::Reported(other.to_string()),
        }
    }
}
