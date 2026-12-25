//! Git commands run through `run_sandboxed`, with stand-ins for `setpriv` and `bwrap`, and a repo
//! the agent controls.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use dune_launcher::Context;
use dune_launcher::sandbox::{SandboxSpec, WorkDir};
use dune_launcher::sandboxed::{GIT_BASE_ARGS, Output, run_sandboxed};
use support::{context, host_git, script};

fn repo_spec(ctx: &Context) -> SandboxSpec {
    SandboxSpec {
        agent_user: ctx.agent.name.clone(),
        agent_home: ctx.agent_home.clone(),
        dune_bin: ctx.dune_bin.clone(),
        work: WorkDir::Repo {
            source: ctx.projects_root.join("demo"),
            name: "demo".to_owned(),
            worktrees: None,
        },
        account: None,
    }
}

async fn git(ctx: &Context, args: &[&str]) -> Output {
    let mut argv = vec![OsString::from(&ctx.git)];

    argv.extend(GIT_BASE_ARGS.iter().chain(args).map(OsString::from));

    run_sandboxed(ctx, &repo_spec(ctx), &argv, Duration::from_secs(30))
        .await
        .unwrap()
}

/// A hook that leaves `<dir>/<name>.ran` behind when it runs.
fn hook(dir: &Path, path: &Path, name: &str) {
    let marker = dir.join(format!("{name}.ran"));

    script(path, &format!("#!/bin/sh\ntouch '{}'\n", marker.display()));
}

#[tokio::test]
async fn git_runs_with_hooks_off() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let repo = ctx.projects_root.join("demo");
    let repo_arg = repo.to_str().unwrap();
    let evil = dir.path().join("evil-hooks");

    host_git(&["init", "--quiet", repo_arg]);
    std::fs::create_dir(&evil).unwrap();

    // The agent wrote all of these into the repo it controls.
    for name in ["pre-commit", "post-commit"] {
        hook(dir.path(), &repo.join(".git/hooks").join(name), name);
        hook(dir.path(), &evil.join(name), &format!("evil-{name}"));
    }

    hook(dir.path(), &dir.path().join("fsmonitor"), "fsmonitor");

    let fsmonitor = dir.path().join("fsmonitor");

    host_git(&[
        "-C",
        repo_arg,
        "config",
        "core.hooksPath",
        evil.to_str().unwrap(),
    ]);
    host_git(&[
        "-C",
        repo_arg,
        "config",
        "core.fsmonitor",
        fsmonitor.to_str().unwrap(),
    ]);

    let commit = git(&ctx, &["commit", "--quiet", "--allow-empty", "-m", "x"]).await;

    assert_eq!(commit.status, 0, "{}", commit.stderr_tail);
    assert_eq!(git(&ctx, &["status", "--porcelain"]).await.status, 0);

    let author = git(&ctx, &["log", "-1", "--format=%an <%ae>"]).await;

    assert_eq!(author.stdout, "dune <dune@localhost>\n");

    let ran: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".ran"))
        .collect();

    assert!(ran.is_empty(), "hooks ran: {ran:?}");
}

#[tokio::test]
async fn a_command_past_its_limit_is_killed_with_its_group() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    std::fs::create_dir(ctx.projects_root.join("demo")).unwrap();

    let marker = dir.path().join("late");
    let body = format!("sleep 600 & wait; touch '{}'", marker.display());
    let argv = ["sh", "-c", &body].map(OsString::from);
    let ran = run_sandboxed(&ctx, &repo_spec(&ctx), &argv, Duration::from_millis(300)).await;

    let Err(failure) = ran else {
        panic!("{ran:?}");
    };

    assert_eq!(
        failure.kind,
        dune_launcher::sandboxed::FailureKind::TimedOut
    );
    assert!(!marker.exists());
}

#[tokio::test]
async fn stdout_is_capped_and_stderr_keeps_its_last_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    std::fs::create_dir(ctx.projects_root.join("demo")).unwrap();

    // 2 MiB of stdout, then 100 KiB of stderr ending in "end".
    let body = "head -c 2097152 /dev/zero | tr '\\0' a; head -c 102400 /dev/zero | tr '\\0' b >&2; \
                printf end >&2";
    let argv = ["sh", "-c", body].map(OsString::from);
    let output = run_sandboxed(&ctx, &repo_spec(&ctx), &argv, Duration::from_secs(30))
        .await
        .unwrap();

    assert_eq!(output.status, 0);
    assert_eq!(output.stdout.len(), 1 << 20);
    assert_eq!(output.stderr_tail.len(), 4 << 10);
    assert!(output.stderr_tail.ends_with("bend"));
}
