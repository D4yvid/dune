use crate::error::{StoreError, conflict_on_unique};
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Row, Transaction, params};

/// A project folder under the work root. `settings` is a JSON object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub path: String,
    pub created_at: u64,
    pub settings: String,
}

/// The path of a project whose folder is still being made (`pending:<id>`). Such a project is
/// hidden from [`list_projects`] and [`get_project`], so nothing can start on it.
pub const PENDING_PREFIX: &str = "pending:";

const COLUMNS: &str = "id, name, path, created_at, settings";

fn row_to_project(row: &Row) -> Result<ProjectRow, StoreError> {
    Ok(ProjectRow {
        id: row.get(0)?,
        name: row.get(1)?,
        path: row.get(2)?,
        created_at: from_db(row.get(3)?)?,
        settings: row.get(4)?,
    })
}

/// A duplicate name or path is `StoreError::Conflict`.
pub fn insert_project(tx: &Transaction, project: &ProjectRow) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO projects (id, name, path, created_at, settings) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            project.id,
            project.name,
            project.path,
            to_db(project.created_at)?,
            project.settings
        ],
    )
    .map_err(conflict_on_unique)?;

    Ok(())
}

/// All projects whose folder exists, oldest first.
pub fn list_projects(reader: &Reader) -> Result<Vec<ProjectRow>, StoreError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM projects WHERE path NOT LIKE 'pending:%' ORDER BY created_at, id"
    );
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut projects = Vec::new();

    while let Some(row) = rows.next()? {
        projects.push(row_to_project(row)?);
    }

    Ok(projects)
}

/// A project whose folder exists.
pub fn get_project(reader: &Reader, id: &str) -> Result<Option<ProjectRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM projects WHERE id = ?1 AND path NOT LIKE 'pending:%'");
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    rows.next()?.map(row_to_project).transpose()
}

/// Sets the folder of a project reserved earlier. A path another project holds is `Conflict`.
pub fn set_project_path(tx: &Transaction, id: &str, path: &str) -> Result<(), StoreError> {
    let changed = tx
        .execute(
            "UPDATE projects SET path = ?2 WHERE id = ?1",
            params![id, path],
        )
        .map_err(conflict_on_unique)?;

    if changed != 1 {
        return Err(StoreError::NotFound);
    }

    Ok(())
}

/// Removes a project that has no sessions (a failed reservation).
pub fn delete_project(tx: &Transaction, id: &str) -> Result<(), StoreError> {
    tx.execute("DELETE FROM projects WHERE id = ?1", params![id])?;

    Ok(())
}

/// Deletes every reservation left by a daemon that died while making a folder; returns how many.
pub fn delete_pending_projects(tx: &Transaction) -> Result<usize, StoreError> {
    Ok(tx.execute("DELETE FROM projects WHERE path LIKE 'pending:%'", [])?)
}
