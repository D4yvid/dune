//! Sessions that go wrong: a crashing agent, a closed session, unknown ids, corrupt profiles, a
//! holder that never comes up and a missing engine.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use dune_daemon::agents::SpawnError;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, ErrorCode};
use support::projects_env::Failing;
use support::sessions_env::*;

/// A session whose first turn has ended; the agent then crashes on `crash`.
async fn crashed(env: &mut Env) -> String {
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;
    prompt(&mut env.client, &session.id, "crash").await;

    session.id
}

#[tokio::test]
async fn a_crashed_agent_puts_the_session_in_error_with_its_stderr() {
    let mut env = env().await;
    let id = crashed(&mut env).await;
    let failed = state(&mut env.client, SessionState::Error).await;

    assert_eq!(failed.error.as_deref(), Some("boom"));

    let items = transcript(&mut env.client, &id).await;

    assert_eq!(
        items.last(),
        Some(&SessionItem::Error {
            text: "agent exited: boom".to_owned()
        })
    );
}

#[tokio::test]
async fn a_prompt_after_an_error_resumes_with_the_saved_token() {
    let mut env = env().await;
    let id = crashed(&mut env).await;

    state(&mut env.client, SessionState::Error).await;

    let resumed = prompt(&mut env.client, &id, "again").await;

    assert_eq!(resumed.error, None);

    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &id).await;
    let last = agent_texts(&items).pop().unwrap();

    assert!(last.starts_with("resumed fake-1"), "{last}");
}

#[tokio::test]
async fn close_kills_the_holder_and_a_later_prompt_reopens_it() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    let closed = close(&mut env.client, &session.id).await;

    assert_eq!(closed.state, SessionState::Closed);

    let socket = holder_socket(env.state.path(), &session.id);

    assert!(eventually(|| !listens(&socket)).await);
    assert_eq!(listed(&mut env.client).await[0].state, SessionState::Closed);

    prompt(&mut env.client, &session.id, "again").await;
    turn_end(&mut env.client).await;

    let items = transcript(&mut env.client, &session.id).await;
    let last = agent_texts(&items).pop().unwrap();

    assert!(last.starts_with("resumed fake-1"), "{last}");
    // The first prompt on the new connection carries the harness rule again.
    assert!(last.contains("echo: dune harness rule"), "{last}");
    assert!(listens(&socket));
}

#[tokio::test]
async fn unknown_ids_are_bad_requests() {
    let mut env = env().await;
    let unknown_project = start_command(Some("hi"), Some("p_0000000000000000"));
    let unknown_profile = Command::SessionStart {
        profile_id: "e_0000000000000000".to_owned(),
        project_id: None,
        title: None,
        prompt: None,
        mode: None,
        base: None,
    };

    let unknown_session = Command::SessionPrompt {
        session_id: "s_0000000000000000".to_owned(),
        text: "hi".to_owned(),
    };

    let unknown_transcript = Command::SessionTranscript {
        session_id: "s_0000000000000000".to_owned(),
        from: 0,
        limit: 10,
    };

    for command in [
        unknown_project,
        unknown_profile,
        unknown_session,
        unknown_transcript,
    ] {
        let (code, message) = refused(&mut env.client, command).await;

        assert_eq!(code, ErrorCode::BadRequest, "{message}");
    }

    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_corrupt_profile_is_refused_before_anything_spawns() {
    let mut corrupt = fake_profile();

    corrupt.command = Some("not json".to_owned());

    let mut env = env_with(vec![corrupt], None).await;
    let (code, message) = refused(&mut env.client, start_command(None, None)).await;

    assert_eq!(code, ErrorCode::Internal);
    assert!(message.contains("is corrupt"), "{message}");
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_holder_that_never_comes_up_puts_the_session_in_error() {
    let failing = Failing {
        error: SpawnError::Internal("the holder did not listen within 10 s".to_owned()),
        root: None,
    };

    let mut env = env_with(vec![fake_profile()], Some(Arc::new(failing))).await;
    let (code, message) = refused(&mut env.client, start_command(Some("hi"), None)).await;

    assert_eq!(code, ErrorCode::Internal);
    assert!(message.contains("did not listen"), "{message}");

    let sessions = listed(&mut env.client).await;

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].state, SessionState::Error);
    assert_eq!(sessions[0].error.as_deref(), Some(message.as_str()));
}

#[tokio::test]
async fn a_missing_engine_is_reported_as_not_installed() {
    let missing = profile(
        FAKE,
        FAKE_NAME,
        &[
            "sh",
            "-c",
            "echo 'dune-adapter: not found: claude-code' >&2; exit 1",
        ],
    );

    let mut env = env_with(vec![missing], None).await;
    let (_, message) = refused(&mut env.client, start_command(None, None)).await;
    let not_installed = "claude-code is not installed for the agent user";

    assert_eq!(message, not_installed);

    let sessions = listed(&mut env.client).await;

    assert_eq!(sessions[0].state, SessionState::Error);
    assert_eq!(sessions[0].error.as_deref(), Some(not_installed));

    let items = transcript(&mut env.client, &sessions[0].id).await;

    assert_eq!(
        items,
        vec![SessionItem::Error {
            text: not_installed.to_owned()
        }]
    );
}
