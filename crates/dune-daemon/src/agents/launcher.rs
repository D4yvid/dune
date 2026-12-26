//! The production spawner: every call is one request to the launcher socket.

use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::client::{send, send_streaming};
use dune_launcher::engines::ProgressSink;
use dune_launcher::protocol::{ErrorCode, Reply, Request};
use dune_launcher::sandbox::sandbox_work_dir_for;
use dune_launcher::worktrees::{CHECKOUT_LIMIT, GIT_LIMIT};

use super::{
    EngineAction, EngineProgress, HolderHandle, HolderRequest, MergeOutcome, SpawnError,
    SpawnFuture, Spawner, WorktreeHandle,
};

/// A holder start waits for the holder to listen (the launcher gives up after ten seconds).
const SPAWN_LIMIT: Duration = Duration::from_secs(120);
/// A delete in the launcher is up to six git steps (no checkout) of 120 s each, the 60 s
/// `mkdir` of `prepare`, and the folder removal.
const DELETE_LIMIT: Duration = Duration::from_secs(780);
/// A clone may take ten minutes in the launcher.
const CLONE_LIMIT: Duration = Duration::from_secs(660);
/// A worktree create: the checkout, and the quick git steps around it (the object format, the
/// base, the tree's attribute files), with room for a few attribute files and a margin.
const CREATE_LIMIT: Duration =
    Duration::from_secs(CHECKOUT_LIMIT.as_secs() + GIT_LIMIT.as_secs() * 8 + 60);
/// A merge: at most one checkout (the fast-forward), and its quick git steps (resolves, status,
/// merge-tree, commit-tree, attributes, worktree list, update-ref, checks), and a margin.
const MERGE_LIMIT: Duration =
    Duration::from_secs(CHECKOUT_LIMIT.as_secs() + GIT_LIMIT.as_secs() * 20 + 60);

/// A package set build: one nix command of 30 minutes, and a margin.
const ENV_LIMIT: Duration = Duration::from_secs(31 * 60);

/// An engine operation: one or two nix commands of 30 minutes each, and a rollback.
const ENGINE_LIMIT: Duration = Duration::from_secs(95 * 60);

/// Talks to `dune launcher` over its Unix socket.
#[derive(Clone, Debug)]
pub struct LauncherSpawner {
    socket: PathBuf,
    projects_root: PathBuf,
}

impl LauncherSpawner {
    /// `projects_root` is the launcher's projects folder, used to shorten paths in messages.
    pub fn new(socket: PathBuf, projects_root: PathBuf) -> Self {
        Self {
            socket,
            projects_root,
        }
    }

    async fn ask(&self, request: Request, limit: Duration) -> Result<Reply, SpawnError> {
        let sent = tokio::time::timeout(limit, send(&self.socket, &request)).await;

        match sent {
            Ok(Ok(Reply::Error { error, message })) => Err(map_error(error, message)),
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(error)) => Err(SpawnError::Internal(format!(
                "cannot reach the launcher at {}: {error}",
                self.socket.display()
            ))),
            Err(_) => Err(SpawnError::Internal(
                "the launcher did not answer in time".into(),
            )),
        }
    }

    async fn project(&self, request: Request, limit: Duration) -> Result<PathBuf, SpawnError> {
        match self.ask(request, limit).await? {
            Reply::Project { path } => Ok(path),
            other => Err(unexpected(&other)),
        }
    }

    /// Stops the holder of `session`; with `remove`, its folders go too.
    async fn kill(&self, session: &str, remove: bool) -> Result<(), SpawnError> {
        let request = Request::KillHolder {
            session: session.to_owned(),
            remove,
        };

        match self.ask(request, SPAWN_LIMIT).await? {
            Reply::Killed { .. } => Ok(()),
            other => Err(unexpected(&other)),
        }
    }
}

fn map_error(error: ErrorCode, message: String) -> SpawnError {
    match error {
        ErrorCode::BadRequest => SpawnError::BadRequest(message),
        ErrorCode::Conflict => SpawnError::Conflict(message),
        ErrorCode::Forbidden => SpawnError::Forbidden(message),
        ErrorCode::Failed => SpawnError::Internal(message),
    }
}

fn unexpected(reply: &Reply) -> SpawnError {
    SpawnError::Internal(format!("unexpected launcher reply: {}", reply.to_line()))
}

impl Spawner for LauncherSpawner {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        let cwd = sandbox_work_dir_for(&request);

