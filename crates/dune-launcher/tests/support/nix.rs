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
