CREATE TABLE IF NOT EXISTS runtime_sessions (
 id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL, name TEXT NOT NULL,
 started INTEGER NOT NULL DEFAULT(unixepoch()), status TEXT NOT NULL, steps TEXT NOT NULL DEFAULT '',
 resources TEXT NOT NULL DEFAULT '[]', diagnosis TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS runtime_project_recent ON runtime_sessions(project_id,id DESC);
CREATE TABLE IF NOT EXISTS startup_plans (project_id INTEGER PRIMARY KEY, plan TEXT NOT NULL);
PRAGMA user_version = 4;
