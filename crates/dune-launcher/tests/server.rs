//! The launcher socket, run unprivileged: the peer check and the requests that need no root.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dune_launcher::client::send;
use dune_launcher::protocol::{EngineKind, ErrorCode, Reply, Request, SpawnHolder};
use dune_launcher::{Context, Holders, Identity, Pending};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    socket: PathBuf,
    pending: Pending,
}

fn me(uid: u32) -> Identity {
    Identity {
        name: "me".to_owned(),
        uid,
        gid: rustix::process::getegid().as_raw(),
    }
}

/// A launcher whose serve user has `serve_uid`, over a projects root holding `alpha/`.
fn start(serve_uid: u32) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("work");
    let socket = dir.path().join("launcher.sock");

    std::fs::create_dir_all(root.join("alpha")).unwrap();

    let euid = rustix::process::geteuid().as_raw();
    let pending = Pending::default();
    let context = Context {
        projects_root: root.clone(),
        agent_home: dir.path().join("home"),
        // Any existing file passes the "is the engine installed" check.
        dune_bin: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
        mcp_dir: PathBuf::from("/run/dune-mcp"),
        agent: me(euid),
        serve: me(serve_uid),
        setpriv: PathBuf::from("/nonexistent/setpriv"),
        bwrap: PathBuf::from("/nonexistent/bwrap"),
        sh: PathBuf::from("/bin/sh"),
        git: PathBuf::from("/nonexistent/git"),
        nix: PathBuf::from("/nonexistent/nix"),
        nixpkgs: dune_launcher::engines::DEFAULT_NIXPKGS.to_owned(),
        profiles_root: PathBuf::from(dune_launcher::engines::PROFILES_ROOT),
        engine_slot: dune_launcher::engines::EngineSlot::default(),
        envs_dir: PathBuf::from("/nonexistent/envs"),
        holders: Holders::default(),
        pending: pending.clone(),
    };

    let listener = UnixListener::bind(&socket).unwrap();

    tokio::spawn(dune_launcher::server::serve(listener, Arc::new(context)));

    Fixture {
        _dir: dir,
        root,
        socket,
        pending,
    }
}

fn import(path: &Path) -> Request {
    Request::ImportProject {
        path: path.to_path_buf(),
    }
}

