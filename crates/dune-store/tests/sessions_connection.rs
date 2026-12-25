#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use dune_store::sessions;

#[tokio::test]
async fn the_connection_time_is_kept_apart_from_other_updates() {
    let (_dir, store) = common::store_with_session().await;

    store
        .write(|tx| {
            sessions::set_connected_at(tx, "s1", 40)?;
            sessions::set_connection(tx, "s1", "acp-1", Some("tok"), "/run/h.sock", 50)
        })
        .await
        .unwrap();

    let read = store.reader().unwrap();

    assert_eq!(sessions::connected_at(&read, "s1").unwrap(), Some(40));
    assert_eq!(sessions::connected_at(&read, "nope").unwrap(), None);
}
