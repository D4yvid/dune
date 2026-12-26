//! The launcher spawner's package set calls.

use std::path::PathBuf;
use std::time::Duration;

use dune_launcher::protocol::{Reply, Request};

use super::SpawnError;
use super::launcher::{LauncherSpawner, unexpected};

/// A package set build: one nix command of 30 minutes, and a margin.
const ENV_LIMIT: Duration = Duration::from_secs(31 * 60);
/// Removing a link is quick.
const REMOVE_LIMIT: Duration = Duration::from_secs(60);

impl LauncherSpawner {
    pub(super) async fn env_built(
        &self,
        project: &str,
        session: Option<&str>,
    ) -> Result<PathBuf, SpawnError> {
        let request = Request::BuildEnv {
            project: project.to_owned(),
            session: session.map(str::to_owned),
        };

        match self.ask(request, ENV_LIMIT).await? {
            Reply::Env { path } => Ok(path),
            other => Err(unexpected(&other)),
        }
    }

    pub(super) async fn env_removed(&self, project: &str) -> Result<(), SpawnError> {
        let request = Request::RemoveEnv {
            project: project.to_owned(),
        };

        match self.ask(request, REMOVE_LIMIT).await? {
            Reply::Done => Ok(()),
            other => Err(unexpected(&other)),
        }
    }
}
