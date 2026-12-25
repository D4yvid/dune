//! The direct spawner's folders: made private, removed, and path checks run off the async
//! workers.

use std::path::{Path, PathBuf};

use super::SpawnError;

/// Runs a policy check (it resolves symlinks on disk) off the async workers.
pub async fn blocking(
    check: impl FnOnce() -> Result<PathBuf, dune_launcher::policy::PolicyError> + Send + 'static,
) -> Result<PathBuf, SpawnError> {
    match tokio::task::spawn_blocking(check).await {
        Ok(checked) => checked.map_err(|error| SpawnError::BadRequest(error.0)),
        Err(error) => Err(SpawnError::Internal(format!("path check failed: {error}"))),
    }
}

/// Removes `path` and everything in it; a missing one is no error.
pub async fn remove_dir(path: &Path) -> Result<(), SpawnError> {
    match tokio::fs::remove_dir_all(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(SpawnError::Internal(format!(
            "cannot remove {}: {error}",
            path.display()
        ))),
    }
}

pub async fn private_dir(path: &Path) -> Result<PathBuf, SpawnError> {
    tokio::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .await
        .map_err(|error| {
            SpawnError::Internal(format!("cannot make {}: {error}", path.display()))
        })?;

    Ok(path.to_owned())
}
