//! The spawner the `serve` flags select.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::launcher;
use crate::agents::{DirectSpawner, LauncherSpawner, Spawner};

/// The spawner the flags select: the launcher, direct (unsandboxed) or none.
pub(super) fn select(
    launcher: Option<PathBuf>,
    unsandboxed: bool,
    projects_root: Option<PathBuf>,
    data_dir: &Path,
    dune_bin: &Path,
    nixpkgs: &str,
) -> anyhow::Result<Option<Arc<dyn Spawner>>> {
    if projects_root
        .as_deref()
        .is_some_and(|root| root.as_os_str().is_empty())
    {
        anyhow::bail!("--projects-root must not be empty");
    }

    if launcher.is_some() && unsandboxed {
        anyhow::bail!("--launcher and --unsandboxed-agents exclude each other: pick one");
    }

    if let Some(socket) = launcher {
        tracing::info!(socket = %socket.display(), "agents run through the launcher");

        let root = projects_root.unwrap_or_else(|| launcher::DEFAULT_PROJECTS_ROOT.into());

        return Ok(Some(Arc::new(LauncherSpawner::new(socket, root))));
    }

    if !unsandboxed {
        return Ok(None);
    }

    let root = projects_root.unwrap_or_else(|| data_dir.join("projects"));
    let state = data_dir.join("agents");

    let direct = DirectSpawner::new(root, state, dune_bin.to_owned()).with_nixpkgs(nixpkgs);

    Ok(Some(Arc::new(direct)))
}

#[cfg(test)]
mod tests {
    use dune_launcher::engines::DEFAULT_NIXPKGS;

    use super::*;

    #[test]
    fn the_launcher_mode_projects_root_defaults_to_the_launchers() {
        let spawner = select(
            Some("/run/l.sock".into()),
            false,
            None,
            Path::new("/d"),
            Path::new("dune"),
            DEFAULT_NIXPKGS,
        )
        .unwrap()
        .unwrap();

        assert_eq!(spawner.projects_root(), Some(Path::new("/work")));
    }

    #[test]
    fn an_empty_projects_root_is_refused() {
        for (launcher, unsandboxed) in [(Some(PathBuf::from("/run/l.sock")), false), (None, true)] {
            let refused = select(
                launcher,
                unsandboxed,
                Some(PathBuf::new()),
                Path::new("/d"),
                Path::new("dune"),
                DEFAULT_NIXPKGS,
            );
            let message = refused
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();

            assert!(message.contains("must not be empty"), "{message}");
        }
    }
}
