//! What the daemon needs to start agents and make project folders. Two backends implement it: the
//! launcher (production, sandboxed) and a direct one (tests and native development).

use std::fmt::Debug;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use dune_acp::client::HELLO_TIMEOUT;
use dune_proto::ErrorCode;

use super::connect::{KILL_LIMIT, OPEN_LIMIT};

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

    /// The longest a [`Spawner::spawn_holder`] may take.
    fn spawn_limit(&self) -> std::time::Duration {
        std::time::Duration::from_secs(120)
    }

    /// The longest a start of a session can take, cleanup of a cancelled one included: the
    /// spawn, an attach (10 s), the open, then a kill or a delete, and a margin. A later start
    /// of the same session waits this long for it.
    fn start_limit(&self) -> std::time::Duration {
        self.spawn_limit()
            + HELLO_TIMEOUT
            + OPEN_LIMIT
            + KILL_LIMIT.max(self.delete_limit())
            + std::time::Duration::from_secs(60)
    }

    /// The longest a [`Spawner::delete_session`] may take: up to six git steps and the folder
    /// removal.
    fn delete_limit(&self) -> std::time::Duration {
        std::time::Duration::from_secs(780)
    }

    /// The folder projects live in, when this process knows it: client messages show it as
    /// `<projects>`.
    fn projects_root(&self) -> Option<&Path>;
}
