//! The git command dune runs for a tool: the launcher's argv and environment guard.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use dune_launcher::sandboxed::GIT_BASE_ARGS;
use dune_launcher::worktrees::GIT_ENV;

/// The variables a child may inherit.
const LENT: [&str; 5] = ["PATH", "HOME", "USER", "LANG", "TERM"];

/// The allowlisted environment for git, copied from this process's.
pub fn lent_env() -> Vec<(OsString, OsString)> {
    LENT.iter()
        .filter_map(|name| std::env::var_os(name).map(|value| ((*name).into(), value)))
        .collect()
}

/// `program <GIT_BASE_ARGS> <args>` in `root`, with a cleared environment that holds only `lent`,
/// no prompt, [`GIT_ENV`] and the C locale (so that output can be read).
pub fn command(
    program: &OsStr,
    root: &Path,
    lent: &[(OsString, OsString)],
    args: &[&str],
) -> Command {
    let mut command = Command::new(program);

    command
        .current_dir(root)
        .args(GIT_BASE_ARGS)
        .args(args)
        .env_clear()
        .envs(lent.iter().map(|(key, value)| (key, value)))
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(GIT_ENV)
        .env("LC_ALL", "C");

    command
}
