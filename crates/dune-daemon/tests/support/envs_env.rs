//! Helpers for the package set tests: a server whose direct spawner runs a fake `nix`.
#![allow(dead_code, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dune_proto::Command;

use super::mcp_env::test_services;
use super::sessions_env::{Env, connect, fake_profile, spawner};
use super::{Setup, start_in};

pub const STORE: &str = "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-dune-project-env";
const PACKAGES: &str =
    "{ pkgs }: pkgs.buildEnv { name = \"dune-project-env\"; paths = [ pkgs.hello ]; }\n";

/// A server whose direct spawner runs a `nix` that logs its arguments to `<state>/nix.log` and
/// prints `STORE`.
pub async fn env_with_nix() -> Env {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let nix = state.path().join("nix");
    let body = format!(
        "#!/bin/sh\necho \"$@\" >> '{}/nix.log'\necho 'building...' >&2\necho {STORE}\n",
        state.path().display()
    );

    std::fs::write(&nix, body).unwrap();
    std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();

    let setup = Setup {
        spawner: Some(Arc::new(spawner(root.path(), state.path()).with_nix(nix))),
        profiles: vec![fake_profile()],
        services: test_services(),
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    connect(server, root, state).await
}

pub fn calls(env: &Env) -> Vec<String> {
    std::fs::read_to_string(env.state.path().join("nix.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

pub fn link(env: &Env, name: &str) -> Option<PathBuf> {
    std::fs::read_link(env.state.path().join("envs").join(name)).ok()
}

pub fn write_packages(folder: &Path) {
    std::fs::create_dir_all(folder.join(".dune")).unwrap();
    std::fs::write(folder.join(".dune/packages.nix"), PACKAGES).unwrap();
}

pub fn build(project_id: &str) -> Command {
    Command::ProjectEnvBuild {
        project_id: project_id.to_owned(),
    }
}
