//! `save_slices`: only the slices a caller names are written.
#![allow(clippy::unwrap_used)]

use dune_store::Store;
use dune_store::chunks::{self, CHUNK_ITEMS};
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};
use serde_json::{Value, json};

async fn store_with_session() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();
    let profile = ProfileRow {
        id: "pr1".into(),
        name: "default".into(),
        engine: "claude-code".into(),
        account: "main".into(),
        model: None,
        command: None,
        created_at: 1,
    };
    let session = SessionRow {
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
        created_at: 1,
        updated_at: 1,
        mode: "project-root".into(),
        workdir: None,
        branch: None,
        base_branch: None,
        mcp_token_hash: None,
        cut: false,
    };

    store
        .write(move |tx| {
            profiles::insert_profile(tx, &profile)?;
            sessions::insert_session(tx, &session)
        })
        .await
        .unwrap();

    (dir, store)
}

fn slice(index: usize, tag: &str) -> (usize, Vec<Value>) {
    let items = (0..CHUNK_ITEMS)
        .map(|n| json!({"slice": index, "n": n, "tag": tag}))
        .collect();

    (index, items)
}

async fn save(store: &Store, slices: Vec<(usize, Vec<Value>)>, count: usize, seq: u64) {
    store
        .write(move |tx| chunks::save_slices(tx, "s1", &slices, count, seq))
        .await
        .unwrap();
}

async fn load(store: &Store) -> (Vec<Value>, u64) {
    chunks::load_transcript(&store.reader().unwrap(), "s1").unwrap()
}

#[tokio::test]
async fn only_the_named_slices_change_and_the_seq_goes_with_them() {
    let (_dir, store) = store_with_session().await;

    save(
        &store,
        vec![slice(0, "a"), slice(1, "a"), slice(2, "a")],
        3,
        5,
    )
    .await;
    save(&store, vec![slice(1, "b")], 3, 9).await;

    let (items, seq) = load(&store).await;
    let tags: Vec<&str> = items
        .iter()
        .step_by(CHUNK_ITEMS)
        .map(|item| item["tag"].as_str().unwrap())
        .collect();

    assert_eq!(tags, ["a", "b", "a"]);
    assert_eq!(seq, 9);
}

#[tokio::test]
async fn slices_past_the_count_are_deleted() {
    let (_dir, store) = store_with_session().await;

    save(&store, vec![slice(0, "a"), slice(1, "a")], 2, 1).await;
    save(&store, Vec::new(), 1, 2).await;

    let (items, seq) = load(&store).await;

    assert_eq!((items.len(), seq), (CHUNK_ITEMS, 2));
}
