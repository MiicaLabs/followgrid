use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Version courante du schéma d'enveloppe.
pub const SCHEMA_VERSION: u32 = 1;

/// Valeurs identiques à la colonne `kind` de `sync_outbox` (`action_dispatch`, `entity_sync`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SyncKind {
    ActionDispatch,
    EntitySync,
}

/// Enveloppe versionnée écrite dans la file `sync_outbox`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SyncEnvelope {
    pub schema_version: u32,
    pub idempotency_key: String,
    pub kind: SyncKind,
    pub entity_id: String,
    pub base_version: u32,
    pub payload_json: String,
    #[ts(type = "number")]
    pub created_at_ms: i64,
}

impl SyncEnvelope {
    #[must_use]
    pub fn new(
        idempotency_key: impl Into<String>,
        kind: SyncKind,
        entity_id: impl Into<String>,
        base_version: u32,
        payload_json: impl Into<String>,
        created_at_ms: i64,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            idempotency_key: idempotency_key.into(),
            kind,
            entity_id: entity_id.into(),
            base_version,
            payload_json: payload_json.into(),
            created_at_ms,
        }
    }
}
