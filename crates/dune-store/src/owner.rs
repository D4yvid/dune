use crate::error::StoreError;
use crate::migrate::{SCHEMA_VERSION, peek_version};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use std::path::Path;
use std::time::Duration;

/// How long the unlocked writer waits for a running daemon's write lock.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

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

/// Sets the owner's password hash without taking the store's lock file, so
/// it works while `dune serve` holds the store open.
///
/// Opens its own read-write connection (never creating the file), waits up
/// to 5 s for SQLite's write lock and writes in one transaction. The
/// database must already be at [`SCHEMA_VERSION`]: a missing or
/// unmigrated one is `NotInitialized`, a newer one `SchemaTooNew`.
pub fn set_password_hash_unlocked(path: &Path, hash: &str, now: u64) -> Result<(), StoreError> {
    require_current(peek_version(path)?)?;

    let mut conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;

    conn.busy_timeout(BUSY_TIMEOUT)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Checked again inside the transaction, in case a migration ran meanwhile.
    let version: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;

    require_current(Some(version))?;
    set_password_hash(&tx, hash, now)?;
    tx.commit()?;

    Ok(())
}

fn require_current(found: Option<u32>) -> Result<(), StoreError> {
    match found {
        Some(found) if found == SCHEMA_VERSION => Ok(()),
        Some(found) if found > SCHEMA_VERSION => Err(StoreError::SchemaTooNew {
            found,
            supported: SCHEMA_VERSION,
        }),
        _ => Err(StoreError::NotInitialized),
    }
}
