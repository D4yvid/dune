//! `/init`: the commands, the briefs, and the specialists list.
#![allow(clippy::unwrap_used)]

mod support;

use dune_daemon::agents::init::{CATALOG, DEFAULT_ROLES, briefs, parse_specialists};
use dune_proto::model::init::InitPhase;
use dune_proto::model::session::WorkMode;
use dune_proto::{Command, ErrorCode, Reply};
use support::init_env::*;
use support::sessions_env::{agent_texts, ask, refused, transcript};
use support::worktree_env::project;

fn first_line(brief: &str) -> &str {
    brief.lines().next().unwrap()
}

#[test]
fn the_briefs_name_their_outputs() {
    let expected: &[(&str, &[&str])] = &[
        (
            briefs::COORDINATOR,
            &[
                ".dune/init-progress.md",
                "{ pkgs }:",
                "env_build",
                "[tasks.verify]",
                "## Specialists",
                "kept in place",
            ],
        ),
        (
            briefs::DESIGNER,
            &[
                "docs/design/style.md",
                "components.md",
                "patterns.md",
                ".dune/rules.d/design.md",
            ],
        ),
        (
            briefs::ARCHITECT,
            &[
                "Status: reconstructed by /init",
                "docs/state-machines/",
                "docs/dependencies/",
                ".dune/rules.d/architecture.md",
            ],
        ),
        (
            briefs::QUALITY,
            &["docs/quality/testing.md", ".dune/rules.d/quality.md"],
        ),
        (
            briefs::SECURITY,
            &["docs/security/surface.md", ".dune/rules.d/security.md"],
        ),
        (briefs::DEVELOPER, &[".dune/rules.d/development.md"]),
        (
            briefs::FINISH,
            &[
                ".dune/rules.d/",
                "docs/logbook/",
                "Found",
                "Added",
                "Could not resolve",
            ],
        ),
    ];

    for (brief, words) in expected {
        for word in *words {
            assert!(brief.contains(word), "{} lacks {word:?}", first_line(brief));
        }

        assert!(brief.contains("never delete"), "{}", first_line(brief));
        assert!(brief.contains("Agent-used:"), "{}", first_line(brief));
        assert!(brief.len() < 4_000, "{} is too long", first_line(brief));
    }
}

#[test]
fn every_catalog_role_has_a_brief() {
    for role in CATALOG {
        assert!(briefs::for_role(role).is_some(), "{role}");
    }

    assert!(briefs::for_role("wizard").is_none());
}

#[test]
fn the_specialists_list_is_parsed_and_unknown_roles_are_dropped() {
    let text = "# progress\n\n## Specialists\n\n- quality: tests matter\n* Architect: layers\n\
                - wizard: casts spells\n- quality: again\n- designer\n\n## Later\n- security: no\n";
    let parsed = parse_specialists(text).unwrap();
    let roles: Vec<(&str, &str)> = parsed
        .roles
        .iter()
        .map(|pick| (pick.role, pick.reason.as_str()))
        .collect();

    // Catalog order, the first reason of a duplicate, nothing after the next heading.
    assert_eq!(
        roles,
        [
            ("architect", "layers"),
            ("designer", ""),
            ("quality", "tests matter")
        ]
    );
    assert_eq!(parsed.notes.len(), 2, "{:?}", parsed.notes);
    assert!(parsed.notes[0].contains("wizard"));
    assert!(parsed.notes[1].contains("quality"));
}

#[test]
fn no_section_means_no_list_and_a_section_without_a_valid_role_means_the_default() {
    assert!(parse_specialists("# progress\n- architect: not in the section\n").is_none());

    let parsed = parse_specialists("## Specialists\n- wizard: x\n").unwrap();
    let roles: Vec<&str> = parsed.roles.iter().map(|pick| pick.role).collect();

    assert_eq!(roles, DEFAULT_ROLES);
    assert!(parsed.notes.iter().any(|note| note.contains("default")));
}

#[tokio::test]
async fn project_init_starts_the_coordinator_in_a_worktree_titled_init() {
    let gate = tempfile::tempdir().unwrap();
    let mut env = seeded_env(profiles(&gate.path().join("gate")), plain_seed(&[])).await;
    let alpha = project(&mut env.client, "alpha").await;
    let (run_id, coordinator) =
        init(&mut env.client, init_command(&alpha, DEFAULT_PROFILE, &[])).await;

    assert!(!run_id.is_empty());

    let session = titled(&mut env.client, "/init").await;

    assert_eq!(session.id, coordinator);
    assert_eq!(session.mode, WorkMode::Worktree);
    assert_eq!(session.base.as_deref(), Some("main"));
    assert_eq!(session.project_id.as_deref(), Some(alpha.as_str()));

    let said = agent_texts(&transcript(&mut env.client, &coordinator).await);
    // The first prompt carries the harness rule before the brief.
    let first = first_line(briefs::COORDINATOR);

    assert!(
        said.iter()
            .any(|text| text.starts_with("echo: ") && text.contains(first)),
        "{said:?}"
    );
    assert_eq!(finished(&mut env.client).await.phase, InitPhase::Done);
}

#[tokio::test]
async fn creating_a_project_with_an_init_profile_runs_init() {
    let gate = tempfile::tempdir().unwrap();
    let mut env = seeded_env(profiles(&gate.path().join("gate")), plain_seed(&[])).await;
    let command = Command::ProjectCreate {
        name: "alpha".to_owned(),
        init_profile_id: Some(DEFAULT_PROFILE.to_owned()),
    };

    let project = match ask(&mut env.client, "create", command).await {
        Reply::Project { project } => project,
        other => panic!("expected a project, got {other:?}"),
    };

    let run = finished(&mut env.client).await;

    assert_eq!(run.project_id, project.id);
    assert_eq!(run.phase, InitPhase::Done);
    assert!(!init_sessions(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn init_on_an_unknown_project_profile_or_role_is_a_bad_request() {
    let gate = tempfile::tempdir().unwrap();
    let mut env = seeded_env(profiles(&gate.path().join("gate")), plain_seed(&[])).await;
    let alpha = project(&mut env.client, "alpha").await;
    let bad = [
        init_command("nope", DEFAULT_PROFILE, &[]),
        init_command(&alpha, "nope", &[]),
        init_command(&alpha, DEFAULT_PROFILE, &[("wizard", DEFAULT_PROFILE)]),
        init_command(&alpha, DEFAULT_PROFILE, &[("designer", "nope")]),
    ];

    for command in bad {
        let (code, message) = refused(&mut env.client, command).await;

        assert_eq!(code, ErrorCode::BadRequest, "{message}");
    }

    assert!(init_sessions(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_second_init_while_one_runs_is_a_conflict() {
    let gate = tempfile::tempdir().unwrap();
    let gate_file = gate.path().join("gate");
    let mut env = seeded_env(profiles(&gate_file), plain_seed(&[])).await;
    let alpha = project(&mut env.client, "alpha").await;

    init(&mut env.client, init_command(&alpha, GATED, &[])).await;

    let (code, message) = refused(&mut env.client, init_command(&alpha, GATED, &[])).await;

    assert_eq!(code, ErrorCode::Conflict, "{message}");

    // Once the run is over, another may start.
    std::fs::write(&gate_file, "").unwrap();
    finished(&mut env.client).await;
    init(&mut env.client, init_command(&alpha, DEFAULT_PROFILE, &[])).await;
}
