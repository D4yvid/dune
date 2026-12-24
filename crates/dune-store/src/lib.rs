//! SQLite store: one writer thread, read-only readers, gated migrations.

pub mod devices;
mod error;
mod migrate;
pub mod owner;
mod reader;
mod writer;

pub use error::StoreError;
pub use migrate::SCHEMA_VERSION;
pub use reader::Reader;

use rusqlite::{Connection, Transaction};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use writer::Writer;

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

        let mut conn = Connection::open(path)?;

        migrate::migrate(&mut conn)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;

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

fn take_lock(path: &Path) -> Result<File, StoreError> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(migrate::sibling(path, "lock"))?;

    match fs4::FileExt::try_lock(&file) {
        Ok(()) => Ok(file),
        Err(fs4::TryLockError::WouldBlock) => Err(StoreError::Locked),
        Err(fs4::TryLockError::Error(err)) => Err(err.into()),
    }
}
