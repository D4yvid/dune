#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::model::channel::{MessagePart, ThreadKind, ToolStatus};
use dune_proto::model::inbox::InboxKind;
use dune_proto::model::machine::MachineKind;
use dune_proto::model::team::AgentStatus;
use dune_proto::model::work_item::{WorkItemKind, WorkItemState};
use dune_proto::{
    ClientFrame, Command, Envelope, Event, StreamFrame, WireError, decode_client, decode_stream,
    encode_stream,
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
