//! Steering a running turn, queued prompts and stop, with the direct spawner running
//! `dune acp fake` (and a shell agent for a turn that never ends).
#![allow(clippy::unwrap_used)]

mod support;

use std::time::{Duration, Instant};

use dune_daemon::agents::SessionTimings;
use dune_proto::Reply;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use support::restart_env::*;
use support::sessions_doubles::shell_profile;
use support::sessions_env::*;

fn is_user(item: &SessionItem, wanted: &str, pending: bool) -> bool {
    matches!(item, SessionItem::User { text, pending: p, .. } if text == wanted && *p == pending)
}

#[tokio::test]
async fn a_steer_during_a_turn_joins_it() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    assert!(matches!(
        steer(&mut env, &id, "left").await,
        Reply::Session { .. }
    ));

    let items = idle_transcript(&mut env, &id, 10).await;
    let turns = turns(&items);
    let [_, steered] = turns.as_slice() else {
        panic!("expected two turns, got {items:?}");
    };

    assert!(
        steered.iter().any(|item| is_user(item, "left", false)),
        "{steered:?}"
    );
    assert!(said(steered).contains("steered: left"), "{steered:?}");
    assert!(said(steered).contains("tick 3"), "{steered:?}");
    assert!(matches!(
        steered.last(),
        Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "end_turn"
    ));
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn a_prompt_during_a_turn_is_queued_and_sent_after_it() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 2").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    let queued = prompt(&mut env.client, &id, "later").await;

    assert_eq!(queued.state, SessionState::Working);

    let shown = transcript(&mut env.client, &id).await;

    assert!(
        shown.iter().any(|item| is_user(item, "later", true)),
        "{shown:?}"
    );

    let items = idle_transcript(&mut env, &id, 10).await;
    let turns = turns(&items);
    let [_, slept, later] = turns.as_slice() else {
        panic!("expected three turns, got {items:?}");
    };

    assert!(said(slept).contains("tick 2"), "{slept:?}");
    assert!(!said(slept).contains("echo: later"), "{slept:?}");
    assert!(said(later).starts_with("echo: later"), "{later:?}");
    assert!(items.iter().any(|item| is_user(item, "later", false)));
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn two_devices_prompting_at_once_never_interleave_turns() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;
    let token = env.server.login("phone").await;
    let mut phone = env.server.ws(&token).await;

    phone.hello(None).await;

    let (laptop, phone) = tokio::join!(
        prompt(&mut env.client, &id, "sleep 1"),
        prompt(&mut phone, &id, "two"),
    );

    assert_eq!(
        (laptop.id.as_str(), phone.id.as_str()),
        (id.as_str(), id.as_str())
    );

    let items = idle_transcript(&mut env, &id, 10).await;
    let turns = turns(&items);
    let [_, first, second] = turns.as_slice() else {
        panic!("expected three turns, got {items:?}");
    };

    let mut answers = [said(first), said(second)];

    answers.sort();

    assert_eq!(answers[0], "echo: two", "{items:?}");
    assert_eq!(answers[1], "tick 1", "{items:?}");
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn stop_cancels_the_running_turn() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 10").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    let asked = Instant::now();

    assert_eq!(stop(&mut env, &id).await, Reply::Ok);

    let items = idle_transcript(&mut env, &id, 5).await;

    assert!(asked.elapsed() < Duration::from_secs(4));
    assert!(
        matches!(
            items.last(),
            Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "cancelled"
        ),
        "{items:?}"
    );
    assert!(!said(&items).contains("tick 3"), "{items:?}");
    assert_eq!(
        stop(&mut env, &id).await,
        Reply::Ok,
        "a stop while idle is a no-op"
    );
}

#[tokio::test]
async fn a_stop_ends_a_turn_the_agent_never_answers() {
    let timings = SessionTimings {
        cancel_grace: Duration::from_millis(300),
        ..SessionTimings::default()
    };
    // The prompt is never answered and the cancel is read by `cat`.
    let mut env = env_timed(vec![shell_profile(&[":"])], None, timings).await;
    let session = start(&mut env.client, Some("hi")).await;

    assert_eq!(session.state, SessionState::Working);

    assert_eq!(stop(&mut env, &session.id).await, Reply::Ok);

    let items = idle_transcript(&mut env, &session.id, 5).await;

    assert!(
        matches!(
            items.last(),
            Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "cancelled"
        ),
        "{items:?}"
    );
    assert_eq!(
        errors(&items),
        ["the agent did not end the turn after the stop"]
    );
}

/// The first turn answers a steer without ever taking it; the second echoes a prompt that
/// carries the steered text.
const UNTAKEN: [&str; 2] = [
    r#"read l; reply "$(rid "$l")" '{}'; reply "$p" '{"stopReason":"end_turn"}'"#,
    r#"case "$l" in *more*) update '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"got more"}}';; esac; reply "$p" '{"stopReason":"end_turn"}'"#,
];

#[tokio::test]
async fn a_steer_the_agent_never_took_is_sent_after_the_turn() {
    let mut env = env_with(vec![shell_profile(&UNTAKEN)], None).await;
    let id = start(&mut env.client, Some("hi")).await.id;

    assert!(matches!(
        steer(&mut env, &id, "more").await,
        Reply::Session { .. }
    ));

    let items = until_said(&mut env, &id, "got more", 5).await;

    assert!(
        items.iter().any(|item| is_user(item, "more", false)),
        "{items:?}"
    );
    assert_eq!(turns(&items).len(), 2, "{items:?}");
}

#[tokio::test]
async fn prompts_dropped_at_close_are_never_sent_after_a_reopen() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;
    prompt(&mut env.client, &id, "stale").await;
    close(&mut env.client, &id).await;
    prompt(&mut env.client, &id, "fresh").await;
    until_said(&mut env, &id, "fresh", 5).await;
    // Room for a wrongly queued prompt to go out after the turn.
    tokio::time::sleep(Duration::from_millis(500)).await;

    let items = idle_transcript(&mut env, &id, 5).await;

    assert!(!said(&items).contains("stale"), "{items:?}");
    assert!(
        items.iter().any(|item| matches!(
            item,
            SessionItem::User { text, dropped: true, .. } if text == "stale"
        )),
        "{items:?}"
    );
}
