-- Additive: what happened to each meeting's transcript and summary, so the app reports a missing
-- one from what was recorded rather than from today's settings. Existing rows are inferred.

ALTER TABLE meetings ADD COLUMN transcript_state TEXT NOT NULL DEFAULT 'pending'
    CHECK (transcript_state IN ('pending', 'done', 'failed', 'unavailable'));
ALTER TABLE meetings ADD COLUMN summary_state TEXT NOT NULL DEFAULT 'pending'
    CHECK (summary_state IN ('pending', 'done', 'failed', 'unavailable', 'empty'));

UPDATE meetings SET transcript_state = CASE
    WHEN status IN ('recording', 'processing', 'preparing') THEN 'pending'
    WHEN status = 'failed' THEN 'failed'
    WHEN EXISTS (SELECT 1 FROM transcript_segments s WHERE s.meeting_id = meetings.id) THEN 'done'
    ELSE 'unavailable'
END;

UPDATE meetings SET summary_state = CASE
    WHEN EXISTS (SELECT 1 FROM meeting_summaries s WHERE s.meeting_id = meetings.id) THEN 'done'
    WHEN status IN ('recording', 'processing', 'preparing') THEN 'pending'
    WHEN transcript_state = 'done' THEN 'unavailable'
    ELSE 'empty'
END;
