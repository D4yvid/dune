//! Test helpers: run a holder in-process and talk to it over its socket.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dune_acp::client::AcpEvent;
use dune_acp::hold::{HoldArgs, HoldConfig, HoldError};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

pub struct Holder {
    pub dir: tempfile::TempDir,
    pub sock: PathBuf,
    pub thread: JoinHandle<Result<(), HoldError>>,
}

pub fn config() -> HoldConfig {
    HoldConfig {
        journal_cap: 1 << 20,
        idle_ttl: Duration::from_secs(60),
        grace: Duration::from_secs(5),
        client_uid: None,
    }
}

pub fn sh(script: &str) -> (String, Vec<String>) {
    (
        "/bin/sh".to_owned(),
        vec!["-c".to_owned(), script.to_owned()],
    )
}

pub fn start(script: &str, config: HoldConfig) -> Holder {
    let dir = tempfile::tempdir().unwrap();

    start_in(dir, script, config)
}

pub fn start_in(dir: tempfile::TempDir, script: &str, config: HoldConfig) -> Holder {
    let (program, args) = sh(script);
    let hold = HoldArgs {
        session: "s1".to_owned(),
        dir: dir.path().to_owned(),
        cwd: dir.path().to_owned(),
        program,
        args,
    };

    let sock = dir.path().join("hold.sock");
    let thread = std::thread::spawn(move || dune_acp::hold::run_with(hold, &config));
    let end = Instant::now() + Duration::from_secs(10);

    while UnixStream::connect(&sock).is_err() {
        assert!(!thread.is_finished(), "holder exited before listening");
        assert!(Instant::now() < end, "holder never listened");
        std::thread::sleep(Duration::from_millis(10));
    }

    Holder { dir, sock, thread }
}

pub struct Conn {
    pub reader: BufReader<UnixStream>,
    pub writer: UnixStream,
}

pub fn attach_line(sock: &Path, first: &str) -> Conn {
    let writer = UnixStream::connect(sock).unwrap();

    writer
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut conn = Conn {
        reader: BufReader::new(writer.try_clone().unwrap()),
        writer,
    };

    writeln!(conn.writer, "{first}").unwrap();

    conn
}

pub fn attach(sock: &Path, from: u64) -> Conn {
    attach_line(
        sock,
        &json!({"dune_hold": "attach", "v": 1, "from": from}).to_string(),
    )
}

/// Attaches to an agent whose first line is its own pid.
pub fn attach_for_pid(sock: &Path) -> (Conn, i32) {
    let mut conn = attach(sock, 0);

    conn.expect();

    let pid = conn.expect()["line"].as_str().unwrap().parse().unwrap();

    (conn, pid)
}

impl Conn {
    pub fn frame(&mut self) -> Option<Value> {
        let mut line = String::new();

        match self.reader.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(line.trim()).unwrap()),
        }
    }

    pub fn expect(&mut self) -> Value {
        self.frame().expect("connection closed")
    }

    pub fn send(&mut self, line: &str) {
        writeln!(self.writer, "{line}").unwrap();
    }

    /// All frames until the connection closes or the exit frame arrives.
    pub fn until_exit(&mut self) -> Vec<Value> {
        let mut frames = Vec::new();

        while let Some(frame) = self.frame() {
            let done = frame.get("exit").is_some();

            frames.push(frame);

            if done {
                break;
            }
        }

        frames
    }
}

pub fn join(holder: Holder) {
    let end = Instant::now() + Duration::from_secs(15);

    while !holder.thread.is_finished() {
        assert!(Instant::now() < end, "holder never finished");
        std::thread::sleep(Duration::from_millis(10));
    }

    holder.thread.join().unwrap().unwrap();
}

pub fn pid_alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
}

pub fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);

    while !check() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub const HELPERS: &str = r#"
idof() { echo "$1" | sed 's/.*"id":\([0-9]*\).*/\1/'; }
reply() { echo "{\"jsonrpc\":\"2.0\",\"id\":$1,\"result\":$2}"; }
"#;

pub fn script(body: &str) -> String {
    format!("{HELPERS}\n{body}")
}

pub async fn events_until_exit(events: &mut UnboundedReceiver<AcpEvent>) -> Vec<AcpEvent> {
    let mut all = Vec::new();

    while let Some(event) = events.recv().await {
        let done = matches!(event, AcpEvent::Exited(_) | AcpEvent::Disconnected);

        all.push(event);

        if done {
            break;
        }
    }

    all
}
