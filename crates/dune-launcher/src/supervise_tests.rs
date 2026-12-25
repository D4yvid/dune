use std::path::Path;
use std::process::Stdio;

use tokio::time::Instant;

use super::*;

/// A serve that ignores SIGTERM, so it is killed only once the grace period runs out. It
/// touches `ready` after its `trap`, and this returns only then (bounded in real time), so the
/// SIGTERM sent later is really ignored.
fn stubborn_serve(ready: &Path) -> Child {
    let serve = tokio::process::Command::new("/bin/sh")
        .args(["-c", "trap '' TERM; : > \"$0\"; exec sleep 60"])
        .arg(ready)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    // Real time on purpose: tokio's clock is paused in these tests.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    while !ready.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "serve never got ready"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    serve
}

/// Paused clock: serve's grace period and the drain both run out on their timeouts, so a
/// sequential shutdown takes 13 s of tokio time and a concurrent one 8 s.
#[tokio::test(start_paused = true)]
async fn the_spawn_drain_runs_during_serves_grace_period() {
    let dir = tempfile::tempdir().unwrap();
    let serve = stubborn_serve(&dir.path().join("ready"));
    let pending = Pending::default();
    let _in_flight = pending.claim("s_0123456789abcdef").unwrap();
    let started = Instant::now();

    shut_down(Some(serve), &Holders::default(), &pending).await;

    let took = started.elapsed();

    assert!(
        took >= STOP_GRACE,
        "serve was not given its grace: {took:?}"
    );
    assert!(
        took < STOP_GRACE + Duration::from_secs(1),
        "shutdown took {took:?}"
    );
}
