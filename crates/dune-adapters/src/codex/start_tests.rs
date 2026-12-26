//! How `Codex::run` ends when the app-server dies during the setup.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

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

/// A fifo at `path`.
fn fifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();

    assert!(made.success());
}

#[test]
fn an_app_server_that_refuses_the_setup_and_exits_reports_its_exit() {
    let dir = tempfile::tempdir().unwrap();
    let (exited, hold) = (dir.path().join("exited"), dir.path().join("hold"));

    fifo(&exited);
    fifo(&hold);

    // The app-server exits first; a helper that shares its stdout sees that (EOF on `exited`),
    // then answers `initialize` with an error and keeps the stdout open until `hold` is
    // written. No clock decides the order: the setup wakes on the error, the app-server is
    // already gone, and the reader sees EOF only once the test releases the helper.
    let error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"bad credentials"}}"#;
    let (exited, hold) = (exited.display(), hold.display());
    let script = format!(
        "read -r line\n( read -r x < '{exited}'; echo '{error}'; read -r x < '{hold}' ) &\n\
         exec 3> '{exited}'\nexit 5"
    );

    let child = app_server(&script);
    let proc_dir = PathBuf::from(format!("/proc/{}", child.id()));
    let hold = dir.path().join("hold");

    // Released once the app-server is reaped: by the setup's own look at it, or, unfixed, by
    // the drop that takes its exit for the adapter's stop.
    let release = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(15);

        while proc_dir.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }

        std::fs::write(hold, "\n").unwrap();
    });

    let (failed, status) = setup_against(child);

    release.join().unwrap();
    assert!(failed);
    assert_eq!(
        status,
        Some(5),
        "the engine's exit after refusing the setup was never reported"
    );
}
