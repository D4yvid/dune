// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! `dune hold`: bind, start the agent in its own process group, then accept clients until the
//! agent is gone and its exit delivered.

use std::io::{self, Read};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::Child;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec};
use rustix::fs::Mode;

use super::state::{Holder, State, StdinQueue};
use super::watch::{self, Pipes};
use super::{HoldArgs, HoldConfig, HoldError, SOCKET_NAME, conn, socket, spawn_thread};
use crate::process::{self, AgentGroup};

/// Most connections handled at once: one real client plus probes. More are dropped.
const MAX_CONNECTIONS: usize = 64;
/// The longest the accept loop sleeps without re-checking its deadlines.
const MAX_SLEEP: Duration = Duration::from_secs(1);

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
    let (wake, wake_rx) = UnixStream::pair()?;

    wake.set_nonblocking(true)?;
    wake_rx.set_nonblocking(true)?;

    let accepting = listener.try_clone()?;
    let holder = match start_agent(&args, config, (listener, wake), &sock, id) {
        Ok(holder) => holder,
        Err(error) => {
            socket::remove_if_same(&sock, id);

            return Err(error);
        }
    };

    tracing::info!(session = %args.session, sock = %sock.display(), "holder listening");
    accept_loop(&holder, config, accepting, wake_rx);
    holder.close_and_remove();
    tracing::info!("holder done");

    Ok(())
}

fn start_agent(
    args: &HoldArgs,
    config: &HoldConfig,
    (listener, wake): (UnixListener, UnixStream),
    sock: &Path,
    id: socket::SocketId,
) -> Result<Arc<Holder>, HoldError> {
    let mut child =
        process::spawn_in_group(&args.program, &args.args, &args.cwd, &[]).map_err(|source| {
            HoldError::Spawn {
                program: args.program.clone(),
                source,
            }
        })?;
    let (queue, rx, pending) = StdinQueue::new();

    let holder = Arc::new(Holder {
        state: Mutex::new(State::new(config.journal_cap)),
        group: AgentGroup::new(child.id()),
        stdin: queue,
        listener: Mutex::new(Some(listener)),
        sock: sock.to_path_buf(),
        id,
        connections: Default::default(),
        client_uid: config.client_uid,
        wake,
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
    holder.group.reap(|| child.wait()).ok();
}

fn accept_loop(
    holder: &Arc<Holder>,
    config: &HoldConfig,
    listener: UnixListener,
    mut wake_rx: UnixStream,
) {
    let mut listener = Some(listener);
    let mut expired = false;

    loop {
        // Once the socket is closed (exit delivered, kill) nothing more is accepted.
        if holder.listener_closed() {
            listener = None;
        }

        let sleep = next_deadline(holder, config, expired);

        wait(listener.as_ref(), &wake_rx, sleep);
        drain_wake(&mut wake_rx);

        if let Some(open) = &listener {
            accept_ready(holder, open);
        }

        if finished(holder, config, &mut expired) {
            break;
        }
    }
}

/// How long until something needs checking: the idle TTL or the exit grace, at most a second.
fn next_deadline(holder: &Holder, config: &HoldConfig, expired: bool) -> Duration {
    let state = holder.lock();
    let left = match &state.exit {
        Some((_, at)) => config.grace.saturating_sub(at.elapsed()),
        None if state.client.is_none() && !expired => config
            .idle_ttl
            .saturating_sub(state.last_activity.elapsed()),
        None => MAX_SLEEP,
    };

    left.min(MAX_SLEEP)
}

/// Blocks until a connection or a wake-up arrives, or `timeout` passes.
fn wait(listener: Option<&UnixListener>, wake_rx: &UnixStream, timeout: Duration) {
    let mut fds = vec![PollFd::new(wake_rx, PollFlags::IN)];

    if let Some(listener) = listener {
        fds.push(PollFd::new(listener, PollFlags::IN));
    }

    let Ok(secs) = i64::try_from(timeout.as_secs()) else {
        return;
    };

    let limit = Timespec {
        tv_sec: secs,
        tv_nsec: i64::from(timeout.subsec_nanos()),
    };

    // An interrupted or failed poll just means the loop runs its checks early.
    let _ = rustix::event::poll(&mut fds, Some(&limit));
}

fn drain_wake(wake_rx: &mut UnixStream) {
    let mut buf = [0u8; 64];

    while wake_rx.read(&mut buf).is_ok_and(|read| read > 0) {}
}

fn accept_ready(holder: &Arc<Holder>, listener: &UnixListener) {
    loop {
        match listener.accept() {
            Ok((stream, _)) => serve_connection(holder, stream),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
            Err(error) => {
                tracing::warn!(%error, "accept failed");

                return;
            }
        }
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
