//! Unit tests of the package set code.

use std::path::Path;

use super::direct::DirectSpawner;
use super::envs::{Refresh, refresh};
use super::null_spawner::NullSpawner;
use super::{SpawnError, Spawner};

#[tokio::test]
async fn a_spawner_without_package_sets_is_not_available() {
    let spawner = NullSpawner::default();
    let error = Spawner::build_env(&spawner, "alpha", None)
        .await
        .unwrap_err();

    assert!(matches!(error, SpawnError::NotAvailable(_)), "{error:?}");
    assert!(matches!(
        Spawner::remove_env(&spawner, "alpha").await,
        Err(SpawnError::NotAvailable(_))
    ));
}

#[test]
fn only_the_checked_out_base_is_refreshed() {
    assert_eq!(refresh(Some("main"), "main", true), Refresh::Build);
    assert_eq!(refresh(Some("main"), "main", false), Refresh::Remove);
    assert!(matches!(
        refresh(Some("main"), "other", true),
        Refresh::Skip(_)
    ));
    assert!(matches!(
        refresh(Some("main"), "other", false),
        Refresh::Skip(_)
    ));
    assert!(matches!(refresh(None, "main", true), Refresh::Skip(_)));
}

/// A direct spawner over a project in a folder with a space in its name.
fn spawner_in(root: &Path, state: &Path, nix: &str) -> DirectSpawner {
    std::fs::create_dir_all(root.join("alpha/.dune")).unwrap();
    std::fs::write(root.join("alpha/.dune/packages.nix"), "x").unwrap();

    DirectSpawner::new(root.into(), state.into(), "dune".into()).with_nix(nix)
}

#[tokio::test]
async fn a_work_path_outside_the_nix_literal_characters_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("a b");
    let spawner = spawner_in(&root, base.path(), "/nonexistent/nix");
    let error = spawner.build("alpha", None).await.unwrap_err();

    assert!(
        matches!(&error, SpawnError::BadRequest(message) if message.contains("A-Za-z0-9._+/-")),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_build_with_several_outputs_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let base = tempfile::tempdir().unwrap();
    let nix = base.path().join("nix");
    let a = "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-a";
    let b = "/nix/store/0123456789abcdfghijklmnpqrsvwxyz-b";

    std::fs::write(&nix, format!("#!/bin/sh\necho {a}\necho {b}\n")).unwrap();
    std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();

    let spawner = spawner_in(
        &base.path().join("root"),
        base.path(),
        nix.to_str().unwrap(),
    );
    let error = spawner.build("alpha", None).await.unwrap_err();

    assert!(error.to_string().contains("use pkgs.buildEnv"), "{error}");
    assert!(!base.path().join("envs/alpha").exists());
}
