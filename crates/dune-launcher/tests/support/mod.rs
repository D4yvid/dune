//! A launcher context for unprivileged tests: the agent and serve users are the test's user,
//! `setpriv` is a stand-in that only drops its own arguments, and `bwrap` is `fake-bwrap.sh`.
#![allow(dead_code, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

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

    // The agent's Nix PATH does not exist here: run with the test's own. Only the tests let
    // git use `file://`, for the local stand-ins of remote repos.
    let body =
        format!("#!/bin/sh\nshift 5\nPATH='{path}' GIT_ALLOW_PROTOCOL=file:https exec \"$@\"\n");

    let setpriv = script(&dir.path().join("setpriv"), &body);

    std::fs::create_dir(dir.path().join("work")).unwrap();

    Context {
        projects_root: dir.path().join("work"),
        agent_home: dir.path().to_path_buf(),
        dune_bin: PathBuf::from("/nonexistent/dune"),
        agent: me.clone(),
        serve: me,
        setpriv,
        bwrap: fake_bwrap(),
        sh: find_program(&path, "sh").unwrap(),
        git: find_program(&path, "git").unwrap(),
        holders: Holders::default(),
        pending: Pending::default(),
    }
}

/// Where the remote stand-ins live: [`remote`] maps it to `<dir>/remotes/` in the agent's git
/// config (`<dir>/.gitconfig`, the agent's home being `<dir>`).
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

    let config = format!(
        "[url \"file://{}/remotes/\"]\n\tinsteadOf = {REMOTES}\n",
        dir.display()
    );

    std::fs::write(dir.join(".gitconfig"), config).unwrap();
}
