//! Quota sleep and wake: a session whose account hits its usage limit sleeps until the reset,
//! its account's other sessions with it, and wakes with the queue or a `continue`.
#![allow(clippy::unwrap_used)]

mod support;

use dune_proto::Command;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use support::quota_env::*;
use support::sessions_env::*;

const LIMIT: &str = "You have hit your limit - resets soon";

fn pending_prompts(items: &[SessionItem]) -> usize {
    items
        .iter()
        .filter(|item| matches!(item, SessionItem::User { pending: true, .. }))
        .count()
}

#[tokio::test]
async fn a_plan_limit_puts_the_session_to_sleep_until_the_reset() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;
    let before = now_secs();
    let session = start(&mut env.client, Some("work")).await;
    let asleep = state(&mut env.client, SessionState::Sleeping).await;
    let after = now_secs();
    let until = asleep.sleep_until.unwrap();

    assert_eq!(asleep.id, session.id);
    assert!(until >= (before + 2) * 1000, "{until}");
    assert!(until <= (after + 2) * 1000, "{until}");

    let items = items_of(&mut env, &session.id).await;
    let errors = error_texts(&items);

    assert!(
        errors.iter().any(|text| text.contains("account default")
            && text.contains("hit its usage limit")
            && text.contains("resumes after 20")),
        "{errors:?}"
    );
}

#[tokio::test]
async fn a_woken_session_continues_its_cut_turn() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;
    let session = sleeper(&mut env, "work").await;

    turn_end(&mut env.client).await;

    let idle = reaches(&mut env, &session.id, SessionState::Idle).await;
    let items = items_of(&mut env, &session.id).await;

    assert_eq!(idle.sleep_until, None);
    assert_eq!(said(&items), "got continue");
}

#[tokio::test]
async fn a_sleeping_turn_does_not_drain_the_queue_before_the_wake() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().join("go");
    let profile = gated_limit_profile(&gate, &claude_limit(LIMIT, 429));
    let mut env = env_timed(vec![profile], None, timings()).await;
    let session = start(&mut env.client, Some("work")).await;

    // The turn is held at the gate: the prompt lands mid-turn, every time.
    prompt(&mut env.client, &session.id, "later-prompt").await;
    std::fs::write(&gate, "").unwrap();
    state(&mut env.client, SessionState::Sleeping).await;

    let items = items_of(&mut env, &session.id).await;

    // Still waiting: the sleep did not send it, and nothing said anything yet.
    assert_eq!(pending_prompts(&items), 1, "{items:?}");
    assert_eq!(said(&items), "");

    turn_end(&mut env.client).await;
    reaches(&mut env, &session.id, SessionState::Idle).await;

    // The queued prompt, not `continue`, is what the wake sends.
    assert_eq!(said(&items_of(&mut env, &session.id).await), "got queued");
}

#[tokio::test]
async fn a_prompt_while_sleeping_is_queued_and_sent_at_wake() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;
    let session = sleeper(&mut env, "work").await;
    let queued = prompt(&mut env.client, &session.id, "later-prompt").await;

    assert_eq!(queued.state, SessionState::Sleeping);

    let items = items_of(&mut env, &session.id).await;

    assert_eq!(pending_prompts(&items), 1);

    turn_end(&mut env.client).await;
    reaches(&mut env, &session.id, SessionState::Idle).await;

    assert_eq!(said(&items_of(&mut env, &session.id).await), "got queued");
}

/// A turn that fails with `message` and no quota rule behind it: its error shows, and the
/// session goes idle without sleeping.
async fn fails_without_sleeping(message: &str, status: u32) {
    let mut env = quota_env(&plain_error(message, status)).await;
    let session = start(&mut env.client, Some("work")).await;
    let mut events = turn_end(&mut env.client).await;

    events.extend(events_until(&mut env.client, |event| is_state(event, SessionState::Idle)).await);

    assert!(
        !events
            .iter()
            .any(|event| is_state(event, SessionState::Sleeping))
    );
    assert!(error_texts(&items_of(&mut env, &session.id).await).contains(&message.to_owned()));
}

#[tokio::test]
async fn an_overloaded_error_does_not_sleep() {
    fails_without_sleeping("Overloaded", 529).await;
}

#[tokio::test]
async fn a_context_limit_does_not_sleep() {
    fails_without_sleeping("prompt is too long: 250000 tokens > 200000 maximum", 400).await;
}

#[tokio::test]
async fn a_codex_quota_error_sleeps_the_account() {
    let mut env = quota_env(&codex_limit()).await;
    let before = now_secs();
    let session = start(&mut env.client, Some("work")).await;
    let asleep = state(&mut env.client, SessionState::Sleeping).await;
    let until = asleep.sleep_until.unwrap();

    assert_eq!(asleep.id, session.id);
    assert!(until >= (before + 2) * 1000, "{until}");
    assert!(until <= (now_secs() + 2) * 1000, "{until}");
}

#[tokio::test]
async fn other_idle_sessions_of_the_account_sleep_too() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;
    let idle = start(&mut env.client, None).await;

    state(&mut env.client, SessionState::Idle).await;

    let working = sleeper(&mut env, "work").await;
    let other = reaches(&mut env, &idle.id, SessionState::Sleeping).await;

    assert_eq!(other.sleep_until, working.sleep_until);

    // Nothing was cut for it: it wakes idle.
    let woken = reaches(&mut env, &idle.id, SessionState::Idle).await;

    assert_eq!(woken.sleep_until, None);
    assert_eq!(said(&items_of(&mut env, &idle.id).await), "");
}

#[tokio::test]
async fn a_new_session_on_a_sleeping_account_queues_its_prompt() {
    let mut env = quota_env(&claude_limit(LIMIT, 429)).await;

    sleeper(&mut env, "work").await;

    let fresh = start(&mut env.client, Some("later-prompt")).await;

    assert_eq!(fresh.state, SessionState::Sleeping);
    assert_eq!(pending_prompts(&items_of(&mut env, &fresh.id).await), 1);

    reaches(&mut env, &fresh.id, SessionState::Idle).await;

    assert_eq!(said(&items_of(&mut env, &fresh.id).await), "got queued");
}

#[tokio::test]
async fn a_session_deleted_while_its_account_sleeps_is_skipped_at_the_wake() {
    let (mut env, counting) = counting_env(&claude_limit(LIMIT, 429)).await;
    let doomed = start(&mut env.client, None).await;

    state(&mut env.client, SessionState::Idle).await;

    let working = sleeper(&mut env, "work").await;

    reaches(&mut env, &doomed.id, SessionState::Sleeping).await;

    let command = Command::SessionDelete {
        session_id: doomed.id.clone(),
    };

    ask(&mut env.client, "delete", command).await;
    reaches(&mut env, &working.id, SessionState::Idle).await;

    let ids: Vec<String> = listed(&mut env.client)
        .await
        .into_iter()
        .map(|session| session.id)
        .collect();

    assert_eq!(ids, std::slice::from_ref(&working.id));
    assert_eq!(said(&items_of(&mut env, &working.id).await), "got continue");
    assert_eq!(
        starts_of(&counting.started, &doomed.id),
        1,
        "only its first start"
    );
}
