//! Action cards persisted with the domain state machine enforced on every change.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use crate::read_only::ReadOnlyStore;
use crate::repo::meetings::clamp_limit;
use crate::repo::outbox::{self, EnqueueOutcome, NewOutboxEntry, OutboxKind};
use followgrid_domain::{
    ActionCard, ActionCardId, ActionKind, ActionOrigin, ActionState, ApprovalSource, MeetingId,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// A requested state change; the card's own methods decide whether it is allowed.
///
/// Approval is deliberately absent: it goes through [`StoreHandle::approve_action_card`],
/// which writes the dispatch entry in the same transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionTransition {
    SubmitForReview,
    Reject,
    MarkExecuted,
    MarkFailed(String),
}

impl ActionTransition {
    fn apply(self, card: &mut ActionCard) -> followgrid_domain::Result<()> {
        match self {
            Self::SubmitForReview => card.submit_for_review(),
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

fn list_page(
    conn: &Connection,
    meeting_id: &MeetingId,
    limit: u32,
    offset: u32,
) -> Result<Vec<ActionCard>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM action_cards WHERE meeting_id = ?1
         ORDER BY created_at_ms DESC, id DESC LIMIT ?2 OFFSET ?3"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(
            params![meeting_id.as_str(), clamp_limit(limit), offset],
            CardRow::read,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(CardRow::into_domain).collect()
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

fn load(conn: &Connection, id: &ActionCardId) -> Result<ActionCard> {
    get(conn, id)?.ok_or_else(|| StoreError::NotFound {
        entity: "action card",
        id: id.to_string(),
    })
}

fn transition(
    conn: &Connection,
    id: &ActionCardId,
    change: ActionTransition,
    now_ms: i64,
) -> Result<ActionCard> {
    let card = load(conn, id)?;
    persist_change(conn, card, now_ms, |c| change.apply(c))
}

/// Applies `change` to `card` through the domain and stores the result.
fn persist_change(
    conn: &Connection,
    mut card: ActionCard,
    now_ms: i64,
    change: impl FnOnce(&mut ActionCard) -> followgrid_domain::Result<()>,
) -> Result<ActionCard> {
    let id = card.id.clone();
    let previous_version = card.version;
    change(&mut card)?;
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

/// Result of [`StoreHandle::approve_action_card`].
#[derive(Debug, Clone, PartialEq)]
pub struct Approval {
    pub card: ActionCard,
    /// `Duplicate` when the approval was already recorded (a retry).
    pub dispatch: EnqueueOutcome,
}

fn approve(
    conn: &Connection,
    id: &ActionCardId,
    source: ApprovalSource,
    now_ms: i64,
    dispatch_entry: impl FnOnce(&ActionCard) -> Result<NewOutboxEntry>,
) -> Result<Approval> {
    let mut card = load(conn, id)?;
    if card.state == ActionState::Approved {
        // A retry of an approval that already committed: nothing to change, but the
        // origin rule still applies and a missing entry is repaired.
        source.ensure_can_approve()?;
    } else {
        card = persist_change(conn, card, now_ms, |c| c.approve(source))?;
    }
    let entry = dispatch_entry(&card)?;
    if entry.kind != OutboxKind::ActionDispatch {
        return Err(StoreError::InvalidData(
            "an approval must enqueue an action_dispatch entry".to_owned(),
        ));
    }
    let dispatch = outbox::enqueue(conn, &entry, now_ms)?;
    Ok(Approval { card, dispatch })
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

    /// A page of a meeting's cards, newest first; `limit` is capped at
    /// [`MAX_PAGE_LIMIT`](crate::MAX_PAGE_LIMIT).
    pub fn list_action_cards_page(
        &self,
        meeting_id: &MeetingId,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<ActionCard>> {
        self.read(|c| list_page(c, meeting_id, limit, offset))
    }

    /// Approves a card and enqueues its dispatch entry in one transaction: the card is
    /// `Approved` if and only if that entry exists.
    ///
    /// `dispatch_entry` receives the approved card and builds the `action_dispatch`
    /// entry; it runs inside the transaction, so an error from it leaves the card
    /// untouched. Retrying an approval that already committed returns the card with
    /// [`EnqueueOutcome::Duplicate`] and changes nothing, provided the entry's
    /// idempotency key is derived from the card (id and version).
    pub fn approve_action_card(
        &self,
        id: &ActionCardId,
        source: ApprovalSource,
        dispatch_entry: impl FnOnce(&ActionCard) -> Result<NewOutboxEntry> + Send + 'static,
    ) -> Result<Approval> {
        let id = id.clone();
        let now = self.now_ms();
        self.write(move |c| approve(c, &id, source, now, dispatch_entry))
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

impl ReadOnlyStore {
    pub fn get_action_card(&self, id: &ActionCardId) -> Result<Option<ActionCard>> {
        self.read(|c| get(c, id))
    }

    pub fn list_action_cards(&self, meeting_id: &MeetingId) -> Result<Vec<ActionCard>> {
        self.read(|c| list(c, meeting_id))
    }

    pub fn list_action_cards_page(
        &self,
        meeting_id: &MeetingId,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<ActionCard>> {
        self.read(|c| list_page(c, meeting_id, limit, offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OutboxState;
    use crate::StoreHandle;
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

    fn dispatch_entry(card: &ActionCard) -> Result<NewOutboxEntry> {
        Ok(NewOutboxEntry {
            kind: OutboxKind::ActionDispatch,
            entity_id: card.id.to_string(),
            idempotency_key: format!("action:{}:v{}", card.id, card.version),
            target: card.kind.as_str().to_owned(),
            payload_json: card.payload_json.clone(),
            max_attempts: 5,
        })
    }

    fn approve_as(
        store: &StoreHandle,
        id: &ActionCardId,
        source: ApprovalSource,
    ) -> Result<Approval> {
        store.approve_action_card(id, source, dispatch_entry)
    }

    fn approve_card(store: &StoreHandle, id: &ActionCardId) -> Approval {
        approve_as(store, id, ApprovalSource::DesktopUi).unwrap()
    }

    fn pending(store: &StoreHandle) -> usize {
        store.list_outbox(OutboxState::Pending, 100).unwrap().len()
    }

    /// A stored card moved to `pending_review`.
    fn reviewed(store: &StoreHandle, id: &str) -> ActionCard {
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        let c = card(id);
        store.insert_action_card(&c).unwrap();
        store
            .update_action_state(&c.id, ActionTransition::SubmitForReview)
            .unwrap()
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
        approve_card(&store, &c.id);
        let failed = store
            .update_action_state(&c.id, ActionTransition::MarkFailed("timeout".into()))
            .unwrap();
        assert_eq!(failed.last_error.as_deref(), Some("timeout"));

        // Retry succeeds and clears the error.
        approve_card(&store, &c.id);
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

        let skip = approve_as(&store, &c.id, ApprovalSource::DesktopUi).unwrap_err();
        assert!(matches!(
            skip,
            StoreError::Domain(DomainError::InvalidTransition { .. })
        ));

        store
            .update_action_state(&c.id, ActionTransition::SubmitForReview)
            .unwrap();
        let remote = approve_as(&store, &c.id, ApprovalSource::Mcp).unwrap_err();
        assert!(matches!(
            remote,
            StoreError::Domain(DomainError::ApprovalNotAllowed("mcp"))
        ));

        let stored = store.get_action_card(&c.id).unwrap().unwrap();
        assert_eq!(stored.state, ActionState::PendingReview);
        assert_eq!(stored.version, 2);
        assert_eq!(pending(&store), 0);

        let ghost = ActionCardId::new("ghost").unwrap();
        assert!(matches!(
            store.update_action_state(&ghost, ActionTransition::Reject),
            Err(StoreError::NotFound { .. })
        ));
        assert!(matches!(
            approve_as(&store, &ghost, ApprovalSource::DesktopUi),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn approval_and_dispatch_entry_commit_together() {
        let (_dir, store, _clock) = store();
        let c = reviewed(&store, "a1");

        let approval = approve_card(&store, &c.id);
        assert_eq!(approval.card.state, ActionState::Approved);
        assert!(matches!(approval.dispatch, EnqueueOutcome::Created(_)));
        let entries = store.list_outbox(OutboxState::Pending, 10).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, OutboxKind::ActionDispatch);
        assert_eq!(entries[0].entity_id, "a1");
        assert_eq!(entries[0].idempotency_key, "action:a1:v3");
    }

    #[test]
    fn a_failing_entry_builder_leaves_the_card_unapproved() {
        let (_dir, store, _clock) = store();
        let c = reviewed(&store, "a1");

        let err = store
            .approve_action_card(&c.id, ApprovalSource::DesktopUi, |_| {
                Err(StoreError::InvalidData("no payload".into()))
            })
            .unwrap_err();
        assert!(matches!(err, StoreError::InvalidData(_)));
        let wrong_kind = store
            .approve_action_card(&c.id, ApprovalSource::DesktopUi, |card| {
                let mut entry = dispatch_entry(card)?;
                entry.kind = OutboxKind::EntitySync;
                Ok(entry)
            })
            .unwrap_err();
        assert!(matches!(wrong_kind, StoreError::InvalidData(_)));

        let stored = store.get_action_card(&c.id).unwrap().unwrap();
        assert_eq!(stored.state, ActionState::PendingReview);
        assert_eq!(stored.version, 2);
        assert_eq!(pending(&store), 0);
    }

    #[test]
    fn approving_twice_is_idempotent() {
        let (_dir, store, _clock) = store();
        let c = reviewed(&store, "a1");

        let first = approve_card(&store, &c.id);
        let again = approve_card(&store, &c.id);
        assert_eq!(again.card, first.card);
        let EnqueueOutcome::Created(id) = first.dispatch else {
            panic!("expected Created, got {:?}", first.dispatch);
        };
        assert_eq!(again.dispatch, EnqueueOutcome::Duplicate(id));
        assert_eq!(pending(&store), 1);
        assert_eq!(
            store.get_action_card(&c.id).unwrap().unwrap().version,
            first.card.version
        );

        // The origin rule applies to a retry as well.
        assert!(matches!(
            approve_as(&store, &c.id, ApprovalSource::Mcp),
            Err(StoreError::Domain(DomainError::ApprovalNotAllowed("mcp")))
        ));
    }

    #[test]
    fn a_retry_after_failure_gets_a_new_entry() {
        let (_dir, store, _clock) = store();
        let c = reviewed(&store, "a1");
        approve_card(&store, &c.id);
        store
            .update_action_state(&c.id, ActionTransition::MarkFailed("boom".into()))
            .unwrap();

        let retry = approve_card(&store, &c.id);
        assert!(matches!(retry.dispatch, EnqueueOutcome::Created(_)));
        assert_eq!(pending(&store), 2);
    }

    #[test]
    fn a_missing_entry_is_repaired_on_retry() {
        let (_dir, store, _clock) = store();
        let c = reviewed(&store, "a1");
        approve_card(&store, &c.id);
        store
            .write(|conn| {
                conn.execute("DELETE FROM sync_outbox", [])?;
                Ok(())
            })
            .unwrap();

        let healed = approve_card(&store, &c.id);
        assert!(matches!(healed.dispatch, EnqueueOutcome::Created(_)));
        assert_eq!(pending(&store), 1);
    }

    #[test]
    fn pages_are_newest_first_and_bounded() {
        let (_dir, store, clock) = store();
        store
            .upsert_meeting(&meeting("m1", 0, RetentionPolicy::Keep))
            .unwrap();
        for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
            clock.set(1_000 + i64::try_from(i).unwrap());
            store.insert_action_card(&card(id)).unwrap();
        }
        let m1 = MeetingId::new("m1").unwrap();
        let ids = |limit, offset| {
            store
                .list_action_cards_page(&m1, limit, offset)
                .unwrap()
                .into_iter()
                .map(|c| c.id.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(2, 0), ["c", "b"]);
        assert_eq!(ids(2, 2), ["a"]);
        assert_eq!(ids(u32::MAX, 0).len(), 3);
        assert!(ids(0, 0).is_empty());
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
