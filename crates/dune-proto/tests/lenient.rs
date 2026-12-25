#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::model::channel::{MessagePart, ThreadKind, ToolStatus};
use dune_proto::model::inbox::InboxKind;
use dune_proto::model::machine::MachineKind;
use dune_proto::model::session::{EngineKind, SessionState};
use dune_proto::model::team::AgentStatus;
use dune_proto::model::transcript::SessionItem;
use dune_proto::model::work_item::{WorkItemKind, WorkItemState};
use dune_proto::{
    ClientFrame, Command, Envelope, Event, Reply, StreamFrame, WireError, decode_client,
    decode_stream, encode_stream, try_encode_envelope,
};

#[test]
fn unknown_fields_are_ignored() {
    let frame =
        decode_client(r#"{"type":"hello","protocol":1,"client":"t","resume_from":null,"extra":5}"#)
            .unwrap();

    match frame {
        ClientFrame::Hello(h) => assert_eq!(h.protocol, 1),
        other => panic!("expected hello, got {other:?}"),
    }
}

#[test]
fn unknown_command_kind_decodes_to_unknown() {
    let frame =
        decode_client(r#"{"type":"command","id":"c1","command":{"kind":"nope.nope"}}"#).unwrap();

    match frame {
        ClientFrame::Command(c) => assert_eq!(c.command, Command::Unknown),
        other => panic!("expected command, got {other:?}"),
    }
}

#[test]
fn unknown_event_type_decodes_to_unknown() {
    let env: Envelope =
        serde_json::from_str(r#"{"v":1,"seq":3,"ts":1,"type":"future.thing","data":{"a":1}}"#)
            .unwrap();

    assert_eq!(env.event, Event::Unknown);
    assert_eq!(env.seq, 3);
}

#[test]
fn invalid_json_is_an_error() {
    assert!(matches!(
        decode_client("{nope"),
        Err(WireError::InvalidJson(_))
    ));
}

#[test]
fn stream_frame_roundtrip() {
    let frame = StreamFrame {
        stream: 7,
        seq: 42,
        payload: b"abc".to_vec(),
    };

    let bytes = encode_stream(&frame);

    assert_eq!(bytes[..9], [0x02, 0, 0, 0, 7, 0, 0, 0, 42]);
    assert_eq!(decode_stream(&bytes).unwrap(), frame);
}

#[test]
fn stream_frame_rejects_wrong_kind_and_short_header() {
    assert_eq!(decode_stream(&[0x01; 9]), Err(WireError::BadStreamHeader));
    assert_eq!(
        decode_stream(&[0x02, 0, 0]),
        Err(WireError::BadStreamHeader)
    );
}

#[test]
fn unknown_agent_status_decodes_to_unknown_inside_an_envelope() {
    let text = r#"{"v":1,"seq":4,"ts":1,"type":"agent.updated","data":{"name":"atlas","team_id":"t1","role":"lead","engine":"claude","model":"m","status":"daydreaming","activity":null,"machine":null,"picture":null,"memory_lessons":0}}"#;
    let env: Envelope = serde_json::from_str(text).unwrap();

    match env.event {
        Event::AgentUpdated(agent) => assert_eq!(agent.status, AgentStatus::Unknown),
        other => panic!("expected agent.updated, got {other:?}"),
    }
}

#[test]
fn unknown_message_part_kind_decodes_to_unknown_inside_an_envelope() {
    let text = r#"{"v":1,"seq":5,"ts":1,"type":"message.posted","data":{"id":"m1","thread_id":"th1","author":"atlas","at":1,"parts":[{"kind":"hologram","frames":3},{"kind":"text","text":"hi"}],"seen_by":[]}}"#;
    let env: Envelope = serde_json::from_str(text).unwrap();

    match env.event {
        Event::MessagePosted(message) => assert_eq!(
            message.parts,
            vec![
                MessagePart::Unknown,
                MessagePart::Text { text: "hi".into() }
            ]
        ),
        other => panic!("expected message.posted, got {other:?}"),
    }
}

#[test]
fn unknown_values_of_other_nested_enums_decode_to_unknown() {
    let quoted = |s: &str| format!("\"{s}\"");

    assert_eq!(
        serde_json::from_str::<ThreadKind>(&quoted("x")).unwrap(),
        ThreadKind::Unknown
    );
    assert_eq!(
        serde_json::from_str::<ToolStatus>(&quoted("x")).unwrap(),
        ToolStatus::Unknown
    );
    assert_eq!(
        serde_json::from_str::<InboxKind>(&quoted("x")).unwrap(),
        InboxKind::Unknown
    );
    assert_eq!(
        serde_json::from_str::<WorkItemKind>(&quoted("x")).unwrap(),
        WorkItemKind::Unknown
    );
    assert_eq!(
        serde_json::from_str::<WorkItemState>(&quoted("x")).unwrap(),
        WorkItemState::Unknown
    );
    assert_eq!(
        serde_json::from_str::<MachineKind>(&quoted("x")).unwrap(),
        MachineKind::Unknown
    );
}

#[test]
fn a_command_with_bad_fields_keeps_its_id_in_the_error() {
    let err = decode_client(r#"{"type":"command","id":"c9","command":{"kind":"team.list"}}"#)
        .unwrap_err();

    assert_eq!(err.command_id(), Some("c9"));
    assert_eq!(decode_client("{nope").unwrap_err().command_id(), None);
}

#[test]
fn unknown_sentinels_serialize_with_a_lowercase_tag() {
    assert_eq!(
        serde_json::to_value(Command::Unknown).unwrap(),
        serde_json::json!({"kind": "unknown"})
    );
    assert_eq!(
        serde_json::to_value(Reply::Unknown).unwrap(),
        serde_json::json!({"kind": "unknown"})
    );
    assert_eq!(
        serde_json::to_value(Event::Unknown).unwrap(),
        serde_json::json!({"type": "unknown"})
    );
}

#[test]
fn unknown_reply_kind_decodes_to_unknown() {
    let reply: Reply = serde_json::from_str(r#"{"kind":"future.reply","extra":1}"#).unwrap();

    assert_eq!(reply, Reply::Unknown);
}

#[test]
fn an_unknown_command_with_extra_fields_decodes_to_unknown() {
    let frame = decode_client(
        r#"{"type":"command","id":"c1","command":{"kind":"nope.nope","a":1,"b":[2],"c":{"d":3}}}"#,
    )
    .unwrap();

    match frame {
        ClientFrame::Command(c) => assert_eq!(c.command, Command::Unknown),
        other => panic!("expected command, got {other:?}"),
    }
}

#[test]
fn a_hello_with_a_resume_point_decodes_both_fields() {
    let frame = decode_client(
        r#"{"type":"hello","protocol":1,"client":"t","resume_from":42,"resume_run":"run-9"}"#,
    )
    .unwrap();

    match frame {
        ClientFrame::Hello(h) => {
            assert_eq!(h.resume_from, Some(42));
            assert_eq!(h.resume_run.as_deref(), Some("run-9"));
        }
        other => panic!("expected hello, got {other:?}"),
    }
}

#[test]
fn a_frame_without_a_type_is_a_missing_type_error() {
    assert_eq!(
        decode_client(r#"{"protocol":1}"#),
        Err(WireError::MissingType)
    );
}

#[test]
fn a_non_string_type_is_a_missing_type_error_that_says_so() {
    let err = decode_client(r#"{"type":1}"#).unwrap_err();

    assert_eq!(err, WireError::MissingType);
    assert_eq!(err.to_string(), "frame has no string type field");
}

#[test]
fn a_known_event_type_with_a_bad_payload_is_an_error_not_unknown() {
    let bad = r#"{"v":1,"seq":1,"ts":1,"type":"resync","data":{"head_seq":"x"}}"#;

    assert!(serde_json::from_str::<Envelope>(bad).is_err());

    let missing = r#"{"v":1,"seq":1,"ts":1,"type":"agent.updated"}"#;

    assert!(serde_json::from_str::<Envelope>(missing).is_err());
}

#[test]
fn an_envelope_roundtrips_through_try_encode() {
    let env: Envelope =
        serde_json::from_str(r#"{"v":1,"seq":3,"ts":1,"type":"resync","data":{"head_seq":7}}"#)
            .unwrap();

    let text = try_encode_envelope(&env).unwrap();

    assert_eq!(serde_json::from_str::<Envelope>(&text).unwrap(), env);
}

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
