//! How an adapter starts its engine: the binary, the session folder and the exit hook.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::which::which;
use crate::{AdapterError, AdapterKind, Backend, ServeOptions};

/// A backend that just started, and the resume token to announce once the client knows its id.
pub(crate) struct Started {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) resume: Option<String>,
}

/// Called with the engine's exit status when it exits on its own.
pub type EngineExit = Arc<dyn Fn(i32) + Send + Sync>;

/// How a session's engine is started and watched.
pub(crate) struct Launch<'a> {
    pub(crate) program: &'a Path,
    /// The session folder; the adapter's own when missing.
    pub(crate) cwd: Option<&'a Path>,
    pub(crate) on_exit: Option<EngineExit>,
}

impl Launch<'_> {
    /// The folder the engine runs in and works on: the session folder, which must exist, else
    /// the adapter's own.
    pub(crate) fn folder(&self) -> Result<PathBuf, AdapterError> {
        let Some(cwd) = self.cwd else {
            return Ok(std::env::current_dir()?);
        };

        if !cwd.is_dir() {
            let reason = format!("the session folder {} does not exist", cwd.display());

            return Err(AdapterError::Backend(reason));
        }

        Ok(cwd.to_path_buf())
    }
}

/// The engine binary `kind` drives, found before any input is read.
pub(crate) fn engine(
    kind: AdapterKind,
    options: &ServeOptions,
) -> Result<Option<PathBuf>, AdapterError> {
    let (binary, engine) = match kind {
        AdapterKind::Claude => ("claude", "claude-code"),
        AdapterKind::Codex => ("codex", "codex"),
        AdapterKind::Fake => return Ok(None),
    };

    which(binary, options.search_path.as_deref())
        .map(Some)
        .ok_or(AdapterError::NotFound(engine))
}
