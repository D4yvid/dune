#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::chunks::{self, CHUNK_ITEMS, SliceHashes};
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};
use dune_store::{Store, StoreError};
use rusqlite::Connection;
use serde_json::{Value, json};

async fn store_with_session() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| {
            profiles::insert_profile(
                tx,
                &ProfileRow {
                    id: "pr1".into(),
                    name: "default".into(),
                    engine: "claude".into(),
                    account: "main".into(),
                    model: None,
                    command: None,
                    created_at: 1,
                },
            )?;
            sessions::insert_session(
                tx,
                &SessionRow {
                    id: "s1".into(),
                    project_id: None,
                    profile_id: "pr1".into(),
                    title: "t".into(),
                    state: "idle".into(),
                    error: None,
                    acp_session_id: None,
                    resume_token: None,
                    holder_socket: None,
                    last_applied_seq: 0,
                    created_at: 2,
                    updated_at: 3,
                    mode: "project-root".into(),
                    workdir: None,
                    branch: None,
                    base_branch: None,
                    mcp_token_hash: None,
                    cut: false,
                },
            )
        })
        .await
        .unwrap();

    (dir, store)
}

fn items(count: usize) -> Vec<Value> {
    (0..count).map(|i| json!({"n": i, "text": "x"})).collect()
}

async fn save(store: &Store, items: Vec<Value>, seq: u64, cache: SliceHashes) -> SliceHashes {
    store
        .write(move |tx| chunks::save_transcript(tx, "s1", &items, seq, &cache))
        .await
        .unwrap()
}

/// Number of stored slices across all sessions.
fn slice_count(dir: &tempfile::TempDir) -> i64 {
    Connection::open(dir.path().join("dune.db"))
        .unwrap()
        .query_row("SELECT count(*) FROM session_chunks", [], |row| row.get(0))
        .unwrap()
}

#[tokio::test]
async fn load_returns_items_and_seq() {
    let (_dir, store) = store_with_session().await;
    let all = items(120);

    save(&store, all.clone(), 77, SliceHashes::default()).await;

    let (loaded, seq) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert_eq!(loaded, all);
    assert_eq!(seq, 77);
}

#[tokio::test]
async fn empty_session_loads_nothing() {
    let (_dir, store) = store_with_session().await;
    let (loaded, seq) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert!(loaded.is_empty());
    assert_eq!(seq, 0);
}

#[tokio::test]
async fn one_hundred_twenty_items_make_three_slices() {
    let (dir, store) = store_with_session().await;

    assert_eq!(CHUNK_ITEMS, 50);
    save(&store, items(120), 1, SliceHashes::default()).await;

    assert_eq!(slice_count(&dir), 3);
}

#[tokio::test]
async fn only_the_changed_slice_is_rewritten() {
    let (dir, store) = store_with_session().await;
    let mut all = items(120);
    let cache = save(&store, all.clone(), 1, SliceHashes::default()).await;

    all[70] = json!({"n": 70, "text": "changed"});

    let conn = Connection::open(dir.path().join("dune.db")).unwrap();
    let before: Vec<(i64, Vec<u8>)> = conn
        .prepare("SELECT idx, body FROM session_chunks ORDER BY idx")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();

    // A fresh cache would rewrite everything; the carried one must not.
    save(&store, all.clone(), 2, cache).await;

    let after: Vec<(i64, Vec<u8>)> = conn
        .prepare("SELECT idx, body FROM session_chunks ORDER BY idx")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();

    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    assert_eq!(before[2], after[2]);

    let (loaded, seq) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert_eq!(loaded, all);
    assert_eq!(seq, 2);
}

/// Row changes made by one save, counted with SQLite's `total_changes()`.
async fn changes_of_save(store: &Store, items: Vec<Value>, cache: SliceHashes) -> i64 {
    store
        .write(move |tx| {
            let total = |tx: &rusqlite::Transaction| {
                tx.query_row("SELECT total_changes()", [], |row| row.get::<_, i64>(0))
            };
            let before = total(tx)?;

            chunks::save_transcript(tx, "s1", &items, 9, &cache)?;

            Ok(total(tx)? - before)
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn unchanged_save_writes_no_slice_and_one_changed_item_writes_one() {
    let (_dir, store) = store_with_session().await;
    let all = items(120);
    let cache = save(&store, all.clone(), 1, SliceHashes::default()).await;

    // Only the sessions row (last_applied_seq) changes.
    assert_eq!(changes_of_save(&store, all.clone(), cache.clone()).await, 1);

    let mut edited = all;

    edited[70] = json!({"n": 70, "text": "changed"});

    // The sessions row plus slice 1.
    assert_eq!(changes_of_save(&store, edited, cache).await, 2);
}

#[tokio::test]
async fn shrinking_deletes_slices_past_the_end() {
    let (dir, store) = store_with_session().await;
    let cache = save(&store, items(120), 1, SliceHashes::default()).await;

    save(&store, items(40), 2, cache).await;

    assert_eq!(slice_count(&dir), 1);

    let (loaded, _) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert_eq!(loaded.len(), 40);
}

#[tokio::test]
async fn a_stale_cache_after_shrinking_still_rewrites_a_regrown_slice() {
    let (_dir, store) = store_with_session().await;
    let cache = save(&store, items(120), 1, SliceHashes::default()).await;
    let cache = save(&store, items(40), 2, cache).await;

    save(&store, items(120), 3, cache).await;

    let (loaded, _) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert_eq!(loaded.len(), 120);
}

#[tokio::test]
async fn tampered_blob_is_corrupt() {
    let (dir, store) = store_with_session().await;

    save(&store, items(10), 1, SliceHashes::default()).await;

    Connection::open(dir.path().join("dune.db"))
        .unwrap()
        .execute("UPDATE session_chunks SET body = X'DEADBEEF'", [])
        .unwrap();

    let result = chunks::load_transcript(&store.reader().unwrap(), "s1");

    assert!(matches!(result, Err(StoreError::CorruptChunk)));
}

#[tokio::test]
async fn a_rolled_back_save_returns_no_hashes_to_trust() {
    let (_dir, store) = store_with_session().await;
    let first = save(&store, items(60), 1, SliceHashes::default()).await;
    let more = items(120);

    // The save succeeds inside the closure but the transaction rolls back.
    let rolled: Result<SliceHashes, StoreError> = store
        .write({
            let (first, more) = (first.clone(), more.clone());

            move |tx| {
                chunks::save_transcript(tx, "s1", &more, 2, &first)?;

                Err(StoreError::NotFound)
            }
        })
        .await;

    assert!(rolled.is_err());

    // The caller keeps the old cache; the retry still writes slice 2.
    save(&store, more.clone(), 2, first).await;

    let (loaded, seq) = chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap();

    assert_eq!((loaded, seq), (more, 2));
}

#[tokio::test]
async fn orphan_chunks_are_refused_by_the_foreign_key() {
    let (_dir, store) = store_with_session().await;

    let result = store
        .write(|tx| {
            tx.execute(
                "INSERT INTO session_chunks (session_id, idx, body) VALUES ('ghost', 0, X'00')",
                [],
            )?;

            Ok(())
        })
        .await;

    assert!(matches!(result, Err(StoreError::Sqlite(_))));
}
