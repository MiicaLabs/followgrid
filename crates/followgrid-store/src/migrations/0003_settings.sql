-- Additive: user settings as key/value text; absent keys mean the built-in default.

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;
