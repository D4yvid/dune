#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::chunks;
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};
use dune_store::sleeps::{self, SleepRow};
use dune_store::{Store, StoreError};
use serde_json::json;

fn session(id: &str) -> SessionRow {
    SessionRow {
        id: id.into(),
        project_id: None,
        profile_id: "pr1".into(),
        title: "t".into(),
        state: "idle".into(),
        error: None,
        acp_session_id: Some("acp".into()),
        resume_token: Some("tok".into()),
        holder_socket: None,
        last_applied_seq: 0,
        created_at: 1,
        updated_at: 1,
        mode: "project-root".into(),
        workdir: None,
        branch: None,
        base_branch: None,
        mcp_token_hash: None,
        cut: false,
    }
}

async fn seeded() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| {
            for (id, name) in [("pr1", "one"), ("pr2", "two")] {
                profiles::insert_profile(
                    tx,
                    &ProfileRow {
                        id: id.into(),
                        name: name.into(),
                        engine: "claude".into(),
                        account: "main".into(),
                        model: None,
                        command: None,
                        created_at: 1,
                    },
                )?;
            }
            sessions::insert_session(tx, &session("s1"))?;
            sessions::insert_session(tx, &session("s2"))
        })
        .await
        .unwrap();

    (dir, store)
}

#[tokio::test]
async fn delete_session_removes_its_slices_and_row() {
    let (dir, store) = seeded().await;

    store
        .write(|tx| {
            chunks::save_transcript(
                tx,
                "s1",
                &[json!({"a": 1})],
                1,
                &chunks::SliceHashes::default(),
            )
            .map(|_| ())
        })
        .await
        .unwrap();
    store
        .write(|tx| sessions::delete_session(tx, "s1"))
        .await
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(sessions::get_session(&reader, "s1").unwrap(), None);
    assert!(sessions::get_session(&reader, "s2").unwrap().is_some());
    assert!(matches!(
        chunks::load_transcript(&reader, "s1"),
        Err(StoreError::NotFound)
    ));

    let conn = rusqlite::Connection::open(dir.path().join("dune.db")).unwrap();
    let slices: i64 = conn
        .query_row("SELECT count(*) FROM session_chunks", [], |row| row.get(0))
        .unwrap();

    assert_eq!(slices, 0);
}

#[tokio::test]
async fn deleting_a_missing_session_is_not_found() {
    let (_dir, store) = seeded().await;
    let result = store.write(|tx| sessions::delete_session(tx, "nope")).await;

    assert!(matches!(result, Err(StoreError::NotFound)));
}

#[tokio::test]
async fn find_by_token_returns_the_session_with_that_hash() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| sessions::set_mcp_token(tx, "s2", Some("hash2")))
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let found = sessions::find_by_token(&reader, "hash2").unwrap().unwrap();

    assert_eq!(found.id, "s2");
    assert_eq!(found.mcp_token_hash.as_deref(), Some("hash2"));
    assert_eq!(sessions::find_by_token(&reader, "other").unwrap(), None);

    store
        .write(|tx| sessions::set_mcp_token(tx, "s2", None))
        .await
        .unwrap();

    assert_eq!(
        sessions::find_by_token(&store.reader().unwrap(), "hash2").unwrap(),
        None
    );
}

#[tokio::test]
async fn two_sessions_cannot_share_a_token_hash() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| sessions::set_mcp_token(tx, "s1", Some("same")))
        .await
        .unwrap();

    let result = store
        .write(|tx| sessions::set_mcp_token(tx, "s2", Some("same")))
        .await;

    assert!(matches!(result, Err(StoreError::Conflict)));
}

#[tokio::test]
async fn set_profile_clears_the_resume_token_and_acp_id() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| sessions::set_profile(tx, "s1", "pr2", 9))
        .await
        .unwrap();

    let row = sessions::get_session(&store.reader().unwrap(), "s1")
        .unwrap()
        .unwrap();

    assert_eq!(row.profile_id, "pr2");
    assert_eq!((row.acp_session_id, row.resume_token), (None, None));
    assert_eq!(row.updated_at, 9);
}

#[tokio::test]
async fn workdir_and_cut_are_stored() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| {
            sessions::set_workdir(tx, "s1", "/work/wt", 5)?;
            sessions::set_cut(tx, "s1", true)
        })
        .await
        .unwrap();

    let row = sessions::get_session(&store.reader().unwrap(), "s1")
        .unwrap()
        .unwrap();

    assert_eq!(row.workdir.as_deref(), Some("/work/wt"));
    assert!(row.cut);
    assert_eq!(row.updated_at, 5);
}

fn sleep(until: u64) -> SleepRow {
    SleepRow {
        engine: "claude".into(),
        account: "main".into(),
        until,
        reason: "five hour limit".into(),
        started_at: 1,
    }
}

#[tokio::test]
async fn a_sleep_is_upserted_listed_and_cleared() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| sleeps::put_sleep(tx, &sleep(100)))
        .await
        .unwrap();
    store
        .write(|tx| sleeps::put_sleep(tx, &sleep(200)))
        .await
        .unwrap();

    let listed = sleeps::list_sleeps(&store.reader().unwrap()).unwrap();

    assert_eq!(listed, vec![sleep(200)]);

    store
        .write(|tx| sleeps::clear_sleep(tx, "claude", "main"))
        .await
        .unwrap();

    assert!(
        sleeps::list_sleeps(&store.reader().unwrap())
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn the_connection_time_is_kept_apart_from_other_updates() {
    let (_dir, store) = seeded().await;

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
