//! The holder intruder: a second client that takes the holder's only client slot, so the
//! daemon's connection drops and the daemon re-attaches.
#![allow(dead_code)]

use std::path::Path;

/// Attaches a second client to the holder at `socket`, which takes the holder's only client
/// slot: the daemon's connection drops, and the daemon re-attaches (both attaches show in the
/// holder's log). The daemon may take the slot back before the intruder reads its hello, so the
/// intruder's own attach may end at hello time; failing to reach the holder at all fails the
/// test.
pub async fn intrude(socket: &Path) -> Option<impl Send> {
    let log = socket.with_file_name("hold.log");
    let before = attaches(&log);
    let intruder = match dune_acp::client::AcpClient::attach(socket, 0).await {
        Ok(attached) => Some(attached),
        Err(error) if lost_the_race(&error) => None,
        Err(error) => panic!("the intruder could not reach the holder: {error}"),
    };
    let reattached = super::sessions_env::eventually(|| attaches(&log) >= before + 2).await;

    assert!(
        reattached,
        "the daemon did not re-attach after the intruder"
    );

    intruder
}

/// Whether an attach failed at hello time, its connection closed by the daemon's re-attach.
fn lost_the_race(error: &dune_acp::client::AcpError) -> bool {
    use std::io::ErrorKind::{ConnectionReset, UnexpectedEof};

    match error {
        dune_acp::client::AcpError::Socket(io) => {
            matches!(io.kind(), UnexpectedEof | ConnectionReset)
        }
        dune_acp::client::AcpError::Protocol(_) => true,
        _ => false,
    }
}

/// How many clients attached to the holder whose log is `log`.
fn attaches(log: &Path) -> usize {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .matches("client attached")
        .count()
}
