//! The owner password given through the environment (`DUNE_SERVER_PASSWORD`
//! or `DUNE_SERVER_PASSWORD_FILE`), applied when `dune serve` starts.

use std::path::PathBuf;

use anyhow::Context;
use dune_store::{Store, owner};

use crate::auth;
use crate::hub::now_ms;

/// The password from `DUNE_SERVER_PASSWORD` / `DUNE_SERVER_PASSWORD_FILE`;
/// the file wins when both are set.
pub fn from_env() -> anyhow::Result<Option<String>> {
    let plain = match std::env::var_os("DUNE_SERVER_PASSWORD") {
        Some(value) => Some(
            value
                .into_string()
                .map_err(|_| anyhow::anyhow!("DUNE_SERVER_PASSWORD is not valid Unicode"))?,
        ),
        None => None,
    };

    resolve(
        plain,
        std::env::var_os("DUNE_SERVER_PASSWORD_FILE").map(PathBuf::from),
    )
}

fn resolve(plain: Option<String>, file: Option<PathBuf>) -> anyhow::Result<Option<String>> {
    let (password, source) = match (file, plain) {
        (Some(path), _) => {
            let text = std::fs::read_to_string(&path).with_context(|| {
                format!("cannot read DUNE_SERVER_PASSWORD_FILE {}", path.display())
            })?;

            (
                text.trim_end_matches(['\r', '\n']).to_owned(),
                "DUNE_SERVER_PASSWORD_FILE",
            )
        }
        (None, Some(plain)) => (plain, "DUNE_SERVER_PASSWORD"),
        (None, None) => return Ok(None),
    };

    if password.is_empty() {
        anyhow::bail!("{source} is set but empty");
    }

    Ok(Some(password))
}

/// Stores `password` as the owner password unless the stored hash already
/// verifies against it. Never logs the value. The read runs on the store's
/// writer thread and Argon2 on the blocking pool, off the async workers.
pub async fn apply(store: &Store, password: &str) -> anyhow::Result<()> {
    let current = store.write(|tx| owner::password_hash(tx)).await?;
    let password = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || -> anyhow::Result<Option<String>> {
        if current.is_some_and(|hash| auth::verify_password(&password, &hash)) {
            return Ok(None);
        }

        Ok(Some(auth::hash_password(&password)?))
    })
    .await??;

    let Some(hash) = hash else {
        return Ok(());
    };

    store
        .write(move |tx| owner::set_password_hash(tx, &hash, now_ms()))
        .await?;
    tracing::info!("owner password set from environment");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_gives_none() {
        assert_eq!(resolve(None, None).unwrap(), None);
    }

    #[test]
    fn plain_value_is_used_as_is() {
        assert_eq!(
            resolve(Some("pw".into()), None).unwrap().as_deref(),
            Some("pw")
        );
    }

    #[test]
    fn file_wins_and_trailing_newline_is_trimmed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret");

        std::fs::write(&path, "from file\n").unwrap();

        let resolved = resolve(Some("plain".into()), Some(path)).unwrap();

        assert_eq!(resolved.as_deref(), Some("from file"));
    }

    #[test]
    fn empty_values_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret");

        std::fs::write(&path, "\n").unwrap();

        assert!(resolve(Some(String::new()), None).is_err());
        assert!(resolve(None, Some(path)).is_err());
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(resolve(None, Some("/nonexistent/dune-secret".into())).is_err());
    }
}
