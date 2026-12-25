//! Engine profiles: added and listed over the wire, and mapped to the engine command.
#![allow(clippy::unwrap_used)]

mod support;

use dune_daemon::agents::profiles::{engine_argv, engine_kind};
use dune_launcher::protocol::EngineKind as LaunchKind;
use dune_proto::model::session::EngineKind;
use dune_proto::{Command, ErrorCode, Reply};
use dune_store::profiles::ProfileRow;
use support::Setup;
use support::projects_env::{Env, connect, failure};

async fn env() -> Env {
    connect(
        Setup::default(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    )
    .await
}

fn add(name: &str, engine: EngineKind, account: &str, command: Option<&[&str]>) -> Command {
    Command::EngineProfileAdd {
        name: name.to_owned(),
        engine,
        account: account.to_owned(),
        model: Some("opus".to_owned()),
        command: command.map(|c| c.iter().map(|s| (*s).to_owned()).collect()),
    }
}

fn row(engine: &str, command: Option<&str>) -> ProfileRow {
    ProfileRow {
        id: "e_1".to_owned(),
        name: "p".to_owned(),
        engine: engine.to_owned(),
        account: "a".to_owned(),
        model: None,
        command: command.map(str::to_owned),
        created_at: 0,
    }
}

#[tokio::test]
async fn a_profile_round_trips_through_add_and_list() {
    let mut env = env().await;
    let reply = env
        .client
        .request("a1", add("main", EngineKind::ClaudeCode, "work", None))
        .await;
    let Reply::EngineProfile { profile } = reply else {
        panic!("expected a profile");
    };

    assert_eq!(profile.name, "main");
    assert_eq!(profile.account, "work");
    assert_eq!(profile.model.as_deref(), Some("opus"));

    let acp = add(
        "custom",
        EngineKind::AcpCommand,
        "x",
        Some(&["my-agent", "--acp"]),
    );
    let Reply::EngineProfile { profile: second } = env.client.request("a2", acp).await else {
        panic!("expected a profile");
    };

    assert_eq!(
        second.command,
        Some(vec!["my-agent".to_owned(), "--acp".to_owned()])
    );

    let Reply::EngineProfileList { profiles } =
        env.client.request("l1", Command::EngineProfileList).await
    else {
        panic!("expected a list");
    };

    assert_eq!(profiles.len(), 2);
    assert!(profiles.contains(&profile) && profiles.contains(&second));

    let dup = add("main", EngineKind::Codex, "work", None);

    assert_eq!(failure(&mut env.client, dup).await.0, ErrorCode::Conflict);
}

#[tokio::test]
async fn an_acp_command_profile_needs_a_command() {
    let mut env = env().await;
    let cases = [
        add("a", EngineKind::AcpCommand, "x", None),
        add("b", EngineKind::AcpCommand, "x", Some(&[])),
        add("c", EngineKind::AcpCommand, "x", Some(&[""])),
        add("d", EngineKind::Codex, "x", Some(&["codex"])),
    ];

    for command in cases {
        assert_eq!(
            failure(&mut env.client, command).await.0,
            ErrorCode::BadRequest
        );
    }
}

#[tokio::test]
async fn a_bad_account_name_is_refused() {
    let mut env = env().await;

    for account in ["../etc", "Upper", "", "a/b"] {
        let command = add("n", EngineKind::Codex, account, None);

        assert_eq!(
            failure(&mut env.client, command).await.0,
            ErrorCode::BadRequest
        );
    }

    let bad_name = add("Bad Name", EngineKind::Codex, "ok", None);

    assert_eq!(
        failure(&mut env.client, bad_name).await.0,
        ErrorCode::BadRequest
    );
}

#[test]
fn engine_argv_maps_each_engine() {
    let dune = |engine: &str| ["dune", "acp", engine].map(str::to_owned).to_vec();

    assert_eq!(
        engine_argv(&row("claude-code", None)).unwrap(),
        dune("claude")
    );
    assert_eq!(engine_argv(&row("codex", None)).unwrap(), dune("codex"));
    assert_eq!(
        engine_argv(&row("acp-command", Some(r#"["my-agent","--x"]"#))).unwrap(),
        vec!["my-agent".to_owned(), "--x".to_owned()]
    );
}

#[test]
fn engine_kind_maps_each_engine() {
    assert_eq!(
        engine_kind(&row("claude-code", None)).unwrap(),
        LaunchKind::Claude
    );
    assert_eq!(engine_kind(&row("codex", None)).unwrap(), LaunchKind::Codex);
    assert_eq!(
        engine_kind(&row("acp-command", Some("[]"))).unwrap(),
        LaunchKind::Acp
    );
}

#[test]
fn corrupt_stored_data_is_an_error() {
    let bad_command = row("acp-command", Some("not json"));
    let missing = row("acp-command", None);
    let unknown = row("martian", None);

    assert!(engine_argv(&bad_command).is_err());
    assert!(engine_argv(&missing).is_err());
    assert!(engine_argv(&unknown).is_err());
    assert!(engine_kind(&unknown).is_err());
    assert_eq!(
        engine_kind(&unknown).unwrap_err().to_string(),
        "engine profile p is corrupt: unknown engine \"martian\""
    );
}

#[tokio::test]
async fn listing_with_a_corrupt_row_is_internal() {
    let setup = Setup {
        profiles: vec![row("martian", None)],
        ..Setup::default()
    };
    let mut env = connect(
        setup,
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    )
    .await;

    assert_eq!(
        failure(&mut env.client, Command::EngineProfileList).await.0,
        ErrorCode::Internal
    );
}

#[tokio::test]
async fn inputs_are_bounded() {
    let mut env = env().await;
    let mut with_model = add("m", EngineKind::Codex, "x", None);

    if let Command::EngineProfileAdd { model, .. } = &mut with_model {
        *model = Some("m".repeat(129));
    }

    assert_eq!(
        failure(&mut env.client, with_model).await.0,
        ErrorCode::BadRequest
    );

    let long = "a".repeat(4097);
    let nul = "a\0b".to_owned();
    let many = vec!["x"; 65];
    let cases = [
        add("c1", EngineKind::AcpCommand, "x", Some(&[long.as_str()])),
        add("c2", EngineKind::AcpCommand, "x", Some(&[nul.as_str()])),
        add("c3", EngineKind::AcpCommand, "x", Some(&many)),
    ];

    for command in cases {
        assert_eq!(
            failure(&mut env.client, command).await.0,
            ErrorCode::BadRequest
        );
    }

    let fits = "a".repeat(4096);
    let sixty_four = vec!["x"; 64];
    let mut at_limit = add("ok1", EngineKind::AcpCommand, "x", Some(&[fits.as_str()]));

    if let Command::EngineProfileAdd { model, .. } = &mut at_limit {
        *model = Some("m".repeat(128));
    }

    assert!(matches!(
        env.client.request("a", at_limit).await,
        Reply::EngineProfile { .. }
    ));
    assert!(matches!(
        env.client
            .request(
                "b",
                add("ok2", EngineKind::AcpCommand, "x", Some(&sixty_four))
            )
            .await,
        Reply::EngineProfile { .. }
    ));
}

#[tokio::test]
async fn an_antigravity_profile_is_refused_until_it_lands() {
    let mut env = env().await;
    let (code, message) = failure(
        &mut env.client,
        add("ag", EngineKind::Antigravity, "work", None),
    )
    .await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert_eq!(message, "antigravity profiles arrive later");
}

#[tokio::test]
async fn the_new_commands_are_not_available_yet() {
    let mut env = env().await;
    let commands = [
        Command::SessionDelete {
            session_id: "s".to_owned(),
        },
        Command::EngineAvailable,
        Command::ProcessList {
            view: dune_proto::model::process::ProcessView::Live,
        },
    ];

    for command in commands {
        assert_eq!(
            failure(&mut env.client, command).await.0,
            ErrorCode::NotAvailable
        );
    }
}
