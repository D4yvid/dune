use dune_proto::model::work_item::{WorkItem, WorkItemKind, WorkItemState};

use super::{PROJECT, WA_THREAD, names, text};

/// Builder for one work item; the fields every item shares are preset.
struct Item(WorkItem);

impl Item {
    fn new(n: u32, title: &str, kind: WorkItemKind, state: WorkItemState, priority: u8) -> Self {
        Self(WorkItem {
            id: format!("wi-{n:03}"),
            project_id: text(PROJECT),
            title: text(title),
            kind,
            state,
            priority,
            severity: None,
            creator: text("Pearl"),
            assignee: None,
            team_id: None,
            depends_on: Vec::new(),
            thread_id: Some(text(WA_THREAD)),
        })
    }

    fn by(mut self, assignee: &str, team: &str) -> Self {
        self.0.assignee = Some(text(assignee));
        self.0.team_id = Some(text(team));

        self
    }

    fn team(mut self, team: &str) -> Self {
        self.0.team_id = Some(text(team));

        self
    }

    fn after(mut self, depends_on: &[&str]) -> Self {
        self.0.depends_on = names(depends_on);

        self
    }
}

/// The work of the WA login flow, one item per state.
pub(super) fn work_items() -> Vec<WorkItem> {
    use WorkItemKind::{Chore, Feature, Task};
    use WorkItemState::{Backlog, Blocked, Done, InProgress, Ready, Review};

    let items = [
        Item::new(1, "Map the login classes", Task, Done, 1).by("Tony", "team-reverse"),
        Item::new(
            2,
            "Store tokens in Android Keystore",
            Feature,
            InProgress,
            1,
        )
        .by("Mark", "team-development")
        .after(&["wi-001"]),
        Item::new(3, "Build the fuzz harness", Task, Ready, 2)
            .by("Leo", "team-development")
            .after(&["wi-001"]),
        Item::new(4, "Review the token storage change", Task, Review, 2)
            .by("John", "team-quality")
            .after(&["wi-002"]),
        Item::new(5, "Pentest the login flow", Task, Backlog, 3)
            .team("team-security")
            .after(&["wi-002"]),
        Item::new(6, "Write the pairing screen copy", Chore, Blocked, 4)
            .by("Hugo", "team-development")
            .after(&["wi-002"]),
    ];

    items.into_iter().map(|item| item.0).collect()
}
