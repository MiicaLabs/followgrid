//! Transactional outbox: durable, idempotent work items with retry and dead-lettering.

use crate::actor::StoreHandle;
use crate::error::{Result, StoreError};
use followgrid_domain::DomainError;
use rusqlite::{Connection, OptionalExtension, Row, params};

/// Row identifier of an outbox entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OutboxId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxKind {
    /// Dispatch of an approved action card to an external service.
    ActionDispatch,
    /// Replication of a local change.
    Sync,
}

impl OutboxKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ActionDispatch => "action_dispatch",
            Self::Sync => "sync",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "action_dispatch" => Ok(Self::ActionDispatch),
            "sync" => Ok(Self::Sync),
            other => Err(invalid("outbox_kind", other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxState {
    Pending,
    InFlight,
    Completed,
    DeadLetter,
}

impl OutboxState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Completed => "completed",
            Self::DeadLetter => "dead_letter",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "pending" => Ok(Self::Pending),
            "in_flight" => Ok(Self::InFlight),
            "completed" => Ok(Self::Completed),
            "dead_letter" => Ok(Self::DeadLetter),
            other => Err(invalid("outbox_state", other)),
        }
    }
}

fn invalid(field: &'static str, value: &str) -> StoreError {
    DomainError::InvalidValue {
        field,
        value: value.to_owned(),
    }
    .into()
}

/// Work to enqueue. `idempotency_key` makes re-enqueueing the same logical work a no-op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOutboxEntry {
    pub kind: OutboxKind,
    pub entity_id: String,
    pub idempotency_key: String,
    pub target: String,
    pub payload_json: String,
    pub max_attempts: u32,
}

/// Result of [`StoreHandle::enqueue_outbox`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Created(OutboxId),
    /// An entry with the same idempotency key already exists.
    Duplicate(OutboxId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxEntry {
    pub id: OutboxId,
    pub kind: OutboxKind,
    pub entity_id: String,
    pub idempotency_key: String,
    pub target: String,
    pub payload_json: String,
    pub attempts: u32,
    pub max_attempts: u32,
    pub next_retry_ms: i64,
    pub state: OutboxState,
    pub last_error: Option<String>,
}

const COLUMNS: &str = "id, kind, entity_id, idempotency_key, target, payload_json, attempts, \
                       max_attempts, next_retry_ms, state, last_error";

struct EntryRow {
    id: i64,
    kind: String,
    entity_id: String,
    idempotency_key: String,
    target: String,
    payload_json: String,
    attempts: u32,
    max_attempts: u32,
    next_retry_ms: i64,
    state: String,
    last_error: Option<String>,
}

impl EntryRow {
    fn read(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            kind: r.get(1)?,
            entity_id: r.get(2)?,
            idempotency_key: r.get(3)?,
            target: r.get(4)?,
            payload_json: r.get(5)?,
            attempts: r.get(6)?,
            max_attempts: r.get(7)?,
            next_retry_ms: r.get(8)?,
            state: r.get(9)?,
            last_error: r.get(10)?,
        })
    }

    fn into_domain(self) -> Result<OutboxEntry> {
        Ok(OutboxEntry {
            id: OutboxId(self.id),
            kind: OutboxKind::parse(&self.kind)?,
            entity_id: self.entity_id,
            idempotency_key: self.idempotency_key,
            target: self.target,
            payload_json: self.payload_json,
            attempts: self.attempts,
            max_attempts: self.max_attempts,
            next_retry_ms: self.next_retry_ms,
            state: OutboxState::parse(&self.state)?,
            last_error: self.last_error,
        })
    }
}

