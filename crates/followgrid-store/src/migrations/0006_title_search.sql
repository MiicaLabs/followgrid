-- Full-text index over meeting titles. A table of its own (not external content): `meetings`
-- has no integer key, and a title is short. Deletes look rows up by `meeting_id`, a scan of this
-- small table; move to an external-content index if histories reach tens of thousands.
CREATE VIRTUAL TABLE meetings_fts USING fts5(
    meeting_id UNINDEXED,
    title,
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO meetings_fts (meeting_id, title) SELECT id, title FROM meetings;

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
