//! The file walker shared by `search` and `find_files`.

use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobMatcher};
use ignore::WalkBuilder;

use crate::resolve;

/// A glob that matches a path relative to the work dir; one without `/` also matches names.
pub struct PathGlob {
    matcher: GlobMatcher,
    by_name: bool,
}

impl PathGlob {
    pub fn new(pattern: &str) -> Result<Self, String> {
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|err| format!("bad glob {pattern}: {err}"))?;

        Ok(Self {
            matcher: glob.compile_matcher(),
            by_name: !pattern.contains('/'),
        })
    }

    fn matches(&self, relative: &Path) -> bool {
        self.matcher.is_match(relative)
            || (self.by_name
                && relative
                    .file_name()
                    .is_some_and(|n| self.matcher.is_match(n)))
    }
}

/// The real work dir and the folder or file a tool starts from.
pub fn scope(root: &Path, path: Option<&str>) -> Result<(PathBuf, PathBuf), String> {
    let real_root = resolve(root, ".")?;
    let start = resolve(root, path.unwrap_or("."))?;
    let inside_git = start
        .strip_prefix(&real_root)
        .is_ok_and(|relative| relative.components().any(|part| part.as_os_str() == ".git"));

    if inside_git {
        return Err(format!("{} is inside .git", path.unwrap_or(".")));
    }

    Ok((real_root, start))
}

/// Visits each file under `start` in path order: `.gitignore`, `.ignore` and
/// `.git/info/exclude` apply, dot-paths are included, `.git` is not.
/// `visit` gets the real path and the path relative to `root`, and returns false to stop.
pub fn files(
    root: &Path,
    start: &Path,
    glob: Option<&PathGlob>,
    mut visit: impl FnMut(&Path, &str) -> bool,
) {
    let walker = WalkBuilder::new(start)
        .hidden(false)
        .require_git(false)
        .git_global(false)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();

    for entry in walker.flatten() {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }

        let relative = relative_to(root, entry.path());

        if glob.is_some_and(|glob| !glob.matches(&relative)) {
            continue;
        }

        if !visit(entry.path(), &relative.to_string_lossy()) {
            return;
        }
    }
}

fn relative_to(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}
