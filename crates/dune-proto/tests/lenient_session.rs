#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::process::ProcessRole;
use dune_proto::model::session::{EngineKind, Session, SessionState, WorkMode};
use dune_proto::model::transcript::{PlanStatus, SessionItem, ToolKind};
use dune_proto::{ClientFrame, Command, Envelope, Event, decode_client};

#[test]
fn unknown_session_item_kind_decodes_to_unknown_inside_an_envelope() {
    let text = r#"{"v":1,"seq":6,"ts":1,"type":"session.item","data":{"session_id":"s1","index":0,"item":{"kind":"hologram","frames":3}}}"#;
    let env: Envelope = serde_json::from_str(text).unwrap();

    match env.event {
        Event::SessionItem { index, item, .. } => {
            assert_eq!(index, 0);
            assert_eq!(item, SessionItem::Unknown);
        }
        other => panic!("expected session.item, got {other:?}"),
    }
}

#[test]
fn unknown_session_state_decodes_to_unknown_inside_an_envelope() {
    let text = r#"{"v":1,"seq":7,"ts":1,"type":"session.updated","data":{"id":"s1","project_id":null,"profile_id":"p1","engine":"warp-drive","title":"t","state":"dreaming","error":null,"created_at":1,"updated_at":2}}"#;
    let env: Envelope = serde_json::from_str(text).unwrap();

    match env.event {
        Event::SessionUpdated(session) => {
            assert_eq!(session.state, SessionState::Unknown);
            assert_eq!(session.engine, EngineKind::Unknown);
        }
        other => panic!("expected session.updated, got {other:?}"),
    }
}

#[test]
fn unknown_nested_values_keep_their_session_item_variant() {
    let tool = r#"{"v":1,"seq":8,"ts":1,"type":"session.item","data":{"session_id":"s1","index":1,"item":{"kind":"tool","id":"t1","title":"x","tool_kind":"teleport","status":"paused","command":null,"output":null,"diffs":[]}}}"#;
    let env: Envelope = serde_json::from_str(tool).unwrap();

    match env.event {
        Event::SessionItem {
            item: SessionItem::Tool {
                tool_kind, status, ..
            },
            ..
        } => {
            assert_eq!(tool_kind, ToolKind::Unknown);
            assert_eq!(status, ToolStatus::Unknown);
        }
        other => panic!("expected a tool item, got {other:?}"),
    }

    let plan = r#"{"v":1,"seq":9,"ts":1,"type":"session.item","data":{"session_id":"s1","index":2,"item":{"kind":"plan","steps":[{"content":"c","status":"levitating"}]}}}"#;
    let env: Envelope = serde_json::from_str(plan).unwrap();

    match env.event {
        Event::SessionItem {
            item: SessionItem::Plan { steps },
            ..
        } => assert_eq!(steps[0].status, PlanStatus::Unknown),
        other => panic!("expected a plan item, got {other:?}"),
    }
}

#[test]
fn an_unknown_engine_in_a_profile_add_decodes_to_unknown() {
    let frame = decode_client(
        r#"{"type":"command","id":"c1","command":{"kind":"engine.profile.add","name":"n","engine":"warp-drive","account":"a","model":null,"command":null}}"#,
    )
    .unwrap();

    match frame {
        ClientFrame::Command(c) => match c.command {
            Command::EngineProfileAdd { engine, .. } => assert_eq!(engine, EngineKind::Unknown),
            other => panic!("expected engine.profile.add, got {other:?}"),
        },
        other => panic!("expected command, got {other:?}"),
    }
}

#[test]
fn a_permission_item_without_expired_is_not_expired() {
    let text = r#"{"kind":"permission","request_id":"1","title":"t","options":[],"answer":null}"#;
    let item: SessionItem = serde_json::from_str(text).unwrap();

    assert!(matches!(
        item,
        SessionItem::Permission { expired: false, .. }
    ));
}

#[test]
fn a_user_item_without_dropped_was_not_dropped() {
    let text = r#"{"kind":"user","text":"t","at":1,"pending":true}"#;
    let item: SessionItem = serde_json::from_str(text).unwrap();

    assert!(matches!(item, SessionItem::User { dropped: false, .. }));
}

#[test]
fn the_sleeping_state_decodes() {
    let state: SessionState = serde_json::from_str(r#""sleeping""#).unwrap();

    assert_eq!(state, SessionState::Sleeping);
}

#[test]
fn an_unknown_work_mode_decodes_to_unknown() {
    let mode: WorkMode = serde_json::from_str(r#""hologram""#).unwrap();

    assert_eq!(mode, WorkMode::Unknown);
}

#[test]
fn a_session_from_an_older_daemon_gets_default_new_fields() {
    let text = r#"{"id":"s1","project_id":null,"profile_id":"p1","engine":"claude-code","title":"t","state":"idle","error":null,"created_at":1,"updated_at":2}"#;
    let session: Session = serde_json::from_str(text).unwrap();

    assert_eq!(session.mode, WorkMode::ProjectRoot);
    assert_eq!(session.workdir, None);
    assert_eq!(session.branch, None);
    assert_eq!(session.base, None);
    assert_eq!(session.sleep_until, None);
}

#[test]
fn a_session_start_without_the_new_fields_decodes() {
    let text =
        r#"{"kind":"session.start","profile_id":"p","project_id":null,"title":null,"prompt":null}"#;
    let command: Command = serde_json::from_str(text).unwrap();

    assert!(matches!(
        command,
        Command::SessionStart {
            mode: None,
            base: None,
            ..
        }
    ));
}

#[test]
fn an_unknown_process_role_decodes_to_unknown() {
    let role: ProcessRole = serde_json::from_str(r#""daemon-x""#).unwrap();

    assert_eq!(role, ProcessRole::Unknown);
}

#[test]
fn a_usage_sample_with_an_extra_field_decodes() {
    let text = r#"{"v":1,"seq":1,"ts":1,"type":"usage.sample","data":{"subscription_id":"u","at":1,"gpu":1,"total":{"cpu_percent":1.0,"rss_bytes":2,"read_bytes_per_sec":null,"write_bytes_per_sec":null,"open_files":null},"processes":[]}}"#;
    let env: Envelope = serde_json::from_str(text).unwrap();

    assert!(matches!(env.event, Event::UsageSample { .. }));
}
