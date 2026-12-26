//! What the package set build refuses: several outputs, a work path Nix would misread, and the
//! removal of a project's link.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::{Path, PathBuf};

use dune_launcher::envs::{build_env, built_path, check_work_path};
use dune_launcher::protocol::{ErrorCode, Reply, Request};
use support::envs::{OTHER, STORE, demo, prints};
use support::nix::serve_in;

#[test]
fn only_one_store_path_is_the_build() {
    let noisy = format!("warning: noise\n{STORE}\n");

    assert_eq!(built_path(&noisy), Ok(STORE));
    assert_eq!(built_path(STORE), Ok(STORE));

    let many = built_path(&format!("{STORE}\n{OTHER}\n")).unwrap_err();

    assert!(
        many.contains("the package set must have one output; use pkgs.buildEnv"),
        "{many}"
    );
    assert!(
        built_path("/tmp/x\n")
            .unwrap_err()
            .contains("no store path")
    );
    assert!(built_path("").unwrap_err().contains("no store path"));
    assert!(
        built_path(&format!("{STORE}\nwarning: late noise\n"))
            .unwrap_err()
            .contains("no store path")
    );
}

#[tokio::test]
async fn a_build_with_several_outputs_links_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &format!("echo {STORE}\necho {OTHER}"));
    let reply = build_env(&ctx, "demo", None).await;

    assert!(
        matches!(&reply, Reply::Error { error: ErrorCode::Failed, message } if message.contains("pkgs.buildEnv")),
        "{reply:?}"
    );
    assert!(std::fs::symlink_metadata(ctx.envs_dir.join("demo")).is_err());
}

#[test]
fn a_work_path_must_stay_inside_the_nix_path_literal_characters() {
    assert!(check_work_path(Path::new("/work/demo")).is_ok());
    assert!(check_work_path(Path::new("/tmp/.tmpA1b2/a_b-c+d.e/demo")).is_ok());

    for bad in [
        "/tmp/a b/demo",
        "/tmp/a;b",
        "/tmp/a$b",
        "/tmp/a\"b",
        "/tmp/\u{e9}",
    ] {
        let error = check_work_path(Path::new(bad)).unwrap_err().0;

        assert!(error.contains("A-Za-z0-9._+/-"), "{bad}: {error}");
    }
}

#[test]
fn the_remove_env_request_line_is_pinned() {
    let request = Request::RemoveEnv {
        project: "demo".to_owned(),
    };

    assert_eq!(
        request.to_line(),
        r#"{"op":"remove_env","project":"demo","v":1}"#
    );
}

#[tokio::test]
async fn the_remove_env_request_removes_the_project_link() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir, &prints(STORE));

    build_env(&ctx, "demo", None).await;

    let socket = serve_in(&dir, ctx);
    let ctx = demo_links(&dir);
    let request = Request::RemoveEnv {
        project: "demo".to_owned(),
    };

    assert!(std::fs::symlink_metadata(ctx.join("demo")).is_ok());
    assert_eq!(
        dune_launcher::client::send(&socket, &request)
            .await
            .unwrap(),
        Reply::Done
    );
    assert!(std::fs::symlink_metadata(ctx.join("demo")).is_err());
    // Again: nothing to remove is fine; a bad name is refused.
    assert_eq!(
        dune_launcher::client::send(&socket, &request)
            .await
            .unwrap(),
        Reply::Done
    );

    let bad = Request::RemoveEnv {
        project: "../x".to_owned(),
    };
    let reply = dune_launcher::client::send(&socket, &bad).await.unwrap();

    assert!(matches!(
        reply,
        Reply::Error {
            error: ErrorCode::BadRequest,
            ..
        }
    ));
}

fn demo_links(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("envs")
}
