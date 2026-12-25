//! `dune acp fake` as a real process, alone and behind a holder and the async client.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use dune_acp::client::{AcpClient, AcpEvent};
use dune_acp::hold::{HoldArgs, HoldConfig};
use serde_json::{Value, json};

const LIMIT: Duration = Duration::from_secs(20);

fn dune() -> &'static str {
    env!("CARGO_BIN_EXE_dune")
}

fn spawn_fake() -> Child {
    Command::new(dune())
        .args(["acp", "fake"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn crash_exits_with_status_3_and_boom_on_stderr() {
    let mut child = spawn_fake();
    let mut stdin = child.stdin.take().unwrap();

    for (id, method, params) in [
        (1, "initialize", json!({"protocolVersion": 1})),
        (2, "session/new", json!({"cwd": "/tmp"})),
        (
            3,
            "session/prompt",
            json!({"sessionId": "fake-1", "prompt": [{"type": "text", "text": "crash"}]}),
        ),
    ] {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});

        writeln!(stdin, "{line}").unwrap();
    }

    let output = child.wait_with_output().unwrap();

    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("boom"));
}

#[test]
fn the_log_goes_to_stderr_so_stdout_stays_pure_acp() {
    let mut child = Command::new(dune())
        .args(["acp", "fake"])
        .env("RUST_LOG", "info")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();

    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize"}}"#).unwrap();
    drop(stdin);

    let output = child.wait_with_output().unwrap();

    assert!(String::from_utf8_lossy(&output.stderr).contains("adapter starting"));

    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let message: Value = serde_json::from_str(line).unwrap();

        assert_eq!(message["jsonrpc"], "2.0", "{line}");
    }
}

#[test]
fn claude_and_codex_are_not_implemented_yet() {
    for engine in ["claude", "codex"] {
        let output = Command::new(dune())
            .args(["acp", engine])
            .stdin(Stdio::null())
            .output()
            .unwrap();

        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("not implemented yet"));
    }
}

fn start_holder(dir: &Path) -> std::thread::JoinHandle<()> {
    let args = HoldArgs {
        session: "s1".to_owned(),
        dir: dir.to_owned(),
        cwd: dir.to_owned(),
        program: dune().to_owned(),
        args: vec!["acp".to_owned(), "fake".to_owned()],
    };

    let config = HoldConfig {
        journal_cap: 1 << 20,
        idle_ttl: Duration::from_secs(60),
        grace: Duration::from_secs(5),
        client_uid: None,
    };

    let handle = std::thread::spawn(move || {
        let _ = dune_acp::hold::run_with(args, &config);
    });

    let sock = dir.join("hold.sock");
    let end = Instant::now() + LIMIT;

    while std::os::unix::net::UnixStream::connect(&sock).is_err() {
        assert!(Instant::now() < end, "holder never listened");
        std::thread::sleep(Duration::from_millis(20));
    }

    handle
}

#[tokio::test(flavor = "multi_thread")]
async fn the_async_client_runs_a_turn_against_the_fake_agent_behind_a_holder() {
    let dir = tempfile::tempdir().unwrap();
    let holder = start_holder(dir.path());
    let (client, mut events, _hello) = AcpClient::attach(&dir.path().join("hold.sock"), 0)
        .await
        .unwrap();

    let session = client
        .open_session(
            Path::new("/work"),
            vec![],
            json!({"instructions": "Agent-used: Pearl <p:1>"}),
            LIMIT,
        )
        .await
        .unwrap();

    let reply = client
        .prompt(
            &session,
            vec![json!({"type": "text", "text": "hi"})],
            json!({}),
        )
        .await
        .unwrap()
        .unwrap();

    let mut updates = Vec::new();

    while let Ok(Some(event)) =
        tokio::time::timeout(Duration::from_millis(300), events.recv()).await
    {
        if let AcpEvent::Update(update) = event {
            updates.push(update["update"].clone());
        }
    }

    let kinds: Vec<_> = updates
        .iter()
        .map(|update| update["sessionUpdate"].as_str().unwrap().to_owned())
        .collect();

    assert_eq!(reply["stopReason"], "end_turn");
    assert_eq!(
        kinds,
        [
            "session_info_update",
            "agent_message_chunk",
            "tool_call",
            "tool_call_update"
        ]
    );
    client.kill();
    holder.join().unwrap();
}
