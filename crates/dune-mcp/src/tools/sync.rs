//! `work_sync`: merge the base branch into the worktree.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

/// Git flags every dune git command carries: no hooks, no fsmonitor, a fixed identity
/// (the sandbox has none).
const GIT_BASE_ARGS: [&str; 8] = [
    "-c",
    "user.name=dune",
    "-c",
    "user.email=dune@localhost",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
];

pub fn schema() -> Value {
    json!({"type": "object", "properties": {}})
}

pub fn run(root: &Path, base: Option<&str>) -> Result<String, String> {
    let Some(base) = base else {
        return Err("this session has no worktree".to_owned());
    };

    if base.starts_with('-') {
        return Err(format!("{base} is not a branch name"));
    }
    let merge = git(root, &["merge", "--no-edit", base])?;

    if merge.success {
        return Ok(if merge.stdout.contains("Already up to date") {
            "already up to date".to_owned()
        } else {
            format!("merged {base} into the worktree")
        });
    }
    let conflicts = git(root, &["diff", "--name-only", "--diff-filter=U"])?;
    let files: Vec<&str> = conflicts.stdout.lines().filter(|l| !l.is_empty()).collect();

    if files.is_empty() {
        return Err(format!("git merge failed: {}", merge.stderr.trim()));
    }

    Err(format!(
        "conflicts in: {}; resolve them in your worktree, then commit",
        files.join(", ")
    ))
}

struct Output {
    success: bool,
    stdout: String,
    stderr: String,
}

fn git(root: &Path, args: &[&str]) -> Result<Output, String> {
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(GIT_BASE_ARGS)
        .args(args)
        .output()
        .map_err(|err| format!("cannot run git: {err}"))?;

    Ok(Output {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}
