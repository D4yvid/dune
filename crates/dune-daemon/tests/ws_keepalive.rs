//! Session lifetime limits: the hello deadline, keepalive pings, session
//! caps, control-frame floods and oversized frames.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::limits::{Limits, MAX_REJECTED, Rate};
use dune_proto::{Command, Event, Reply};
use support::{TestServer, rejected, start, start_with_limits, with_bearer};
use tokio_tungstenite::tungstenite::Message;

const TICK: Duration = Duration::from_millis(50);

fn quick_pings() -> Limits {
    Limits {
        ws_ping_interval: TICK,
        ws_missed_pongs: 2,
        ..Limits::default()
    }
}

async fn logged_in(limits: Limits) -> (TestServer, String) {
    let server = start_with_limits(limits).await;
    let token = server.login("laptop").await;

    (server, token)
}

#[tokio::test]
async fn a_socket_without_hello_is_closed_with_1008() {
    let (server, token) = logged_in(Limits {
        hello_timeout: Duration::from_millis(100),
        ..Limits::default()
    })
    .await;

    let mut client = server.ws(&token).await;

    assert_eq!(client.close_code(Duration::from_secs(2)).await, 1008);
}

#[tokio::test]
async fn the_hello_deadline_does_not_apply_after_hello() {
    let (server, token) = logged_in(Limits {
        hello_timeout: Duration::from_millis(100),
        ..Limits::default()
    })
    .await;

    let mut client = server.ws(&token).await;

    client.hello(None).await;
    client.stay_idle(Duration::from_millis(300)).await;

    assert_eq!(client.request("p", Command::Ping).await, Reply::Pong);
}

#[tokio::test]
async fn a_client_answering_pings_stays_connected() {
    let (server, token) = logged_in(quick_pings()).await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;
    client.stay_idle(TICK * 10).await;

    assert_eq!(client.request("p", Command::Ping).await, Reply::Pong);
}

#[tokio::test]
async fn a_half_open_connection_is_dropped_and_frees_its_slot() {
    let (server, token) = logged_in(Limits {
        max_device_sessions: 1,
        ..quick_pings()
    })
    .await;

    let mut silent = server.ws(&token).await;

    silent.hello(None).await;

    // Over the device's cap: upgraded, then closed with "try again later".
    let mut refused = server.ws(&token).await;

    assert_eq!(refused.close_code(Duration::from_secs(2)).await, 1013);

    // `silent` reads nothing, so it answers no ping: after two missed pongs
    // the server drops it and the device has room again.
    let mut again = server.ws_when_free(&token, Duration::from_secs(5)).await;

    assert_eq!(again.request("p", Command::Ping).await, Reply::Pong);
    assert!(silent.ends(Duration::from_secs(1)).await);
}

#[tokio::test]
async fn the_global_session_cap_answers_503() {
    let (server, token) = logged_in(Limits {
        max_sessions: 1,
        ..Limits::default()
    })
    .await;

    let other = server.login("phone").await;
    let mut first = server.ws(&token).await;

    first.hello(None).await;

    let (status, body, retry_after) = rejected(
        server
            .try_ws(with_bearer(server.ws_request(), &other))
            .await,
    );

    assert_eq!(status, 503);
    assert_eq!(body["code"], "busy");
    assert_eq!(retry_after.as_deref(), Some("1"));

    drop(first);
    server.ws_when_free(&other, Duration::from_secs(5)).await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_peer_that_stops_reading_is_dropped_and_frees_its_slot() {
    let (server, token) = logged_in(Limits {
        max_device_sessions: 1,
        ws_ping_interval: Duration::from_millis(300),
        // Only the write limit may end the session, not missed pongs.
        ws_missed_pongs: 1000,
        ..Limits::default()
    })
    .await;

    let mut stuck = server.ws(&token).await;

    stuck.hello(None).await;

    // `stuck` reads nothing: about 20 MiB fill the socket buffers on both
    // sides, and the server's next write cannot finish.
    let big = "x".repeat(256 * 1024);

    for _ in 0..80 {
        server
            .hub
            .publish(Event::MessageSeen {
                message_id: big.clone(),
                agent: "a".into(),
            })
            .unwrap();
        tokio::task::yield_now().await;
    }

    server.ws_when_free(&token, Duration::from_secs(10)).await;
}

#[tokio::test]
async fn a_ping_flood_is_closed_with_1008() {
    let (server, token) = logged_in(Limits {
        ws_commands: Rate {
            burst: 1,
            per_sec: 1,
        },
        http: Rate {
            burst: 10_000,
            per_sec: 10_000,
        },
        ..Limits::default()
    })
    .await;

    let mut client = server.ws(&token).await;

    client.hello(None).await;
    for _ in 0..MAX_REJECTED + 100 {
        client.send_ping().await;
    }

    assert_eq!(client.close_code(Duration::from_secs(5)).await, 1008);
}

#[tokio::test]
async fn a_frame_over_the_library_limit_drops_the_connection() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;
    // The server stops reading mid-frame, so the write may fail.
    let _ = client.try_send_text("a".repeat(2 * 1024 * 1024 + 1)).await;

    let next = client.next_raw(Duration::from_secs(5)).await;

    assert!(
        !matches!(next, Some(Ok(Message::Close(_)))),
        "expected a dropped connection, got {next:?}"
    );
}

#[tokio::test]
async fn huge_durations_do_not_overflow_the_clock() {
    let (server, token) = logged_in(Limits {
        hello_timeout: Duration::MAX,
        ws_ping_interval: Duration::MAX,
        ..Limits::default()
    })
    .await;

    let mut client = server.ws(&token).await;

    client.hello(None).await;

    assert_eq!(client.request("p", Command::Ping).await, Reply::Pong);
}
