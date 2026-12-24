//! WebSocket rate limits: failed token checks per IP and commands per
//! connection.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::limits::{Limits, MAX_REJECTED, Rate};
use dune_proto::{Command, ErrorCode, Event, Reply};
use support::{ALLOWED_ORIGIN, rejected, start_with_limits, with_bearer};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::http::HeaderValue;

/// The defaults, with a request bucket large enough to stay out of the way.
fn roomy() -> Limits {
    Limits {
        http: Rate {
            burst: 10_000,
            per_sec: 10_000,
        },
        ..Limits::default()
    }
}

fn with_commands(burst: u32, per_sec: u32) -> Limits {
    Limits {
        ws_commands: Rate { burst, per_sec },
        ..roomy()
    }
}

#[tokio::test]
async fn ten_failed_tokens_lock_the_ip_out_with_429() {
    let server = start_with_limits(roomy()).await;
    let token = server.login("laptop").await;

    for _ in 0..10 {
        let request = with_bearer(server.ws_request(), "not-a-token");

        assert_eq!(rejected(server.try_ws(request).await).0, 401);
    }

    let (status, body) = rejected(
        server
            .try_ws(with_bearer(server.ws_request(), "nope"))
            .await,
    );

    assert_eq!(status, 429);
    assert_eq!(body["code"], "rate_limited");

    // A valid token is refused too until the window ends.
    let valid = rejected(
        server
            .try_ws(with_bearer(server.ws_request(), &token))
            .await,
    );

    assert_eq!(valid.0, 429);
}

#[tokio::test]
async fn the_origin_is_checked_before_the_failure_limit() {
    let server = start_with_limits(roomy()).await;

    for _ in 0..10 {
        server
            .try_ws(with_bearer(server.ws_request(), "not-a-token"))
            .await
            .err();
    }

    let mut request = with_bearer(server.ws_request(), "not-a-token");

    request
        .headers_mut()
        .insert("origin", HeaderValue::from_static("https://evil.example"));
    assert_eq!(rejected(server.try_ws(request).await).0, 403);

    let mut allowed = with_bearer(server.ws_request(), "not-a-token");

    allowed
        .headers_mut()
        .insert("origin", HeaderValue::from_static(ALLOWED_ORIGIN));
    assert_eq!(rejected(server.try_ws(allowed).await).0, 429);
}

#[tokio::test]
async fn valid_tokens_do_not_count_as_failures() {
    let server = start_with_limits(roomy()).await;
    let token = server.login("laptop").await;

    for _ in 0..15 {
        server.ws(&token).await;
    }

    for _ in 0..9 {
        let request = with_bearer(server.ws_request(), "not-a-token");

        assert_eq!(rejected(server.try_ws(request).await).0, 401);
    }

    server.ws(&token).await;
}

#[tokio::test]
async fn commands_over_the_limit_get_rate_limited_and_the_connection_stays() {
    let server = start_with_limits(with_commands(2, 1)).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;
    for id in ["a", "b", "c"] {
        client.send_command(id, Command::Ping).await;
    }

    for id in ["a", "b"] {
        assert!(matches!(client.next_envelope().await.event, Event::Result(r) if r.id == id));
    }

    match client.next_envelope().await.event {
        Event::Error(error) => {
            assert_eq!(error.id.as_deref(), Some("c"));
            assert_eq!(error.code, ErrorCode::RateLimited);
        }
        other => panic!("expected rate_limited, got {other:?}"),
    }

    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(client.request("d", Command::Ping).await, Reply::Pong);
}

#[tokio::test]
async fn a_command_flood_is_closed_with_1008() {
    let server = start_with_limits(with_commands(1, 1)).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;
    let flood = MAX_REJECTED + 1;

    client.hello(None).await;
    for i in 0..=flood {
        client.send_command(&format!("c{i}"), Command::Ping).await;
    }

    let mut limited = 0;

    let code = loop {
        match client.next_message().await {
            Message::Text(text) => {
                let envelope: dune_proto::Envelope = serde_json::from_str(text.as_str()).unwrap();

                if matches!(envelope.event, Event::Error(e) if e.code == ErrorCode::RateLimited) {
                    limited += 1;
                }
            }
            Message::Close(Some(frame)) => break u16::from(frame.code),
            other => panic!("unexpected frame {other:?}"),
        }
    };

    assert_eq!(code, 1008);
    assert_eq!(limited, MAX_REJECTED);
}
