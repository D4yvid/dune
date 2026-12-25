//! Restarting `dune serve`: the command and the backoff.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use dune_launcher::supervise::{Backoff, ServeSpec, serve_argv};

fn spec(data_dir: Option<&str>) -> ServeSpec {
    ServeSpec {
        setpriv: PathBuf::from("/bin/setpriv"),
        serve_user: "dune".to_owned(),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        data_dir: data_dir.map(PathBuf::from),
        socket: PathBuf::from("/run/dune/launcher.sock"),
        args: vec!["--fixtures".into()],
    }
}

fn os(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

#[test]
fn serve_runs_as_the_serve_user_with_the_launcher_socket() {
    assert_eq!(
        serve_argv(&spec(Some("/var/lib/dune"))),
        os(&[
            "/bin/setpriv",
            "--reuid",
            "dune",
            "--regid",
            "dune",
            "--init-groups",
            "env",
            "HOME=/var/lib/dune",
            "/usr/local/bin/dune",
            "serve",
            "--fixtures",
            "--launcher",
            "/run/dune/launcher.sock",
        ])
    );
}

#[test]
fn without_a_data_dir_home_is_left_alone() {
    let argv = serve_argv(&spec(None));

    assert!(!argv.iter().any(|word| word == "env"));
    assert_eq!(argv[6], "/usr/local/bin/dune");
}

#[test]
fn the_backoff_doubles_up_to_thirty_seconds() {
    let mut backoff = Backoff::default();
    let quick = Duration::from_secs(2);
    let delays: Vec<u64> = (0..8)
        .map(|_| backoff.after_exit(quick).as_secs())
        .collect();

    assert_eq!(delays, [1, 2, 4, 8, 16, 30, 30, 30]);
}

#[test]
fn a_minute_up_resets_the_backoff() {
    let mut backoff = Backoff::default();

    for _ in 0..5 {
        backoff.after_exit(Duration::from_secs(1));
    }

    assert_eq!(
        backoff.after_exit(Duration::from_secs(60)),
        Duration::from_secs(1)
    );
    assert_eq!(
        backoff.after_exit(Duration::from_secs(1)),
        Duration::from_secs(2)
    );
}
