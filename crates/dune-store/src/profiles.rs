use crate::error::{StoreError, conflict_on_unique};
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Row, Transaction, params};

/// An engine profile. `command` is a JSON array of strings, when set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub account: String,
    pub model: Option<String>,
    pub command: Option<String>,
    pub created_at: u64,
}

const COLUMNS: &str = "id, name, engine, account, model, command, created_at";

fn row_to_profile(row: &Row) -> Result<ProfileRow, StoreError> {
    Ok(ProfileRow {
        id: row.get(0)?,
        name: row.get(1)?,
        engine: row.get(2)?,
        account: row.get(3)?,
        model: row.get(4)?,
        command: row.get(5)?,
        created_at: from_db(row.get(6)?)?,
    })
}

/// A duplicate name is `StoreError::Conflict`.
pub fn insert_profile(tx: &Transaction, profile: &ProfileRow) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO engine_profiles (id, name, engine, account, model, command, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            profile.id,
            profile.name,
            profile.engine,
            profile.account,
            profile.model,
            profile.command,
            to_db(profile.created_at)?
        ],
    )
    .map_err(conflict_on_unique)?;

    Ok(())
}

/// All profiles, oldest first.
pub fn list_profiles(reader: &Reader) -> Result<Vec<ProfileRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM engine_profiles ORDER BY created_at, id");
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut profiles = Vec::new();

    while let Some(row) = rows.next()? {
        profiles.push(row_to_profile(row)?);
    }

    Ok(profiles)
}

pub fn get_profile(reader: &Reader, id: &str) -> Result<Option<ProfileRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM engine_profiles WHERE id = ?1");
    let mut stmt = reader.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    rows.next()?.map(row_to_profile).transpose()
}
