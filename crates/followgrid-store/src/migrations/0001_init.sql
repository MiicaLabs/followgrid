-- Initial schema. Enum columns are CHECK-constrained to the exact strings
-- produced by the domain types' `as_str` / `to_db_string`.
--
-- No database has shipped yet, so this file is edited in place instead of adding a
-- table-rebuild migration (SQLite cannot alter a CHECK constraint). Once a release
-- ships, every schema change must be a new numbered migration.

CREATE TABLE meetings (
    id                  TEXT PRIMARY KEY,
    title               TEXT NOT NULL,
    status              TEXT NOT NULL
        CHECK (status IN ('recording', 'processing', 'ready', 'failed')),
    started_at_ms       INTEGER NOT NULL,
    ended_at_ms         INTEGER,
    retention           TEXT NOT NULL DEFAULT 'keep'
        CHECK (retention IN ('keep', 'zero_audio') OR retention GLOB 'days:[0-9]*'),
    -- Set once transcription is final; gates audio purge under zero_audio.
    transcript_complete INTEGER NOT NULL DEFAULT 0 CHECK (transcript_complete IN (0, 1)),
    version             INTEGER NOT NULL DEFAULT 1,
    created_at_ms       INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL
);
CREATE INDEX idx_meetings_started ON meetings (started_at_ms DESC);

CREATE TABLE transcript_segments (
    id          INTEGER PRIMARY KEY,
    meeting_id  TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    source      TEXT NOT NULL CHECK (source IN ('me', 'others')),
    start_ms    INTEGER NOT NULL,
    end_ms      INTEGER NOT NULL,
    text        TEXT NOT NULL,
    confidence  REAL,
    CHECK (end_ms >= start_ms)
);
CREATE INDEX idx_segments_meeting ON transcript_segments (meeting_id, start_ms);

CREATE TABLE notes (
    id            INTEGER PRIMARY KEY,
    meeting_id    TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    -- Offset in milliseconds from the start of the audio recording, not an epoch time.
    -- Also the note's identity within the meeting (see UNIQUE below).
    timestamp_ms  INTEGER NOT NULL,
    doc_json      TEXT NOT NULL,
    content_md    TEXT NOT NULL,
    version       INTEGER NOT NULL DEFAULT 1,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE (meeting_id, timestamp_ms)
);

-- A card is 'approved' if and only if its sync_outbox entry (kind 'action_dispatch')
-- exists: both are written in the same transaction. `source_ts_ms` is an offset from the
-- start of the audio recording, like `notes.timestamp_ms`.
CREATE TABLE action_cards (
    id            TEXT PRIMARY KEY,
    meeting_id    TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    kind          TEXT NOT NULL
        CHECK (kind IN ('gmail_draft', 'hubspot_note', 'linear_issue', 'webhook')),
    state         TEXT NOT NULL
        CHECK (state IN ('draft', 'pending_review', 'approved', 'executed', 'rejected', 'failed')),
    title         TEXT NOT NULL,
    payload_json  TEXT NOT NULL,
    source_quote  TEXT,
    source_ts_ms  INTEGER,
    origin        TEXT NOT NULL CHECK (origin IN ('ai', 'mcp', 'manual')),
    last_error    TEXT,
    version       INTEGER NOT NULL DEFAULT 1,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX idx_actions_meeting ON action_cards (meeting_id);
CREATE INDEX idx_actions_state ON action_cards (state);

-- Metadata for blobs stored in the content-addressed file store. The same
-- hash may be referenced by several meetings (deduplication).
CREATE TABLE audio_blobs (
    id               INTEGER PRIMARY KEY,
    meeting_id       TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    sha256           TEXT NOT NULL CHECK (length(sha256) = 64),
    size_bytes       INTEGER NOT NULL CHECK (size_bytes >= 0),
    start_ms         INTEGER NOT NULL,
    end_ms           INTEGER NOT NULL,
    is_encrypted     INTEGER NOT NULL DEFAULT 0 CHECK (is_encrypted IN (0, 1)),
    created_at_ms    INTEGER NOT NULL,
    last_accessed_ms INTEGER NOT NULL,
    UNIQUE (meeting_id, sha256)
);
CREATE INDEX idx_audio_sha ON audio_blobs (sha256);
CREATE INDEX idx_audio_lru ON audio_blobs (last_accessed_ms);

-- `kind` is frozen to these two values.
CREATE TABLE sync_outbox (
    id              INTEGER PRIMARY KEY,
    kind            TEXT NOT NULL CHECK (kind IN ('action_dispatch', 'entity_sync')),
    entity_id       TEXT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    target          TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    attempts        INTEGER NOT NULL DEFAULT 0,
    max_attempts    INTEGER NOT NULL DEFAULT 5 CHECK (max_attempts > 0),
    next_retry_ms   INTEGER NOT NULL,
    state           TEXT NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending', 'in_flight', 'completed', 'dead_letter')),
    last_error      TEXT,
    created_at_ms   INTEGER NOT NULL,
    updated_at_ms   INTEGER NOT NULL
);
CREATE INDEX idx_outbox_due ON sync_outbox (state, next_retry_ms);

-- Full-text search: external-content indexes kept in sync by triggers, so the
-- text is stored once and meeting deletions cascade into the index.
CREATE VIRTUAL TABLE transcript_fts USING fts5(
    text,
    content = 'transcript_segments',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER transcript_fts_ai AFTER INSERT ON transcript_segments BEGIN
    INSERT INTO transcript_fts (rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER transcript_fts_ad AFTER DELETE ON transcript_segments BEGIN
    INSERT INTO transcript_fts (transcript_fts, rowid, text) VALUES ('delete', old.id, old.text);
END;
CREATE TRIGGER transcript_fts_au AFTER UPDATE ON transcript_segments BEGIN
    INSERT INTO transcript_fts (transcript_fts, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO transcript_fts (rowid, text) VALUES (new.id, new.text);
END;

CREATE VIRTUAL TABLE notes_fts USING fts5(
    content_md,
    content = 'notes',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER notes_fts_ai AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts (rowid, content_md) VALUES (new.id, new.content_md);
END;
CREATE TRIGGER notes_fts_ad AFTER DELETE ON notes BEGIN
    INSERT INTO notes_fts (notes_fts, rowid, content_md) VALUES ('delete', old.id, old.content_md);
END;
CREATE TRIGGER notes_fts_au AFTER UPDATE ON notes BEGIN
    INSERT INTO notes_fts (notes_fts, rowid, content_md) VALUES ('delete', old.id, old.content_md);
    INSERT INTO notes_fts (rowid, content_md) VALUES (new.id, new.content_md);
END;
