//! A spawner double whose session delete can wait or fail.
#![allow(dead_code, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use tokio::sync::Notify;

/// The direct spawner, with a delete that waits for `release` (when `hold`) or fails.
#[derive(Debug)]
pub struct Gated {
    pub inner: DirectSpawner,
    pub hold: bool,
    pub fail: Arc<AtomicBool>,
    pub entered: Arc<Notify>,
    pub release: Arc<Notify>,
}

impl Spawner for Gated {
    forward_rest!();

    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        self.inner.spawn_holder(request)
    }

    fn delete_session<'a>(
        &'a self,
        session: &'a str,
        project: Option<&'a str>,
        worktree_base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async move {
            self.entered.notify_one();

            if self.hold {
                self.release.notified().await;
            }

            if self.fail.load(Ordering::SeqCst) {
                return Err(SpawnError::Internal("cleanup failed".to_owned()));
            }

            self.inner
                .delete_session(session, project, worktree_base)
                .await
        })
    }
}
