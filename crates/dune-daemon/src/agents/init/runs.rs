//! A run as the pipeline holds it, and how it reaches the store and the clients. Only the
//! pipeline writes a run's row (see `pipeline::reconcile`).

use std::collections::BTreeMap;

use dune_proto::Event;
use dune_proto::model::init::{InitPhase, InitRun, Specialist};
use dune_store::init_runs::{self, InitRunRow};
use serde::Serialize;

use crate::hub::now_ms;
use crate::server::SharedState;

/// The name a unit enum has on the wire (and in the store).
pub(super) fn name<T: Serialize>(value: T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => "unknown".to_owned(),
    }
}

/// A stored run: what the wire shows, and the profile of each role.
pub(super) struct Run {
    pub wire: InitRun,
    pub profiles: BTreeMap<String, String>,
}

impl Run {
    pub(super) fn from_row(row: &InitRunRow) -> Run {
        let phase = serde_json::from_value(serde_json::Value::String(row.phase.clone()))
            .unwrap_or(InitPhase::Unknown);
        let specialists: Vec<Specialist> =
            serde_json::from_str(&row.specialists).unwrap_or_else(|error| {
                tracing::error!(%error, run = %row.id, "a run's stored specialists are corrupt");

                Vec::new()
            });

        Run {
            wire: InitRun {
                id: row.id.clone(),
                project_id: row.project_id.clone(),
                coordinator_session: row.coordinator_session.clone(),
                phase,
                specialists,
                note: row.note.clone(),
                created_at: row.created_at,
                updated_at: row.updated_at,
            },
            profiles: serde_json::from_str(&row.role_profiles).unwrap_or_default(),
        }
    }

    pub(super) fn to_row(&self) -> InitRunRow {
        InitRunRow {
            id: self.wire.id.clone(),
            project_id: self.wire.project_id.clone(),
            coordinator_session: self.wire.coordinator_session.clone(),
            phase: name(self.wire.phase),
            specialists: serde_json::to_string(&self.wire.specialists).unwrap_or_default(),
            role_profiles: serde_json::to_string(&self.profiles).unwrap_or_default(),
            note: self.wire.note.clone(),
            created_at: self.wire.created_at,
            updated_at: self.wire.updated_at,
        }
    }

    /// Adds `text` to the run's note.
    pub(super) fn note(&mut self, text: &str) {
        if !self.wire.note.is_empty() {
            self.wire.note.push_str("; ");
        }

        self.wire.note.push_str(text);
    }
}

/// The run `id`, when it exists.
pub(super) async fn load(state: &SharedState, id: &str) -> Option<Run> {
    let id = id.to_owned();

    match state
        .read(move |reader| init_runs::get_run(reader, &id))
        .await
    {
        Ok(row) => row.as_ref().map(Run::from_row),
        Err(error) => {
            tracing::error!(%error, "cannot read an init run");

            None
        }
    }
}

/// Stores the run's phase, specialists and note, then tells the clients. `false` when the store
/// refused (the run is then left as it was).
pub(super) async fn save(state: &SharedState, run: &mut Run) -> bool {
    run.wire.updated_at = now_ms();

    let row = run.to_row();
    let written = state
        .store
        .write(move |tx| init_runs::update_run(tx, &row))
        .await;

    if let Err(error) = written {
        tracing::error!(%error, run = %run.wire.id, "cannot store an init run");

        return false;
    }

    announce(state, run);

    true
}

pub(super) fn announce(state: &SharedState, run: &Run) {
    let event = Event::InitUpdated {
        run: run.wire.clone(),
    };

    if let Err(error) = state.hub.publish(event) {
        tracing::error!(%error, "cannot publish an init update");
    }
}
