//! Goldens for worktrees, delete, engines, processes and usage.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod golden_support;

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
    "session.delete",
    "session.merge",
    "session.switch_profile",
    "project.init",
    "project.env.build",
    "engine.available",
    "engine.install",
    "engine.update",
    "engine.remove",
    "process.list",
    "usage.subscribe",
    "usage.unsubscribe",
    "usage.history",
    "session.merged",
    "project.env",
    "engine",
    "usage.subscribed",
    "session.deleted",
    "engine.updated",
    "engine.progress",
    "usage.sample",
];

#[test]
fn every_new_kind_has_a_golden() {
    let dir = format!("{}/tests/golden/v1", env!("CARGO_MANIFEST_DIR"));
    let all: String = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();

    for kind in NEW_KINDS {
        let quoted = format!("\"{kind}\"");

        assert!(all.contains(&quoted), "no golden covers {kind}");
    }
}

#[test]
fn a_worktree_start_keeps_its_mode_and_base() {
    let expected = fixture("command-session-start-worktree.json");

    assert_eq!(expected["command"]["mode"], "worktree");
    assert_eq!(expected["command"]["base"], "main");
}