        Box::pin(async move {
            match self.ask(Request::SpawnHolder(request), SPAWN_LIMIT).await? {
                Reply::Holder { socket, .. } => Ok(HolderHandle { socket, cwd }),
                other => Err(unexpected(&other)),
            }
        })
    }

    fn create_project<'a>(&'a self, name: &'a str) -> SpawnFuture<'a, PathBuf> {
        let request = Request::CreateProject {
            name: name.to_owned(),
        };

        Box::pin(self.project(request, SPAWN_LIMIT))
    }

    fn clone_project<'a>(&'a self, name: &'a str, url: &'a str) -> SpawnFuture<'a, PathBuf> {
        let request = Request::CloneProject {
            name: name.to_owned(),
            url: url.to_owned(),
        };

        Box::pin(self.project(request, CLONE_LIMIT))
    }

    fn import_project<'a>(&'a self, path: &'a Path) -> SpawnFuture<'a, PathBuf> {
        let request = Request::ImportProject {
            path: path.to_owned(),
        };

        Box::pin(self.project(request, SPAWN_LIMIT))
    }

    fn kill_holder<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(self.kill(session, false))
    }

    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(self.kill(session, true))
    }

    fn delete_session<'a>(
        &'a self,
        session: &'a str,
        project: Option<&'a str>,
        worktree_base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        let request = Request::DeleteSession {
            session: session.to_owned(),
            project: project.map(str::to_owned),
            worktree_base: worktree_base.map(str::to_owned),
        };

        Box::pin(async move {
            match self.ask(request, DELETE_LIMIT).await? {
                Reply::Deleted { kept_branch } => Ok(kept_branch),
                other => Err(unexpected(&other)),
            }
        })
    }

    fn create_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
    ) -> SpawnFuture<'a, WorktreeHandle> {
        let request = Request::CreateWorktree {
            project: project.to_owned(),
            session: session.to_owned(),
            base: base.to_owned(),
        };

        Box::pin(async move {
            match self.ask(request, CREATE_LIMIT).await? {
                Reply::Worktree {
                    workdir,
                    branch,
                    warnings,
                } => Ok(WorktreeHandle {
                    workdir,
                    branch,
                    warnings,
                }),
                other => Err(unexpected(&other)),
            }
        })
    }

    fn merge_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
        into: Option<&'a str>,
    ) -> SpawnFuture<'a, MergeOutcome> {
        let request = Request::MergeWorktree {
            project: project.to_owned(),
            session: session.to_owned(),
            base: base.to_owned(),
            into: into.map(str::to_owned),
        };

        Box::pin(async move {
            match self.ask(request, MERGE_LIMIT).await? {
                Reply::Merged(outcome) => Ok(outcome),
                other => Err(unexpected(&other)),
            }
        })
    }

    fn build_env<'a>(
        &'a self,
        project: &'a str,
        session: Option<&'a str>,
    ) -> SpawnFuture<'a, PathBuf> {
        let request = Request::BuildEnv {
            project: project.to_owned(),
            session: session.map(str::to_owned),
        };

        Box::pin(async move {
            match self.ask(request, ENV_LIMIT).await? {
                Reply::Env { path } => Ok(path),
                other => Err(unexpected(&other)),
            }
        })
    }

    fn manages_engines(&self) -> bool {
        true
    }

    fn engine_action<'a>(
        &'a self,
        engine: &'a str,
        action: EngineAction,
        progress: tokio::sync::mpsc::Sender<EngineProgress>,
    ) -> SpawnFuture<'a, ()> {
        Box::pin(async move {
            let request = Request::Engine {
                engine: engine.to_owned(),
                action,
            };
            // A full channel drops the line; the sink counts it into the next one.
            let mut sink = ProgressSink::new(progress);
            let sent = tokio::time::timeout(
                ENGINE_LIMIT,
                send_streaming(&self.socket, &request, |line, skipped| {
                    sink.send(line, skipped);
                }),
            )
            .await;

            sink.finish().await;

            match sent {
                Ok(Ok(Reply::Done)) => Ok(()),
                Ok(Ok(Reply::Error { error, message })) => Err(map_error(error, message)),
                Ok(Ok(other)) => Err(unexpected(&other)),
                Ok(Err(error)) => Err(SpawnError::Internal(format!(
                    "cannot reach the launcher at {}: {error}",
                    self.socket.display()
                ))),
                Err(_) => Err(SpawnError::Internal(
                    "the launcher did not finish the engine operation in time".into(),
                )),
            }
        })
    }

    fn spawn_limit(&self) -> Duration {
        SPAWN_LIMIT
    }

    fn delete_limit(&self) -> Duration {
        DELETE_LIMIT
    }

    fn projects_root(&self) -> Option<&Path> {
        Some(&self.projects_root)
    }
}
