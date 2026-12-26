#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::session::{EngineKind, Session, SessionState, WorkMode};
use dune_proto::model::transcript::{
    Diff, PermissionOption, PlanStatus, PlanStep, SessionItem, ToolKind,
};
use dune_proto::{StreamFrame, decode_client, decode_stream, encode_stream};
use proptest::collection::vec;
use proptest::prelude::*;

proptest! {
    #[test]
    fn decode_client_never_panics(s in ".*") {
        let _ = decode_client(&s);
    }

    #[test]
    fn decode_stream_never_panics(b in vec(any::<u8>(), 0..64)) {
        let _ = decode_stream(&b);
    }

    #[test]
    fn stream_roundtrip(stream: u32, seq: u32, payload in vec(any::<u8>(), 0..256)) {
        let frame = StreamFrame { stream, seq, payload };

        prop_assert_eq!(decode_stream(&encode_stream(&frame)).unwrap(), frame);
    }
}

fn arb_text() -> impl Strategy<Value = String> {
    ".{0,24}"
}

fn arb_tool_status() -> impl Strategy<Value = ToolStatus> {
    prop_oneof![
        Just(ToolStatus::Running),
        Just(ToolStatus::Done),
        Just(ToolStatus::Failed)
    ]
}

fn arb_tool_kind() -> impl Strategy<Value = ToolKind> {
    prop_oneof![
        Just(ToolKind::Read),
        Just(ToolKind::Edit),
        Just(ToolKind::Delete),
        Just(ToolKind::Move),
        Just(ToolKind::Search),
        Just(ToolKind::Execute),
        Just(ToolKind::Think),
        Just(ToolKind::Fetch),
        Just(ToolKind::Other)
    ]
}

fn arb_diff() -> impl Strategy<Value = Diff> {
    (arb_text(), proptest::option::of(arb_text()), arb_text()).prop_map(
        |(path, old_text, new_text)| Diff {
            path,
            old_text,
            new_text,
        },
    )
}

fn arb_step() -> impl Strategy<Value = PlanStep> {
    (
        arb_text(),
        prop_oneof![
            Just(PlanStatus::Pending),
            Just(PlanStatus::Running),
            Just(PlanStatus::Done)
        ],
    )
        .prop_map(|(content, status)| PlanStep { content, status })
}

fn arb_option() -> impl Strategy<Value = PermissionOption> {
    (arb_text(), arb_text(), arb_text()).prop_map(|(id, name, kind)| PermissionOption {
        id,
        name,
        kind,
    })
}

fn arb_tool() -> impl Strategy<Value = SessionItem> {
    (
        (arb_text(), arb_text(), arb_tool_kind(), arb_tool_status()),
        proptest::option::of(arb_text()),
        proptest::option::of(arb_text()),
        vec(arb_diff(), 0..3),
    )
        .prop_map(|((id, title, tool_kind, status), command, output, diffs)| {
            SessionItem::Tool {
                id,
                title,
                tool_kind,
                status,
                command,
                output,
                diffs,
            }
        })
}

fn arb_item() -> impl Strategy<Value = SessionItem> {
    prop_oneof![
        (arb_text(), any::<u64>(), any::<bool>(), any::<bool>()).prop_map(
            |(text, at, pending, dropped)| SessionItem::User {
                text,
                at,
                pending,
                dropped,
            }
        ),
        arb_text().prop_map(|text| SessionItem::Agent { text }),
        arb_text().prop_map(|text| SessionItem::Thought { text }),
        arb_tool(),
        vec(arb_step(), 0..3).prop_map(|steps| SessionItem::Plan { steps }),
        (
            arb_text(),
            arb_text(),
            vec(arb_option(), 0..3),
            proptest::option::of(arb_text()),
            any::<bool>()
        )
            .prop_map(|(request_id, title, options, answer, expired)| {
                SessionItem::Permission {
                    request_id,
                    title,
                    options,
                    answer,
                    expired,
                }
            }),
        arb_text().prop_map(|text| SessionItem::Error { text }),
        (arb_text(), any::<u32>())
            .prop_map(|(stop_reason, secs)| SessionItem::TurnEnd { stop_reason, secs }),
        any::<bool>().prop_map(|done| SessionItem::Compaction { done }),
    ]
}

proptest! {
    #[test]
    fn session_item_roundtrip(item in arb_item()) {
        let text = serde_json::to_string(&item).unwrap();

        prop_assert_eq!(serde_json::from_str::<SessionItem>(&text).unwrap(), item);
    }
}

fn arb_mode() -> impl Strategy<Value = WorkMode> {
    prop_oneof![Just(WorkMode::ProjectRoot), Just(WorkMode::Worktree)]
}

fn arb_state() -> impl Strategy<Value = SessionState> {
    prop_oneof![
        Just(SessionState::Starting),
        Just(SessionState::Idle),
        Just(SessionState::Working),
        Just(SessionState::WaitingOwner),
        Just(SessionState::Sleeping),
        Just(SessionState::Closed),
        Just(SessionState::Error),
    ]
}

proptest! {
    #[test]
    fn session_roundtrip(
        mode in arb_mode(),
        state in arb_state(),
        workdir in proptest::option::of(arb_text()),
        sleep_until in proptest::option::of(any::<u64>()),
    ) {
        let session = Session {
            id: "s".into(),
            project_id: None,
            profile_id: "p".into(),
            engine: EngineKind::Antigravity,
            title: "t".into(),
            state,
            error: None,
            notice: None,
            created_at: 1,
            updated_at: 2,
            mode,
            workdir,
            branch: None,
            base: None,
            sleep_until,
        };
        let text = serde_json::to_string(&session).unwrap();

        prop_assert_eq!(serde_json::from_str::<Session>(&text).unwrap(), session);
    }
}
