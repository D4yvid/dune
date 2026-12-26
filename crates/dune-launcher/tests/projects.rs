//! Creating, cloning and importing projects, with stand-ins for `setpriv` and `bwrap` (the real
//! ones need root).
#![allow(clippy::unwrap_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use dune_launcher::projects;
use dune_launcher::protocol::{ErrorCode, Reply};
use support::repo::git;
use support::{REMOTES, context, remote, script};

/// Sets the process umask and restores the previous one when dropped.
struct Umask(rustix::fs::Mode);

impl Umask {
    fn set(mode: u32) -> Self {
        Self(rustix::process::umask(rustix::fs::Mode::from_raw_mode(
            mode,
        )))
    }
}

impl Drop for Umask {
    fn drop(&mut self) {
        rustix::process::umask(self.0);
    }
}

fn code(reply: &Reply) -> Option<ErrorCode> {
    match reply {
        Reply::Error { error, .. } => Some(*error),
        _ => None,
    }
}

#[tokio::test]
async fn a_created_project_has_a_first_commit_on_main() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let reply = projects::create(&ctx, "demo").await;
    let target = dir.path().join("work/demo");

    assert_eq!(
        reply,
        Reply::Project {
            path: target.clone()
        }
    );
    assert_eq!(git(&target, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    assert_eq!(
        git(&target, &["log", "--format=%s <%ae>", "main"]),
        "chore: start the project <dune@localhost>"
    );
}

#[tokio::test]
async fn a_created_project_is_readable_by_others() {
    // The launcher runs with umask 077.
    let _umask = Umask::set(0o077);

    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let target = dir.path().join("work/demo");

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));

    for path in [
        target.clone(),
        target.join(".git"),
        target.join(".git/HEAD"),
    ] {
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();

        assert_eq!(mode & 0o044, 0o044, "{} is {mode:o}", path.display());
    }
}

#[tokio::test]
async fn an_existing_folder_or_symlink_is_a_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    std::fs::create_dir(dir.path().join("work/taken")).unwrap();
    std::os::unix::fs::symlink("/nonexistent", dir.path().join("work/dangling")).unwrap();

    for name in ["taken", "dangling"] {
        assert_eq!(
            code(&projects::create(&ctx, name).await),
            Some(ErrorCode::Conflict)
        );
        assert_eq!(
            code(&projects::clone(&ctx, name, "https://example.invalid/x").await),
            Some(ErrorCode::Conflict)
        );
    }
}

#[tokio::test]
async fn bad_names_and_urls_are_refused_before_anything_runs() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    for name in ["..", ".git", "a/b", "-rf"] {
        assert_eq!(
            code(&projects::create(&ctx, name).await),
            Some(ErrorCode::BadRequest)
        );
    }

    assert_eq!(
        code(&projects::clone(&ctx, "demo", "--upload-pack=touch x").await),
        Some(ErrorCode::BadRequest)
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("work")).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn a_failed_clone_is_failed_with_git_output() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let reply = projects::clone(&ctx, "demo", "https://127.0.0.1:1/nothing.git").await;

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("git clone failed"), "{message}");
    assert!(!dir.path().join("work/demo").exists());
}

#[tokio::test]
async fn a_clone_lands_in_the_project_folder() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    remote(dir.path());

    let reply = projects::clone(&ctx, "demo", &format!("{REMOTES}demo.git")).await;
    let target = dir.path().join("work/demo");

    assert_eq!(
        reply,
        Reply::Project {
            path: target.clone()
        }
    );
    assert_eq!(
        std::fs::read_to_string(target.join("README")).unwrap(),
        "hello\n"
    );
}

#[tokio::test]
async fn a_failed_clone_removes_the_folder_it_made() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    remote(dir.path());

    let reply = projects::clone(&ctx, "demo", &format!("{REMOTES}missing.git")).await;

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("missing.git"), "{message}");
    assert!(!dir.path().join("work/demo").exists());
}

#[tokio::test]
async fn a_timed_out_clone_removes_the_folder_it_made() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(&dir);

    // A clone that writes into its target, then hangs.
    let body = "#!/bin/sh\nfor last; do :; done\ntouch \"$last/partial\"\nexec sleep 600\n";

    ctx.git = script(&dir.path().join("git"), body);

    let reply = projects::clone_with_limit(
        &ctx,
        "demo",
        &format!("{REMOTES}demo.git"),
        Duration::from_millis(500),
    )
    .await;

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("timed out"), "{message}");
    assert!(!dir.path().join("work/demo").exists());
}
