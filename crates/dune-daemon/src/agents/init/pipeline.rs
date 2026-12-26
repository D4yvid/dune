//! The phase machine of a run. It is driven by the session events the manager emits, but each
//! step reads the stored state of the sessions, so it never depends on having seen an event: a
//! daemon that restarted resumes a run from its stored phase.
//!
//! Only this module writes a run's row, and only under the run's lock: a step reads the run
//! fresh, so two specialists ending together are both recorded.

use dune_proto::Command;
use dune_proto::model::init::{InitPhase, Specialist, SpecialistState};
use dune_store::sessions;

use super::runs::{self, Run};
use super::workers::{merge_one, refresh, start_one};
use super::{finish, progress};
use crate::agents::manager;
use crate::server::SharedState;

/// The most steps one `reconcile` takes: each moves a run forward, so a run that needs more is
/// stuck, and the next event goes on from there.
const MAX_STEPS: usize = 256;

/// What a step leaves to do.
pub(super) enum Step {
    /// The run changed: look again.
    Again,
    /// Nothing to do until a session changes.
    Wait,
    /// The run is over (or gone).
    Over,
}

/// Where a session stands, as far as a run cares.
pub(super) enum Seen {
    Gone,
    Idle,
    Active,
    /// Ended in error or closed, with the reason.
    Ended(String),
}

/// Takes the run `id` as far as its sessions allow. Runs of one id go one at a time.
pub(crate) async fn reconcile(state: &SharedState, id: &str) {
    let lock = state.init.run_lock(id);
    let turn = lock.lock().await;

    for _ in 0..MAX_STEPS {
        match step(state, id).await {
            Step::Again => {}
            Step::Wait => return,
            Step::Over => {
                drop(turn);
                state.init.forget(id);

                return;
            }
        }
    }

    tracing::warn!(run = %id, "an init run took too many steps at once");
}

async fn step(state: &SharedState, id: &str) -> Step {
    let Some(mut run) = runs::load(state, id).await else {
        return Step::Over;
    };

    match run.wire.phase {
        InitPhase::Coordinating => coordinating(state, &mut run).await,
        InitPhase::Specialists => specialists(state, &mut run).await,
        InitPhase::Finishing => finishing(state, &mut run).await,
        InitPhase::Done | InitPhase::Failed | InitPhase::Unknown => Step::Over,
    }
}

pub(super) async fn seen(state: &SharedState, id: &str) -> Seen {
    let wanted = id.to_owned();
    let found = state
        .read(move |reader| sessions::get_session(reader, &wanted))
        .await;

    match found {
        Ok(None) => Seen::Gone,
        Ok(Some(row)) => match row.state.as_str() {
            "idle" => Seen::Idle,
            "error" => Seen::Ended(format!(
                "ended in error: {}",
                row.error.as_deref().unwrap_or("no reason given")
            )),
            "closed" => Seen::Ended("was closed".to_owned()),
            _ => Seen::Active,
        },
        Err(error) => {
            tracing::error!(%error, session = %id, "cannot read a session for /init");

            Seen::Active
        }
    }
}

/// Ends the run in `failed` with `why`.
pub(super) async fn fail(state: &SharedState, run: &mut Run, why: &str) -> Step {
    run.note(why);
    run.wire.phase = InitPhase::Failed;
    runs::save(state, run).await;

    Step::Over
}

/// Saves `run`; a store that refuses leaves the run for the next event.
pub(super) async fn advance(state: &SharedState, run: &mut Run) -> Step {
    if runs::save(state, run).await {
        Step::Again
    } else {
        Step::Wait
    }
}

async fn coordinating(state: &SharedState, run: &mut Run) -> Step {
    match seen(state, &run.wire.coordinator_session).await {
        Seen::Active => Step::Wait,
        Seen::Gone => fail(state, run, "the coordinator's session is gone").await,
        Seen::Ended(why) => fail(state, run, &format!("the coordinator {why}")).await,
        Seen::Idle => {
            let workdir = coordinator_row(state, run)
                .await
                .and_then(|row| row.workdir);
            let planned = progress::plan(workdir).await;

            for note in &planned.notes {
                run.note(note);
            }

            run.wire.specialists = planned
                .picks
                .into_iter()
                .map(|pick| Specialist {
                    role: pick.role.to_owned(),
                    session_id: String::new(),
                    state: SpecialistState::Running,
                    note: pick.reason,
                })
                .collect();
            run.wire.phase = InitPhase::Specialists;

            advance(state, run).await
        }
    }
}

pub(super) async fn coordinator_row(
    state: &SharedState,
    run: &Run,
) -> Option<sessions::SessionRow> {
    let id = run.wire.coordinator_session.clone();

    state
        .read(move |reader| sessions::get_session(reader, &id))
        .await
        .ok()
        .flatten()
}

async fn specialists(state: &SharedState, run: &mut Run) -> Step {
    let unstarted = run
        .wire
        .specialists
        .iter()
        .position(|s| s.state == SpecialistState::Running && s.session_id.is_empty());

    if let Some(at) = unstarted {
        return start_one(state, run, at).await;
    }

    if refresh(state, run).await {
        return advance(state, run).await;
    }

    let running = |s: &Specialist| s.state == SpecialistState::Running;

    if run.wire.specialists.iter().any(running) {
        return Step::Wait;
    }

    // The branches merge one at a time, in catalog order (the order the list is kept in).
    match run
        .wire
        .specialists
        .iter()
        .position(|s| s.state == SpecialistState::Done)
    {
        Some(at) => {
            merge_one(state, run, at).await;

            advance(state, run).await
        }
        None => begin_finish(state, run).await,
    }
}

/// Every specialist is settled: the coordinator finishes. The phase is stored first, so a
/// daemon that stops before the prompt goes out finds it missing (see `finishing`).
async fn begin_finish(state: &SharedState, run: &mut Run) -> Step {
    match seen(state, &run.wire.coordinator_session).await {
        Seen::Gone => return fail(state, run, "the coordinator's session is gone").await,
        Seen::Ended(why) => return fail(state, run, &format!("the coordinator {why}")).await,
        Seen::Idle | Seen::Active => {}
    }

    run.wire.phase = InitPhase::Finishing;

    if !runs::save(state, run).await {
        return Step::Wait;
    }

    send_finish(state, run).await
}

async fn send_finish(state: &SharedState, run: &mut Run) -> Step {
    let command = Command::SessionPrompt {
        session_id: run.wire.coordinator_session.clone(),
        text: finish::prompt(state, run).await,
    };

    match manager::handle(state, command).await {
        Ok(_) => Step::Wait,
        Err(failure) => {
            let why = format!("cannot prompt the coordinator: {}", failure.message());

            fail(state, run, &why).await
        }
    }
}

async fn finishing(state: &SharedState, run: &mut Run) -> Step {
    match seen(state, &run.wire.coordinator_session).await {
        Seen::Active => Step::Wait,
        Seen::Gone => fail(state, run, "the coordinator's session is gone").await,
        Seen::Ended(why) => fail(state, run, &format!("the coordinator {why}")).await,
        Seen::Idle if finish::was_prompted(state, &run.wire.coordinator_session).await => {
            run.wire.phase = InitPhase::Done;
            runs::save(state, run).await;

            Step::Over
        }
        Seen::Idle => send_finish(state, run).await,
    }
}
