//! `engine.available`, `engine.install`, `engine.update` and `engine.remove` over the wire, with
//! a spawner double that stands in for the launcher (no Nix runs).
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::{Arc, Mutex};

use dune_daemon::agents::{EngineAction, SpawnError};
use dune_proto::model::engine::EngineState;
use dune_proto::model::session::EngineKind;
use dune_proto::{Command, ErrorCode, Event, Reply};
use support::Setup;
use support::engines_env::{
    CLAUDE_MANIFEST, CODEX_MANIFEST, ask, engine_events, info_of, install, manifest, start,
};
use support::projects_env::{connect, direct, failure};
use tokio::sync::Semaphore;

#[tokio::test]
async fn engine_available_lists_the_catalog_with_installed_state() {
    let mut fixture = start(|fake| fake).await;

    manifest(&fixture, CLAUDE_MANIFEST);

    let reply = fixture
        .env
        .client
        .request("a", Command::EngineAvailable)
        .await;
    let Reply::EngineAvailable { engines } = reply else {
        panic!("expected the engines");
    };
    let by = |kind| engines.iter().find(|info| info.engine == kind).unwrap();

    assert_eq!(engines.len(), 3);
    assert_eq!(by(EngineKind::ClaudeCode).state, EngineState::Installed);
    assert_eq!(
        by(EngineKind::ClaudeCode).version.as_deref(),
        Some("2.1.331")
    );
    assert_eq!(
        by(EngineKind::ClaudeCode).package.as_deref(),
        Some("claude-code")
    );
    assert_eq!(by(EngineKind::ClaudeCode).name, "Claude Code");
    assert_eq!(by(EngineKind::Codex).state, EngineState::Absent);
    assert_eq!(by(EngineKind::Antigravity).state, EngineState::Manual);
    assert_eq!(by(EngineKind::Antigravity).package, None);
}

#[tokio::test]
async fn a_missing_manifest_means_every_engine_is_absent() {
    let mut fixture = start(|fake| fake).await;
    let Reply::EngineAvailable { engines } = fixture
        .env
        .client
        .request("a", Command::EngineAvailable)
        .await
    else {
        panic!("expected the engines");
    };

    assert_eq!(
        engines.iter().map(|info| info.state).collect::<Vec<_>>(),
        [
            EngineState::Absent,
            EngineState::Absent,
            EngineState::Manual
        ]
    );
}

#[tokio::test]
async fn install_streams_progress_and_ends_installed() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let mut fixture = start(move |mut fake| {
        fake.lines = vec!["one".into(), "two".into(), "three".into()];
        fake.manifest_after = Some(CODEX_MANIFEST);
        fake.seen = log;

        fake
    })
    .await;
    let info = info_of(ask(&mut fixture.env, "i", install(EngineKind::Codex)).await);

    assert_eq!(info.state, EngineState::Installed);
    assert_eq!(info.version.as_deref(), Some("0.171.0"));
    assert_eq!(info.engine, EngineKind::Codex);
    assert_eq!(
        *seen.lock().unwrap(),
        [("codex".to_owned(), EngineAction::Install)]
    );

    let events = engine_events(&mut fixture.env, EngineState::Installed).await;
    let mut lines = 0_u32;
    let mut last_line = String::new();

    assert!(matches!(&events[0], Event::EngineUpdated(i) if i.state == EngineState::Installing));

    for event in &events {
        if let Event::EngineProgress { line, skipped, .. } = event {
            lines += 1 + skipped;
            last_line.clone_from(line);
        }
    }

    assert_eq!(lines, 3, "every line is an event or a skipped count");
    assert_eq!(last_line, "three");
}

#[tokio::test]
async fn fast_progress_is_coalesced_with_a_skipped_count() {
    let mut fixture = start(|mut fake| {
        fake.lines = (0..100).map(|n| format!("line {n}")).collect();

        fake
    })
    .await;

    ask(&mut fixture.env, "i", install(EngineKind::Codex)).await;

    let events = engine_events(&mut fixture.env, EngineState::Absent).await;
    let progress: Vec<(&String, u32)> = events
        .iter()
        .filter_map(|event| match event {
            Event::EngineProgress { line, skipped, .. } => Some((line, *skipped)),
            _ => None,
        })
        .collect();
    let total: u32 = progress.iter().map(|(_, skipped)| 1 + skipped).sum();

    assert!(
        progress.len() <= 5,
        "{} events for 100 lines",
        progress.len()
    );
    assert_eq!(total, 100);
    assert_eq!(progress.last().unwrap().0, "line 99");
}

