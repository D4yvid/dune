//! `session.delete` against a start, a close and another delete that are in flight.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dune_daemon::agents::SessionTimings;

use dune_proto::model::session::SessionState;
use dune_proto::{Command, ErrorCode, Event};
use support::delete_doubles::{delete, delete_command, gated, slow_env};
use support::sessions_doubles::Stub;
use support::sessions_env::*;

#[tokio::test]
async fn deleting_during_a_start_leaves_no_holder_and_no_folders() {
    let (mut env, spawned, holders) = slow_env(Duration::from_millis(800)).await;

    env.client
        .send_command("start", start_command(Some("hi"), None))
        .await;

    let starting = state(&mut env.client, SessionState::Starting).await;

    delete(&mut env.client, &starting.id).await;

    // The holder the start brought up is gone with its folders, once the start has settled.
    assert!(eventually(|| spawned.load(Ordering::SeqCst) == 1).await);

    let socket = holder_socket(holders.path(), &starting.id);

    assert!(eventually(|| !listens(&socket)).await);
    assert!(!holders.path().join("sessions").join(&starting.id).exists());
    assert!(!holders.path().join("scratch").join(&starting.id).exists());
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_delete_waits_for_a_close_that_is_running() {
    // The agent ignores the kill, so the close runs until `close_wait` passes.
    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(Stub::new(dir.path(), true));
    let timings = SessionTimings {
        close_wait: Duration::from_millis(600),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![fake_profile()], Some(stub), timings).await;
    let session = start(&mut env.client, None).await;
    let close = Command::SessionClose {
        session_id: session.id.clone(),
    };

    env.client.send_command("close", close).await;
    env.client
        .send_command("del", delete_command(&session.id))
        .await;

    let events = events_until(&mut env.client, |event| {
        matches!(event, Event::Result(r) if r.id == "del") || is_error_of(event, "del")
    })
    .await;

    assert!(
        matches!(events.last(), Some(Event::Result(_))),
        "{:?}",
        events.last()
    );
    assert!(listed(&mut env.client).await.is_empty());
}

fn is_error_of(event: &Event, id: &str) -> bool {
    matches!(event, Event::Error(error) if error.id.as_deref() == Some(id))
}

#[tokio::test]
async fn a_second_delete_of_the_same_session_is_refused_as_being_deleted() {
    let (mut env, gate) = gated(true).await;
    let session = start(&mut env.client, None).await;

    env.client
        .send_command("del", delete_command(&session.id))
        .await;
    gate.entered.notified().await;

    assert_eq!(
        refused(&mut env.client, delete_command(&session.id)).await,
        (
            ErrorCode::Conflict,
            "the session is being deleted".to_owned()
        )
    );

    gate.release.notify_one();
    events_until(
        &mut env.client,
        |event| matches!(event, Event::Result(r) if r.id == "del"),
    )
    .await;
}
