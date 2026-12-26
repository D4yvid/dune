//! How `Codex::run` ends when the app-server dies during the setup.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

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

/// The start time of the process `pid` (field 22 of its stat), `None` once it is reaped. A
/// reused pid has another start time: it is never taken for the process watched.
fn start_time(pid: &str) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;

    stat.rsplit(')')
        .next()?
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}

/// The helper process, as a pidfd: killed at the end of the test unless it is gone, so a test
/// that fails leaves no helper blocked on a fifo. A pidfd never names a reused pid.
struct Helper(Option<OwnedFd>);

impl Drop for Helper {
    fn drop(&mut self) {
        if let Some(pidfd) = &self.0 {
            // A helper that already exited answers ESRCH: nothing to do.
            pidfd_send_signal(pidfd, Signal::KILL).ok();
        }
    }
}

/// A pidfd for the pid in `file`, if the process runs.
fn pidfd_of(file: &Path) -> Option<OwnedFd> {
    let pid = std::fs::read_to_string(file).ok()?;
    let pid = Pid::from_raw(pid.trim().parse().ok()?)?;

    pidfd_open(pid, PidfdFlags::empty()).ok()
}

/// How long the release may take: past the reap's own wait, well before any other limit.
const RELEASE_LIMIT: Duration = Duration::from_secs(20);

/// Writes `hold` once the app-server `pid` that started at `started` is reaped (15 s at most),
/// and hands on the open fifo and the helper whose pid is in `helper_pid`. The fifo is opened
/// read-write, which never blocks: the write lands even if the helper never opens it.
fn release(
    pid: String,
    started: String,
    hold: PathBuf,
    helper_pid: PathBuf,
) -> Receiver<(File, Helper)> {
    let (sender, released) = channel();

    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(15);

        while start_time(&pid).as_ref() == Some(&started) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }

        // Before `hold` is written: the helper waits on it, so it still runs and its pid is its
        // own when the pidfd is opened.
        let helper = Helper(pidfd_of(&helper_pid));

        let mut fifo = OpenOptions::new()
            .read(true)
            .write(true)
            .open(hold)
            .unwrap();

        fifo.write_all(b"\n").unwrap();
        sender.send((fifo, helper)).ok();
    });

    released
}

#[test]
fn an_app_server_that_refuses_the_setup_and_exits_reports_its_exit() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);

    fifo(&path("exited"));
    fifo(&path("hold"));

    // The app-server exits first; a helper that shares its stdout sees that (EOF on `exited`),
    // then answers `initialize` with an error and keeps the stdout open until `hold` is
    // written. No clock decides the order: the setup wakes on the error, the app-server is
    // already gone, and the reader sees EOF only once the test releases the helper.
    let error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"bad credentials"}}"#;
    let (exited, hold) = (path("exited"), path("hold"));
    let (exited, hold, helper) = (exited.display(), hold.display(), path("helper.pid"));
    let script = format!(
        "read -r line\n( read -r x < '{exited}'; echo '{error}'; read -r x < '{hold}' ) &\n\
         echo $! > '{}'\nexec 3> '{exited}'\nexit 5",
        helper.display()
    );

    let child = app_server(&script);
    let pid = child.id().to_string();
    let started = start_time(&pid).unwrap();

    // Released once the app-server is reaped: by the setup's own look at it, or, unfixed, by
    // the drop that takes its exit for the adapter's stop.
    let released = release(pid, started, path("hold"), helper);
    let (failed, status) = setup_against(child);
    let (_hold, _helper) = released
        .recv_timeout(RELEASE_LIMIT)
        .expect("the helper was never released");

    assert!(failed);
    assert_eq!(
        status,
        Some(5),
        "the engine's exit after refusing the setup was never reported"
    );
}
