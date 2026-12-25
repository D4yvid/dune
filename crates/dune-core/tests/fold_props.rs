mod common;

use dune_core::transcript::Transcript;
use dune_proto::model::transcript::SessionItem;
use proptest::prelude::*;
use serde_json::{Map, Value, json};

const KINDS: [&str; 12] = [
    "agent_message_chunk",
    "agent_thought_chunk",
    "user_message_chunk",
    "tool_call",
    "tool_call_update",
    "plan",
    "compaction",
    "error",
    "session_info_update",
    "_dune_steer_taken",
    "other",
    "",
];
const KEYS: [&str; 12] = [
    "content",
    "entries",
    "toolCallId",
    "messageIndex",
    "status",
    "kind",
    "title",
    "message",
    "rawInput",
    "rawOutput",
    "_meta",
    "stopReason",
];

fn json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        Just(json!(u64::MAX)),
        any::<i64>().prop_map(Value::from),
        any::<String>().prop_map(Value::from),
        prop::sample::select(vec![
            "text",
            "diff",
            "content",
            "completed",
            "failed",
            "in_progress",
            "read",
            "t1"
        ])
        .prop_map(Value::from),
    ];

    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::btree_map(
                prop::sample::select(KEYS.to_vec()).prop_map(String::from),
                inner,
                0..5
            )
            .prop_map(|m| Value::Object(m.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

fn arbitrary_update() -> impl Strategy<Value = Value> {
    let structured = (
        prop::sample::select(KINDS.to_vec()),
        prop::collection::btree_map(prop::sample::select(KEYS.to_vec()), json_value(), 0..6),
    )
        .prop_map(|(kind, fields)| {
            let mut body: Map<String, Value> = fields
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
            body.insert("sessionUpdate".into(), json!(kind));

            json!({"update": body})
        });

    prop_oneof![structured, json_value()]
}

#[derive(Debug, Clone)]
enum Op {
    Apply(Value),
    PushUser(String, u64, bool),
    Steer(usize),
    Permission(Value, Value),
    Answer(String, String),
    EndTurn(Value, u32),
    Error(String),
}

/// Agent text and errors from a few words, so echoes and repeated errors come up often.
fn echo_update() -> impl Strategy<Value = Value> {
    let text = prop::sample::select(vec!["boom", " ", "", "rate limited"]);

    (any::<bool>(), text).prop_map(|(error, text)| match error {
        true => json!({"update": {"sessionUpdate": "error", "message": text}}),
        false => json!({"update": {
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": text}
        }}),
    })
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => arbitrary_update().prop_map(Op::Apply),
        3 => echo_update().prop_map(Op::Apply),
        1 => (any::<String>(), any::<u64>(), any::<bool>()).prop_map(|(t, a, p)| Op::PushUser(t, a, p)),
        1 => (0usize..10).prop_map(Op::Steer),
        1 => (json_value(), json_value()).prop_map(|(i, p)| Op::Permission(i, p)),
        1 => (prop::sample::select(vec!["1", "\"a\"", "null", "x"]), any::<String>()).prop_map(|(i, o)| Op::Answer(i.to_string(), o)),
        1 => (json_value(), any::<u32>()).prop_map(|(r, s)| Op::EndTurn(r, s)),
        1 => any::<String>().prop_map(Op::Error),
    ]
}

fn run(t: &mut Transcript, op: &Op) -> Vec<usize> {
    match op {
        Op::Apply(v) => t.apply(v),
        Op::PushUser(text, at, pending) => t.push_user(text.clone(), *at, *pending),
        Op::Steer(i) => t.steer_taken(*i),
        Op::Permission(id, params) => t.push_permission(id, params),
        Op::Answer(id, option) => t.answer_permission(id, option),
        Op::EndTurn(result, secs) => t.end_turn(result, *secs),
        Op::Error(text) => t.push_error(text.clone()),
    }
}

fn users(t: &Transcript) -> usize {
    t.items
        .iter()
        .filter(|i| matches!(i, SessionItem::User { .. }))
        .count()
}

fn tools(t: &Transcript) -> usize {
    t.items
        .iter()
        .filter(|i| matches!(i, SessionItem::Tool { .. }))
        .count()
}

proptest! {
    #[test]
    fn any_operation_sequence_keeps_indices_in_range_and_never_shrinks(ops in prop::collection::vec(op(), 0..40)) {
        let mut t = Transcript::default();
        for op in &ops {
            let before = (t.items.len(), users(&t), tools(&t));
            for index in run(&mut t, op) {
                prop_assert!(index < t.items.len());
            }
            // The transcript is append-or-replace only.
            prop_assert!(t.items.len() >= before.0);
            prop_assert!(users(&t) >= before.1);
            prop_assert!(tools(&t) >= before.2);
        }
    }

    /// Saves write only the slices `Changes` names, so every changed or added item must be in it.
    #[test]
    fn every_changed_item_is_reported(ops in prop::collection::vec(op(), 0..40)) {
        let mut t = Transcript::default();
        for op in &ops {
            let before = t.items.clone();
            let changes = run(&mut t, op);

            for (index, item) in t.items.iter().enumerate() {
                if before.get(index) != Some(item) {
                    prop_assert!(changes.contains(&index), "item {} changed unreported by {:?}", index, op);
                }
            }
        }
    }

    #[test]
    fn folding_the_same_input_twice_gives_equal_transcripts(ops in prop::collection::vec(op(), 0..40)) {
        let (mut a, mut b) = (Transcript::default(), Transcript::default());
        for op in &ops {
            prop_assert_eq!(run(&mut a, op), run(&mut b, op));
        }
        prop_assert_eq!(a, b);
    }
}
