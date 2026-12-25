use crate::error::StoreError;
use rusqlite::{Connection, Row, Transaction, params};

/// A paired device. Never carries the token hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub last_seen: Option<u64>,
}

const COLUMNS: &str = "id, name, created_at, last_seen";

fn to_db(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Overflow)
}

fn from_db(value: i64) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(|_| StoreError::Overflow)
}

fn row_to_device(row: &Row) -> Result<DeviceRow, StoreError> {
    let last_seen: Option<i64> = row.get(3)?;

    Ok(DeviceRow {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: from_db(row.get(2)?)?,
        last_seen: last_seen.map(from_db).transpose()?,
    })
}

pub fn insert_device(
    tx: &Transaction,
    id: &str,
    name: &str,
    token_hash: &str,
    now: u64,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO devices (id, name, token_hash, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, name, token_hash, to_db(now)?],
    )?;

    Ok(())
}

/// Finds a device by token hash, ignoring revoked ones.
pub fn device_by_token_hash(
    conn: &Connection,
    token_hash: &str,
) -> Result<Option<DeviceRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM devices WHERE token_hash = ?1 AND revoked_at IS NULL");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![token_hash])?;

    rows.next()?.map(row_to_device).transpose()
}

/// All devices that are not revoked, oldest first.
pub fn list_devices(conn: &Connection) -> Result<Vec<DeviceRow>, StoreError> {
    let sql =
        format!("SELECT {COLUMNS} FROM devices WHERE revoked_at IS NULL ORDER BY created_at, id");

    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut devices = Vec::new();

    while let Some(row) = rows.next()? {
        devices.push(row_to_device(row)?);
    }

    Ok(devices)
}

/// Revokes a device; `NotFound` if it does not exist or is already revoked.
pub fn revoke_device(tx: &Transaction, id: &str, now: u64) -> Result<(), StoreError> {
    let changed = tx.execute(
        "UPDATE devices SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        params![id, to_db(now)?],
    )?;

    if changed == 0 {
        return Err(StoreError::NotFound);
    }

    Ok(())
}

pub fn touch_device(tx: &Transaction, id: &str, now: u64) -> Result<(), StoreError> {
    tx.execute(
        "UPDATE devices SET last_seen = ?2 WHERE id = ?1",
        params![id, to_db(now)?],
    )?;

    Ok(())
}
