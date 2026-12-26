//! The holder command line and its scrubbed environment.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::sandbox::{Account, SandboxSpec, WorkDir, sandbox_argv};
use dune_launcher::spawn::{HolderSpec, holder_argv, holder_env};

const SESSION_DIR: &str = "/home/dune-agent/.local/state/dune/sessions/s_0123456789abcdef";

fn spec() -> HolderSpec {
    HolderSpec {
        setpriv: PathBuf::from("/bin/setpriv"),
        bwrap: PathBuf::from("/bin/bwrap"),
        sandbox: SandboxSpec {
            agent_user: "dune-agent".to_owned(),
            agent_home: PathBuf::from("/home/dune-agent"),
            dune_bin: PathBuf::from("/usr/local/bin/dune"),
            work: WorkDir::Project {
                source: PathBuf::from("/srv/work/demo"),
                name: "demo".to_owned(),
            },
            setenv: Vec::new(),
            mcp_dir: None,
            env: None,
            account: Some(Account {
                dir: PathBuf::from("/home/dune-agent/.config/dune/accounts/main"),
                var: Some("CODEX_HOME"),
            }),
        },
        session: "s_0123456789abcdef".to_owned(),
        session_dir: PathBuf::from(SESSION_DIR),
        client_uid: 900,
        engine_argv: vec!["/usr/local/bin/dune".into(), "acp".into(), "codex".into()],
    }
}

fn os(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

#[test]
fn the_holder_runs_as_the_agent_outside_the_sandbox() {
    let spec = spec();
    let mut expected = os(&[
        "/bin/setpriv",
        "--reuid",
        "dune-agent",
        "--regid",
        "dune-agent",
        "--clear-groups",
        "/usr/local/bin/dune",
        "hold",
        "--session",
        "s_0123456789abcdef",
        "--dir",
        SESSION_DIR,
        "--cwd",
        "/srv/work/demo",
        "--client-uid",
        "900",
        "--",
        "/bin/bwrap",
    ]);

    expected.extend(sandbox_argv(&spec.sandbox));
    expected.extend(os(&["--", "/usr/local/bin/dune", "acp", "codex"]));

    assert_eq!(holder_argv(&spec), expected);
}

#[test]
fn the_holder_starts_bwrap_as_its_agent() {
    let argv = holder_argv(&spec());
    let hold = argv.iter().position(|word| word == "hold").unwrap();
    let separator = argv.iter().position(|word| word == "--").unwrap();

    assert_eq!(argv[hold - 1], "/usr/local/bin/dune");
    assert!(hold < separator);
    assert_eq!(argv[separator + 1], "/bin/bwrap");
    assert!(!argv[..separator].contains(&OsString::from("/bin/bwrap")));
}

#[test]
fn the_holder_gets_the_daemon_uid_as_client_uid() {
    let argv = holder_argv(&spec());
    let at = argv.iter().position(|word| word == "--client-uid").unwrap();

    assert_eq!(argv[at + 1], "900");
}

#[test]
fn the_environment_is_the_allowlist_only() {
    let inherited = |name: &str| match name {
        "LANG" => Some(OsString::from("C.UTF-8")),
        "TERM" => Some(OsString::from("xterm")),
        "DUNE_SERVER_PASSWORD" => Some(OsString::from("secret")),
        _ => None,
    };

    let requested = BTreeMap::from([("DUNE_HOLD_IDLE_TTL".to_owned(), "60".to_owned())]);
    let env: BTreeMap<OsString, OsString> = holder_env(&spec(), &requested, inherited)
        .into_iter()
        .collect();

    // The holder runs outside the sandbox: never through the agent's own profile.
    let path = "/nix/var/nix/profiles/default/bin";
    let expected: BTreeMap<OsString, OsString> = [
        ("PATH", path),
        ("HOME", "/home/dune-agent"),
        ("USER", "dune-agent"),
        ("LANG", "C.UTF-8"),
        ("TERM", "xterm"),
        ("CODEX_HOME", "/home/dune-agent/.config/dune/accounts/main"),
        ("DUNE_HOLD_IDLE_TTL", "60"),
    ]
    .into_iter()
    .map(|(key, value)| (key.into(), value.into()))
    .collect();

    assert_eq!(env, expected);
}

#[test]
fn lang_and_term_are_left_out_when_unset() {
    let env = holder_env(&spec(), &BTreeMap::new(), |_| None);

    assert!(env.iter().all(|(key, _)| key != "LANG" && key != "TERM"));
}
