use dune_core::transcript::Transcript;
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};
use dune_store::{Store, chunks};

use super::*;

fn row(id: &str) -> SessionRow {
    SessionRow {
        id: id.to_owned(),
        project_id: None,
        profile_id: "pr".to_owned(),
        title: "t".to_owned(),
        state: "idle".to_owned(),
        error: None,
        acp_session_id: None,
        resume_token: None,
        holder_socket: None,
        last_applied_seq: 0,
        created_at: 1,
        updated_at: 1,
    }
}

async fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();
    let profile = ProfileRow {
        id: "pr".to_owned(),
        name: "p".to_owned(),
        engine: "acp-command".to_owned(),
        account: "a".to_owned(),
        model: None,
        command: Some(r#"["x"]"#.to_owned()),
        created_at: 1,
    };

    store
        .write(move |tx| {
            profiles::insert_profile(tx, &profile)?;
            sessions::insert_session(tx, &row("s"))
        })
        .await
        .unwrap();

    (dir, store)
}

fn stored(store: &Store) -> (usize, u64) {
    let (items, seq) = chunks::load_transcript(&store.reader().unwrap(), "s").unwrap();

    (items.len(), seq)
}

/// Pushes `count` user items; returns their changes.
fn push(transcript: &mut Transcript, count: usize) -> Changes {
    (0..count)
        .flat_map(|n| transcript.push_user(format!("m{n}"), 0, false))
        .collect()
}

#[tokio::test]
async fn the_seq_is_stored_with_the_items_of_its_line() {
    let (_dir, store) = store().await;
    let (mut persist, mut transcript) = (Persist::new(0, None, 0), Transcript::default());

    let changes = push(&mut transcript, 3);

    persist.folded(&changes);
    assert!(!persist.seq(7));
    persist
        .save(&store, &row("s"), &transcript, false)
        .await
        .unwrap();

    assert_eq!(stored(&store), (3, 7));
}

#[tokio::test]
async fn a_save_mid_line_waits_for_the_seq() {
    let (_dir, store) = store().await;
    let (mut persist, mut transcript) = (Persist::new(0, None, 0), Transcript::default());

    let changes = push(&mut transcript, 2);

    persist.folded(&changes);
    persist
        .save(&store, &row("s"), &transcript, false)
        .await
        .unwrap();

    assert_eq!(stored(&store), (0, 0));
    assert_eq!(persist.due(), None);
    assert!(persist.seq(4), "the deferred save runs at the seq");

    persist
        .save(&store, &row("s"), &transcript, false)
        .await
        .unwrap();

    assert_eq!(stored(&store), (2, 4));
}

#[tokio::test(start_paused = true)]
async fn the_debounced_save_comes_five_seconds_after_the_last_one() {
    let mut persist = Persist::new(0, None, 0);

    assert_eq!(persist.due(), None);

    persist.touch();

    let due = persist.due().unwrap();

    tokio::time::advance(Duration::from_secs(4)).await;
    assert!(Instant::now() < due);
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(Instant::now() >= due);
}

#[tokio::test]
async fn failing_saves_back_off_up_to_a_minute() {
    let (_dir, store) = store().await;
    let mut persist = Persist::new(0, None, 0);
    let missing = row("missing");

    persist.touch();

    let mut delays = Vec::new();

    for _ in 0..8 {
        assert!(
            persist
                .save(&store, &missing, &Transcript::default(), true)
                .await
                .is_err()
        );

        let due = persist.due().unwrap();

        assert!(due > Instant::now(), "the retry must wait");
        delays.push((due - persist.last).as_secs());
    }

    assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);

    persist
        .save(&store, &row("s"), &Transcript::default(), true)
        .await
        .unwrap();
    persist.touch();

    assert_eq!(persist.due(), Some(persist.last + SAVE_EVERY));
}

#[tokio::test]
async fn only_changed_slices_are_written() {
    let (_dir, store) = store().await;
    let (mut persist, mut transcript) = (Persist::new(0, None, 0), Transcript::default());
    let first = push(&mut transcript, 120);

    persist.changed(&first);
    persist
        .save(&store, &row("s"), &transcript, true)
        .await
        .unwrap();

    assert_eq!(persist.pending_slices(), Vec::<usize>::new());

    let more = push(&mut transcript, 1);

    persist.changed(&more);

    assert_eq!(persist.pending_slices(), vec![2]);

    persist
        .save(&store, &row("s"), &transcript, true)
        .await
        .unwrap();

    assert_eq!(stored(&store).0, 121);
}

#[tokio::test]
async fn a_transcript_that_shrank_drops_its_lost_item_from_the_store() {
    let (_dir, store) = store().await;
    let (mut persist, mut transcript) = (Persist::new(0, None, 0), Transcript::default());
    let update =
        |update: serde_json::Value| serde_json::json!({"sessionId": "s", "update": update});
    let error = update(serde_json::json!({"sessionUpdate": "error", "message": "x"}));
    let chunk = update(serde_json::json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "x"}
    }));

    let mut changes = transcript.apply(&error);

    changes.extend(transcript.apply(&chunk));
    persist.changed(&changes);
    persist
        .save(&store, &row("s"), &transcript, true)
        .await
        .unwrap();

    assert_eq!(stored(&store).0, 2);

    // The agent text that repeats the error is dropped, with no change reported.
    assert!(transcript.apply(&error).is_empty());

    persist.touch();
    persist
        .save(&store, &row("s"), &transcript, true)
        .await
        .unwrap();

    assert_eq!(stored(&store).0, 1);
}
