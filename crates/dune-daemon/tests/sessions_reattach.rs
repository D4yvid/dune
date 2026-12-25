//! Re-attach edge cases: a response right before a lost connection, a late answer to a turn
//! that was ended without it, leftovers of an earlier run, and commands right after a restart.
#![allow(clippy::unwrap_used)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dune_daemon::agents::{SessionTimings, Spawner};
use dune_proto::Reply;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use support::intruder::intrude;
use support::restart_env::*;
use support::sessions_doubles::{Slow, Stub, deaf_holder, shell_profile};
use support::sessions_env::*;

#[tokio::test]
async fn a_response_right_before_a_lost_connection_still_ends_the_turn() {
    let dir = tempfile::tempdir().unwrap();
    let mut stub = Stub::new(dir.path(), false);

    // The stand-in drops the connection right after each prompt response.
    stub.flaky = true;

    let mut env = env_with(vec![fake_profile()], Some(Arc::new(stub))).await;
    let id = start(&mut env.client, Some("hi")).await.id;

    for _ in 0..5 {
        idle_transcript(&mut env, &id, 5).await;
        prompt(&mut env.client, &id, "again").await;
    }

    let items = idle_transcript(&mut env, &id, 5).await;

    assert_eq!(turns(&items).len(), 6, "{items:?}");
    assert_eq!(errors(&items), Vec::<String>::new());
}

/// The first prompt stays unanswered until a second prompt comes; then its answer comes, and a
/// second later the answer to the second prompt.
const LATE: &str = r#"p1=$p
read l
read l; p2=$(rid "$l")
reply "$p1" '{"stopReason":"end_turn"}'
sleep 1
update '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"late"}}'
reply "$p2" '{"stopReason":"end_turn"}'"#;

#[tokio::test]
async fn a_late_answer_to_a_force_ended_turn_does_not_end_the_next_one() {
    let timings = SessionTimings {
        cancel_grace: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![shell_profile(&[LATE])], None, timings).await;
    let id = start(&mut env.client, Some("hi")).await.id;

    // A second client takes the holder's only slot: the daemon re-attaches, and the first
    // prompt's request is no longer pending on its connection.
    let socket = holder_socket(env.state.path(), &id);
    let intruder = intrude(&socket).await;

    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(intruder);
    settles(&mut env, &id, SessionState::Working, 5).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(stop(&mut env, &id).await, Reply::Ok);

    idle_transcript(&mut env, &id, 5).await;
    prompt(&mut env.client, &id, "two").await;

    let items = until_said(&mut env, &id, "late", 5).await;
    let turns = turns(&items);
    let [_, second] = turns.as_slice() else {
        panic!("expected two turns, got {items:?}");
    };

    assert_eq!(said(second), "late");
    assert!(matches!(
        second.last(),
        Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "end_turn"
    ));
}

#[tokio::test]
async fn a_holder_left_starting_by_an_earlier_run_is_stopped() {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let shared: Arc<dyn Spawner> = Arc::new(spawner(root.path(), holders.path()));
    let mut env = env_with(vec![fake_profile()], Some(Arc::clone(&shared))).await;
    let id = start(&mut env.client, None).await.id;
    let socket = holder_socket(holders.path(), &id);
    let parked = env.stop().await;

    // As if the daemon had died while the agent was coming up.
    parked.set_state(&id, "starting").await;

    let mut env = parked.start_with(shared).await;
    let session = settles(&mut env, &id, SessionState::Error, 5).await;

    assert_eq!(
        session.error.as_deref(),
        Some(
            "dune restarted while the agent was starting; send again any prompt missing from \
             the transcript (queued prompts are kept)"
        )
    );
    assert!(eventually(|| !listens(&socket)).await);
}

#[tokio::test]
async fn queued_prompts_of_a_dead_holder_are_sent_after_a_restart() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;
    prompt(&mut env.client, &id, "later").await;

    let socket = holder_socket(env.state.path(), &id);
    let parked = env.stop().await;

    kill_holder_at(&socket).await;

    let mut env = parked.start().await;
    let items = until_said(&mut env, &id, "later", 10).await;

    assert!(items.iter().any(|item| matches!(
        item,
        SessionItem::User { text, pending: false, .. } if text == "later"
    )));
}

