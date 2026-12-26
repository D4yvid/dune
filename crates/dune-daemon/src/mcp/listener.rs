//! The MCP socket: binding it and accepting connections up to a limit.

use std::io;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Semaphore;
use tokio::task::{JoinHandle, JoinSet};

use super::conn::{self, BUSY};
use crate::server::SharedState;

/// Binds the socket at `path`, replacing a stale one, with mode `0660`.
///
/// The socket is made under a temporary name, given its mode, and renamed into place, so it
/// is never reachable with the process's umask mode.
pub fn bind(path: &Path) -> io::Result<UnixListener> {
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && !meta.file_type().is_socket()
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "the MCP socket path is taken by something that is not a socket",
        ));
    }

    let temp = temp_path(path)?;

    match std::fs::remove_file(&temp) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }

    let listener = UnixListener::bind(&temp)?;
    let placed = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o660))
        .and_then(|()| std::fs::rename(&temp, path));

    if let Err(error) = placed {
        let _ = std::fs::remove_file(&temp);

        return Err(error);
    }

    Ok(listener)
}

fn temp_path(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the socket has no name"))?;
    let mut temp = std::ffi::OsString::from(".");

    temp.push(name);
    temp.push(format!(".{}", std::process::id()));

    Ok(path.with_file_name(temp))
}

/// The accept loop. Dropping it stops the loop, ends every connection and removes the socket.
pub struct McpService {
    task: JoinHandle<()>,
    path: PathBuf,
}

impl McpService {
    /// Serves `listener` (bound at `path`) with the limits in the state's service settings.
    pub(crate) fn start(listener: UnixListener, path: PathBuf, state: SharedState) -> Self {
        let task = tokio::spawn(accept_loop(listener, state));

        Self { task, path }
    }
}

impl Drop for McpService {
    fn drop(&mut self) {
        self.task.abort();

        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "cannot remove the MCP socket");
        }
    }
}

async fn accept_loop(listener: UnixListener, state: SharedState) {
    let slots = Arc::new(Semaphore::new(state.services.mcp_max_connections));
    // Owned here: aborting this task aborts every connection.
    let mut connections = JoinSet::new();

    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                tracing::warn!(%error, "cannot accept an MCP connection");
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;

                continue;
            }
        };

        // Reap what ended, so the set holds no more than the live connections.
        while connections.try_join_next().is_some() {}

        match Arc::clone(&slots).try_acquire_owned() {
            Ok(permit) => {
                connections.spawn(conn::serve(stream, state.clone(), permit));
            }
            Err(_) => refuse_busy(stream),
        }
    }
}

/// Answers `busy` without waiting and closes. A fresh socket has room for the short line; if it
/// does not, the connection just closes.
fn refuse_busy(stream: UnixStream) {
    tracing::warn!("an MCP connection was refused: the connection limit is reached");

    let _ = stream.try_write(BUSY.as_bytes());
}
