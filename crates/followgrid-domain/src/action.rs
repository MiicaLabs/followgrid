//! Cartes d'actions et machine à états (humain dans la boucle).

use crate::error::{DomainError, Result};
use crate::ids::{ActionCardId, MeetingId};

/// État d'une carte d'action.
///
/// Une carte est `Approved` si et seulement si son entrée de file d'envoi
/// (`action_dispatch`) existe : le stockage écrit les deux dans la même transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionState {
    Draft,
    PendingReview,
    Approved,
    Executed,
    Rejected,
    Failed,
}

impl ActionState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::PendingReview => "pending_review",
            Self::Approved => "approved",
            Self::Executed => "executed",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "draft" => Ok(Self::Draft),
            "pending_review" => Ok(Self::PendingReview),
            "approved" => Ok(Self::Approved),
            "executed" => Ok(Self::Executed),
            "rejected" => Ok(Self::Rejected),
            "failed" => Ok(Self::Failed),
            other => Err(DomainError::InvalidValue {
                field: "action_state",
                value: other.to_owned(),
            }),
        }
    }

    /// Transitions autorisées :
    /// `Draft → PendingReview → Approved → Executed | Failed`, rejet possible avant approbation,
    /// et nouvelle tentative `Failed → Approved`.
    #[must_use]
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Draft, Self::PendingReview | Self::Rejected)
                | (Self::PendingReview, Self::Approved | Self::Rejected)
                | (Self::Approved, Self::Executed | Self::Failed)
                | (Self::Failed, Self::Approved)
        )
    }

    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Executed | Self::Rejected)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    GmailDraft,
    HubspotNote,
    LinearIssue,
    Webhook,
}

impl ActionKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GmailDraft => "gmail_draft",
            Self::HubspotNote => "hubspot_note",
            Self::LinearIssue => "linear_issue",
            Self::Webhook => "webhook",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "gmail_draft" => Ok(Self::GmailDraft),
            "hubspot_note" => Ok(Self::HubspotNote),
            "linear_issue" => Ok(Self::LinearIssue),
            "webhook" => Ok(Self::Webhook),
            other => Err(DomainError::InvalidValue {
                field: "action_kind",
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOrigin {
    Ai,
    Mcp,
    Manual,
}

impl ActionOrigin {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ai => "ai",
            Self::Mcp => "mcp",
            Self::Manual => "manual",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "ai" => Ok(Self::Ai),
            "mcp" => Ok(Self::Mcp),
            "manual" => Ok(Self::Manual),
            other => Err(DomainError::InvalidValue {
                field: "action_origin",
                value: other.to_owned(),
            }),
        }
    }
}

/// Provenance d'une demande d'approbation. Seule l'interface desktop est recevable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalSource {
    DesktopUi,
    Mcp,
    Daemon,
}

