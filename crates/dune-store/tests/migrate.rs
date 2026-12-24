#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::{SCHEMA_VERSION, Store, StoreError};
use rusqlite::Connection;

fn user_version(path: &std::path::Path) -> u32 {
    let conn = Connection::open(path).unwrap();

    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn fresh_database_reaches_schema_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    let store = Store::open(&path).unwrap();
    drop(store);

    assert_eq!(user_version(&path), SCHEMA_VERSION);
}

#[test]
fn reopen_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    drop(Store::open(&path).unwrap());
    drop(Store::open(&path).unwrap());

    assert_eq!(user_version(&path), SCHEMA_VERSION);
    assert!(!dir.path().join("dune.db.bak-v1").exists());
}

#[test]
fn newer_schema_refuses_to_open_and_leaves_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);

    let before = std::fs::read(&path).unwrap();
    let result = Store::open(&path);

    assert!(matches!(
        result,
        Err(StoreError::SchemaTooNew {
            found: 99,
            supported: 1
        })
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn second_open_on_same_path_is_locked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let _first = Store::open(&path).unwrap();

    assert!(matches!(Store::open(&path), Err(StoreError::Locked)));
}

#[test]
fn backup_taken_before_migrating_existing_db() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch("CREATE TABLE dummy (x INTEGER); INSERT INTO dummy VALUES (1);")
        .unwrap();
    drop(conn);

    drop(Store::open(&path).unwrap());

    assert!(dir.path().join("dune.db.bak-v0").exists());
}

#[test]
fn brand_new_database_gets_no_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    drop(Store::open(&path).unwrap());

    assert!(!dir.path().join("dune.db.bak-v0").exists());
}

#[tokio::test]
async fn new_database_files_are_private_to_the_owner() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let store = Store::open(&path).unwrap();

    // A write creates the WAL file.
    store
        .write(|tx| dune_store::owner::set_password_hash(tx, "hash", 1))
        .await
        .unwrap();

    for suffix in ["", "-wal", ".lock"] {
        let file = dir.path().join(format!("dune.db{suffix}"));
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();

        assert_eq!(mode & 0o077, 0, "{} has mode {mode:o}", file.display());
    }
    drop(store);
}
