//! The bridge to the daemon, against a test socket server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::thread::JoinHandle;

use dune_mcp::Bridge;
use serde_json::{Value, json};
use support::{bridge_context, call, context};

/// Accepts one connection, checks the token and answers one tool call.
fn stand_in(socket: &Path, token: &'static str, answer: &'static str) -> JoinHandle<Vec<Value>> {
    let listener = UnixListener::bind(socket).unwrap();

    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut seen = Vec::new();
        let mut line = String::new();

        reader.read_line(&mut line).unwrap();
        let hello: Value = serde_json::from_str(&line).unwrap();

        seen.push(hello.clone());

        if hello["token"] != token {
            let refused = json!({"ok": false, "error": "forbidden", "message": "bad token"});

            writeln!(writer, "{refused}").unwrap();

            return seen;
        }
        writeln!(writer, "{}", json!({"ok": true, "session": "s_1"})).unwrap();
        line.clear();

        if reader.read_line(&mut line).unwrap() > 0 {
            let request: Value = serde_json::from_str(&line).unwrap();
            let reply = json!({"id": request["id"], "ok": true, "text": answer});

            seen.push(request);
            writeln!(writer, "{reply}").unwrap();
        }

        seen
    })
}

#[test]
fn env_build_goes_to_the_daemon_with_the_token() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let server = stand_in(&socket, "secret", "built /nix/store/x");
    let bridge = Bridge::connect(&socket, "secret").unwrap();
    let (error, text) = call(bridge_context(dir.path(), bridge), "env_build", json!({}));
    let seen = server.join().unwrap();

    assert!(!error, "{text}");
    assert_eq!(text, "built /nix/store/x");
    assert_eq!(seen[0], json!({"v": 1, "token": "secret"}));
    assert_eq!(seen[1]["tool"], "env_build");
    assert_eq!(seen[1]["args"], json!({}));
}

#[test]
fn a_refused_token_makes_bridge_tools_errors() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let server = stand_in(&socket, "secret", "unused");
    let refused = Bridge::connect(&socket, "wrong");

    server.join().unwrap();
    let message = refused.err().expect("the token is refused").to_string();

    assert!(message.contains("forbidden"), "{message}");

    let (error, text) = call(context(dir.path()), "env_build", json!({}));

    assert!(error);
    assert!(text.contains("no connection"), "{text}");
}

#[test]
fn without_a_bridge_env_build_is_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let (error, text) = call(context(dir.path()), "env_build", json!({}));

    assert!(error);
    assert_eq!(
        text,
        "env_build needs the dune daemon, and this session has no connection to it"
    );
}

#[test]
fn a_daemon_error_reply_is_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();

        reader.read_line(&mut line).unwrap();
        writeln!(writer, "{}", json!({"ok": true, "session": "s_1"})).unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        let id = serde_json::from_str::<Value>(&line).unwrap()["id"].clone();

        writeln!(
            writer,
            "{}",
            json!({"id": id, "ok": false, "text": "no nix"})
        )
        .unwrap();
    });
    let bridge = Bridge::connect(&socket, "t").unwrap();
    let (error, text) = call(bridge_context(dir.path(), bridge), "env_build", json!({}));

    server.join().unwrap();

    assert!(error);
    assert_eq!(text, "no nix");
}
