//! The agent's Nix profile, read as root: its manifest and the generation its link points at. The
//! agent owns the folder, so the manifest is opened with `O_NOFOLLOW` (a symlink as the file
//! itself is refused), never as a blocking FIFO, and read with a bound. The `profile` link is
//! followed on purpose: it points at the generation folder, which is in the Nix store.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use rustix::fs::{Mode, OFlags};

use super::manifest::{Installed, installed};

/// The most of `manifest.json` that is read.
pub const MANIFEST_BYTES: u64 = 1 << 20;

/// The elements of `<profile>/manifest.json`. Only a regular file counts, and only its first
/// [`MANIFEST_BYTES`] are read (a longer manifest is cut, and then not valid JSON). A missing or
/// refused file lists nothing.
pub fn read_manifest(profile: &Path) -> Vec<Installed> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let Ok(fd) = rustix::fs::open(profile.join("manifest.json"), flags, Mode::empty()) else {
        return Vec::new();
    };
    let file = File::from(fd);

    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return Vec::new();
    }

    let mut bytes = Vec::new();

    match file.take(MANIFEST_BYTES).read_to_end(&mut bytes) {
        Ok(_) => installed(&String::from_utf8_lossy(&bytes)),
        Err(_) => Vec::new(),
    }
}

/// The generation the profile link points at: `profile-<n>-link` gives `n`.
pub fn generation(profile: &Path) -> Option<u64> {
    let target = std::fs::read_link(profile).ok()?;
    let name = target.file_name()?.to_str()?;

    name.strip_prefix("profile-")?
        .strip_suffix("-link")?
        .parse()
        .ok()
}
