//! A project the launcher made, its worktrees, and the host git to look at them.

use std::path::{Path, PathBuf};

use dune_launcher::Context;
use dune_launcher::projects;
use dune_launcher::protocol::Reply;
use dune_launcher::worktrees::{self, LauncherGit};

use super::{context, script};

pub const S1: &str = "s_0000000000000001";
pub const S2: &str = "s_0000000000000002";

/// The context, with the project `demo` made by the launcher: one first commit on `main`.
pub async fn demo(dir: &tempfile::TempDir) -> Context {
    let ctx = context(dir);
    let reply = projects::create(&ctx, "demo").await;

    assert!(matches!(reply, Reply::Project { .. }), "{reply:?}");

    ctx
}

/// The project folder of `demo`.
pub fn repo(ctx: &Context) -> PathBuf {
    ctx.projects_root.join("demo")
}

/// The worktree of `session` in `demo`, on the host.
pub fn worktree(ctx: &Context, session: &str) -> PathBuf {
    ctx.projects_root.join(".dune-worktrees/demo").join(session)
}

pub fn runner(ctx: &Context) -> LauncherGit<'_> {
    LauncherGit::new(ctx, "demo").unwrap()
}

/// Makes the worktree of `session` from `base`.
pub async fn new_worktree(ctx: &Context, session: &str, base: &str) {
    let run = runner(ctx);

    worktrees::create(&run, &run.paths(), session, base)
        .await
        .unwrap();
}

/// The host's git in `dir`; the test fails if it fails. Its stdout, trimmed.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@localhost", "-C"])
        .arg(dir)
        .args(args)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Writes `file` in the work tree `dir` and commits it.
pub fn commit(dir: &Path, file: &str, content: &str) -> String {
    let path = dir.join(file);

    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, content).unwrap();
    git(dir, &["add", "--", file]);
    git(dir, &["commit", "--quiet", "-m", file]);

    git(dir, &["rev-parse", "HEAD"])
}

/// Wraps `ctx.setpriv` so that each command it runs is logged, one line each.
pub fn log_setpriv(ctx: &mut Context, dir: &Path) -> PathBuf {
    let log = dir.join("setpriv.log");

    ctx.setpriv = logged(&dir.join("setpriv-logged"), &log, &ctx.setpriv);

    log
}

/// Wraps `ctx.git` so that each git command line is logged, one line each.
pub fn log_git(ctx: &mut Context, dir: &Path) -> PathBuf {
    let log = dir.join("git.log");

    ctx.git = logged(&dir.join("git-logged"), &log, &ctx.git);

    log
}

/// A script at `path` that logs its arguments to `log`, then runs `target` with them.
fn logged(path: &Path, log: &Path, target: &Path) -> PathBuf {
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        target.display()
    );

    script(path, &body)
}

/// The lines of a log a wrapper wrote; none when it never ran.
pub fn lines(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}
