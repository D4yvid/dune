//! Helpers shared by the golden tests.
#![allow(clippy::unwrap_used, dead_code)]

use dune_proto::{ClientFrame, Envelope, try_encode_envelope};
use serde_json::Value;

pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/golden/v1/{name}", env!("CARGO_MANIFEST_DIR"));

    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn assert_client_roundtrip(name: &str) {
    let expected = fixture(name);
    let frame: ClientFrame = serde_json::from_value(expected.clone()).unwrap();

    assert_eq!(serde_json::to_value(&frame).unwrap(), expected);
}

pub fn assert_envelope_roundtrip(name: &str) {
    let expected = fixture(name);
    let env: Envelope = serde_json::from_value(expected.clone()).unwrap();
    let encoded: Value = serde_json::from_str(&try_encode_envelope(&env).unwrap()).unwrap();

    assert_eq!(encoded, expected);
}
