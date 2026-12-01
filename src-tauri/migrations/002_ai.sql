CREATE TABLE ai_provider (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    endpoint TEXT NOT NULL,
    credential TEXT,
    models TEXT NOT NULL,
    selected_model TEXT NOT NULL
);
CREATE TABLE ai_runs (
    id INTEGER PRIMARY KEY,
    at INTEGER NOT NULL DEFAULT (unixepoch()),
    endpoint TEXT NOT NULL,
    model TEXT NOT NULL,
    instruction TEXT NOT NULL,
    input TEXT NOT NULL,
    elapsed_ms INTEGER NOT NULL,
    result TEXT,
    error TEXT,
    CHECK ((result IS NULL) <> (error IS NULL))
);
PRAGMA user_version = 2;
