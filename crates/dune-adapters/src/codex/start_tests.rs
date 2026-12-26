//! How `Codex::run` ends when the app-server dies during the setup.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use super::*;

/// An app-server that closed its stdin, so the first write fails at once, and that exits with
/// status 5 a little later, its stdout open until then.
fn closed_stdin_app_server() -> Child {
    let mut child = app_server("exec 0<&-\necho ready >&2\nsleep 0.5\nexit 5");
    let mut ready = String::new();

    BufReader::new(child.stderr.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready.trim(), "ready");

    child
}

/// An app-server running `script`, its stderr piped.
fn app_server(script: &str) -> Child {
    Command::new("/bin/sh")
        .args(["-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Runs the setup against `child`: whether it failed, and the exit status reported, if any.
fn setup_against(child: Child) -> (bool, Option<i32>) {
    let (sender, statuses) = channel();
    let on_exit: EngineExit = Arc::new(move |status| {
        sender.send(status).ok();
    });

    let folder = std::env::temp_dir();
    let acp = AcpOut::new(std::io::sink());
    let started = Codex::run(
        acp,
        "codex-1",
        child,
        &folder,
        Some(on_exit),
        &Choice::default(),
    );

    let status = statuses.recv_timeout(Duration::from_secs(15)).ok();

    (started.is_err(), status)
}

#[test]
fn an_app_server_that_dies_during_the_setup_reports_its_exit() {
    let (failed, status) = setup_against(closed_stdin_app_server());

    assert!(failed);
    assert_eq!(
        status,
        Some(5),
        "the engine's exit during the setup was never reported"
    );
}

#[test]
fn an_app_server_that_refuses_the_setup_and_exits_reports_its_exit() {
    // The error answer wakes the setup before the app-server exits and its stdout closes.
    let error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"bad credentials"}}"#;
    let child = app_server(&format!("read -r line\necho '{error}'\nsleep 0.1\nexit 5"));
    let (failed, status) = setup_against(child);

    assert!(failed);
    assert_eq!(
        status,
        Some(5),
        "the engine's exit after refusing the setup was never reported"
    );
}
