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

/// What a `dune client` run left behind.
struct Run {
    success: bool,
    lines: Vec<Value>,
    stderr: String,
}

/// Runs `dune client` against `url`, feeds it `input` and returns stdout's JSON lines.
async fn run_client(url: &str, token_file: &Path, extra: &[&str], input: &str) -> Vec<Value> {
    let run = run_any(url, token_file, extra, input).await;

    assert!(run.success, "{}", run.stderr);

    run.lines
}

async fn run_any(url: &str, token_file: &Path, extra: &[&str], input: &str) -> Run {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["client", "--url", url, "--token-file"])
        .arg(token_file)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();

    stdin.write_all(input.as_bytes()).await.unwrap();
    drop(stdin);

    let output = child.wait_with_output().await.unwrap();

    Run {
        success: output.status.success(),
        lines: String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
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

const PING: &str = "{\"kind\":\"ping\"}\n";

#[tokio::test]
async fn the_password_line_is_consumed_even_when_a_token_is_stored() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("token");

    run_client(
        &url,
        &token_file,
        &["--password-stdin"],
        &format!("{PASSWORD}\n{PING}"),
    )
    .await;

    // The password line is not read as a command, and never echoed.
    let run = run_any(
        &url,
        &token_file,
        &["--password-stdin"],
        &format!("{PASSWORD}\n{PING}"),
    )
    .await;

    assert!(run.success, "{}", run.stderr);
    assert_eq!(result_ids(&run.lines), ["c1"]);
    assert!(!run.stderr.contains(PASSWORD));
}

#[tokio::test]
async fn a_bad_line_is_reported_without_its_text_and_the_client_goes_on() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("token");
    let input = format!("{PASSWORD}\n{PING}hunter2 not json\n{PING}");

    let run = run_any(&url, &token_file, &["--password-stdin"], &input).await;

    assert!(!run.success);
    assert_eq!(result_ids(&run.lines), ["c1", "c2"]);
    assert!(
        run.stderr.contains("not a command (line 2)"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("hunter2"), "{}", run.stderr);
}

#[tokio::test]
async fn only_plain_http_urls_are_accepted() {
    let dir = tempfile::tempdir().unwrap();

    for url in ["https://127.0.0.1:1", "wss://127.0.0.1:1"] {
        let run = run_any(url, &dir.path().join("token"), &[], "").await;

        assert!(!run.success);
        assert!(run.stderr.contains("plain HTTP only"), "{}", run.stderr);
    }
}

#[tokio::test]
async fn an_existing_token_file_is_made_private() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("token");

    std::fs::write(&token_file, "").unwrap();
    std::fs::set_permissions(&token_file, std::fs::Permissions::from_mode(0o644)).unwrap();
    run_client(
        &url,
        &token_file,
        &["--password-stdin"],
        &format!("{PASSWORD}\n{PING}"),
    )
    .await;

    let mode = std::fs::metadata(&token_file).unwrap().permissions().mode();

    assert_eq!(mode & 0o777, 0o600);
}

#[tokio::test]
async fn a_rejected_token_falls_back_to_a_login_when_a_password_is_given() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("token");

    std::fs::write(&token_file, "stale-token\n").unwrap();

    let refused = run_any(&url, &token_file, &[], PING).await;

    assert!(!refused.success);
    assert!(
        refused.stderr.contains("--password-stdin"),
        "{}",
        refused.stderr
    );

    let lines = run_client(
        &url,
        &token_file,
        &["--password-stdin"],
        &format!("{PASSWORD}\n{PING}"),
    )
    .await;

    assert_eq!(result_ids(&lines), ["c1"]);
    assert_ne!(
        std::fs::read_to_string(&token_file).unwrap().trim(),
        "stale-token"
    );

    let again = run_client(&url, &token_file, &[], PING).await;

    assert_eq!(result_ids(&again), ["c1"]);
}

#[tokio::test]
async fn a_closed_stdout_ends_the_client_cleanly() {
    let server = start(false).await;
    let url = format!("http://{}", server.addr);
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["client", "--url", &url, "--password-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(dir.path())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();

    drop(child.stdout.take());
    stdin
        .write_all(format!("{PASSWORD}\n{PING}").as_bytes())
        .await
        .unwrap();
    drop(stdin);

    let output = child.wait_with_output().await.unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
