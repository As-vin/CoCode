CREATE TABLE projects (
    id INTEGER PRIMARY KEY,
    root TEXT NOT NULL UNIQUE COLLATE NOCASE,
    name TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT '',
    architecture TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT ''
);
CREATE TABLE project_scans (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id),
    at INTEGER NOT NULL DEFAULT (unixepoch()),
    evidence TEXT NOT NULL,
    warnings TEXT NOT NULL,
    run_id INTEGER REFERENCES ai_runs(id),
    error TEXT
);
CREATE INDEX scans_by_project ON project_scans(project_id, id);
PRAGMA user_version = 3;
