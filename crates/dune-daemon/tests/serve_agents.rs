//! `--launcher` and `--unsandboxed-agents` exclude each other by value, not by presence: an
//! environment variable set to `false` does not count.
#![allow(clippy::unwrap_used)]

use std::process::{Command, Stdio};
use std::time::Duration;

fn serve(dir: &std::path::Path, unsandboxed: &str) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["serve", "--listen", "127.0.0.1:0", "--data-dir"])
        .arg(dir)
        .env("DUNE_LAUNCHER", "/nonexistent/launcher.sock")
        .env("DUNE_MCP_SOCKET", dir.join("mcp.sock"))
        .env("DUNE_UNSANDBOXED_AGENTS", unsandboxed)
        .env_remove("DUNE_LISTEN")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn the_launcher_with_unsandboxed_agents_false_starts() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = serve(dir.path(), "false");

    std::thread::sleep(Duration::from_millis(800));

    let running = child.try_wait().unwrap().is_none();

    let _ = child.kill();
    let _ = child.wait();

    assert!(running, "dune serve exited");
}

#[test]
fn the_launcher_with_unsandboxed_agents_true_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let output = serve(dir.path(), "true").wait_with_output().unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--launcher"));
}

#[test]
fn the_launcher_mode_refuses_to_start_without_its_mcp_socket() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["serve", "--listen", "127.0.0.1:0", "--data-dir"])
        .arg(dir.path())
        .env("DUNE_LAUNCHER", "/nonexistent/launcher.sock")
        .env("DUNE_MCP_SOCKET", "/nonexistent/dir/mcp.sock")
        .env_remove("DUNE_UNSANDBOXED_AGENTS")
        .env_remove("DUNE_LISTEN")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("MCP socket"));
}
