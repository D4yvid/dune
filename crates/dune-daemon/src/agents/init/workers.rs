//! The specialists of a run: starting their sessions, following them, merging their branches.

use dune_proto::model::init::{Specialist, SpecialistState};
use dune_proto::model::session::WorkMode;
use dune_proto::{Command, Reply};

use super::briefs;
use super::pipeline::{Seen, Step, advance, coordinator_row, fail, seen};
use super::runs::Run;
use crate::agents::manager;
use crate::agents::worktree::merge_session;
use crate::server::SharedState;

/// Starts the session of the specialist at `at`, on the coordinator's branch, the normal way.
pub(super) async fn start_one(state: &SharedState, run: &mut Run, at: usize) -> Step {
    let Some(branch) = coordinator_row(state, run).await.and_then(|row| row.branch) else {
        return fail(state, run, "the coordinator's worktree is gone").await;
    };

    let role = run.wire.specialists[at].role.clone();
    let profile = run.profiles.get(&role).cloned().unwrap_or_default();
    let command = Command::SessionStart {
        profile_id: profile,
        project_id: Some(run.wire.project_id.clone()),
        title: Some(format!("/init {role}")),
        prompt: briefs::for_role(&role).map(str::to_owned),
        mode: Some(WorkMode::Worktree),
        base: Some(branch),
    };

    match manager::handle(state, command).await {
        Ok(Reply::Session { session }) => {
            run.wire.specialists[at].session_id = session.id;
        }
        Ok(_) => fail_specialist(&mut run.wire.specialists[at], "the start gave no session"),
        Err(failure) => fail_specialist(&mut run.wire.specialists[at], failure.message()),
    }

    advance(state, run).await
}

fn fail_specialist(specialist: &mut Specialist, why: &str) {
    specialist.state = SpecialistState::Failed;
    specialist.note = format!("could not start: {why}");
}

/// Moves each running specialist to `done` or `failed` by its session; whether any changed.
pub(super) async fn refresh(state: &SharedState, run: &mut Run) -> bool {
    let mut changed = false;

    for specialist in &mut run.wire.specialists {
        if specialist.state != SpecialistState::Running {
            continue;
        }

        match seen(state, &specialist.session_id).await {
            Seen::Active => continue,
            Seen::Idle => specialist.state = SpecialistState::Done,
            Seen::Gone => {
                specialist.state = SpecialistState::Failed;
                specialist.note = "its session was deleted".to_owned();
            }
            Seen::Ended(why) => {
                specialist.state = SpecialistState::Failed;
                specialist.note = format!("its session {why}");
            }
        }

        changed = true;
    }

    changed
}

/// Merges the branch of the specialist at `at` into the coordinator's.
pub(super) async fn merge_one(state: &SharedState, run: &mut Run, at: usize) {
    let coordinator = run.wire.coordinator_session.clone();
    let specialist = &mut run.wire.specialists[at];
    let merged = merge_session(state, &specialist.session_id, Some(&coordinator)).await;

    match merged {
        Ok(result) if !result.conflicts.is_empty() => {
            specialist.state = SpecialistState::Conflict;
            specialist.note = format!("conflicts in: {}", result.conflicts.join(", "));
        }
        Ok(result) => {
            specialist.state = SpecialistState::Merged;

            if result.uncommitted > 0 {
                specialist.note = format!(
                    "{} file(s) left uncommitted in its worktree were not merged",
                    result.uncommitted
                );
            }
        }
        Err(failure) => {
            specialist.state = SpecialistState::Conflict;
            specialist.note = format!("not merged: {}", failure.message());
        }
    }
}
