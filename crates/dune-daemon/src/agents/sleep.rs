//! Quota sleep on a session's task: a turn that hits the account's usage limit puts the account
//! to sleep, its sessions with it; each wakes after the reset (see `quota::clock`).

use dune_core::quota::{CONTINUE_PROMPT, Wake, rfc3339_utc, turn_sleep, wake_action};
use dune_proto::model::session::SessionState;
use dune_store::sessions::{self, SessionRow};
use dune_store::sleeps::{self, SleepRow};
use serde_json::Value;
use tokio::sync::oneshot;

use super::queue::PromptQueue;
use super::seed;
use super::session::{Actor, Answer, Link, Op, Seed};
use crate::hub::now_ms;
use crate::quota::{Account, clamp_until, members};
use crate::server::{Failure, SharedState};

/// The states of a session that a sleep applies to.
const SLEEPABLE: [&str; 5] = ["idle", "starting", "working", "waiting_owner", "sleeping"];

fn now_secs() -> i64 {
    i64::try_from(now_ms() / 1000).unwrap_or(i64::MAX)
}

/// Why the turn hit the limit, as the agent said it.
fn reason(result: &Value) -> String {
    let meta = &result["_meta"]["dune"];
    let message = meta["quotaError"]["message"]
        .as_str()
        .or_else(|| meta["turnError"]["message"].as_str());

    message.unwrap_or("usage limit").to_owned()
}

impl Actor {
    /// The engine account of the session's profile: what sleeps and wakes together.
    pub(super) fn account(&self) -> Account {
        (self.profile.engine.clone(), self.profile.account.clone())
    }

    /// Records the limits an agent update reports, before the update is folded.
    pub(super) fn note_limits(&self, app: &SharedState, params: &Value) {
        let meta = &params["update"]["_meta"]["dune"];
        let (engine, account) = self.account();

        for name in ["rateLimit", "codexRateLimits"] {
            if let Some(limits) = meta.get(name).filter(|limits| limits.is_object()) {
                app.quota.note_limits(&engine, &account, limits.clone());
            }
        }
    }

    /// After a turn ended with `result`: when it hit the account's usage limit, the account
    /// sleeps (`true`) and the session with it, its turn cut. The state stays `sleeping` and the
    /// queue is not drained.
    pub(super) async fn after_turn(&mut self, app: &SharedState, result: &Value) -> bool {
        let (engine, account) = self.account();
        let now = now_secs();
        let limits = app.quota.limits(&engine, &account);
        let Some(until) = turn_sleep(result, limits.as_ref(), now) else {
            return false;
        };

        let until = u64::try_from(clamp_until(until, now)).unwrap_or(0);
        let until = until.saturating_mul(1000);
        let until = app
            .quota
            .sleeping(&engine, &account)
            .map_or(until, |own| own.max(until));
        let row = SleepRow {
            engine: engine.clone(),
            account: account.clone(),
            until,
            reason: reason(result),
            started_at: now_ms(),
        };

        if let Err(error) = app.store.write(move |tx| sleeps::put_sleep(tx, &row)).await {
            tracing::error!(%error, "cannot store the quota sleep");
        }

        // In the book before the others are told: a session that starts now sees it.
        app.quota
            .add_sleep((engine.clone(), account.clone()), until);
        self.sleep_until = Some(until);
        self.mark_cut(app, true).await;

        let text = format!(
            "the {engine} account {account} hit its usage limit; the session resumes after {}",
            rfc3339_utc(i64::try_from(until / 1000).unwrap_or(i64::MAX))
        );
        let changes = self.transcript.push_error(text);

        self.changed(&changes);
        self.save(app, false).await;
        self.set_state(app, SessionState::Sleeping, None).await;
        self.sleep_others(app, until).await;

        true
    }

    /// Tells every other live session of the account to sleep too.
    async fn sleep_others(&self, app: &SharedState, until: u64) {
        for row in members(app, &self.account()).await {
            if row.id == self.row.id {
                continue;
            }

            if let Some(ops) = app.sessions.lookup(&row.id) {
                let _ = ops.send(Op::Sleep { until });
            }
        }
    }

    /// `Op::Sleep`: the account sleeps until `until` (unix ms). An idle session goes to sleep; a
    /// working one finishes its turn first.
    pub(super) async fn on_sleep(&mut self, app: &SharedState, until: u64) {
        if self.closing.is_some() || !SLEEPABLE.contains(&self.row.state.as_str()) {
            return;
        }

        self.sleep_until = Some(self.sleep_until.map_or(until, |own| own.max(until)));

        if self.turn.is_none() {
            self.set_state(app, SessionState::Sleeping, None).await;
        }
    }

