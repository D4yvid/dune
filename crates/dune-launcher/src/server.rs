//! The launcher socket: a peer-credential check, then one request per connection.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::protocol::{ErrorCode, Reply, Request, decode_request};
use crate::{Context, holder, projects};

/// How long a peer gets to send its request, and the longest request read.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_BYTES: usize = 64 << 10;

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
            Ok(line) => answer(&line, ctx).await,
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

async fn answer(line: &str, ctx: Arc<Context>) -> Reply {
    match decode_request(line.trim_end()) {
        Ok(request) => dispatch(request, ctx).await,
        Err(reply) => reply,
    }
}

/// Runs one decoded request.
pub async fn dispatch(request: Request, ctx: Arc<Context>) -> Reply {
    tracing::info!(op = op_name(&request), "launcher request");

    match request {
        Request::SpawnHolder(spawn) => {
            tokio::task::spawn_blocking(move || holder::spawn_holder(&ctx, &spawn))
                .await
                .unwrap_or_else(|error| Reply::failed(format!("the spawn task failed: {error}")))
        }
        Request::CreateProject { name } => projects::create(&ctx, &name).await,
        Request::CloneProject { name, url } => projects::clone(&ctx, &name, &url).await,
        Request::ImportProject { path } => import(ctx, &path).await,
        Request::KillHolder { session } => match crate::policy::check_session_id(&session) {
            Ok(()) => Reply::Killed {
                found: ctx.holders.kill_session(&session),
            },
            Err(error) => Reply::bad_request(error.0),
        },
    }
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
    }
}
