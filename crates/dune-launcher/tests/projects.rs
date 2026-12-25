//! Creating, cloning and importing projects, with a stand-in for `setpriv` (the real one needs
//! root) that only drops its own arguments.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use dune_launcher::projects::{agent_command, agent_env};
use dune_launcher::protocol::{ErrorCode, Reply};
use dune_launcher::users::find_program;
use dune_launcher::{Context, Holders, Identity, Pending, projects};

fn context(dir: &tempfile::TempDir) -> Context {
    let setpriv = dir.path().join("setpriv");
    let me = Identity {
        name: "me".to_owned(),
        uid: rustix::process::geteuid().as_raw(),
        gid: rustix::process::getegid().as_raw(),
    };

    // The agent's Nix PATH does not exist here: run with the test's own.
    let body = format!(
        "#!/bin/sh\nshift 5\nPATH='{}' exec \"$@\"\n",
        std::env::var("PATH").unwrap()
    );

    let path = std::env::var("PATH").unwrap();

    std::fs::write(&setpriv, body).unwrap();
    std::fs::set_permissions(&setpriv, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir(dir.path().join("work")).unwrap();

    Context {
        projects_root: dir.path().join("work"),
        agent_home: dir.path().to_path_buf(),
        dune_bin: PathBuf::from("/nonexistent/dune"),
        agent: me.clone(),
        serve: me,
        setpriv,
        bwrap: PathBuf::from("/nonexistent/bwrap"),
        sh: find_program(&path, "sh").unwrap(),
        git: find_program(&path, "git").unwrap(),
        holders: Holders::default(),
        pending: Pending::default(),
    }
}

/// Sets the process umask and restores the previous one when dropped.
struct Umask(rustix::fs::Mode);

impl Umask {
    fn set(mode: u32) -> Self {
        Self(rustix::process::umask(rustix::fs::Mode::from_raw_mode(
            mode,
        )))
    }
}

impl Drop for Umask {
    fn drop(&mut self) {
        rustix::process::umask(self.0);
    }
}

fn code(reply: &Reply) -> Option<ErrorCode> {
    match reply {
        Reply::Error { error, .. } => Some(*error),
        _ => None,
    }
}

#[tokio::test]
async fn a_created_project_is_an_empty_git_repo() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let reply = projects::create(&ctx, "demo").await;
    let target = dir.path().join("work/demo");

    assert_eq!(
        reply,
        Reply::Project {
            path: target.clone()
        }
    );
    assert!(target.join(".git").is_dir());
}

#[tokio::test]
async fn a_created_project_is_readable_by_others() {
    // The launcher runs with umask 077.
    let _umask = Umask::set(0o077);

    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let target = dir.path().join("work/demo");

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));

    for path in [
        target.clone(),
        target.join(".git"),
        target.join(".git/HEAD"),
    ] {
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();

        assert_eq!(mode & 0o044, 0o044, "{} is {mode:o}", path.display());
    }
}

#[tokio::test]
async fn an_existing_folder_or_symlink_is_a_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    std::fs::create_dir(dir.path().join("work/taken")).unwrap();
    std::os::unix::fs::symlink("/nonexistent", dir.path().join("work/dangling")).unwrap();

    for name in ["taken", "dangling"] {
        assert_eq!(
            code(&projects::create(&ctx, name).await),
            Some(ErrorCode::Conflict)
        );
        assert_eq!(
            code(&projects::clone(&ctx, name, "https://example.invalid/x").await),
            Some(ErrorCode::Conflict)
        );
    }
}

#[tokio::test]
async fn bad_names_and_urls_are_refused_before_anything_runs() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);

    for name in ["..", ".git", "a/b", "-rf"] {
        assert_eq!(
            code(&projects::create(&ctx, name).await),
            Some(ErrorCode::BadRequest)
        );
    }

    assert_eq!(
        code(&projects::clone(&ctx, "demo", "--upload-pack=touch x").await),
        Some(ErrorCode::BadRequest)
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("work")).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn a_failed_clone_is_failed_with_git_output() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(&dir);
    let reply = projects::clone(&ctx, "demo", "https://127.0.0.1:1/nothing.git").await;

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("git clone failed"), "{message}");
    assert!(!dir.path().join("work/demo").exists());
}

#[tokio::test]
async fn project_commands_use_absolute_tools_and_the_system_path() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(&dir);
    let argv = agent_command(&ctx, &[ctx.git.clone().into(), "init".into()]);

    assert_eq!(PathBuf::from(&argv[6]), ctx.sh);
    assert!(ctx.sh.is_absolute() && ctx.git.is_absolute());
    assert_eq!(PathBuf::from(&argv[10]), ctx.git);

    let env = agent_env(&ctx);
    let path = env.iter().find(|(key, _)| key == "PATH").unwrap();

    assert_eq!(path.1, "/nix/var/nix/profiles/default/bin");
    assert!(
        env.iter()
            .all(|(_, value)| !value.to_string_lossy().contains("per-user"))
    );

    // The create runs the resolved git, not one found on a PATH.
    let log = dir.path().join("git.log");
    let recorder = dir.path().join("git");
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        ctx.git.display()
    );

    std::fs::write(&recorder, body).unwrap();
    std::fs::set_permissions(&recorder, std::fs::Permissions::from_mode(0o755)).unwrap();
    ctx.git = recorder;

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));
    assert!(std::fs::read_to_string(&log).unwrap().starts_with("init"));
}
