//! What the daemon needs to start agents and make project folders. Two backends implement it: the
//! launcher (production, sandboxed) and a direct one (tests and native development).

use std::fmt::Debug;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use dune_acp::client::HELLO_TIMEOUT;
use dune_proto::ErrorCode;

use super::connect::{KILL_LIMIT, OPEN_LIMIT};

/// The default of [`Spawner::spawn_limit`].
pub(super) const DEFAULT_SPAWN_LIMIT: Duration = Duration::from_secs(120);
/// The default of [`Spawner::delete_limit`].
pub(super) const DEFAULT_DELETE_LIMIT: Duration = Duration::from_secs(780);
const START_MARGIN: u64 = 60;

/// What a start of a session can take, given its spawn and delete limits: the spawn, an attach,
/// the open, a kill or a delete, and a margin.
pub(super) const fn start_limit_from(spawn: Duration, delete: Duration) -> Duration {
    let cleanup = if KILL_LIMIT.as_secs() > delete.as_secs() {
        KILL_LIMIT.as_secs()
    } else {
        delete.as_secs()
    };

    Duration::from_secs(
        spawn.as_secs() + HELLO_TIMEOUT.as_secs() + OPEN_LIMIT.as_secs() + cleanup + START_MARGIN,
    )
}

/// Start a holder for a session; the same request the launcher takes.
pub type HolderRequest = dune_launcher::protocol::SpawnHolder;

/// A started holder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HolderHandle {
    /// The holder's Unix socket.
    pub socket: PathBuf,
    /// The agent's working directory as the agent sees it (inside the sandbox, `/work/…`): the
    /// `cwd` of its ACP session.
    pub cwd: PathBuf,
}

/// What an engine operation does (the launcher's own type).
pub type EngineAction = dune_launcher::protocol::EngineAction;

/// One line of an engine operation's progress, with the lines dropped before it.
pub type EngineProgress = dune_launcher::engines::Progress;

/// A new worktree of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeHandle {
    /// The worktree as the agent sees it (inside the sandbox, `/work/.dune-worktrees/…`).
    pub workdir: PathBuf,
    /// Its branch, `dune/<session>`.
    pub branch: String,
    /// What the owner should know about the checkout (LFS pointers).
    pub warnings: Vec<String>,
}

/// What a merge of a worktree session did; the launcher's own answer.
pub type MergeOutcome = dune_launcher::protocol::MergeOutcome;

/// Why a spawner call failed; each kind maps to an [`ErrorCode`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpawnError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    Internal(String),
    /// This spawner does not do what was asked.
    #[error("{0}")]
    NotAvailable(String),
}

impl SpawnError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::BadRequest(_) => ErrorCode::BadRequest,
            Self::Conflict(_) => ErrorCode::Conflict,
            Self::Forbidden(_) => ErrorCode::Forbidden,
            Self::Internal(_) => ErrorCode::Internal,
            Self::NotAvailable(_) => ErrorCode::NotAvailable,
        }
    }
}

/// The future of one spawner call.
pub type SpawnFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SpawnError>> + Send + 'a>>;

/// Starts holders and makes project folders.
pub trait Spawner: Send + Sync + Debug {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle>;

    /// A new git repository `<root>/<name>`; returns its path.
    fn create_project<'a>(&'a self, name: &'a str) -> SpawnFuture<'a, PathBuf>;

