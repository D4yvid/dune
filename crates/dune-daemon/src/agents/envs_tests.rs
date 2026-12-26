//! Unit tests of the package set code.

use std::path::Path;

use super::direct::DirectSpawner;
use super::env_locks::EnvLocks;
use super::env_refresh::{Packages, Refresh, packages_state, refresh};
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
    let (present, missing) = (Packages::Present, Packages::Missing);

    assert_eq!(refresh(Some("main"), "main", &present), Refresh::Build);
    assert_eq!(refresh(Some("main"), "main", &missing), Refresh::Remove);
    assert!(matches!(
        refresh(Some("main"), "other", &present),
        Refresh::Skip(_)
    ));
    assert!(matches!(
        refresh(Some("main"), "other", &missing),
        Refresh::Skip(_)
    ));
    assert!(matches!(refresh(None, "main", &present), Refresh::Skip(_)));
}

#[test]
fn only_a_missing_file_removes_the_link() {
    use std::io::{Error, ErrorKind};

    let denied = packages_state(Err(Error::from(ErrorKind::PermissionDenied)));
    let gone = packages_state(Err(Error::from(ErrorKind::NotFound)));

    assert!(matches!(gone, Packages::Missing));
    assert!(matches!(denied, Packages::Unknown(_)));
    assert!(matches!(packages_state(Ok(true)), Packages::Present));
    assert!(matches!(packages_state(Ok(false)), Packages::Unknown(_)));
    assert!(matches!(
        refresh(Some("main"), "main", &denied),
        Refresh::Skip(reason) if reason.contains("cannot look at")
    ));
}

#[test]
fn a_directory_that_cannot_be_read_is_not_a_missing_package_set() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let hidden = dir.path().join(".dune");

    std::fs::create_dir(&hidden).unwrap();
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o000)).unwrap();

    let found = std::fs::symlink_metadata(hidden.join("packages.nix")).map(|meta| meta.is_file());
    let state = packages_state(found);

    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o755)).unwrap();

    // As root the folder stays readable and the file is simply missing.
    if rustix::process::geteuid().is_root() {
        assert!(matches!(state, Packages::Missing));
    } else {
        assert!(matches!(state, Packages::Unknown(_)), "{state:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_remove_waits_for_the_build_of_its_project() {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let locks = Arc::new(EnvLocks::default());
    let events = Arc::new(Mutex::new(Vec::new()));

    let build = {
        let (locks, events) = (Arc::clone(&locks), Arc::clone(&events));

        tokio::spawn(async move {
            let _turn = locks.lock("alpha").await;

            tokio::time::sleep(Duration::from_secs(60)).await;
            events.lock().unwrap().push("build");
        })
    };

    // The build has the turn before the remove asks for it.
    tokio::task::yield_now().await;

    let remove = {
        let (locks, events) = (Arc::clone(&locks), Arc::clone(&events));

        tokio::spawn(async move {
            let _turn = locks.lock("alpha").await;

            events.lock().unwrap().push("remove");
        })
    };
    let other = locks.lock("beta").await;

    drop(other);
    build.await.unwrap();
    remove.await.unwrap();

    assert_eq!(*events.lock().unwrap(), ["build", "remove"]);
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
