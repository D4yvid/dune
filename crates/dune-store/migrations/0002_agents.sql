CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    path TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    settings TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE engine_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    engine TEXT NOT NULL,
    account TEXT NOT NULL,
    model TEXT,
    command TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id),
    profile_id TEXT NOT NULL REFERENCES engine_profiles(id),
    title TEXT NOT NULL,
    state TEXT NOT NULL,
    error TEXT,
    acp_session_id TEXT,
    resume_token TEXT,
    holder_socket TEXT,
    last_applied_seq INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX sessions_by_project ON sessions(project_id);

CREATE TABLE session_chunks (
    session_id TEXT NOT NULL REFERENCES sessions(id),
    idx INTEGER NOT NULL,
    body BLOB NOT NULL,
    PRIMARY KEY (session_id, idx)
);
