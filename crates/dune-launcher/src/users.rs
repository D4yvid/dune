//! Users and programs, read from `/etc/passwd` and `PATH` without libc.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use crate::Identity;

/// The `(uid, gid)` of user `name` in passwd-format `contents`.
pub fn lookup_user(contents: &str, name: &str) -> Option<(u32, u32)> {
    contents.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();

        match fields.as_slice() {
            [user, _, uid, gid, ..] if *user == name => {
                Some((uid.parse().ok()?, gid.parse().ok()?))
            }
            _ => None,
        }
    })
}

/// The home directory of user `name` in passwd-format `contents`, when it has one.
pub fn lookup_home(contents: &str, name: &str) -> Option<PathBuf> {
    contents.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();

        match fields.as_slice() {
            [user, _, _, _, _, home, ..] if *user == name && !home.is_empty() => {
                Some(PathBuf::from(home))
            }
            _ => None,
        }
    })
}

/// The first executable file called `name` in the colon-separated `path`.
pub fn find_program(path: &str, name: &str) -> Option<PathBuf> {
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join(name))
        .find(|candidate| {
            std::fs::metadata(candidate)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

/// Who owns a folder and with which mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirOwner {
    pub uid: u32,
    pub gid: u32,
    pub mode: u32,
}

/// The MCP socket folder: the serve user owns it, the agent group reads it and, through setgid,
/// the socket made inside it gets the agent group.
pub fn mcp_dir_owner(serve: &Identity, agent: &Identity) -> DirOwner {
    DirOwner {
        uid: serve.uid,
        gid: agent.gid,
        mode: 0o2750,
    }
}
