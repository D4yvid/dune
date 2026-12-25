//! Holders never leak: a failed attach, a close during the start, an agent that ignores the kill,
//! and session tasks that sit unused.
#![allow(clippy::unwrap_used)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dune_daemon::agents::SessionTimings;
use dune_proto::model::session::{Session, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Event, Reply};
use support::restart_env::{errors, settles};
use support::sessions_doubles::{END_TURN, Slow, Stub, shell_profile};
use support::sessions_env::*;

#[tokio::test]
async fn a_failed_attach_kills_the_holder() {
    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(Stub::new(dir.path(), false));
    let mut env = env_with(vec![fake_profile()], Some(stub.clone())).await;

    let (_, message) = refused(&mut env.client, start_command(None, None)).await;

    assert!(message.contains("cannot attach"), "{message}");

    let id = listed(&mut env.client).await[0].id.clone();

    assert_eq!(*stub.kills.lock().unwrap(), [id]);
}

#[tokio::test]
async fn a_close_during_the_start_cancels_it_and_stops_the_holder() {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let slow = Slow {
        inner: spawner(root.path(), holders.path()),
        delay: Duration::from_millis(800),
        spawned: Arc::default(),
        env: BTreeMap::new(),
    };
    let spawned = Arc::clone(&slow.spawned);
    let mut env = env_with(vec![fake_profile()], Some(Arc::new(slow))).await;

    env.client
        .send_command("start", start_command(Some("hi"), None))
        .await;

    let starting = state(&mut env.client, SessionState::Starting).await;
    let closed = close(&mut env.client, &starting.id).await;

    assert_eq!(closed.state, SessionState::Closed);

    // The start is answered too, with the closed session.
    let started = loop {
        if let Event::Result(result) = env.client.next_envelope().await.event {
            break result;
        }
    };

    assert_eq!(started.id, "start");
    assert!(
        matches!(started.reply, Reply::Session { session } if session.state == SessionState::Closed)
    );

    // The holder the cancelled start brought up is stopped once it is up.
    let socket = holder_socket(holders.path(), &starting.id);

    assert!(eventually(|| spawned.load(Ordering::SeqCst) == 1).await);
    assert!(eventually(|| !listens(&socket)).await);
    assert_eq!(listed(&mut env.client).await[0].state, SessionState::Closed);
}

#[tokio::test]
async fn an_agent_that_ignores_the_kill_is_stopped_through_the_spawner() {
    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(Stub::new(dir.path(), true));
    let timings = SessionTimings {
        close_wait: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![fake_profile()], Some(stub.clone()), timings).await;
    let session = start(&mut env.client, None).await;

    assert_eq!(session.state, SessionState::Idle);

    let closed = close(&mut env.client, &session.id).await;

    assert_eq!(closed.state, SessionState::Closed);
    assert_eq!(stub.kill_frames.load(Ordering::SeqCst), 1);
    assert_eq!(*stub.kills.lock().unwrap(), [session.id]);
}

#[tokio::test]
async fn unused_session_tasks_are_evicted_and_reload_from_the_store() {
    let timings = SessionTimings {
        idle_ttl: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![fake_profile()], None, timings).await;
    let up = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    let crashed = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;
    prompt(&mut env.client, &crashed.id, "crash").await;
    state(&mut env.client, SessionState::Error).await;

    // The errored task goes; the one with a live agent stays.
    assert!(eventually(|| env.server.sessions.live_ids() == [up.id.clone()]).await);

    tokio::time::sleep(Duration::from_millis(600)).await;

    assert_eq!(env.server.sessions.live_ids(), std::slice::from_ref(&up.id));

    let reloaded = prompt(&mut env.client, &crashed.id, "again").await;

    assert_eq!(reloaded.id, crashed.id);

    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &crashed.id).await;

    assert!(agent_texts(&items).pop().unwrap().ends_with("again"));
}

