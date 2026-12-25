use dune_proto::model::team::{Agent, AgentStatus, Team};

use super::{PROJECT, text};

struct Spec {
    team: &'static str,
    name: &'static str,
    role: &'static str,
    status: AgentStatus,
    activity: Option<&'static str>,
    machine: Option<&'static str>,
}

const fn spec(team: &'static str, name: &'static str, role: &'static str) -> Spec {
    Spec {
        team,
        name,
        role,
        status: AgentStatus::Idle,
        activity: None,
        machine: None,
    }
}

const fn working(mut base: Spec, activity: &'static str, machine: &'static str) -> Spec {
    base.status = AgentStatus::Working;
    base.activity = Some(activity);
    base.machine = Some(machine);
    base
}

fn specs() -> Vec<Spec> {
    let mut pearl = spec("team-leadership", "Pearl", "Lead");

    pearl.status = AgentStatus::WaitingOwner;
    pearl.activity = Some("waiting on you");

    let mut agents = vec![
        pearl,
        spec("team-leadership", "CEO", "CEO"),
        spec("team-architecture", "CTO", "CTO"),
        spec("team-architecture", "Saul", "Architect"),
        working(
            spec("team-development", "Mark", "Developer"),
            "build",
            "build-box",
        ),
        working(
            spec("team-development", "Leo", "Developer"),
            "fuzz 3/12",
            "build-box",
        ),
        spec("team-development", "Owen", "Developer"),
        spec("team-development", "Hugo", "Developer"),
        spec("team-quality", "John", "QA"),
        working(
            spec("team-reverse", "Tony", "Reverse engineer"),
            "explore LoginManager",
            "devbox",
        ),
    ];

    for name in ["Pentest1", "Pentest2", "Pentest3", "Pentest4"] {
        let mut agent = spec("team-security", name, "Pentester");

        agent.activity = Some("after merge-ready");
        agents.push(agent);
    }

    agents
}

fn team(id: &str, name: &str, icon: &str, lead: &str, all: &[Agent]) -> Team {
    Team {
        id: text(id),
        project_id: text(PROJECT),
        name: text(name),
        icon: text(icon),
        lead: text(lead),
        members: all
            .iter()
            .filter(|a| a.team_id == id)
            .map(|a| a.name.clone())
            .collect(),
    }
}

pub(super) fn teams_and_agents() -> (Vec<Team>, Vec<Agent>) {
    let agents: Vec<Agent> = specs()
        .into_iter()
        .map(|s| Agent {
            name: text(s.name),
            team_id: text(s.team),
            role: text(s.role),
            engine: text("claude"),
            model: text(if s.role == "Lead" { "opus" } else { "sonnet" }),
            status: s.status,
            activity: s.activity.map(text),
            machine: s.machine.map(text),
            picture: None,
            memory_lessons: 12,
        })
        .collect();

    let teams = vec![
        team("team-leadership", "Leadership", "crown", "Pearl", &agents),
        team(
            "team-architecture",
            "Architecture",
            "compass",
            "CTO",
            &agents,
        ),
        team("team-development", "Development", "code", "Mark", &agents),
        team("team-quality", "Quality", "check", "John", &agents),
        team(
            "team-reverse",
            "Reverse Engineering",
            "search",
            "Tony",
            &agents,
        ),
        team("team-security", "Security", "shield", "Pentest1", &agents),
    ];

    (teams, agents)
}
