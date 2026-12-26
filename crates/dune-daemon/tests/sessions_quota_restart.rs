//! Quota sleep across a daemon restart: the stored sleep wakes its sessions on time, whether
//! their agents still run or not.
#![allow(clippy::unwrap_used)]

mod support;

use dune_daemon::agents::Spawner;
use dune_proto::model::session::SessionState;
use support::quota_env::*;
use support::sessions_env::*;

const LIMIT: &str = "You have hit your limit - resets soon";

/// Stops `session`'s holder through `spawner` and waits until its socket is gone.
async fn lose_holder(spawner: &Counting, parked: &support::restart_env::Parked, session: &str) {
    let socket = holder_socket(parked.state.path(), session);

    spawner.kill_holder(session).await.unwrap();

    assert!(eventually(|| !listens(&socket)).await, "the holder stays");
}

#[tokio::test]
async fn a_sleeping_session_with_nothing_to_do_wakes_idle_without_an_agent() {
    let (mut env, counting) = counting_env(&claude_limit(LIMIT, 429)).await;
    let idle = start(&mut env.client, None).await;

    state(&mut env.client, SessionState::Idle).await;

    let working = sleeper(&mut env, "work").await;

    reaches(&mut env, &idle.id, SessionState::Sleeping).await;

    // The daemon goes away with the sleep running; the idle session's agent goes too.
    let parked = env.stop().await;

    lose_holder(&counting, &parked, &idle.id).await;

    let (counting, started) = Counting::arc(parked.root.path(), parked.state.path());
    let mut env = restart_timed(parked, counting).await;

    reaches(&mut env, &working.id, SessionState::Idle).await;
    reaches(&mut env, &idle.id, SessionState::Idle).await;

    assert_eq!(said(&items_of(&mut env, &working.id).await), "got continue");
    assert_eq!(
        starts_of(&started, &idle.id),
        0,
        "no agent for the idle one"
    );
}

#[tokio::test]
async fn the_sleep_survives_a_daemon_restart() {
    let (mut env, counting) = counting_env(&claude_limit(LIMIT, 429)).await;
    let working = sleeper(&mut env, "work").await;
    let until = working.sleep_until.unwrap();
    let parked = env.stop().await;

    // Its agent is gone too: the wake starts a new one.
    lose_holder(&counting, &parked, &working.id).await;

    let (counting, started) = Counting::arc(parked.root.path(), parked.state.path());
    let mut env = restart_timed(parked, counting).await;
    let shown_now = shown(&mut env, &working.id).await;

    // Asleep until the same reset, or already woken, never before its time.
    if shown_now.state == SessionState::Sleeping {
        assert_eq!(shown_now.sleep_until, Some(until));
    }

    let woken = reaches(&mut env, &working.id, SessionState::Idle).await;

    assert!(now_secs() * 1000 + 1000 >= until);
    assert_eq!(woken.sleep_until, None);
    assert_eq!(said(&items_of(&mut env, &working.id).await), "got continue");
    assert_eq!(starts_of(&started, &working.id), 1);
}

#[tokio::test]
async fn a_sleeping_session_whose_agent_still_runs_is_re_attached_and_continues() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;
    let working = sleeper(&mut env, "work").await;
    let parked = env.stop().await;
    let spawner = std::sync::Arc::new(spawner(parked.root.path(), parked.state.path()));
    let mut env = restart_timed(parked, spawner).await;

    reaches(&mut env, &working.id, SessionState::Idle).await;

    assert_eq!(said(&items_of(&mut env, &working.id).await), "got continue");
}
