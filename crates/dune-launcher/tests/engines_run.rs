//! Engine installs through Nix, end to end: the launcher runs a fake `nix` script (no test
//! reaches the network) and streams its lines.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use dune_launcher::client::send_streaming;
use dune_launcher::engines::DEFAULT_NIXPKGS;
use dune_launcher::protocol::{EngineAction, ErrorCode, Reply};
use dune_launcher::server::dispatch;
use support::nix::{calls, engine, profile_of, serve_in, with_nix};
use tokio::io::AsyncWriteExt;
use tokio::net::UnixListener;

#[tokio::test]
async fn an_engine_without_an_attr_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));
    let reply = dispatch(engine("antigravity", EngineAction::Install), ctx).await;

    assert!(matches!(
        reply,
        Reply::Error {
            error: ErrorCode::BadRequest,
            ..
        }
    ));
    assert!(calls(&dir).is_empty(), "nothing ran");
}

#[tokio::test]
async fn an_engine_outside_the_catalog_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));
    let reply = dispatch(engine("vim", EngineAction::Install), ctx).await;

    assert!(matches!(
        reply,
        Reply::Error {
            error: ErrorCode::BadRequest,
            ..
        }
    ));
    assert!(calls(&dir).is_empty());
}

#[tokio::test]
async fn install_makes_the_profile_folder_and_runs_nix_once() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));
    let reply = dispatch(engine("codex", EngineAction::Install), ctx).await;

    assert_eq!(reply, Reply::Done);
    assert!(dir.path().join("profiles/per-user/me").is_dir());
    assert_eq!(
        calls(&dir),
        [format!(
            "profile add --impure --profile {} {DEFAULT_NIXPKGS}#codex",
            profile_of(&dir)
        )]
    );
}

#[tokio::test]
async fn a_second_engine_op_while_one_runs_is_a_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));
    let running = ctx.engine_slot.try_claim().unwrap();
    let reply = dispatch(engine("codex", EngineAction::Install), Arc::clone(&ctx)).await;

    assert_eq!(
        reply,
        Reply::error(ErrorCode::Conflict, "an engine install is running")
    );
    assert!(calls(&dir).is_empty());

    drop(running);

    assert_eq!(
        dispatch(engine("codex", EngineAction::Install), ctx).await,
        Reply::Done
    );
}

#[tokio::test]
async fn the_slot_frees_when_the_op_ends_or_fails() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "echo boom >&2; exit 3"));
    let reply = dispatch(engine("codex", EngineAction::Install), Arc::clone(&ctx)).await;

    let Reply::Error { error, message } = reply else {
        panic!("expected a failure");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("boom"), "{message}");
    assert!(
        ctx.engine_slot.try_claim().is_some(),
        "freed after a failure"
    );
}

#[tokio::test]
async fn progress_lines_come_before_the_reply() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "echo one >&2; echo two >&2; echo three >&2");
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

    assert_eq!(lines, ["one", "two", "three"]);
    assert_eq!(reply, Reply::Done);
}

#[tokio::test]
async fn a_long_progress_line_is_cut_to_500_characters() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "head -c 3000 /dev/zero | tr '\\0' x >&2; echo >&2");
    let socket = serve_in(&dir, ctx);
    let mut lines = Vec::new();

    send_streaming(
        &socket,
        &engine("codex", EngineAction::Install),
        |line, _| {
            lines.push(line);
        },
    )
    .await
    .unwrap();

    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].chars().count(), 500);
}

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
    // A slow reader makes the launcher drop lines (counted in `skipped`); a fast one drops few.
    assert!(count > 400 && count <= 2000, "{count} lines");
    assert!(count + usize::try_from(skipped).unwrap() <= 2000);
}

#[tokio::test]
async fn a_nix_command_past_its_limit_is_killed_and_the_slot_frees() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = with_nix(&dir, "sleep 30");
    let (progress, _) = tokio::sync::mpsc::channel(1);
    let reply = dune_launcher::engines::install::engine_op_limited(
        &ctx,
        "codex",
        EngineAction::Install,
        &progress,
        std::time::Duration::from_millis(300),
    )
    .await;
    let Reply::Error { error, message } = reply else {
        panic!("expected a failure");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.contains("timed out"), "{message}");
    assert!(ctx.engine_slot.try_claim().is_some());
}

#[tokio::test]
async fn a_long_failure_message_still_fits_a_reply_and_keeps_nixs_text() {
    let dir = tempfile::tempdir().unwrap();
    let body = "for n in 1 2 3 4 5 6 7 8; do head -c 499 /dev/zero | tr '\\0' x >&2; echo $n >&2; done; \
                echo 'error: the real cause' >&2; exit 1";
    let ctx = with_nix(&dir, body);
    let socket = serve_in(&dir, ctx);
    let reply = send_streaming(&socket, &engine("codex", EngineAction::Install), |_, _| {})
        .await
        .unwrap();
    let Reply::Error { error, message } = reply else {
        panic!("expected a failure");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(message.len() <= 2048, "{} bytes", message.len());
    assert!(message.contains("the real cause"), "{message}");
}

#[tokio::test]
async fn the_per_user_folder_is_root_0755_and_the_agents_is_the_agents() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));
    let reply = dispatch(engine("codex", EngineAction::Install), ctx).await;
    let per_user = std::fs::metadata(dir.path().join("profiles/per-user")).unwrap();
    let agent = std::fs::metadata(dir.path().join("profiles/per-user/me")).unwrap();
    let euid = rustix::process::geteuid().as_raw();

    assert_eq!(reply, Reply::Done);
    assert_eq!(per_user.permissions().mode() & 0o7777, 0o755);
    assert_eq!(per_user.uid(), euid);
    assert_eq!(agent.permissions().mode() & 0o7777, 0o755);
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
