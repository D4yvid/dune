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
    let script = "exec 0<&-\necho ready >&2\nsleep 0.5\nexit 5";
    let mut child = Command::new("/bin/sh")
        .args(["-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut ready = String::new();

    BufReader::new(child.stderr.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready.trim(), "ready");

    child
}

#[test]
fn an_app_server_that_dies_during_the_setup_reports_its_exit() {
    let (sender, statuses) = channel();
    let on_exit: EngineExit = Arc::new(move |status| {
        sender.send(status).ok();
    });

    let folder = std::env::temp_dir();
    let acp = AcpOut::new(std::io::sink());
    let child = closed_stdin_app_server();
    let started = Codex::run(
        acp,
        "codex-1",
        child,
        &folder,
        Some(on_exit),
        &Choice::default(),
    );

    assert!(started.is_err());
    assert_eq!(
        statuses.recv_timeout(Duration::from_secs(15)),
        Ok(5),
        "the engine's exit during the setup was never reported"
    );
}
