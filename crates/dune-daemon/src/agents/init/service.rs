//! The service that drives the runs: it listens to the session events, and resumes the stored
//! runs when the daemon starts.

use std::sync::{Arc, Weak};

use dune_proto::Event;
use dune_proto::model::session::SessionState;
use dune_store::init_runs;
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;

use super::pipeline::reconcile;
use crate::server::{AppState, SharedState};

/// The running service; dropping it stops it.
pub(crate) struct InitService(JoinHandle<()>);

impl Drop for InitService {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl InitService {
    /// Subscribes to the events now (so none between here and the first look is missed), waits
    /// for `ready` (the sessions are re-attached), looks at every unfinished run, then follows
    /// the events.
    pub(crate) fn start(state: &SharedState, ready: oneshot::Receiver<()>) -> InitService {
        let events = state.hub.subscribe(None).live;

        InitService(tokio::spawn(run(Arc::downgrade(state), events, ready)))
    }
}

/// Whether the event can move a run: a session stopped, or went away.
fn moves_a_run(event: &Event) -> bool {
    match event {
        Event::SessionUpdated(session) => matches!(
            session.state,
            SessionState::Idle | SessionState::Error | SessionState::Closed
        ),
        Event::SessionDeleted { .. } => true,
        _ => false,
    }
}

async fn run(
    weak: Weak<AppState>,
    mut events: broadcast::Receiver<dune_proto::Envelope>,
    ready: oneshot::Receiver<()>,
) {
    // A sender dropped unsent (the start failed) ends the wait as well.
    let _ = ready.await;

    if !resume(&weak).await {
        return;
    }

    loop {
        // No strong reference to the state is held while waiting: a stopped server drops its
        // state (and its store lock) while this task still waits.
        let look = match events.recv().await {
            Ok(envelope) => moves_a_run(&envelope.event),
            // Events were missed: the stored states tell what they said.
            Err(broadcast::error::RecvError::Lagged(_)) => true,
            Err(broadcast::error::RecvError::Closed) => return,
        };

        if look && !look_at_all(&weak).await {
            return;
        }
    }
}

/// Takes the unfinished runs of the store as far as they go; `false` once the server is gone.
async fn resume(weak: &Weak<AppState>) -> bool {
    let Some(state) = weak.upgrade() else {
        return false;
    };

    match state.read(init_runs::list_unfinished).await {
        Ok(runs) => {
            for run in runs {
                state.init.track(&run.id);
            }
        }
        Err(error) => tracing::error!(%error, "cannot list the init runs"),
    }

    drop(state);

    look_at_all(weak).await
}

/// Takes every run that is not over as far as it goes; `false` once the server is gone. With no
/// run, nothing is awaited.
async fn look_at_all(weak: &Weak<AppState>) -> bool {
    let Some(state) = weak.upgrade() else {
        return false;
    };

    for id in state.init.active_ids() {
        reconcile(&state, &id).await;
    }

    true
}
