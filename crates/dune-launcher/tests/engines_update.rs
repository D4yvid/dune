//! Engine updates: remove then add, a rollback to the generation before the remove only when
//! the remove made one, and an update of an absent engine as an install. Nix is a fake script.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use dune_launcher::protocol::{EngineAction, ErrorCode, Reply};
use dune_launcher::server::dispatch;
use support::nix::{calls, engine, installed_engine, profile_of, relink, with_nix};

fn verbs(dir: &tempfile::TempDir) -> Vec<String> {
    calls(dir)
        .iter()
        .map(|call| call.split(' ').nth(1).unwrap().to_owned())
        .collect()
}

/// A fake nix whose remove moves the profile to generation 6 and whose add fails.
fn failing_add(dir: &tempfile::TempDir, also: &str) -> Arc<dune_launcher::Context> {
    let body = format!(
        "case \"$2\" in remove) {};; add) echo 'no network' >&2; exit 1;; {also} esac",
        relink(dir, 6)
    );

    installed_engine(dir, "codex");

    Arc::new(with_nix(dir, &body))
}

#[tokio::test]
async fn a_failed_update_rolls_back_to_the_generation_before_the_remove() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = failing_add(&dir, "");
    let reply = dispatch(engine("codex", EngineAction::Update), ctx).await;

    assert_eq!(verbs(&dir), ["remove", "add", "rollback"]);
    assert_eq!(
        calls(&dir)[2],
        format!("profile rollback --profile {} --to 5", profile_of(&dir))
    );

    let Reply::Error { error, message } = reply else {
        panic!("expected a failure");
    };

    assert_eq!(error, ErrorCode::Failed);
    assert!(
        message.starts_with("update failed; the previous version is back: "),
        "{message}"
    );
    assert!(message.contains("no network"), "{message}");
}

#[tokio::test]
async fn a_remove_that_made_no_generation_leads_to_no_rollback() {
    let dir = tempfile::tempdir().unwrap();

    installed_engine(&dir, "codex");

    let ctx = Arc::new(with_nix(
        &dir,
        "case \"$2\" in add) echo 'no network' >&2; exit 1;; esac",
    ));
    let Reply::Error { message, .. } = dispatch(engine("codex", EngineAction::Update), ctx).await
    else {
        panic!("expected a failure");
    };

    assert_eq!(verbs(&dir), ["remove", "add"]);
    assert!(message.contains("no network"), "{message}");
    assert!(!message.contains("previous version"), "{message}");
}

#[tokio::test]
async fn updating_an_engine_that_is_absent_only_adds_it() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "exit 0"));

    assert_eq!(
        dispatch(engine("codex", EngineAction::Update), ctx).await,
        Reply::Done
    );
    assert_eq!(verbs(&dir), ["add"]);
}

#[tokio::test]
async fn a_failed_add_of_an_absent_engine_is_not_rolled_back() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(with_nix(&dir, "case \"$2\" in add) exit 1;; esac"));
    let reply = dispatch(engine("codex", EngineAction::Update), ctx).await;

    assert!(matches!(reply, Reply::Error { .. }));
    assert_eq!(verbs(&dir), ["add"]);
}

#[tokio::test]
async fn a_failed_rollback_is_said_in_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = failing_add(&dir, "rollback) echo 'no generation' >&2; exit 2;;");
    let Reply::Error { message, .. } = dispatch(engine("codex", EngineAction::Update), ctx).await
    else {
        panic!("expected a failure");
    };

    assert!(message.contains("rollback failed"), "{message}");
    assert!(message.contains("no generation"), "{message}");
    assert!(message.contains("no network"), "{message}");
    assert_eq!(verbs(&dir).len(), 3);
}

#[tokio::test]
async fn a_failed_remove_in_an_update_says_remove_and_does_not_roll_back() {
    let dir = tempfile::tempdir().unwrap();

    installed_engine(&dir, "codex");

    let ctx = Arc::new(with_nix(&dir, "case \"$2\" in remove) exit 1;; esac"));
    let Reply::Error { message, .. } = dispatch(engine("codex", EngineAction::Update), ctx).await
    else {
        panic!("expected a failure");
    };

    assert!(
        message.starts_with("nix profile remove failed"),
        "{message}"
    );
    assert_eq!(verbs(&dir), ["remove"]);
}