#[tokio::test]
async fn a_start_outlives_the_connection_that_sent_it() {
    let mut env = env().await;
    let token = env.server.login("phone").await;

    for started in 1..=10 {
        let mut client = env.server.ws(&token).await;

        client.hello(None).await;
        client
            .send_command("start", start_command(None, None))
            .await;

        // The server has the start once its row is listed; the connection drops before the reply.
        assert!(poll(&mut env.client, |sessions| sessions.len() == started).await);
        drop(client);
    }

    let settled = |sessions: &[Session]| {
        sessions.len() == 10
            && sessions
                .iter()
                .all(|session| session.state == SessionState::Idle)
    };

    assert!(
        poll(&mut env.client, settled).await,
        "{:?}",
        listed(&mut env.client).await
    );
}

/// Lists sessions until `check` holds, for up to five seconds.
async fn poll(client: &mut support::WsClient, check: impl Fn(&[Session]) -> bool) -> bool {
    for _ in 0..100 {
        if check(&listed(client).await) {
            return true;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    false
}

#[tokio::test]
async fn a_closed_session_keeps_only_its_scratch_folder() {
    let mut env = env().await;
    let id = start(&mut env.client, None).await.id;
    let session_dir = env.state.path().join("sessions").join(&id);

    assert!(session_dir.exists());

    close(&mut env.client, &id).await;

    assert!(!session_dir.exists());
    assert!(env.state.path().join("scratch").join(&id).exists());
}

/// The prompt `stale` queued behind a turn whose agent dies; the task is then evicted.
async fn queued_and_evicted(env: &mut Env) -> String {
    let id = start(&mut env.client, Some("hi")).await.id;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;
    prompt(&mut env.client, &id, "die").await;
    prompt(&mut env.client, &id, "stale").await;
    state(&mut env.client, SessionState::Error).await;

    assert!(eventually(|| env.server.sessions.live_ids().is_empty()).await);

    id
}

#[tokio::test]
async fn closing_a_session_without_a_task_drops_its_queued_prompts_for_good() {
    let timings = SessionTimings {
        idle_ttl: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let profile = shell_profile(&[END_TURN, "sleep 1\nexit 1", END_TURN]);
    let mut env = env_timed(vec![profile], None, timings).await;
    let id = queued_and_evicted(&mut env).await;

    close(&mut env.client, &id).await;
    prompt(&mut env.client, &id, "fresh").await;
    turn_end(&mut env.client).await;

    let mut env = env.stop().await.start().await;

    settles(&mut env, &id, SessionState::Idle, 5).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;

    let items = transcript(&mut env.client, &id).await;
    let sent = |wanted: &str| {
        items.iter().any(
            |item| matches!(item, SessionItem::User { text, pending: false, .. } if text == wanted),
        )
    };

    assert!(sent("fresh"), "{items:?}");
    assert!(!sent("stale"), "{items:?}");
    assert!(
        errors(&items)
            .contains(&"1 queued prompt(s) were not sent: the session was closed".to_owned()),
        "{items:?}"
    );
}

#[tokio::test]
async fn an_idle_agent_is_reclaimed_and_the_next_prompt_resumes_it() {
    let timings = SessionTimings {
        idle_ttl: Duration::from_millis(200),
        reclaim_ttl: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    let mut env = env_timed(vec![fake_profile()], None, timings).await;
    let id = start(&mut env.client, Some("hi")).await.id;
    let socket = holder_socket(env.state.path(), &id);

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    assert!(eventually(|| !listens(&socket)).await);
    assert!(eventually(|| env.server.sessions.live_ids().is_empty()).await);
    assert_eq!(listed(&mut env.client).await[0].state, SessionState::Idle);

    prompt(&mut env.client, &id, "again").await;
    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &id).await;

    assert!(agent_texts(&items).pop().unwrap().ends_with("again"));
    assert_eq!(errors(&items), Vec::<String>::new());
}
