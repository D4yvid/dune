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

    assert_eq!(engine_argv(&row("claude-code", None)), dune("claude"));
    assert_eq!(engine_argv(&row("codex", None)), dune("codex"));
    assert_eq!(
        engine_argv(&row("acp-command", Some(r#"["my-agent","--x"]"#))),
        vec!["my-agent".to_owned(), "--x".to_owned()]
    );
}

#[test]
fn engine_kind_maps_each_engine() {
    assert_eq!(engine_kind(&row("claude-code", None)), LaunchKind::Claude);
    assert_eq!(engine_kind(&row("codex", None)), LaunchKind::Codex);
    assert_eq!(
        engine_kind(&row("acp-command", Some("[]"))),
        LaunchKind::Acp
    );
}
