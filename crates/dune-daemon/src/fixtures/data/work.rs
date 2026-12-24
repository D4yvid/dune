use dune_proto::model::work_item::{WorkItem, WorkItemKind, WorkItemState};

use super::{PROJECT, WA_THREAD, names, text};

#[allow(clippy::too_many_arguments)]
fn item(
    n: u32,
    title: &str,
    kind: WorkItemKind,
    state: WorkItemState,
    assignee: Option<&str>,
    team: &str,
    depends_on: &[&str],
    priority: u8,
) -> WorkItem {
    WorkItem {
        id: format!("wi-{n:03}"),
        project_id: text(PROJECT),
        title: text(title),
        kind,
        state,
        priority,
        severity: None,
        creator: text("Pearl"),
        assignee: assignee.map(text),
        team_id: Some(text(team)),
        depends_on: names(depends_on),
        thread_id: Some(text(WA_THREAD)),
    }
}

/// The work of the WA login flow, one item per state.
pub(super) fn work_items() -> Vec<WorkItem> {
    use WorkItemKind::{Chore, Feature, Task};
    use WorkItemState::{Backlog, Blocked, Done, InProgress, Ready, Review};

    vec![
        item(
            1,
            "Map the login classes",
            Task,
            Done,
            Some("Tony"),
            "team-reverse",
            &[],
            1,
        ),
        item(
            2,
            "Store tokens in Android Keystore",
            Feature,
            InProgress,
            Some("Mark"),
            "team-development",
            &["wi-001"],
            1,
        ),
        item(
            3,
            "Build the fuzz harness",
            Task,
            Ready,
            Some("Leo"),
            "team-development",
            &["wi-001"],
            2,
        ),
        item(
            4,
            "Review the token storage change",
            Task,
            Review,
            Some("John"),
            "team-quality",
            &["wi-002"],
            2,
        ),
        item(
            5,
            "Pentest the login flow",
            Task,
            Backlog,
            None,
            "team-security",
            &["wi-002"],
            3,
        ),
        item(
            6,
            "Write the pairing screen copy",
            Chore,
            Blocked,
            Some("Hugo"),
            "team-development",
            &["wi-002"],
            4,
        ),
    ]
}
