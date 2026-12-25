//! Re-attaching to live holders: after a daemon restart, and after a lost holder connection.
#![allow(clippy::unwrap_used)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, Reply};
use support::intruder::intrude;
use support::restart_env::*;
use support::sessions_doubles::{END_TURN, Slow, shell_profile};
use support::sessions_env::*;

const LOST: &str = "some agent output was lost while dune was down";

fn ticks_once(items: &[SessionItem], last: u32) {
    let text = said(items);

    for tick in 1..=last {
        assert_eq!(text.matches(&format!("tick {tick}")).count(), 1, "{text}");
    }
}

fn ends_the_turn(items: &[SessionItem]) {
    assert!(
        matches!(items.last(), Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "end_turn"),
        "{items:?}"
    );
}

/// `sleep 4`, a daemon that goes away after `tick 1` (gracefully, or as in a crash), and a new
/// one on the same data dir.
async fn restart_mid_turn(crash: bool) {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 4").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    let parked = if crash {
        env.crash().await
    } else {
        env.stop().await
    };
    let mut env = parked.start().await;
    let items = idle_transcript(&mut env, &id, 10).await;

    ticks_once(&items, 4);
    ends_the_turn(&items);
    assert_eq!(turns(&items).len(), 2, "{items:?}");
    assert_eq!(errors(&items), Vec::<String>::new());

    let prompts = items
        .iter()
        .filter(|item| matches!(item, SessionItem::User { text, .. } if text == "sleep 4"));

    assert_eq!(prompts.count(), 1);
}

#[tokio::test]
async fn the_daemon_restarts_mid_turn_and_the_turn_completes_once() {
    restart_mid_turn(false).await;
}

#[tokio::test]
async fn the_daemon_crashes_mid_turn_and_the_turn_completes_once() {
    restart_mid_turn(true).await;
}

#[tokio::test]
async fn a_prompt_queued_just_before_a_restart_is_sent_after_the_turn() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 2").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;
    prompt(&mut env.client, &id, "later").await;

    let mut env = env.stop().await.start().await;
    let items = until_said(&mut env, &id, "echo: later", 10).await;
    let turns = turns(&items);
    let [_, slept, later] = turns.as_slice() else {
        panic!("expected three turns, got {items:?}");
    };

    assert!(said(slept).contains("tick 2"), "{slept:?}");
    assert!(said(later).starts_with("echo: later"), "{later:?}");
}

#[tokio::test]
async fn a_restart_before_the_first_prompt_keeps_the_harness_rule() {
    let mut env = env().await;
    let id = start(&mut env.client, None).await.id;
    let mut env = env.stop().await.start().await;

    settles(&mut env, &id, SessionState::Idle, 5).await;
    prompt(&mut env.client, &id, "hi").await;

    let items = until_said(&mut env, &id, "echo", 5).await;

    assert!(
        said(&items).starts_with("echo: dune harness rule"),
        "{items:?}"
    );
}

#[tokio::test]
async fn a_replay_gap_is_reported_in_the_transcript() {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // A one-byte journal keeps only the newest line.
    let spawner = capped_spawner(root.path(), holders.path(), 1);
    let mut env = env_with(vec![fake_profile()], Some(spawner)).await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    // A crash: no last save, so the stored replay point is from before `tick 1`.
    let parked = env.crash().await;

    // Ticks the journal drops are written while no daemon is attached.
    tokio::time::sleep(Duration::from_millis(2000)).await;

    let mut env = parked.start().await;
    let items = idle_transcript(&mut env, &id, 10).await;

    assert_eq!(errors(&items), [LOST]);
    ends_the_turn(&items);
}

