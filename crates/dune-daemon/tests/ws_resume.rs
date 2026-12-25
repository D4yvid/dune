//! Resume, lagging receivers and shutdown, over a real WebSocket.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::limits::Limits;
use dune_proto::{Command, Event, Reply};
use support::{Setup, start, start_with};
use tokio_tungstenite::tungstenite::Message;

fn seen(n: u64) -> Event {
    Event::MessageSeen {
        message_id: n.to_string(),
        agent: "a".into(),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn hello_with_a_resume_point_replays_the_events_after_it() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let run_id = server.ws(&token).await.hello(None).await.run_id;

    for n in 1..=3 {
        server.hub.publish(seen(n)).unwrap();
    }

    let mut client = server.ws(&token).await;
    let welcome = client.resume(Some(1), Some(&run_id)).await;
    let replayed = [client.next_envelope().await, client.next_envelope().await];

    assert_eq!(welcome.head_seq, 3);
    assert_eq!(replayed.map(|e| e.seq), [2, 3]);

    server.hub.publish(seen(4)).unwrap();

    assert_eq!(client.next_envelope().await.seq, 4);
}

#[tokio::test(flavor = "current_thread")]
async fn a_resume_point_ahead_of_a_fresh_server_gets_a_seq_zero_resync() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let run_id = server.ws(&token).await.hello(None).await.run_id;

    for run in [None, Some(run_id.as_str())] {
        let mut client = server.ws(&token).await;
        let welcome = client.resume(Some(100), run).await;
        let envelope = client.next_envelope().await;

        assert_eq!(welcome.head_seq, 0);
        assert_eq!(envelope.seq, 0, "run {run:?}");
        assert_eq!(envelope.event, Event::Resync { head_seq: 0 });
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_lagging_session_gets_a_resync_then_live_events() {
    let server = start_with(Setup {
        limits: Limits {
            resume_ring: 2,
            ..Limits::default()
        },
        ..Setup::default()
    })
    .await;

    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;

    // The test and the server share one thread (current_thread): the session
    // cannot read while these are published, so its receiver falls behind the ring.
    for n in 1..=10 {
        server.hub.publish(seen(n)).unwrap();
    }

    let resync = client.next_envelope().await;

    assert_eq!(resync.seq, 0);
    assert_eq!(resync.event, Event::Resync { head_seq: 10 });

    server.hub.publish(seen(11)).unwrap();

    let live = client.next_envelope().await;

    assert_eq!(live.seq, 11);
    assert_eq!(live.event, seen(11));
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_closes_open_sessions_with_1001_before_exiting() {
    let mut server = start(false).await;
    let token = server.login("laptop").await;
    let mut greeted = server.ws(&token).await;
    let mut silent = server.ws(&token).await;

    greeted.hello(None).await;
    assert_eq!(greeted.request("p", Command::Ping).await, Reply::Pong);

    let (closes, ()) = tokio::join!(
        async {
            [
                greeted.close_code(Duration::from_secs(3)).await,
                silent.close_code(Duration::from_secs(3)).await,
            ]
        },
        server.shut_down(),
    );

    assert_eq!(closes, [1001, 1001]);
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_does_not_wait_for_a_client_that_never_answers_the_close() {
    let mut server = start(false).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;

    let started = std::time::Instant::now();

    // The client reads nothing, so it never replies to the close frame.
    server.shut_down().await;

    // One close grace (1 s) for the unanswered close, plus a margin.
    assert!(started.elapsed() < Duration::from_millis(1800));
    assert!(matches!(
        client.next_raw(Duration::from_secs(1)).await,
        Some(Ok(Message::Close(_)))
    ));
}
