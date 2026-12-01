CREATE TABLE preferences (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    document TEXT NOT NULL CHECK (json_valid(document))
);

CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    at INTEGER NOT NULL DEFAULT (unixepoch()),
    message TEXT NOT NULL
);

PRAGMA user_version = 1;

