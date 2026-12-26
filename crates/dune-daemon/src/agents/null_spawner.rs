//! A spawner for unit tests: every call fails as not available, except a delete, which takes
//! `delete_takes` (on the test's clock) and then marks `deleted`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};

#[derive(Debug, Default)]
pub(super) struct NullSpawner {
    pub delete_takes: Duration,
    pub deleted: Arc<AtomicBool>,
}

impl NullSpawner {
    pub fn deleted(&self) -> bool {
        self.deleted.load(Ordering::SeqCst)
    }
}

fn unavailable<T>() -> SpawnFuture<'static, T> {
    Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
}

impl Spawner for NullSpawner {
    fn spawn_holder(&self, _: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        unavailable()
    }

    fn create_project<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        unavailable()
    }

    fn clone_project<'a>(&'a self, _: &'a str, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        unavailable()
    }

    fn import_project<'a>(&'a self, _: &'a Path) -> SpawnFuture<'a, PathBuf> {
        unavailable()
    }

    fn kill_holder<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, ()> {
        unavailable()
    }

    fn delete_session<'a>(
        &'a self,
        _: &'a str,
        _: Option<&'a str>,
        _: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async move {
            tokio::time::sleep(self.delete_takes).await;
            self.deleted.store(true, Ordering::SeqCst);

            Ok(false)
        })
    }

    fn projects_root(&self) -> Option<&Path> {
        None
    }
}
