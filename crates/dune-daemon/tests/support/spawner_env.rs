//! Helpers for the spawner tests: a launcher stand-in and a holder request.
#![allow(dead_code, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use dune_daemon::agents::HolderRequest;
use dune_launcher::protocol::EngineKind;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

/// A launcher stand-in that answers its first connection with `reply`, then sends the request it
/// read on the channel.
pub fn fake_launcher(
    socket: &Path,
    reply: &'static str,
) -> tokio::sync::oneshot::Receiver<serde_json::Value> {
    let listener = UnixListener::bind(socket).unwrap();
    let (sent, received) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut line = String::new();

        stream.read_line(&mut line).await.unwrap();
        stream
            .get_mut()
            .write_all(format!("{reply}\n").as_bytes())
            .await
            .unwrap();

        let _ = sent.send(serde_json::from_str(&line).unwrap());
    });

    received
}

pub fn request(session: &str) -> HolderRequest {
    HolderRequest {
        session: session.to_owned(),
        engine_argv: vec!["/bin/sh".into(), "-c".into(), "sleep 20".into()],
        engine_kind: EngineKind::Acp,
        project: None,
        account: None,
        env: BTreeMap::from([("DUNE_HOLD_IDLE_TTL".to_owned(), "1".to_owned())]),
        worktree: false,
    }
}
