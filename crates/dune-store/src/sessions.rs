use crate::error::{StoreError, conflict_on_unique};
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Row, Transaction, params};

pub use crate::sessions_more::{
    delete_session, find_by_token, set_cut, set_mcp_token, set_profile, set_state_if, set_workdir,
};

/// A session row. `state` is the wire name of the session state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: String,
    pub project_id: Option<String>,
    pub profile_id: String,
    pub title: String,
    pub state: String,
    pub error: Option<String>,
    pub acp_session_id: Option<String>,
    pub resume_token: Option<String>,
    pub holder_socket: Option<String>,
    pub last_applied_seq: u64,
    pub created_at: u64,
    pub updated_at: u64,
    /// `project-root` or `worktree`.
    pub mode: String,
    pub workdir: Option<String>,
    pub branch: Option<String>,
    pub base_branch: Option<String>,
    /// SHA-256 hex of the session's MCP token; the token itself is never stored.
    pub mcp_token_hash: Option<String>,
    pub cut: bool,
}

pub(crate) const COLUMNS: &str = "id, project_id, profile_id, title, state, error, acp_session_id, \
                       resume_token, holder_socket, last_applied_seq, created_at, updated_at, \
                       mode, workdir, branch, base_branch, mcp_token_hash, cut";

pub(crate) fn row_to_session(row: &Row) -> Result<SessionRow, StoreError> {
    Ok(SessionRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        profile_id: row.get(2)?,
        title: row.get(3)?,
        state: row.get(4)?,
        error: row.get(5)?,
        acp_session_id: row.get(6)?,
        resume_token: row.get(7)?,
        holder_socket: row.get(8)?,
        last_applied_seq: from_db(row.get(9)?)?,
        created_at: from_db(row.get(10)?)?,
        updated_at: from_db(row.get(11)?)?,
        mode: row.get(12)?,
        workdir: row.get(13)?,
        branch: row.get(14)?,
        base_branch: row.get(15)?,
        mcp_token_hash: row.get(16)?,
        cut: row.get(17)?,
    })
}

/// The profile and project must exist (foreign keys are enforced, as
/// `StoreError::Sqlite`); a duplicate id is `StoreError::Conflict`.
pub fn insert_session(tx: &Transaction, session: &SessionRow) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO sessions (id, project_id, profile_id, title, state, error, \
         acp_session_id, resume_token, holder_socket, last_applied_seq, created_at, updated_at, \
         mode, workdir, branch, base_branch, mcp_token_hash, cut) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            session.id,
            session.project_id,
            session.profile_id,
            session.title,
            session.state,
            session.error,
            session.acp_session_id,
            session.resume_token,
            session.holder_socket,
            to_db(session.last_applied_seq)?,
            to_db(session.created_at)?,
            to_db(session.updated_at)?,
            session.mode,
            session.workdir,
            session.branch,
            session.base_branch,
            session.mcp_token_hash,
            session.cut
        ],
    )
    .map_err(conflict_on_unique)?;

    Ok(())
}

/// Sessions of one project, or all of them, newest update first.
pub fn list_sessions(
    reader: &Reader,
    project: Option<&str>,
) -> Result<Vec<SessionRow>, StoreError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM sessions WHERE (?1 IS NULL OR project_id = ?1) \
         ORDER BY updated_at DESC, id"
    );
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query(params![project])?;
    let mut sessions = Vec::new();

    while let Some(row) = rows.next()? {
        sessions.push(row_to_session(row)?);
    }

    Ok(sessions)
}

pub fn get_session(reader: &Reader, id: &str) -> Result<Option<SessionRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM sessions WHERE id = ?1");
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    rows.next()?.map(row_to_session).transpose()
}

pub(crate) fn expect_one(changed: usize) -> Result<(), StoreError> {
    if changed == 0 {
        return Err(StoreError::NotFound);
    }

    Ok(())
}

/// Sets the state and its error text (cleared when `None`).
pub fn set_state(
    tx: &Transaction,
    id: &str,
    state: &str,
    error: Option<&str>,
    now: u64,
) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET state = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, state, error, to_db(now)?],
    )?)
}

/// Records how to reach the agent again: ACP session id, resume token, holder socket.
pub fn set_connection(
    tx: &Transaction,
    id: &str,
    acp_session_id: &str,
    resume_token: Option<&str>,
    holder_socket: &str,
    now: u64,
) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET acp_session_id = ?2, resume_token = ?3, holder_socket = ?4, \
         updated_at = ?5 WHERE id = ?1",
        params![id, acp_session_id, resume_token, holder_socket, to_db(now)?],
    )?)
}

/// Records when the agent connection was opened (ms since the epoch).
pub fn set_connected_at(tx: &Transaction, id: &str, at: u64) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET connected_at = ?2 WHERE id = ?1",
        params![id, to_db(at)?],
    )?)
}

/// When the session's agent connection was opened; `None` for an unknown session.
pub fn connected_at(reader: &Reader, id: &str) -> Result<Option<u64>, StoreError> {
    let mut stmt = reader.prepare("SELECT connected_at FROM sessions WHERE id = ?1")?;
    let mut rows = stmt.query(params![id])?;

    rows.next()?.map(|row| from_db(row.get(0)?)).transpose()
}

pub fn set_title(tx: &Transaction, id: &str, title: &str, now: u64) -> Result<(), StoreError> {
    expect_one(tx.execute(
        "UPDATE sessions SET title = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, title, to_db(now)?],
    )?)
}

/// How many sessions each project has in each state, as `(project id, state, count)`; sessions
/// without a project are left out.
pub fn count_by_project_and_state(
    reader: &Reader,
) -> Result<Vec<(String, String, u64)>, StoreError> {
    let mut stmt = reader.prepare(
        "SELECT project_id, state, COUNT(*) FROM sessions \
         WHERE project_id IS NOT NULL GROUP BY project_id, state",
    )?;
    let mut rows = stmt.query([])?;
    let mut counts = Vec::new();

    while let Some(row) = rows.next()? {
        counts.push((row.get(0)?, row.get(1)?, from_db(row.get(2)?)?));
    }

    Ok(counts)
}
