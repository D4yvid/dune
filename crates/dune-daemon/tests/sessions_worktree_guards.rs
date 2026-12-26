//! What guards a worktree session's git: a create that fails late leaves nothing behind, one
//! merge of a session runs at a time, and a delete and a merge never overlap.
#![allow(clippy::unwrap_used)]

#[macro_use]
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, MergeOutcome, SpawnError, SpawnFuture, Spawner,
    WorktreeHandle,
};
use dune_proto::{ErrorCode, Event};
use tokio::sync::Notify;

use support::delete_doubles::{delete, delete_command, gated};
use support::sessions_env::*;
use support::worktree_env::*;
use support::{Setup, start_in};

/// The direct spawner, whose worktree create can fail after it made the worktree, and whose
/// merge can wait for `release`.
#[derive(Debug)]
struct Worktrees {
    inner: DirectSpawner,
    fail_create: bool,
    hold_merge: AtomicBool,
    entered: Arc<Notify>,
    release: Arc<Notify>,
}

impl Spawner for Worktrees {
    forward_base!();

    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        self.inner.spawn_holder(request)
    }

    fn delete_session<'a>(
        &'a self,
        session: &'a str,
        project: Option<&'a str>,
        base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        self.inner.delete_session(session, project, base)
    }

    fn create_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
    ) -> SpawnFuture<'a, WorktreeHandle> {
        Box::pin(async move {
            let made = self.inner.create_worktree(project, session, base).await?;

            if self.fail_create {
                // A launcher that finished after the daemon stopped waiting for it.
                return Err(SpawnError::Internal(
                    "the launcher did not answer in time".into(),
                ));
            }

            Ok(made)
        })
    }

    fn merge_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
        into: Option<&'a str>,
    ) -> SpawnFuture<'a, MergeOutcome> {
        Box::pin(async move {
            if self.hold_merge.swap(false, Ordering::SeqCst) {
                self.entered.notify_one();
                self.release.notified().await;
            }

            self.inner
                .merge_worktree(project, session, base, into)
                .await
        })
    }
}

async fn with_worktrees(fail_create: bool, hold_merge: bool) -> (Env, Arc<Worktrees>) {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let double = Arc::new(Worktrees {
        inner: spawner(root.path(), state.path()),
        fail_create,
        hold_merge: AtomicBool::new(hold_merge),
        entered: Arc::default(),
        release: Arc::default(),
    });
    let setup = Setup {
        spawner: Some(double.clone()),
        profiles: vec![fake_profile()],
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    (connect(server, root, state).await, double)
}

#[tokio::test]
async fn a_create_that_fails_late_leaves_no_worktree_and_no_branch() {
    let (mut env, _) = with_worktrees(true, false).await;
    let alpha = project(&mut env.client, "alpha").await;
    let (code, _) = refused(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let trees = env.root.path().join(".dune-worktrees/alpha");

    assert_eq!(code, ErrorCode::Internal);
    assert_eq!(std::fs::read_dir(&trees).unwrap().count(), 0);
    assert_eq!(
        git(
            &env.root.path().join("alpha"),
            &["branch", "--list", "dune/*"]
        ),
        ""
    );
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn one_merge_of_a_session_runs_at_a_time_and_a_delete_is_refused_meanwhile() {
    let (mut env, double) = with_worktrees(false, true).await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;

    env.client
        .send_command("m1", merge_command(&session.id))
        .await;
    double.entered.notified().await;

    assert_eq!(
        refused(&mut env.client, merge_command(&session.id)).await,
        (
            ErrorCode::Conflict,
            "a merge of this session is already running".to_owned()
        )
    );
    assert_eq!(
        refused(&mut env.client, delete_command(&session.id)).await,
        (
            ErrorCode::Conflict,
            "a merge of this session is already running".to_owned()
        )
    );

    double.release.notify_one();
    events_until(
        &mut env.client,
        |event| matches!(event, Event::Result(r) if r.id == "m1"),
    )
    .await;

    // Done: the next merge runs (nothing to merge), and so does a delete.
    ask(&mut env.client, "m2", merge_command(&session.id)).await;
    delete(&mut env.client, &session.id).await;
}

#[tokio::test]
async fn a_merge_of_a_session_being_deleted_is_a_conflict() {
    let (mut env, gate) = gated(true).await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;

    env.client
        .send_command("del", delete_command(&session.id))
        .await;
    gate.entered.notified().await;

    assert_eq!(
        refused(&mut env.client, merge_command(&session.id)).await,
        (
            ErrorCode::Conflict,
            "the session is being deleted".to_owned()
        )
    );

    gate.release.notify_one();
    events_until(
        &mut env.client,
        |event| matches!(event, Event::Result(r) if r.id == "del"),
    )
    .await;
}
