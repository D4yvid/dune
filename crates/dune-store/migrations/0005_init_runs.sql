-- /init runs: a coordinator session, then specialist sessions, until the run is done or failed.
-- No foreign key on coordinator_session: the run's history outlives a deleted session.
CREATE TABLE init_runs (id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    coordinator_session TEXT NOT NULL, phase TEXT NOT NULL, specialists TEXT NOT NULL DEFAULT '[]',
    -- The profile of each role, settled when the run starts (a JSON object), and what the run
    -- wants the owner to know (roles dropped, a fallback to the default list, why it failed).
    role_profiles TEXT NOT NULL DEFAULT '{}', note TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
-- One run at a time per project.
CREATE UNIQUE INDEX init_runs_one_active ON init_runs(project_id)
    WHERE phase NOT IN ('done', 'failed');
