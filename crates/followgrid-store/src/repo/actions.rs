//! Action cards persisted with the domain state machine enforced on every change.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use followgrid_domain::{
    ActionCard, ActionCardId, ActionKind, ActionOrigin, ActionState, ApprovalSource, MeetingId,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// A requested state change; the card's own methods decide whether it is allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionTransition {
    SubmitForReview,
    Approve(ApprovalSource),
    Reject,
    MarkExecuted,
    MarkFailed(String),
}

impl ActionTransition {
    fn apply(self, card: &mut ActionCard) -> followgrid_domain::Result<()> {
        match self {
            Self::SubmitForReview => card.submit_for_review(),
            Self::Approve(source) => card.approve(source),
            Self::Reject => card.reject(),
            Self::MarkExecuted => card.mark_executed(),
            Self::MarkFailed(reason) => card.mark_failed(reason),
        }
    }
}

const COLUMNS: &str = "id, meeting_id, kind, state, title, payload_json, source_quote, \
                       source_ts_ms, origin, last_error, version";

struct CardRow {
    id: String,
    meeting_id: String,
    kind: String,
    state: String,
    title: String,
    payload_json: String,
    source_quote: Option<String>,
    source_ts_ms: Option<i64>,
    origin: String,
    last_error: Option<String>,
    version: i64,
}

impl CardRow {
    fn read(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            meeting_id: r.get(1)?,
            kind: r.get(2)?,
            state: r.get(3)?,
            title: r.get(4)?,
            payload_json: r.get(5)?,
            source_quote: r.get(6)?,
            source_ts_ms: r.get(7)?,
            origin: r.get(8)?,
            last_error: r.get(9)?,
            version: r.get(10)?,
        })
    }

    fn into_domain(self) -> Result<ActionCard> {
        Ok(ActionCard {
            id: ActionCardId::new(self.id)?,
            meeting_id: MeetingId::new(self.meeting_id)?,
            kind: ActionKind::parse(&self.kind)?,
            state: ActionState::parse(&self.state)?,
            title: self.title,
            payload_json: self.payload_json,
            source_quote: self.source_quote,
            source_ts_ms: self.source_ts_ms,
            origin: ActionOrigin::parse(&self.origin)?,
            last_error: self.last_error,
            version: u32::try_from(self.version).map_err(|_| {
                StoreError::InvalidData(format!("bad card version {}", self.version))
            })?,
        })
    }
}

fn insert(conn: &Connection, c: &ActionCard, now_ms: i64) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO action_cards
            (id, meeting_id, kind, state, title, payload_json, source_quote, source_ts_ms,
             origin, last_error, version, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
    )?
    .execute(params![
        c.id.as_str(),
        c.meeting_id.as_str(),
        c.kind.as_str(),
        c.state.as_str(),
        c.title,
        c.payload_json,
        c.source_quote,
        c.source_ts_ms,
        c.origin.as_str(),
        c.last_error,
        c.version,
        now_ms,
    ])?;
    Ok(())
}

fn get(conn: &Connection, id: &ActionCardId) -> Result<Option<ActionCard>> {
    let sql = format!("SELECT {COLUMNS} FROM action_cards WHERE id = ?1");
    conn.prepare_cached(&sql)?
        .query_row([id.as_str()], CardRow::read)
        .optional()?
        .map(CardRow::into_domain)
        .transpose()
}

fn list(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<ActionCard>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM action_cards WHERE meeting_id = ?1 ORDER BY created_at_ms, id"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([meeting_id.as_str()], CardRow::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(CardRow::into_domain).collect()
}

fn transition(
    conn: &Connection,
    id: &ActionCardId,
    change: ActionTransition,
    now_ms: i64,
) -> Result<ActionCard> {
    let mut card = get(conn, id)?.ok_or_else(|| StoreError::NotFound {
        entity: "action card",
        id: id.to_string(),
    })?;
    let previous_version = card.version;
    change.apply(&mut card)?;
    // The version guard turns a lost race into an explicit conflict instead of a silent overwrite.
    let changed = conn
        .prepare_cached(
            "UPDATE action_cards
             SET state = ?2, last_error = ?3, version = ?4, updated_at_ms = ?5
             WHERE id = ?1 AND version = ?6",
        )?
        .execute(params![
            id.as_str(),
            card.state.as_str(),
            card.last_error,
            card.version,
            now_ms,
            previous_version,
        ])?;
    if changed == 0 {
        return Err(StoreError::Conflict {
            entity: "action card",
            id: id.to_string(),
        });
    }
    Ok(card)
}

