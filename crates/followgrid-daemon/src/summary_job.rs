//! The post-call summary: one request to the user's model, from the transcript and the notes.

use crate::error::DaemonWarning;
use crate::event_loop::{EventHub, Warnings};
use followgrid_ai::{build_prompt, parse_reply};
use followgrid_domain::{DomainError, LlmProvider, MeetingId, SummaryEngine, SummaryState};
use followgrid_protocol::{Event, Warning};
use followgrid_store::{StoreError, StoreHandle};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A first attempt that took longer than this is not retried, so a summary ends in bounded time
/// (each request is also capped by the HTTP timeout).
const RETRY_WITHIN: Duration = Duration::from_secs(45);

#[derive(Clone)]
pub(crate) struct SummaryJob {
    pub(crate) store: StoreHandle,
    pub(crate) llm: Arc<dyn LlmProvider>,
    pub(crate) hub: EventHub,
    pub(crate) warnings: Warnings,
}

impl SummaryJob {
    /// Writes the summary and says how it went. A failure is also reported as a warning.
    pub(crate) fn run(&self, meeting_id: &MeetingId) -> SummaryState {
        match self.summarize(meeting_id) {
            Ok(()) => SummaryState::Done,
            // Local Strict is a choice the user made, and a meeting erased meanwhile has
            // nothing left to summarize: neither is a failure to report.
            Err(Failure::Skipped(state)) => state,
            Err(Failure::Reported(message)) => {
                self.warn(message);
                SummaryState::Failed
            }
        }
    }

    fn summarize(&self, meeting_id: &MeetingId) -> Result<(), Failure> {
        let settings = self.store.ai_settings().map_err(Failure::from)?;
        if settings.summary != SummaryEngine::Cloud {
            return Err(Failure::Skipped(SummaryState::Unavailable));
        }
        let segments = self
            .store
            .list_segments(meeting_id)
            .map_err(Failure::from)?;
        let notes = self.store.list_notes(meeting_id).map_err(Failure::from)?;
        if segments.is_empty() && notes.iter().all(|n| n.content_md.trim().is_empty()) {
            return Err(Failure::Skipped(SummaryState::Empty));
        }
        let prompt = build_prompt(&segments, &notes, settings.summary_language);
        let attempt = || -> Result<_, Failure> {
            let reply = self
                .llm
                .complete(&prompt.system, &prompt.user)
                .map_err(Failure::from)?;
            parse_reply(&reply, &prompt).map_err(Failure::from)
        };
        let began = Instant::now();
        // One retry: a provider hiccup or a malformed reply often passes the second time.
        let (summary, title) = match attempt() {
            Err(Failure::Reported(_)) if began.elapsed() < RETRY_WITHIN => attempt()?,
            other => other?,
        };
        let content =
            serde_json::to_string(&summary).map_err(|e| Failure::Reported(e.to_string()))?;
        let model = settings.model.unwrap_or_default();
        self.store
            .insert_summary(meeting_id, &model, prompt.truncated, &content)
            .map_err(Failure::from)?;
        // The summary is kept even if its title cannot be.
        if let Some(title) = title
            && let Err(err) = self.store.suggest_title(meeting_id, &title)
        {
            self.warn(err.to_string());
        }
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
    Skipped(SummaryState),
    Reported(String),
}

impl From<DomainError> for Failure {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::LocalStrictViolation => Self::Skipped(SummaryState::Unavailable),
            other => Self::Reported(other.to_string()),
        }
    }
}

impl From<StoreError> for Failure {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotFound { .. } => Self::Skipped(SummaryState::Empty),
            other => Self::Reported(other.to_string()),
        }
    }
}
