//! `delete_session`: stop the session's holder, then remove everything the session left: its
//! session dir, its scratch dir and, for a worktree session, its worktree and its branch once
//! the base has it. An unmerged branch stays, so no committed work is lost.

use std::io;
use std::path::PathBuf;

use crate::fsremove::remove_tree;
use crate::holders::Busy;
use crate::policy::{PolicyError, WORKTREES_DIR, check_branch, check_name, check_session_id};
use crate::protocol::{ErrorCode, Reply};
use crate::worktrees::{self, LauncherGit};
use crate::{Context, envs};

/// Where a session's dir lives in the agent's home.
pub(crate) const SESSIONS: [&str; 4] = [".local", "state", "dune", "sessions"];

/// Deletes `session`; `worktree_base` is set (to its base) only for a worktree session.
pub async fn delete_session(
    ctx: &Context,
    session: &str,
    project: Option<&str>,
    worktree_base: Option<&str>,
) -> Reply {
    if let Err(error) = check(session, project, worktree_base) {
        return Reply::bad_request(error.0);
    }

    // Held to the end: no holder can start for the session while it goes.
    let _claim = match ctx.pending.claim(session) {
        Ok(claim) => claim,
        Err(Busy::InFlight) => {
            return Reply::error(
                ErrorCode::Conflict,
                format!("a holder is being started for session {session}"),
            );
        }
        Err(Busy::Stopping) => return Reply::failed("the launcher is stopping"),
    };

    ctx.holders.kill_session(session);

    if let Err(error) = remove_home_dirs(ctx.agent_home.clone(), session.to_owned()).await {
        return Reply::failed(format!("cannot remove the session's folders: {error}"));
    }

    if let Some(project) = project {
        remove_env_link(ctx, project, session).await;
    }

    let (Some(project), Some(base)) = (project, worktree_base) else {
        return Reply::Deleted { kept_branch: false };
    };

    match remove_worktree(ctx, project, session, base).await {
        Ok(kept_branch) => Reply::Deleted { kept_branch },
        Err(reply) => reply,
    }
}

/// The session's environment link, when it has one. A failure is logged: the link is a root
/// of the garbage collector, not the session.
async fn remove_env_link(ctx: &Context, project: &str, session: &str) {
    let (dir, project, session) = (ctx.envs_dir.clone(), project.to_owned(), session.to_owned());
    let removed =
        tokio::task::spawn_blocking(move || envs::remove_link(&dir, &project, Some(&session)))
            .await;

    if let Ok(Err(error)) | Err(error) = removed.map_err(io::Error::other) {
        tracing::warn!(%error, "cannot remove a session's env link");
    }
}

fn check(
    session: &str,
    project: Option<&str>,
    worktree_base: Option<&str>,
) -> Result<(), PolicyError> {
    check_session_id(session)?;

    if let Some(project) = project {
        check_name("project", project)?;
    }

    match (project, worktree_base) {
        (_, None) => Ok(()),
        (Some(_), Some(base)) => check_branch(base),
        (None, Some(_)) => Err(PolicyError(
            "a worktree session needs its project".to_owned(),
        )),
    }
}

/// The session dir and the scratch dir, as root, without following a link.
async fn remove_home_dirs(home: PathBuf, session: String) -> io::Result<()> {
    tokio::task::spawn_blocking(move || {
        remove_tree(&home, &SESSIONS, &session)?;
        remove_tree(&home, &["scratch"], &session)
    })
    .await
    .map_err(io::Error::other)?
}

/// The worktree and a merged branch. A project folder that is gone leaves no branch to keep:
/// only the worktree folder goes.
async fn remove_worktree(
    ctx: &Context,
    project: &str,
    session: &str,
    base: &str,
) -> Result<bool, Reply> {
    let Ok(run) = LauncherGit::new(ctx, project) else {
        let (root, project, session) = (
            ctx.projects_root.clone(),
            project.to_owned(),
            session.to_owned(),
        );

        tokio::task::spawn_blocking(move || {
            remove_tree(&root, &[WORKTREES_DIR, &project], &session)
        })
        .await
        .map_err(io::Error::other)
        .and_then(|removed| removed)
        .map_err(|error| Reply::failed(format!("cannot remove the worktree: {error}")))?;

        return Ok(false);
    };

    worktrees::remove(&run, &run.paths(), session, base)
        .await
        .map_err(|failure| failure.reply("the worktree removal"))
}
