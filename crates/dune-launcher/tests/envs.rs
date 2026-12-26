//! Project package sets: `.dune/packages.nix` built through Nix in the project's sandbox, the
//! links that put the result on the agents' PATH, and their removal. No test reaches Nix: a
//! fake `nix` script prints a store path.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use dune_launcher::engines::DEFAULT_NIXPKGS;
use dune_launcher::envs::{build_argv, build_env, check_store_path, link_env};
use dune_launcher::protocol::{ErrorCode, Reply, Request};
use support::envs::{OTHER, S1, STORE, demo, prints, worktree};
use support::nix::{calls, serve_in, with_nix};

fn expression(work: &str) -> String {
    format!(
        "let pkgs = (builtins.getFlake \"{DEFAULT_NIXPKGS}\").legacyPackages.${{builtins.currentSystem}}; \
         in import {work}/.dune/packages.nix {{ inherit pkgs; }}"
    )
}

#[test]
fn the_build_argv_is_nix_build_of_the_package_set() {
    let argv = build_argv(
        Path::new("/x/nix"),
        DEFAULT_NIXPKGS,
        Path::new("/work/demo"),
    );
    let expected = [
        "/x/nix",
        "build",
        "--no-link",
        "--print-out-paths",
        "--impure",
        "--expr",
        &expression("/work/demo"),
    ];

    assert_eq!(argv, expected);
}

#[tokio::test]
async fn the_env_build_runs_nix_build_in_the_project_sandbox() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &prints(STORE));
    let reply = build_env(&ctx, "demo", None).await;

    assert_eq!(reply, Reply::Env { path: STORE.into() });
    assert_eq!(
        calls(&dir),
        [format!(
            "build --no-link --print-out-paths --impure --expr {}",
            expression("/work/demo")
        )]
    );
}

#[tokio::test]
async fn the_build_allows_unfree_packages_and_turns_on_flakes() {
    let dir = tempfile::tempdir().unwrap();
    let body = format!(
        "echo \"$NIXPKGS_ALLOW_UNFREE|$NIX_CONFIG|$NIX_REMOTE\" > '{}/env.log'\n{}",
        dir.path().display(),
        prints(STORE)
    );
    let ctx = demo(&dir, &body);

    build_env(&ctx, "demo", None).await;

    assert_eq!(
        std::fs::read_to_string(dir.path().join("env.log")).unwrap(),
        "1|extra-experimental-features = nix-command flakes|daemon\n"
    );
}

#[tokio::test]
async fn a_session_build_runs_in_the_sessions_worktree() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &prints(STORE));

    worktree(&ctx, S1);

    let reply = build_env(&ctx, "demo", Some(S1)).await;

    assert!(matches!(reply, Reply::Env { .. }), "{reply:?}");
    assert_eq!(
        calls(&dir),
        [format!(
            "build --no-link --print-out-paths --impure --expr {}",
            expression(&format!("/work/.dune-worktrees/demo/{S1}"))
        )]
    );
    assert_eq!(
        std::fs::read_link(ctx.envs_dir.join(format!("demo@{S1}"))).unwrap(),
        Path::new(STORE)
    );
}

#[test]
fn only_a_store_path_is_linked() {
    assert!(check_store_path(STORE).is_ok());
    assert!(check_store_path("/tmp/x").is_err());
    assert!(check_store_path("/nix/store/short-x").is_err());
    assert!(check_store_path(&format!("{STORE}\n")).is_err());
    assert!(check_store_path(&format!("{STORE}/bin")).is_err());
    assert!(check_store_path("/nix/store/abcdfghijklmnpqrsvwxyz0123456789-").is_err());
    assert!(check_store_path(&format!("{STORE} x")).is_err());
}

#[tokio::test]
async fn a_nix_that_prints_no_store_path_links_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, "echo /tmp/x");
    let reply = build_env(&ctx, "demo", None).await;

    assert!(
        matches!(&reply, Reply::Error { error: ErrorCode::Failed, message } if message.contains("store path")),
        "{reply:?}"
    );
    assert!(!ctx.envs_dir.join("demo").exists());
    assert!(std::fs::symlink_metadata(ctx.envs_dir.join("demo")).is_err());
}

#[tokio::test]
async fn the_env_link_points_at_the_built_path() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &prints(STORE));

    build_env(&ctx, "demo", None).await;

    assert_eq!(
        std::fs::read_link(ctx.envs_dir.join("demo")).unwrap(),
        Path::new(STORE)
    );

    // A second build moves the link.
    support::script(
        &dir.path().join("nix"),
        &format!("#!/bin/sh\n{}\n", prints(OTHER)),
    );
    build_env(&ctx, "demo", None).await;

    assert_eq!(
        std::fs::read_link(ctx.envs_dir.join("demo")).unwrap(),
        Path::new(OTHER)
    );
}

#[tokio::test]
async fn a_failed_build_is_failed_and_its_message_fits_a_reply() {
    let dir = tempfile::tempdir().unwrap();
    let noise = "yes \"error: a \\\"long\\\" line\" | head -n 5000 >&2\nexit 1";
    let ctx = demo(&dir, noise);
    let reply = build_env(&ctx, "demo", None).await;
    let Reply::Error { error, message } = &reply else {
        panic!("{reply:?}");
    };

    assert_eq!(*error, ErrorCode::Failed);
    assert!(message.starts_with("nix build failed"), "{message}");
    assert!(reply.to_line().len() < 4096, "{}", reply.to_line().len());
}

#[tokio::test]
async fn a_project_without_a_package_set_is_a_bad_request() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "exit 0");

    std::fs::create_dir_all(ctx.projects_root.join("demo")).unwrap();

    let reply = build_env(&ctx, "demo", None).await;

    assert_eq!(reply, Reply::bad_request("demo has no .dune/packages.nix"));
    assert!(calls(&dir).is_empty(), "nothing ran");

    for (project, session) in [("../x", None), ("demo", Some("../x")), ("nope", None)] {
        let reply = build_env(&ctx, project, session).await;

        assert!(
            matches!(
                reply,
                Reply::Error {
                    error: ErrorCode::BadRequest,
                    ..
                }
            ),
            "{project} {session:?}: {reply:?}"
        );
    }
}

#[tokio::test]
async fn the_build_env_request_answers_the_env() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &prints(STORE));
    let socket = serve_in(&dir, ctx);
    let request = Request::BuildEnv {
        project: "demo".to_owned(),
        session: None,
    };

    assert_eq!(
        request.to_line(),
        r#"{"op":"build_env","project":"demo","session":null,"v":1}"#
    );

    let reply = dune_launcher::client::send(&socket, &request)
        .await
        .unwrap();

    assert_eq!(reply.to_line(), format!(r#"{{"env":"{STORE}","ok":true}}"#));
    assert_eq!(Reply::decode(&reply.to_line()).unwrap(), reply);
}

#[test]
fn a_link_name_cannot_leave_the_envs_folder() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "exit 0");

    for name in ["", ".hidden", "../x", "a/b"] {
        assert!(
            link_env(&ctx.envs_dir, name, Path::new(STORE)).is_err(),
            "{name:?}"
        );
    }
}
