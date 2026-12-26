//! A close while the daemon re-attaches to the session's holder ends at once: the holder
//! already exists, so there is nothing to wait for, and the session never goes back to idle.
#![allow(clippy::unwrap_used)]

mod support;

use std::time::{Duration, Instant};

use dune_proto::model::session::SessionState;
use support::restart_env::*;
use support::sessions_env::*;
use tokio::net::UnixListener;

/// A holder stand-in that accepts connections and never says hello.
fn mute_holder(socket: &std::path::Path) {
    let listener = UnixListener::bind(socket).unwrap();

    tokio::spawn(async move {
        let mut held = Vec::new();

        while let Ok((stream, _)) = listener.accept().await {
            held.push(stream);
        }
    });
}

#[tokio::test]
async fn a_close_during_a_reattach_finishes_at_once_and_stays_closed() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;
    let socket = holder_socket(env.state.path(), &id);
    let parked = env.stop().await;

    kill_holder_at(&socket).await;
    let _ = std::fs::remove_file(&socket);
    mute_holder(&socket);

    // The daemon's re-attach to the holder hangs on the missing hello.
    let mut env = parked.start().await;
    let began = Instant::now();
    let closed = close(&mut env.client, &id).await;

    assert_eq!(closed.state, SessionState::Closed);
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "{:?}",
        began.elapsed()
    );

    let events = events_until(&mut env.client, |event| {
        is_state(event, SessionState::Closed)
    })
    .await;

    assert!(
        !events
            .iter()
            .any(|event| is_state(event, SessionState::Idle)
                || is_state(event, SessionState::Working)),
        "{events:?}"
    );
}
