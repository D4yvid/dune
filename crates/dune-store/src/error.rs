/// Errors returned by the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error(
        "database schema version {found} is newer than the supported version {supported}; \
         upgrade dune or restore a matching database"
    )]
    SchemaTooNew { found: u32, supported: u32 },
    #[error("the database is locked by another dune process")]
    Locked,
    /// The writer thread ended, most likely because a write closure panicked.
    /// That is fatal for writes: this and every later `write` returns it, while
    /// readers keep working. Restart the daemon to recover.
    #[error("the store writer thread has stopped")]
    WriterGone,
    #[error("SQLite refused write-ahead logging (journal mode is {0})")]
    WalUnavailable(String),
    #[error("the database is not initialized; start `dune serve` once to create it")]
    NotInitialized,
    #[error("the database path is not valid UTF-8, which the backup step requires")]
    NonUtf8Path,
    #[error("not found")]
    NotFound,
    #[error("timestamp does not fit the database integer range")]
    Overflow,
    /// A unique column (a project or profile name, a project path) is taken.
    #[error("a record with the same unique value already exists")]
    Conflict,
    #[error("a transcript slice is not a valid zstd frame")]
    CorruptChunk,
    #[error("transcript JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Maps a unique-constraint violation to `Conflict`; anything else stays SQLite.
pub(crate) fn conflict_on_unique(err: rusqlite::Error) -> StoreError {
    match &err {
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.code == rusqlite::ErrorCode::ConstraintViolation
                && matches!(
                    failure.extended_code.get(),
                    rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                        | rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
                ) =>
        {
            StoreError::Conflict
        }
        _ => StoreError::Sqlite(err),
    }
}
