// Adapted from moe (crates/moe-acp/src/platform/unix.rs), AGPL-3.0-only.
//! Finds an engine binary on a search path.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The first executable file named `name` in `search_path` (`PATH` when `None`); a name with a
/// slash is taken as a path.
pub(crate) fn which(name: &str, search_path: Option<&OsStr>) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| executable(path));
    }

    let path =
        search_path.map_or_else(|| std::env::var_os("PATH"), |path| Some(path.to_owned()))?;

    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| executable(candidate))
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn only_an_executable_file_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain");
        let tool = dir.path().join("tool");

        fs::write(&plain, "").unwrap();
        fs::write(&tool, "").unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();

        let path = dir.path().as_os_str();

        assert_eq!(which("tool", Some(path)), Some(tool));
        assert_eq!(which("plain", Some(path)), None);
        assert_eq!(which("missing", Some(path)), None);
        assert_eq!(which("tool", Some(OsStr::new(""))), None);
    }
}
