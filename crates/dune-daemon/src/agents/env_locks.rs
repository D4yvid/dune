//! One lock per project for the actions on the project's env link: a build and a remove must
//! not interleave, or a late build could bring back the link of a package set that is gone.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

#[derive(Debug, Default)]
pub(crate) struct EnvLocks {
    locks: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
}

impl EnvLocks {
    /// Waits for the project's turn; the guard may be held across an `.await`.
    pub(crate) async fn lock(&self, project: &str) -> OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);

            Arc::clone(locks.entry(project.to_owned()).or_default())
        };

        lock.lock_owned().await
    }
}
