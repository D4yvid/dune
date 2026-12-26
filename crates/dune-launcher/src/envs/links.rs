//! The links to the built package sets: made, read, and removed.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::check_store_path;
use crate::Context;
use crate::policy::check_name;
use crate::protocol::Reply;

/// The name of the link of `project`, or of its worktree session `session`.
pub fn link_name(project: &str, session: Option<&str>) -> String {
    match session {
        Some(session) => format!("{project}@{session}"),
        None => project.to_owned(),
    }
}

/// Points `<dir>/<link_name>` at `target`: a temporary link, then a `rename`, so a reader sees
/// the old target or the new one. `dir` must be a folder only root can write.
pub fn link_env(dir: &Path, link_name: &str, target: &Path) -> io::Result<()> {
    static TEMPS: AtomicU64 = AtomicU64::new(0);

    if link_name.is_empty() || link_name.starts_with('.') || link_name.contains('/') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("bad env link name {link_name:?}"),
        ));
    }

    let temp = dir.join(format!(
        ".{link_name}.{}.{}.tmp",
        std::process::id(),
        TEMPS.fetch_add(1, Ordering::Relaxed)
    ));

    std::os::unix::fs::symlink(target, &temp)?;

    std::fs::rename(&temp, dir.join(link_name)).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// The store path the link `name` in `dir` names, when it is one.
fn linked(dir: &Path, name: &str) -> Option<PathBuf> {
    let target = std::fs::read_link(dir.join(name)).ok()?;

    if check_store_path(target.to_str()?).is_err() {
        tracing::warn!(
            link = name,
            "an env link does not name a store path: ignored"
        );

        return None;
    }

    Some(target)
}

/// The environment of a session of `project`: its own (`session` is a worktree session) when it
/// has one, else the project's. A link that is not a store path is no environment.
pub fn session_env(dir: &Path, project: &str, session: Option<&str>) -> Option<PathBuf> {
    session
        .and_then(|session| linked(dir, &link_name(project, Some(session))))
        .or_else(|| linked(dir, &link_name(project, None)))
}

/// Removes the link of `project`'s session `session` (or the project's); a missing one is fine.
pub fn remove_link(dir: &Path, project: &str, session: Option<&str>) -> io::Result<()> {
    match std::fs::remove_file(dir.join(link_name(project, session))) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes the project's env link (a project whose package set is gone); none is fine.
pub async fn remove_env(ctx: &Context, project: &str) -> Reply {
    if let Err(error) = check_name("project", project) {
        return Reply::bad_request(error.0);
    }

    let (dir, project) = (ctx.envs_dir.clone(), project.to_owned());
    let removed = tokio::task::spawn_blocking(move || remove_link(&dir, &project, None)).await;

    match removed
        .map_err(io::Error::other)
        .and_then(|removed| removed)
    {
        Ok(()) => Reply::Done,
        Err(error) => Reply::failed(format!("cannot remove the env link: {error}")),
    }
}
