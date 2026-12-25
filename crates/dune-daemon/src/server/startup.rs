//! What `dune serve` settles before it serves: leftover project reservations, the owner
//! password from the environment, and warnings about unsafe modes.

use dune_store::{Store, owner};

use crate::config::ServerConfig;
use crate::owner_env;

/// Deletes project names reserved by a run that died before making their folders.
pub(super) async fn release_reservations(store: &Store) -> anyhow::Result<()> {
    let swept = store
        .write(dune_store::projects::delete_pending_projects)
        .await?;

    if swept > 0 {
        tracing::warn!(swept, "released project names reserved by an earlier run");
    }

    Ok(())
}

/// Applies the environment password, if any, then reports whether an owner
/// exists. In this order an owner set from the environment counts, so the
/// no-owner hash is only prepared when there is still no owner.
pub(super) async fn settle_owner(store: &Store, password: Option<&str>) -> anyhow::Result<bool> {
    if let Some(password) = password {
        owner_env::apply(store, password).await?;
    }

    let hash = store.write(|tx| owner::password_hash(tx)).await?;

    Ok(hash.is_some())
}

pub(super) fn warn_about_modes(config: &ServerConfig) {
    if config.fixtures {
        tracing::warn!("--fixtures: serving fake data; nothing here is real");
    }

    if config.insecure_http {
        tracing::warn!(
            "--insecure-http: the device cookie is sent without `Secure`; \
             use this only on a trusted private network"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::config::database_path;

    fn empty_store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&database_path(dir.path())).unwrap();

        (dir, store)
    }

    #[tokio::test]
    async fn an_environment_password_counts_as_an_owner_at_start() {
        let (_dir, store) = empty_store();

        assert!(settle_owner(&store, Some("env password")).await.unwrap());
    }

    #[tokio::test]
    async fn without_a_password_an_empty_store_has_no_owner() {
        let (_dir, store) = empty_store();

        assert!(!settle_owner(&store, None).await.unwrap());
    }
}
