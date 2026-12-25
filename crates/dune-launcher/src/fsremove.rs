//! Removing a closed session's folders from the agent user's home, as root. The agent owns them
//! and may have planted symlinks there, so every step goes through directory file descriptors
//! and never follows a link: a symlink is removed itself, never what it points to.

use std::ffi::CString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, Dir, Mode, OFlags};
use rustix::io::Errno;

const DIR_FLAGS: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::RDONLY);

/// How deep a removed tree may go; a deeper one is left in place and reported.
const MAX_DEPTH: usize = 128;

/// Removes `base/parents…/name` and everything in it. A missing entry is no error; a symlink on
/// the way through `parents` is.
pub fn remove_tree(base: &Path, parents: &[&str], name: &str) -> io::Result<()> {
    let mut dir = rustix::fs::open(base, DIR_FLAGS, Mode::empty())?;

    for part in parents {
        dir = match rustix::fs::openat(&dir, *part, DIR_FLAGS, Mode::empty()) {
            Ok(next) => next,
            Err(Errno::NOENT) => return Ok(()),
            Err(errno) => return Err(errno.into()),
        };
    }

    remove_entry(&dir, &CString::new(name)?, 0)
}

/// Removes the entry `name` of `dir`: a file or link at once, a directory with its contents.
fn remove_entry(dir: &OwnedFd, name: &CString, depth: usize) -> io::Result<()> {
    match rustix::fs::unlinkat(dir, name.as_c_str(), AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => return Ok(()),
        Err(Errno::ISDIR | Errno::PERM) => {}
        Err(errno) => return Err(errno.into()),
    }

    if depth >= MAX_DEPTH {
        return Err(io::Error::other("the folder is nested too deep to remove"));
    }

    let sub = match rustix::fs::openat(dir, name.as_c_str(), DIR_FLAGS, Mode::empty()) {
        Ok(sub) => sub,
        Err(Errno::NOENT) => return Ok(()),
        Err(errno) => return Err(errno.into()),
    };

    for child in entries(&sub)? {
        remove_entry(&sub, &child, depth + 1)?;
    }

    match rustix::fs::unlinkat(dir, name.as_c_str(), AtFlags::REMOVEDIR) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(errno) => Err(errno.into()),
    }
}

/// The names in `dir`, without `.` and `..`, read before any of them is removed.
fn entries(dir: &OwnedFd) -> io::Result<Vec<CString>> {
    let mut names = Vec::new();

    for entry in Dir::read_from(dir)? {
        let name = entry?.file_name().to_owned();

        if name.as_bytes() != b"." && name.as_bytes() != b".." {
            names.push(name);
        }
    }

    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_tree_goes_with_everything_in_it_and_links_are_not_followed() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let tree = base.path().join("a/s");

        std::fs::create_dir_all(tree.join("x/y")).unwrap();
        std::fs::write(tree.join("x/y/file"), "x").unwrap();
        std::fs::write(outside.path().join("keep"), "keep").unwrap();
        symlink(outside.path(), tree.join("dirlink")).unwrap();
        symlink(outside.path().join("keep"), tree.join("x/link")).unwrap();

        remove_tree(base.path(), &["a"], "s").unwrap();

        assert!(!tree.exists());
        assert!(base.path().join("a").exists());
        assert_eq!(
            std::fs::read_to_string(outside.path().join("keep")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn a_missing_tree_is_no_error() {
        let base = tempfile::tempdir().unwrap();

        remove_tree(base.path(), &["a"], "s").unwrap();
        std::fs::create_dir(base.path().join("a")).unwrap();
        remove_tree(base.path(), &["a"], "s").unwrap();
    }

    #[test]
    fn a_symlink_among_the_parents_is_refused() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();

        std::fs::create_dir(outside.path().join("s")).unwrap();
        symlink(outside.path(), base.path().join("a")).unwrap();

        assert!(remove_tree(base.path(), &["a"], "s").is_err());
        assert!(outside.path().join("s").exists());
    }

    #[test]
    fn a_symlink_as_the_tree_itself_is_removed_alone() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();

        std::fs::write(outside.path().join("keep"), "keep").unwrap();
        symlink(outside.path(), base.path().join("s")).unwrap();

        remove_tree(base.path(), &[], "s").unwrap();

        assert!(!base.path().join("s").exists());
        assert!(outside.path().join("keep").exists());
    }
}
