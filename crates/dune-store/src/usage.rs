use crate::error::StoreError;
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Transaction, params};

/// One minute of resource usage for a scope (the host, a session, a project).
#[derive(Debug, Clone, PartialEq)]
pub struct UsageRow {
    pub scope: String,
    pub minute: u64,
    pub cpu_avg: f64,
    pub rss_avg: u64,
    pub rss_max: u64,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
}

/// Inserts the row, replacing the one for the same scope and minute.
pub fn put_usage(tx: &Transaction, row: &UsageRow) -> Result<(), StoreError> {
    tx.execute(
        "INSERT OR REPLACE INTO process_usage_minutely \
         (scope, minute, cpu_avg, rss_avg, rss_max, read_bytes, write_bytes) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            row.scope,
            to_db(row.minute)?,
            row.cpu_avg,
            to_db(row.rss_avg)?,
            to_db(row.rss_max)?,
            row.read_bytes.map(to_db).transpose()?,
            row.write_bytes.map(to_db).transpose()?
        ],
    )?;

    Ok(())
}

/// Rows of `scope` with `from <= minute <= to`, oldest first.
pub fn usage_range(
    reader: &Reader,
    scope: &str,
    from: u64,
    to: u64,
) -> Result<Vec<UsageRow>, StoreError> {
    let mut stmt = reader.prepare(
        "SELECT scope, minute, cpu_avg, rss_avg, rss_max, read_bytes, write_bytes \
         FROM process_usage_minutely WHERE scope = ?1 AND minute BETWEEN ?2 AND ?3 \
         ORDER BY minute",
    )?;

    let mut rows = stmt.query(params![scope, to_db(from)?, to_db(to)?])?;
    let mut usage = Vec::new();

    while let Some(row) = rows.next()? {
        usage.push(UsageRow {
            scope: row.get(0)?,
            minute: from_db(row.get(1)?)?,
            cpu_avg: row.get(2)?,
            rss_avg: from_db(row.get(3)?)?,
            rss_max: from_db(row.get(4)?)?,
            read_bytes: row.get::<_, Option<i64>>(5)?.map(from_db).transpose()?,
            write_bytes: row.get::<_, Option<i64>>(6)?.map(from_db).transpose()?,
        });
    }

    Ok(usage)
}

/// Deletes rows older than `before` (exclusive); returns how many went.
pub fn prune_usage(tx: &Transaction, before: u64) -> Result<usize, StoreError> {
    Ok(tx.execute(
        "DELETE FROM process_usage_minutely WHERE minute < ?1",
        params![to_db(before)?],
    )?)
}
