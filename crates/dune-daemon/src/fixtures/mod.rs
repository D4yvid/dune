//! Fixtures mode: a fake but live scenario served over the real protocol,
//! so the frontend can be built before agents exist.

mod data;
mod script;

use std::sync::{Arc, Mutex, PoisonError};

use dune_proto::model::channel::{Message, Thread};
use dune_proto::model::inbox::InboxItem;
use dune_proto::model::machine::Machine;
use dune_proto::model::project::Project;
use dune_proto::model::team::{Agent, Team};
use dune_proto::model::work_item::WorkItem;
use dune_proto::{Command, Reply};

pub use script::spawn_script;

/// How many script-posted messages are kept per thread.
const POSTED_PER_THREAD: usize = 200;

/// The static part of the scenario of `docs/design/reference/main-screen-v9.html`.
#[derive(Debug, Clone)]
pub struct Fixtures {
    projects: Vec<Project>,
    teams: Vec<Team>,
    agents: Vec<Agent>,
    threads: Vec<Thread>,
    /// Every thread's messages, oldest first within each thread.
    messages: Vec<Message>,
    /// Messages the script posted, shared by every clone so `thread.messages`
    /// returns them; bounded to the last `POSTED_PER_THREAD` per thread.
    posted: Arc<Mutex<Vec<Message>>>,
    inbox: Vec<InboxItem>,
    work_items: Vec<WorkItem>,
    machines: Vec<Machine>,
}

impl Fixtures {
    /// The v9 main-screen scenario.
    #[must_use]
    pub fn v9() -> Fixtures {
        data::v9()
    }

    /// Answers a list or messages command; `None` for any other command.
    #[must_use]
    pub fn reply(&self, command: &Command) -> Option<Reply> {
        let reply = match command {
            Command::ProjectList => Reply::ProjectList {
                projects: self.projects.clone(),
            },
            Command::TeamList { project_id } => self.team_list(project_id),
            Command::ThreadList { project_id } => Reply::ThreadList {
                threads: in_project(&self.threads, |t| &t.project_id, project_id),
            },
            Command::ThreadMessages {
                thread_id,
                before,
                limit,
            } => self.thread_messages(thread_id, before.as_deref(), *limit),
            Command::InboxList => Reply::InboxList {
                items: self.inbox.clone(),
            },
            Command::WorkItemList { project_id } => Reply::WorkItemList {
                items: in_project(&self.work_items, |w| &w.project_id, project_id),
            },
            Command::MachineList => Reply::MachineList {
                machines: self.machines.clone(),
            },
            _ => return None,
        };

        Some(reply)
    }

    fn team_list(&self, project_id: &str) -> Reply {
        let teams = in_project(&self.teams, |t| &t.project_id, project_id);
        let agents = self
            .agents
            .iter()
            .filter(|a| teams.iter().any(|t| t.id == a.team_id))
            .cloned()
            .collect();

        Reply::TeamList { teams, agents }
    }

    /// The newest `limit` messages strictly older than `before`, oldest first.
    fn thread_messages(&self, thread_id: &str, before: Option<&str>, limit: u32) -> Reply {
        let posted = self.posted.lock().unwrap_or_else(PoisonError::into_inner);
        let thread: Vec<&Message> = self
            .messages
            .iter()
            .chain(posted.iter())
            .filter(|m| m.thread_id == thread_id)
            .collect();

        let end = match before {
            None => thread.len(),
            Some(id) => thread.iter().position(|m| m.id == id).unwrap_or(0),
        };

        let wanted = usize::try_from(limit).unwrap_or(usize::MAX);
        let start = end.saturating_sub(wanted);
        let messages = thread
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .map(|m| (*m).clone())
            .collect();

        Reply::ThreadMessages {
            messages,
            has_more: start > 0,
        }
    }

    pub(crate) fn agent(&self, name: &str) -> Option<&Agent> {
        self.agents.iter().find(|a| a.name == name)
    }

    pub(crate) fn machine(&self, id: &str) -> Option<&Machine> {
        self.machines.iter().find(|m| m.id == id)
    }

    pub(crate) fn work_item(&self, id: &str) -> Option<&WorkItem> {
        self.work_items.iter().find(|w| w.id == id)
    }

    /// Id number for the first message the script posts.
    pub(crate) fn next_message_number(&self) -> usize {
        self.messages.len() + 1
    }

    /// Keeps a message the script posted so later `thread.messages` include it.
    pub(crate) fn record(&self, message: Message) {
        let mut posted = self.posted.lock().unwrap_or_else(PoisonError::into_inner);
        let in_thread = posted
            .iter()
            .filter(|m| m.thread_id == message.thread_id)
            .count();

        if in_thread >= POSTED_PER_THREAD
            && let Some(oldest) = posted.iter().position(|m| m.thread_id == message.thread_id)
        {
            posted.remove(oldest);
        }

        posted.push(message);
    }

    pub(crate) fn wa_thread_id(&self) -> &'static str {
        data::WA_THREAD
    }
}

fn in_project<T: Clone>(items: &[T], project: impl Fn(&T) -> &String, wanted: &str) -> Vec<T> {
    items
        .iter()
        .filter(|item| project(item) == wanted)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(thread: &str, n: usize) -> Message {
        Message {
            id: format!("p-{n}"),
            thread_id: thread.to_owned(),
            author: "Mark".to_owned(),
            at: 0,
            parts: Vec::new(),
            seen_by: Vec::new(),
        }
    }

    #[test]
    fn posted_messages_are_bounded_per_thread() {
        let fixtures = Fixtures::v9();

        for n in 0..POSTED_PER_THREAD + 5 {
            fixtures.record(message("thr-wa-login", n));
        }

        fixtures.record(message("thr-other", 0));

        let posted = fixtures.posted.lock().unwrap();
        let wa: Vec<&Message> = posted
            .iter()
            .filter(|m| m.thread_id == "thr-wa-login")
            .collect();

        assert_eq!(wa.len(), POSTED_PER_THREAD);
        assert_eq!(wa[0].id, "p-5");
        assert_eq!(
            posted.iter().filter(|m| m.thread_id == "thr-other").count(),
            1
        );
    }
}