#[tokio::test]
async fn a_second_install_is_a_conflict_and_publishes_nothing() {
    let gate = Arc::new(Semaphore::new(0));
    let held = Arc::clone(&gate);
    let mut fixture = start(move |mut fake| {
        fake.gate = Some(held);

        fake
    })
    .await;

    fixture
        .env
        .client
        .send_command("first", install(EngineKind::Codex))
        .await;

    // The first install announced itself: it holds the slot.
    let first = engine_events(&mut fixture.env, EngineState::Installing).await;

    assert_eq!(first.len(), 1);

    let before = fixture.env.server.hub.head_seq();
    let (code, message) = failure(&mut fixture.env.client, install(EngineKind::ClaudeCode)).await;

    assert_eq!(code, ErrorCode::Conflict);
    assert_eq!(message, "an engine install is running");
    assert_eq!(
        fixture.env.server.hub.head_seq(),
        before,
        "nothing was published"
    );

    gate.add_permits(1);

    let end = engine_events(&mut fixture.env, EngineState::Absent).await;

    assert!(matches!(end.last(), Some(Event::EngineUpdated(_))));
}

#[tokio::test]
async fn remove_publishes_removing_then_absent() {
    let mut fixture = start(|mut fake| {
        fake.manifest_after = Some(r#"{"version":3,"elements":{}}"#);

        fake
    })
    .await;

    manifest(&fixture, CODEX_MANIFEST);

    let remove = Command::EngineRemove {
        engine: EngineKind::Codex,
    };
    let info = info_of(ask(&mut fixture.env, "r", remove).await);

    assert_eq!(info.state, EngineState::Absent);

    let events = engine_events(&mut fixture.env, EngineState::Absent).await;

    assert!(matches!(&events[0], Event::EngineUpdated(i) if i.state == EngineState::Removing));
}

#[tokio::test]
async fn a_failed_install_ends_failed_with_its_message() {
    let mut fixture = start(|mut fake| {
        fake.outcome = Err(SpawnError::Internal("no network".into()));

        fake
    })
    .await;
    let info = info_of(ask(&mut fixture.env, "i", install(EngineKind::Codex)).await);

    assert_eq!(info.state, EngineState::Failed);
    assert!(info.message.unwrap().contains("no network"));

    let events = engine_events(&mut fixture.env, EngineState::Failed).await;

    assert!(
        matches!(events.last(), Some(Event::EngineUpdated(i)) if i.state == EngineState::Failed)
    );

    // The slot is free again.
    let again = ask(&mut fixture.env, "again", install(EngineKind::Codex)).await;

    assert_eq!(info_of(again).state, EngineState::Failed);
}

#[tokio::test]
async fn an_engine_outside_the_catalog_is_refused() {
    let mut fixture = start(|fake| fake).await;

    for engine in [EngineKind::AcpCommand, EngineKind::Antigravity] {
        let (code, _) = failure(&mut fixture.env.client, install(engine)).await;

        assert_eq!(code, ErrorCode::BadRequest);
    }
}

#[tokio::test]
async fn without_the_launcher_engines_are_manual() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());
    let setup = Setup {
        spawner: Some(Arc::new(spawner)),
        ..Setup::default()
    };
    let mut env = connect(setup, root, state).await;
    let Reply::EngineAvailable { engines } =
        env.client.request("a", Command::EngineAvailable).await
    else {
        panic!("expected the engines");
    };

    for info in &engines {
        assert!(
            matches!(info.state, EngineState::Manual | EngineState::Installed),
            "{info:?}"
        );
    }

    let (code, message) = failure(&mut env.client, install(EngineKind::Codex)).await;

    assert_eq!(code, ErrorCode::NotAvailable);
    assert_eq!(message, "engine install needs the launcher");
}

#[tokio::test]
async fn a_launcher_conflict_is_a_conflict_and_restores_the_engines_state() {
    let mut fixture = start(|mut fake| {
        fake.outcome = Err(SpawnError::Conflict("an engine install is running".into()));

        fake
    })
    .await;
    let answer = fixture
        .env
        .client
        .request_keeping("i", install(EngineKind::Codex))
        .await;

    assert!(
        matches!(&answer, Event::Error(error) if error.code == ErrorCode::Conflict),
        "{answer:?}"
    );

    let events = engine_events(&mut fixture.env, EngineState::Absent).await;

    assert!(
        events.iter().all(
            |event| !matches!(event, Event::EngineUpdated(i) if i.state == EngineState::Failed)
        ),
        "{events:?}"
    );
}
