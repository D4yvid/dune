//! The daemon's MCP socket: the `dune mcp` server of every agent, the per-session tokens, the
//! connection limit and the socket's lifetime.
#![allow(clippy::unwrap_used)]

mod support;

use std::os::unix::fs::PermissionsExt;

use dune_daemon::config::ServiceConfig;
use serde_json::json;
use support::mcp_env::{Wire, env_with_services, idle_session, says, token_of};
use support::sessions_env::*;
use support::worktree_env::{project, started, worktree_start};

const DUNE: &str = env!("CARGO_BIN_EXE_dune");

#[tokio::test]
async fn the_session_new_carries_the_dune_mcp_server() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let texts = says(&mut env, &id, "mcp-servers").await;

    assert!(
        texts.contains(&format!("mcp: dune {DUNE} mcp")),
        "{texts:?}"
    );
}

#[tokio::test]
async fn an_agent_searches_its_project_through_dune_mcp() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;

    std::fs::write(env.root.path().join("alpha/README.md"), "hello\n").unwrap();

    let id = started(&mut env.client, start_command(Some("hi"), Some(&alpha)))
        .await
        .id;

    turn_end(&mut env.client).await;

    let texts = says(&mut env, &id, r#"mcp search {"pattern":"hello"}"#).await;

    assert!(
        texts.iter().any(|text| text.contains("README.md:1:hello")),
        "{texts:?}"
    );
}

#[tokio::test]
async fn an_mcp_connection_with_a_bad_token_is_refused() {
    let env = env().await;
    let mut wire = Wire::connect(&env.server.mcp_socket).await;
    let answer = wire.hello(&"0".repeat(64)).await;

    assert_eq!(answer["ok"], false);
    assert_eq!(answer["error"], "forbidden");
    assert!(wire.read().await.is_none(), "the daemon closes");
}

#[tokio::test]
async fn a_good_token_calls_the_daemon_tools() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let token = token_of(&says(&mut env, &id, "mcp-env").await);

    assert_eq!(token.len(), 64);

    let mut wire = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(wire.hello(&token).await["ok"], true);

    wire.send(&json!({"id": 7, "tool": "env_build", "args": {}}))
        .await;

    let reply = wire.read().await.unwrap();

    assert_eq!(reply["id"], 7);
    assert_eq!(reply["ok"], false);
    assert_eq!(
        reply["text"],
        "env_build needs a project: this session has none"
    );

    wire.send(&json!({"id": 8, "tool": "nope", "args": {}}))
        .await;

    let reply = wire.read().await.unwrap();

    assert_eq!(reply["id"], 8);
    assert_eq!(reply["ok"], false);
}

#[tokio::test]
async fn a_reopened_session_gets_a_new_token_and_the_old_one_is_refused() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let first = token_of(&says(&mut env, &id, "mcp-env").await);

    close(&mut env.client, &id).await;

    // A prompt reopens the closed session: a new agent, a new token. Its first turn carries
    // the instructions again.
    prompt(&mut env.client, &id, "hi").await;
    turn_end(&mut env.client).await;
    prompt(&mut env.client, &id, "mcp-env").await;
    turn_end(&mut env.client).await;

    let second = token_of(&agent_texts(&transcript(&mut env.client, &id).await));

    assert_ne!(first, second);

    let mut old = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(old.hello(&first).await["error"], "forbidden");

    let mut new = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(new.hello(&second).await["ok"], true);
}

#[tokio::test]
async fn closing_a_session_ends_its_token() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let token = token_of(&says(&mut env, &id, "mcp-env").await);

    close(&mut env.client, &id).await;

    let mut wire = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(wire.hello(&token).await["error"], "forbidden");
}

#[tokio::test]
async fn a_restart_re_attaches_with_the_same_token() {
    let mut env = env().await;
    let id = idle_session(&mut env).await;
    let token = token_of(&says(&mut env, &id, "mcp-env").await);
    let env = env.restart().await;
    let mut wire = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(wire.hello(&token).await["ok"], true);
}

#[tokio::test]
async fn work_sync_reaches_the_worktree_base() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(
        &mut env.client,
        worktree_start(Some(&alpha), None, Some("hi")),
    )
    .await;

    turn_end(&mut env.client).await;

    let texts = says(&mut env, &session.id, "mcp work_sync {}").await;

    assert!(
        texts.iter().any(|text| text.contains("already up to date")),
        "{texts:?}"
    );
}

#[tokio::test]
async fn the_socket_is_group_writable_and_goes_with_a_clean_shutdown() {
    let mut env = env().await;
    let socket = env.server.mcp_socket.clone();

    assert_eq!(
        std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777,
        0o660
    );

    env.server.shut_down().await;

    assert!(!socket.exists(), "the socket outlives the daemon");
}

#[tokio::test]
async fn a_stale_socket_is_replaced_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mcp.sock");
    let stale = std::os::unix::net::UnixListener::bind(&path).unwrap();

    drop(stale);

    let services = ServiceConfig {
        mcp_socket: Some(path.clone()),
        ..support::test_services()
    };
    let env = env_with_services(services).await;
    let mut wire = Wire::connect(&path).await;

    assert_eq!(wire.hello("x").await["error"], "forbidden");
    drop(env);
}
