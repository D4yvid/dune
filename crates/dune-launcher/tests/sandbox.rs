//! The bubblewrap argument set (ADR 0001, option A) for project and projectless sessions.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::sandbox::{Account, SandboxSpec, WorkDir, sandbox_argv};

const ACCOUNT_DIR: &str = "/home/dune-agent/.config/dune/accounts/main";

fn spec(work: WorkDir, account: Option<Account>) -> SandboxSpec {
    SandboxSpec {
        agent_user: "dune-agent".to_owned(),
        agent_home: PathBuf::from("/home/dune-agent"),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        work,
        account,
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
