-- Adds the `preparing` meeting status. SQLite cannot alter a CHECK constraint, so `meetings` is
-- rebuilt under the documented procedure. The runner applies this migration with foreign keys
-- off (dropping `meetings` with them on would cascade into every child table) and runs a
-- foreign-key check before committing. Indexes and triggers go with the old table, so they
-- are recreated here, the triggers after the copy so the title index is not filled twice.

CREATE TABLE meetings_new (
    id                  TEXT PRIMARY KEY,
    title               TEXT NOT NULL,
    status              TEXT NOT NULL
        CHECK (status IN ('recording', 'processing', 'preparing', 'ready', 'failed')),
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

INSERT INTO meetings_new (
    id, title, status, started_at_ms, ended_at_ms, retention, transcript_complete,
    version, created_at_ms, updated_at_ms
)
SELECT
    id, title, status, started_at_ms, ended_at_ms, retention, transcript_complete,
    version, created_at_ms, updated_at_ms
FROM meetings;

DROP TABLE meetings;
ALTER TABLE meetings_new RENAME TO meetings;

CREATE INDEX idx_meetings_started ON meetings (started_at_ms DESC);

CREATE TRIGGER meetings_fts_ai AFTER INSERT ON meetings BEGIN
    INSERT INTO meetings_fts (meeting_id, title) VALUES (new.id, new.title);
END;
CREATE TRIGGER meetings_fts_ad AFTER DELETE ON meetings BEGIN
    DELETE FROM meetings_fts WHERE meeting_id = old.id;
END;
CREATE TRIGGER meetings_fts_au AFTER UPDATE OF title ON meetings BEGIN
    DELETE FROM meetings_fts WHERE meeting_id = old.id;
    INSERT INTO meetings_fts (meeting_id, title) VALUES (new.id, new.title);
END;
