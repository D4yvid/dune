//! `dune launcher` and `dune launcher-ping` as real processes, and a whole holder spawn through
//! stand-ins for `setpriv` and `bwrap` (the real ones need root; the Docker smoke runs them).
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use dune_launcher::client::send;
use dune_launcher::protocol::{EngineKind, ErrorCode, Reply, Request, SpawnHolder};
use dune_launcher::{Context, Holders, Identity};
use serde_json::Value;

const SESSION: &str = "s_0123456789abcdef";

/// Drops `--reuid X --regid X --clear-groups`.
const FAKE_SETPRIV: &str = "#!/bin/sh\nshift 5\nexec \"$@\"\n";

/// No namespaces: drops the options and maps the `/work/...` bind back to its source.
const FAKE_BWRAP: &str = r#"#!/bin/sh
from= to=
while [ "$1" != -- ]; do
  if [ "$1" = --bind ] && [ "${3#/work/}" != "$3" ]; then from=$3; to=$2; fi
  shift
done
shift
for arg; do
  shift
  if [ "$arg" = "$from" ]; then arg=$to; fi
  set -- "$@" "$arg"
done
exec "$@"
"#;

fn dune() -> &'static str {
    env!("CARGO_BIN_EXE_dune")
}

fn script(path: &Path, body: &str) -> PathBuf {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path.to_path_buf()
}

struct Launcher {
    dir: tempfile::TempDir,
    socket: PathBuf,
    holders: Holders,
}

/// An unprivileged launcher server where the agent and serve users are both the test's user.
fn start() -> Launcher {
    start_with(FAKE_SETPRIV, FAKE_BWRAP)
}

fn start_with(setpriv: &str, bwrap: &str) -> Launcher {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let me = Identity {
        name: "me".to_owned(),
        uid: rustix::process::geteuid().as_raw(),
        gid: rustix::process::getegid().as_raw(),
    };

    std::fs::create_dir_all(dir.path().join("work/.dune-smoke")).unwrap();
    std::fs::create_dir(dir.path().join("home")).unwrap();

    let holders = Holders::default();
    let context = Context {
        projects_root: dir.path().join("work"),
        agent_home: dir.path().join("home"),
        dune_bin: PathBuf::from(dune()),
        agent: me.clone(),
        serve: me,
        setpriv: script(&dir.path().join("setpriv"), setpriv),
        bwrap: script(&dir.path().join("bwrap"), bwrap),
        holders: holders.clone(),
    };

    let listener = tokio::net::UnixListener::bind(&socket).unwrap();

    tokio::spawn(dune_launcher::server::serve(listener, Arc::new(context)));

    Launcher {
        dir,
        socket,
        holders,
    }
}

fn spawn_request() -> Request {
    Request::SpawnHolder(SpawnHolder {
        session: SESSION.to_owned(),
        engine_argv: vec!["dune".to_owned(), "acp".to_owned(), "fake".to_owned()],
        engine_kind: EngineKind::Acp,
        project: None,
        account: None,
        env: Default::default(),
    })
}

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

/// `bwrap --die-with-parent` sets a parent-death signal, and Linux sends it when the *thread*
/// that forked the sandbox exits. The holder must outlive the short-lived thread that handled
/// its request.
#[test]
fn a_holder_outlives_the_thread_that_spawned_it() {
    let Some(setpriv) = [
        "/usr/bin/setpriv",
        "/usr/sbin/setpriv",
        "/bin/setpriv",
        "/sbin/setpriv",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|path| path.exists()) else {
        return;
    };

    let bwrap = FAKE_BWRAP.replace(
        "exec \"$@\"",
        &format!("exec {} --pdeathsig KILL \"$@\"", setpriv.display()),
    );

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_keep_alive(std::time::Duration::from_millis(20))
        .build()
        .unwrap();

    runtime.block_on(async {
        let launcher = start_with(FAKE_SETPRIV, &bwrap);
        let reply = send(&launcher.socket, &spawn_request()).await.unwrap();

        let Reply::Holder { socket, pid } = reply else {
            panic!("{reply:?}");
        };

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        assert!(
            Path::new(&format!("/proc/{pid}")).exists(),
            "the holder died"
        );
        assert!(UnixStream::connect(&socket).is_ok());

        launcher.holders.kill_all();
    });
}
