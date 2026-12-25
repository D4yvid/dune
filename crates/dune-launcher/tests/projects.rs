//! Creating, cloning and importing projects, with stand-ins for `setpriv` and `bwrap` (the real
//! ones need root).
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use dune_launcher::projects;
use dune_launcher::projects::{agent_command, agent_env};
use dune_launcher::protocol::{ErrorCode, Reply};
use dune_launcher::sandbox::{SandboxSpec, WorkDir};
use dune_launcher::sandboxed::run_sandboxed;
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
async fn project_commands_use_absolute_tools_and_the_system_path() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(&dir);
    let argv = agent_command(&ctx, &[ctx.git.clone().into(), "init".into()]);

    assert_eq!(PathBuf::from(&argv[6]), ctx.sh);
    assert!(ctx.sh.is_absolute() && ctx.git.is_absolute());
    assert_eq!(PathBuf::from(&argv[10]), ctx.git);

    let env = agent_env(&ctx);
    let path = env.iter().find(|(key, _)| key == "PATH").unwrap();

    assert_eq!(path.1, "/nix/var/nix/profiles/default/bin");
    assert!(
        env.iter()
            .all(|(_, value)| !value.to_string_lossy().contains("per-user"))
    );

    // The create runs the resolved git, not one found on a PATH.
    let log = dir.path().join("git.log");
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("git"), &body);

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));
    assert!(std::fs::read_to_string(&log).unwrap().starts_with("init"));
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

#[tokio::test]
async fn a_non_zero_exit_is_an_output_not_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let spec = SandboxSpec {
        agent_user: ctx.agent.name.clone(),
        agent_home: ctx.agent_home.clone(),
        dune_bin: ctx.dune_bin.clone(),
        work: WorkDir::Repo {
            source: ctx.projects_root.clone(),
            name: "demo".to_owned(),
            worktrees: None,
        },
        account: None,
    };

    let argv = ["sh", "-c", "echo x >&2; exit 3"].map(OsString::from);
    let output = run_sandboxed(&ctx, &spec, &argv, Duration::from_secs(30))
        .await
        .unwrap();

    assert_eq!(output.status, 3);
    assert_eq!(output.stderr_tail, "x\n");
    assert_eq!(output.stdout, "");
}
