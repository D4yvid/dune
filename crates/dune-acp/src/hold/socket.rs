// Adapted from moe (crates/moe-acp/src/platform/unix.rs, hold.rs), AGPL-3.0-only.
//! The holder's socket: bound with owner-and-group-only permissions, identified so a finishing
//! holder never unlinks a newer holder's socket.

use std::fs::{self, Permissions};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use rustix::fs::Mode;

use super::HoldError;

/// `(dev, ino, ctime)`: the inode number alone is recycled at once by some filesystems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocketId {
    dev: u64,
    ino: u64,
    ctime: (i64, i64),
}

pub fn socket_id(path: &Path) -> Option<SocketId> {
    let meta = fs::symlink_metadata(path).ok()?;

    Some(SocketId {
        dev: meta.dev(),
        ino: meta.ino(),
        ctime: (meta.ctime(), meta.ctime_nsec()),
    })
}

pub fn remove_if_same(path: &Path, id: SocketId) {
    if socket_id(path) == Some(id) {
        let _ = fs::remove_file(path);
    }
}

/// Binds `path` (mode 0660) and returns the non-blocking listener with its identity. Refuses a
/// live holder's socket and anything that is not a socket; replaces a dead holder's.
pub fn bind(path: &Path) -> Result<(UnixListener, SocketId), HoldError> {
    clear_stale(path)?;

    // Created already restricted: a umask of 022 would expose it for a moment. The umask is
    // process-wide; a holder is a process of its own and sets it before it starts any thread
    // (tests rely on nextest's process-per-test model for the same reason).
    let previous = rustix::process::umask(Mode::from_raw_mode(0o117));
    let bound = UnixListener::bind(path);

    rustix::process::umask(previous);

    let listener = bound?;

    match finish(path, &listener) {
        Ok(id) => Ok((listener, id)),
        Err(error) => {
            let _ = fs::remove_file(path);

            Err(error)
        }
    }
}

fn finish(path: &Path, listener: &UnixListener) -> Result<SocketId, HoldError> {
    fs::set_permissions(path, Permissions::from_mode(0o660))?;
    listener.set_nonblocking(true)?;

    socket_id(path).ok_or_else(|| HoldError::Socket(path.to_path_buf()))
}

fn clear_stale(path: &Path) -> Result<(), HoldError> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };

    if !meta.file_type().is_socket() {
        return Err(HoldError::NotSocket(path.to_path_buf()));
    }

    if UnixStream::connect(path).is_ok() {
        return Err(HoldError::AlreadyHeld(path.to_path_buf()));
    }

    fs::remove_file(path)?;

    Ok(())
}
