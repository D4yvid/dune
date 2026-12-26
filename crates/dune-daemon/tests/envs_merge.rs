//! The package set after a merge, and on a direct holder's PATH.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;
use std::time::Duration;

use dune_proto::{Command, Reply};
use support::envs_env::{STORE, build, calls, env_with_nix, link, write_packages};
use support::sessions_env::*;
use support::worktree_env::{git, merge_command, project, started, worktree, worktree_start};

/// A worktree session of `alpha` on `base` that commits the package set (or removes it, when
/// `remove`), and merges. Returns once the merge answered.
async fn merged(env: &mut Env, alpha: &str, base: Option<&str>, remove: bool) {
    let session = started(&mut env.client, worktree_start(Some(alpha), base, None)).await;
    let tree = worktree(env, "alpha", &session.id);

    if remove {
        git(&tree, &["rm", "-q", ".dune/packages.nix"]);
    } else {
        write_packages(&tree);
        git(&tree, &["add", ".dune/packages.nix"]);
    }

    git(&tree, &["commit", "-q", "-m", "change the package set"]);

    let reply = ask(&mut env.client, "merge", merge_command(&session.id)).await;

    assert!(matches!(reply, Reply::SessionMerged { .. }), "{reply:?}");
}

/// Commits the package set in the project folder, so the base is clean.
fn commit_packages(env: &Env, project: &str) {
    let folder = env.root.path().join(project);

    write_packages(&folder);
    git(&folder, &["add", ".dune/packages.nix"]);
    git(&folder, &["commit", "-q", "-m", "add the package set"]);
}

async fn wait_for(env: &Env, name: &str, present: bool) -> bool {
    for _ in 0..500 {
        if link(env, name).is_some() == present {
            return true;
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    false
}

#[tokio::test]
async fn a_merge_that_changes_the_package_set_rebuilds_the_project_env() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;

    merged(&mut env, &alpha, None, false).await;

    // The rebuild runs in the background: wait for its link, bounded.
    assert!(
        wait_for(&env, "alpha", true).await,
        "no rebuild after the merge"
    );
    assert_eq!(link(&env, "alpha"), Some(Path::new(STORE).to_path_buf()));
}

#[tokio::test]
async fn a_merge_that_leaves_the_package_set_alone_builds_nothing() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let tree = worktree(&env, "alpha", &session.id);

    std::fs::write(tree.join("work.txt"), "work\n").unwrap();
    git(&tree, &["add", "work.txt"]);
    git(&tree, &["commit", "-q", "-m", "work"]);
    ask(&mut env.client, "merge", merge_command(&session.id)).await;
    settled(&mut env).await;

    assert!(calls(&env).is_empty());
    assert_eq!(link(&env, "alpha"), None);
}

#[tokio::test]
async fn a_merge_that_deletes_the_package_set_removes_the_project_env() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;

    commit_packages(&env, "alpha");
    ask(&mut env.client, "build", build(&alpha)).await;

    assert!(link(&env, "alpha").is_some());

    merged(&mut env, &alpha, None, true).await;

    assert!(
        wait_for(&env, "alpha", false).await,
        "the link outlived the package set"
    );
}

#[tokio::test]
async fn a_merge_into_a_branch_that_is_not_checked_out_builds_nothing() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;

    git(&env.root.path().join("alpha"), &["branch", "other"]);
    merged(&mut env, &alpha, Some("other"), false).await;
    settled(&mut env).await;

    assert!(calls(&env).is_empty());
    assert_eq!(link(&env, "alpha"), None);
}

/// Another command after a merge: anything the merge started has had its chance.
async fn settled(env: &mut Env) {
    ask(&mut env.client, "list", Command::ProjectList).await;
}

#[tokio::test]
async fn a_direct_holder_gets_the_project_env_first_on_its_path() {
    use dune_launcher::envs::link_env;

    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = support::projects_env::direct(root.path(), state.path());
    let marker = root.path().join("alpha/path.txt");

    std::fs::create_dir(root.path().join("alpha")).unwrap();
    std::fs::create_dir(state.path().join("envs")).unwrap();
    link_env(&state.path().join("envs"), "alpha", Path::new(STORE)).unwrap();

    let mut request = support::spawner_env::request("s_00000000000000bb");

    request.project = Some("alpha".to_owned());
    request.engine_argv = vec![
        "/bin/sh".into(),
        "-c".into(),
        format!("echo \"$PATH\" > '{}'; sleep 20", marker.display()),
    ];

    dune_daemon::agents::Spawner::spawn_holder(&spawner, request)
        .await
        .unwrap();

    let mut path = String::new();

    for _ in 0..500 {
        path = std::fs::read_to_string(&marker).unwrap_or_default();

        if path.ends_with('\n') {
            break;
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert!(path.starts_with(&format!("{STORE}/bin:")), "{path:?}");
}
