//! SQLite store: one writer thread, read-only readers, gated migrations.

pub mod chunks;
pub mod devices;
mod error;
pub mod init_runs;
mod migrate;
pub mod owner;
pub mod processes;
pub mod profiles;
pub mod projects;
mod reader;
pub mod sessions;
mod sessions_more;
pub mod sleeps;
pub mod usage;
mod util;
mod writer;

pub use error::StoreError;
pub use migrate::SCHEMA_VERSION;
pub use reader::Reader;

use rusqlite::{Connection, Transaction};
use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use writer::Writer;

/// Mode of every file the store creates: owner read and write only.
const PRIVATE_FILE: u32 = 0o600;

/// The daemon's database. Holds an exclusive lock file for its whole life.
pub struct Store {
    path: PathBuf,
    // Field order matters: the writer (and its connection) drops before the lock.
    writer: Writer,
    _lock: File,
}

impl Store {
    /// Opens or creates the database: lock, version check, backup, migrate, WAL.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let lock = take_lock(path)?;
        let found = migrate::check_version(path)?;

        migrate::backup_if_needed(path, found)?;
        create_private(path)?;

        let mut conn = Connection::open(path)?;

        conn.pragma_update(None, "foreign_keys", true)?;
        migrate::migrate(&mut conn)?;
        enable_wal(&conn)?;

        Ok(Self {
            path: path.to_owned(),
            writer: Writer::start(conn)?,
            _lock: lock,
        })
    }

    /// A new read-only connection.
    pub fn reader(&self) -> Result<Reader, StoreError> {
        Reader::open(&self.path)
    }

    /// Runs `f` on the writer thread in one transaction; an `Err` rolls back.
    pub async fn write<T, F>(&self, f: F) -> Result<T, StoreError>
    where
        F: FnOnce(&Transaction) -> Result<T, StoreError> + Send + 'static,
        T: Send + 'static,
    {
        self.writer.run(f).await
    }
}

/// Switches to write-ahead logging and verifies SQLite agreed; the pragma
/// answers with the mode actually in force (for example `memory` or `delete`
/// when WAL is not possible), and running without WAL is not supported.
fn enable_wal(conn: &Connection) -> Result<(), StoreError> {
    let mode: String =
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;

    if mode.eq_ignore_ascii_case("wal") {
        Ok(())
    } else {
        Err(StoreError::WalUnavailable(mode))
    }
}

/// Creates the database file readable by its owner only, if it is missing.
/// SQLite gives the `-wal` and `-shm` files the same mode.
fn create_private(path: &Path) -> Result<(), StoreError> {
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(PRIVATE_FILE)
        .open(path)
    {
        Ok(_) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn take_lock(path: &Path) -> Result<File, StoreError> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(PRIVATE_FILE)
        .open(migrate::sibling(path, "lock"))?;

    match fs4::FileExt::try_lock(&file) {
        Ok(()) => Ok(file),
        Err(fs4::TryLockError::WouldBlock) => Err(StoreError::Locked),
        Err(fs4::TryLockError::Error(err)) => Err(err.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_refused_by_sqlite_is_an_error() {
        // An in-memory database cannot use WAL and answers `memory`.
        let conn = Connection::open_in_memory().unwrap();

        assert!(matches!(
            enable_wal(&conn),
            Err(StoreError::WalUnavailable(mode)) if mode == "memory"
        ));
    }

    #[test]
    fn wal_is_enabled_on_a_file_database() {
        let dir = tempfile::tempdir().unwrap();
        let conn = Connection::open(dir.path().join("t.db")).unwrap();

        enable_wal(&conn).unwrap();
    }
}
