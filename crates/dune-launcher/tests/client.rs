//! The client reads the launcher's reply even when the launcher answered (and closed) before
//! it read the request, as it does for a peer that fails the credential check.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use dune_launcher::client;
use dune_launcher::protocol::{ErrorCode, Reply, Request};
use tokio::io::AsyncWriteExt;
use tokio::net::{UnixListener, UnixStream};

#[tokio::test]
async fn a_reply_sent_before_the_request_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let refused = Reply::error(
        ErrorCode::Forbidden,
        "uid 0 may not use the launcher".to_owned(),
    );
    let line = format!("{}\n", refused.to_line());

    // The launcher side has replied and gone before the client gets to write.
    let early = UnixStream::connect(&socket).await.unwrap();
    let (mut server, _) = listener.accept().await.unwrap();

    server.write_all(line.as_bytes()).await.unwrap();
    server.shutdown().await.unwrap();
    drop(server);
    tokio::time::sleep(Duration::from_millis(50)).await;

    let request = Request::ImportProject {
        path: "/work/x".into(),
    };
    let reply = client::exchange(early, &request).await.unwrap();

    assert_eq!(reply.to_line(), refused.to_line());
}

#[tokio::test]
async fn a_close_without_a_reply_keeps_the_write_error() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    // The launcher side goes without a word before the client gets to write.
    let early = UnixStream::connect(&socket).await.unwrap();
    let (server, _) = listener.accept().await.unwrap();

    drop(server);
    tokio::time::sleep(Duration::from_millis(50)).await;

    let request = Request::ImportProject {
        path: "/work/x".into(),
    };
    let failed = tokio::time::timeout(Duration::from_secs(5), client::exchange(early, &request))
        .await
        .unwrap()
        .unwrap_err();

    assert_eq!(failed.kind(), std::io::ErrorKind::BrokenPipe, "{failed}");
}