impl StoreHandle {
    pub fn insert_action_card(&self, card: &ActionCard) -> Result<()> {
        let card = card.clone();
        let now = self.now_ms();
        self.write(move |c| insert(c, &card, now))
    }

    pub fn get_action_card(&self, id: &ActionCardId) -> Result<Option<ActionCard>> {
        self.read(|c| get(c, id))
    }

    pub fn list_action_cards(&self, meeting_id: &MeetingId) -> Result<Vec<ActionCard>> {
        self.read(|c| list(c, meeting_id))
    }

    /// Applies a transition through the domain state machine and persists the result.
    ///
    /// Illegal moves fail with the domain's error and leave the stored card untouched.
    pub fn update_action_state(
        &self,
        id: &ActionCardId,
        change: ActionTransition,
    ) -> Result<ActionCard> {
        let id = id.clone();
        let now = self.now_ms();
        self.write(move |c| transition(c, &id, change, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::{DomainError, RetentionPolicy};

    fn card(id: &str) -> ActionCard {
        ActionCard::new_draft(
            ActionCardId::new(id).unwrap(),
            MeetingId::new("m1").unwrap(),
            ActionKind::LinearIssue,
            ActionOrigin::Ai,
            "Ticket",
            "{}",
        )
    }

    #[test]
    fn state_machine_through_the_store() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let c = card("a1");
        store.insert_action_card(&c).unwrap();
        assert_eq!(store.get_action_card(&c.id).unwrap(), Some(c.clone()));

        store
            .update_action_state(&c.id, ActionTransition::SubmitForReview)
            .unwrap();
        store
            .update_action_state(&c.id, ActionTransition::Approve(ApprovalSource::DesktopUi))
            .unwrap();
        let failed = store
            .update_action_state(&c.id, ActionTransition::MarkFailed("timeout".into()))
            .unwrap();
        assert_eq!(failed.last_error.as_deref(), Some("timeout"));

        // Retry succeeds and clears the error.
        store
            .update_action_state(&c.id, ActionTransition::Approve(ApprovalSource::DesktopUi))
            .unwrap();
        let done = store
            .update_action_state(&c.id, ActionTransition::MarkExecuted)
            .unwrap();
        assert_eq!(done.state, ActionState::Executed);
        assert_eq!(done.version, 6);
        assert_eq!(store.get_action_card(&c.id).unwrap(), Some(done));
        assert_eq!(store.list_action_cards(&c.meeting_id).unwrap().len(), 1);
    }

    #[test]
    fn illegal_transitions_are_rejected_and_not_persisted() {
        let (_dir, store, _clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let c = card("a1");
        store.insert_action_card(&c).unwrap();

        let skip = store
            .update_action_state(&c.id, ActionTransition::Approve(ApprovalSource::DesktopUi))
            .unwrap_err();
        assert!(matches!(
            skip,
            StoreError::Domain(DomainError::InvalidTransition { .. })
        ));

        store
            .update_action_state(&c.id, ActionTransition::SubmitForReview)
            .unwrap();
        let remote = store
            .update_action_state(&c.id, ActionTransition::Approve(ApprovalSource::Mcp))
            .unwrap_err();
        assert!(matches!(
            remote,
            StoreError::Domain(DomainError::ApprovalNotAllowed("mcp"))
        ));

        let stored = store.get_action_card(&c.id).unwrap().unwrap();
        assert_eq!(stored.state, ActionState::PendingReview);
        assert_eq!(stored.version, 2);

        let ghost = ActionCardId::new("ghost").unwrap();
        assert!(matches!(
            store.update_action_state(&ghost, ActionTransition::Reject),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn conversion_into_domain_error_is_lossless_for_domain_variants() {
        let err = StoreError::Domain(DomainError::ApprovalNotAllowed("mcp"));
        assert_eq!(
            DomainError::from(err),
            DomainError::ApprovalNotAllowed("mcp")
        );
        assert!(matches!(
            DomainError::from(StoreError::Closed),
            DomainError::Storage(_)
        ));
    }
}
