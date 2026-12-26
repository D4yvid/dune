//! Paths an agent passes to a tool: relative to the work dir, never outside it.

use std::path::{Component, Path, PathBuf};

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