fn code(reply: Reply) -> ErrorCode {
    match reply {
        Reply::Error { error, .. } => error,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn spawn(session: &str, project: Option<&str>, argv0: &str) -> Request {
    Request::SpawnHolder(SpawnHolder {
        session: session.to_owned(),
        engine_argv: vec![argv0.to_owned()],
        engine_kind: EngineKind::Acp,
        project: project.map(str::to_owned),
        account: None,
        env: Default::default(),
        worktree: false,
    })
}

#[tokio::test]
async fn the_serve_user_imports_a_project() {
    let fixture = start(rustix::process::geteuid().as_raw());
    let reply = send(&fixture.socket, &import(&fixture.root.join("alpha")))
        .await
        .unwrap();

    assert_eq!(
        reply,
        Reply::Project {
            path: fixture.root.canonicalize().unwrap().join("alpha")
        }
    );
}

#[tokio::test]
async fn another_uid_is_forbidden() {
    let fixture = start(rustix::process::geteuid().as_raw() + 1);
    let reply = send(&fixture.socket, &import(&fixture.root.join("alpha")))
        .await
        .unwrap();

    assert_eq!(code(reply), ErrorCode::Forbidden);
}

#[tokio::test]
async fn path_tricks_are_bad_requests() {
    let fixture = start(rustix::process::geteuid().as_raw());

    for path in [
        fixture.root.join("alpha/../alpha"),
        fixture.root.join("missing"),
        fixture.root.clone(),
        PathBuf::from("/etc"),
    ] {
        let reply = send(&fixture.socket, &import(&path)).await.unwrap();

        assert_eq!(code(reply), ErrorCode::BadRequest, "{}", path.display());
    }
}

#[tokio::test]
async fn a_bad_spawn_is_refused_before_anything_is_created() {
    let fixture = start(rustix::process::geteuid().as_raw());
    let session = "s_0123456789abcdef";

    for request in [
        spawn("s_nothex", None, "dune"),
        spawn(session, Some("missing"), "dune"),
        spawn(session, Some("../alpha"), "dune"),
        spawn(session, None, "/bin/sh"),
        spawn(session, None, "/nix/store/nothing-here/bin/agent"),
    ] {
        let reply = send(&fixture.socket, &request).await.unwrap();

        assert_eq!(code(reply), ErrorCode::BadRequest, "{request:?}");
    }

    assert!(!fixture.root.parent().unwrap().join("home").exists());
}

#[tokio::test]
async fn a_newer_protocol_and_garbage_get_a_readable_error() {
    let fixture = start(rustix::process::geteuid().as_raw());

    for (line, expected) in [
        (
            r#"{"v":2,"op":"import_project","path":"/work/a"}"#,
            "launcher protocol 1 cannot serve v2",
        ),
        ("{", ""),
    ] {
        let mut stream = UnixStream::connect(&fixture.socket).await.unwrap();

        stream
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();

        let mut reply = String::new();

        BufReader::new(stream).read_line(&mut reply).await.unwrap();

        let Reply::Error { error, message } = Reply::decode(&reply).unwrap() else {
            panic!("{reply}");
        };

        assert_eq!(error, ErrorCode::BadRequest);
        assert!(message.contains(expected), "{message}");
    }
}

#[tokio::test]
async fn a_spawn_after_the_stop_fails_and_creates_nothing() {
    let fixture = start(rustix::process::geteuid().as_raw());

    fixture.pending.stop();

    let reply = send(&fixture.socket, &spawn("s_0123456789abcdef", None, "dune"))
        .await
        .unwrap();

    assert_eq!(
        reply,
        Reply::error(ErrorCode::Failed, "the launcher is stopping")
    );
    assert!(!fixture.root.parent().unwrap().join("home").exists());
}

#[tokio::test]
async fn killing_a_holder_checks_the_session_id_and_reports_whether_one_ran() {
    let fixture = start(rustix::process::geteuid().as_raw());
    let kill = |session: &str| Request::KillHolder {
        session: session.to_owned(),
        remove: false,
    };

    let reply = send(&fixture.socket, &kill("s_0123456789abcdef"))
        .await
        .unwrap();

    assert_eq!(reply, Reply::Killed { found: false });

    let reply = send(&fixture.socket, &kill("../x")).await.unwrap();

    assert_eq!(code(reply), ErrorCode::BadRequest);
}

#[tokio::test]
async fn closing_a_session_removes_its_session_dir_without_following_links_and_keeps_scratch() {
    let fixture = start(rustix::process::geteuid().as_raw());
    let home = fixture.root.parent().unwrap().join("home");
    let session = home.join(".local/state/dune/sessions/s_0123456789abcdef");
    let scratch = home.join("scratch/s_0123456789abcdef");
    let outside = fixture.root.join("alpha/keep.txt");

    std::fs::create_dir_all(&session).unwrap();
    std::fs::write(session.join("hold.log"), "log").unwrap();
    std::fs::create_dir_all(scratch.join("deep/er")).unwrap();
    std::fs::write(scratch.join("deep/er/file"), "x").unwrap();
    std::fs::write(&outside, "keep").unwrap();
    std::os::unix::fs::symlink(&outside, scratch.join("link")).unwrap();
    std::os::unix::fs::symlink(fixture.root.join("alpha"), scratch.join("dirlink")).unwrap();
    std::os::unix::fs::symlink(fixture.root.join("alpha"), session.join("dirlink")).unwrap();
    std::os::unix::fs::symlink(&outside, session.join("link")).unwrap();

    let close = Request::KillHolder {
        session: "s_0123456789abcdef".to_owned(),
        remove: true,
    };
    let reply = send(&fixture.socket, &close).await.unwrap();

    assert_eq!(reply, Reply::Killed { found: false });
    assert!(!session.exists());
    // A closed session can be reopened and resumed: its scratch work stays.
    assert_eq!(
        std::fs::read_to_string(scratch.join("deep/er/file")).unwrap(),
        "x"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
}
