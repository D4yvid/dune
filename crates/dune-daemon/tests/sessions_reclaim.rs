//! Reclaiming idle agents: an idle agent with a resume token is stopped and resumed by the next
//! prompt; one without a token, and anything in flight, keeps its agent.
#![allow(clippy::unwrap_used)]

mod support;

use std::time::Duration;

use dune_daemon::agents::SessionTimings;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, Reply};
use support::restart_env::{errors, idle_transcript, said, until_said};
use support::sessions_doubles::{END_TURN, shell_profile};
use support::sessions_env::*;

/// Agents idle for 300 ms are reclaimed; tasks idle for 200 ms are evicted.
fn reclaiming() -> SessionTimings {
    SessionTimings {
        idle_ttl: Duration::from_millis(200),
        reclaim_ttl: Duration::from_millis(300),
        ..SessionTimings::default()
    }
}

/// A fake session that answered `hi` and is idle; returns its id.
async fn warmed(env: &mut Env) -> String {
    let id = start(&mut env.client, Some("hi")).await.id;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    id
}

#[tokio::test]
async fn an_idle_agent_is_reclaimed_and_the_next_prompt_resumes_it() {
    let mut env = env_timed(vec![fake_profile()], None, reclaiming()).await;
    let id = warmed(&mut env).await;
    let socket = holder_socket(env.state.path(), &id);

    assert!(eventually(|| !listens(&socket)).await);
    assert!(eventually(|| env.server.sessions.live_ids().is_empty()).await);
    assert_eq!(listed(&mut env.client).await[0].state, SessionState::Idle);

    prompt(&mut env.client, &id, "again").await;
    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &id).await;

    assert!(agent_texts(&items).pop().unwrap().ends_with("again"));
    // The new agent resumed the conversation from the stored token.
    assert!(said(&items).contains("resumed fake-"), "{items:?}");
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn an_idle_agent_without_a_resume_token_is_kept() {
    let profile = shell_profile(&[END_TURN, END_TURN]);
    let mut env = env_timed(vec![profile], None, reclaiming()).await;
    let id = warmed(&mut env).await;
    let socket = holder_socket(env.state.path(), &id);

    tokio::time::sleep(Duration::from_millis(1000)).await;

    assert!(listens(&socket));
    assert_eq!(env.server.sessions.live_ids(), std::slice::from_ref(&id));
}

#[tokio::test]
async fn a_turn_longer_than_the_reclaim_ttl_ends_normally() {
    let mut env = env_timed(vec![fake_profile()], None, reclaiming()).await;
    let id = warmed(&mut env).await;

    prompt(&mut env.client, &id, "sleep 2").await;

    let items = until_said(&mut env, &id, "tick 2", 5).await;

    assert!(
        matches!(items.last(), Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "end_turn"),
        "{items:?}"
    );
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn a_permission_open_past_the_reclaim_ttl_can_be_answered() {
    let mut env = env_timed(vec![fake_profile()], None, reclaiming()).await;
    let id = warmed(&mut env).await;

    prompt(&mut env.client, &id, "ask").await;
    state(&mut env.client, SessionState::WaitingOwner).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;

    let items = transcript(&mut env.client, &id).await;
    let Some(SessionItem::Permission { request_id, .. }) = items.last() else {
        panic!("expected an open permission, got {items:?}");
    };
    let answer = Command::PermissionAnswer {
        session_id: id.clone(),
        request_id: request_id.clone(),
        option_id: "allow".to_owned(),
    };

    assert_eq!(ask(&mut env.client, "answer", answer).await, Reply::Ok);

    let items = idle_transcript(&mut env, &id, 5).await;

    assert_eq!(agent_texts(&items).last().unwrap(), "answer: allow");
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn a_prompt_queued_past_the_reclaim_ttl_is_sent() {
    let mut env = env_timed(vec![fake_profile()], None, reclaiming()).await;
    let id = warmed(&mut env).await;

    prompt(&mut env.client, &id, "sleep 1").await;
    prompt(&mut env.client, &id, "later").await;

    let items = until_said(&mut env, &id, "echo: later", 5).await;

    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn transcript_reads_do_not_keep_an_idle_agent_alive() {
    let mut env = env_timed(vec![fake_profile()], None, reclaiming()).await;
    let id = warmed(&mut env).await;
    let socket = holder_socket(env.state.path(), &id);

    for _ in 0..15 {
        transcript(&mut env.client, &id).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    assert!(!listens(&socket));
}
