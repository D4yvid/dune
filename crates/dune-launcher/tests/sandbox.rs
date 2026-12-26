//! The bubblewrap argument set (ADR 0001, option A) for project and projectless sessions.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::sandbox::{Account, SandboxSpec, WorkDir, sandbox_argv};
use support::golden::{COMMON, PATH, words};

mod support;

const ACCOUNT_DIR: &str = "/home/dune-agent/.config/dune/accounts/main";

fn spec(work: WorkDir, account: Option<Account>) -> SandboxSpec {
    SandboxSpec {
        agent_user: "dune-agent".to_owned(),
        agent_home: PathBuf::from("/home/dune-agent"),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        work,
        account,
        setenv: Vec::new(),
        mcp_dir: None,
        env: None,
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
fn a_worktree_session_sees_its_worktree_and_the_git_dir_only() {
    let worktree = "/srv/projects/.dune-worktrees/demo/s_0123456789abcdef";
    let spec = spec(
        WorkDir::Worktree {
            git_dir: PathBuf::from("/srv/projects/demo/.git"),
            source: PathBuf::from(worktree),
            name: "demo".to_owned(),
            session: "s_0123456789abcdef".to_owned(),
        },
        None,
    );

    let inside = "/work/.dune-worktrees/demo/s_0123456789abcdef";
    let expected = words(&format!(
        "{COMMON} \
         --bind /srv/projects/demo/.git /work/demo/.git \
         --bind {worktree} {inside} \
         --chdir {inside} \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH}"
    ));

    let argv = sandbox_argv(&spec);

    assert_eq!(argv, expected);
    assert_eq!(spec.work_dir(), PathBuf::from(inside));
    assert_eq!(spec.work_source(), PathBuf::from(worktree));
    assert!(
        !argv
            .windows(2)
            .any(|pair| pair[0] == "/srv/projects/demo" || pair[1] == "/work/demo")
    );
}

#[test]
fn the_mcp_dir_is_bound_read_only() {
    let mut spec = scratch_spec();

    spec.mcp_dir = Some(PathBuf::from("/run/dune-mcp"));

    let expected = words(&format!(
        "--die-with-parent --unshare-pid --unshare-ipc --unshare-uts --new-session \
         --ro-bind /nix/store /nix/store \
         --ro-bind /nix/var/nix/profiles /nix/var/nix/profiles \
         --bind-try /nix/var/nix/daemon-socket /nix/var/nix/daemon-socket \
         --proc /proc --dev /dev \
         --tmpfs /tmp --tmpfs /home/dune-agent \
         --ro-bind /usr/local/bin/dune /usr/local/bin/dune \
         --ro-bind-try /run/dune-mcp /run/dune-mcp \
         --ro-bind-try /etc/passwd /etc/passwd \
         --ro-bind-try /etc/group /etc/group \
         --ro-bind-try /etc/resolv.conf /etc/resolv.conf \
         --ro-bind-try /etc/hosts /etc/hosts \
         --ro-bind-try /etc/nsswitch.conf /etc/nsswitch.conf \
         --ro-bind-try /etc/ssl /etc/ssl \
         --bind /home/dune-agent/scratch/s_0123456789abcdef /work/scratch \
         --chdir /work/scratch \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH}"
    ));

    assert_eq!(sandbox_argv(&spec), expected);
}

#[test]
fn without_an_mcp_dir_nothing_of_it_is_bound() {
    for word in sandbox_argv(&scratch_spec()) {
        assert!(!word.to_string_lossy().contains("mcp"), "{word:?}");
    }
}
