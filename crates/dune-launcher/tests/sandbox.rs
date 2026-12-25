//! The bubblewrap argument set (ADR 0001, option A) for project and projectless sessions.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::projects::{clone_argv, clone_spec};
use dune_launcher::sandbox::{Account, SandboxSpec, WorkDir, sandbox_argv};
use dune_launcher::sandboxed::{GIT_BASE_ARGS, sandboxed_command};
use dune_launcher::{Context, Holders, Identity, Pending};

const ACCOUNT_DIR: &str = "/home/dune-agent/.config/dune/accounts/main";

fn spec(work: WorkDir, account: Option<Account>) -> SandboxSpec {
    SandboxSpec {
        agent_user: "dune-agent".to_owned(),
        agent_home: PathBuf::from("/home/dune-agent"),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        work,
        account,
        setenv: Vec::new(),
    }
}

fn project_spec() -> SandboxSpec {
    spec(
        WorkDir::Project {
            source: PathBuf::from("/work/demo"),
            name: "demo".to_owned(),
        },
        Some(Account {
            dir: PathBuf::from(ACCOUNT_DIR),
            var: Some("CLAUDE_CONFIG_DIR"),
        }),
    )
}

fn scratch_spec() -> SandboxSpec {
    spec(
        WorkDir::Scratch {
            source: PathBuf::from("/home/dune-agent/scratch/s_0123456789abcdef"),
        },
        None,
    )
}

fn words(line: &str) -> Vec<OsString> {
    line.split_whitespace().map(OsString::from).collect()
}

/// The part every session shares: namespaces, the Nix store, a fresh /proc, a private /tmp and
/// home, the dune binary and the files name resolution and TLS need.
const COMMON: &str = "--die-with-parent --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --ro-bind /nix/store /nix/store \
    --ro-bind /nix/var/nix/profiles /nix/var/nix/profiles \
    --bind-try /nix/var/nix/daemon-socket /nix/var/nix/daemon-socket \
    --proc /proc --dev /dev \
    --tmpfs /tmp --tmpfs /home/dune-agent \
    --ro-bind /usr/local/bin/dune /usr/local/bin/dune \
    --ro-bind-try /etc/passwd /etc/passwd \
    --ro-bind-try /etc/group /etc/group \
    --ro-bind-try /etc/resolv.conf /etc/resolv.conf \
    --ro-bind-try /etc/hosts /etc/hosts \
    --ro-bind-try /etc/nsswitch.conf /etc/nsswitch.conf \
    --ro-bind-try /etc/ssl /etc/ssl";

const PATH: &str =
    "/nix/var/nix/profiles/per-user/dune-agent/profile/bin:/nix/var/nix/profiles/default/bin";

#[test]
fn a_project_session_gets_its_project_and_account() {
    let expected = words(&format!(
        "{COMMON} \
         --bind /work/demo /work/demo \
         --bind {ACCOUNT_DIR} {ACCOUNT_DIR} \
         --chdir /work/demo \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH} \
         --setenv CLAUDE_CONFIG_DIR {ACCOUNT_DIR}"
    ));

    assert_eq!(sandbox_argv(&project_spec()), expected);
}

#[test]
fn a_projectless_session_works_in_its_scratch_dir() {
    let expected = words(&format!(
        "{COMMON} \
         --bind /home/dune-agent/scratch/s_0123456789abcdef /work/scratch \
         --chdir /work/scratch \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH}"
    ));

    assert_eq!(sandbox_argv(&scratch_spec()), expected);
}

#[test]
fn the_project_is_mounted_under_its_name_wherever_it_resolves() {
    let spec = spec(
        WorkDir::Project {
            source: PathBuf::from("/srv/projects/demo"),
            name: "demo".to_owned(),
        },
        None,
    );

    let argv = sandbox_argv(&spec);
    let at = argv
        .iter()
        .position(|word| word == "/srv/projects/demo")
        .unwrap();

    assert_eq!(argv[at - 1], "--bind");
    assert_eq!(argv[at + 1], "/work/demo");
    assert_eq!(spec.work_dir(), PathBuf::from("/work/demo"));
}

#[test]
fn the_sandbox_dies_with_its_parent() {
    assert!(sandbox_argv(&project_spec()).contains(&OsString::from("--die-with-parent")));
    assert!(sandbox_argv(&project_spec()).contains(&OsString::from("--unshare-pid")));
}

#[test]
fn the_data_dir_is_never_bound() {
    for spec in [project_spec(), scratch_spec()] {
        for word in sandbox_argv(&spec) {
            let word = word.to_string_lossy();

            assert!(!word.starts_with("/var/lib/dune"), "{word} is bound");
            assert!(!word.starts_with("/run/dune"), "{word} is bound");
        }
    }
}

#[test]
fn proc_is_a_fresh_mount() {
    let argv = sandbox_argv(&project_spec());
    let at = argv.iter().position(|word| word == "/proc").unwrap();

    assert_eq!(argv[at - 1], "--proc");
    assert_eq!(argv.iter().filter(|word| *word == "/proc").count(), 1);
}

#[test]
fn the_session_dir_is_never_bound() {
    for spec in [project_spec(), scratch_spec()] {
        for word in sandbox_argv(&spec) {
            let word = word.to_string_lossy();

            assert!(!word.contains("/.local/state/dune"), "{word} is bound");
            assert!(!word.contains("hold.sock"), "{word} is bound");
        }
    }
}

