//! The fake agent's MCP words: what it got in `session/new`, and a real stdio round trip.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};
use support::{chunks, start};

/// A `/bin/sh` MCP server that answers `initialize`, then one `tools/call`.
const SERVER: &str = r#"read init
echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"t","version":"1"}}}'
read initialized
read call
case "$call" in
  *'"name":"boom"'*) echo '{"jsonrpc":"2.0","id":2,"result":{"isError":true,"content":[{"type":"text","text":"it broke"}]}}' ;;
  *) echo '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"pong '"$TOKEN_SEEN"'"}]}}' ;;
esac
"#;

fn servers(command: &str, args: &[&str]) -> Value {
    json!([
        {"name": "dune", "command": command, "args": args,
         "env": [{"name": "TOKEN_SEEN", "value": "abc"}]},
        {"name": "second", "command": "other", "args": []},
    ])
}

fn chunk_texts(agent: &mut support::Agent, session: &str, prompt: &str) -> Vec<String> {
    let (messages, _) = agent.turn(session, prompt);

    chunks(&messages)
}

fn open(agent: &mut support::Agent, servers: &Value) -> String {
    let (_, reply) = agent.open_servers("/work", &json!({}), servers);

    reply["result"]["sessionId"].as_str().unwrap().to_owned()
}

#[test]
fn the_fake_echoes_its_mcp_servers() {
    let mut agent = start();
    let session = open(&mut agent, &servers("/usr/bin/dune", &["mcp", "--x"]));
    let _token = agent.next_update();

    assert_eq!(
        chunk_texts(&mut agent, &session, "mcp-servers"),
        ["mcp: dune /usr/bin/dune mcp --x", "mcp: second other "]
    );
}

#[test]
fn the_fake_echoes_its_mcp_env() {
    let mut agent = start();
    let session = open(&mut agent, &servers("/usr/bin/dune", &[]));
    let _token = agent.next_update();

    assert_eq!(
        chunk_texts(&mut agent, &session, "mcp-env"),
        ["mcp-env: TOKEN_SEEN=abc"]
    );
}

#[test]
fn the_fake_calls_an_mcp_tool() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("server.sh");

    std::fs::write(&script, SERVER).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut agent = start();
    let session = open(&mut agent, &servers("/bin/sh", &[script.to_str().unwrap()]));
    let _token = agent.next_update();

    assert_eq!(
        chunk_texts(&mut agent, &session, r#"mcp ping {"a":1}"#),
        ["mcp: pong abc"]
    );

    let mut again = start();
    let session = open(&mut again, &servers("/bin/sh", &[script.to_str().unwrap()]));
    let _token = again.next_update();

    assert_eq!(
        chunk_texts(&mut again, &session, "mcp boom {}"),
        ["mcp error: it broke"]
    );
}

fn run_script(script: &str, timeout_ms: &str) -> Vec<String> {
    let servers = json!([{"name": "s", "command": "/bin/sh", "args": ["-c", script],
        "env": [{"name": "DUNE_FAKE_MCP_TIMEOUT_MS", "value": timeout_ms}]}]);
    let mut agent = start();
    let session = open(&mut agent, &servers);
    let _token = agent.next_update();

    chunk_texts(&mut agent, &session, "mcp ping {}")
}

#[test]
fn a_silent_mcp_server_times_out() {
    assert_eq!(run_script("exec sleep 30", "300"), ["mcp error: timeout"]);
}

#[test]
fn an_endless_mcp_line_is_refused() {
    let script = "head -c 3000000 /dev/zero | tr '\\0' a; exec sleep 30";

    assert_eq!(run_script(script, "20000"), ["mcp error: line too long"]);
}
