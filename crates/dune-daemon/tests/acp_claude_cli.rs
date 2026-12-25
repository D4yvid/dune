//! `dune acp claude` as a real process: how it ends when Claude Code is missing or exits.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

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

/// `dune acp claude` with a fake `claude` that runs `script`.
fn adapter_with(dir: &Path, script: &str) -> Child {
    let claude = dir.join("claude");

    fs::write(&claude, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();

    dune()
        .env("PATH", dir)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn the_adapter_exits_with_claude_when_claude_exits() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = adapter_with(dir.path(), "echo 'claude: bad credentials' >&2\nexit 5");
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

#[test]
fn a_claude_that_closes_stdout_but_lingers_fails_the_prompt_and_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    // Builtins only (PATH holds just the fake): the child itself lingers with stdout closed,
    // reading stdin until it is killed.
    let mut child = adapter_with(dir.path(), "exec >&-\nwhile read -r line; do :; done");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (sender, lines) = channel();

    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let started = Instant::now();
    let prompt = json!({"sessionId": "claude-1", "prompt": [{"type": "text", "text": "hi"}]});

    for (id, method, params) in [
        (1, "initialize", json!({})),
        (2, "session/new", json!({"cwd": "/tmp"})),
        (3, "session/prompt", prompt),
    ] {
        // The prompt comes after Claude closed its stdout.
        if id == 3 {
            std::thread::sleep(Duration::from_millis(300));
        }

        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});

        writeln!(stdin, "{line}").unwrap();
    }

    let reply = loop {
        let line = lines
            .recv_timeout(Duration::from_secs(15))
            .expect("the prompt was never answered");

        let message: serde_json::Value = serde_json::from_str(&line).unwrap();

        if message["id"] == 3 {
            break message;
        }
    };

    assert_eq!(reply["error"]["message"], "claude exited");

    let deadline = Instant::now() + Duration::from_secs(15);

    while child.try_wait().unwrap().is_none() {
        assert!(
            Instant::now() < deadline,
            "the adapter wedged on a lingering claude"
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    drop(stdin);
    assert!(started.elapsed() < Duration::from_secs(15));
}
