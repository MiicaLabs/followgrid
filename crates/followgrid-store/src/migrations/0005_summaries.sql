-- Additive: versioned post-call summaries. A new version never replaces an older one;
-- `content_json` is the validated summary body. Rows go with their meeting.

CREATE TABLE meeting_summaries (
    id            INTEGER PRIMARY KEY,
    meeting_id    TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    version       INTEGER NOT NULL CHECK (version >= 1),
    created_at_ms INTEGER NOT NULL,
    model         TEXT NOT NULL,
    truncated     INTEGER NOT NULL DEFAULT 0 CHECK (truncated IN (0, 1)),
    content_json  TEXT NOT NULL,
    UNIQUE (meeting_id, version)
);
