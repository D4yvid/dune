//! The MCP socket's edges: the connection limit, the handshake, the request wire after a token
//! change, the line limit and the token of a failed open.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::config::ServiceConfig;
use serde_json::json;
use support::mcp_env::{Wire, env_with_services, idle_session, says, token_of};
use support::sessions_env::*;

#[tokio::test]
async fn the_connection_after_the_limit_is_answered_busy_and_a_slot_comes_back() {
    let services = ServiceConfig {
        mcp_max_connections: 1,
        ..support::test_services()
    };
    let env = env_with_services(services).await;
    let held = Wire::connect(&env.server.mcp_socket).await;
    let mut over = Wire::connect(&env.server.mcp_socket).await;
    let answer = over.read().await.unwrap();

    assert_eq!(answer["error"], "busy");
    assert!(over.read().await.is_none());

    drop(held);

    // The freed slot serves a later connection; until the daemon has seen the close, a new one
    // is answered busy (or is already closed when it is written to).
    let mut next = None;

    for _ in 0..200 {
        let mut wire = Wire::connect(&env.server.mcp_socket).await;

        if wire.try_write(b"{\"v\":1,\"token\":\"x\"}\n").await {
            match wire.read().await {
                Some(answer) if answer["error"] == "forbidden" => {
                    next = Some(wire);

                    break;
                }
                Some(answer) => assert_eq!(answer["error"], "busy", "{answer}"),
                None => {}
            }
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let mut next = next.expect("the freed slot never served a connection");

    assert!(next.read().await.is_none());
}

#[tokio::test]
async fn a_silent_client_is_dropped_after_the_handshake_deadline() {
    let services = ServiceConfig {
        mcp_handshake: Duration::from_millis(200),
        ..support::test_services()
    };
    let env = env_with_services(services).await;
    let mut silent = Wire::connect(&env.server.mcp_socket).await;

    assert!(silent.read().await.is_none(), "closed without an answer");
}

#[tokio::test]
async fn an_unreadable_handshake_is_refused() {
    let env = env().await;

    for line in ["not json", r#"{"v":1}"#, r#"{"v":1,"token":7}"#] {
        let mut wire = Wire::connect(&env.server.mcp_socket).await;

        wire.send_line(line).await;

        assert_eq!(wire.read().await.unwrap()["ok"], false, "{line}");
        assert!(wire.read().await.is_none());
    }
}

#[tokio::test]
async fn a_call_after_the_token_changed_is_refused_on_the_request_wire() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let old = token_of(&says(&mut env, &id, "mcp-env").await);
    let socket = env.server.mcp_socket.clone();
    let mut bridge = tokio::task::spawn_blocking(move || dune_mcp::Bridge::connect(&socket, &old))
        .await
        .unwrap()
        .unwrap();

    // A close and a reopen rotate the token while the connection stays open.
    close(&mut env.client, &id).await;
    prompt(&mut env.client, &id, "hi").await;
    turn_end(&mut env.client).await;

    let refused = tokio::task::spawn_blocking(move || bridge.call("env_build", json!({})))
        .await
        .unwrap();

    assert_eq!(
        refused,
        Err("forbidden: the token is no longer valid".to_owned())
    );
}

#[tokio::test]
async fn a_line_over_the_limit_closes_the_connection_without_a_reply() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let token = token_of(&says(&mut env, &id, "mcp-env").await);
    let mut wire = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(wire.hello(&token).await["ok"], true);

    let mut long = vec![b'x'; 1024 * 1024 + 16];

    long.push(b'\n');
    wire.try_write(&long).await;

    assert!(wire.read().await.is_none());
}

#[tokio::test]
async fn a_failed_open_leaves_no_token() {
    let failing = profile(FAKE, FAKE_NAME, &["sh", "-c", "exit 1"]);
    let mut env = env_with(vec![failing], None).await;
    let _ = refused(&mut env.client, start_command(None, None)).await;
    let db = env.server.db_path();

    env.server.shut_down().await;

    let store = dune_store::Store::open(&db).unwrap();
    let reader = store.reader().unwrap();
    let rows = dune_store::sessions::list_sessions(&reader, None).unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].mcp_token_hash, None);
}
