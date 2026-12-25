mod common;

use common::{agent_text, chunk, folded, update};
use dune_core::transcript::Transcript;
use dune_proto::model::transcript::{PlanStatus, PlanStep, SessionItem};
use proptest::prelude::*;
use serde_json::json;

#[test]
fn message_chunks_append_to_the_same_agent_item() {
    let t = folded(&[
        chunk("agent_message_chunk", "Hel"),
        chunk("agent_message_chunk", "lo"),
    ]);

    assert_eq!(
        t.items,
        vec![SessionItem::Agent {
            text: "Hello".into()
        }]
    );
}

#[test]
fn message_chunks_after_a_turn_end_start_a_new_agent_item() {
    let mut t = folded(&[chunk("agent_message_chunk", "one")]);
    t.end_turn(&json!({"stopReason": "end_turn"}), 3);
    t.apply(&chunk("agent_message_chunk", "two"));

    assert_eq!(t.items.len(), 3);
    assert_eq!(agent_text(&t.items[2]), Some("two"));
}

#[test]
fn message_chunks_after_a_user_item_start_a_new_agent_item() {
    let mut t = folded(&[chunk("agent_message_chunk", "one")]);
    t.push_user("hi".into(), 5, false);
    t.apply(&chunk("agent_message_chunk", "two"));

    assert_eq!(agent_text(&t.items[2]), Some("two"));
}

#[test]
fn message_chunks_skip_a_pending_user_item() {
    let mut t = folded(&[chunk("agent_message_chunk", "one")]);
    t.push_user("queued".into(), 5, true);
    let changes = t.apply(&chunk("agent_message_chunk", "+more"));

    assert_eq!(changes, vec![0]);
    assert_eq!(agent_text(&t.items[0]), Some("one+more"));
}

#[test]
fn thought_chunks_append_to_the_same_thought_item() {
    let t = folded(&[
        chunk("agent_thought_chunk", "a"),
        chunk("agent_thought_chunk", "b"),
    ]);

    assert_eq!(t.items, vec![SessionItem::Thought { text: "ab".into() }]);
}

#[test]
fn user_chunks_merge_into_the_last_user_item() {
    let t = folded(&[
        chunk("user_message_chunk", "he"),
        chunk("user_message_chunk", "llo"),
    ]);

    assert_eq!(
        t.items,
        vec![SessionItem::User {
            text: "hello".into(),
            at: 0,
            pending: false,
            dropped: false
        }]
    );
}

#[test]
fn a_chunk_without_text_touches_nothing() {
    let mut t = Transcript::default();
    let changes = t.apply(&update(
        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "image"}}),
    ));

    assert!(changes.is_empty());
    assert!(t.items.is_empty());
}

fn plan(status: &str) -> serde_json::Value {
    update(json!({"sessionUpdate": "plan", "entries": [
        {"content": "step", "status": status},
        {"content": "later", "status": "pending"},
    ]}))
}

#[test]
fn a_plan_replaces_the_plan_of_the_same_turn() {
    let mut t = folded(&[plan("pending")]);
    let changes = t.apply(&plan("in_progress"));

    assert_eq!(changes, vec![0]);
    assert_eq!(t.items.len(), 1);
    let want = vec![
        PlanStep {
            content: "step".into(),
            status: PlanStatus::Running,
        },
        PlanStep {
            content: "later".into(),
            status: PlanStatus::Pending,
        },
    ];
    assert_eq!(t.items[0], SessionItem::Plan { steps: want });
}

#[test]
fn a_plan_after_a_user_item_is_a_new_plan() {
    let mut t = folded(&[plan("pending")]);
    t.push_user("next".into(), 1, false);
    t.apply(&plan("completed"));

    assert_eq!(t.items.len(), 3);
    assert!(
        matches!(&t.items[2], SessionItem::Plan { steps } if steps[0].status == PlanStatus::Done)
    );
}

#[test]
fn compaction_in_progress_then_completed_updates_one_item() {
    let mut t = folded(&[update(
        json!({"sessionUpdate": "compaction", "status": "in_progress"}),
    )]);

    assert_eq!(t.items, vec![SessionItem::Compaction { done: false }]);
    let changes = t.apply(&update(
        json!({"sessionUpdate": "compaction", "status": "completed"}),
    ));

    assert_eq!(changes, vec![0]);
    assert_eq!(t.items, vec![SessionItem::Compaction { done: true }]);
}

