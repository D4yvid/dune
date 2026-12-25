//! `dune hold` as a real process: the binary wiring, a detached holder and a clean teardown.
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn frame(reader: &mut BufReader<UnixStream>) -> Value {
    let mut line = String::new();

    reader.read_line(&mut line).unwrap();

    serde_json::from_str(line.trim()).unwrap()
}

#[test]
fn the_hold_subcommand_serves_an_agent_and_exits_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut holder = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["hold", "--session", "s1", "--dir"])
        .arg(dir.path())
        .arg("--cwd")
        .arg(dir.path())
        .args(["--", "/bin/sh", "-c", "echo hi; read l; echo \"got $l\""])
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let sock = dir.path().join("hold.sock");

    let end = Instant::now() + Duration::from_secs(10);

    while UnixStream::connect(&sock).is_err() {
        assert!(Instant::now() < end, "holder never listened");
        std::thread::sleep(Duration::from_millis(20));
    }

    let mut writer = UnixStream::connect(&sock).unwrap();
    let mut reader = BufReader::new(writer.try_clone().unwrap());

    writeln!(writer, r#"{{"dune_hold":"attach","v":1,"from":0}}"#).unwrap();
    assert_eq!(frame(&mut reader)["dune_hold"], "hello");
    assert_eq!(frame(&mut reader), json!({"seq": 1, "line": "hi"}));
    writeln!(writer, "ping").unwrap();
    assert_eq!(frame(&mut reader), json!({"seq": 2, "line": "got ping"}));
    assert_eq!(frame(&mut reader), json!({"exit": ""}));
    assert!(holder.wait().unwrap().success());
    assert!(!sock.exists());
}
