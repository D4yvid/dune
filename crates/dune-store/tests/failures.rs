#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::{Store, StoreError, devices};

#[tokio::test]
async fn a_panicking_write_stops_the_writer_for_good_but_readers_survive() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| devices::insert_device(tx, "d1", "phone", "hash", 1))
        .await
        .unwrap();

    let panicked = store
        .write(|_tx| -> Result<(), StoreError> { panic!("boom") })
        .await;

    assert!(matches!(panicked, Err(StoreError::WriterGone)));

    let later = store
        .write(|tx| devices::insert_device(tx, "d2", "laptop", "hash2", 2))
        .await;

    assert!(matches!(later, Err(StoreError::WriterGone)));

    let reader = store.reader().unwrap();

    assert_eq!(devices::list_devices(&reader).unwrap().len(), 1);
}

#[tokio::test]
async fn a_timestamp_beyond_i64_is_an_overflow_not_a_wrap() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();
    let too_big = u64::try_from(i64::MAX).unwrap() + 1;

    let inserted = store
        .write(move |tx| devices::insert_device(tx, "d1", "phone", "hash", too_big))
        .await;

    assert!(matches!(inserted, Err(StoreError::Overflow)));
    assert!(
        devices::list_devices(&store.reader().unwrap())
            .unwrap()
            .is_empty()
    );
}
