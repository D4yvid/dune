//! Agent sessions over the wire: start, prompt, transcript, permissions and persistence, with the
//! direct spawner running `dune acp fake`.
#![allow(clippy::unwrap_used)]

mod support;

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::session::{EngineKind, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, Event, Reply};
use support::sessions_env::*;

#[tokio::test]
async fn a_session_starts_answers_a_prompt_and_lists_its_items() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    assert_eq!(session.title, "hi");
    assert_eq!(session.engine, EngineKind::AcpCommand);
    assert_eq!(session.profile_id, FAKE);

    turn_end(&mut env.client).await;
    // `request` skips events, so the idle update is read before the transcript is asked for.
    state(&mut env.client, SessionState::Idle).await;

    let items = transcript(&mut env.client, &session.id).await;
    let [user, agent, tool, end] = items.as_slice() else {
        panic!("expected four items, got {items:?}");
    };

    assert!(matches!(user, SessionItem::User { text, pending: false, .. } if text == "hi"));
    // The first prompt of an acp-command session carries the harness rule before the text.
    assert!(
        matches!(agent, SessionItem::Agent { text } if text.starts_with("echo: dune harness rule") && text.ends_with("\nhi")),
        "{agent:?}"
    );
    assert!(matches!(
        tool,
        SessionItem::Tool { title, status: ToolStatus::Done, .. } if title == "Read README.md"
    ));
    assert!(matches!(end, SessionItem::TurnEnd { stop_reason, .. } if stop_reason == "end_turn"));

    prompt(&mut env.client, &session.id, "again").await;
    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    let items = transcript(&mut env.client, &session.id).await;

    assert_eq!(agent_texts(&items).last().unwrap(), "echo: again");

    let sessions = listed(&mut env.client).await;

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, session.id);
    assert_eq!(sessions[0].state, SessionState::Idle);
}

#[tokio::test]
async fn items_arrive_as_session_item_events_in_order() {
    let mut env = env().await;

    // The start's answer may come after the first item events: read them all.
    env.client
        .send_command("start", start_command(Some("hi"), None))
        .await;

    let mut events = turn_end(&mut env.client).await;

    // The answer may also come after the turn's end.
    while !events.iter().any(|event| matches!(event, Event::Result(_))) {
        events.push(env.client.next_envelope().await.event);
    }

    let session = events
        .iter()
        .find_map(|event| match event {
            Event::Result(result) => match &result.reply {
                Reply::Session { session } => Some(session.clone()),
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    let mut seen: Vec<Option<SessionItem>> = Vec::new();

    for event in events {
        let Event::SessionItem {
            session_id,
            index,
            item,
        } = event
        else {
            continue;
        };

        let index = usize::try_from(index).unwrap();

        assert_eq!(session_id, session.id);
        assert!(index <= seen.len(), "index {index} skips ahead of {seen:?}");

        if index == seen.len() {
            seen.push(None);
        }

        seen[index] = Some(item);
    }

    let streamed: Vec<SessionItem> = seen.into_iter().map(Option::unwrap).collect();

    assert_eq!(streamed, transcript(&mut env.client, &session.id).await);
}

#[tokio::test]
async fn a_permission_request_waits_for_the_owner_and_continues_after_the_answer() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;
    prompt(&mut env.client, &session.id, "ask").await;

    let waiting = state(&mut env.client, SessionState::WaitingOwner).await;

    assert_eq!(waiting.id, session.id);

    let items = transcript(&mut env.client, &session.id).await;
    let Some(SessionItem::Permission {
        request_id,
        options,
        answer: None,
        ..
    }) = items.last()
    else {
        panic!("expected an open permission, got {items:?}");
    };

    assert!(options.iter().any(|option| option.id == "allow"));

    let answer = Command::PermissionAnswer {
        session_id: session.id.clone(),
        request_id: request_id.clone(),
        option_id: "allow".to_owned(),
    };

    assert_eq!(ask(&mut env.client, "answer", answer).await, Reply::Ok);

    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &session.id).await;

    assert_eq!(agent_texts(&items).last().unwrap(), "answer: allow");
    assert!(items.iter().any(|item| matches!(
        item,
        SessionItem::Permission { answer: Some(answer), .. } if answer == "allow"
    )));
}

#[tokio::test]
async fn a_projectless_session_runs_in_a_scratch_dir() {
    let mut env = env().await;
    let session = start(&mut env.client, None).await;

    assert_eq!(session.project_id, None);
    assert_eq!(session.title, "New session");
    assert_eq!(session.state, SessionState::Idle);
    assert!(env.state.path().join("scratch").join(&session.id).is_dir());
}

#[tokio::test]
async fn the_session_instructions_carry_the_agent_used_trailer() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;
    prompt(&mut env.client, &session.id, "instructions").await;
    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &session.id).await;
    let echoed = agent_texts(&items).pop().unwrap();
    let trailer = format!("Agent-used: {FAKE_NAME} <home:{}>", session.id);

    assert!(echoed.starts_with("dune harness rule:"), "{echoed}");
    assert!(echoed.contains(&trailer), "{echoed}");
}

#[tokio::test]
async fn the_transcript_survives_a_store_reload() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    let before = transcript(&mut env.client, &session.id).await;
    let mut env = env.restart().await;
    let after = transcript(&mut env.client, &session.id).await;

    assert_eq!(after.len(), 4);
    assert_eq!(after, before);

    let sessions = listed(&mut env.client).await;

    assert_eq!(sessions[0].state, SessionState::Idle);
}
