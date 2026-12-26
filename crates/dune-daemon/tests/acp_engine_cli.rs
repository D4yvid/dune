//! `dune acp claude|codex` as a real process: how it ends when the engine is missing or exits.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use serde_json::json;

fn dune(engine: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));

    command
        .args(["acp", engine])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    command
}

/// `dune acp <engine>` with no engine on `PATH`: status 127 and the not-found line.
fn missing(engine: &str, line: &str) {
    let empty = tempfile::tempdir().unwrap();
    let output = dune(engine)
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
        line
    );
}

#[test]
fn a_missing_claude_binary_exits_127_with_the_not_found_line() {
    missing("claude", "dune-adapter: not found: claude-code");
}

#[test]
fn a_missing_codex_binary_exits_127_with_the_not_found_line() {
    missing("codex", "dune-adapter: not found: codex");
}

/// A `dune acp` process leading its own process group. When the test ends, however it ends, the
/// group is killed and only then the adapter reaped: a failed or timed-out test leaves no adapter
/// behind, nor the engine it started, and the unreaped leader keeps the group id from reuse.
struct Adapter {
    child: Child,
    reaped: bool,
}

impl Adapter {
    /// Kills the group, then reaps the adapter: its exit status, `None` when it cannot be read.
    fn reap(&mut self) -> Option<ExitStatus> {
        dune_acp::process::kill_group(self.child.id()).ok();
        self.reaped = true;

        self.child.wait().ok()
    }

    /// Whether the adapter exits within `limit`. It is watched, not reaped.
    fn exits_within(&self, limit: Duration) -> bool {
        let pid = self.child.id();
        let (sender, exited) = channel();

        std::thread::spawn(move || {
            let waited = dune_acp::process::wait_exited_without_reaping(pid);

            sender.send(waited.is_ok()).ok();
        });

        exited.recv_timeout(limit) == Ok(true)
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        // Nothing here may panic: a drop while a failed test unwinds would abort the binary.
        if !self.reaped {
            self.reap();
        }
    }
}

/// How long an adapter may take to exit once its engine is gone.
const EXIT_LIMIT: Duration = Duration::from_secs(30);

/// `dune acp <engine>` with a fake engine binary that runs `script`.
fn adapter_with(engine: &str, dir: &Path, script: &str) -> Adapter {
    let binary = dir.join(engine);

    fs::write(&binary, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();

    let child = dune(engine)
        .env("PATH", dir)
        .stdin(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();

    Adapter {
        child,
        reaped: false,
    }
}

/// An engine that fails at start: the adapter ends with its status and its stderr.
fn exits_with(engine: &str) {
    let dir = tempfile::tempdir().unwrap();
    let script = format!("echo '{engine}: bad credentials' >&2\nexit 5");
    let mut adapter = adapter_with(engine, dir.path(), &script);
    let mut stdin = adapter.child.stdin.take().unwrap();
    let mut stderr = adapter.child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut errors = String::new();

        stderr.read_to_string(&mut errors).ok();

        errors
    });

    for (id, method) in [(1, "initialize"), (2, "session/new")] {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"cwd": "/tmp"}});

        writeln!(stdin, "{line}").unwrap();
    }

    // stdin stays open: only the engine's exit can end the adapter.
    assert!(
        adapter.exits_within(EXIT_LIMIT),
        "dune acp {engine} still runs {EXIT_LIMIT:?} after its engine exited"
    );
    drop(stdin);
    assert_eq!(adapter.reap().and_then(|status| status.code()), Some(5));
    let errors = errors.join().unwrap();

    assert!(errors.contains(&format!("{engine}: bad credentials")));
}

#[test]
fn the_adapter_exits_with_claude_when_claude_exits() {
    exits_with("claude");
}

#[test]
fn the_adapter_exits_with_codex_when_codex_exits() {
    exits_with("codex");
}

#[test]
fn a_claude_that_closes_stdout_but_lingers_fails_the_prompt_and_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    // Builtins only (PATH holds just the fake): the child itself lingers with stdout closed,
    // reading stdin until it is killed.
    let mut adapter = adapter_with(
        "claude",
        dir.path(),
        "exec >&-\nwhile read -r line; do :; done",
    );

    let mut stdin = adapter.child.stdin.take().unwrap();
    let stdout = adapter.child.stdout.take().unwrap();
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

    assert!(
        adapter.exits_within(Duration::from_secs(15)),
        "the adapter wedged on a lingering claude"
    );
    drop(stdin);
    assert!(started.elapsed() < Duration::from_secs(15));
}

/// Whether the process `pid` still runs (a zombie does not).
fn runs(pid: &str) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|rest| !rest.starts_with(" Z"))
    })
}

#[test]
fn a_dropped_adapter_takes_its_engine_along() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("engine.pid");
    let never = dir.path().join("never");
    let made = Command::new("mkfifo").arg(&never).status().unwrap();

    assert!(made.success());

    // Builtins only, and it ignores its stdin: opening a fifo nobody writes blocks it, as the
    // same process that wrote its pid, until a kill ends it.
    let script = format!(
        "echo $$ > {}\nread -r line < {}",
        pid_file.display(),
        never.display()
    );

    let mut adapter = adapter_with("claude", dir.path(), &script);
    let mut stdin = adapter.child.stdin.take().unwrap();
    let new =
        json!({"jsonrpc": "2.0", "id": 1, "method": "session/new", "params": {"cwd": "/tmp"}});

    writeln!(stdin, "{new}").unwrap();

    let deadline = Instant::now() + Duration::from_secs(15);

    while fs::read_to_string(&pid_file).map_or(true, |pid| !pid.ends_with('\n')) {
        assert!(Instant::now() < deadline, "the engine never started");
        std::thread::sleep(Duration::from_millis(20));
    }

    let pid = fs::read_to_string(&pid_file).unwrap().trim().to_owned();

    assert!(runs(&pid));
    drop(adapter);

    let deadline = Instant::now() + Duration::from_secs(15);

    while runs(&pid) {
        assert!(
            Instant::now() < deadline,
            "the engine outlived its dropped adapter"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    drop(stdin);
}
