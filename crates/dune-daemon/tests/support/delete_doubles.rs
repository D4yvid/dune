//! A spawner double whose session delete can wait or fail.
#![allow(dead_code, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use tempfile::TempDir;

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use dune_proto::{Command, Reply};
use tokio::sync::Notify;

use super::sessions_doubles::Slow;
use super::sessions_env::{Env, ask, connect, env_with, fake_profile, spawner};
use super::{Setup, WsClient, start_in};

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

    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.inner.close_session(session)
    }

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

pub fn delete_command(id: &str) -> Command {
    Command::SessionDelete {
        session_id: id.to_owned(),
    }
}

pub async fn delete(client: &mut WsClient, id: &str) {
    assert_eq!(ask(client, "delete", delete_command(id)).await, Reply::Ok);
}

pub async fn gated(hold: bool) -> (Env, Arc<Gated>) {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let gate = Arc::new(Gated {
        inner: spawner(root.path(), state.path()),
        hold,
        fail: Arc::default(),
        entered: Arc::default(),
        release: Arc::default(),
    });
    let setup = Setup {
        spawner: Some(gate.clone()),
        profiles: vec![fake_profile()],
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    (connect(server, root, state).await, gate)
}

/// A server whose holder start takes `delay`; the count of holders started and the folder the
/// spawner works in.
pub async fn slow_env(delay: Duration) -> (Env, Arc<AtomicUsize>, TempDir) {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let slow = Slow {
        inner: spawner(root.path(), holders.path()),
        delay,
        spawned: Arc::default(),
        env: BTreeMap::new(),
    };
    let spawned = Arc::clone(&slow.spawned);

    (
        env_with(vec![fake_profile()], Some(Arc::new(slow))).await,
        spawned,
        holders,
    )
}
