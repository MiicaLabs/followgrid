-- Additive: a transcript made from the recorded track, where both voices are mixed, cannot tell
-- who spoke; the app says so instead of attributing every line to the other side.

ALTER TABLE meetings ADD COLUMN voices_mixed INTEGER NOT NULL DEFAULT 0
    CHECK (voices_mixed IN (0, 1));
