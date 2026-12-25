//! Holder spawns that need timing: the holder and its agent outlive the launcher thread that
//! started them, and a second spawn for a pending session is refused.
#![allow(clippy::unwrap_used)]

mod launcher_support;

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use dune_launcher::client::send;
use dune_launcher::protocol::{ErrorCode, Reply};
use launcher_support::{FAKE_BWRAP, FAKE_SETPRIV, SESSION, spawn_request, start_with};

/// `bwrap --die-with-parent` sets a parent-death signal on the agent, and Linux sends it when the
/// *thread* that forked the sandbox exits. Neither the holder nor its agent may die with the
/// short-lived launcher thread that handled the request.
#[test]
fn a_holder_outlives_the_thread_that_spawned_it() {
    let Some(setpriv) = [
        "/usr/bin/setpriv",
        "/usr/sbin/setpriv",
        "/bin/setpriv",
        "/sbin/setpriv",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|path| path.exists()) else {
        return;
    };

    // The stand-in records the agent's pid in its work dir (the scratch dir) before it execs.
    let bwrap = FAKE_BWRAP
        .replace("#!/bin/sh\n", "#!/bin/sh\necho $$ > agent.pid\n")
        .replace(
            "exec \"$@\"",
            &format!("exec {} --pdeathsig KILL \"$@\"", setpriv.display()),
        );

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_keep_alive(std::time::Duration::from_millis(20))
        .build()
        .unwrap();

    runtime.block_on(async {
        let launcher = start_with(FAKE_SETPRIV, &bwrap);
        let reply = send(&launcher.socket, &spawn_request()).await.unwrap();

        let Reply::Holder { socket, pid } = reply else {
            panic!("{reply:?}");
        };

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let pid_file = launcher
            .dir
            .path()
            .join("home/scratch")
            .join(SESSION)
            .join("agent.pid");

        let agent = std::fs::read_to_string(pid_file).unwrap();

        assert!(
            Path::new(&format!("/proc/{pid}")).exists(),
            "the holder died"
        );
        assert!(
            Path::new(&format!("/proc/{}", agent.trim())).exists(),
            "the agent died"
        );
        assert!(UnixStream::connect(&socket).is_ok());

        launcher.holders.kill_all();
    });
}

#[tokio::test(flavor = "multi_thread")]
async fn a_concurrent_second_spawn_for_a_session_is_a_conflict() {
    // A slow setpriv keeps the first spawn pending while the second arrives.
    let launcher = start_with("#!/bin/sh\nsleep 1\nshift 5\nexec \"$@\"\n", FAKE_BWRAP);
    let request = spawn_request();
    let (first, second) = tokio::join!(send(&launcher.socket, &request), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        send(&launcher.socket, &spawn_request()).await
    });

    assert!(matches!(first.unwrap(), Reply::Holder { .. }));
    assert!(
        matches!(
            second.as_ref().unwrap(),
            Reply::Error {
                error: ErrorCode::Conflict,
                ..
            }
        ),
        "{second:?}"
    );

    launcher.holders.kill_all();
}
