//! Stand-ins for the session tests: a shell ACP agent, spawners that stall or fail, and a holder
//! that ignores kills.
#![allow(dead_code, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dune_acp::hold::protocol::{hello_frame, line_frame};
use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use dune_store::profiles::ProfileRow;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

use super::sessions_env::{FAKE, FAKE_NAME, profile};

/// Shell helpers: `rid LINE` (a request's id), `reply ID JSON`, `update JSON` and
/// `ask ID OPTIONS` (a permission request); then the answers to `initialize` and `session/new`.
const PRELUDE: &str = r#"rid() { printf '%s' "$1" | sed -n 's/^{"id":\([0-9]*\),.*/\1/p'; }
reply() { printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$1" "$2"; }
update() { printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":%s}}\n' "$1"; }
ask() { printf '{"jsonrpc":"2.0","id":%s,"method":"session/request_permission","params":{"sessionId":"s","toolCall":{"title":"Run ls"},"options":%s}}\n' "$1" "$2"; }
read l; reply "$(rid "$l")" '{"protocolVersion":1,"agentCapabilities":{}}'
read l; reply "$(rid "$l")" '{"sessionId":"s"}'
"#;

pub const END_TURN: &str = r#"reply "$p" '{"stopReason":"end_turn"}'"#;

/// A profile whose agent is a POSIX shell script: the n-th prompt runs `turns[n]`, with `$p`
/// set to the prompt's request id.
pub fn shell_profile(turns: &[&str]) -> ProfileRow {
    let mut script = PRELUDE.to_owned();

    for turn in turns {
        script.push_str("read l; p=$(rid \"$l\")\n");
        script.push_str(turn);
        script.push('\n');
    }

    script.push_str("cat > /dev/null\n");

    profile(FAKE, FAKE_NAME, &["sh", "-c", &script])
}

/// The options of a permission request offering only `id`.
pub fn only_option(id: &str) -> String {
    json!([{"optionId": id, "name": id, "kind": "allow_once"}]).to_string()
}

/// The direct spawner, made to wait `delay` before each holder start and to add `env` to each
/// holder request.
#[derive(Debug)]
pub struct Slow {
    pub inner: DirectSpawner,
    pub delay: Duration,
    pub spawned: Arc<AtomicUsize>,
    pub env: BTreeMap<String, String>,
}

impl Spawner for Slow {
    fn spawn_holder(&self, mut request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        request.env.extend(self.env.clone());

        Box::pin(async move {
            tokio::time::sleep(self.delay).await;

            let handle = self.inner.spawn_holder(request).await;

            self.spawned.fetch_add(1, Ordering::SeqCst);

            handle
        })
    }

    fn create_project<'a>(&'a self, name: &'a str) -> SpawnFuture<'a, PathBuf> {
        self.inner.create_project(name)
    }

    fn clone_project<'a>(&'a self, name: &'a str, url: &'a str) -> SpawnFuture<'a, PathBuf> {
        self.inner.clone_project(name, url)
    }

    fn import_project<'a>(&'a self, path: &'a Path) -> SpawnFuture<'a, PathBuf> {
        self.inner.import_project(path)
    }

    fn kill_holder<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.inner.kill_holder(session)
    }

    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.inner.close_session(session)
    }

    fn projects_root(&self) -> Option<&Path> {
        self.inner.projects_root()
    }
}

/// A spawner that starts no real holder: its socket is a deaf stand-in (`deaf`), or nothing at
/// all. It records the sessions it is asked to kill.
#[derive(Debug)]
pub struct Stub {
    pub dir: PathBuf,
    pub deaf: bool,
    /// The stand-in answers every prompt with `end_turn`, then drops the connection.
    pub flaky: bool,
    /// The stand-in drops its first connection once the session is open, and every later one
    /// right after the hello.
    pub drops: bool,
    pub kills: Arc<Mutex<Vec<String>>>,
    /// Holders started.
    pub spawns: Arc<AtomicUsize>,
    /// Kill frames the deaf holder read.
    pub kill_frames: Arc<AtomicUsize>,
}

impl Stub {
    pub fn new(dir: &Path, deaf: bool) -> Self {
        Self {
            dir: dir.to_owned(),
            deaf,
            flaky: false,
            drops: false,
            kills: Arc::default(),
            spawns: Arc::default(),
            kill_frames: Arc::default(),
        }
    }
}

