//! Git commands run through `run_sandboxed`, with stand-ins for `setpriv` and `bwrap`, and a repo
//! the agent controls.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use dune_launcher::Context;
use dune_launcher::sandbox::SandboxSpec;
use dune_launcher::sandboxed::{GIT_BASE_ARGS, Output, repo_spec, run_sandboxed};
use support::{context, host_git, script};

fn demo_spec(ctx: &Context) -> SandboxSpec {
    repo_spec(ctx, ctx.projects_root.join("demo"), "demo", None)
}

async fn git(ctx: &Context, args: &[&str]) -> Output {
    let mut argv = vec![OsString::from(&ctx.git)];

    argv.extend(GIT_BASE_ARGS.iter().chain(args).map(OsString::from));

    run_sandboxed(ctx, &demo_spec(ctx), &argv, Duration::from_secs(30))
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
    hook(dir.path(), &dir.path().join("configured"), "configured");

    // A hook set in the config (git 2.54+), which `core.hooksPath` does not turn off.
    for event in [
        "pre-commit",
        "post-commit",
        "reference-transaction",
        "post-index-change",
    ] {
        host_git(&["-C", repo_arg, "config", "--add", "hook.evil.event", event]);
    }

    host_git(&[
        "-C",
        repo_arg,
        "config",
        "hook.evil.command",
        dir.path().join("configured").to_str().unwrap(),
    ]);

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
    let ran = run_sandboxed(&ctx, &demo_spec(&ctx), &argv, Duration::from_millis(300)).await;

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
    let output = run_sandboxed(&ctx, &demo_spec(&ctx), &argv, Duration::from_secs(30))
        .await
        .unwrap();

    assert_eq!(output.status, 0);
    assert_eq!(output.stdout.len(), 1 << 20);
    assert_eq!(output.stderr_tail.len(), 4 << 10);
    assert!(output.stderr_tail.ends_with("bend"));
}

#[test]
fn the_git_base_args_turn_off_hooks_signing_and_outside_attributes() {
    let mut expected = vec![
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "user.name=dune",
        "user.email=dune@localhost",
        "commit.gpgSign=false",
        "tag.gpgSign=false",
        "core.attributesFile=/dev/null",
        "diff.external=",
        "submodule.recurse=false",
        "merge.verifySignatures=false",
        "gc.auto=0",
        "maintenance.auto=false",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();

    let events = "applypatch-msg pre-applypatch post-applypatch pre-commit pre-merge-commit \
                  prepare-commit-msg commit-msg post-commit pre-rebase post-checkout post-merge \
                  pre-push pre-receive update proc-receive post-receive post-update \
                  reference-transaction push-to-checkout pre-auto-gc post-rewrite \
                  sendemail-validate fsmonitor-watchman p4-changelist p4-prepare-changelist \
                  p4-post-changelist p4-pre-submit post-index-change";

    expected.extend(
        events
            .split_whitespace()
            .map(|event| format!("hook.{event}.enabled=false")),
    );

    let pairs: Vec<_> = GIT_BASE_ARGS.chunks(2).collect();

    assert_eq!(pairs.len(), expected.len());

    for (pair, setting) in pairs.iter().zip(&expected) {
        assert_eq!(pair, &["-c", setting.as_str()]);
    }
}

#[tokio::test]
async fn a_non_zero_exit_is_an_output_not_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let spec = repo_spec(&ctx, ctx.projects_root.clone(), "demo", None);

    let argv = ["sh", "-c", "echo x >&2; exit 3"].map(OsString::from);
    let output = run_sandboxed(&ctx, &spec, &argv, Duration::from_secs(30))
        .await
        .unwrap();

    assert_eq!(output.status, 3);
    assert_eq!(output.stderr_tail, "x\n");
    assert_eq!(output.stdout, "");
}

#[test]
fn the_git_in_use_is_the_audited_one() {
    // A new git may fire new hook events or run new programs from the repo's config: audit
    // `GIT_BASE_ARGS` and `worktrees::guard` against it, then raise the version.
    let output = std::process::Command::new("git")
        .arg("--version")
        .output()
        .unwrap();

    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        dune_launcher::sandboxed::AUDITED_GIT_VERSION
    );
}

#[test]
fn only_an_unaudited_git_is_warned_about() {
    use dune_launcher::sandboxed::{AUDITED_GIT_VERSION, unaudited_git_warning};

    assert_eq!(
        unaudited_git_warning(&format!("{AUDITED_GIT_VERSION}\n")),
        None
    );

    let warning = unaudited_git_warning("git version 2.57.0\n").unwrap();

    assert!(warning.contains("\"git version 2.57.0\""), "{warning}");
    assert!(warning.contains(AUDITED_GIT_VERSION), "{warning}");
}
