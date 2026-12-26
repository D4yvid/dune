//! The git command `work_sync` runs: dune's argv and environment guard, as the launcher's goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;

use dune_launcher::sandboxed::GIT_BASE_ARGS;
use dune_launcher::worktrees::GIT_ENV;

#[test]
fn git_gets_the_launchers_base_args_and_a_cleared_environment() {
    let dir = tempfile::tempdir().unwrap();
    let probe = dir.path().join("probe");
    let seen = dir.path().join("seen");

    // A stand-in for git that records its argv and its environment.
    std::fs::write(
        &probe,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {0}/args\nenv > {0}/env\n",
            dir.path().display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let lent: Vec<(OsString, OsString)> = vec![("HOME".into(), "/home/x".into())];

    std::fs::create_dir(&seen).unwrap();
    let status = dune_mcp::git::command(probe.as_os_str(), &seen, &lent, &["merge", "x"])
        .status()
        .unwrap();

    assert!(status.success());
    let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
    let mut expected: Vec<&str> = GIT_BASE_ARGS.to_vec();

    expected.extend(["merge", "x"]);
    assert_eq!(args.lines().collect::<Vec<_>>(), expected);

    let env = std::fs::read_to_string(dir.path().join("env")).unwrap();
    let env: BTreeMap<&str, &str> = env.lines().filter_map(|l| l.split_once('=')).collect();
    let mut wanted: BTreeMap<&str, &str> = GIT_ENV.into_iter().collect();

    wanted.extend([
        ("HOME", "/home/x"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("LC_ALL", "C"),
    ]);
    // The shell adds PWD, SHLVL and `_`; nothing of the host's environment is there.
    for (key, value) in &wanted {
        assert_eq!(env.get(key), Some(value), "{key}");
    }

    let extra: Vec<&&str> = env.keys().filter(|k| !wanted.contains_key(**k)).collect();

    assert!(
        extra
            .iter()
            .all(|k| ["PWD", "SHLVL", "_", "OLDPWD"].contains(*k)),
        "{extra:?}"
    );
}
