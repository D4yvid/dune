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

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => arbitrary_update().prop_map(Op::Apply),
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

fn echo_dropped(before: &[SessionItem], after: &Transcript, op: &Op) -> bool {
    let (Some(SessionItem::Agent { text }), Op::Apply(v)) = (before.last(), op) else {
        return false;
    };
    let u = &v["update"];
    let message = u["message"]
        .as_str()
        .or_else(|| u["text"].as_str())
        .unwrap_or_default();

    u["sessionUpdate"] == "error"
        && (text.trim().is_empty() || text.trim() == message.trim())
        && after.items[..] == before[..before.len() - 1]
}

proptest! {
    #[test]
    fn any_operation_sequence_keeps_indices_in_range_and_removes_only_an_error_echo(ops in prop::collection::vec(op(), 0..40)) {
        let mut t = Transcript::default();
        for op in &ops {
            let snapshot = t.items.clone();
            let before = (t.items.len(), users(&t), tools(&t));
            for index in run(&mut t, op) {
                prop_assert!(index < t.items.len());
            }
            let removed = before.0.saturating_sub(t.items.len());
            // Only an `error` update drops one trailing agent echo of its own message.
            prop_assert!(removed == 0 || (removed == 1 && echo_dropped(&snapshot, &t, op)));
            prop_assert!(users(&t) >= before.1);
            prop_assert!(tools(&t) >= before.2);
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
