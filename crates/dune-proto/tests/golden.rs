#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::{ClientFrame, Envelope, Welcome, encode_envelope};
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
    let encoded: Value = serde_json::from_str(&encode_envelope(&env)).unwrap();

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
