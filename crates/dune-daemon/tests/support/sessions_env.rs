//! Helpers for the session tests: a server whose direct spawner runs `dune acp fake`.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use dune_daemon::agents::{DirectSpawner, SessionTimings, Spawner};
use dune_proto::model::session::{Session, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, ErrorCode, Event, Reply};
use dune_store::profiles::ProfileRow;
use tempfile::TempDir;

use super::{Setup, TestServer, WsClient, start_in};

pub const FAKE: &str = "e_00000000000000fa";
pub const FAKE_NAME: &str = "fake";

/// An `acp-command` profile that runs `command`.
pub fn profile(id: &str, name: &str, command: &[&str]) -> ProfileRow {
    ProfileRow {
        id: id.to_owned(),
        name: name.to_owned(),
        engine: "acp-command".to_owned(),
        account: "default".to_owned(),
        model: None,
        command: Some(serde_json::to_string(command).unwrap()),
        created_at: 1,
    }
}

pub fn fake_profile() -> ProfileRow {
    profile(FAKE, FAKE_NAME, &["dune", "acp", "fake"])
}

pub struct Env {
    pub server: TestServer,
    pub client: WsClient,
    pub root: TempDir,
    pub state: TempDir,
}

/// A direct spawner whose holders stop soon after the test lets go of them.
pub fn spawner(root: &Path, state: &Path) -> DirectSpawner {
    DirectSpawner::new(
        root.to_owned(),
        state.to_owned(),
        env!("CARGO_BIN_EXE_dune").into(),
    )
    .with_idle_ttl(Duration::from_secs(30))
}

/// A server with the fake profile and a direct spawner.
pub async fn env() -> Env {
    env_with(vec![fake_profile()], None).await
}

/// A server with `profiles`, and `spawner` (the direct one when `None`).
pub async fn env_with(profiles: Vec<ProfileRow>, custom: Option<Arc<dyn Spawner>>) -> Env {
    env_timed(profiles, custom, SessionTimings::default()).await
}

/// [`env_with`], with the session tasks' `timings`.
pub async fn env_timed(
    profiles: Vec<ProfileRow>,
    custom: Option<Arc<dyn Spawner>>,
    timings: SessionTimings,
) -> Env {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = custom.unwrap_or_else(|| Arc::new(spawner(root.path(), state.path())));
    let setup = Setup {
        spawner: Some(spawner),
        profiles,
        sessions: timings,
        ..Setup::default()
    };

    connect(
        start_in(tempfile::tempdir().unwrap(), setup).await,
        root,
        state,
    )
    .await
}

pub async fn connect(server: TestServer, root: TempDir, state: TempDir) -> Env {
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;

    Env {
        server,
        client,
        root,
        state,
    }
}

impl Env {
    /// Shuts the server down and starts a new one on the same data directory and spawner dirs.
    pub async fn restart(self) -> Env {
        let Env {
            mut server,
            client,
            root,
            state,
        } = self;

        drop(client);
        server.shut_down().await;

        let TestServer { _dir: dir, .. } = server;
        let setup = Setup {
            spawner: Some(Arc::new(spawner(root.path(), state.path()))),
            ..Setup::default()
        };

        connect(start_in(dir, setup).await, root, state).await
    }
}

pub fn start_command(prompt: Option<&str>, project: Option<&str>) -> Command {
    Command::SessionStart {
        profile_id: FAKE.to_owned(),
        project_id: project.map(str::to_owned),
        title: None,
        prompt: prompt.map(str::to_owned),
        mode: None,
        base: None,
    }
}

fn session_of(reply: Reply) -> Session {
    match reply {
        Reply::Session { session } => session,
        other => panic!("expected a session, got {other:?}"),
    }
}

/// Starts a projectless fake session.
pub async fn start(client: &mut WsClient, prompt: Option<&str>) -> Session {
    session_of(ask(client, "start", start_command(prompt, None)).await)
}

pub async fn prompt(client: &mut WsClient, session_id: &str, text: &str) -> Session {
    let command = Command::SessionPrompt {
        session_id: session_id.to_owned(),
        text: text.to_owned(),
    };

    session_of(ask(client, "prompt", command).await)
}

pub async fn close(client: &mut WsClient, session_id: &str) -> Session {
    let command = Command::SessionClose {
        session_id: session_id.to_owned(),
    };

    session_of(ask(client, "close", command).await)
}

/// The reply a command gets; the events read before it stay for the next reads.
pub async fn ask(client: &mut WsClient, id: &str, command: Command) -> Reply {
    match client.request_keeping(id, command).await {
        Event::Result(result) => result.reply,
        other => panic!("expected a result, got {other:?}"),
    }
}

/// The error a command gets.
pub async fn refused(client: &mut WsClient, command: Command) -> (ErrorCode, String) {
    match client.request_keeping("refused", command).await {
        Event::Error(error) => (error.code, error.message),
        other => panic!("expected an error, got {other:?}"),
    }
}

/// Reads events until one matches `stop`; returns all of them, the match last.
pub async fn events_until(client: &mut WsClient, stop: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut events = Vec::new();

    loop {
        let event = client.next_envelope().await.event;
        let done = stop(&event);

        events.push(event);

        if done {
            return events;
        }
    }
}

pub fn is_turn_end(event: &Event) -> bool {
    matches!(
        event,
        Event::SessionItem {
            item: SessionItem::TurnEnd { .. },
            ..
        }
    )
}

pub fn is_state(event: &Event, state: SessionState) -> bool {
    matches!(event, Event::SessionUpdated(session) if session.state == state)
}

/// Waits for the end of the running turn.
pub async fn turn_end(client: &mut WsClient) -> Vec<Event> {
    events_until(client, is_turn_end).await
}

/// Waits for a `session.updated` in `state`; returns that session.
pub async fn state(client: &mut WsClient, state: SessionState) -> Session {
    match events_until(client, |event| is_state(event, state))
        .await
        .pop()
    {
        Some(Event::SessionUpdated(session)) => session,
        other => panic!("expected a session update, got {other:?}"),
    }
}

pub async fn transcript(client: &mut WsClient, session_id: &str) -> Vec<SessionItem> {
    let command = Command::SessionTranscript {
        session_id: session_id.to_owned(),
        from: 0,
        limit: 1000,
    };

    match ask(client, "transcript", command).await {
        Reply::SessionTranscript { items, .. } => items,
        other => panic!("expected a transcript, got {other:?}"),
    }
}

/// The text of every agent item.
pub fn agent_texts(items: &[SessionItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            SessionItem::Agent { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub async fn listed(client: &mut WsClient) -> Vec<Session> {
    match ask(client, "list", Command::SessionList { project_id: None }).await {
        Reply::SessionList { sessions } => sessions,
        other => panic!("expected a session list, got {other:?}"),
    }
}

/// The socket the direct spawner's holder of `session` listens on.
pub fn holder_socket(state: &Path, session: &str) -> std::path::PathBuf {
    state.join("sessions").join(session).join("hold.sock")
}

pub fn listens(socket: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(socket).is_ok()
}

/// Polls `check` for up to five seconds.
pub async fn eventually(check: impl Fn() -> bool) -> bool {
    for _ in 0..100 {
        if check() {
            return true;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    false
}
