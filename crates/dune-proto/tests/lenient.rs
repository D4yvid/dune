#![allow(clippy::unwrap_used, clippy::expect_used)]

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
