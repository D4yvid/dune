//! The package set on a session's `PATH`, and the removal of the links with their session or
//! their project.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use dune_launcher::Context;
use dune_launcher::delete::delete_session;
use dune_launcher::envs::{link_env, remove_project_links, session_env};
use dune_launcher::holder::holder_spec;
use dune_launcher::protocol::{EngineKind, Reply, SpawnHolder};
use dune_launcher::sandbox::{agent_path, sandbox_argv};
use support::envs::{OTHER, S1, STORE, demo, worktree};
use support::nix::with_nix;

fn holder(session: &str, worktree: bool) -> SpawnHolder {
    SpawnHolder {
        session: session.to_owned(),
        engine_argv: vec!["dune".to_owned(), "acp".to_owned(), "fake".to_owned()],
        engine_kind: EngineKind::Acp,
        project: Some("demo".to_owned()),
        account: None,
        env: Default::default(),
        worktree,
    }
}

/// The `PATH` the sandbox of the holder gets.
fn path_of(ctx: &Context, request: &SpawnHolder) -> String {
    let spec = holder_spec(ctx, request).unwrap();
    let argv = sandbox_argv(&spec.sandbox);
    let at = argv.iter().position(|word| word == "PATH").unwrap();

    argv[at + 1].to_string_lossy().into_owned()
}

fn with_dune(mut ctx: Context) -> Context {
    ctx.dune_bin = ctx.sh.clone();

    ctx
}

fn linked(ctx: &Context, name: &str, target: &str) {
    link_env(&ctx.envs_dir, name, Path::new(target)).unwrap();
}

#[tokio::test]
async fn a_session_path_starts_with_its_project_env() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_dune(demo(&dir, "exit 0"));

    assert!(!path_of(&ctx, &holder(S1, false)).contains("/nix/store"));

    linked(&ctx, "demo", STORE);

    assert_eq!(
        path_of(&ctx, &holder(S1, false)),
        agent_path("me", Some(Path::new(STORE)))
    );
    assert!(path_of(&ctx, &holder(S1, false)).starts_with(&format!("{STORE}/bin:")));
}

#[tokio::test]
async fn a_worktree_session_prefers_its_own_env() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_dune(demo(&dir, "exit 0"));

    worktree(&ctx, S1);
    linked(&ctx, "demo", STORE);

    assert!(path_of(&ctx, &holder(S1, true)).starts_with(&format!("{STORE}/bin:")));

    linked(&ctx, &format!("demo@{S1}"), OTHER);

    assert!(path_of(&ctx, &holder(S1, true)).starts_with(&format!("{OTHER}/bin:")));
    // The project-root session of the same project keeps the project's.
    assert!(path_of(&ctx, &holder(S1, false)).starts_with(&format!("{STORE}/bin:")));
}

#[tokio::test]
async fn a_link_whose_target_is_not_a_store_path_is_not_put_on_path() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_dune(demo(&dir, "exit 0"));

    std::os::unix::fs::symlink("/tmp/evil", ctx.envs_dir.join("demo")).unwrap();

    assert_eq!(session_env(&ctx.envs_dir, "demo", None), None);
    assert_eq!(path_of(&ctx, &holder(S1, false)), agent_path("me", None));
    assert!(!path_of(&ctx, &holder(S1, false)).contains("evil"));
}

#[test]
fn the_agent_path_puts_the_env_first() {
    let plain = agent_path("dune-agent", None);

    assert_eq!(
        plain,
        "/nix/var/nix/profiles/per-user/dune-agent/profile/bin:/nix/var/nix/profiles/default/bin"
    );
    assert_eq!(
        agent_path("dune-agent", Some(Path::new(STORE))),
        format!("{STORE}/bin:{plain}")
    );
}

#[tokio::test]
async fn delete_removes_the_sessions_env_link() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, "exit 0");

    linked(&ctx, "demo", STORE);
    linked(&ctx, &format!("demo@{S1}"), OTHER);

    let reply = delete_session(&ctx, S1, Some("demo"), None).await;

    assert_eq!(reply, Reply::Deleted { kept_branch: false });
    assert!(std::fs::symlink_metadata(ctx.envs_dir.join(format!("demo@{S1}"))).is_err());
    assert!(std::fs::symlink_metadata(ctx.envs_dir.join("demo")).is_ok());
}

#[test]
fn deleting_a_project_removes_its_env_links_only() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "exit 0");

    for name in [
        "demo",
        "demo@s_0000000000000001",
        "demo@s_0000000000000002",
        "demo2",
        "demo-x@s_0000000000000001",
        "other",
    ] {
        linked(&ctx, name, STORE);
    }

    remove_project_links(&ctx.envs_dir, "demo").unwrap();

    let mut left: Vec<_> = std::fs::read_dir(&ctx.envs_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();

    left.sort();

    assert_eq!(left, ["demo-x@s_0000000000000001", "demo2", "other"]);

    // A missing folder is nothing to remove.
    remove_project_links(&dir.path().join("missing"), "demo").unwrap();
}
