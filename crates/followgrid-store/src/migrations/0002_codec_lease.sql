-- Additive: audio codec and outbox lease. Existing audio rows were written as Opus.
-- `claimed_until` is a unix-ms deadline; an `in_flight` entry past it is claimable again
-- (a crashed worker never acknowledged it). NULL when the entry is not leased.

ALTER TABLE audio_blobs
    ADD COLUMN codec TEXT NOT NULL DEFAULT 'opus'
        CHECK (codec IN ('opus', 'pcm_s16le'));

ALTER TABLE sync_outbox ADD COLUMN claimed_until INTEGER;
