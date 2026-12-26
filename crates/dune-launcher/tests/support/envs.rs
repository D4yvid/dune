//! Helpers for the package set tests: a launcher whose `nix` prints a store path, a project with
//! a package set and a session's worktree.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::PathBuf;

use dune_launcher::Context;

use super::nix::with_nix;

pub const S1: &str = "s_0000000000000001";
pub const STORE: &str = "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-dune-project-env";
pub const OTHER: &str = "/nix/store/0123456789abcdfghijklmnpqrsvwxyz-other-env";

pub fn prints(path: &str) -> String {
    format!("echo 'evaluating...' >&2\necho warning: noise\necho {path}")
}

/// A context whose `nix` prints `path`, and the project `demo` with a package set.
pub fn demo(dir: &tempfile::TempDir, body: &str) -> Context {
    let ctx = with_nix(dir, body);
    let work = ctx.projects_root.join("demo");

    std::fs::create_dir_all(work.join(".dune")).unwrap();
    std::fs::write(work.join(".dune/packages.nix"), "{ pkgs }: pkgs.hello\n").unwrap();

    ctx
}

/// The worktree of `session` in `demo`, with its package set and the project's `.git`.
pub fn worktree(ctx: &Context, session: &str) -> PathBuf {
    let tree = ctx.projects_root.join(".dune-worktrees/demo").join(session);

    std::fs::create_dir_all(tree.join(".dune")).unwrap();
    std::fs::create_dir_all(ctx.projects_root.join("demo/.git")).unwrap();
    std::fs::write(tree.join(".dune/packages.nix"), "{ pkgs }: pkgs.hello\n").unwrap();

    tree
}
