//! The progress stream between the launcher and its client: line caps, counts of dropped lines,
//! and what is cut from a line. Nix is a fake script.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::client::send_streaming;
use dune_launcher::protocol::{EngineAction, Reply};
use support::nix::{engine, serve_in, with_nix};
use tokio::io::AsyncWriteExt;
use tokio::net::UnixListener;

#[tokio::test]
async fn send_streaming_refuses_a_progress_line_over_4_kib() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("fake.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let line = format!("{{\"progress\":\"{}\"}}\n", "x".repeat(5000));

        let _ = stream.write_all(line.as_bytes()).await;
        // Keep the stream open: the client must give up on its own.
        std::future::pending::<()>().await;
    });

    let error = send_streaming(&socket, &engine("codex", EngineAction::Install), |_, _| {})
        .await
        .unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}

#[tokio::test]
async fn many_short_lines_are_not_capped_as_a_stream() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(
        &dir,
        "i=0; while [ $i -lt 2000 ]; do echo line $i >&2; i=$((i+1)); done",
    );
    let socket = serve_in(&dir, ctx);
    let mut count = 0_usize;
    let mut skipped = 0_u32;
    let reply = send_streaming(
        &socket,
        &engine("codex", EngineAction::Install),
        |_, dropped| {
            count += 1;
            skipped += dropped;
        },
    )
    .await
    .unwrap();

    assert_eq!(reply, Reply::Done);
    // A slow reader makes the launcher drop lines; every one is counted, the last ones included.
    assert_eq!(count + usize::try_from(skipped).unwrap(), 2000);
}

#[tokio::test]
async fn control_characters_are_dropped_from_progress_and_messages() {
    let dir = tempfile::tempdir().unwrap();
    let body = "printf '\\033[1mbold\\033[0m\\ttab\\n' >&2; \
                for n in 1 2 3 4 5 6 7 8; do i=0; while [ $i -lt 60 ]; do printf '\\033[31m' >&2; i=$((i+1)); done; echo \" line $n\" >&2; done; exit 1";
    let ctx = with_nix(&dir, body);
    let socket = serve_in(&dir, ctx);
    let mut lines = Vec::new();
    let reply = send_streaming(
        &socket,
        &engine("codex", EngineAction::Install),
        |line, _| {
            lines.push(line);
        },
    )
    .await
    .unwrap();
    let Reply::Error { message, .. } = reply else {
        panic!("expected a failure");
    };

    assert_eq!(lines[0], "[1mbold[0m\ttab");
    assert!(
        lines
            .iter()
            .all(|line| !line.chars().any(|c| c.is_control() && c != '\t'))
    );
    assert!(!message.contains('\u{1b}'), "{message:?}");
    assert!(message.contains("[31m"), "{message:?}");
}

#[tokio::test]
async fn send_streaming_passes_the_skipped_count_through() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("fake.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let lines = "{\"progress\":\"a\"}\n{\"progress\":\"b\",\"skipped\":7}\n{\"ok\":true,\"done\":true}\n";

        stream.write_all(lines.as_bytes()).await.unwrap();
    });

    let mut seen = Vec::new();
    let reply = send_streaming(
        &socket,
        &engine("codex", EngineAction::Install),
        |line, skipped| {
            seen.push((line, skipped));
        },
    )
    .await
    .unwrap();

    assert_eq!(reply, Reply::Done);
    assert_eq!(seen, [("a".to_owned(), 0), ("b".to_owned(), 7)]);
}
