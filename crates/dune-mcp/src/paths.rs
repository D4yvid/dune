//! Paths an agent passes to a tool: relative to the work dir, never outside it.

use std::fs::File;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
use rustix::io::Errno;

/// Resolves `path` against `root` and returns the real path of an existing entry.
///
/// Absolute paths, `..` that leaves the work dir and symlinks that resolve outside it
/// are refused with `<path> is outside the work dir`.
pub fn resolve(root: &Path, path: &str) -> Result<PathBuf, String> {
    let outside = || format!("{path} is outside the work dir");
    let requested = Path::new(path);

    if requested.is_absolute() || leaves(requested) {
        return Err(outside());
    }

    let real_root = root
        .canonicalize()
        .map_err(|err| format!("the work dir is unreadable: {err}"))?;

    let real = real_root
        .join(requested)
        .canonicalize()
        .map_err(|err| format!("{path}: {err}"))?;

    if real.starts_with(&real_root) {
        Ok(real)
    } else {
        Err(outside())
    }
}

/// True when `..` components climb above the starting directory.
fn leaves(path: &Path) -> bool {
    let mut depth = 0_usize;

    for component in path.components() {
        match component {
            Component::ParentDir => {
                let Some(up) = depth.checked_sub(1) else {
                    return true;
                };

                depth = up;
            }
            Component::Normal(_) => depth += 1,
            Component::RootDir | Component::Prefix(_) => return true,
            Component::CurDir => {}
        }
    }

    false
}

/// Opens an existing file for reading, resolved with `openat2` beneath the work dir, so that a
/// path component swapped for a symlink after [`resolve`] cannot lead out of it.
pub fn open_beneath(root: &Path, path: &str) -> Result<File, String> {
    let outside = || format!("{path} is outside the work dir");
    let real = resolve(root, path)?;
    let real_root = resolve(root, ".")?;
    let relative = real.strip_prefix(&real_root).map_err(|_| outside())?;
    let relative = if relative.as_os_str().is_empty() {
        Path::new(".")
    } else {
        relative
    };

    let dir = File::open(&real_root).map_err(|err| format!("the work dir is unreadable: {err}"))?;
    // NONBLOCK, so that opening a FIFO cannot wait for a writer.
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let beneath = ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS;

    match openat2(&dir, relative, flags, Mode::empty(), beneath) {
        Ok(fd) => Ok(File::from(fd)),
        Err(Errno::XDEV | Errno::LOOP) => Err(outside()),
        Err(Errno::NOSYS) => Err("read_range needs Linux 5.6 or newer (openat2)".to_owned()),
        Err(err) => Err(format!("{path}: {}", std::io::Error::from(err))),
    }
}
