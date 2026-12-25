//! `dune launcher` and `dune launcher-ping` as real processes, and a whole holder spawn through
//! stand-ins for `setpriv` and `bwrap` (the real ones need root; the Docker smoke runs them).
#![allow(clippy::unwrap_used)]

mod launcher_support;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;

use dune_launcher::client::send;
use dune_launcher::protocol::{ErrorCode, Reply};
use launcher_support::{FAKE_BWRAP, SESSION, dune, spawn_request, start, start_with};
use serde_json::Value;

#[test]
fn the_launcher_refuses_to_run_without_root() {
    if rustix::process::geteuid().is_root() {
        return;
    }

    let output = Command::new(dune()).args(["launcher"]).output().unwrap();

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("the launcher must run as root"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn launcher_ping_imports_the_smoke_folder() {
    let launcher = start();
    let socket = launcher.socket.clone();
    let smoke = launcher.dir.path().join("work/.dune-smoke");
    let ping = |path: PathBuf| {
        let socket = socket.clone();

        tokio::task::spawn_blocking(move || {
            Command::new(dune())
                .arg("launcher-ping")
                .arg("--socket")
                .arg(&socket)
                .arg("--path")
                .arg(&path)
                .output()
                .unwrap()
        })
    };

    let ok = ping(smoke.clone()).await.unwrap();
    let reply: Value = serde_json::from_slice(&ok.stdout).unwrap();

    assert!(ok.status.success());
    assert_eq!(reply["ok"], true);
    assert_eq!(
        reply["path"],
        smoke.canonicalize().unwrap().to_str().unwrap()
    );

    let refused = ping(PathBuf::from("/etc")).await.unwrap();
    let reply: Value = serde_json::from_slice(&refused.stdout).unwrap();

    assert!(!refused.status.success());
    assert_eq!(reply["error"], "bad_request");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spawned_holder_listens_in_a_setgid_session_dir() {
    let launcher = start();
    let reply = send(&launcher.socket, &spawn_request()).await.unwrap();
    let session_dir = launcher
        .dir
        .path()
        .join("home/.local/state/dune/sessions")
        .join(SESSION);

    let Reply::Holder { socket, pid } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(socket, session_dir.join("hold.sock"));
    assert!(pid > 0);

    let mode = std::fs::metadata(&session_dir)
        .unwrap()
        .permissions()
        .mode();

    assert_eq!(mode & 0o7777, 0o2770);
    assert!(
        launcher
            .dir
            .path()
            .join("home/scratch")
            .join(SESSION)
            .is_dir()
    );

    let mut stream = UnixStream::connect(&socket).unwrap();
    let mut hello = String::new();

    writeln!(stream, r#"{{"dune_hold":"attach","v":1,"from":0}}"#).unwrap();
    BufReader::new(stream).read_line(&mut hello).unwrap();
    assert!(hello.contains(r#""dune_hold":"hello""#), "{hello}");

    let again = send(&launcher.socket, &spawn_request()).await.unwrap();

    assert!(
        matches!(
            again,
            Reply::Error {
                error: ErrorCode::Conflict,
                ..
            }
        ),
        "{again:?}"
    );

    launcher.holders.kill_all();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_that_dies_at_once_is_reported_with_its_log() {
    let launcher = start_with(
        "#!/bin/sh\necho 'setpriv: no such user today' >&2\nexit 1\n",
        FAKE_BWRAP,
    );

    let reply = send(&launcher.socket, &spawn_request()).await.unwrap();

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("before listening"), "{message}");
    assert!(message.contains("setpriv: no such user today"), "{message}");
}