fn launcher_context() -> Context {
    let agent = Identity {
        name: "dune-agent".to_owned(),
        uid: 990,
        gid: 990,
    };

    Context {
        projects_root: PathBuf::from("/srv/projects"),
        agent_home: PathBuf::from("/home/dune-agent"),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        agent: agent.clone(),
        serve: agent,
        setpriv: PathBuf::from("/usr/bin/setpriv"),
        bwrap: PathBuf::from("/usr/bin/bwrap"),
        sh: PathBuf::from("/bin/sh"),
        git: PathBuf::from("/nix/var/nix/profiles/default/bin/git"),
        holders: Holders::default(),
        pending: Pending::default(),
    }
}

fn clone_command(ctx: &Context) -> Vec<OsString> {
    sandboxed_command(
        ctx,
        &clone_spec(ctx, "demo", |_| None),
        &clone_argv(ctx, "demo", "https://example.com/demo.git"),
    )
}

#[test]
fn the_clone_runs_git_inside_bwrap_as_the_agent() {
    let mut expected =
        words("/usr/bin/setpriv --reuid dune-agent --regid dune-agent --clear-groups /bin/sh -c");

    expected.push("umask 022 && exec \"$@\"".into());
    expected.extend(words(&format!(
        "sh /usr/bin/bwrap {COMMON} \
         --bind /srv/projects/demo /work/demo \
         --chdir /work/demo \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH} \
         --setenv GIT_ALLOW_PROTOCOL https:ssh \
         -- /nix/var/nix/profiles/default/bin/git \
         -c core.hooksPath=/dev/null -c core.fsmonitor=false \
         -c user.name=dune -c user.email=dune@localhost \
         clone --quiet -- https://example.com/demo.git /work/demo"
    )));

    assert_eq!(clone_command(&launcher_context()), expected);
    assert_eq!(
        GIT_BASE_ARGS.map(OsString::from),
        expected[expected.len() - 13..expected.len() - 5]
    );
}

#[test]
fn the_clone_sandbox_binds_no_account_and_no_other_project() {
    let ctx = launcher_context();
    let spec = clone_spec(&ctx, "demo", |_| None);
    let argv = clone_command(&ctx);
    let binds: Vec<_> = argv
        .windows(3)
        .filter(|window| window[0] == "--bind")
        .map(|window| (window[1].clone(), window[2].clone()))
        .collect();

    assert_eq!(spec.account, None);
    assert_eq!(
        binds,
        vec![("/srv/projects/demo".into(), "/work/demo".into())]
    );

    for word in &argv {
        let word = word.to_string_lossy();

        assert!(!word.contains("accounts"), "{word} is bound");
        assert!(!word.contains("CONFIG_DIR"), "{word} is set");
        assert!(
            word != "/srv/projects" && word != "/work",
            "{word} is bound"
        );
    }
}

#[test]
fn a_repo_with_worktrees_binds_them_read_write_under_their_name() {
    let spec = spec(
        WorkDir::Repo {
            source: PathBuf::from("/srv/projects/demo"),
            name: "demo".to_owned(),
            worktrees: Some(PathBuf::from("/srv/projects/.dune-worktrees/demo")),
        },
        None,
    );

    let expected = words(&format!(
        "{COMMON} \
         --bind /srv/projects/demo /work/demo \
         --bind /srv/projects/.dune-worktrees/demo /work/.dune-worktrees/demo \
         --chdir /work/demo \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH}"
    ));

    assert_eq!(sandbox_argv(&spec), expected);
    assert_eq!(spec.work_dir(), PathBuf::from("/work/demo"));
    assert_eq!(spec.work_source(), PathBuf::from("/srv/projects/demo"));
}

#[test]
fn the_clone_sandbox_gets_only_the_ca_files_it_can_see() {
    let ctx = launcher_context();
    let nix = "/nix/var/nix/profiles/default/etc/ssl/certs/ca-bundle.crt";
    let inherited = |name: &str| match name {
        "NIX_SSL_CERT_FILE" => Some("/etc/ssl/certs/ca-bundle.crt".into()),
        "SSL_CERT_FILE" => Some(nix.into()),
        "GIT_SSL_CAINFO" => Some("/home/me/ca.crt".into()),
        _ => None,
    };

    let expected: Vec<(String, OsString)> = [
        ("GIT_ALLOW_PROTOCOL", "https:ssh"),
        ("NIX_SSL_CERT_FILE", "/etc/ssl/certs/ca-bundle.crt"),
        ("SSL_CERT_FILE", nix),
    ]
    .map(|(key, value)| (key.to_owned(), value.into()))
    .into();

    assert_eq!(clone_spec(&ctx, "demo", inherited).setenv, expected);

    // Outside the bound paths, or escaping them, a CA file is not passed.
    for path in [
        "/home/me/ca.crt",
        "/etc/ssl/../shadow",
        "etc/ssl/ca",
        "/etc/sslx/ca",
    ] {
        let only = |name: &str| (name == "GIT_SSL_CAINFO").then(|| OsString::from(path));

        assert_eq!(clone_spec(&ctx, "demo", only).setenv.len(), 1, "{path}");
    }
}
