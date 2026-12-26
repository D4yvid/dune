//! `dune mcp` speaks MCP on stdio in the current directory.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn dune_mcp_answers_initialize_and_reads_the_work_dir() {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .arg("mcp")
        .current_dir(dir.path())
        .env_remove("DUNE_MCP_SOCKET")
        .env_remove("DUNE_MCP_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();

    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize"}}"#).unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"read_range","arguments":{{"path":"a.txt"}}}}}}"#
    )
    .unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();

    assert!(
        lines[0].contains(r#""protocolVersion":"2025-06-18""#),
        "{text}"
    );
    assert!(lines[1].contains(r"1\thello"), "{text}");
}
