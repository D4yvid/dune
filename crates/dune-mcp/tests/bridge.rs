//! The bridge to the daemon, against a test socket server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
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

/// Accepts one connection, accepts any token, and reads the first call.
fn accept_and_read_one_call(
    listener: &UnixListener,
) -> (BufReader<UnixStream>, UnixStream, String) {
    let (stream, _) = listener.accept().unwrap();
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();

    reader.read_line(&mut line).unwrap();
    writeln!(writer, "{}", json!({"ok": true, "session": "s_1"})).unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();

    (reader, writer, line)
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
fn a_refused_token_is_an_error_with_the_daemons_reason() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let server = stand_in(&socket, "secret", "unused");
    let refused = Bridge::connect(&socket, "wrong");

    server.join().unwrap();
    let message = refused.err().expect("the token is refused").to_string();

    assert!(message.contains("forbidden"), "{message}");
}

#[test]
fn without_a_bridge_env_build_is_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let (error, text) = call(context(dir.path()), "env_build", json!({}));

    assert!(error);
    assert_eq!(
        text,
        "this session has no usable connection to the daemon (see the server log)"
    );
}

#[test]
fn a_daemon_error_reply_is_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (_reader, mut writer, line) = accept_and_read_one_call(&listener);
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

#[test]
fn a_call_the_daemon_never_answers_times_out_as_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (mut reader, _writer, _line) = accept_and_read_one_call(&listener);
        // Hold the connection open, silent, until the client gives up and hangs up.
        let _ = reader.read_line(&mut String::new());
    });
    let mut bridge = Bridge::connect(&socket, "t").unwrap();

    bridge.set_call_timeout(std::time::Duration::from_millis(200));
    let first = bridge.call("env_build", json!({})).unwrap_err();
    let second = bridge.call("env_build", json!({})).unwrap_err();

    drop(bridge);
    server.join().unwrap();

    assert!(first.contains("timed out"), "{first}");
    assert!(second.contains("lost"), "{second}");
}
