use crate::error::StoreError;
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Row, Transaction, params};

/// A process the registry saw. `(pid, start_time)` identifies it across pid reuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessRow {
    pub pid: u32,
    pub start_time: u64,
    pub role: String,
    pub unix_user: String,
    pub parent_pid: Option<u32>,
    pub session_id: Option<String>,
    pub project_id: Option<String>,
    pub command: String,
    pub started_at: u64,
    pub exited_at: Option<u64>,
    pub exit_status: Option<i32>,
}

const COLUMNS: &str = "pid, start_time, role, unix_user, parent_pid, session_id, project_id, \
                       command, started_at, exited_at, exit_status";

fn row_to_process(row: &Row) -> Result<ProcessRow, StoreError> {
    Ok(ProcessRow {
        pid: u32::try_from(row.get::<_, i64>(0)?).map_err(|_| StoreError::Overflow)?,
        start_time: from_db(row.get(1)?)?,
        role: row.get(2)?,
        unix_user: row.get(3)?,
        parent_pid: row
            .get::<_, Option<i64>>(4)?
            .map(u32::try_from)
            .transpose()
            .map_err(|_| StoreError::Overflow)?,
        session_id: row.get(5)?,
        project_id: row.get(6)?,
        command: row.get(7)?,
        started_at: from_db(row.get(8)?)?,
        exited_at: row.get::<_, Option<i64>>(9)?.map(from_db).transpose()?,
        exit_status: row.get(10)?,
    })
}

/// Records a process; `false` when `(pid, start_time)` is already recorded.
pub fn record_process(tx: &Transaction, process: &ProcessRow) -> Result<bool, StoreError> {
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO processes (pid, start_time, role, unix_user, parent_pid, \
         session_id, project_id, command, started_at, exited_at, exit_status) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            process.pid,
            to_db(process.start_time)?,
            process.role,
            process.unix_user,
            process.parent_pid,
            process.session_id,
            process.project_id,
            process.command,
            to_db(process.started_at)?,
            process.exited_at.map(to_db).transpose()?,
            process.exit_status
        ],
    )?;

    Ok(inserted > 0)
}

/// Marks the process exited at `at`, with its exit status when known.
pub fn mark_exited(
    tx: &Transaction,
    pid: u32,
    start_time: u64,
    at: u64,
    status: Option<i32>,
) -> Result<(), StoreError> {
    tx.execute(
        "UPDATE processes SET exited_at = ?3, exit_status = ?4 WHERE pid = ?1 AND start_time = ?2",
        params![pid, to_db(start_time)?, to_db(at)?, status],
    )?;

    Ok(())
}

fn collect(reader: &Reader, sql: &str, limit: Option<i64>) -> Result<Vec<ProcessRow>, StoreError> {
    let mut stmt = reader.prepare(sql)?;
    let mut rows = match limit {
        Some(limit) => stmt.query(params![limit])?,
        None => stmt.query([])?,
    };

    let mut processes = Vec::new();

    while let Some(row) = rows.next()? {
        processes.push(row_to_process(row)?);
    }

    Ok(processes)
}

/// Processes not yet exited, oldest first.
pub fn list_live(reader: &Reader) -> Result<Vec<ProcessRow>, StoreError> {
    let sql =
        format!("SELECT {COLUMNS} FROM processes WHERE exited_at IS NULL ORDER BY started_at, pid");

    collect(reader, &sql, None)
}

/// The `limit` most recently started processes, newest first.
pub fn list_history(reader: &Reader, limit: u32) -> Result<Vec<ProcessRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM processes ORDER BY started_at DESC, id DESC LIMIT ?1");

    collect(reader, &sql, Some(i64::from(limit)))
}
