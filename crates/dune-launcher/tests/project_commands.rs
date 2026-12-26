//! The commands a project create runs: absolute tools and the system `PATH` outside the
//! sandbox, then `git init` and the first commit inside it.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::projects;
use dune_launcher::projects::{agent_command, agent_env};
use dune_launcher::protocol::Reply;
use dune_launcher::sandboxed::{GIT_BASE_ARGS, repo_spec, sandboxed_command};
use support::repo::{lines, log_setpriv};
use support::{context, script};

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
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("git"), &body);

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));
    assert!(
        std::fs::read_to_string(&log)
            .unwrap()
            .contains(" init --quiet -b main")
    );
}

#[tokio::test]
async fn the_init_and_first_commit_run_inside_bwrap() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(&dir);
    let log = log_setpriv(&mut ctx, dir.path());
    let target = dir.path().join("work/demo");

    assert!(matches!(
        projects::create(&ctx, "demo").await,
        Reply::Project { .. }
    ));

    let mut spec = repo_spec(&ctx, target.clone(), "demo", None);

    // Git reads no system or global config or attributes either.
    let env = "GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_ATTR_NOSYSTEM=1 GIT_NO_LAZY_FETCH=1 GIT_NO_REPLACE_OBJECTS=1";

    spec.setenv.extend(
        env.split(' ')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (key.to_owned(), value.into())),
    );

    let line = |args: &[&str]| {
        let mut argv: Vec<OsString> = vec![ctx.git.clone().into()];

        argv.extend(GIT_BASE_ARGS.iter().chain(args).map(OsString::from));

        let command = sandboxed_command(&ctx, &spec, &argv);
        let words: Vec<_> = command[1..].iter().map(|w| w.to_string_lossy()).collect();

        words.join(" ")
    };

    assert_eq!(
        lines(&log),
        vec![
            format!(
                "--reuid me --regid me --clear-groups {} -c umask 022 && exec \"$@\" sh mkdir -- {}",
                ctx.sh.display(),
                target.display()
            ),
            line(&["init", "--quiet", "-b", "main"]),
            line(&[
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                "chore: start the project"
            ]),
        ]
    );
}

#[tokio::test]
async fn a_failed_first_commit_removes_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(&dir);
    let body = format!(
        "#!/bin/sh\ncase \"$*\" in *' commit '*) echo no >&2; exit 1 ;; esac\nexec '{}' \"$@\"\n",
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("git"), &body);

    let reply = projects::create(&ctx, "demo").await;

    let Reply::Error { error, message } = reply else {
        panic!("{reply:?}");
    };

    assert_eq!(error, dune_launcher::protocol::ErrorCode::Failed);
    assert!(message.contains("no"), "{message}");
    assert!(!dir.path().join("work/demo").exists());
}
