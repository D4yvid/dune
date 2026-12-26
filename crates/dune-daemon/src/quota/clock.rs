//! The quota clock: wakes each sleeping account once its reset (and the wake grace) has passed.
//! One timer at a time, rearmed when a new sleep arrives.

use std::sync::{Arc, Weak};
use std::time::Duration;

use dune_store::sessions::SessionRow;
use dune_store::{profiles, sessions, sleeps};
use tokio::task::JoinHandle;

use super::Account;
use crate::agents;
use crate::hub::now_ms;
use crate::server::{AppState, SharedState};

/// The running clock; dropping it stops it.
pub(crate) struct QuotaClock(JoinHandle<()>);

impl Drop for QuotaClock {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl QuotaClock {
    /// Loads the stored sleeps, then wakes accounts as their time comes. A sleep that ended
    /// while the daemon was down wakes at once.
    pub(crate) async fn start(state: &SharedState) -> QuotaClock {
        match state.read(sleeps::list_sleeps).await {
            Ok(rows) => {
                for row in rows {
                    state.quota.add_sleep((row.engine, row.account), row.until);
                }
            }
            Err(error) => tracing::error!(%error, "cannot load the stored quota sleeps"),
        }

        QuotaClock(tokio::spawn(run(Arc::downgrade(state))))
    }
}

async fn run(weak: Weak<AppState>) {
    loop {
        let (wait, added) = {
            let Some(state) = weak.upgrade() else {
                return;
            };
            let grace =
                u64::try_from(state.sessions.timings().wake_grace.as_millis()).unwrap_or(u64::MAX);

            for account in state.quota.take_due(now_ms(), grace) {
                wake(&state, account).await;
            }

            let wait = state
                .quota
                .next_due(grace)
                .map(|due| Duration::from_millis(due.saturating_sub(now_ms())));

            (wait, state.quota.notifier())
        };

        // No strong reference to the state is held while waiting: a stopped server drops its
        // state (and its store lock) while this task still sleeps.
        match wait {
            Some(wait) => {
                let _ = tokio::time::timeout(wait, added.notified()).await;
            }
            None => added.notified().await,
        }
    }
}

/// Wakes the sessions of `account`, then forgets the sleep.
async fn wake(state: &SharedState, account: Account) {
    tracing::info!(engine = %account.0, account = %account.1, "the account's quota sleep is over");
    state.quota.forget_limits(&account);

    for row in members(state, &account).await {
        agents::wake_session(state, &row).await;
    }

    forget(state, account).await;
}

/// Removes the stored sleep. Last: a crash before this wakes the account again at the next
/// start, and a session that already woke is not touched twice.
async fn forget(state: &SharedState, (engine, account): Account) {
    let cleared = state
        .store
        .write(move |tx| sleeps::clear_sleep(tx, &engine, &account))
        .await;

    if let Err(error) = cleared {
        tracing::error!(%error, "cannot clear the quota sleep");
    }
}

/// The stored sessions on `account`.
pub(crate) async fn members(state: &SharedState, account: &Account) -> Vec<SessionRow> {
    let wanted = account.clone();
    let found = state
        .read(move |reader| {
            let profiles = profiles::list_profiles(reader)?;
            let rows = sessions::list_sessions(reader, None)?;

            Ok(rows
                .into_iter()
                .filter(|row| {
                    profiles.iter().any(|profile| {
                        profile.id == row.profile_id
                            && (profile.engine.as_str(), profile.account.as_str())
                                == (wanted.0.as_str(), wanted.1.as_str())
                    })
                })
                .collect::<Vec<_>>())
        })
        .await;

    found.unwrap_or_else(|error| {
        tracing::error!(%error, "cannot list the sessions of an account");

        Vec::new()
    })
}
