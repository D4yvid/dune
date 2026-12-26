use crate::error::{StoreError, conflict_on_unique};
use crate::reader::Reader;
use crate::sessions::{COLUMNS, SessionRow, expect_one, row_to_session};
use crate::util::to_db;
use rusqlite::{Transaction, params};

/// Records the folder the session's agent works in (its worktree).
pub fn set_workdir(tx: &Transaction, id: &str, workdir: &str, now: u64) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET workdir = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, workdir, to_db(now)?],
    )?)
}

/// Stores the SHA-256 hex of the session's MCP token, or clears it. A hash another session
/// already holds is `StoreError::Conflict`.
pub fn set_mcp_token(tx: &Transaction, id: &str, hash: Option<&str>) -> Result<(), StoreError> {
    expect_one(
        tx.execute(
            "UPDATE sessions SET mcp_token_hash = ?2 WHERE id = ?1",
            params![id, hash],
        )
        .map_err(conflict_on_unique)?,
    )
}

/// Moves the session from state `from` to `to`, and only then: `false` when it was in another
/// state (a close that came first stays closed) or is gone.
pub fn set_state_if(
    tx: &Transaction,
    id: &str,
    from: &str,
    to: &str,
    now: u64,
) -> Result<bool, StoreError> {
    let changed = tx.execute(
        "UPDATE sessions SET state = ?3, error = NULL, updated_at = ?4 \
         WHERE id = ?1 AND state = ?2",
        params![id, from, to, to_db(now)?],
    )?;

    Ok(changed == 1)
}

/// Marks whether the transcript was cut (history is no longer a full replay).
pub fn set_cut(tx: &Transaction, id: &str, cut: bool) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET cut = ?2 WHERE id = ?1",
        params![id, cut],
    )?)
}

/// Swaps the session's profile. The old engine's ACP session and resume token mean nothing to
/// the new one, so both are cleared.
pub fn set_profile(
    tx: &Transaction,
    id: &str,
    profile_id: &str,
    now: u64,
) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET profile_id = ?2, acp_session_id = NULL, resume_token = NULL, \
         updated_at = ?3 WHERE id = ?1",
        params![id, profile_id, to_db(now)?],
    )?)
}

/// Removes the session's transcript slices and the row. A missing row is `NotFound`.
pub fn delete_session(tx: &Transaction, id: &str) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM session_chunks WHERE session_id = ?1",
        params![id],
    )?;

    expect_one(tx.execute("DELETE FROM sessions WHERE id = ?1", params![id])?)
}

/// The session holding this token hash, if any.
pub fn find_by_token(reader: &Reader, hash: &str) -> Result<Option<SessionRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM sessions WHERE mcp_token_hash = ?1");
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query(params![hash])?;

    rows.next()?.map(row_to_session).transpose()
}
