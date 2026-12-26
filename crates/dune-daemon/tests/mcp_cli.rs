//! `dune mcp` speaks MCP on stdio in the current directory.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Runs `dune mcp` in `dir` with an empty `HOME`, feeds it the request lines, and waits.
fn run_mcp(dir: &Path, env: &[(&str, &Path)], requests: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));

    command
        .arg("mcp")
        .current_dir(dir)
        .env("HOME", home.path())
        .env_remove("DUNE_MCP_SOCKET")
        .env_remove("DUNE_MCP_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (name, value) in env {
        command.env(name, value);
    }

    let mut child = command.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();

    for request in requests {
        writeln!(stdin, "{request}").unwrap();
    }

    drop(stdin);

    child.wait_with_output().unwrap()
}

#[test]
fn dune_mcp_answers_initialize_and_reads_the_work_dir() {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    let output = run_mcp(
        dir.path(),
        &[],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"read_range","arguments":{"path":"a.txt"}}}"#,
        ],
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();

    assert!(
        lines[0].contains(r#""protocolVersion":"2025-06-18""#),
        "{text}"
    );
    assert!(lines[1].contains(r"1\thello"), "{text}");
}

#[test]
fn a_refused_token_leaves_env_build_a_tool_error_and_logs_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut line = String::new();

        BufReader::new(stream).read_line(&mut line).unwrap();
        writeln!(
            writer,
            r#"{{"ok":false,"error":"forbidden","message":"unknown token"}}"#
        )
        .unwrap();

        line
    });
    let work = tempfile::tempdir().unwrap();
    let output = run_mcp(
        work.path(),
        &[
            ("DUNE_MCP_SOCKET", &socket),
            ("DUNE_MCP_TOKEN", Path::new("wrong")),
        ],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"env_build","arguments":{}}}"#,
        ],
    );
    let hello = daemon.join().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let log = String::from_utf8(output.stderr).unwrap();

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&hello).unwrap(),
        serde_json::json!({"v": 1, "token": "wrong"})
    );
    assert!(text.contains(r#""isError":true"#), "{text}");
    assert!(
        text.contains("no usable connection to the daemon (see the server log)"),
        "{text}"
    );
    assert!(log.contains("forbidden: unknown token"), "{log}");
    assert!(!log.contains("wrong"), "the token is never logged: {log}");
}
