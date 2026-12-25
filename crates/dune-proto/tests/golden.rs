#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::{ClientFrame, Envelope, Welcome, try_encode_envelope};
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/golden/v1/{name}", env!("CARGO_MANIFEST_DIR"));

    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn assert_client_roundtrip(name: &str) {
    let expected = fixture(name);
    let frame: ClientFrame = serde_json::from_value(expected.clone()).unwrap();

    assert_eq!(serde_json::to_value(&frame).unwrap(), expected);
}

fn assert_envelope_roundtrip(name: &str) {
    let expected = fixture(name);
    let env: Envelope = serde_json::from_value(expected.clone()).unwrap();
    let encoded: Value = serde_json::from_str(&try_encode_envelope(&env).unwrap()).unwrap();

    assert_eq!(encoded, expected);
}

#[test]
fn hello() {
    assert_client_roundtrip("hello.json");
}

#[test]
fn welcome() {
    let expected = fixture("welcome.json");
    let welcome: Welcome = serde_json::from_value(expected.clone()).unwrap();

    assert_eq!(serde_json::to_value(&welcome).unwrap(), expected);
}

#[test]
fn command_device_list() {
    assert_client_roundtrip("command-device-list.json");
}

#[test]
fn result_device_list() {
    assert_envelope_roundtrip("result-device-list.json");
}

#[test]
fn error_unknown_command() {
    assert_envelope_roundtrip("error-unknown-command.json");
}

#[test]
fn resync() {
    assert_envelope_roundtrip("resync.json");
}

#[test]
fn command_team_list() {
    assert_client_roundtrip("command-team-list.json");
}

#[test]
fn result_team_list() {
    assert_envelope_roundtrip("result-team-list.json");
}

#[test]
fn event_message_posted() {
    assert_envelope_roundtrip("event-message-posted.json");
}

#[test]
fn event_work_item_updated() {
    assert_envelope_roundtrip("event-work-item-updated.json");
}

#[test]
fn event_machine_updated() {
    assert_envelope_roundtrip("event-machine-updated.json");
}

#[test]
fn result_inbox_list() {
    assert_envelope_roundtrip("result-inbox-list.json");
}

#[test]
fn hello_resume() {
    assert_client_roundtrip("hello-resume.json");
}

#[test]
fn command_session_start() {
    assert_client_roundtrip("command-session-start.json");
}

#[test]
fn command_engine_profile_add() {
    assert_client_roundtrip("command-engine-profile-add.json");
}

#[test]
fn result_session_transcript() {
    assert_envelope_roundtrip("result-session-transcript.json");
}

#[test]
fn event_session_item() {
    assert_envelope_roundtrip("event-session-item.json");
}

#[test]
fn event_session_updated() {
    assert_envelope_roundtrip("event-session-updated.json");
}

#[test]
fn result_project() {
    assert_envelope_roundtrip("result-project.json");
}

#[test]
fn result_engine_profile() {
    assert_envelope_roundtrip("result-engine-profile.json");
}

#[test]
fn result_engine_profile_list() {
    assert_envelope_roundtrip("result-engine-profile-list.json");
}

#[test]
fn result_session() {
    assert_envelope_roundtrip("result-session.json");
}

#[test]
fn result_session_list() {
    assert_envelope_roundtrip("result-session-list.json");
}