impl ApprovalSource {
    fn label(self) -> &'static str {
        match self {
            Self::DesktopUi => "desktop_ui",
            Self::Mcp => "mcp",
            Self::Daemon => "daemon",
        }
    }

    /// Refuse toute origine autre que l'interface desktop.
    pub fn ensure_can_approve(self) -> Result<()> {
        if self == Self::DesktopUi {
            Ok(())
        } else {
            Err(DomainError::ApprovalNotAllowed(self.label()))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionCard {
    pub id: ActionCardId,
    pub meeting_id: MeetingId,
    pub kind: ActionKind,
    pub state: ActionState,
    pub title: String,
    pub payload_json: String,
    pub source_quote: Option<String>,
    /// Décalage en ms depuis le début de l'enregistrement audio (pas un horodatage epoch).
    pub source_ts_ms: Option<i64>,
    pub origin: ActionOrigin,
    pub last_error: Option<String>,
    pub version: u32,
}

impl ActionCard {
    #[must_use]
    pub fn new_draft(
        id: ActionCardId,
        meeting_id: MeetingId,
        kind: ActionKind,
        origin: ActionOrigin,
        title: impl Into<String>,
        payload_json: impl Into<String>,
    ) -> Self {
        Self {
            id,
            meeting_id,
            kind,
            state: ActionState::Draft,
            title: title.into(),
            payload_json: payload_json.into(),
            source_quote: None,
            source_ts_ms: None,
            origin,
            last_error: None,
            version: 1,
        }
    }

    fn transition(&mut self, next: ActionState) -> Result<()> {
        if !self.state.can_transition_to(next) {
            return Err(DomainError::InvalidTransition {
                from: self.state.as_str(),
                to: next.as_str(),
            });
        }
        self.state = next;
        self.version += 1;
        Ok(())
    }

    pub fn submit_for_review(&mut self) -> Result<()> {
        self.transition(ActionState::PendingReview)
    }

    /// Approuve l'action ; refusé si la demande ne vient pas de l'interface desktop.
    pub fn approve(&mut self, source: ApprovalSource) -> Result<()> {
        source.ensure_can_approve()?;
        self.transition(ActionState::Approved)
    }

    pub fn reject(&mut self) -> Result<()> {
        self.transition(ActionState::Rejected)
    }

    pub fn mark_executed(&mut self) -> Result<()> {
        self.transition(ActionState::Executed)?;
        self.last_error = None;
        Ok(())
    }

    pub fn mark_failed(&mut self, reason: impl Into<String>) -> Result<()> {
        self.transition(ActionState::Failed)?;
        self.last_error = Some(reason.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> ActionCard {
        ActionCard::new_draft(
            ActionCardId::new("a1").unwrap(),
            MeetingId::new("m1").unwrap(),
            ActionKind::LinearIssue,
            ActionOrigin::Mcp,
            "Ticket",
            "{}",
        )
    }

    #[test]
    fn happy_path() {
        let mut c = card();
        c.submit_for_review().unwrap();
        c.approve(ApprovalSource::DesktopUi).unwrap();
        c.mark_executed().unwrap();
        assert_eq!(c.state, ActionState::Executed);
        assert_eq!(c.version, 4);
        assert!(c.state.is_terminal());
    }

    #[test]
    fn approver_check_is_shared() {
        assert!(ApprovalSource::DesktopUi.ensure_can_approve().is_ok());
        assert_eq!(
            ApprovalSource::Daemon.ensure_can_approve(),
            Err(DomainError::ApprovalNotAllowed("daemon"))
        );
    }

    #[test]
    fn cannot_skip_review() {
        let mut c = card();
        assert!(c.approve(ApprovalSource::DesktopUi).is_err());
    }

    #[test]
    fn only_desktop_ui_approves() {
        let mut c = card();
        c.submit_for_review().unwrap();
        assert_eq!(
            c.approve(ApprovalSource::Mcp),
            Err(DomainError::ApprovalNotAllowed("mcp"))
        );
        assert_eq!(c.state, ActionState::PendingReview);
    }

    #[test]
    fn failed_can_retry() {
        let mut c = card();
        c.submit_for_review().unwrap();
        c.approve(ApprovalSource::DesktopUi).unwrap();
        c.mark_failed("timeout").unwrap();
        assert_eq!(c.last_error.as_deref(), Some("timeout"));
        c.approve(ApprovalSource::DesktopUi).unwrap();
        c.mark_executed().unwrap();
        assert!(c.last_error.is_none());
    }

    #[test]
    fn rejected_is_final() {
        let mut c = card();
        c.submit_for_review().unwrap();
        c.reject().unwrap();
        assert!(c.approve(ApprovalSource::DesktopUi).is_err());
    }

    #[test]
    fn state_round_trip() {
        for s in [
            ActionState::Draft,
            ActionState::PendingReview,
            ActionState::Approved,
            ActionState::Executed,
            ActionState::Rejected,
            ActionState::Failed,
        ] {
            assert_eq!(ActionState::parse(s.as_str()).unwrap(), s);
        }
    }
}
