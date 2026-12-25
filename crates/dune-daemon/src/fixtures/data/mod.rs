//! Static data of the v9 scenario, split by area.

mod teams;
mod threads;
mod work;

use dune_proto::model::inbox::{InboxItem, InboxKind};
use dune_proto::model::machine::{Machine, MachineKind, MachineUsage};
use dune_proto::model::project::Project;
use dune_proto::model::team::{Agent, AgentStatus, Team};
use std::sync::Arc;

use super::Fixtures;

pub(super) const PROJECT: &str = "club-device";
pub(super) const WA_THREAD: &str = "thr-wa-login";
pub(super) const NGINX_THREAD: &str = "thr-nginx-rate-limit";
pub(super) const FUZZ_THREAD: &str = "thr-fuzz-adb";

/// 2026-12-24 16:21:00 UTC, the time of the first v9 message.
pub(super) const BASE_MS: u64 = 1_798_129_260_000;

pub(super) fn text(value: &str) -> String {
    value.to_owned()
}

pub(super) fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

/// Builds the whole scenario.
pub(super) fn v9() -> Fixtures {
    let (teams, agents) = teams::teams_and_agents();
    let (threads, messages) = threads::threads_and_messages();

    let inbox = inbox();

    Fixtures {
        projects: projects(&teams, &agents, &inbox),
        teams,
        agents,
        threads,
        messages,
        posted: Arc::default(),
        inbox,
        work_items: work::work_items(),
        machines: machines(),
    }
}

/// The projects, with their sidebar counters derived from the scenario: the
/// inbox items waiting on the owner and the agents whose status is `Working`.
fn projects(teams: &[Team], agents: &[Agent], inbox: &[InboxItem]) -> Vec<Project> {
    let working_in = |project: &str| {
        agents
            .iter()
            .filter(|a| a.status == AgentStatus::Working)
            .filter(|a| {
                teams
                    .iter()
                    .any(|t| t.id == a.team_id && t.project_id == project)
            })
            .count()
    };

    let project = |id: &str| Project {
        id: text(id),
        name: text(id),
        icon: None,
        pending_for_owner: count(inbox.iter().filter(|i| i.project_id == id).count()),
        agents_working: count(working_in(id)),
    };

    vec![project("club-device"), project("dune"), project("infra")]
}

/// Counters are tiny; saturate instead of casting.
fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn inbox() -> Vec<InboxItem> {
    let item =
        |id: &str, project: &str, kind, title: &str, summary: &str, thread: &str, msg| InboxItem {
            id: text(id),
            project_id: text(project),
            kind,
            title: text(title),
            summary: text(summary),
            thread_id: text(thread),
            message_id: text(msg),
            created_at: BASE_MS + 19 * 60_000,
        };

    vec![
        item(
            "inbox-001",
            PROJECT,
            InboxKind::Plan,
            "Plan v2 ready",
            "Pearl wants to start the WA login flow: 4 devs, Keystore for tokens, ~2 days.",
            WA_THREAD,
            "msg-006",
        ),
        item(
            "inbox-002",
            "infra",
            InboxKind::Deploy,
            "Deploy to prod",
            "Pearl wants to reload nginx on prod with the new rate-limit config.",
            NGINX_THREAD,
            "msg-008",
        ),
        item(
            "inbox-003",
            "dune",
            InboxKind::Merge,
            "Merge ready",
            "fuzz adb bridge: tests green, pentest 0 findings, improver 1 note.",
            FUZZ_THREAD,
            "msg-009",
        ),
    ]
}

fn machines() -> Vec<Machine> {
    let machine = |id: &str, kind, usage: Option<(f32, f32, f32)>, used_by: &[&str]| Machine {
        id: text(id),
        name: text(id),
        kind,
        online: true,
        version: match kind {
            MachineKind::Node => Some(text("0.1.0")),
            MachineKind::Ssh | MachineKind::Unknown => None,
        },
        usage: usage.map(|(cpu_pct, mem_pct, disk_pct)| MachineUsage {
            cpu_pct,
            mem_pct,
            disk_pct,
        }),
        used_by: names(used_by),
    };

    vec![
        machine(
            "build-box",
            MachineKind::Node,
            Some((72.0, 32.0, 28.0)),
            &["Mark", "Leo"],
        ),
        machine(
            "devbox",
            MachineKind::Node,
            Some((18.0, 47.0, 61.0)),
            &["Tony"],
        ),
        machine("mac", MachineKind::Node, None, &[]),
        machine("prod", MachineKind::Ssh, None, &[]),
    ]
}
