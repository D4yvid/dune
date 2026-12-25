use std::process::Stdio;

use tokio::time::Instant;

use super::*;

/// A serve that ignores SIGTERM, so it is killed only after the whole grace period.
fn stubborn_serve() -> Child {
    tokio::process::Command::new("/bin/sh")
        .args(["-c", "trap '' TERM; exec sleep 60"])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_spawn_drain_runs_during_serves_grace_period() {
    let pending = Pending::default();
    let _in_flight = pending.claim("s_0123456789abcdef").unwrap();
    let started = Instant::now();

    shut_down(Some(stubborn_serve()), &Holders::default(), &pending).await;

    assert!(
        started.elapsed() < STOP_GRACE + Duration::from_secs(1),
        "shutdown took {:?}",
        started.elapsed()
    );
}
