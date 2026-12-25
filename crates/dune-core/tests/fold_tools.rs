mod common;

use common::{chunk, folded, tool_call, tool_update, update};
use dune_core::transcript::Transcript;
use dune_proto::model::channel::ToolStatus;
use dune_proto::model::transcript::{Diff, PermissionOption, SessionItem, ToolKind};
use serde_json::json;

fn tool(t: &Transcript, index: usize) -> (&ToolKind, &ToolStatus, Option<&str>) {
    match &t.items[index] {
        SessionItem::Tool {
            tool_kind,
            status,
            output,
            ..
        } => (tool_kind, status, output.as_deref()),
        other => panic!("not a tool: {other:?}"),
    }
}

#[test]
fn tool_kinds_and_statuses_map_onto_the_proto_enums() {
    let cases = [
        ("read", "pending", ToolKind::Read, ToolStatus::Running),
        ("edit", "in_progress", ToolKind::Edit, ToolStatus::Running),
        ("delete", "completed", ToolKind::Delete, ToolStatus::Done),
        ("move", "failed", ToolKind::Move, ToolStatus::Failed),
        ("search", "completed", ToolKind::Search, ToolStatus::Done),
        ("execute", "completed", ToolKind::Execute, ToolStatus::Done),
        ("think", "completed", ToolKind::Think, ToolStatus::Done),
        ("fetch", "completed", ToolKind::Fetch, ToolStatus::Done),
        (
            "switch_mode",
            "completed",
            ToolKind::Other,
            ToolStatus::Done,
        ),
        ("weird", "weird", ToolKind::Other, ToolStatus::Running),
    ];
    for (kind, status, want_kind, want_status) in cases {
        let t = folded(&[tool_call("t1", kind, status)]);
        let (got_kind, got_status, _) = tool(&t, 0);

        assert_eq!(
            (*got_kind, *got_status),
            (want_kind, want_status),
            "{kind}/{status}"
        );
    }
}

#[test]
fn a_repeated_tool_call_upserts_by_id() {
    let mut t = folded(&[tool_call("t1", "read", "pending")]);
    let changes = t.apply(&tool_call("t1", "read", "completed"));

    assert_eq!(changes, vec![0]);
    assert_eq!(t.items.len(), 1);
    assert_eq!(*tool(&t, 0).1, ToolStatus::Done);
}

#[test]
fn a_tool_call_carries_its_command() {
    let t = folded(&[update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run",
        "kind": "execute", "rawInput": {"command": ["ls", "-la"]},
    }))]);

    assert!(matches!(&t.items[0], SessionItem::Tool { command: Some(c), .. } if c == "ls -la"));
}

#[test]
fn a_tool_update_patches_the_tool_with_that_id() {
    let mut t = folded(&[
        tool_call("t1", "execute", "in_progress"),
        chunk("agent_message_chunk", "x"),
        tool_call("t2", "read", "in_progress"),
    ]);
    let changes = t.apply(&tool_update(
        "t1",
        json!({
            "status": "completed",
            "content": [
                {"type": "content", "content": {"type": "text", "text": "done"}},
                {"type": "diff", "path": "a.rs", "oldText": "o", "newText": "n"},
            ],
        }),
    ));

    assert_eq!(changes, vec![0]);
    let want = Diff {
        path: "a.rs".into(),
        old_text: Some("o".into()),
        new_text: "n".into(),
    };
    assert!(
        matches!(&t.items[0], SessionItem::Tool { output: Some(o), diffs, .. } if o == "done" && diffs == &vec![want.clone()])
    );
    assert_eq!(*tool(&t, 0).1, ToolStatus::Done);
    assert_eq!(*tool(&t, 2).1, ToolStatus::Running);
}

#[test]
fn an_update_for_an_unknown_tool_changes_nothing() {
    let mut t = folded(&[tool_call("t1", "read", "pending")]);
    let before = t.items.clone();

    assert!(
        t.apply(&tool_update("nope", json!({"status": "completed"})))
            .is_empty()
    );
    assert_eq!(t.items, before);
}

#[test]
fn tool_output_keeps_the_last_16_kib_on_a_char_boundary() {
    let big = "é".repeat(10_000);
    let t = folded(&[
        tool_call("t1", "execute", "in_progress"),
        tool_update("t1", json!({"rawOutput": big})),
    ]);
    let (_, _, out) = tool(&t, 0);
    let out = out.unwrap_or_default();

    assert!(out.len() <= 16 * 1024);
    assert!(out.len() > 16 * 1024 - 4);
    assert!(out.chars().all(|c| c == 'é'));
}