    /// `Op::Wake`: the account's sleep is over. The session goes idle, its cut is forgotten, and
    /// it sends its queued prompts, else `continue` when its turn was cut, else nothing.
    pub(super) async fn on_wake(&mut self, app: &SharedState) {
        let flagged = self.sleep_until.take().is_some();
        let asleep = flagged || self.row.state == "sleeping";

        if self.closing.is_some() || self.turn.is_some() {
            // A turn still running ends as usual (and no longer sleeps).
            return;
        }

        if !asleep {
            // Not asleep: no mark of a cut turn is kept.
            self.mark_cut(app, false).await;

            return;
        }

        let action = wake_action(usize::from(!self.queue.is_empty()), self.row.cut);

        self.mark_cut(app, false).await;

        if self.row.state == "sleeping" {
            self.set_state(app, SessionState::Idle, None).await;
        }

        match action {
            Wake::Idle => {}
            Wake::Queued => self.resume(app, None).await,
            Wake::Continue => self.resume(app, Some(CONTINUE_PROMPT.to_owned())).await,
        }
    }

    /// Sends `text`, or the next queued prompt, bringing the agent up first when it is down.
    async fn resume(&mut self, app: &SharedState, text: Option<String>) {
        match (&self.link, text) {
            (Link::Down, text) => {
                // Nobody waits for this start: its answer is dropped.
                let (reply, _) = oneshot::channel();

                self.begin_connect(app, text, reply).await;
            }
            (Link::Up(_), Some(text)) => self.send_prompt(app, text).await,
            (Link::Up(_), None) => self.pump(app).await,
            // The connect that is coming up sends the queue.
            (_, Some(text)) => self.enqueue(app, text).await,
            (_, None) => {}
        }
    }

    /// Takes over the account's sleep when it began after this task did.
    pub(super) fn adopt_account_sleep(&mut self, app: &SharedState) {
        if self.sleep_until.is_none() {
            let (engine, account) = self.account();

            self.sleep_until = app.quota.sleeping(&engine, &account);
        }
    }

    /// A prompt while the account sleeps: queued, sent at the wake.
    pub(super) async fn hold_prompt(
        &mut self,
        app: &SharedState,
        text: Option<String>,
        reply: Answer,
    ) {
        if let Some(text) = text {
            self.enqueue(app, text).await;
        }

        if self.turn.is_none() {
            self.set_state(app, SessionState::Sleeping, None).await;
        }

        let _ = reply.send(Ok(self.session_reply()));
    }

    /// Stores whether the session's last turn was cut by a limit.
    async fn mark_cut(&mut self, app: &SharedState, cut: bool) {
        if self.row.cut == cut {
            return;
        }

        self.row.cut = cut;

        let id = self.row.id.clone();

        if let Err(error) = app
            .store
            .write(move |tx| sessions::set_cut(tx, &id, cut))
            .await
        {
            tracing::error!(%error, session = %self.row.id, "cannot store the cut mark");
        }
    }
}

/// Wakes a stored session of an account whose sleep is over: a live task is told; one without a
/// task wakes `idle` in the store when it has nothing to do (no agent starts only to sit idle),
/// else gets a task, which brings its agent up. A session being deleted is skipped, and one
/// being closed stays closed.
pub(crate) async fn wake_session(state: &SharedState, row: &SessionRow) {
    if let Err(failure) = wake(state, row).await {
        tracing::warn!(session = %row.id, error = failure.message(), "cannot wake the session");
    }
}

async fn wake(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    if state.sessions.is_deleting(&row.id) {
        return Ok(());
    }

    if !state.sessions.is_live(&row.id) {
        let seed = seed::load(state, &row.id).await?;

        // Judged on the row as loaded now, not as the account listing had it: a close or a
        // wake may have come in between.
        if seed.row.state != "sleeping" {
            return forget_cut(state, &seed.row).await;
        }

        let queued = !PromptQueue::from_items(&seed.items).is_empty();
        let idle = wake_action(usize::from(queued), seed.row.cut) == Wake::Idle;

        if idle && !state.sessions.is_live(&row.id) && !state.sessions.is_deleting(&row.id) {
            return wake_idle(state, seed).await;
        }
    }

    let ops = state.sessions.revive(state, &row.id).await?;

    let _ = ops.send(Op::Wake);

    Ok(())
}

/// A session without a task that has nothing to do leaves `sleeping` for `idle` in the store; no
/// agent starts. The move only happens from `sleeping`, so a close that came first stays closed.
async fn wake_idle(state: &SharedState, seed: Seed) -> Result<(), Failure> {
    let (id, now) = (seed.row.id.clone(), now_ms());
    let moved = state
        .store
        .write(move |tx| sessions::set_state_if(tx, &id, "sleeping", "idle", now))
        .await
        .map_err(|error| Failure::internal(&error))?;

    if moved {
        let mut row = seed.row;

        row.state = "idle".to_owned();
        row.error = None;
        row.updated_at = now;
        seed::announce(state, &row, seed.engine);
    }

    Ok(())
}

/// A session that is not asleep keeps no mark of a turn the limit cut.
async fn forget_cut(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    if !row.cut {
        return Ok(());
    }

    let id = row.id.clone();

    state
        .store
        .write(move |tx| sessions::set_cut(tx, &id, false))
        .await
        .map_err(|error| Failure::internal(&error))
}
