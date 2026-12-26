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
async fn a_closed_sleeping_session_with_nothing_to_do_wakes_idle_without_an_agent() {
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
    // Far enough out that the restart is done long before the reset.
    let (mut env, counting) = counting_env(&claude_limit_in(LIMIT, 429, 4)).await;
    let working = sleeper(&mut env, "work").await;
    let until = working.sleep_until.unwrap();
    let parked = env.stop().await;

    // Its agent is gone too: the wake starts a new one.
    lose_holder(&counting, &parked, &working.id).await;

    let (counting, started) = Counting::arc(parked.root.path(), parked.state.path());
    let mut env = restart_timed(parked, counting).await;
    let shown_now = shown(&mut env, &working.id).await;

    // Still asleep until the same reset.
    assert_eq!(shown_now.state, SessionState::Sleeping);
    assert_eq!(shown_now.sleep_until, Some(until));

    let woken = reaches(&mut env, &working.id, SessionState::Idle).await;

    // Never before its time (no wake grace).
    assert!(
        now_millis() >= until,
        "woke {} ms early",
        until - now_millis()
    );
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

#[tokio::test]
async fn a_stale_sleeping_row_with_no_sleep_wakes_at_start_and_sends_its_queue() {
    let (mut env, counting) = counting_env(&claude_limit(LIMIT, 429)).await;
    let working = sleeper(&mut env, "work").await;

    prompt(&mut env.client, &working.id, "later-prompt").await;

    let parked = env.stop().await;

    lose_holder(&counting, &parked, &working.id).await;
    // What a crash between the wake and its bookkeeping leaves: a `sleeping` row, no sleep.
    forget_sleep(&parked, "acp-command", "default").await;

    let (counting, _) = Counting::arc(parked.root.path(), parked.state.path());
    let mut env = restart_timed(parked, counting).await;

    reaches(&mut env, &working.id, SessionState::Idle).await;

    // The queued prompt, not `continue`: the queue wins at a wake.
    assert_eq!(said(&items_of(&mut env, &working.id).await), "got queued");
}

#[tokio::test]
async fn a_sleep_that_ended_while_the_daemon_was_down_wakes_the_re_attached_session() {
    let (mut env, _) = counting_env(&claude_limit(LIMIT, 429)).await;
    let working = sleeper(&mut env, "work").await;
    let until = working.sleep_until.unwrap();
    let parked = env.stop().await;

    // The reset passes while the daemon is down (bounded by the reset itself).
    while now_millis() <= until {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let (counting, _) = Counting::arc(parked.root.path(), parked.state.path());
    let mut env = restart_timed(parked, counting).await;

    reaches(&mut env, &working.id, SessionState::Idle).await;

    assert_eq!(said(&items_of(&mut env, &working.id).await), "got continue");
}

#[tokio::test]
async fn a_wake_clears_the_cut_of_a_session_that_is_not_asleep() {
    let (mut env, _) = counting_env(&claude_limit(LIMIT, 429)).await;
    let working = sleeper(&mut env, "work").await;
    let parked = env.stop().await;

    // The row says idle (as a wake that was half done leaves it) but still carries the cut.
    mark_idle_and_cut(&parked, &working.id).await;

    let mut parked = parked;

    // Each round runs a daemon; the clock wakes the account once its reset comes.
    for _ in 0..40 {
        let (counting, _) = Counting::arc(parked.root.path(), parked.state.path());
        let env = restart_timed(parked, counting).await;

        parked = env.stop().await;

        if !cut_of(&parked, &working.id).await {
            return;
        }
    }

    panic!("the wake left the cut mark on an idle session");
}