#[test]
fn end_turn_pushes_a_turn_end_and_settles_running_tools() {
    let mut t = folded(&[
        tool_call("t1", "read", "in_progress"),
        tool_call("t2", "read", "failed"),
    ]);
    let changes = t.end_turn(&json!({"stopReason": "end_turn"}), 12);

    assert_eq!(changes, vec![0, 2]);
    assert_eq!(*tool(&t, 0).1, ToolStatus::Done);
    assert_eq!(*tool(&t, 1).1, ToolStatus::Failed);
    assert_eq!(
        t.items[2],
        SessionItem::TurnEnd {
            stop_reason: "end_turn".into(),
            secs: 12
        }
    );
}

#[test]
fn a_cancelled_turn_fails_its_running_tools() {
    let mut t = folded(&[tool_call("t1", "read", "in_progress")]);
    t.end_turn(&json!({"stopReason": "cancelled"}), 1);

    assert_eq!(*tool(&t, 0).1, ToolStatus::Failed);
}

#[test]
fn end_turn_leaves_tools_of_earlier_turns_alone() {
    let mut t = folded(&[tool_call("t1", "read", "in_progress")]);
    t.end_turn(&json!({"stopReason": "cancelled"}), 1);
    t.apply(&tool_update("t1", json!({"status": "in_progress"})));
    let changes = t.end_turn(&json!({"stopReason": "end_turn"}), 1);

    assert_eq!(changes, vec![2]);
    assert_eq!(*tool(&t, 0).1, ToolStatus::Running);
}

fn permission_params() -> serde_json::Value {
    json!({"sessionId": "s1", "toolCall": {"toolCallId": "t1", "title": "Run rm"}, "options": [
        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
        {"optionId": "deny", "name": "Deny", "kind": "reject_once"},
    ]})
}

#[test]
fn a_permission_request_is_stored_with_its_json_id_and_options() {
    let mut t = Transcript::default();
    let changes = t.push_permission(&json!(7), &permission_params());

    assert_eq!(changes, vec![0]);
    let options = vec![
        PermissionOption {
            id: "allow".into(),
            name: "Allow".into(),
            kind: "allow_once".into(),
        },
        PermissionOption {
            id: "deny".into(),
            name: "Deny".into(),
            kind: "reject_once".into(),
        },
    ];
    let want = SessionItem::Permission {
        request_id: "7".into(),
        title: "Run rm".into(),
        options,
        answer: None,
        expired: false,
    };

    assert_eq!(t.items[0], want);
}

#[test]
fn answering_a_permission_records_the_option() {
    let mut t = Transcript::default();
    t.push_permission(&json!("abc"), &permission_params());

    assert_eq!(t.answer_permission("\"abc\"", "deny"), vec![0]);
    assert!(matches!(&t.items[0], SessionItem::Permission { answer: Some(a), .. } if a == "deny"));
    assert!(t.answer_permission("missing", "deny").is_empty());
}

#[test]
fn expiring_marks_only_the_unanswered_permissions() {
    let mut t = Transcript::default();
    let ask = json!({"toolCall": {"title": "Run rm"}, "options": []});

    t.push_permission(&json!(1), &ask);
    t.push_permission(&json!(2), &ask);
    t.answer_permission("1", "allow");

    assert_eq!(t.expire_permissions(), vec![1]);
    assert!(matches!(
        &t.items[0],
        SessionItem::Permission { expired: false, .. }
    ));
    assert!(matches!(
        &t.items[1],
        SessionItem::Permission {
            expired: true,
            answer: None,
            ..
        }
    ));
    assert!(t.expire_permissions().is_empty());
}

#[test]
fn a_request_sent_again_with_the_same_id_supersedes_the_open_one() {
    let mut t = Transcript::default();
    let ask = json!({"toolCall": {"title": "Run rm"}, "options": []});

    t.push_permission(&json!(1), &ask);
    t.push_permission(&json!(2), &ask);

    assert_eq!(t.push_permission(&json!(1), &ask), vec![0, 2]);
    assert!(matches!(
        &t.items[0],
        SessionItem::Permission { expired: true, .. }
    ));
    assert!(matches!(
        &t.items[1],
        SessionItem::Permission { expired: false, .. }
    ));
    assert!(matches!(
        &t.items[2],
        SessionItem::Permission { expired: false, .. }
    ));
}
