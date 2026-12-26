//! Restarting `dune serve`: the command and the backoff.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dune_launcher::supervise::{
    Backoff, ServeSpec, StopSignal, check_serve_args, run, serve_argv, serve_home,
};
use dune_launcher::{Holders, Pending};

fn spec(home: &str) -> ServeSpec {
    ServeSpec {
        setpriv: PathBuf::from("/bin/setpriv"),
        serve_user: "dune".to_owned(),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        home: PathBuf::from(home),
        socket: PathBuf::from("/run/dune/launcher.sock"),
        agent_user: "dune-agent".to_owned(),
        mcp_socket: PathBuf::from("/run/dune-mcp/mcp.sock"),
        nixpkgs: "github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6".to_owned(),
        args: vec!["--fixtures".into()],
    }
}

fn os(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

#[test]
fn serve_runs_as_the_serve_user_with_the_launcher_socket() {
    assert_eq!(
        serve_argv(&spec("/var/lib/dune")),
        os(&[
            "/bin/setpriv",
            "--reuid",
            "dune",
            "--regid",
            "dune",
            "--init-groups",
            "env",
            "HOME=/var/lib/dune",
            "DUNE_BIN=/usr/local/bin/dune",
            "DUNE_AGENT_USER=dune-agent",
            "DUNE_MCP_SOCKET=/run/dune-mcp/mcp.sock",
            "DUNE_NIXPKGS=github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6",
            "/usr/local/bin/dune",
            "serve",
            "--fixtures",
            "--launcher",
            "/run/dune/launcher.sock",
        ])
    );
}

#[test]
fn without_a_data_dir_home_is_the_serve_users_home() {
    let passwd = "root:x:0:0::/root:/bin/sh\ndune:x:900:900::/srv/dune:/sbin/nologin\n";

    assert_eq!(
        serve_home(Some(Path::new("/var/lib/dune")), passwd, "dune"),
        Some(PathBuf::from("/var/lib/dune"))
    );
    assert_eq!(
        serve_home(None, passwd, "dune"),
        Some(PathBuf::from("/srv/dune"))
    );
    assert_eq!(serve_home(None, passwd, "nobody"), None);
}

#[test]
fn a_launcher_flag_among_the_serve_args_is_refused() {
    assert!(check_serve_args(&os(&["--fixtures", "--listen", "0.0.0.0:1"])).is_ok());

    for args in [
        os(&["--launcher", "/tmp/x"]),
        os(&["--launcher=/tmp/x"]),
        os(&["--fixtures", "--launcher"]),
        os(&["--mcp-socket", "/tmp/x"]),
        os(&["--mcp-socket=/tmp/x"]),
    ] {
        let error = check_serve_args(&args).unwrap_err();

        let flag = if args.iter().any(|arg| arg.to_string_lossy().contains("mcp")) {
            "--mcp-socket"
        } else {
            "--launcher"
        };

        assert!(error.contains(flag), "{error}");
    }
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

/// The accept loop must stop at the signal, not after serve's grace period: no spawn may start
/// during shutdown.
#[tokio::test(flavor = "multi_thread")]
async fn the_stop_is_announced_before_serve_has_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let setpriv = dir.path().join("setpriv");

    // A serve that ignores SIGTERM, so stopping it takes the whole grace period.
    std::fs::write(&setpriv, "#!/bin/sh\ntrap '' TERM\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&setpriv, std::fs::Permissions::from_mode(0o755)).unwrap();

    let spec = ServeSpec {
        setpriv,
        ..spec("/tmp")
    };

    let mut stop = StopSignal::new().unwrap();
    let announced = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&announced);
    let task = tokio::spawn(async move {
        run(
            &spec,
            &Holders::default(),
            &Pending::default(),
            &mut stop,
            move || {
                flag.store(true, Ordering::SeqCst);
            },
        )
        .await;
    });

    tokio::time::sleep(Duration::from_millis(300)).await;
    rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::TERM)
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(announced.load(Ordering::SeqCst));
    assert!(!task.is_finished());

    task.abort();
}
