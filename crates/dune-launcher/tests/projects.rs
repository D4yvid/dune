//! Creating, cloning and importing projects, with a stand-in for `setpriv` (the real one needs
//! root) that only drops its own arguments.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use dune_launcher::protocol::{ErrorCode, Reply};
use dune_launcher::{Context, Holders, Identity, projects};

fn context(dir: &tempfile::TempDir) -> Context {
    let setpriv = dir.path().join("setpriv");
    let me = Identity {
        name: "me".to_owned(),
        uid: rustix::process::geteuid().as_raw(),
        gid: rustix::process::getegid().as_raw(),
    };

    // The agent's Nix PATH does not exist here: run with the test's own.
    let body = format!(
        "#!/bin/sh\nshift 5\nPATH='{}' exec \"$@\"\n",
        std::env::var("PATH").unwrap()
    );

    std::fs::write(&setpriv, body).unwrap();
    std::fs::set_permissions(&setpriv, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir(dir.path().join("work")).unwrap();

    Context {
        projects_root: dir.path().join("work"),
        agent_home: dir.path().to_path_buf(),
        dune_bin: PathBuf::from("/nonexistent/dune"),
        agent: me.clone(),
        serve: me,
        setpriv,
        bwrap: PathBuf::from("/nonexistent/bwrap"),
        holders: Holders::default(),
    }
}

fn code(reply: &Reply) -> Option<ErrorCode> {
    match reply {
        Reply::Error { error, .. } => Some(*error),
        _ => None,
    }
}

#[tokio::test]
async fn a_created_project_is_an_empty_git_repo() {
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
    assert!(target.join(".git").is_dir());
}

#[tokio::test]
async fn a_created_project_is_readable_by_others() {
    // The launcher runs with umask 077 (nextest gives each test its own process).
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));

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
