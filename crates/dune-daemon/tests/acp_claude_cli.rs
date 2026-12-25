//! `dune acp claude` as a real process: how it ends when Claude Code is missing or exits.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

use serde_json::json;

fn dune() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));

    command
        .args(["acp", "claude"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    command
}

#[test]
fn a_missing_claude_binary_exits_127_with_the_not_found_line() {
    let empty = tempfile::tempdir().unwrap();
    let output = dune()
        .env("PATH", empty.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(127));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .last()
            .unwrap(),
        "dune-adapter: not found: claude-code"
    );
}

#[test]
fn the_adapter_exits_with_claude_when_claude_exits() {
    let dir = tempfile::tempdir().unwrap();
    let claude = dir.path().join("claude");

    fs::write(
        &claude,
        "#!/bin/sh\necho 'claude: bad credentials' >&2\nexit 5\n",
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();

    let mut child = dune()
        .env("PATH", dir.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();

    for (id, method) in [(1, "initialize"), (2, "session/new")] {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"cwd": "/tmp"}});

        writeln!(stdin, "{line}").unwrap();
    }

    // stdin stays open: only Claude's exit can end the adapter.
    let output = child.wait_with_output().unwrap();

    drop(stdin);

    assert_eq!(output.status.code(), Some(5));
    assert!(String::from_utf8_lossy(&output.stderr).contains("claude: bad credentials"));
}
