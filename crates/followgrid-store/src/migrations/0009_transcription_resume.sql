-- Additive: what a transcription run needs to survive a quit or a crash.
-- `transcription_progress` is the resume point per channel (sample index in the spooled 16 kHz
-- audio, and the channel's length). `pending_segments` holds decoded text that readers and search
-- must not see until the whole run is published into `transcript_segments`. Both go with their
-- meeting.

CREATE TABLE transcription_progress (
    meeting_id    TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    source        TEXT NOT NULL CHECK (source IN ('me', 'others')),
    next_sample   INTEGER NOT NULL CHECK (next_sample >= 0),
    total_samples INTEGER NOT NULL CHECK (total_samples >= 0),
    PRIMARY KEY (meeting_id, source)
);

CREATE TABLE pending_segments (
    id          INTEGER PRIMARY KEY,
    meeting_id  TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    source      TEXT NOT NULL CHECK (source IN ('me', 'others')),
    start_ms    INTEGER NOT NULL,
    end_ms      INTEGER NOT NULL,
    text        TEXT NOT NULL,
    confidence  REAL,
    CHECK (end_ms >= start_ms)
);
CREATE INDEX idx_pending_meeting ON pending_segments (meeting_id);
