-- Additive: a title the user typed is kept; the one a summary suggests only replaces the default.

ALTER TABLE meetings ADD COLUMN title_custom INTEGER NOT NULL DEFAULT 0
    CHECK (title_custom IN (0, 1));
