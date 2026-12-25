-- When the session's agent connection was opened (ms since the epoch): a holder re-attached
-- after a restart still owes the harness rule when no prompt was sent since then.
ALTER TABLE sessions ADD COLUMN connected_at INTEGER NOT NULL DEFAULT 0;
