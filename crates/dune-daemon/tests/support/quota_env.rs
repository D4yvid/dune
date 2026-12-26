//! Helpers for the quota tests: scripted agents that hit a usage limit, session timings with no
//! wake grace, a spawner that records the holders it starts, and a daemon restarted with those
//! timings.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SessionTimings, SpawnFuture, Spawner,
};
use dune_proto::model::session::{Session, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_store::profiles::ProfileRow;
use serde_json::json;

use super::restart_env::{Parked, settles};
use super::sessions_doubles::shell_profile;
use super::sessions_env::{Env, connect, env_timed, listed, spawner, start, state, transcript};
use super::{Setup, start_in};

/// No wake grace: sessions wake at the reset itself.
pub fn timings() -> SessionTimings {
    SessionTimings {
        wake_grace: Duration::ZERO,
        ..SessionTimings::default()
    }
}

/// A claude-shaped rate limit snapshot that resets two seconds from now, then the matching
/// error result.
pub fn claude_limit(message: &str, status: u32) -> String {
    claude_limit_in(message, status, 2)
}

/// [`claude_limit`] with the reset `secs` seconds from now.
pub fn claude_limit_in(message: &str, status: u32, secs: u32) -> String {
    let info = r#"{"status":"rejected","resetsAt":'$at'}"#;
    let update = format!(
        r#"update '{{"sessionUpdate":"session_info_update","_meta":{{"dune":{{"rateLimit":{info}}}}}}}'"#
    );
    let error = json!({"stopReason": "end_turn", "_meta": {"dune": {"turnError": {
        "source": "claude", "message": message, "status": status
    }}}});

    format!("at=$(( $(date +%s) + {secs} ))\n{update}\nreply \"$p\" '{error}'")
}

/// A Codex quota error and the limits window that is used up until two seconds from now.
pub fn codex_limit() -> String {
    let window = r#"{"primary":{"usedPercent":100.0,"resetsAt":'$at'}}"#;
    let update = format!(
        r#"update '{{"sessionUpdate":"session_info_update","_meta":{{"dune":{{"codexRateLimits":{window}}}}}}}'"#
    );
    let error = r#"{"stopReason":"end_turn","_meta":{"dune":{"quotaError":{"message":"Codex usage limit: Plan exhausted","reportedAt":'$now'}}}}"#;

    format!("now=$(date +%s); at=$((now + 2))\n{update}\nreply \"$p\" '{error}'")
}

/// A turn that reports an error without any quota rule behind it.
pub fn plain_error(message: &str, status: u32) -> String {
    let error = json!({"stopReason": "end_turn", "_meta": {"dune": {"turnError": {
        "source": "claude", "message": message, "status": status
    }}}});
    let text = json!({"sessionUpdate": "error", "message": message});

    format!("update '{text}'\nreply \"$p\" '{error}'")
}

/// A turn that says which prompt it got: `got continue`, `got queued` (the prompt
/// `later-prompt`) or `got other`.
pub const ECHO: &str = r#"case "$l" in
*'"text":"continue"'*) t=continue;;
*'"text":"later-prompt"'*) t=queued;;
*) t=other;;
esac
update "{\"sessionUpdate\":\"agent_message_chunk\",\"content\":{\"type\":\"text\",\"text\":\"got $t\"}}"
reply "$p" '{"stopReason":"end_turn"}'"#;

/// Every turn: the prompt `work` hits `limit`, any other prompt is echoed. The same for every
/// turn, so an agent started anew (after a restart) acts alike.
pub fn quota_profile(limit: &str) -> ProfileRow {
    let turn = format!("case \"$l\" in\n*'\"text\":\"work\"'*)\n{limit}\n;;\n*)\n{ECHO}\n;;\nesac");
    let turns = vec![turn.as_str(); 6];

    shell_profile(&turns)
}

/// A first turn that waits until the file `gate` exists and then hits `limit` (so a prompt can
/// queue meanwhile, whatever the machine's speed); the later turns echo.
pub fn gated_limit_profile(gate: &Path, limit: &str) -> ProfileRow {
    let first = format!(
        "while [ ! -f '{}' ]; do sleep 0.05; done\n{limit}",
        gate.display()
    );

    shell_profile(&[&first, ECHO, ECHO, ECHO])
}

/// A spawner that records the sessions whose holders it starts.
#[derive(Debug)]
pub struct Counting {
    pub inner: DirectSpawner,
    pub started: Arc<Mutex<Vec<String>>>,
}

