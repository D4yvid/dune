//! `session.delete` against a start, a close and another delete that are in flight.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dune_daemon::agents::SessionTimings;

use dune_proto::model::session::SessionState;
use dune_proto::{Command, ErrorCode, Event};
use std::path::PathBuf;

use support::delete_doubles::{Gated, delete_command, gated, held_start_env, marked};
use support::sessions_doubles::Stub;
use support::sessions_env::*;

#[tokio::test]
async fn deleting_during_a_start_leaves_no_holder_and_no_folders() {
    let (mut env, gate, starting, socket) = held_start(SessionTimings::default()).await;
    let state_dir = env.state.path().to_owned();

    // No holder yet when the delete is sent.
    assert!(!listens(&socket));

    env.client
        .send_command("del", delete_command(&starting.id))
        .await;
    marked(&mut env.client, &starting.id).await;
    gate.spawn_release.notify_one();
    wait_result(&mut env.client, "del").await;

    assert!(eventually(|| !listens(&socket)).await);
    assert!(!state_dir.join("sessions").join(&starting.id).exists());
    assert!(!state_dir.join("scratch").join(&starting.id).exists());
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_start_that_settles_after_the_close_wait_cleans_up_after_itself() {
    let timings = SessionTimings {
        close_wait: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let (mut env, gate, starting, socket) = held_start(timings).await;
    let state_dir = env.state.path().to_owned();

    env.client
        .send_command("del", delete_command(&starting.id))
        .await;

    // The delete gives up waiting at `close_wait` and finishes; only then the start settles.
    wait_result(&mut env.client, "del").await;
    assert!(listed(&mut env.client).await.is_empty());

    gate.spawn_release.notify_one();
    // The holder and its folders exist now; the start then finds itself cancelled.
    gate.spawn_done.notified().await;

    assert!(eventually(|| !listens(&socket)).await);
    assert!(
        eventually(|| {
            !state_dir.join("sessions").join(&starting.id).exists()
                && !state_dir.join("scratch").join(&starting.id).exists()
        })
        .await
    );
}

/// Starts a session whose holder start is held inside the spawner; returns once it is.
async fn held_start(
    timings: SessionTimings,
) -> (
    Env,
    Arc<Gated>,
    dune_proto::model::session::Session,
    PathBuf,
) {
    let (mut env, gate) = held_start_env(timings).await;

    env.client
        .send_command("start", start_command(Some("hi"), None))
        .await;

    let starting = state(&mut env.client, SessionState::Starting).await;

    gate.spawn_entered.notified().await;

    let socket = holder_socket(env.state.path(), &starting.id);

    (env, gate, starting, socket)
}

/// Reads until the result (or error) of command `id`, which must be a result.
async fn wait_result(client: &mut support::WsClient, id: &str) {
    let events = events_until(client, |event| {
        matches!(event, Event::Result(r) if r.id == id) || is_error_of(event, id)
    })
    .await;

    assert!(
        matches!(events.last(), Some(Event::Result(_))),
        "{:?}",
        events.last()
    );
}

#[tokio::test]
async fn a_delete_waits_for_a_close_that_is_running() {
    // The agent ignores the kill, so the close runs until `close_wait` passes.
    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(Stub::new(dir.path(), true));
    let kill_frames = Arc::clone(&stub.kill_frames);
    let timings = SessionTimings {
        close_wait: Duration::from_secs(3),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![fake_profile()], Some(stub), timings).await;
    let session = start(&mut env.client, None).await;
    let close = Command::SessionClose {
        session_id: session.id.clone(),
    };

    env.client.send_command("close", close).await;

    // The close is under way once the agent has been sent its kill.
    assert!(eventually(|| kill_frames.load(Ordering::SeqCst) == 1).await);

    env.client
        .send_command("del", delete_command(&session.id))
        .await;

    let events = events_until(&mut env.client, |event| {
        matches!(event, Event::Result(r) if r.id == "del") || is_error_of(event, "del")
    })
    .await;
    let position = |id: &str| {
        events
            .iter()
            .position(|event| matches!(event, Event::Result(r) if r.id == id))
    };

    assert!(position("del").is_some(), "{:?}", events.last());
    assert!(position("close").is_some(), "the close was refused");
    assert!(position("close") < position("del"));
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
