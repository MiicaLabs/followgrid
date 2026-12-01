-- Transcript passages with their embedding vectors (little-endian f32, L2-normalised), searched
-- by cosine similarity in Rust. `model` names the embedding model, so vectors of another model
-- are never compared. Erased with the meeting.
CREATE TABLE passages (
    id         INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    start_ms   INTEGER NOT NULL,
    end_ms     INTEGER NOT NULL,
    text       TEXT NOT NULL,
    model      TEXT NOT NULL,
    embedding  BLOB NOT NULL
);
CREATE INDEX idx_passages_meeting ON passages (meeting_id);
CREATE INDEX idx_passages_model ON passages (model);