/// Answers the open permission request of `id` with `allow`; the turn then ends.
async fn allow(env: &mut Env, id: &str) {
    settles(env, id, SessionState::WaitingOwner, 10).await;

    let items = transcript(&mut env.client, id).await;
    let Some(SessionItem::Permission {
        request_id,
        answer: None,
        expired: false,
        ..
    }) = items.last()
    else {
        panic!("expected an open permission, got {items:?}");
    };

    let answer = Command::PermissionAnswer {
        session_id: id.to_owned(),
        request_id: request_id.clone(),
        option_id: "allow".to_owned(),
    };

    assert_eq!(ask(&mut env.client, "answer", answer).await, Reply::Ok);

    let items = idle_transcript(env, id, 10).await;

    assert_eq!(agent_texts(&items).last().unwrap(), "answer: allow");
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn a_permission_replayed_after_a_restart_can_be_answered() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "ask").await;
    state(&mut env.client, SessionState::WaitingOwner).await;

    let mut env = env.stop().await.start().await;

    allow(&mut env, &id).await;
}

#[tokio::test]
async fn a_permission_stored_before_a_restart_can_be_answered() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "ask").await;
    state(&mut env.client, SessionState::WaitingOwner).await;
    // Past the debounced save: the request and its seq are stored, so nothing is replayed.
    tokio::time::sleep(Duration::from_millis(5500)).await;

    let mut env = env.stop().await.start().await;

    allow(&mut env, &id).await;
}

#[tokio::test]
async fn a_lost_holder_connection_is_reattached() {
    let mut env = env().await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;

    // A second client takes the holder's only client slot: the daemon's connection drops.
    let socket = holder_socket(env.state.path(), &id);
    let intruder = intrude(&socket).await;

    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(intruder);

    let items = idle_transcript(&mut env, &id, 10).await;

    ticks_once(&items, 3);
    ends_the_turn(&items);
    assert_eq!(errors(&items), Vec::<String>::new());
}

#[tokio::test]
async fn a_prompt_queued_during_the_start_does_not_repeat_the_rule_after_a_restart() {
    let (root, holders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let slow = Slow {
        inner: spawner(root.path(), holders.path()),
        delay: Duration::from_millis(500),
        spawned: Arc::default(),
        env: BTreeMap::new(),
    };
    let mut env = env_with(vec![fake_profile()], Some(Arc::new(slow))).await;

    env.client
        .send_command("start", start_command(None, None))
        .await;

    let id = state(&mut env.client, SessionState::Starting).await.id;

    // Queued while the agent comes up, delivered once it is up (with the rule).
    prompt(&mut env.client, &id, "hi").await;
    until_said(&mut env, &id, "echo: dune harness rule", 5).await;

    let mut env = env.stop().await.start().await;

    settles(&mut env, &id, SessionState::Idle, 5).await;
    prompt(&mut env.client, &id, "again").await;

    let items = until_said(&mut env, &id, "again", 5).await;

    assert_eq!(agent_texts(&items).last().unwrap(), "echo: again");
}

/// A tool call that never ends, in a turn that never ends.
const STUCK: &str = r#"update '{"sessionUpdate":"tool_call","toolCallId":"t1","title":"Run x","kind":"execute","status":"in_progress"}'
sleep 60"#;

#[tokio::test]
async fn a_turn_whose_agent_stopped_while_dune_was_down_ends_cancelled() {
    let mut env = env_with(vec![shell_profile(&[END_TURN, STUCK])], None).await;
    let id = warmed_up(&mut env).await;

    prompt(&mut env.client, &id, "stuck").await;
    events_until(&mut env.client, |event| {
        matches!(
            event,
            dune_proto::Event::SessionItem {
                item: SessionItem::Tool { .. },
                ..
            }
        )
    })
    .await;

    let socket = holder_socket(env.state.path(), &id);
    let parked = env.stop().await;

    kill_holder_at(&socket).await;

    let mut env = parked.start().await;
    let items = idle_transcript(&mut env, &id, 5).await;

    assert_eq!(
        errors(&items),
        ["the agent stopped while dune was down; its turn was interrupted"]
    );
    assert!(
        items.iter().any(|item| matches!(
            item,
            SessionItem::Tool {
                status: ToolStatus::Failed,
                ..
            }
        )),
        "{items:?}"
    );
    assert!(
        matches!(
            items.last(),
            Some(SessionItem::TurnEnd { stop_reason, .. }) if stop_reason == "cancelled"
        ),
        "{items:?}"
    );
}
