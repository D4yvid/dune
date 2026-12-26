//! The session commands: each reaches its session's task, or the store for a session without
//! one.

use dune_proto::{Command, ErrorCode, Reply};
use tokio::sync::oneshot;

use super::manager::{ATTEMPTS, Ops, bad};
use super::session::{Answer, Op};
use super::{delete, seed, stored, worktree};
use crate::server::{Failure, SharedState};

/// Handles the session commands.
pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::SessionStart {
            profile_id,
            project_id,
            title,
            prompt,
            mode,
            base,
        } => {
            let wanted = seed::Wanted {
                profile_id,
                project_id,
                title,
                mode,
                base,
            };

            start(state, wanted, prompt).await
        }
        Command::SessionPrompt { session_id, text } => {
            let op = |text: &str| {
                let text = Some(text.to_owned());

                move |reply| Op::Prompt { text, reply }
            };

            prompt(state, &session_id, &text, op).await
        }
        Command::SessionSteer { session_id, text } => {
            let op = |text: &str| {
                let text = text.to_owned();

                move |reply| Op::Steer { text, reply }
            };

            prompt(state, &session_id, &text, op).await
        }
        Command::SessionStop { session_id } => stop(state, &session_id).await,
        Command::SessionClose { session_id } => close(state, &session_id).await,
        Command::SessionDelete { session_id } => delete::delete(state, &session_id).await,
        Command::SessionMerge { session_id } => worktree::merge(state, &session_id).await,
        Command::SessionTranscript {
            session_id,
            from,
            limit,
        } => transcript(state, &session_id, from, limit).await,
        Command::PermissionAnswer {
            session_id,
            request_id,
            option_id,
        } => {
            let op = |reply| Op::Answer {
                request_id: request_id.clone(),
                option_id: option_id.clone(),
                reply,
            };

            match ask_in_turn(state, &session_id, op).await? {
                Some(answered) => answered,
                None => Err(bad("no permission request with that id is waiting")),
            }
        }
        Command::SessionList { project_id } => stored::list(state, project_id).await,
        _ => Err(Failure::new(
            ErrorCode::NotAvailable,
            crate::server::NOT_YET,
        )),
    }
}

async fn start(
    state: &SharedState,
    wanted: seed::Wanted,
    prompt: Option<String>,
) -> Result<Reply, Failure> {
    let prompt = prompt.filter(|text| !text.trim().is_empty());
    let seed = seed::create(state, wanted, prompt.as_deref()).await?;
    let ops = state.sessions.adopt(state, seed, false)?;

    send(&ops, |reply| Op::Prompt {
        text: prompt.clone(),
        reply,
    })
    .await
    .unwrap_or_else(|| Err(Failure::internal(&"the session task ended while starting")))
}

/// A prompt or a steer: `op` makes the op for the text, for each attempt.
async fn prompt<O: FnOnce(Answer) -> Op>(
    state: &SharedState,
    id: &str,
    text: &str,
    op: impl Fn(&str) -> O,
) -> Result<Reply, Failure> {
    if text.trim().is_empty() {
        return Err(bad("the prompt is empty"));
    }

    for _ in 0..ATTEMPTS {
        let ops = state.sessions.revive(state, id).await?;

        if let Some(answered) = send(&ops, op(text)).await {
            return answered;
        }
    }

    Err(Failure::internal(&"the session task kept ending"))
}

/// A session without a task runs no turn: its stop is a no-op.
async fn stop(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    match ask_in_turn(state, id, |reply| Op::Stop { reply }).await? {
        Some(stopped) => stopped,
        None => Ok(Reply::Ok),
    }
}

/// Asks the session's task; a session the store shows in a turn gets its task first (right after
/// a restart, its re-attach may not have started yet). `None` when the session runs no task and
/// is in no turn. An unknown session is refused.
async fn ask_in_turn(
    state: &SharedState,
    id: &str,
    op: impl FnOnce(Answer) -> Op,
) -> Result<Option<Result<Reply, Failure>>, Failure> {
    let ops = match state.sessions.lookup(id) {
        Some(ops) => ops,
        None => {
            let (row, _) = stored::stored(state, id).await?;

            if !matches!(row.state.as_str(), "working" | "waiting_owner") {
                return Ok(None);
            }

            state.sessions.revive(state, id).await?
        }
    };

    Ok(send(&ops, op).await)
}

/// A close always goes through the session's task (loaded from the store when it has none):
/// only the task drops queued prompts for good and stops the holder.
async fn close(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    close_with(state, id, false).await
}

/// [`close`]; a delete closes a session it has marked, so it takes the task past the mark.
pub(super) async fn close_with(
    state: &SharedState,
    id: &str,
    deleting: bool,
) -> Result<Reply, Failure> {
    for _ in 0..ATTEMPTS {
        let ops = if deleting {
            state.sessions.task(state, id, true).await?
        } else {
            state.sessions.revive(state, id).await?
        };

        if let Some(closed) = send(&ops, |reply| Op::Close {
            reply,
            join: deleting,
        })
        .await
        {
            return closed;
        }
    }

    Err(Failure::internal(&"the session task kept ending"))
}

async fn transcript(
    state: &SharedState,
    id: &str,
    from: u32,
    limit: u32,
) -> Result<Reply, Failure> {
    let op = |reply| Op::Transcript { from, limit, reply };

    match ask_live(state, id, op).await {
        Some(page) => page,
        None => stored::stored_transcript(state, id, from, limit).await,
    }
}

/// Asks the session's task, when it runs; `None` when there is none.
async fn ask_live(
    state: &SharedState,
    id: &str,
    op: impl FnOnce(Answer) -> Op,
) -> Option<Result<Reply, Failure>> {
    send(&state.sessions.lookup(id)?, op).await
}

/// Sends an op and waits for its answer; `None` when the task ended before answering.
async fn send(ops: &Ops, op: impl FnOnce(Answer) -> Op) -> Option<Result<Reply, Failure>> {
    let (reply, answer) = oneshot::channel();

    ops.send(op(reply)).ok()?;

    answer.await.ok()
}
