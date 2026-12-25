mod common;

use common::{chunk, folded, tool_call, tool_update, update};
use dune_core::transcript::Transcript;
use dune_proto::model::transcript::{Diff, PlanStatus, SessionItem};
use serde_json::json;

fn plan(status: &str) -> serde_json::Value {
    update(json!({"sessionUpdate": "plan", "entries": [{"content": "step", "status": status}]}))
}

#[test]
fn a_plan_after_a_queued_prompt_replaces_the_current_plan() {
    let mut t = folded(&[plan("pending")]);
    t.push_user("queued".into(), 1, true);
    let changes = t.apply(&plan("completed"));

    assert_eq!(changes, vec![0]);
    assert_eq!(t.items.len(), 2);
    assert!(
        matches!(&t.items[0], SessionItem::Plan { steps } if steps[0].status == PlanStatus::Done)
    );
}

#[test]
fn user_chunks_skip_a_trailing_pending_user_and_merge_into_the_sent_one() {
    let mut t = Transcript::default();
    t.push_user("he".into(), 4, false);
    t.push_user("queued".into(), 5, true);
    let changes = t.apply(&chunk("user_message_chunk", "llo"));

    assert_eq!(changes, vec![0]);
    assert!(
        matches!(&t.items[0], SessionItem::User { text, pending: false, .. } if text == "hello")
    );
    assert!(
        matches!(&t.items[1], SessionItem::User { text, pending: true, .. } if text == "queued")
    );
}

#[test]
fn a_user_chunk_after_a_turn_end_starts_a_new_non_pending_user_item() {
    let mut t = Transcript::default();
    t.push_user("old".into(), 1, false);
    t.end_turn(&json!({"stopReason": "end_turn"}), 1);
    t.push_user("queued".into(), 2, true);
    let changes = t.apply(&chunk("user_message_chunk", "new"));

    assert_eq!(changes, vec![3]);
    assert_eq!(
        t.items[3],
        SessionItem::User {
            text: "new".into(),
            at: 0,
            pending: false,
            dropped: false
        }
    );
}

#[test]
fn an_error_repeating_the_error_before_its_echo_changes_nothing() {
    let mut t = folded(&[update(json!({"sessionUpdate": "error", "message": "boom"}))]);
    t.apply(&chunk("agent_message_chunk", "boom"));
    let before = t.items.clone();
    let changes = t.apply(&update(
        json!({"sessionUpdate": "error", "message": "boom"}),
    ));

    // Deliberately unlike moe, which drops the echo here: the transcript never shrinks.
    assert!(changes.is_empty());
    assert_eq!(t.items, before);
}

#[test]
fn an_error_replaces_its_agent_echo_in_place() {
    let mut t = folded(&[chunk("agent_message_chunk", "boom")]);
    let changes = t.apply(&update(
        json!({"sessionUpdate": "error", "message": "boom"}),
    ));

    assert_eq!(changes, vec![0]);
    assert_eq!(
        t.items,
        vec![SessionItem::Error {
            text: "boom".into()
        }]
    );
}

fn diff_update(id: &str) -> serde_json::Value {
    tool_update(
        id,
        json!({"content": [{"type": "diff", "path": "a.rs", "oldText": "o", "newText": "n"}]}),
    )
}

fn diffs_of(t: &Transcript) -> Vec<Diff> {
    match &t.items[0] {
        SessionItem::Tool { diffs, .. } => diffs.clone(),
        other => panic!("not a tool: {other:?}"),
    }
}

#[test]
fn an_update_without_diff_blocks_keeps_the_existing_diffs() {
    let mut t = folded(&[tool_call("t1", "edit", "in_progress"), diff_update("t1")]);
    let want = diffs_of(&t);

    assert_eq!(want.len(), 1);
    t.apply(&tool_update(
        "t1",
        json!({"content": [{"type": "content", "content": {"type": "text", "text": "ok"}}]}),
    ));
    assert_eq!(diffs_of(&t), want);
    t.apply(&tool_update("t1", json!({"content": []})));
    assert_eq!(diffs_of(&t), want);
}

