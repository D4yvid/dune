//! The cleanup calls a start makes are bounded by the spawner's own limits.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::connect::delete_session;
use super::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};

/// A spawner whose delete takes ten seconds.
#[derive(Debug, Default)]
struct SlowDelete {
    done: Arc<AtomicBool>,
}

fn unused<T>() -> SpawnFuture<'static, T> {
    Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
}

impl Spawner for SlowDelete {
    fn spawn_holder(&self, _request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        unused()
    }

    fn create_project<'a>(&'a self, _name: &'a str) -> SpawnFuture<'a, PathBuf> {
        unused()
    }

    fn clone_project<'a>(&'a self, _name: &'a str, _url: &'a str) -> SpawnFuture<'a, PathBuf> {
        unused()
    }

    fn import_project<'a>(&'a self, _path: &'a Path) -> SpawnFuture<'a, PathBuf> {
        unused()
    }

    fn kill_holder<'a>(&'a self, _name: &'a str) -> SpawnFuture<'a, ()> {
        unused()
    }

    fn delete_session<'a>(
        &'a self,
        _name: &'a str,
        _: Option<&'a str>,
        _: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_secs(10)).await;
            self.done.store(true, Ordering::SeqCst);

            Ok(false)
        })
    }

    fn projects_root(&self) -> Option<&Path> {
        None
    }
}

#[tokio::test(start_paused = true)]
async fn a_late_delete_is_not_cut_off_at_the_kill_limit() {
    let spawner = SlowDelete::default();

    delete_session(&spawner, "s_1", (Some("alpha"), Some("main"))).await;

    assert!(spawner.done.load(Ordering::SeqCst));
}
