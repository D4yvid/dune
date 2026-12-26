//! Helpers for the worktree session tests: projects, worktree starts, merges and the host git.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use dune_proto::model::session::{Session, WorkMode};
use dune_proto::{Command, Reply};

use super::WsClient;
use super::projects_env::create;
use super::sessions_env::{Env, FAKE, agent_texts, ask, prompt, transcript, turn_end};

/// The host's git in `dir`; the test fails if it fails. Its stdout, trimmed.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();

    assert!(out.status.success(), "git {args:?}: {out:?}");

    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Creates the project `name`; its id.
pub async fn project(client: &mut WsClient, name: &str) -> String {
    match ask(client, "project", create(name)).await {
        Reply::Project { project } => project.id,
        other => panic!("expected a project, got {other:?}"),
    }
}

/// `session.start` of a fake worktree session.
pub fn worktree_start(project: Option<&str>, base: Option<&str>, prompt: Option<&str>) -> Command {
    Command::SessionStart {
        profile_id: FAKE.to_owned(),
        project_id: project.map(str::to_owned),
        title: None,
        prompt: prompt.map(str::to_owned),
        mode: Some(WorkMode::Worktree),
        base: base.map(str::to_owned),
    }
}

/// The session a start command answers with.
pub async fn started(client: &mut WsClient, command: Command) -> Session {
    match ask(client, "start", command).await {
        Reply::Session { session } => session,
        other => panic!("expected a session, got {other:?}"),
    }
}

/// The worktree of `session` in `project`, on the host.
pub fn worktree(env: &Env, project: &str, session: &str) -> PathBuf {
    env.root
        .path()
        .join(".dune-worktrees")
        .join(project)
        .join(session)
}

pub fn merge_command(id: &str) -> Command {
    Command::SessionMerge {
        session_id: id.to_owned(),
    }
}

/// The directories the fake agent's `pwd` reported in the transcript of `id`.
pub async fn reported_dirs(client: &mut WsClient, id: &str) -> Vec<String> {
    agent_texts(&transcript(client, id).await)
        .into_iter()
        .filter_map(|text| text.strip_prefix("cwd: ").map(str::to_owned))
        .collect()
}

/// A `pwd` turn of the fake agent (past its first prompt, which carries the instructions).
pub async fn pwd_turn(client: &mut WsClient, id: &str) {
    prompt(client, id, "pwd").await;
    turn_end(client).await;
}

/// A worktree session of the new project `alpha` from its current branch, past its first turn
/// and one `pwd` turn.
pub async fn after_a_pwd(client: &mut WsClient) -> Session {
    let alpha = project(client, "alpha").await;
    let session = started(client, worktree_start(Some(&alpha), None, Some("hi"))).await;

    turn_end(client).await;
    pwd_turn(client, &session.id).await;

    session
}

/// A worktree session of the new project `alpha`, whose `main` tracks `*.bin` with Git LFS.
pub async fn lfs_worktree_session(env: &mut Env, prompt: Option<&str>) -> Session {
    let alpha = project(&mut env.client, "alpha").await;
    let folder = env.root.path().join("alpha");

    std::fs::write(folder.join(".gitattributes"), "*.bin filter=lfs\n").unwrap();
    git(&folder, &["add", ".gitattributes"]);
    git(&folder, &["commit", "-q", "-m", "lfs"]);

    started(&mut env.client, worktree_start(Some(&alpha), None, prompt)).await
}