#[test]
fn an_update_with_diff_blocks_replaces_the_diffs() {
    let mut t = folded(&[tool_call("t1", "edit", "in_progress"), diff_update("t1")]);
    t.apply(&tool_update(
        "t1",
        json!({"content": [{"type": "diff", "path": "b.rs", "newText": "x"}]}),
    ));

    assert_eq!(
        diffs_of(&t),
        vec![Diff {
            path: "b.rs".into(),
            old_text: None,
            new_text: "x".into()
        }]
    );
}

#[test]
fn a_re_sent_tool_call_merges_and_keeps_absent_output_and_diffs() {
    let mut t = folded(&[tool_call("t1", "edit", "in_progress"), diff_update("t1")]);
    t.apply(&tool_update("t1", json!({"rawOutput": "kept"})));
    let changes = t.apply(&update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "New", "status": "completed"})));

    assert_eq!(changes, vec![0]);
    assert_eq!(t.items.len(), 1);
    assert!(matches!(
        &t.items[0],
        SessionItem::Tool { title, output: Some(o), diffs, .. } if title == "New" && o == "kept" && diffs.len() == 1
    ));
}

#[test]
fn steer_taken_ignores_out_of_range_and_non_pending_indices() {
    let mut t = Transcript::default();
    t.push_user("sent".into(), 1, false);
    t.apply(&chunk("agent_message_chunk", "a"));

    assert!(t.steer_taken(99).is_empty());
    assert!(t.steer_taken(0).is_empty());
    assert!(t.steer_taken(1).is_empty());
    assert!(
        t.apply(&update(
            json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": u64::MAX})
        ))
        .is_empty()
    );
}

#[test]
fn malformed_updates_change_nothing_and_do_not_panic() {
    let mut t = Transcript::default();
    let bad = [
        json!(null),
        json!({"update": null}),
        json!({"update": "text"}),
        update(json!({"sessionUpdate": 7})),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": "plain"})),
        update(
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": 5}}),
        ),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": 12})),
        update(json!({"sessionUpdate": "tool_call_update"})),
        update(json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": "0"})),
        update(json!({"sessionUpdate": "error", "message": {"a": 1}})),
    ];
    for params in &bad {
        assert!(t.apply(params).is_empty(), "{params}");
    }

    assert!(t.items.is_empty());
    t.apply(&update(json!({"sessionUpdate": "plan", "entries": "nope"})));
    assert_eq!(t.items, vec![SessionItem::Plan { steps: vec![] }]);
}

#[test]
fn an_error_swallows_a_whitespace_only_agent_item_before_it() {
    let mut t = folded(&[chunk("agent_message_chunk", "  \n")]);
    t.apply(&update(
        json!({"sessionUpdate": "error", "message": "boom"}),
    ));

    assert_eq!(
        t.items,
        vec![SessionItem::Error {
            text: "boom".into()
        }]
    );
}

#[test]
fn a_real_error_after_a_blank_error_is_still_recorded() {
    let mut t = Transcript::default();
    t.push_error("  ".into());
    let changes = t.apply(&update(
        json!({"sessionUpdate": "error", "message": "boom"}),
    ));

    assert_eq!(changes, vec![1]);
    assert_eq!(
        t.items,
        vec![
            SessionItem::Error { text: "  ".into() },
            SessionItem::Error {
                text: "boom".into()
            }
        ]
    );
}

#[test]
fn dropping_marks_only_the_queued_prompts() {
    let mut t = Transcript::default();

    t.push_user("sent".into(), 1, false);
    t.push_user("queued".into(), 2, true);

    assert_eq!(t.drop_pending(), vec![1]);
    assert!(matches!(
        &t.items[0],
        SessionItem::User { dropped: false, .. }
    ));
    assert!(matches!(
        &t.items[1],
        SessionItem::User {
            pending: true,
            dropped: true,
            ..
        }
    ));
    assert!(t.drop_pending().is_empty());
}

#[test]
fn delivering_a_queued_prompt_stamps_its_delivery_time() {
    let mut t = Transcript::default();

    t.push_user("queued".into(), 2, true);

    assert_eq!(t.deliver(0, 9), vec![0]);
    assert!(matches!(
        &t.items[0],
        SessionItem::User {
            pending: false,
            at: 9,
            ..
        }
    ));
    assert!(
        t.deliver(0, 10).is_empty(),
        "only a pending prompt is delivered"
    );
}
