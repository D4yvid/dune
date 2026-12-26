//! Reading the agent's profile as root: the manifest (bounded, regular files only) and the
//! generation its link points at; and the progress sink that counts dropped lines.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use dune_launcher::engines::profile::{generation, read_manifest};
use dune_launcher::engines::{Progress, ProgressSink};
use dune_launcher::protocol::Reply;
use tokio::sync::mpsc;

const CODEX: &str = r#"{"version":3,"elements":{"codex":{"storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-1.0"]}}}"#;

fn names(profile: &Path) -> Vec<String> {
    read_manifest(profile)
        .into_iter()
        .map(|item| item.element)
        .collect()
}

#[test]
fn a_regular_manifest_is_read() {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join("manifest.json"), CODEX).unwrap();

    assert_eq!(names(dir.path()), ["codex"]);
    assert!(names(&dir.path().join("missing")).is_empty());
}

#[test]
fn a_fifo_manifest_is_not_opened_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(dir.path().join("manifest.json"))
        .status()
        .unwrap();

    assert!(made.success());
    assert!(names(dir.path()).is_empty());
}

#[test]
fn a_symlinked_manifest_is_refused() {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join("real.json"), CODEX).unwrap();
    std::os::unix::fs::symlink("real.json", dir.path().join("manifest.json")).unwrap();

    assert!(names(dir.path()).is_empty());
}

#[test]
fn a_manifest_is_read_up_to_one_mib() {
    let dir = tempfile::tempdir().unwrap();
    let padded = format!("{CODEX}{}", " ".repeat(2 << 20));

    // The JSON ends before the cap, but the file is longer: only the first MiB is read, and
    // trailing blanks past it do not matter.
    std::fs::write(dir.path().join("manifest.json"), padded).unwrap();

    assert_eq!(names(dir.path()), ["codex"]);

    let huge = format!("{{\"elements\":{{\"{}\":{{}}}}}}", "x".repeat(2 << 20));

    std::fs::write(dir.path().join("manifest.json"), huge).unwrap();

    assert!(names(dir.path()).is_empty(), "cut off: not valid JSON");
}

#[test]
fn the_generation_is_the_number_in_the_profile_link() {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");

    assert_eq!(generation(&profile), None);

    std::os::unix::fs::symlink("profile-12-link", &profile).unwrap();

    assert_eq!(generation(&profile), Some(12));

    std::fs::remove_file(&profile).unwrap();
    std::os::unix::fs::symlink("elsewhere", &profile).unwrap();

    assert_eq!(generation(&profile), None);
}

#[tokio::test]
async fn dropped_lines_are_counted_into_the_next_one() {
    let (tx, mut rx) = mpsc::channel::<Progress>(1);
    let mut sink = ProgressSink::new(tx);

    sink.send("a".into(), 0);
    sink.send("b".into(), 0);
    sink.send("c".into(), 3);

    let first = rx.recv().await.unwrap();

    assert_eq!((first.line.as_str(), first.skipped), ("a", 0));

    sink.send("d".into(), 0);

    let last = rx.recv().await.unwrap();

    // Seven lines in all: a and d arrive, b is dropped (1), and c is dropped with the 3 it
    // carried (4): 2 + 5.
    assert_eq!((last.line.as_str(), last.skipped), ("d", 5));
}

#[tokio::test]
async fn finish_sends_the_last_dropped_line_with_the_count_of_the_others() {
    let (tx, mut rx) = mpsc::channel::<Progress>(1);
    let mut sink = ProgressSink::new(tx);

    sink.send("a".into(), 0);
    sink.send("b".into(), 0);
    sink.send("c".into(), 0);

    assert_eq!(rx.recv().await.unwrap().line, "a");

    sink.finish().await;

    // b and c were dropped; c is sent now and carries the count of b.
    let last = rx.recv().await.unwrap();

    assert_eq!((last.line.as_str(), last.skipped), ("c", 1));

    // Nothing dropped, nothing to send.
    sink.finish().await;
    drop(sink);

    assert!(rx.recv().await.is_none());
}

#[tokio::test]
async fn finish_gives_up_on_a_queue_that_stays_full() {
    let (tx, _rx) = mpsc::channel::<Progress>(1);
    let mut sink = ProgressSink::new(tx);

    sink.send("a".into(), 0);
    sink.send("b".into(), 0);
    tokio::time::pause();
    sink.finish().await;
}

#[test]
fn a_message_of_quotes_still_fits_a_reply_line_once_escaped() {
    use dune_launcher::engines::cap_message;
    use dune_launcher::protocol::ErrorCode;

    for text in ["\"".repeat(2048), "\\".repeat(2048), "é".repeat(2048)] {
        let reply = Reply::error(ErrorCode::Failed, cap_message(&text));
        let line = reply.to_line();

        assert!(line.len() < 4096, "{} bytes", line.len());
        assert_eq!(Reply::decode(&line), Ok(reply));
    }

    assert_eq!(cap_message("short"), "short");
}
