//! `dune client` as a real process against a test daemon: login, token reuse, commands in, events
//! out.
#![allow(clippy::unwrap_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Stdio;

use serde_json::Value;
use support::{PASSWORD, start};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Runs `dune client` against `url`, feeds it `input` and returns stdout's JSON lines.
async fn run_client(url: &str, token_file: &Path, extra: &[&str], input: &str) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["client", "--url", url, "--token-file"])
        .arg(token_file)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();

    stdin.write_all(input.as_bytes()).await.unwrap();
    drop(stdin);

    let output = child.wait_with_output().await.unwrap();

    assert!(output.status.success(), "{:?}", output.status);

    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn result_ids(lines: &[Value]) -> Vec<&str> {
    lines
        .iter()
        .filter(|line| line["type"] == "result")
        .filter_map(|line| line["data"]["id"].as_str())
        .collect()
}

#[tokio::test]
async fn the_client_logs_in_sends_commands_and_prints_events() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("token");
    let commands = "{\"kind\":\"ping\"}\n{\"kind\":\"project.list\"}\n";

    let lines = run_client(
        &url,
        &token_file,
        &["--password-stdin"],
        &format!("{PASSWORD}\n{commands}"),
    )
    .await;

    assert_eq!(lines[0]["type"], "welcome");
    assert_eq!(result_ids(&lines), ["c1", "c2"]);
    assert_eq!(
        std::fs::metadata(&token_file).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // The stored token is reused: no password needed the second time.
    let again = run_client(&url, &token_file, &[], "{\"kind\":\"ping\"}\n").await;

    assert_eq!(result_ids(&again), ["c1"]);
}
