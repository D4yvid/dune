//! Shared helpers for the launcher tests: an unprivileged launcher server with stand-ins for
//! `setpriv` and `bwrap` (the real ones need root; the Docker smoke runs them).
#![allow(dead_code, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dune_launcher::protocol::{EngineKind, Request, SpawnHolder};
use dune_launcher::{Context, Holders, Identity, Pending};

pub const SESSION: &str = "s_0123456789abcdef";

/// Drops `--reuid X --regid X --clear-groups`.
pub const FAKE_SETPRIV: &str = "#!/bin/sh\nshift 5\nexec \"$@\"\n";

/// No namespaces: drops the options and maps the `/work/...` bind back to its source.
pub const FAKE_BWRAP: &str = r#"#!/bin/sh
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

pub fn dune() -> &'static str {
    env!("CARGO_BIN_EXE_dune")
}

pub fn script(path: &Path, body: &str) -> PathBuf {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path.to_path_buf()
}

pub struct Launcher {
    pub dir: tempfile::TempDir,
    pub socket: PathBuf,
    pub holders: Holders,
}

/// An unprivileged launcher server where the agent and serve users are both the test's user.
pub fn start() -> Launcher {
    start_with(FAKE_SETPRIV, FAKE_BWRAP)
}

pub fn start_with(setpriv: &str, bwrap: &str) -> Launcher {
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
        mcp_dir: PathBuf::from("/run/dune-mcp"),
        agent: me.clone(),
        serve: me,
        setpriv: script(&dir.path().join("setpriv"), setpriv),
        bwrap: script(&dir.path().join("bwrap"), bwrap),
        sh: PathBuf::from("/bin/sh"),
        git: PathBuf::from("/nonexistent/git"),
        nix: PathBuf::from("/nonexistent/nix"),
        nixpkgs: dune_launcher::engines::DEFAULT_NIXPKGS.to_owned(),
        profiles_root: PathBuf::from(dune_launcher::engines::PROFILES_ROOT),
        engine_slot: dune_launcher::engines::EngineSlot::default(),
        envs_dir: dir.path().join("envs"),
        holders: holders.clone(),
        pending: Pending::default(),
    };

    let listener = tokio::net::UnixListener::bind(&socket).unwrap();

    tokio::spawn(dune_launcher::server::serve(listener, Arc::new(context)));

    Launcher {
        dir,
        socket,
        holders,
    }
}

pub fn spawn_request() -> Request {
    Request::SpawnHolder(SpawnHolder {
        session: SESSION.to_owned(),
        engine_argv: vec!["dune".to_owned(), "acp".to_owned(), "fake".to_owned()],
        engine_kind: EngineKind::Acp,
        project: None,
        account: None,
        env: Default::default(),
        worktree: false,
    })
}
