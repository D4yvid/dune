//! Users, groups and programs, read from `/etc/passwd`, `/etc/group` and `PATH` without libc.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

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

/// The gid of group `name` in group-format `contents`.
pub fn lookup_group(contents: &str, name: &str) -> Option<u32> {
    contents.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();

        match fields.as_slice() {
            [group, _, gid, ..] if *group == name => gid.parse().ok(),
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