impl Counting {
    pub fn arc(root: &Path, state: &Path) -> (Arc<Self>, Arc<Mutex<Vec<String>>>) {
        let started = Arc::<Mutex<Vec<String>>>::default();
        let this = Arc::new(Self {
            inner: spawner(root, state),
            started: Arc::clone(&started),
        });

        (this, started)
    }
}

impl Spawner for Counting {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        self.started
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.session.clone());

        self.inner.spawn_holder(request)
    }

    forward_rest!();
    forward_close!();
}

/// How many holders were started for `session`.
pub fn starts_of(started: &Mutex<Vec<String>>, session: &str) -> usize {
    started
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|id| *id == session)
        .count()
}

/// A server with the quota agent for `limit`, and no wake grace.
pub async fn quota_env(limit: &str) -> Env {
    env_timed(vec![quota_profile(limit)], None, timings()).await
}

/// The unix milliseconds now.
pub fn now_millis() -> u64 {
    now_secs() * 1000
        + u64::from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_millis(),
        )
}

/// The unix seconds now.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A new daemon on the parked one's data dir, with no wake grace and `spawner`.
pub async fn restart_timed(parked: Parked, spawner: Arc<dyn Spawner>) -> Env {
    let Parked { dir, root, state } = parked;
    let setup = Setup {
        spawner: Some(spawner),
        sessions: timings(),
        ..Setup::default()
    };

    connect(start_in(dir, setup).await, root, state).await
}

/// The session as `session.list` shows it now.
pub async fn shown(env: &mut Env, id: &str) -> Session {
    listed(&mut env.client)
        .await
        .into_iter()
        .find(|session| session.id == id)
        .unwrap()
}

/// Waits (bounded) for `id` to be in `wanted`; panics with the last view otherwise.
pub async fn reaches(env: &mut Env, id: &str, wanted: SessionState) -> Session {
    settles(env, id, wanted, 15).await
}

/// The text of every agent item, joined.
pub fn said(items: &[SessionItem]) -> String {
    super::sessions_env::agent_texts(items).join("|")
}

/// The texts of the `Error` items.
pub fn error_texts(items: &[SessionItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            SessionItem::Error { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Starts a session that sleeps on a usage limit; returns it once asleep.
pub async fn sleeper(env: &mut Env, prompt: &str) -> Session {
    let session = start(&mut env.client, Some(prompt)).await;

    state(&mut env.client, SessionState::Sleeping).await;

    shown(env, &session.id).await
}

pub async fn items_of(env: &mut Env, id: &str) -> Vec<SessionItem> {
    transcript(&mut env.client, id).await
}

/// A server with the quota agent for `limit`, no wake grace, and a spawner that records the
/// holders it starts; the spawner too (to lose a holder).
pub async fn counting_env(limit: &str) -> (Env, Arc<Counting>) {
    let (root, state_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (counting, _) = Counting::arc(root.path(), state_dir.path());
    let setup = Setup {
        spawner: Some(counting.clone()),
        profiles: vec![quota_profile(limit)],
        sessions: timings(),
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    (connect(server, root, state_dir).await, counting)
}

async fn open_store(parked: &Parked) -> dune_store::Store {
    dune_store::Store::open(&parked.dir.path().join("dune.db")).unwrap()
}

/// Removes the account's stored sleep (the daemon is not running).
pub async fn forget_sleep(parked: &Parked, engine: &str, account: &str) {
    let (engine, account) = (engine.to_owned(), account.to_owned());

    open_store(parked)
        .await
        .write(move |tx| dune_store::sleeps::clear_sleep(tx, &engine, &account))
        .await
        .unwrap();
}

/// Stores the session as `idle` with the cut mark (the daemon is not running).
pub async fn mark_idle_and_cut(parked: &Parked, id: &str) {
    let id = id.to_owned();

    open_store(parked)
        .await
        .write(move |tx| {
            dune_store::sessions::set_state(tx, &id, "idle", None, 1)?;
            dune_store::sessions::set_cut(tx, &id, true)
        })
        .await
        .unwrap();
}

/// Whether the stored session carries the cut mark (the daemon is not running).
pub async fn cut_of(parked: &Parked, id: &str) -> bool {
    let store = open_store(parked).await;

    dune_store::sessions::get_session(&store.reader().unwrap(), id)
        .unwrap()
        .unwrap()
        .cut
}
