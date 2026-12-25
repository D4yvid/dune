//! How session work reaches the client: commands that do not wait on each other, coalesced item
//! events, title changes and permission requests, with a scripted shell agent where the fake one
//! cannot do it.
#![allow(clippy::unwrap_used)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, ErrorCode, Event, Reply};
use support::WsClient;
use support::sessions_doubles::{END_TURN, Slow, only_option, shell_profile};
use support::sessions_env::*;

/// The ids of the next `count` command answers, in the order they arrive.
async fn answer_order(client: &mut WsClient, count: usize) -> Vec<String> {
    let mut ids = Vec::new();

    while ids.len() < count {
        match client.next_envelope().await.event {
            Event::Result(result) => ids.push(result.id),
            Event::Error(error) => ids.push(error.id.unwrap_or_default()),
            _ => {}
        }
    }

    ids
}

#[tokio::test]
async fn a_slow_start_does_not_hold_up_other_commands() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let slow = Slow {
        inner: spawner(root.path(), state.path()),
        delay: Duration::from_millis(1500),
        spawned: Arc::default(),
        env: BTreeMap::new(),
    };

    let mut env = env_with(vec![fake_profile()], Some(Arc::new(slow))).await;

    env.client
        .send_command("start", start_command(None, None))
        .await;
    env.client.send_command("ping", Command::Ping).await;
    env.client
        .send_command("list", Command::SessionList { project_id: None })
        .await;

    assert_eq!(
        answer_order(&mut env.client, 3).await,
        ["ping", "list", "start"]
    );
}

/// Item events of `session` for item `index`.
fn item_events(events: &[Event], index: u32) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::SessionItem { index: at, .. } if *at == index))
        .count()
}

#[tokio::test]
async fn a_flood_of_chunks_to_one_item_is_coalesced() {
    let chunks = r#"i=0; while [ $i -lt 400 ]; do update '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"}}'; i=$((i+1)); done"#;
    let turn = format!("{chunks}\n{END_TURN}");
    let mut env = env_with(vec![shell_profile(&[&turn])], None).await;
    let session = start(&mut env.client, Some("hi")).await;
    let events = turn_end(&mut env.client).await;

    // Item 0 is the prompt; item 1 the agent message.
    let published = item_events(&events, 1);

    assert!(published < 40, "{published} events for 400 chunks");

    let items = transcript(&mut env.client, &session.id).await;

    assert_eq!(agent_texts(&items), ["x".repeat(400)]);

    let last = events.iter().rev().find_map(|event| match event {
        Event::SessionItem { index: 1, item, .. } => Some(item.clone()),
        _ => None,
    });

    assert_eq!(
        last,
        Some(items[1].clone()),
        "the last event carries the whole item"
    );
}

#[tokio::test]
async fn a_title_from_the_agent_is_stored_and_announced() {
    let turn = format!(
        "update '{{\"sessionUpdate\":\"session_info_update\",\"title\":\"Renamed\"}}'\n{END_TURN}"
    );
    let mut env = env_with(vec![shell_profile(&[&turn])], None).await;
    let session = start(&mut env.client, Some("hi")).await;
    let events = events_until(
        &mut env.client,
        |event| matches!(event, Event::SessionUpdated(updated) if updated.title == "Renamed"),
    )
    .await;

    assert!(matches!(events.last(), Some(Event::SessionUpdated(s)) if s.id == session.id));

    state(&mut env.client, SessionState::Idle).await;

    assert_eq!(listed(&mut env.client).await[0].title, "Renamed");
}

/// The permission items of `session`, once it holds `count` of them and the last is open.
async fn permissions(client: &mut WsClient, session: &str, count: usize) -> Vec<SessionItem> {
    for _ in 0..100 {
        let items: Vec<SessionItem> = transcript(client, session)
            .await
            .into_iter()
            .filter(|item| matches!(item, SessionItem::Permission { .. }))
            .collect();

        let open = matches!(
            items.last(),
            Some(SessionItem::Permission { answer: None, .. })
        );

        if items.len() == count && open {
            return items;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("no {count} permission requests");
}

fn answer(session: &str, option: &str) -> Command {
    Command::PermissionAnswer {
        session_id: session.to_owned(),
        request_id: "1".to_owned(),
        option_id: option.to_owned(),
    }
}

#[tokio::test]
async fn an_answer_is_checked_against_the_latest_request_with_that_id() {
    let turn = format!(
        "ask 1 '{}'; read r\nask 1 '{}'; read r\n{END_TURN}",
        only_option("old"),
        only_option("new")
    );
    let mut env = env_with(vec![shell_profile(&[&turn])], None).await;
    let session = start(&mut env.client, Some("hi")).await;

    permissions(&mut env.client, &session.id, 1).await;

    let first = ask(&mut env.client, "a1", answer(&session.id, "old")).await;

    assert_eq!(first, Reply::Ok);

    permissions(&mut env.client, &session.id, 2).await;

    let (code, message) = refused(&mut env.client, answer(&session.id, "old")).await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert_eq!(message, "that option was not offered");

    let second = ask(&mut env.client, "a2", answer(&session.id, "new")).await;

    assert_eq!(second, Reply::Ok);

    turn_end(&mut env.client).await;
}

#[tokio::test]
async fn open_permissions_expire_with_their_connection() {
    let turn = format!("ask 1 '{}'; exit 0", only_option("allow"));
    let mut env = env_with(vec![shell_profile(&[&turn])], None).await;
    let session = start(&mut env.client, Some("hi")).await;

    state(&mut env.client, SessionState::Error).await;

    let items = transcript(&mut env.client, &session.id).await;

    assert!(
        items.iter().any(|item| matches!(
            item,
            SessionItem::Permission {
                expired: true,
                answer: None,
                ..
            }
        )),
        "{items:?}"
    );

    let (code, message) = refused(&mut env.client, answer(&session.id, "allow")).await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert_eq!(
        message,
        "that permission request expired when the agent's connection ended"
    );
}
