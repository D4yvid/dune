use crate::error::StoreError;
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Transaction, params};

/// An engine account asleep until `until` (ms since the epoch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepRow {
    pub engine: String,
    pub account: String,
    pub until: u64,
    pub reason: String,
    pub started_at: u64,
}

/// Inserts the sleep, or replaces the one the account already has.
pub fn put_sleep(tx: &Transaction, sleep: &SleepRow) -> Result<(), StoreError> {
    tx.execute(
        "INSERT OR REPLACE INTO engine_sleeps (engine, account, until, reason, started_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            sleep.engine,
            sleep.account,
            to_db(sleep.until)?,
            sleep.reason,
            to_db(sleep.started_at)?
        ],
    )?;

    Ok(())
}

/// Removes the account's sleep; nothing happens when it has none.
pub fn clear_sleep(tx: &Transaction, engine: &str, account: &str) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM engine_sleeps WHERE engine = ?1 AND account = ?2",
        params![engine, account],
    )?;

    Ok(())
}

/// Removes the account's sleep only when it ends at or before `until` (ms): a sleep stored
/// after the one that was due (the account slept again) stays.
pub fn clear_sleep_until(
    tx: &Transaction,
    engine: &str,
    account: &str,
    until: u64,
) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM engine_sleeps WHERE engine = ?1 AND account = ?2 AND until <= ?3",
        params![engine, account, to_db(until)?],
    )?;

    Ok(())
}

/// Every sleep, soonest wake first.
pub fn list_sleeps(reader: &Reader) -> Result<Vec<SleepRow>, StoreError> {
    let mut stmt = reader.prepare(
        "SELECT engine, account, until, reason, started_at FROM engine_sleeps \
         ORDER BY until, engine, account",
    )?;

    let mut rows = stmt.query([])?;
    let mut sleeps = Vec::new();

    while let Some(row) = rows.next()? {
        sleeps.push(SleepRow {
            engine: row.get(0)?,
            account: row.get(1)?,
            until: from_db(row.get(2)?)?,
            reason: row.get(3)?,
            started_at: from_db(row.get(4)?)?,
        });
    }

    Ok(sleeps)
}
