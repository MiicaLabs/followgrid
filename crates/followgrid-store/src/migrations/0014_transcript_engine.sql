-- Additive: which engine made the transcript, as 'local' or 'cloud:' and the host of the endpoint
-- (never the path or a key). Null before this column and while the transcript is pending.

ALTER TABLE meetings ADD COLUMN transcript_engine TEXT;
