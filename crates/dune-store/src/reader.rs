use crate::error::StoreError;
use rusqlite::{Connection, OpenFlags};
use std::ops::Deref;
use std::path::Path;
use std::time::Duration;

/// How long a reader waits for a lock (a checkpoint or a recovery) before failing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// A read-only connection. Derefs to `rusqlite::Connection`, so
/// `devices::list_devices(&reader)` works.
pub struct Reader {
    conn: Connection,
}

impl Reader {
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

        conn.busy_timeout(BUSY_TIMEOUT)?;

        Ok(Self { conn })
    }
}

impl Deref for Reader {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.conn
    }
}
