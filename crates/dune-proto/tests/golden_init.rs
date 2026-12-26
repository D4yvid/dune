//! Goldens and lenient decoding for `/init`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod golden_support;

use dune_proto::model::init::{InitPhase, SpecialistState};
use dune_proto::{ClientFrame, Command, Envelope, Event, Reply};
use golden_support::*;

#[test]
fn command_project_init_with_role_profiles() {
    assert_client_roundtrip("command-project-init-roles.json");
}

#[test]
fn project_init_without_role_profiles_still_decodes_and_encodes_the_same() {
    assert_client_roundtrip("command-project-init.json");

    let frame: ClientFrame = serde_json::from_value(fixture("command-project-init.json")).unwrap();

    match frame {
        ClientFrame::Command(c) => assert!(matches!(
            c.command,
            Command::ProjectInit {
                role_profiles: None,
                ..
            }
        )),
        other => panic!("expected a command, got {other:?}"),
    }
}

#[test]
fn result_init() {
    assert_envelope_roundtrip("result-init.json");

    let env: Envelope = serde_json::from_value(fixture("result-init.json")).unwrap();

    match env.event {
        Event::Result(result) => assert!(matches!(result.reply, Reply::Init { .. })),
        other => panic!("expected a result, got {other:?}"),
    }
}

#[test]
fn event_init_updated() {
    assert_envelope_roundtrip("event-init-updated.json");
}

#[test]
fn an_unknown_phase_or_specialist_state_decodes_to_unknown() {
    let mut json = fixture("event-init-updated.json");

    json["data"]["run"]["phase"] = "reticulating".into();
    json["data"]["run"]["specialists"][0]["state"] = "levitating".into();

    let env: Envelope = serde_json::from_value(json).unwrap();

    match env.event {
        Event::InitUpdated { run } => {
            assert_eq!(run.phase, InitPhase::Unknown);
            assert_eq!(run.specialists[0].state, SpecialistState::Unknown);
            assert_eq!(run.specialists[1].state, SpecialistState::Merged);
        }
        other => panic!("expected init.updated, got {other:?}"),
    }
}

#[test]
fn an_init_run_ignores_unknown_fields() {
    let mut json = fixture("event-init-updated.json");

    json["data"]["run"]["future"] = "field".into();
    json["data"]["run"]["specialists"][0]["future"] = 1.into();

    assert!(serde_json::from_value::<Envelope>(json).is_ok());
}
