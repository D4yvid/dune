#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::{Store, StoreError, devices, owner};

fn open_store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    (dir, store)
}

#[tokio::test]
async fn inserted_device_is_found_by_token_hash() {
    let (_dir, store) = open_store();

    store
        .write(|tx| devices::insert_device(tx, "d1", "laptop", "hash-1", 100))
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let row = devices::device_by_token_hash(&reader, "hash-1")
        .unwrap()
        .unwrap();

    assert_eq!(row.id, "d1");
    assert_eq!(row.name, "laptop");
    assert_eq!(row.created_at, 100);
    assert_eq!(row.last_seen, None);
}

#[tokio::test]
async fn revoked_device_disappears_from_lookup_and_list() {
    let (_dir, store) = open_store();

    store
        .write(|tx| devices::insert_device(tx, "d1", "laptop", "hash-1", 100))
        .await
        .unwrap();
    store
        .write(|tx| devices::revoke_device(tx, "d1", 200))
        .await
        .unwrap();

    let reader = store.reader().unwrap();

    assert!(
        devices::device_by_token_hash(&reader, "hash-1")
            .unwrap()
            .is_none()
    );
    assert!(devices::list_devices(&reader).unwrap().is_empty());
}

#[tokio::test]
async fn revoking_a_missing_device_is_not_found() {
    let (_dir, store) = open_store();

    let result = store
        .write(|tx| devices::revoke_device(tx, "nope", 200))
        .await;

    assert!(matches!(result, Err(StoreError::NotFound)));
}

#[tokio::test]
async fn touch_updates_last_seen() {
    let (_dir, store) = open_store();

    store
        .write(|tx| devices::insert_device(tx, "d1", "laptop", "hash-1", 100))
        .await
        .unwrap();
    store
        .write(|tx| devices::touch_device(tx, "d1", 150))
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let rows = devices::list_devices(&reader).unwrap();

    assert_eq!(rows[0].last_seen, Some(150));
}

#[tokio::test]
async fn failing_closure_rolls_back() {
    let (_dir, store) = open_store();

    let result: Result<(), StoreError> = store
        .write(|tx| {
            devices::insert_device(tx, "d1", "laptop", "hash-1", 100)?;

            Err(StoreError::NotFound)
        })
        .await;

    assert!(result.is_err());
    assert!(
        devices::list_devices(&store.reader().unwrap())
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn setting_password_twice_keeps_the_last_hash() {
    let (_dir, store) = open_store();

    assert_eq!(
        owner::password_hash(&store.reader().unwrap()).unwrap(),
        None
    );

    store
        .write(|tx| owner::set_password_hash(tx, "first", 1))
        .await
        .unwrap();
    store
        .write(|tx| owner::set_password_hash(tx, "second", 2))
        .await
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(
        owner::password_hash(&reader).unwrap().as_deref(),
        Some("second")
    );
}
