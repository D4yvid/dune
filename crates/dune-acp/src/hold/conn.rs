// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! One client connection: the attach handshake, the replay, then lines for the agent.

use std::io::{self, BufReader};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::lines::{Item, Overflow, read_capped};
use super::protocol::{
    Greeting, exit_frame, hello_frame, is_kill, line_frame, parse_greeting, unsupported_frame,
};
use super::state::{ClientConn, Holder, send_line};
use super::{CLIENT_WRITE_TIMEOUT, HOLD_PROTOCOL, LINE_CAP_BYTES};

/// How long a new connection gets to send its first line, and the longest that line may be.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_LINE_BYTES: usize = 64 << 10;

pub fn handle(conn: UnixStream, holder: &Holder) -> io::Result<()> {
    if !peer_allowed(&conn, holder.client_uid) {
        return Ok(());
    }

    let mut reader = BufReader::new(conn.try_clone()?);
    let Some(from) = handshake(&conn, &mut reader)? else {
        return Ok(());
    };

    let Some(generation) = attach(holder, &conn, from)? else {
        return Ok(());
    };

    let result = command_loop(holder, &mut reader);

    detach(holder, generation);

    result
}

/// Whether the peer's uid (`SO_PEERCRED`) is the allowed one, if any is set. Anything that cannot
/// be read is refused.
fn peer_allowed(conn: &UnixStream, allowed: Option<u32>) -> bool {
    let Some(allowed) = allowed else {
        return true;
    };

    match rustix::net::sockopt::socket_peercred(conn) {
        Ok(cred) => admit(cred.uid.as_raw(), allowed),
        Err(error) => {
            tracing::warn!(%error, "cannot read the peer credentials; refusing it");

            false
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PeerVerdict {
    Allow,
    /// Root: the launcher's readiness probe, refused without a warning in the log.
    RefuseQuietly,
    Refuse,
}

/// Logs a refusal (quietly for root) and answers whether `uid` may attach.
fn admit(uid: u32, allowed: u32) -> bool {
    match peer_verdict(uid, allowed) {
        PeerVerdict::Allow => true,
        PeerVerdict::RefuseQuietly => {
            tracing::debug!(uid, "refusing a peer with another uid");

            false
        }
        PeerVerdict::Refuse => {
            tracing::warn!(uid, "refusing a peer with another uid");

            false
        }
    }
}

fn peer_verdict(uid: u32, allowed: u32) -> PeerVerdict {
    if uid == allowed {
        PeerVerdict::Allow
    } else if uid == 0 {
        PeerVerdict::RefuseQuietly
    } else {
        PeerVerdict::Refuse
    }
}

/// The `from` of a valid attach. A first line that is not one is a liveness probe or noise; a
/// newer protocol is told so and closed.
fn handshake(conn: &UnixStream, reader: &mut BufReader<UnixStream>) -> io::Result<Option<u64>> {
    conn.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;

    let first = read_capped(reader, HANDSHAKE_LINE_BYTES, Overflow::Stop)?;

    conn.set_read_timeout(None)?;

    let Some(Item::Line(first)) = first else {
        return Ok(None);
    };

    let Some(Greeting::Attach { v, from }) = parse_greeting(&first) else {
        return Ok(None);
    };

    if v > u64::from(HOLD_PROTOCOL) {
        let mut out = conn.try_clone()?;

        out.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT))?;
        send_line(&mut out, &unsupported_frame(v));

        return Ok(None);
    }

    Ok(Some(from))
}

/// Takes the client slot (closing the previous client) and writes hello, the replay and, if the
/// agent is gone, the exit. `None` when the client could not take them.
fn attach(holder: &Holder, conn: &UnixStream, from: u64) -> io::Result<Option<u64>> {
    let live = conn.try_clone()?;

    live.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT))?;

    let writer = Arc::new(Mutex::new(live));
    // Taken first, while nobody else has it: live frames queue behind the replay, in order.
    let mut out = writer.lock().unwrap_or_else(PoisonError::into_inner);
    let (generation, hello, replay, exit, old) = {
        let mut state = holder.lock();

        let old = state.client.take();

        state.generation += 1;
        state.last_activity = Instant::now();

        let generation = state.generation;
        let hello = hello_frame(state.journal.oldest(), state.journal.last());
        let replay = state.journal.since(from);
        let exit = state.exit.as_ref().map(|(tail, _)| tail.clone());

        tracing::info!(from, last = state.journal.last(), "client attached");

        if exit.is_some() {
            // Before the notice: nobody can attach again to collect an exit already delivered.
            holder.close_and_remove();
        }

        state.client = Some(ClientConn {
            generation,
            writer: writer.clone(),
            ctl: conn.try_clone()?,
        });

        (generation, hello, replay, exit, old)
    };

    if let Some(old) = old {
        let _ = old.ctl.shutdown(std::net::Shutdown::Both);
    }

    let sent = send_line(&mut out, &hello)
        && replay
            .iter()
            .all(|(seq, line)| send_line(&mut out, &line_frame(*seq, line)))
        && exit
            .as_ref()
            .is_none_or(|tail| send_line(&mut out, &exit_frame(tail)));

    drop(out);

    if exit.is_some() {
        // Even if the write failed, lingering for the grace is pointless: the socket is unlinked.
        holder.lock().delivered = true;
        holder.wake();
    }

    if !sent {
        holder.drop_client(generation);

        return Ok(None);
    }

    Ok(Some(generation))
}

/// Forwards client lines to the agent until the client goes, floods or sends `kill`.
fn command_loop(holder: &Holder, reader: &mut BufReader<UnixStream>) -> io::Result<()> {
    loop {
        match read_capped(reader, LINE_CAP_BYTES, Overflow::Stop)? {
            None => return Ok(()),
            Some(Item::Oversized { bytes, .. }) => {
                tracing::warn!(bytes, "client line over the cap; closing the connection");

                return Ok(());
            }
            Some(Item::Line(line)) if is_kill(&line) => kill(holder),
            Some(Item::Line(line)) => {
                holder.lock().last_activity = Instant::now();

                if !holder.stdin.send(line) {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
            }
        }
    }
}

fn kill(holder: &Holder) {
    tracing::info!("kill requested");
    // Unlinked right away so a quick reconnect never attaches to this dying holder; the id check
    // keeps our exit from unlinking a newer socket.
    holder.close_and_remove();
    // The client asked for it, so it already knows: without this the holder would linger.
    holder.lock().delivered = true;
    holder.group.kill();
    holder.wake();
}

fn detach(holder: &Holder, generation: u64) {
    let mut state = holder.lock();

    if state
        .client
        .as_ref()
        .is_some_and(|client| client.generation == generation)
    {
        state.client = None;
        state.last_activity = Instant::now();
        tracing::info!("client detached; the agent keeps running");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_probing_the_socket_is_refused_quietly() {
        assert_eq!(peer_verdict(900, 900), PeerVerdict::Allow);
        assert_eq!(peer_verdict(0, 900), PeerVerdict::RefuseQuietly);
        assert_eq!(peer_verdict(1000, 900), PeerVerdict::Refuse);
    }
}