#[tokio::test]
async fn a_stop_right_after_a_restart_reaches_the_turn() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 10").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    let mut env = env.stop().await.start().await;

    assert_eq!(stop(&mut env, &id).await, Reply::Ok);

    let items = idle_transcript(&mut env, &id, 5).await;

    assert!(
        matches!(
            items.last(),
            Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "cancelled"
        ),
        "{items:?}"
    );
}

#[tokio::test]
async fn a_daemon_stopped_during_its_reattach_leaves_the_agent_running() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    let brief = env.stop().await.start().await;
    let mut env = brief.stop().await.start().await;
    let items = idle_transcript(&mut env, &id, 10).await;

    assert!(said(&items).contains("tick 3"), "{items:?}");
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn prompts_dropped_at_close_bring_no_agent_up_after_a_restart() {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let counting = Arc::new(Slow {
        inner: spawner(root.path(), holders.path()),
        delay: Duration::ZERO,
        spawned: Arc::default(),
        env: BTreeMap::new(),
    });
    let mut env = env_with(vec![fake_profile()], Some(counting.clone())).await;
    let id = dropped_then_reopened(&mut env).await;

    let parked = env.stop().await;

    kill_holder_at(&holder_socket(holders.path(), &id)).await;

    let spawned = counting.spawned.load(Ordering::SeqCst);
    let mut env = parked.start_with(counting.clone()).await;

    settles(&mut env, &id, SessionState::Idle, 5).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(counting.spawned.load(Ordering::SeqCst), spawned);
}

#[tokio::test]
async fn a_holder_given_up_on_is_stopped_and_the_next_prompt_respawns() {
    let dir = tempfile::tempdir().unwrap();
    let mut stub = Stub::new(dir.path(), false);

    // Every connection drops: the session re-attaches until it gives up.
    stub.drops = true;

    let stub = Arc::new(stub);
    let mut env = env_with(vec![fake_profile()], Some(stub.clone())).await;
    let id = start(&mut env.client, None).await.id;

    settles(&mut env, &id, SessionState::Error, 5).await;

    assert_eq!(*stub.kills.lock().unwrap(), std::slice::from_ref(&id));

    prompt(&mut env.client, &id, "again").await;

    assert_eq!(stub.spawns.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_holder_that_cannot_be_reattached_after_a_restart_is_stopped() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;
    let socket = holder_socket(env.state.path(), &id);
    let parked = env.stop().await;

    kill_holder_at(&socket).await;
    let _ = std::fs::remove_file(&socket);
    // A holder on the session's socket that never journaled its output.
    deaf_holder(&socket, Arc::default());

    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(Stub::new(dir.path(), false));
    let mut env = parked.start_with(stub.clone()).await;

    settles(&mut env, &id, SessionState::Idle, 5).await;

    assert!(eventually(|| stub.kills.lock().unwrap().contains(&id)).await);
}

#[tokio::test]
async fn a_turn_whose_holder_is_given_up_on_ends_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let mut stub = Stub::new(dir.path(), false);

    stub.drops = true;

    let mut env = env_with(vec![fake_profile()], Some(Arc::new(stub))).await;
    let id = start(&mut env.client, Some("hi")).await.id;

    settles(&mut env, &id, SessionState::Error, 5).await;

    let items = transcript(&mut env.client, &id).await;
    let [.., end, error] = items.as_slice() else {
        panic!("too few items: {items:?}");
    };

    assert!(
        matches!(end, SessionItem::TurnEnd { stop_reason, .. } if stop_reason == "cancelled"),
        "{items:?}"
    );
    assert!(matches!(error, SessionItem::Error { .. }), "{items:?}");
}

#[tokio::test]
#[should_panic(expected = "the intruder could not reach the holder")]
async fn an_intruder_that_cannot_reach_the_holder_fails_the_test() {
    let dir = tempfile::tempdir().unwrap();

    intrude(&dir.path().join("hold.sock")).await;
}
