use crate::error::StoreError;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// Stores the owner's password hash, replacing any previous one.
pub fn set_password_hash(tx: &Transaction, hash: &str, now: u64) -> Result<(), StoreError> {
    let now = i64::try_from(now).map_err(|_| StoreError::Overflow)?;

    tx.execute(
        "INSERT INTO owner (id, password_hash, updated_at) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET password_hash = ?1, updated_at = ?2",
        params![hash, now],
    )?;

    Ok(())
}

/// The owner's password hash, if one has been set.
pub fn password_hash(conn: &Connection) -> Result<Option<String>, StoreError> {
    Ok(conn
        .query_row("SELECT password_hash FROM owner WHERE id = 1", [], |row| {
            row.get(0)
        })
        .optional()?)
}
