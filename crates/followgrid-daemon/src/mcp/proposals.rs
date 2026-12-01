//! How a proposed action card reaches storage. The MCP server reads through a read-only
//! store, so writing is delegated to whoever owns the database.

use crate::error::DaemonError;
use crate::event_loop::EventHub;
use crate::orchestrator::new_id;
use followgrid_domain::{ActionCard, ActionCardId, ActionKind, ActionOrigin, Clock, MeetingId};
use followgrid_protocol::Event;
use followgrid_store::{StoreError, StoreHandle};
use std::sync::Arc;
use thiserror::Error;

/// A validated request from an MCP client. Nothing here can name a state: a card created
/// from it always starts as a draft submitted for review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub meeting_id: MeetingId,
    pub kind: ActionKind,
    pub title: String,
    pub payload_json: String,
    pub source_quote: Option<String>,
    pub source_ts_ms: Option<i64>,
}

#[derive(Debug, Error)]
pub enum ProposalError {
    #[error("the desktop app must be running to propose actions")]
    DesktopUnavailable,
    #[error(transparent)]
    Failed(#[from] DaemonError),
}

impl From<StoreError> for ProposalError {
    fn from(err: StoreError) -> Self {
        Self::Failed(err.into())
    }
}

/// Persists proposals as cards in `PendingReview`; approving them stays a desktop action.
pub trait ProposalSink: Send + Sync {
    fn propose(&self, proposal: Proposal) -> Result<ActionCard, ProposalError>;
}

/// Sink for a process that cannot reach the desktop app: every proposal is refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopRequired;

impl ProposalSink for DesktopRequired {
    fn propose(&self, _: Proposal) -> Result<ActionCard, ProposalError> {
        Err(ProposalError::DesktopUnavailable)
    }
}

/// Sink of the process that owns the database (the desktop app's embedded daemon).
pub struct StoreProposalSink {
    store: StoreHandle,
    clock: Arc<dyn Clock>,
    events: EventHub,
}

impl StoreProposalSink {
    #[must_use]
    pub fn new(store: StoreHandle, clock: Arc<dyn Clock>, events: EventHub) -> Self {
        Self {
            store,
            clock,
            events,
        }
    }
}

impl ProposalSink for StoreProposalSink {
    fn propose(&self, proposal: Proposal) -> Result<ActionCard, ProposalError> {
        let id = ActionCardId::new(new_id("a", self.clock.now_ms())).map_err(DaemonError::from)?;
        // The card is always created by the MCP origin and moves no further than
        // PendingReview.
        let mut card = ActionCard::new_draft(
            id.clone(),
            proposal.meeting_id,
            proposal.kind,
            ActionOrigin::Mcp,
            proposal.title,
            proposal.payload_json,
        );
        card.source_quote = proposal.source_quote;
        card.source_ts_ms = proposal.source_ts_ms;
        // Submitted before the single insert, so a failure never leaves a stray draft.
        card.submit_for_review().map_err(DaemonError::from)?;
        self.store.insert_action_card(&card)?;
        self.events.publish(&Event::ActionStateChanged {
            action_id: id.to_string(),
        });
        Ok(card)
    }
}
