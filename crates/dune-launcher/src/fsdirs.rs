//! Directories and files the launcher, as root, makes in the agent user's home. The agent owns
//! that home and may have planted symlinks, FIFOs or hard links there, so every step goes
//! through directory file descriptors and never follows a link.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

use rustix::fs::{AtFlags, FileType, Gid, Mode, OFlags, Uid};

use crate::tail::file_tail;

/// Who owns a directory and its mode bits.
#[derive(Clone, Copy, Debug)]
pub struct Owner {
    pub uid: u32,
    pub gid: u32,
    pub mode: u32,
}

const DIR_FLAGS: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::RDONLY);

/// Opens `base/parts…`, creating what is missing. Directories it creates on the way get
/// `inner`; the last one gets `leaf` every time, whoever made it. A symlink anywhere on the way
/// (below `base`) is an error.
pub fn ensure_dir(base: &Path, parts: &[&str], inner: Owner, leaf: Owner) -> io::Result<OwnedFd> {
    let mut dir = rustix::fs::open(base, DIR_FLAGS, Mode::empty())?;

    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        let created = make_dir(&dir, part)?;
        let next = rustix::fs::openat(&dir, *part, DIR_FLAGS, Mode::empty())?;

        if last {
            apply(&next, leaf)?;
        } else if created {
            apply(&next, inner)?;
        }

        dir = next;
    }

    Ok(dir)
}

fn make_dir(dir: &OwnedFd, name: &str) -> io::Result<bool> {
    match rustix::fs::mkdirat(dir, name, Mode::from_raw_mode(0o700)) {
        Ok(()) => Ok(true),
        Err(rustix::io::Errno::EXIST) => Ok(false),
        Err(errno) => Err(errno.into()),
    }
}

fn apply(fd: impl AsFd, owner: Owner) -> io::Result<()> {
    rustix::fs::fchown(
        &fd,
        Some(Uid::from_raw(owner.uid)),
        Some(Gid::from_raw(owner.gid)),
    )?;
    rustix::fs::fchmod(&fd, Mode::from_raw_mode(owner.mode))?;

    Ok(())
}

/// Opens `name` in `dir` for appending, creating it: only a regular file with one link. It then
/// gets `owner` and its mode through the descriptor, whatever the process umask.
pub fn open_log(dir: &OwnedFd, name: &str, owner: Owner) -> io::Result<File> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND;
    let file = open_regular(dir, name, flags, Mode::from_raw_mode(owner.mode))?;

    apply(&file, owner)?;

    Ok(file)
}

/// The last `lines` lines of `name` in `dir`, or an empty string when it cannot be read.
pub fn read_tail(dir: &OwnedFd, name: &str, lines: usize) -> String {
    match open_regular(dir, name, OFlags::RDONLY, Mode::empty()) {
        Ok(mut file) => file_tail(&mut file, lines),
        Err(_) => String::new(),
    }
}

/// The text of the plain file `base/parents…/name`, at most `cap` bytes, reached without a
/// symlink; `None` when it or a folder on the way is missing. A longer file is an error.
pub fn read_small(
    base: &Path,
    parents: &[&str],
    name: &str,
    cap: usize,
) -> io::Result<Option<String>> {
    let missing = |error: &io::Error| error.kind() == io::ErrorKind::NotFound;
    let mut dir = rustix::fs::open(base, DIR_FLAGS, Mode::empty())?;

    for part in parents {
        dir = match rustix::fs::openat(&dir, *part, DIR_FLAGS, Mode::empty()) {
            Ok(next) => next,
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(errno) => return Err(errno.into()),
        };
    }

    let file = match open_regular(&dir, name, OFlags::RDONLY, Mode::empty()) {
        Ok(file) => file,
        Err(error) if missing(&error) => return Ok(None),
        Err(error) => return Err(error),
    };

    let mut text = String::new();
    let limit = u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1);

    io::Read::read_to_string(&mut io::Read::take(file, limit), &mut text)?;

    if text.len() > cap {
        return Err(io::Error::other(format!(
            "{name} is longer than {cap} bytes"
        )));
    }

    Ok(Some(text))
}

/// Whether `name` in `dir` is a socket (not a symlink to one).
pub fn is_socket(dir: &OwnedFd, name: &str) -> bool {
    rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
        .is_ok_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::Socket)
}

