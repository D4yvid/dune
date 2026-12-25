//! Helpers for the steer, stop and restart tests: a daemon stopped and started again on the same
//! data dir while its holders keep running, and polling the store-side view of a session.
#![allow(dead_code, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use dune_daemon::agents::Spawner;
use dune_proto::model::session::{Session, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, Event, Reply};
use tempfile::TempDir;

use super::sessions_doubles::Slow;
use super::sessions_env::{
    Env, ask, close, connect, events_until, listed, prompt, spawner, start, state as wait_state,
    transcript, turn_end,
};
use super::{Setup, TestServer, start_in};

/// A daemon that was stopped: its data dir and its spawner's dirs, its holders still running.
pub struct Parked {
    pub dir: TempDir,
    pub root: TempDir,
    pub state: TempDir,
}

impl Env {
    /// Stops the daemon; the agents' holders keep running.
    pub async fn stop(self) -> Parked {
        let Env {
            mut server,
            client,
            root,
            state,
        } = self;

        drop(client);
        server.shut_down().await;

        let TestServer { _dir: dir, .. } = server;

        Parked { dir, root, state }
    }

    /// Drops the daemon's serving future without a graceful shutdown, as a crash would; waits
    /// until its store is free.
    pub async fn crash(self) -> Parked {
        let Env {
            mut server,
            client,
            root,
            state,
        } = self;

        drop(client);
        // Its idle keep-alive connection would keep the old server's state alive.
        server.http = reqwest::Client::new();

        if let Some(serve) = server.serve.take() {
            serve.abort();
            let _ = serve.await;
        }

        let db = server.db_path();

        for _ in 0..100 {
            if dune_store::Store::open(&db).is_ok() {
                break;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        let TestServer { _dir: dir, .. } = server;

        Parked { dir, root, state }
    }
}

impl Parked {
    /// A new daemon on the same data dir, with a direct spawner on the same dirs.
    pub async fn start(self) -> Env {
        let spawner = Arc::new(spawner(self.root.path(), self.state.path()));

        self.start_with(spawner).await
    }

    /// A new daemon on the same data dir with `spawner`.
    pub async fn start_with(self, spawner: Arc<dyn Spawner>) -> Env {
        let Parked { dir, root, state } = self;
        let setup = Setup {
            spawner: Some(spawner),
            ..Setup::default()
        };

        connect(start_in(dir, setup).await, root, state).await
    }

    /// Sets a session's stored state while no daemon runs.
    pub async fn set_state(&self, id: &str, state: &str) {
        let store = dune_store::Store::open(&self.dir.path().join("dune.db")).unwrap();
        let (id, state) = (id.to_owned(), state.to_owned());

        store
            .write(move |tx| dune_store::sessions::set_state(tx, &id, &state, None, 1))
            .await
            .unwrap();
    }
}

/// A direct spawner whose holders keep a journal of at most `cap` bytes.
pub fn capped_spawner(root: &Path, state: &Path, cap: u64) -> Arc<dyn Spawner> {
    Arc::new(Slow {
        inner: spawner(root, state),
        delay: Duration::ZERO,
        spawned: Arc::default(),
        env: BTreeMap::from([("DUNE_HOLD_JOURNAL_CAP".to_owned(), cap.to_string())]),
    })
}

/// Polls `session.list` for up to `secs` seconds until the session is in `state`.
pub async fn settles(env: &mut Env, id: &str, state: SessionState, secs: u64) -> Session {
    let mut last = None;

    for _ in 0..secs * 10 {
        let found = listed(&mut env.client)
            .await
            .into_iter()
            .find(|s| s.id == id);

        if let Some(session) = found.as_ref().filter(|session| session.state == state) {
            return session.clone();
        }

        last = found;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    panic!("the session never reached {state:?}: {last:?}");
}

pub async fn steer(env: &mut Env, id: &str, text: &str) -> Reply {
    let command = Command::SessionSteer {
        session_id: id.to_owned(),
        text: text.to_owned(),
    };

    ask(&mut env.client, "steer", command).await
}

pub async fn stop(env: &mut Env, id: &str) -> Reply {
    let command = Command::SessionStop {
        session_id: id.to_owned(),
    };

    ask(&mut env.client, "stop", command).await
}

/// Whether `event` is an agent item whose text contains `text`.
pub fn says(event: &Event, text: &str) -> bool {
    matches!(
        event,
        Event::SessionItem { item: SessionItem::Agent { text: said }, .. } if said.contains(text)
    )
}

/// The transcript cut at each `TurnEnd`: the items of every turn, its `TurnEnd` last.
pub fn turns(items: &[SessionItem]) -> Vec<Vec<SessionItem>> {
    let mut turns = vec![Vec::new()];

    for item in items {
        let end = matches!(item, SessionItem::TurnEnd { .. });

        turns.last_mut().unwrap().push(item.clone());

        if end {
            turns.push(Vec::new());
        }
    }

    turns.retain(|turn| !turn.is_empty());

    turns
}

/// All agent text of a turn, joined.
pub fn said(turn: &[SessionItem]) -> String {
    turn.iter()
        .filter_map(|item| match item {
            SessionItem::Agent { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

pub fn errors(items: &[SessionItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            SessionItem::Error { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The transcript once the session is idle again.
pub async fn idle_transcript(env: &mut Env, id: &str, secs: u64) -> Vec<SessionItem> {
    settles(env, id, SessionState::Idle, secs).await;

    transcript(&mut env.client, id).await
}

/// A session that answered its first prompt (which carries the harness rule) and is idle.
pub async fn warmed_up(env: &mut Env) -> String {
    let session = start(&mut env.client, Some("hi")).await;

    turn_end(&mut env.client).await;
    wait_state(&mut env.client, SessionState::Idle).await;

    session.id
}

/// Polls the transcript for up to `secs` seconds until its agent text contains `text`, then
/// waits for the session to be idle; returns the transcript then.
pub async fn until_said(env: &mut Env, id: &str, text: &str, secs: u64) -> Vec<SessionItem> {
    for _ in 0..secs * 10 {
        if said(&transcript(&mut env.client, id).await).contains(text) {
            return idle_transcript(env, id, secs).await;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    panic!(
        "the agent never said {text:?}: {:?}",
        transcript(&mut env.client, id).await
    );
}

/// Stops the holder at `socket` while no daemon is attached, and waits until it is gone.
pub async fn kill_holder_at(socket: &Path) {
    let (client, _events, _hello) = dune_acp::client::AcpClient::attach(socket, 0)
        .await
        .unwrap();

    client.kill();

    for _ in 0..100 {
        if !super::sessions_env::listens(socket) {
            return;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("the holder did not stop");
}

/// A session closed with the prompt `stale` queued, then reopened with `fresh`, which the agent
/// has answered; returns its id.
pub async fn dropped_then_reopened(env: &mut Env) -> String {
    let id = warmed_up(env).await;

    prompt(&mut env.client, &id, "sleep 3").await;
    events_until(&mut env.client, |event| says(event, "tick 1")).await;
    prompt(&mut env.client, &id, "stale").await;
    close(&mut env.client, &id).await;
    prompt(&mut env.client, &id, "fresh").await;
    until_said(env, &id, "fresh", 5).await;

    id
}

/// Attaches a second client to the holder at `socket`, which takes the holder's only client
/// slot: the daemon's connection drops. The daemon may take the slot back before the intruder
/// reads its hello, so the intruder's own attach may fail; the daemon's connection dropped
/// either way.
pub async fn intrude(socket: &Path) -> Option<impl Send> {
    dune_acp::client::AcpClient::attach(socket, 0).await.ok()
}
