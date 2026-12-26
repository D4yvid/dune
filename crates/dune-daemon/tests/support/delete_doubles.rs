//! A spawner double whose session delete can wait or fail.
#![allow(dead_code, clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dune_daemon::agents::SessionTimings;
use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use dune_proto::{Command, ErrorCode, Event, Reply};
use tokio::sync::Notify;

use super::sessions_env::{Env, ask, connect, fake_profile, listed, spawner};
use super::{Setup, WsClient, start_in};

/// The direct spawner, with a delete that waits for `release` (when `hold`) or fails.
#[derive(Debug)]
pub struct Gated {
    pub inner: DirectSpawner,
    pub hold: bool,
    pub fail: Arc<AtomicBool>,
    pub entered: Arc<Notify>,
    pub release: Arc<Notify>,
    /// Holds the first `spawn_holder` until `spawn_release`; `spawn_entered` fires when one is held.
    pub hold_spawn: AtomicBool,
    pub spawn_entered: Arc<Notify>,
    pub spawn_release: Arc<Notify>,
    /// Fires when a held `spawn_holder` has started its holder (and made its folders).
    pub spawn_done: Arc<Notify>,
    /// What the spawner was asked, in order: `spawn`, `close` and `delete`.
    pub calls: Arc<Mutex<Vec<&'static str>>>,
}

impl Gated {
    fn note(&self, call: &'static str) {
        self.calls.lock().unwrap().push(call);
    }

    /// How often the spawner was asked for `call`.
    pub fn count(&self, call: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| **c == call)
            .count()
    }
}

impl Spawner for Gated {
    forward_rest!();

    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.note("close");

        self.inner.close_session(session)
    }

    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        Box::pin(async move {
            self.note("spawn");

            if self.hold_spawn.swap(false, Ordering::SeqCst) {
                self.spawn_entered.notify_one();
                self.spawn_release.notified().await;
            }

            let started = self.inner.spawn_holder(request).await;

            self.spawn_done.notify_one();

            started
        })
    }

    fn delete_session<'a>(
        &'a self,
        session: &'a str,
        project: Option<&'a str>,
        worktree_base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async move {
            self.note("delete");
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
    build(hold, false, SessionTimings::default()).await
}

/// A server whose holder start waits until `spawn_release`.
pub async fn held_start_env(timings: SessionTimings) -> (Env, Arc<Gated>) {
    build(false, true, timings).await
}

async fn build(hold: bool, hold_spawn: bool, timings: SessionTimings) -> (Env, Arc<Gated>) {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let gate = Arc::new(Gated {
        inner: spawner(root.path(), state.path()),
        hold,
        fail: Arc::default(),
        entered: Arc::default(),
        release: Arc::default(),
        hold_spawn: AtomicBool::new(hold_spawn),
        spawn_entered: Arc::default(),
        spawn_release: Arc::default(),
        spawn_done: Arc::default(),
        calls: Arc::default(),
    });
    let setup = Setup {
        spawner: Some(gate.clone()),
        profiles: vec![fake_profile()],
        sessions: timings,
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    (connect(server, root, state).await, gate)
}

/// Waits until the delete of `id` has marked it: a prompt is then refused as being deleted. The
/// store reads after it queue behind the delete's own, so its close has reached the task.
pub async fn marked(client: &mut WsClient, id: &str) {
    for _ in 0..200 {
        let prompt = Command::SessionPrompt {
            session_id: id.to_owned(),
            text: "probe".to_owned(),
        };

        let probed = client.request_keeping("probe", prompt).await;

        if matches!(probed, Event::Error(error) if error.code == ErrorCode::Conflict) {
            for _ in 0..3 {
                listed(client).await;
            }

            return;
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    panic!("the delete never marked the session");
}
