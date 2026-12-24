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
    #[error("the store writer thread has stopped")]
    WriterGone,
    #[error("the database is not initialized; start `dune serve` once to create it")]
    NotInitialized,
    #[error("not found")]
    NotFound,
    #[error("timestamp does not fit the database integer range")]
    Overflow,
}
