//! Goldens for worktrees, delete, engines, processes and usage.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod golden_support;

use dune_proto::model::session::WorkMode;
use dune_proto::{ClientFrame, Command};
use golden_support::*;

#[test]
fn command_session_start_worktree() {
    assert_client_roundtrip("command-session-start-worktree.json");
}

#[test]
fn command_session_delete() {
    assert_client_roundtrip("command-session-delete.json");
}

#[test]
fn command_session_merge() {
    assert_client_roundtrip("command-session-merge.json");
}

#[test]
fn command_session_switch_profile() {
    assert_client_roundtrip("command-session-switch-profile.json");
}

#[test]
fn command_project_init() {
    assert_client_roundtrip("command-project-init.json");
}

#[test]
fn command_project_env_build() {
    assert_client_roundtrip("command-project-env-build.json");
}

#[test]
fn command_engine_available() {
    assert_client_roundtrip("command-engine-available.json");
}

#[test]
fn command_engine_install() {
    assert_client_roundtrip("command-engine-install.json");
}

#[test]
fn command_engine_update() {
    assert_client_roundtrip("command-engine-update.json");
}

#[test]
fn command_engine_remove() {
    assert_client_roundtrip("command-engine-remove.json");
}

#[test]
fn command_process_list() {
    assert_client_roundtrip("command-process-list.json");
}

#[test]
fn command_usage_subscribe() {
    assert_client_roundtrip("command-usage-subscribe.json");
}

#[test]
fn command_usage_unsubscribe() {
    assert_client_roundtrip("command-usage-unsubscribe.json");
}

#[test]
fn command_usage_history() {
    assert_client_roundtrip("command-usage-history.json");
}

#[test]
fn result_session_merged() {
    assert_envelope_roundtrip("result-session-merged.json");
}

#[test]
fn result_session_merged_with_warnings() {
    assert_envelope_roundtrip("result-session-merged-warnings.json");
}

#[test]
fn result_project_env() {
    assert_envelope_roundtrip("result-project-env.json");
}

#[test]
fn result_engine_available() {
    assert_envelope_roundtrip("result-engine-available.json");
}

#[test]
fn result_engine() {
    assert_envelope_roundtrip("result-engine.json");
}

#[test]
fn result_process_list() {
    assert_envelope_roundtrip("result-process-list.json");
}

#[test]
fn result_usage_subscribed() {
    assert_envelope_roundtrip("result-usage-subscribed.json");
}

#[test]
fn result_usage_history() {
    assert_envelope_roundtrip("result-usage-history.json");
}

#[test]
fn event_session_deleted() {
    assert_envelope_roundtrip("event-session-deleted.json");
}

#[test]
fn event_engine_updated() {
    assert_envelope_roundtrip("event-engine-updated.json");
}

#[test]
fn event_engine_progress() {
    assert_envelope_roundtrip("event-engine-progress.json");
}

#[test]
fn event_usage_sample() {
    assert_envelope_roundtrip("event-usage-sample.json");
}

const NEW_KINDS: &[&str] = &[
    "command:session.delete",
    "command:session.merge",
    "command:session.switch_profile",
    "command:project.init",
    "command:project.env.build",
    "command:engine.available",
    "command:engine.install",
    "command:engine.update",
    "command:engine.remove",
    "command:process.list",
    "command:usage.subscribe",
    "command:usage.unsubscribe",
    "command:usage.history",
    "command:project.create",
    "command:project.import",
    "reply:session.merged",
    "reply:project.env",
    "reply:engine.available",
    "reply:engine",
    "reply:process.list",
    "reply:usage.subscribed",
    "reply:usage.history",
    "event:session.deleted",
    "event:engine.updated",
    "event:engine.progress",
    "event:usage.sample",
];

/// The kind each golden really carries, read from its JSON and prefixed with its channel.
fn golden_kinds() -> Vec<String> {
    let dir = format!("{}/tests/golden/v1", env!("CARGO_MANIFEST_DIR"));
    let mut kinds = Vec::new();

    for entry in std::fs::read_dir(dir).unwrap() {
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(entry.unwrap().path()).unwrap()).unwrap();

        if let Some(kind) = json["command"]["kind"].as_str() {
            kinds.push(format!("command:{kind}"));
        } else if let Some(kind) = json["data"]["reply"]["kind"].as_str() {
            kinds.push(format!("reply:{kind}"));
        } else if let Some(kind) = json["type"].as_str() {
            kinds.push(format!("event:{kind}"));
        }
    }

    kinds
}

#[test]
fn every_new_kind_has_a_golden() {
    let kinds = golden_kinds();

    for kind in NEW_KINDS {
        assert!(
            kinds.iter().any(|found| found == kind),
            "no golden covers {kind}"
        );
    }
}

#[test]
fn a_worktree_start_decodes_with_its_mode_and_base() {
    let frame: ClientFrame =
        serde_json::from_value(fixture("command-session-start-worktree.json")).unwrap();

    match frame {
        ClientFrame::Command(c) => match c.command {
            Command::SessionStart { mode, base, .. } => {
                assert_eq!(mode, Some(WorkMode::Worktree));
                assert_eq!(base.as_deref(), Some("main"));
            }
            other => panic!("expected session.start, got {other:?}"),
        },
        other => panic!("expected a command, got {other:?}"),
    }
}

#[test]
fn command_project_create_with_init_profile() {
    assert_client_roundtrip("command-project-create.json");
}

#[test]
fn command_project_import_with_init_profile() {
    assert_client_roundtrip("command-project-import.json");
}

#[test]
fn project_create_and_import_decode_without_the_init_profile() {
    let create: Command = serde_json::from_str(r#"{"kind":"project.create","name":"a"}"#).unwrap();
    let import: Command =
        serde_json::from_str(r#"{"kind":"project.import","name":"a","path":"/p","url":null}"#)
            .unwrap();

    assert!(matches!(
        create,
        Command::ProjectCreate {
            init_profile_id: None,
            ..
        }
    ));
    assert!(matches!(
        import,
        Command::ProjectImport {
            init_profile_id: None,
            ..
        }
    ));
}