/// Opens without following a symlink or blocking on a FIFO, then insists on a regular file with
/// a single link (a hard link to another file would let root write or read it).
fn open_regular(dir: &OwnedFd, name: &str, flags: OFlags, mode: Mode) -> io::Result<File> {
    let flags = flags | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
    let fd = rustix::fs::openat(dir, name, flags, mode)?;
    let stat = rustix::fs::fstat(fd.as_fd())?;

    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_nlink != 1 {
        return Err(io::Error::other(format!(
            "{name} is not a plain file; refusing it"
        )));
    }

    Ok(File::from(fd))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use super::*;

    fn me(mode: u32) -> Owner {
        Owner {
            uid: rustix::process::geteuid().as_raw(),
            gid: rustix::process::getegid().as_raw(),
            mode,
        }
    }

    #[test]
    fn missing_dirs_are_created_with_their_modes() {
        let base = tempfile::tempdir().unwrap();

        ensure_dir(base.path(), &["a", "b", "leaf"], me(0o755), me(0o2770)).unwrap();

        let mode = |path: &str| std::fs::metadata(base.path().join(path)).unwrap().mode() & 0o7777;

        assert_eq!(mode("a"), 0o755);
        assert_eq!(mode("a/b"), 0o755);
        assert_eq!(mode("a/b/leaf"), 0o2770);
    }

    #[test]
    fn an_existing_leaf_gets_its_mode_again_and_inner_dirs_keep_theirs() {
        let base = tempfile::tempdir().unwrap();

        std::fs::create_dir_all(base.path().join("a/leaf")).unwrap();
        std::fs::set_permissions(
            base.path().join("a"),
            std::fs::Permissions::from_mode(0o711),
        )
        .unwrap();

        ensure_dir(base.path(), &["a", "leaf"], me(0o755), me(0o700)).unwrap();

        let mode = |path: &str| std::fs::metadata(base.path().join(path)).unwrap().mode() & 0o7777;

        assert_eq!(mode("a"), 0o711);
        assert_eq!(mode("a/leaf"), 0o700);
    }

    #[test]
    fn a_symlink_on_the_way_is_refused() {
        let base = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();

        symlink(elsewhere.path(), base.path().join("a")).unwrap();

        assert!(ensure_dir(base.path(), &["a", "leaf"], me(0o755), me(0o700)).is_err());
        assert!(ensure_dir(base.path(), &["a"], me(0o755), me(0o700)).is_err());
        assert!(!elsewhere.path().join("leaf").exists());
    }

    #[test]
    fn the_log_must_be_a_plain_file() {
        let base = tempfile::tempdir().unwrap();
        let dir = ensure_dir(base.path(), &["s"], me(0o755), me(0o700)).unwrap();
        let target = base.path().join("target");

        std::fs::write(&target, "secret").unwrap();
        symlink(&target, base.path().join("s/link")).unwrap();
        std::fs::hard_link(&target, base.path().join("s/hard")).unwrap();
        rustix::fs::mkfifoat(&dir, "fifo", Mode::from_raw_mode(0o600)).unwrap();

        for name in ["link", "hard", "fifo"] {
            assert!(
                open_log(&dir, name, me(0o640)).is_err(),
                "{name} was opened"
            );
            assert_eq!(read_tail(&dir, name, 5), "", "{name} was read");
        }

        assert_eq!(std::fs::read_to_string(&target).unwrap(), "secret");
    }

    #[test]
    fn the_tail_is_the_last_lines_of_the_log() {
        let base = tempfile::tempdir().unwrap();
        let dir = ensure_dir(base.path(), &["s"], me(0o755), me(0o700)).unwrap();
        let mut log = open_log(&dir, "hold.log", me(0o640)).unwrap();

        for line in 1..=30 {
            std::io::Write::write_all(&mut log, format!("line {line}\n").as_bytes()).unwrap();
        }

        assert_eq!(read_tail(&dir, "hold.log", 2), "line 29\nline 30");
        assert_eq!(read_tail(&dir, "missing", 2), "");
    }

    #[test]
    fn only_a_real_socket_counts_as_one() {
        let base = tempfile::tempdir().unwrap();
        let dir = ensure_dir(base.path(), &["s"], me(0o755), me(0o700)).unwrap();
        let _listener = std::os::unix::net::UnixListener::bind(base.path().join("real")).unwrap();

        symlink(base.path().join("real"), base.path().join("s/link")).unwrap();

        assert!(!is_socket(&dir, "link"));
        assert!(!is_socket(&dir, "missing"));
        std::fs::rename(base.path().join("real"), base.path().join("s/real")).unwrap();
        assert!(is_socket(&dir, "real"));
    }

    #[test]
    fn the_log_gets_its_owner_and_mode_whatever_the_umask() {
        let base = tempfile::tempdir().unwrap();
        let dir = ensure_dir(base.path(), &["s"], me(0o755), me(0o700)).unwrap();
        let previous = rustix::process::umask(Mode::from_raw_mode(0o077));
        let opened = open_log(&dir, "hold.log", me(0o640));

        rustix::process::umask(previous);
        opened.unwrap();

        let meta = std::fs::metadata(base.path().join("s/hold.log")).unwrap();

        assert_eq!(meta.mode() & 0o7777, 0o640);
        assert_eq!(meta.uid(), me(0).uid);
        assert_eq!(meta.gid(), me(0).gid);
    }
}
