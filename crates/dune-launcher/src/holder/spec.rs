//! The holder of a `spawn_holder` request: everything about it that can be refused, checked
//! before anything is created.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::Context;
use crate::envs::session_env;
use crate::policy::{
    PolicyError, check_env, check_name, check_session_id, engine_program, project_dir, worktree_dir,
};
use crate::protocol::SpawnHolder;
use crate::sandbox::{Account, SandboxSpec, WorkDir};
use crate::spawn::HolderSpec;

/// Everything about the request that can be refused, checked before anything is created.
pub fn holder_spec(ctx: &Context, request: &SpawnHolder) -> Result<HolderSpec, PolicyError> {
    check_session_id(&request.session)?;
    check_env(&request.env)?;

    let (argv0, args) = request
        .engine_argv
        .split_first()
        .ok_or_else(|| PolicyError("engine_argv is empty".to_owned()))?;

    let program = engine_program(argv0, &ctx.dune_bin)?;

    if !program.is_file() {
        return Err(PolicyError(format!(
            "the engine program {} is not installed",
            program.display()
        )));
    }

    let account = match &request.account {
        Some(name) => {
            check_name("account", name)?;

            Some(Account {
                dir: ctx.agent_home.join(".config/dune/accounts").join(name),
                var: request.engine_kind.account_var(),
            })
        }
        None => None,
    };

    let work = work_dir(ctx, request)?;

    let mut engine_argv = vec![OsString::from(program)];

    engine_argv.extend(args.iter().map(OsString::from));

    Ok(HolderSpec {
        setpriv: ctx.setpriv.clone(),
        bwrap: ctx.bwrap.clone(),
        sandbox: SandboxSpec {
            agent_user: ctx.agent.name.clone(),
            agent_home: ctx.agent_home.clone(),
            dune_bin: ctx.dune_bin.clone(),
            work,
            account,
            setenv: Vec::new(),
            mcp_dir: Some(ctx.mcp_dir.clone()),
            env: project_env(ctx, request),
        },
        session: request.session.clone(),
        session_dir: session_dir(&ctx.agent_home, &request.session),
        client_uid: ctx.serve.uid,
        engine_argv,
    })
}

/// The project's built package set: the session's own when it works in a worktree and has one.
fn project_env(ctx: &Context, request: &SpawnHolder) -> Option<PathBuf> {
    let project = request.project.as_deref()?;
    let session = request.worktree.then_some(request.session.as_str());

    session_env(&ctx.envs_dir, project, session)
}

fn session_dir(agent_home: &Path, session: &str) -> PathBuf {
    agent_home.join(".local/state/dune/sessions").join(session)
}

/// The project folder, the session's worktree of the project, or a per-session scratch dir.
fn work_dir(ctx: &Context, request: &SpawnHolder) -> Result<WorkDir, PolicyError> {
    let root = &ctx.projects_root;
    let session = &request.session;

    let work = match (&request.project, request.worktree) {
        (Some(name), false) => WorkDir::Project {
            source: project_dir(root, name)?,
            name: name.clone(),
        },
        (Some(name), true) => WorkDir::Worktree {
            git_dir: git_dir(&project_dir(root, name)?)?,
            source: worktree_dir(root, name, session)?,
            name: name.clone(),
            session: session.clone(),
        },
        (None, true) => return Err(PolicyError("a worktree session needs a project".to_owned())),
        (None, false) => WorkDir::Scratch {
            source: ctx.agent_home.join("scratch").join(session),
        },
    };

    Ok(work)
}

/// The project's `.git`: a folder, not a symlink or a file pointing elsewhere.
pub(crate) fn git_dir(project: &Path) -> Result<PathBuf, PolicyError> {
    let git_dir = project.join(".git");
    let plain = git_dir
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_dir());

    if !plain {
        return Err(PolicyError(format!(
            "{} is not a plain folder",
            git_dir.display()
        )));
    }

    Ok(git_dir)
}