#[test]
fn a_completed_compaction_without_a_start_adds_a_done_item() {
    let t = folded(&[update(
        json!({"sessionUpdate": "compaction", "status": "completed"}),
    )]);

    assert_eq!(t.items, vec![SessionItem::Compaction { done: true }]);
}

fn error(text: &str) -> serde_json::Value {
    update(json!({"sessionUpdate": "error", "message": text}))
}

#[test]
fn consecutive_identical_errors_collapse() {
    let mut t = folded(&[error("boom")]);
    let again = t.apply(&error("boom"));

    assert!(again.is_empty());
    t.apply(&error("other"));
    assert_eq!(t.items.len(), 2);
}

#[test]
fn an_error_replaces_the_agent_text_that_repeats_it() {
    let t = folded(&[
        chunk("agent_message_chunk", "rate limited"),
        error("rate limited"),
    ]);

    assert_eq!(
        t.items,
        vec![SessionItem::Error {
            text: "rate limited".into()
        }]
    );
}

#[test]
fn session_info_sets_the_title_and_the_resume_token() {
    let mut t = Transcript::default();
    let changes = t.apply(&update(json!({
        "sessionUpdate": "session_info_update", "title": "Fix it",
        "_meta": {"dune": {"resume": "tok-1"}},
    })));

    assert!(changes.is_empty());
    assert_eq!(t.title.as_deref(), Some("Fix it"));
    assert_eq!(t.resume_token.as_deref(), Some("tok-1"));
}

#[test]
fn steer_taken_clears_the_pending_flag() {
    let mut t = Transcript::default();
    t.push_user("steer".into(), 9, true);
    let changes = t.apply(&update(
        json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": 0}),
    ));

    assert_eq!(changes, vec![0]);
    assert_eq!(
        t.items,
        vec![SessionItem::User {
            text: "steer".into(),
            at: 9,
            pending: false,
            dropped: false
        }]
    );
    assert!(t.steer_taken(7).is_empty());
}

#[test]
fn push_error_adds_an_error_item() {
    let mut t = Transcript::default();

    assert_eq!(t.push_error("bad".into()), vec![0]);
    assert_eq!(t.items, vec![SessionItem::Error { text: "bad".into() }]);
}

#[test]
fn unknown_kinds_change_nothing() {
    let mut t = Transcript::default();
    let changes = t.apply(&update(json!({"sessionUpdate": "from_the_future"})));

    assert!(changes.is_empty());
    assert!(t.items.is_empty());
    assert!(t.apply(&json!({"nonsense": 1})).is_empty());
}

fn known_update() -> impl Strategy<Value = serde_json::Value> {
    let id = prop::sample::select(vec!["a", "b", "c"]);
    let status = prop::sample::select(vec!["pending", "in_progress", "completed", "failed", "x"]);
    prop_oneof![
        any::<String>().prop_map(|s| chunk("agent_message_chunk", &s)),
        any::<String>().prop_map(|s| chunk("agent_thought_chunk", &s)),
        any::<String>().prop_map(|s| chunk("user_message_chunk", &s)),
        (id.clone(), status.clone()).prop_map(|(i, s)| common::tool_call(i, "read", s)),
        (id, status.clone())
            .prop_map(|(i, s)| common::tool_update(i, json!({"status": s, "rawOutput": "out"}))),
        status.clone().prop_map(plan),
        status.prop_map(|s| update(json!({"sessionUpdate": "compaction", "status": s}))),
        any::<String>().prop_map(|s| error(&s)),
        Just(update(
            json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": 1})
        )),
    ]
}

proptest! {
    #[test]
    fn folding_known_updates_never_panics_and_indices_stay_in_range(
        updates in prop::collection::vec(known_update(), 0..40)
    ) {
        let mut t = Transcript::default();
        for u in &updates {
            for index in t.apply(u) {
                prop_assert!(index < t.items.len());
            }
        }
    }
}
