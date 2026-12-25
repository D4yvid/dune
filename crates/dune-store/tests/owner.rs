#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::{SCHEMA_VERSION, Store, StoreError, owner};
use rusqlite::Connection;

#[tokio::test]
async fn unlocked_set_works_while_the_store_is_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let store = Store::open(&path).unwrap();

    store
        .write(|tx| owner::set_password_hash(tx, "old", 1))
        .await
        .unwrap();
    owner::set_password_hash_unlocked(&path, "new", 2).unwrap();

    assert_eq!(
        owner::password_hash(&store.reader().unwrap()).unwrap(),
        Some("new".to_owned())
    );
}

#[test]
fn unlocked_set_on_a_missing_database_is_not_initialized() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let result = owner::set_password_hash_unlocked(&path, "h", 1);

    assert!(matches!(result, Err(StoreError::NotInitialized)));
    assert!(!path.exists());
}

#[test]
fn unlocked_set_on_a_newer_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(conn);

    let result = owner::set_password_hash_unlocked(&path, "h", 1);

    assert!(matches!(result, Err(StoreError::SchemaTooNew { .. })));
}
