//! `/init` runs: one row per run, holding its phase and its specialists (a JSON list).

use crate::error::{StoreError, conflict_on_unique};
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Row, Transaction, params};

/// A run of `/init`. `phase` is `coordinating|specialists|finishing|done|failed`; `specialists`
/// is a JSON array and `role_profiles` a JSON object (role to profile id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitRunRow {
    pub id: String,
    pub project_id: String,
    pub coordinator_session: String,
    pub phase: String,
    pub specialists: String,
    pub role_profiles: String,
    pub note: String,
    pub created_at: u64,
    pub updated_at: u64,
}

const COLUMNS: &str = "id, project_id, coordinator_session, phase, specialists, role_profiles, \
                       note, created_at, updated_at";

const UNFINISHED: &str = "phase NOT IN ('done', 'failed')";

fn row_to_run(row: &Row) -> Result<InitRunRow, StoreError> {
    Ok(InitRunRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        coordinator_session: row.get(2)?,
        phase: row.get(3)?,
        specialists: row.get(4)?,
        role_profiles: row.get(5)?,
        note: row.get(6)?,
        created_at: from_db(row.get(7)?)?,
        updated_at: from_db(row.get(8)?)?,
    })
}

/// Inserts a run. A project that already has an unfinished run is `StoreError::Conflict`.
pub fn insert_run(tx: &Transaction, run: &InitRunRow) -> Result<(), StoreError> {
    tx.execute(
        &format!("INSERT INTO init_runs ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
        params![
            run.id,
            run.project_id,
            run.coordinator_session,
            run.phase,
            run.specialists,
            run.role_profiles,
            run.note,
            to_db(run.created_at)?,
            to_db(run.updated_at)?
        ],
    )
    .map_err(conflict_on_unique)?;

    Ok(())
}

/// Sets the phase, specialists, note and update time of the run `run.id`; its other fields stay.
/// A missing run is `StoreError::NotFound`.
pub fn update_run(tx: &Transaction, run: &InitRunRow) -> Result<(), StoreError> {
    let changed = tx.execute(
        "UPDATE init_runs SET phase = ?2, specialists = ?3, note = ?4, updated_at = ?5 \
         WHERE id = ?1",
        params![
            run.id,
            run.phase,
            run.specialists,
            run.note,
            to_db(run.updated_at)?
        ],
    )?;

    if changed == 0 {
        return Err(StoreError::NotFound);
    }

    Ok(())
}

pub fn get_run(reader: &Reader, id: &str) -> Result<Option<InitRunRow>, StoreError> {
    let mut stmt = reader.prepare(&format!("SELECT {COLUMNS} FROM init_runs WHERE id = ?1"))?;
    let mut rows = stmt.query(params![id])?;

    rows.next()?.map(row_to_run).transpose()
}

/// The runs that are not `done` or `failed`, oldest first.
pub fn list_unfinished(reader: &Reader) -> Result<Vec<InitRunRow>, StoreError> {
    let mut stmt = reader.prepare(&format!(
        "SELECT {COLUMNS} FROM init_runs WHERE {UNFINISHED} ORDER BY created_at, id"
    ))?;
    let mut rows = stmt.query([])?;
    let mut runs = Vec::new();

    while let Some(row) = rows.next()? {
        runs.push(row_to_run(row)?);
    }

    Ok(runs)
}

/// The project's run that is not `done` or `failed`, if any.
pub fn active_for_project(
    reader: &Reader,
    project_id: &str,
) -> Result<Option<InitRunRow>, StoreError> {
    let mut stmt = reader.prepare(&format!(
        "SELECT {COLUMNS} FROM init_runs WHERE project_id = ?1 AND {UNFINISHED}"
    ))?;
    let mut rows = stmt.query(params![project_id])?;

    rows.next()?.map(row_to_run).transpose()
}
