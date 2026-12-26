//! The launcher socket: a peer-credential check, then one request per connection.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

use crate::delete::{SESSIONS, delete_session};
use crate::engines::Progress;
use crate::engines::install::engine_op;
use crate::fsremove::remove_tree;
use crate::protocol::{EngineAction, ErrorCode, Reply, Request, SpawnHolder, decode_request};
use crate::worktrees::requests;
use crate::{Context, envs, holder, projects};

/// How long a peer gets to send its request, and the longest request read.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_BYTES: usize = 64 << 10;
/// The progress lines waiting for a slow reader; more are dropped.
const PROGRESS_QUEUE: usize = 64;

/// Serves connections until the task is dropped.
pub async fn serve(listener: UnixListener, ctx: Arc<Context>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let ctx = Arc::clone(&ctx);

                tokio::spawn(async move {
                    if let Err(error) = handle(stream, ctx).await {
                        tracing::debug!(%error, "launcher connection ended early");
                    }
                });
            }
            Err(error) => {
                tracing::warn!(%error, "cannot accept a launcher connection");
                // Out of descriptors or similar: do not spin.
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

async fn handle(mut stream: UnixStream, ctx: Arc<Context>) -> io::Result<()> {
    let reply = match check_peer(&stream, ctx.serve.uid) {
        Ok(()) => match read_request(&mut stream).await {
            Ok(line) => answer(&line, ctx, &mut stream).await,
            Err(reply) => reply,
        },
        Err(reply) => reply,
    };

    if let Reply::Error { error, message } = &reply {
        tracing::warn!(?error, %message, "launcher request refused");
    }

    stream
        .write_all(format!("{}\n", reply.to_line()).as_bytes())
        .await?;
    stream.shutdown().await
}

/// `SO_PEERCRED`: only the serve user may use the launcher.
fn check_peer(stream: &UnixStream, allowed: u32) -> Result<(), Reply> {
    match rustix::net::sockopt::socket_peercred(stream) {
        Ok(cred) if cred.uid.as_raw() == allowed => Ok(()),
        Ok(cred) => Err(Reply::error(
            ErrorCode::Forbidden,
            format!("uid {} may not use the launcher", cred.uid.as_raw()),
        )),
        Err(error) => Err(Reply::error(
            ErrorCode::Forbidden,
            format!("cannot read the peer credentials: {error}"),
        )),
    }
}

async fn read_request(stream: &mut UnixStream) -> Result<String, Reply> {
    let mut line = String::new();
    let cap = u64::try_from(REQUEST_BYTES + 1).unwrap_or(u64::MAX);
    let mut reader = BufReader::new(stream.take(cap));
    let read = tokio::time::timeout(REQUEST_TIMEOUT, reader.read_line(&mut line)).await;

    match read {
        Ok(Ok(_)) if line.len() > REQUEST_BYTES => {
            Err(Reply::bad_request("the request is too long"))
        }
        Ok(Ok(_)) => Ok(line),
        Ok(Err(error)) => Err(Reply::bad_request(format!(
            "cannot read the request: {error}"
        ))),
        Err(_) => Err(Reply::bad_request("no request within 5 s")),
    }
}

async fn answer(line: &str, ctx: Arc<Context>, stream: &mut UnixStream) -> Reply {
    match decode_request(line.trim_end()) {
        Ok(Request::Engine { engine, action }) => {
            tracing::info!(op = "engine", %engine, ?action, "launcher request");

            stream_engine(stream, ctx, engine, action).await
        }
        Ok(request) => dispatch(request, ctx).await,
        Err(reply) => reply,
    }
}

/// Runs an engine operation on its own task (a peer that leaves does not stop an install half
/// way) and writes each progress line as `{"progress":"<line>"}`; the reply is the caller's.
async fn stream_engine(
    stream: &mut UnixStream,
    ctx: Arc<Context>,
    engine: String,
    action: EngineAction,
) -> Reply {
    let (progress, mut lines) = mpsc::channel(PROGRESS_QUEUE);
    let task = tokio::spawn(async move { engine_op(&ctx, &engine, action, progress).await });
    let mut writing = true;

    while let Some(Progress { line, skipped }) = lines.recv().await {
        let mut sent = json!({ "progress": line });

        if skipped > 0 {
            sent["skipped"] = json!(skipped);
        }

        let sent = sent.to_string();

        if writing
            && stream
                .write_all(format!("{sent}\n").as_bytes())
                .await
                .is_err()
        {
            writing = false;
        }
    }

    task.await
        .unwrap_or_else(|error| Reply::failed(format!("the engine task failed: {error}")))
}

/// Runs one decoded request.
pub async fn dispatch(request: Request, ctx: Arc<Context>) -> Reply {
    log_request(&request);

    match request {
        Request::SpawnHolder(spawn) => spawn_holder(ctx, spawn).await,
        Request::CreateProject { name } => projects::create(&ctx, &name).await,
        Request::CloneProject { name, url } => projects::clone(&ctx, &name, &url).await,
        Request::ImportProject { path } => import(ctx, &path).await,
        Request::KillHolder { session, remove } => kill(ctx, session, remove).await,
        Request::CreateWorktree {
            project,
            session,
            base,
        } => requests::create_worktree(&ctx, &project, &session, &base).await,
        Request::MergeWorktree {
            project,
            session,
            base,
            into,
        } => requests::merge_worktree(&ctx, &project, &session, &base, into.as_deref()).await,
        Request::DeleteSession {
            session,
            project,
            worktree_base,
        } => delete_session(&ctx, &session, project.as_deref(), worktree_base.as_deref()).await,
        Request::Engine { engine, action } => unstreamed_engine(&ctx, &engine, action).await,
        Request::RemoveEnv { project } => envs::remove_env(&ctx, &project).await,
        Request::BuildEnv { project, session } => {
            envs::build_env(&ctx, &project, session.as_deref()).await
        }
    }
}

fn log_request(request: &Request) {
    tracing::info!(op = op_name(request), "launcher request");
}

async fn spawn_holder(ctx: Arc<Context>, spawn: SpawnHolder) -> Reply {
    tokio::task::spawn_blocking(move || holder::spawn_holder(&ctx, &spawn))
        .await
        .unwrap_or_else(|error| Reply::failed(format!("the spawn task failed: {error}")))
}

/// An engine operation with no peer to stream to: the progress lines go nowhere.
async fn unstreamed_engine(ctx: &Context, engine: &str, action: EngineAction) -> Reply {
    let (progress, _) = mpsc::channel(1);

    engine_op(ctx, engine, action, progress).await
}

/// Stops the holder of `session`; with `remove`, its session dir goes too (unless a spawn for it
/// is in flight, which keeps it). Its scratch dir stays: a closed session can be reopened.
async fn kill(ctx: Arc<Context>, session: String, remove: bool) -> Reply {
    if let Err(error) = crate::policy::check_session_id(&session) {
        return Reply::bad_request(error.0);
    }

    let found = ctx.holders.kill_session(&session);

    if remove {
        let removed = tokio::task::spawn_blocking(move || remove_dirs(&ctx, &session)).await;

        if let Ok(Err(error)) | Err(error) = removed.map_err(io::Error::other) {
            tracing::warn!(%error, "cannot remove a closed session's folders");
        }
    }

    Reply::Killed { found }
}

/// Removes a closed session's dir (`hold.log` included).
fn remove_dirs(ctx: &Context, session: &str) -> io::Result<()> {
    let Ok(_claim) = ctx.pending.claim(session) else {
        return Err(io::Error::other(
            "a holder is being started for the session",
        ));
    };

    remove_tree(&ctx.agent_home, &SESSIONS, session)
}

async fn import(ctx: Arc<Context>, path: &Path) -> Reply {
    let path = path.to_path_buf();

    tokio::task::spawn_blocking(move || projects::import(&ctx, &path))
        .await
        .unwrap_or_else(|error| Reply::failed(format!("the import task failed: {error}")))
}

fn op_name(request: &Request) -> &'static str {
    match request {
        Request::SpawnHolder(_) => "spawn_holder",
        Request::CreateProject { .. } => "create_project",
        Request::CloneProject { .. } => "clone_project",
        Request::ImportProject { .. } => "import_project",
        Request::KillHolder { .. } => "kill_holder",
        Request::CreateWorktree { .. } => "create_worktree",
        Request::MergeWorktree { .. } => "merge_worktree",
        Request::DeleteSession { .. } => "delete_session",
        Request::Engine { .. } => "engine",
        Request::BuildEnv { .. } => "build_env",
        Request::RemoveEnv { .. } => "remove_env",
    }
}
