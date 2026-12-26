//! Project package sets through the direct spawner: `project.env.build`, the MCP tool
//! `env_build` and the rebuild after a merge that changed `.dune/packages.nix`. A fake `nix`
//! prints a store path; no test reaches Nix.
#![allow(clippy::unwrap_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use dune_proto::{Command, ErrorCode, Reply};
use support::delete_doubles::delete;
use support::mcp_env::{idle_session, says, test_services};
use support::sessions_env::*;
use support::worktree_env::{git, merge_command, project, started, worktree, worktree_start};
use support::{Setup, start_in};

const STORE: &str = "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-dune-project-env";
const PACKAGES: &str =
    "{ pkgs }: pkgs.buildEnv { name = \"dune-project-env\"; paths = [ pkgs.hello ]; }\n";

/// A server whose direct spawner runs a `nix` that logs its arguments to `<state>/nix.log` and
/// prints `STORE`.
async fn env_with_nix() -> Env {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let nix = state.path().join("nix");
    let body = format!(
        "#!/bin/sh\necho \"$@\" >> '{}/nix.log'\necho 'building...' >&2\necho {STORE}\n",
        state.path().display()
    );

    std::fs::write(&nix, body).unwrap();
    std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();

    let setup = Setup {
        spawner: Some(Arc::new(spawner(root.path(), state.path()).with_nix(nix))),
        profiles: vec![fake_profile()],
        services: test_services(),
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    connect(server, root, state).await
}

fn calls(env: &Env) -> Vec<String> {
    std::fs::read_to_string(env.state.path().join("nix.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn link(env: &Env, name: &str) -> Option<PathBuf> {
    std::fs::read_link(env.state.path().join("envs").join(name)).ok()
}

fn write_packages(folder: &Path) {
    std::fs::create_dir_all(folder.join(".dune")).unwrap();
    std::fs::write(folder.join(".dune/packages.nix"), PACKAGES).unwrap();
}

/// A server, and a worktree session of `alpha` that has finished its first turn and has a
/// package set in its worktree.
async fn packaged_worktree_session() -> (Env, dune_proto::model::session::Session) {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(
        &mut env.client,
        worktree_start(Some(&alpha), None, Some("hi")),
    )
    .await;

    turn_end(&mut env.client).await;
    write_packages(&worktree(&env, "alpha", &session.id));

    (env, session)
}

fn build(project_id: &str) -> Command {
    Command::ProjectEnvBuild {
        project_id: project_id.to_owned(),
    }
}

#[tokio::test]
async fn project_env_build_answers_the_path() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;

    write_packages(&env.root.path().join("alpha"));

    let reply = ask(&mut env.client, "build", build(&alpha)).await;

    assert_eq!(
        reply,
        Reply::ProjectEnv {
            path: STORE.to_owned()
        }
    );
    assert_eq!(link(&env, "alpha"), Some(PathBuf::from(STORE)));

    let calls = calls(&env);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].starts_with("build --no-link --print-out-paths --impure --expr "));
    assert!(
        calls[0].contains(&format!(
            "import {}/alpha/.dune/packages.nix",
            std::fs::canonicalize(env.root.path()).unwrap().display()
        )),
        "{}",
        calls[0]
    );
}

#[tokio::test]
async fn project_env_build_refuses_what_it_cannot_build() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;
    let (code, message) = refused(&mut env.client, build(&alpha)).await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert_eq!(message, "alpha has no .dune/packages.nix");

    let (code, _) = refused(&mut env.client, build("p_unknown")).await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert!(calls(&env).is_empty(), "nothing ran");
}

#[tokio::test]
async fn env_build_from_an_agent_returns_the_bin_path() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;

    write_packages(&env.root.path().join("alpha"));

    let id = started(&mut env.client, start_command(Some("hi"), Some(&alpha)))
        .await
        .id;

    turn_end(&mut env.client).await;

    let texts = says(&mut env, &id, "mcp env_build {}").await;
    let expected = format!(
        "mcp: built {STORE}; new sessions get {STORE}/bin on PATH; \
         in this session prefix your commands with PATH={STORE}/bin:$PATH"
    );

    assert!(texts.contains(&expected), "{texts:?}");
    assert_eq!(link(&env, "alpha"), Some(PathBuf::from(STORE)));
}

#[tokio::test]
async fn env_build_of_a_worktree_session_builds_its_worktree() {
    let (mut env, session) = packaged_worktree_session().await;

    let texts = says(&mut env, &session.id, "mcp env_build {}").await;

    assert!(
        texts
            .iter()
            .any(|text| text.starts_with(&format!("mcp: built {STORE}"))),
        "{texts:?}"
    );
    assert_eq!(
        link(&env, &format!("alpha@{}", session.id)),
        Some(PathBuf::from(STORE))
    );
    assert_eq!(
        link(&env, "alpha"),
        None,
        "the project's own link is untouched"
    );
    assert!(calls(&env)[0].contains(&format!(
        "/.dune-worktrees/alpha/{}/.dune/packages.nix",
        session.id
    )));
}

#[tokio::test]
async fn deleting_a_worktree_session_removes_its_env_link() {
    let (mut env, session) = packaged_worktree_session().await;
    says(&mut env, &session.id, "mcp env_build {}").await;

    assert!(link(&env, &format!("alpha@{}", session.id)).is_some());

    delete(&mut env.client, &session.id).await;

    assert_eq!(link(&env, &format!("alpha@{}", session.id)), None);
}

#[tokio::test]
async fn env_build_without_a_project_is_an_error() {
    let mut env = env_with_nix().await;
    let id = idle_session(&mut env).await;
    let texts = says(&mut env, &id, "mcp env_build {}").await;

    assert!(
        texts.contains(&"mcp error: env_build needs a project: this session has none".to_owned()),
        "{texts:?}"
    );
    assert!(calls(&env).is_empty());
}

#[tokio::test]
async fn a_merge_that_changes_the_package_set_rebuilds_the_project_env() {
    let mut env = env_with_nix().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let tree = worktree(&env, "alpha", &session.id);

    write_packages(&tree);
    git(&tree, &["add", ".dune/packages.nix"]);
    git(&tree, &["commit", "-q", "-m", "add the package set"]);

    let reply = ask(&mut env.client, "merge", merge_command(&session.id)).await;

    assert!(matches!(reply, Reply::SessionMerged { .. }), "{reply:?}");

    // The rebuild runs in the background: wait for its link, bounded.
    let mut linked = None;

    for _ in 0..500 {
        linked = link(&env, "alpha");

        if linked.is_some() {
            break;
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert_eq!(
        linked,
        Some(PathBuf::from(STORE)),
        "no rebuild after the merge"
    );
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

    let reply = ask(&mut env.client, "merge", merge_command(&session.id)).await;

    assert!(matches!(reply, Reply::SessionMerged { .. }), "{reply:?}");

    // Another command after the merge: anything the merge started has had its chance.
    ask(&mut env.client, "list", Command::ProjectList).await;

    assert!(calls(&env).is_empty());
    assert_eq!(link(&env, "alpha"), None);
}

#[test]
fn serve_refuses_an_unpinned_nixpkgs() {
    let data = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["serve", "--nixpkgs", "nixpkgs", "--data-dir"])
        .arg(data.path())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(!out.status.success());
    assert!(stderr.contains("bad nixpkgs reference"), "{stderr}");
}
