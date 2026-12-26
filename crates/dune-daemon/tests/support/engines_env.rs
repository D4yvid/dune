//! A launcher stand-in as a spawner double, and a server whose services point at a temp
//! profile: the engine tests run no Nix.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dune_daemon::agents::{
    EngineAction, EngineProgress, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use dune_daemon::config::ServiceConfig;
use dune_proto::model::engine::{EngineInfo, EngineState};
use dune_proto::model::session::EngineKind;
use dune_proto::{Command, Event, Reply};
use tokio::sync::{Semaphore, mpsc};

use super::projects_env::{Env, connect};
use super::{Setup, test_services};

pub const CODEX_MANIFEST: &str = r#"{"version":3,"elements":{"codex":{"storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.171.0"]}}}"#;
pub const CLAUDE_MANIFEST: &str = r#"{"version":3,"elements":{"claude-code":{"storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-claude-code-2.1.331"]}}}"#;

/// A launcher stand-in: sends `lines` as progress, waits for `gate` permits, then answers with
/// `outcome`; on success it leaves `manifest_after` in the profile like nix would.
#[derive(Debug)]
pub struct Fake {
    pub lines: Vec<String>,
    pub outcome: Result<(), SpawnError>,
    pub gate: Option<Arc<Semaphore>>,
    pub manifest: PathBuf,
    pub manifest_after: Option<&'static str>,
    pub seen: Arc<Mutex<Vec<(String, EngineAction)>>>,
}

impl Fake {
    pub fn new(profile: &Path) -> Self {
        Self {
            lines: Vec::new(),
            outcome: Ok(()),
            gate: None,
            manifest: profile.join("manifest.json"),
            manifest_after: None,
            seen: Arc::default(),
        }
    }
}

impl Spawner for Fake {
    fn manages_engines(&self) -> bool {
        true
    }

    fn engine_action<'a>(
        &'a self,
        engine: &'a str,
        action: EngineAction,
        progress: mpsc::Sender<EngineProgress>,
    ) -> SpawnFuture<'a, ()> {
        Box::pin(async move {
            self.seen.lock().unwrap().push((engine.to_owned(), action));

            for line in &self.lines {
                let _ = progress
                    .send(EngineProgress {
                        line: line.clone(),
                        skipped: 0,
                    })
                    .await;
            }

            if let Some(gate) = &self.gate {
                gate.acquire().await.unwrap().forget();
            }

            if self.outcome.is_ok()
                && let Some(text) = self.manifest_after
            {
                std::fs::write(&self.manifest, text).unwrap();
            }

            self.outcome.clone()
        })
    }

    fn spawn_holder(&self, _: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
    }

    fn create_project<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
    }

    fn clone_project<'a>(&'a self, _: &'a str, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
    }

    fn import_project<'a>(&'a self, _: &'a Path) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(SpawnError::NotAvailable(String::new())) })
    }

    fn kill_holder<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn projects_root(&self) -> Option<&Path> {
        None
    }
}

/// The agent's profile folder under a temp dir, and a server whose services point at it.
pub struct Fixture {
    pub env: Env,
    pub profile: PathBuf,
}

pub async fn start(make: impl FnOnce(Fake) -> Fake) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let profiles = dir.path().join("profiles");
    let services = ServiceConfig {
        profiles_root: profiles,
        ..test_services()
    };
    let profile = services.agent_profile();

    std::fs::create_dir_all(&profile).unwrap();

    let setup = Setup {
        spawner: Some(Arc::new(make(Fake::new(&profile)))),
        services,
        ..Setup::default()
    };
    let env = connect(setup, dir, tempfile::tempdir().unwrap()).await;

    Fixture { env, profile }
}

pub fn manifest(fixture: &Fixture, text: &str) {
    std::fs::write(fixture.profile.join("manifest.json"), text).unwrap();
}

pub fn install(engine: EngineKind) -> Command {
    Command::EngineInstall { engine }
}

pub fn info_of(reply: Reply) -> EngineInfo {
    match reply {
        Reply::Engine { engine } => engine,
        other => panic!("expected an engine, got {other:?}"),
    }
}

/// Sends a command and returns its reply, keeping the events read meanwhile.
pub async fn ask(env: &mut Env, id: &str, command: Command) -> Reply {
    match env.client.request_keeping(id, command).await {
        Event::Result(result) => result.reply,
        other => panic!("expected a result, got {other:?}"),
    }
}

/// The engine events of the connection until an `engine.updated` in `last` arrives.
pub async fn engine_events(env: &mut Env, last: EngineState) -> Vec<Event> {
    let mut events = Vec::new();

    loop {
        let event = env.client.next_envelope().await.event;
        let done = matches!(&event, Event::EngineUpdated(info) if info.state == last);

        if matches!(
            event,
            Event::EngineUpdated(_) | Event::EngineProgress { .. }
        ) {
            events.push(event);
        }

        if done {
            return events;
        }
    }
}
