// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! `dune hold`: bind, start the agent in its own process group, then accept clients until the
//! agent is gone and its exit delivered.

use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Child;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rustix::fs::Mode;

use super::state::{Holder, State, StdinQueue};
use super::watch::{self, Pipes};
use super::{HoldArgs, HoldConfig, HoldError, SOCKET_NAME, conn, socket, spawn_thread};
use crate::process::{self, AgentGroup};

/// Most connections handled at once: one real client plus probes. More are dropped.
const MAX_CONNECTIONS: usize = 64;
const ACCEPT_POLL: Duration = Duration::from_millis(20);

/// [`run_with`] using the environment overrides.
pub fn run(args: HoldArgs) -> Result<(), HoldError> {
    run_with(args, &HoldConfig::from_env())
}

/// Runs until the agent exits and the exit was delivered (or the grace passed).
pub fn run_with(args: HoldArgs, config: &HoldConfig) -> Result<(), HoldError> {
    rustix::process::umask(Mode::from_raw_mode(0o022));

    let sock = args.dir.join(SOCKET_NAME);
    // Bound before the agent starts: a failed bind must not leave an agent running with no
    // holder. Connections that arrive before the accept loop starts wait in the backlog.
    let (listener, id) = socket::bind(&sock)?;
    let holder = match start_agent(&args, config, listener, sock.clone(), id) {
        Ok(holder) => holder,
        Err(error) => {
            socket::remove_if_same(&sock, id);

            return Err(error);
        }
    };

    tracing::info!(session = %args.session, sock = %sock.display(), "holder listening");
    accept_loop(&holder, config);
    holder.close_and_remove();
    tracing::info!("holder done");

    Ok(())
}

fn start_agent(
    args: &HoldArgs,
    config: &HoldConfig,
    listener: UnixListener,
    sock: std::path::PathBuf,
    id: socket::SocketId,
) -> Result<Arc<Holder>, HoldError> {
    let mut child =
        process::spawn_in_group(&args.program, &args.args, &args.cwd, &[]).map_err(|source| {
            HoldError::Spawn {
                program: args.program.clone(),
                source,
            }
        })?;
    let group = AgentGroup::new(child.id());
    let (queue, rx, pending) = StdinQueue::new();
    let holder = Arc::new(Holder {
        state: Mutex::new(State::new(config.journal_cap)),
        group,
        stdin: queue,
        listener: Mutex::new(Some(listener)),
        sock,
        id,
        connections: Default::default(),
    });

    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        discard(&holder, &mut child);

        return Err(HoldError::Pipe("stdio"));
    };
    let pipes = Pipes {
        stdin,
        stdout,
        stderr,
        queue: rx,
        pending,
    };

    // The child moves into the watcher; a failed start must not leave the agent running.
    if let Err(error) = watch::start(&holder, child, pipes) {
        holder.group.kill();

        return Err(error);
    }

    Ok(holder)
}

/// Kills and reaps an agent that never got a holder.
fn discard(holder: &Holder, child: &mut Child) {
    holder.group.kill();
    let _ = child.wait();
    holder.group.mark_reaped();
}

fn accept_loop(holder: &Arc<Holder>, config: &HoldConfig) {
    let mut expired = false;

    loop {
        accept_one(holder);

        if finished(holder, config, &mut expired) {
            break;
        }
    }
}

fn accept_one(holder: &Arc<Holder>) {
    let accepted = holder
        .listener
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(UnixListener::accept);

    match accepted {
        Some(Ok((stream, _))) => serve_connection(holder, stream),
        Some(Err(error)) if error.kind() != io::ErrorKind::WouldBlock => {
            tracing::warn!(%error, "accept failed");
            std::thread::sleep(ACCEPT_POLL);
        }
        Some(Err(_)) | None => std::thread::sleep(ACCEPT_POLL),
    }
}

fn serve_connection(holder: &Arc<Holder>, stream: UnixStream) {
    if stream.set_nonblocking(false).is_err() {
        return;
    }

    if holder.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
        holder.connections.fetch_sub(1, Ordering::SeqCst);
        tracing::warn!("too many connections; dropping one");

        return;
    }

    let owner = holder.clone();
    let started = spawn_thread("dune-hold-conn", move || {
        if let Err(error) = conn::handle(stream, &owner) {
            tracing::debug!(%error, "client connection ended");
        }

        owner.connections.fetch_sub(1, Ordering::SeqCst);
    });

    if let Err(error) = started {
        holder.connections.fetch_sub(1, Ordering::SeqCst);
        tracing::warn!(%error, "dropping a connection");
    }
}

/// Whether the holder is done. With no client attached and nothing said for the idle TTL, the
/// agent is abandoned (the daemon went away for good): it is stopped instead of kept forever.
fn finished(holder: &Holder, config: &HoldConfig, expired: &mut bool) -> bool {
    let state = holder.lock();

    if let Some((_, at)) = &state.exit
        && (state.delivered || *expired || at.elapsed() > config.grace)
    {
        return true;
    }

    let idle = state.last_activity.elapsed();

    if !*expired && state.exit.is_none() && state.client.is_none() && idle > config.idle_ttl {
        tracing::info!(
            idle_secs = idle.as_secs(),
            "idle TTL reached with no client; stopping the agent"
        );
        *expired = true;
        drop(state);
        holder.group.kill();
    }

    false
}
