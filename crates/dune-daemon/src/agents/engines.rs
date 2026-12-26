//! `engine.available`, `engine.install`, `engine.update` and `engine.remove`: the state of each
//! engine of the catalog, and the operations that change it through the launcher.

use std::sync::Arc;
use std::time::Duration;

use dune_launcher::engines::manifest::Installed;
use dune_launcher::engines::{EngineSlot, EngineSpec, SlotGuard, check_engine};
use dune_proto::model::engine::{EngineInfo, EngineState};
use dune_proto::model::session::EngineKind;
use dune_proto::{Command, ErrorCode, Event, Reply};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::engine_info::{catalog, id_of, info, kind_of, listed, path_dirs, read_manifest};
use super::engine_progress::Coalescer;
use super::{EngineAction, EngineProgress, SpawnError, Spawner};
use crate::server::{Failure, NOT_YET, SharedState};

/// At most one progress event per engine in this time.
const PROGRESS_EVERY: Duration = Duration::from_millis(500);
/// The lines waiting between the spawner and the progress events.
const PROGRESS_QUEUE: usize = 64;

pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::EngineAvailable => Ok(Reply::EngineAvailable {
            engines: available(state).await,
        }),
        Command::EngineInstall { engine } => operate(state, engine, EngineAction::Install).await,
        Command::EngineUpdate { engine } => operate(state, engine, EngineAction::Update).await,
        Command::EngineRemove { engine } => operate(state, engine, EngineAction::Remove).await,
        _ => Err(Failure::new(ErrorCode::NotAvailable, NOT_YET)),
    }
}

/// The catalog with each engine's state. Without the launcher nothing manages engines: they
/// are `manual`, or `installed` when the binary is on the daemon's `PATH`. With it, an engine
/// without a nixpkgs attribute is detected in the agent's profiles.
async fn available(state: &SharedState) -> Vec<EngineInfo> {
    if !manages(state) {
        return catalog(None, &path_dirs(&std::env::var("PATH").unwrap_or_default()));
    }

    // What the agent runs is its own profile, then the system-wide one, not the daemon's `PATH`.
    let profile = state.services.agent_profile();
    let manifest = read_manifest(&profile).await;
    let dirs = [
        profile.join("bin"),
        state.services.profiles_root.join("default/bin"),
    ];

    catalog(Some(&manifest), &dirs)
}

fn manages(state: &SharedState) -> bool {
    state
        .spawner
        .as_ref()
        .is_some_and(|spawner| spawner.manages_engines())
}

/// Checks the request, takes the daemon's engine slot and runs the operation on a task of its own:
/// a client that leaves does not leave the engine marked busy.
async fn operate(
    state: &SharedState,
    kind: EngineKind,
    action: EngineAction,
) -> Result<Reply, Failure> {
    let spec = id_of(kind)
        .ok_or_else(|| Failure::new(ErrorCode::BadRequest, "not an engine dune installs"))
        .and_then(|id| {
            check_engine(id).map_err(|error| Failure::new(ErrorCode::BadRequest, &error.0))
        })?;
    let spawner = state
        .spawner
        .clone()
        .filter(|spawner| spawner.manages_engines())
        .ok_or_else(|| {
            Failure::new(ErrorCode::NotAvailable, "engine install needs the launcher")
        })?;
    let guard = claim(&state.engine_slot)?;
    let run = Run {
        state: Arc::clone(state),
        spec,
        action,
        spawner,
        _guard: guard,
    };

    tokio::spawn(run.go())
        .await
        .map_err(|error| Failure::internal(&error))?
        .map(|engine| Reply::Engine { engine })
}

fn claim(slot: &EngineSlot) -> Result<SlotGuard, Failure> {
    slot.try_claim()
        .ok_or_else(|| Failure::new(ErrorCode::Conflict, "an engine install is running"))
}

/// One operation in flight; the slot frees when it drops.
struct Run {
    state: SharedState,
    spec: &'static EngineSpec,
    action: EngineAction,
    spawner: Arc<dyn Spawner>,
    _guard: SlotGuard,
}

impl Run {
    /// Runs the operation. `installing` and `removing` are only in the event stream: a restart
    /// of the daemon in the middle leaves clients with a stale one until the next
    /// `engine.available`, which reads the profile. A conflict from the launcher (its own slot
    /// is taken, say after such a restart) is no failure of the engine: the state before the
    /// request is published back, and the client gets the `conflict`.
    async fn go(self) -> Result<EngineInfo, Failure> {
        let busy = match self.action {
            EngineAction::Remove => EngineState::Removing,
            EngineAction::Install | EngineAction::Update => EngineState::Installing,
        };
        let profile = self.state.services.agent_profile();
        let before = read_manifest(&profile).await;
        let version = listed(self.spec, &before).and_then(|item| item.version.clone());

        self.publish(info(self.spec, busy, version, None));

        let (lines, received) = mpsc::channel(PROGRESS_QUEUE);
        let (done, ()) = tokio::join!(
            self.spawner.engine_action(self.spec.id, self.action, lines),
            self.forward(received),
        );
        let after = read_manifest(&profile).await;

        if let Err(SpawnError::Conflict(message)) = &done {
            self.publish(settled(self.spec, &after));

            return Err(Failure::new(ErrorCode::Conflict, message));
        }

        let end = ended(self.spec, &after, done);

        self.publish(end.clone());

        Ok(end)
    }

    fn publish(&self, info: EngineInfo) {
        if let Err(error) = self.state.hub.publish(Event::EngineUpdated(info)) {
            tracing::error!(%error, "cannot publish an engine update");
        }
    }

    /// Publishes the progress lines, at most one event per [`PROGRESS_EVERY`].
    async fn forward(&self, mut received: mpsc::Receiver<EngineProgress>) {
        let mut coalescer = Coalescer::new(PROGRESS_EVERY);

        loop {
            let line = match coalescer.wait(Instant::now()) {
                None => received.recv().await,
                Some(delay) => {
                    tokio::select! {
                        line = received.recv() => line,
                        () = tokio::time::sleep(delay) => {
                            self.progress(coalescer.flush(Instant::now()));

                            continue;
                        }
                    }
                }
            };
            let Some(EngineProgress { line, skipped }) = line else {
                break;
            };

            self.progress(coalescer.push(line, skipped, Instant::now()));
        }

        self.progress(coalescer.finish(Instant::now()));
    }

    fn progress(&self, emit: Option<(String, u32)>) {
        let Some((line, skipped)) = emit else {
            return;
        };
        let event = Event::EngineProgress {
            engine: kind_of(self.spec),
            line,
            skipped,
        };

        if let Err(error) = self.state.hub.publish(event) {
            tracing::error!(%error, "cannot publish engine progress");
        }
    }
}

/// The engine as the manifest lists it: installed with its version, or absent.
fn settled(spec: &EngineSpec, manifest: &[Installed]) -> EngineInfo {
    match listed(spec, manifest) {
        Some(item) => info(spec, EngineState::Installed, item.version.clone(), None),
        None => info(spec, EngineState::Absent, None, None),
    }
}

/// How the operation ended, from what the manifest says now: the engine is installed or absent,
/// or the operation failed (an engine that is still installed, after a rollback, keeps its version).
fn ended(spec: &EngineSpec, manifest: &[Installed], done: Result<(), SpawnError>) -> EngineInfo {
    match done {
        Ok(()) => settled(spec, manifest),
        Err(error) => {
            let version = listed(spec, manifest).and_then(|item| item.version.clone());

            info(spec, EngineState::Failed, version, Some(error.to_string()))
        }
    }
}
