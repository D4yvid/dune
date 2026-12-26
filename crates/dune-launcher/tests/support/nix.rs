//! Stand-ins for the engine tests: a fake `nix` that logs its arguments, and a served launcher.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;

use dune_launcher::Context;
use dune_launcher::protocol::{EngineAction, Request};
use dune_launcher::server::serve;
use tokio::net::UnixListener;

use super::{context, script};

pub fn engine(engine: &str, action: EngineAction) -> Request {
    Request::Engine {
        engine: engine.to_owned(),
        action,
    }
}

/// A context whose `nix` is a script that logs its arguments to `<dir>/nix.log`, then runs
/// `body` (`$2` is the verb of `nix profile <verb>`).
pub fn with_nix(dir: &tempfile::TempDir, body: &str) -> Context {
    let mut ctx = context(dir);
    let log = dir.path().join("nix.log");
    let text = format!("#!/bin/sh\necho \"$@\" >> '{}'\n{body}\n", log.display());

    ctx.nix = script(&dir.path().join("nix"), &text);

    ctx
}

/// The nix calls so far, one line each.
pub fn calls(dir: &tempfile::TempDir) -> Vec<String> {
    std::fs::read_to_string(dir.path().join("nix.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

pub fn profile_of(dir: &tempfile::TempDir) -> String {
    dir.path()
        .join("profiles/per-user/me/profile")
        .display()
        .to_string()
}

/// Serves the launcher on a socket in `dir`.
pub fn serve_in(dir: &tempfile::TempDir, ctx: Context) -> PathBuf {
    let socket = dir.path().join("launcher.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    tokio::spawn(serve(listener, Arc::new(ctx)));

    socket
}

/// The agent's profile at generation 5, with `element` listed in its manifest.
pub fn installed_engine(dir: &tempfile::TempDir, element: &str) {
    let folder = dir.path().join("profiles/per-user/me");
    let manifest = format!(
        r#"{{"version":3,"elements":{{"{element}":{{"storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-{element}-1.0"]}}}}}}"#
    );

    std::fs::create_dir_all(folder.join("profile-5-link")).unwrap();
    std::fs::write(folder.join("profile-5-link/manifest.json"), manifest).unwrap();
    std::os::unix::fs::symlink("profile-5-link", folder.join("profile")).unwrap();
}

/// Shell that points the profile at generation `n`, as `nix profile remove` does.
pub fn relink(dir: &tempfile::TempDir, n: u32) -> String {
    format!("ln -sfn profile-{n}-link '{}'", profile_of(dir))
}
