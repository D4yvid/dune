use crate::error::StoreError;
use rusqlite::{Connection, OpenFlags, Transaction};
use std::path::{Path, PathBuf};

/// Migration SQL files, applied in order. Index + 1 is the version they reach.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_agents.sql"),
    include_str!("../migrations/0003_session_connected_at.sql"),
    include_str!("../migrations/0004_agent_services.sql"),
    include_str!("../migrations/0005_init_runs.sql"),
];

/// The schema version this build of the store understands.
pub const SCHEMA_VERSION: u32 = 5;

/// Reads `user_version` through a read-only connection, so nothing is written.
/// Returns `None` when the file does not exist or is empty.
pub(crate) fn peek_version(path: &Path) -> Result<Option<u32>, StoreError> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() > 0 => {}
        Ok(_) => return Ok(None),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    }

    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    Ok(Some(user_version(&conn)?))
}

fn user_version(conn: &Connection) -> Result<u32, StoreError> {
    Ok(conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

/// Refuses a database written by a newer dune. Returns the on-disk version.
pub(crate) fn check_version(path: &Path) -> Result<Option<u32>, StoreError> {
    let found = peek_version(path)?;

    match found {
        Some(found) if found > SCHEMA_VERSION => Err(StoreError::SchemaTooNew {
            found,
            supported: SCHEMA_VERSION,
        }),
        other => Ok(other),
    }
}

/// Backs up a non-empty, outdated database to `<path>.bak-v<old>`.
///
/// Uses `VACUUM INTO`, so rows committed to the write-ahead log but not yet
/// checkpointed are included (a plain file copy would miss them). The backup is
/// created private to the owner before SQLite fills it.
pub(crate) fn backup_if_needed(path: &Path, found: Option<u32>) -> Result<(), StoreError> {
    if let Some(old) = found.filter(|old| *old < SCHEMA_VERSION) {
        let backup = sibling(path, &format!("bak-v{old}"));
        // VACUUM INTO takes its target as SQL text, so it must be valid UTF-8.
        let target = backup.to_str().ok_or(StoreError::NonUtf8Path)?;

        // A leftover from an interrupted earlier attempt would make VACUUM INTO fail.
        match std::fs::remove_file(&backup) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }

        crate::create_private(&backup)?;

        let conn = Connection::open(path)?;

        // SQLite accepts an existing target only when it is empty.
        conn.execute("VACUUM INTO ?1", [target])?;
    }

    Ok(())
}

/// Applies pending migrations, one transaction per file.
pub(crate) fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let current = user_version(conn)?;

    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let target = u32::try_from(index + 1).map_err(|_| StoreError::Overflow)?;

        if target > current {
            let tx = conn.transaction()?;

            apply(&tx, sql, target)?;
            tx.commit()?;
        }
    }

    Ok(())
}

fn apply(tx: &Transaction, sql: &str, target: u32) -> Result<(), StoreError> {
    tx.execute_batch(sql)?;
    tx.pragma_update(None, "user_version", target)?;

    Ok(())
}

/// `<path>.<suffix>` next to the database file.
pub(crate) fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();

    name.push(".");
    name.push(suffix);

    PathBuf::from(name)
}
