//! A launcher context for unprivileged tests: the agent and serve users are the test's user,
//! `setpriv` is a stand-in that only drops its own arguments, and `bwrap` is `fake-bwrap.sh`.
#![allow(dead_code, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub mod envs;
pub mod golden;
pub mod guard;
pub mod nix;
pub mod repo;

use dune_launcher::users::find_program;
use dune_launcher::{Context, Holders, Identity, Pending};

/// Writes an executable script.
pub fn script(path: &Path, body: &str) -> PathBuf {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path.to_path_buf()
}

pub fn fake_bwrap() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake-bwrap.sh")
}

/// The context, with `<dir>/work` as the projects root and `<dir>` as the agent's home.
pub fn context(dir: &tempfile::TempDir) -> Context {
    let me = Identity {
        name: "me".to_owned(),
        uid: rustix::process::geteuid().as_raw(),
        gid: rustix::process::getegid().as_raw(),
    };

    let path = std::env::var("PATH").unwrap();

    // The agent's Nix PATH does not exist here: run with the test's own. The harness widens the
    // clone's protocol policy on purpose: `fake-bwrap.sh` drops the sandbox's
    // `GIT_ALLOW_PROTOCOL=https:ssh`, and this allows `file` too, for the local stand-ins of
    // remote repos, which the git config in the environment maps [`REMOTES`] to. Neither depends
    // on the agent's home, which the real sandbox hides under a tmpfs.
    let remotes = dir.path().join("remotes");
    let body = format!(
        "#!/bin/sh\nshift 5\nPATH='{path}' GIT_ALLOW_PROTOCOL=file:https \
         GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0='url.file://{}/.insteadOf' \
         GIT_CONFIG_VALUE_0='{REMOTES}' exec \"$@\"\n",
        remotes.display()
    );

    let setpriv = script(&dir.path().join("setpriv"), &body);

    std::fs::create_dir(dir.path().join("work")).unwrap();
    std::fs::create_dir_all(dir.path().join("profiles")).unwrap();
    std::fs::create_dir_all(dir.path().join("envs")).unwrap();

    Context {
        projects_root: dir.path().join("work"),
        agent_home: dir.path().to_path_buf(),
        dune_bin: PathBuf::from("/nonexistent/dune"),
        mcp_dir: PathBuf::from("/run/dune-mcp"),
        agent: me.clone(),
        serve: me,
        setpriv,
        bwrap: fake_bwrap(),
        sh: find_program(&path, "sh").unwrap(),
        git: find_program(&path, "git").unwrap(),
        nix: PathBuf::from("/nonexistent/nix"),
        nixpkgs: dune_launcher::engines::DEFAULT_NIXPKGS.to_owned(),
        profiles_root: dir.path().join("profiles"),
        engine_slot: dune_launcher::engines::EngineSlot::default(),
        envs_dir: dir.path().join("envs"),
        holders: Holders::default(),
        pending: Pending::default(),
    }
}

/// Where the remote stand-ins live: the stand-in `setpriv` maps it to `<dir>/remotes/` through
/// git's environment config.
pub const REMOTES: &str = "https://example.invalid/";

/// Runs the host's git, failing the test if it fails.
pub fn host_git(args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
        .args(args)
        .status()
        .unwrap();

    assert!(status.success(), "git {args:?}");
}

/// `<REMOTES>demo.git`: a bare repo with one commit holding `README`.
pub fn remote(dir: &Path) {
    let source = dir.join("remote-src");
    let source = source.to_str().unwrap();
    let bare = dir.join("remotes/demo.git");

    std::fs::create_dir_all(source).unwrap();
    std::fs::write(Path::new(source).join("README"), "hello\n").unwrap();
    host_git(&["-C", source, "init", "--quiet"]);
    host_git(&["-C", source, "add", "README"]);
    host_git(&["-C", source, "commit", "--quiet", "-m", "first"]);
    host_git(&["clone", "--quiet", "--bare", source, bare.to_str().unwrap()]);
}