fn refused<T>() -> SpawnFuture<'static, T> {
    Box::pin(async { Err(SpawnError::BadRequest("not here".to_owned())) })
}

impl Spawner for Stub {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        let socket = self.dir.join(format!("{}.sock", request.session));

        self.spawns.fetch_add(1, Ordering::SeqCst);

        if self.deaf || self.flaky || self.drops {
            let mode = Mode {
                flaky: self.flaky,
                drops: self.drops,
            };

            // A respawn binds anew.
            let _ = std::fs::remove_file(&socket);
            stand_in(&socket, Arc::clone(&self.kill_frames), mode);
        }

        let cwd = self.dir.clone();

        Box::pin(async move { Ok(HolderHandle { socket, cwd }) })
    }

    fn create_project<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        refused()
    }

    fn clone_project<'a>(&'a self, _: &'a str, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        refused()
    }

    fn import_project<'a>(&'a self, _: &'a Path) -> SpawnFuture<'a, PathBuf> {
        refused()
    }

    fn kill_holder<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        self.kills.lock().unwrap().push(session.to_owned());

        Box::pin(async { Ok(()) })
    }

    fn projects_root(&self) -> Option<&Path> {
        None
    }
}

/// A holder stand-in on `socket` that opens any ACP session and never acts on a kill; it counts
/// the kill frames in `kills`.
pub fn deaf_holder(socket: &Path, kills: Arc<AtomicUsize>) {
    stand_in(socket, kills, Mode::default());
}

/// How a stand-in misbehaves (see [`Stub`]).
#[derive(Clone, Copy, Default)]
struct Mode {
    flaky: bool,
    drops: bool,
}

/// The stand-in holder; a `flaky` one answers each prompt with `end_turn` and then drops the
/// connection right after that line. Its seq goes on across connections.
fn stand_in(socket: &Path, kills: Arc<AtomicUsize>, mode: Mode) {
    let listener = UnixListener::bind(socket).unwrap();
    let seq = Arc::new(AtomicU64::new(0));

    tokio::spawn(async move {
        let mut accepted = 0;

        while let Ok((stream, _)) = listener.accept().await {
            let first = accepted == 0;

            accepted += 1;
            tokio::spawn(serve_stand_in(
                stream,
                Arc::clone(&kills),
                mode,
                (first, Arc::clone(&seq)),
            ));
        }
    });
}

async fn serve_stand_in(
    stream: tokio::net::UnixStream,
    kills: Arc<AtomicUsize>,
    Mode { flaky, drops }: Mode,
    (first, seq): (bool, Arc<AtomicU64>),
) {
    let mut stream = BufReader::new(stream);
    let mut line = String::new();
    let last = seq.load(Ordering::SeqCst);

    stream.read_line(&mut line).await.unwrap();

    let hello = format!("{}\n", hello_frame(1, last));

    // A client that drops at once (a refused attach) is no failure of the stand-in.
    if stream.get_mut().write_all(hello.as_bytes()).await.is_err() {
        return;
    }

    if drops && !first {
        return;
    }

    loop {
        line.clear();

        if stream.read_line(&mut line).await.unwrap_or(0) == 0 {
            return;
        }

        let message: Value = serde_json::from_str(&line).unwrap_or_default();

        if message["dune_hold"] == "kill" {
            kills.fetch_add(1, Ordering::SeqCst);

            continue;
        }

        let result = match message["method"].as_str() {
            Some("initialize") => json!({"protocolVersion": 1, "agentCapabilities": {}}),
            Some("session/new") => json!({"sessionId": "s"}),
            Some("session/prompt") if flaky => json!({"stopReason": "end_turn"}),
            _ => continue,
        };
        let answer = json!({"jsonrpc": "2.0", "id": message["id"], "result": result});
        let next = seq.fetch_add(1, Ordering::SeqCst) + 1;
        let frame = format!("{}\n", line_frame(next, &answer.to_string()));
        let written = stream.get_mut().write_all(frame.as_bytes()).await;

        let dropped = (flaky && message["method"] == "session/prompt")
            || (drops && message["method"] == "session/new");

        if written.is_err() || dropped {
            return;
        }
    }
}