fn enqueue(conn: &Connection, e: &NewOutboxEntry, now_ms: i64) -> Result<EnqueueOutcome> {
    let inserted: Option<i64> = conn
        .prepare_cached(
            "INSERT INTO sync_outbox
                (kind, entity_id, idempotency_key, target, payload_json, max_attempts,
                 next_retry_ms, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?7)
             ON CONFLICT (idempotency_key) DO NOTHING
             RETURNING id",
        )?
        .query_row(
            params![
                e.kind.as_str(),
                e.entity_id,
                e.idempotency_key,
                e.target,
                e.payload_json,
                e.max_attempts,
                now_ms,
            ],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = inserted {
        return Ok(EnqueueOutcome::Created(OutboxId(id)));
    }
    let existing: i64 = conn.query_row(
        "SELECT id FROM sync_outbox WHERE idempotency_key = ?1",
        [&e.idempotency_key],
        |r| r.get(0),
    )?;
    Ok(EnqueueOutcome::Duplicate(OutboxId(existing)))
}

fn claim(conn: &Connection, limit: u32, now_ms: i64) -> Result<Vec<OutboxEntry>> {
    let sql = format!(
        "UPDATE sync_outbox
         SET state = 'in_flight', attempts = attempts + 1, updated_at_ms = ?1
         WHERE id IN (
            SELECT id FROM sync_outbox
            WHERE state = 'pending' AND next_retry_ms <= ?1
            ORDER BY next_retry_ms, id LIMIT ?2)
         RETURNING {COLUMNS}"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(params![now_ms, limit], EntryRow::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut entries = rows
        .into_iter()
        .map(EntryRow::into_domain)
        .collect::<Result<Vec<_>>>()?;
    entries.sort_by_key(|e| (e.next_retry_ms, e.id));
    Ok(entries)
}

fn conflict(id: OutboxId) -> StoreError {
    StoreError::Conflict {
        entity: "outbox entry",
        id: id.0.to_string(),
    }
}

fn ack(conn: &Connection, id: OutboxId, now_ms: i64) -> Result<()> {
    let changed = conn.execute(
        "UPDATE sync_outbox SET state = 'completed', last_error = NULL, updated_at_ms = ?2
         WHERE id = ?1 AND state = 'in_flight'",
        params![id.0, now_ms],
    )?;
    if changed == 0 {
        return Err(conflict(id));
    }
    Ok(())
}

fn fail(
    conn: &Connection,
    id: OutboxId,
    error: &str,
    retry_at_ms: i64,
    now_ms: i64,
) -> Result<OutboxState> {
    let state: Option<String> = conn
        .query_row(
            "UPDATE sync_outbox
             SET state = CASE WHEN attempts >= max_attempts THEN 'dead_letter' ELSE 'pending' END,
                 last_error = ?2, next_retry_ms = ?3, updated_at_ms = ?4
             WHERE id = ?1 AND state = 'in_flight'
             RETURNING state",
            params![id.0, error, retry_at_ms, now_ms],
            |r| r.get(0),
        )
        .optional()?;
    state
        .ok_or_else(|| conflict(id))
        .and_then(|s| OutboxState::parse(&s))
}

fn list(conn: &Connection, state: OutboxState, limit: u32) -> Result<Vec<OutboxEntry>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE state = ?1 ORDER BY next_retry_ms, id LIMIT ?2"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(params![state.as_str(), limit], EntryRow::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(EntryRow::into_domain).collect()
}

impl StoreHandle {
    /// Idempotent on `idempotency_key`; the first payload wins.
    pub fn enqueue_outbox(&self, entry: NewOutboxEntry) -> Result<EnqueueOutcome> {
        let now = self.now_ms();
        self.write(move |c| enqueue(c, &entry, now))
    }

    /// Atomically moves up to `limit` due entries to `in_flight` (counting an attempt each).
    pub fn claim_outbox(&self, limit: u32) -> Result<Vec<OutboxEntry>> {
        let now = self.now_ms();
        self.write(move |c| claim(c, limit, now))
    }

    /// Marks a claimed entry as delivered.
    pub fn ack_outbox(&self, id: OutboxId) -> Result<()> {
        let now = self.now_ms();
        self.write(move |c| ack(c, id, now))
    }

    /// Records a failed delivery: retry after `retry_delay_ms`, or dead-letter once
    /// the attempt budget is spent. Returns the resulting state.
    pub fn fail_outbox(
        &self,
        id: OutboxId,
        error: &str,
        retry_delay_ms: i64,
    ) -> Result<OutboxState> {
        let now = self.now_ms();
        let error = error.to_owned();
        self.write(move |c| fail(c, id, &error, now.saturating_add(retry_delay_ms), now))
    }

    /// Returns entries left `in_flight` by a crashed process to `pending`; call at startup.
    pub fn recover_outbox(&self) -> Result<usize> {
        let now = self.now_ms();
        self.write(move |c| {
            Ok(c.execute(
                "UPDATE sync_outbox SET state = 'pending', updated_at_ms = ?1
                 WHERE state = 'in_flight'",
                [now],
            )?)
        })
    }

    pub fn list_outbox(&self, state: OutboxState, limit: u32) -> Result<Vec<OutboxEntry>> {
        self.read(|c| list(c, state, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::store;

    fn entry(key: &str) -> NewOutboxEntry {
        NewOutboxEntry {
            kind: OutboxKind::ActionDispatch,
            entity_id: "a1".into(),
            idempotency_key: key.into(),
            target: "webhook".into(),
            payload_json: "{\"n\":1}".into(),
            max_attempts: 2,
        }
    }

    #[test]
    fn enqueue_is_idempotent() {
        let (_dir, store, _clock) = store();
        let first = store.enqueue_outbox(entry("k1")).unwrap();
        let mut again = entry("k1");
        again.payload_json = "{\"n\":2}".into();
        let second = store.enqueue_outbox(again).unwrap();
        let EnqueueOutcome::Created(id) = first else {
            panic!("expected Created, got {first:?}");
        };
        assert_eq!(second, EnqueueOutcome::Duplicate(id));
        let pending = store.list_outbox(OutboxState::Pending, 10).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].payload_json, "{\"n\":1}");
    }

    #[test]
    fn claim_ack_lifecycle() {
        let (_dir, store, _clock) = store();
        store.enqueue_outbox(entry("k1")).unwrap();
        store.enqueue_outbox(entry("k2")).unwrap();

        let claimed = store.claim_outbox(1).unwrap();
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].state, OutboxState::InFlight);
        assert_eq!(claimed[0].attempts, 1);
        // Already claimed work is not handed out twice.
        let rest = store.claim_outbox(10).unwrap();
        assert_eq!(rest.len(), 1);
        assert_ne!(rest[0].id, claimed[0].id);

        store.ack_outbox(claimed[0].id).unwrap();
        assert_eq!(
            store.list_outbox(OutboxState::Completed, 10).unwrap().len(),
            1
        );
        assert!(matches!(
            store.ack_outbox(claimed[0].id),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn failures_back_off_then_dead_letter() {
        let (_dir, store, clock) = store();
        store.enqueue_outbox(entry("k1")).unwrap();

        let first = store.claim_outbox(1).unwrap().remove(0);
        assert_eq!(
            store.fail_outbox(first.id, "boom", 60_000).unwrap(),
            OutboxState::Pending
        );
        // Not due until the delay has elapsed.
        assert!(store.claim_outbox(1).unwrap().is_empty());

        clock.set(1_000_000 + 60_000);
        let second = store.claim_outbox(1).unwrap().remove(0);
        assert_eq!(second.attempts, 2);
        assert_eq!(second.last_error.as_deref(), Some("boom"));
        assert_eq!(
            store.fail_outbox(second.id, "boom2", 60_000).unwrap(),
            OutboxState::DeadLetter
        );
        assert_eq!(
            store
                .list_outbox(OutboxState::DeadLetter, 10)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn recover_requeues_in_flight() {
        let (_dir, store, _clock) = store();
        store.enqueue_outbox(entry("k1")).unwrap();
        store.claim_outbox(1).unwrap();
        assert_eq!(store.recover_outbox().unwrap(), 1);
        assert_eq!(store.claim_outbox(1).unwrap().len(), 1);
    }

    #[test]
    fn kind_and_state_round_trip() {
        for k in [OutboxKind::ActionDispatch, OutboxKind::Sync] {
            assert_eq!(OutboxKind::parse(k.as_str()).unwrap(), k);
        }
        for s in [
            OutboxState::Pending,
            OutboxState::InFlight,
            OutboxState::Completed,
            OutboxState::DeadLetter,
        ] {
            assert_eq!(OutboxState::parse(s.as_str()).unwrap(), s);
        }
        assert!(OutboxKind::parse("x").is_err());
    }
}
