-- Worktree sessions, MCP tokens, quota sleeps, the process registry and usage history.
ALTER TABLE sessions ADD COLUMN mode TEXT NOT NULL DEFAULT 'project-root';
ALTER TABLE sessions ADD COLUMN workdir TEXT;
ALTER TABLE sessions ADD COLUMN branch TEXT;
ALTER TABLE sessions ADD COLUMN base_branch TEXT;
ALTER TABLE sessions ADD COLUMN mcp_token_hash TEXT;
ALTER TABLE sessions ADD COLUMN cut INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX sessions_by_token ON sessions(mcp_token_hash) WHERE mcp_token_hash IS NOT NULL;

CREATE TABLE engine_sleeps (engine TEXT NOT NULL, account TEXT NOT NULL, until INTEGER NOT NULL,
    reason TEXT NOT NULL, started_at INTEGER NOT NULL, PRIMARY KEY (engine, account));

-- No foreign key on session_id: history outlives deleted sessions.
CREATE TABLE processes (id INTEGER PRIMARY KEY, pid INTEGER NOT NULL, start_time INTEGER NOT NULL,
    role TEXT NOT NULL, unix_user TEXT NOT NULL, parent_pid INTEGER, session_id TEXT, agent TEXT,
    project_id TEXT, task_run TEXT, command TEXT NOT NULL, started_at INTEGER NOT NULL,
    exited_at INTEGER, exit_status INTEGER, UNIQUE (pid, start_time));
CREATE INDEX processes_live ON processes(exited_at) WHERE exited_at IS NULL;

CREATE TABLE process_usage_minutely (scope TEXT NOT NULL, minute INTEGER NOT NULL,
    cpu_avg REAL NOT NULL, rss_avg INTEGER NOT NULL, rss_max INTEGER NOT NULL,
    read_bytes INTEGER, write_bytes INTEGER, PRIMARY KEY (scope, minute));
