//! `session.delete`: the agent stops first, then every folder and the row go; a prompt that
//! arrives meanwhile never revives the session.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use dune_proto::model::session::SessionState;
use dune_proto::{Command, ErrorCode, Event, Reply};
use support::delete_doubles::Gated;
use support::projects_env::create;
use support::sessions_doubles::{END_TURN, shell_profile};
use support::sessions_env::*;

fn delete_command(id: &str) -> Command {
    Command::SessionDelete {
        session_id: id.to_owned(),
    }
}

async fn delete(client: &mut support::WsClient, id: &str) {
    assert_eq!(ask(client, "delete", delete_command(id)).await, Reply::Ok);
}

fn scratch(env: &Env, id: &str) -> PathBuf {
    env.state.path().join("scratch").join(id)
}

fn session_dir(env: &Env, id: &str) -> PathBuf {
    env.state.path().join("sessions").join(id)
}

async fn gated(hold: bool) -> (Env, Arc<Gated>) {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let gate = Arc::new(Gated {
        inner: support::sessions_env::spawner(root.path(), state.path()),
        hold,
        fail: Arc::default(),
        entered: Arc::default(),
        release: Arc::default(),
    });
    let setup = support::Setup {
        spawner: Some(gate.clone()),
        profiles: vec![fake_profile()],
        ..support::Setup::default()
    };
    let server = support::start_in(tempfile::tempdir().unwrap(), setup).await;

    (connect(server, root, state).await, gate)
}

#[tokio::test]
async fn delete_removes_the_row_the_transcript_and_the_scratch_dir() {
    let mut env = env().await;
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    state(&mut env.client, SessionState::Idle).await;

    assert!(scratch(&env, &session.id).is_dir());

    delete(&mut env.client, &session.id).await;

    assert!(listed(&mut env.client).await.is_empty());
    assert!(!scratch(&env, &session.id).exists());
    assert!(!session_dir(&env, &session.id).exists());

    let transcript = Command::SessionTranscript {
        session_id: session.id.clone(),
        from: 0,
        limit: 10,
    };

    assert_eq!(
        refused(&mut env.client, transcript).await,
        (ErrorCode::BadRequest, "unknown session".to_owned())
    );
}

#[tokio::test]
async fn delete_of_a_project_session_leaves_the_project_folder_alone() {
    let mut env = env().await;

    ask(&mut env.client, "project", create("alpha")).await;

    let folder = env.root.path().join("alpha");

    std::fs::write(folder.join("keep.txt"), "mine").unwrap();

    let project = match ask(&mut env.client, "projects", Command::ProjectList).await {
        Reply::ProjectList { projects } => projects[0].id.clone(),
        other => panic!("expected projects, got {other:?}"),
    };
    let session = match ask(
        &mut env.client,
        "start",
        start_command(None, Some(&project)),
    )
    .await
    {
        Reply::Session { session } => session,
        other => panic!("expected a session, got {other:?}"),
    };

    delete(&mut env.client, &session.id).await;

    assert!(listed(&mut env.client).await.is_empty());
    assert_eq!(
        std::fs::read_to_string(folder.join("keep.txt")).unwrap(),
        "mine"
    );
    assert!(folder.join(".git").is_dir());
}

#[tokio::test]
async fn close_keeps_the_scratch_dir_and_delete_removes_it() {
    let mut env = env().await;
    let session = start(&mut env.client, None).await;

    close(&mut env.client, &session.id).await;

    assert!(scratch(&env, &session.id).is_dir());

    delete(&mut env.client, &session.id).await;

    assert!(!scratch(&env, &session.id).exists());
}

#[tokio::test]
async fn deleting_a_working_session_stops_its_agent_first() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("agent.pid");
    let turn = format!("echo $$ > {}; sleep 30; {END_TURN}", pid_file.display());
    let mut env = env_with(vec![shell_profile(&[&turn])], None).await;
    let session = start(&mut env.client, Some("go")).await;

    assert!(eventually(|| pid_file.exists()).await);
    assert!(
        eventually(|| std::fs::read_to_string(&pid_file).is_ok_and(|t| t.ends_with('\n'))).await
    );

    let pid = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .to_owned();
    let socket = holder_socket(env.state.path(), &session.id);

    assert!(listens(&socket));

    delete(&mut env.client, &session.id).await;

    assert!(!listens(&socket));
    assert!(eventually(|| !Path::new("/proc").join(&pid).exists()).await);
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_prompt_during_a_delete_is_refused_and_does_not_revive_it() {
    let (mut env, gate) = gated(true).await;
    let session = start(&mut env.client, None).await;

    env.client
        .send_command("del", delete_command(&session.id))
        .await;
    gate.entered.notified().await;

    let prompt = Command::SessionPrompt {
        session_id: session.id.clone(),
        text: "hello".to_owned(),
    };

    assert_eq!(
        refused(&mut env.client, prompt).await,
        (
            ErrorCode::Conflict,
            "the session is being deleted".to_owned()
        )
    );

    gate.release.notify_one();
    events_until(
        &mut env.client,
        |event| matches!(event, Event::Result(result) if result.id == "del"),
    )
    .await;

    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn session_deleted_is_published() {
    let mut env = env().await;
    let session = start(&mut env.client, None).await;

    delete(&mut env.client, &session.id).await;

    let events = events_until(&mut env.client, |event| {
        matches!(event, Event::SessionDeleted { .. })
    })
    .await;

    assert!(matches!(
        events.last(),
        Some(Event::SessionDeleted { session_id }) if *session_id == session.id
    ));
}

#[tokio::test]
async fn deleting_an_unknown_session_is_a_bad_request() {
    let mut env = env().await;

    assert_eq!(
        refused(&mut env.client, delete_command("s_0000000000000000")).await,
        (ErrorCode::BadRequest, "unknown session".to_owned())
    );
}

#[tokio::test]
async fn a_failed_cleanup_keeps_the_session_for_a_retry() {
    let (mut env, gate) = gated(false).await;
    let session = start(&mut env.client, None).await;

    gate.fail.store(true, Ordering::SeqCst);

    let (code, message) = refused(&mut env.client, delete_command(&session.id)).await;

    assert_eq!(code, ErrorCode::Internal);
    assert!(message.contains("cleanup failed"), "{message}");

    let kept = listed(&mut env.client).await;

    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].state, SessionState::Closed);

    gate.fail.store(false, Ordering::SeqCst);
    delete(&mut env.client, &session.id).await;

    assert!(listed(&mut env.client).await.is_empty());
}