    /// Clones `url` into `<root>/<name>`; returns its path.
    fn clone_project<'a>(&'a self, name: &'a str, url: &'a str) -> SpawnFuture<'a, PathBuf>;

    /// Checks that `path` is a folder directly inside the root; returns its canonical path.
    fn import_project<'a>(&'a self, path: &'a Path) -> SpawnFuture<'a, PathBuf>;

    /// Kills the holder of `session` (its whole process group), for a holder that no longer
    /// answers its socket. No holder is not an error.
    fn kill_holder<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()>;

    /// Stops the holder of a closed session, like [`Spawner::kill_holder`], and removes its
    /// session dir (the holder log included). Its scratch dir stays: a closed session can be
    /// reopened and resumed. The default only stops the holder.
    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.kill_holder(session)
    }

    /// Deletes `session` for good: stops its holder, removes its session dir, its scratch dir
    /// and, for a worktree session (`worktree_base` set, to its base branch; only then),
    /// its worktree and its branch once the base has it all. Returns whether the branch was
    /// kept (unmerged work). Not an error when some of it is already gone.
    fn delete_session<'a>(
        &'a self,
        _session: &'a str,
        _project: Option<&'a str>,
        _worktree_base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "this spawner cannot delete sessions".to_owned(),
            ))
        })
    }

    /// Makes the worktree of `session` in `project` on a new branch `dune/<session>` from `base`.
    fn create_worktree<'a>(
        &'a self,
        _project: &'a str,
        _session: &'a str,
        _base: &'a str,
    ) -> SpawnFuture<'a, WorktreeHandle> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "this spawner cannot make worktrees".to_owned(),
            ))
        })
    }

    /// Merges `dune/<session>` into `base`; `into` names the worktree session whose branch
    /// `base` is. A base that cannot move (uncommitted edits where it is checked out, say) is a
    /// `Conflict` with its reason; conflicting changes are in the outcome, and change nothing.
    fn merge_worktree<'a>(
        &'a self,
        _project: &'a str,
        _session: &'a str,
        _base: &'a str,
        _into: Option<&'a str>,
    ) -> SpawnFuture<'a, MergeOutcome> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "this spawner cannot merge worktrees".to_owned(),
            ))
        })
    }

    /// Builds the project's `.dune/packages.nix` (the one in the worktree of `session` when set)
    /// through Nix, links the result for the agents' `PATH` and returns its store path.
    fn build_env<'a>(
        &'a self,
        _project: &'a str,
        _session: Option<&'a str>,
    ) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "this spawner cannot build package sets".to_owned(),
            ))
        })
    }

    /// Removes the project's env link, for a project whose package set is gone. No link is not
    /// an error.
    fn remove_env<'a>(&'a self, _project: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "this spawner cannot build package sets".to_owned(),
            ))
        })
    }

    /// Whether this spawner installs, updates and removes engines (only the launcher does).
    fn manages_engines(&self) -> bool {
        false
    }

    /// Installs, updates or removes `engine` (a catalog id), sending the lines the installer
    /// prints on `progress` (capacity 64). A spawner never waits for room: it drops the line and counts it into the
    /// `skipped` of the next one it sends. The default cannot.
    fn engine_action<'a>(
        &'a self,
        _engine: &'a str,
        _action: EngineAction,
        _progress: tokio::sync::mpsc::Sender<EngineProgress>,
    ) -> SpawnFuture<'a, ()> {
        Box::pin(async {
            Err(SpawnError::NotAvailable(
                "engine install needs the launcher".to_owned(),
            ))
        })
    }

    /// The longest a [`Spawner::spawn_holder`] may take.
    fn spawn_limit(&self) -> std::time::Duration {
        DEFAULT_SPAWN_LIMIT
    }

    /// The longest a start of a session can take, cleanup of a cancelled one included: the
    /// spawn, an attach (10 s), the open, then a kill or a delete, and a margin. A later start
    /// of the same session waits this long for it.
    fn start_limit(&self) -> std::time::Duration {
        start_limit_from(self.spawn_limit(), self.delete_limit())
    }

    /// The longest a [`Spawner::delete_session`] may take: up to six git steps and the folder
    /// removal.
    fn delete_limit(&self) -> std::time::Duration {
        DEFAULT_DELETE_LIMIT
    }

    /// The folder projects live in, when this process knows it: client messages show it as
    /// `<projects>`.
    fn projects_root(&self) -> Option<&Path>;
}
