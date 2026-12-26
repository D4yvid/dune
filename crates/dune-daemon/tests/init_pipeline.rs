//! The `/init` phase machine, with fake agents.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use dune_proto::model::init::{InitPhase, SpecialistState};
use support::init_env::*;
use support::sessions_env::Env;
use support::sessions_env::transcript;
use support::worktree_env::{git, project, worktree};

/// `/init` on a new project `alpha` with the echo agent, until the run is over.
async fn run_to_the_end(
    seed: SeedFn,
) -> (
    Env,
    tempfile::TempDir,
    dune_proto::model::init::InitRun,
    String,
) {
    let (mut env, _file, gate) = env_with_gate(seed).await;
    let alpha = project(&mut env.client, "alpha").await;
    let (_, coordinator) = init(&mut env.client, init_command(&alpha, DEFAULT_PROFILE, &[])).await;
    let run = finished(&mut env.client).await;

    (env, gate, run, coordinator)
}

#[tokio::test]
async fn the_listed_specialists_start_on_the_coordinators_branch() {
    let (mut env, _file, _gate) = env_with_gate(plain_seed(&["architect", "designer"])).await;
    let alpha = project(&mut env.client, "alpha").await;

    init(&mut env.client, init_command(&alpha, DEFAULT_PROFILE, &[])).await;

    let run = run_until(&mut env.client, |run| {
        run.phase == InitPhase::Specialists
            && run.specialists.iter().all(|s| !s.session_id.is_empty())
    })
    .await;

    assert_eq!(
        states(&run)
            .iter()
            .map(|(role, _)| *role)
            .collect::<Vec<_>>(),
        ["architect", "designer"]
    );
    assert_eq!(run.specialists[0].note, "because");

    let sessions = init_sessions(&mut env.client).await;
    let coordinator = by_title(&sessions, "/init");

    for role in ["architect", "designer"] {
        let session = by_title(&sessions, &format!("/init {role}"));

        assert_eq!(session.base, coordinator.branch);
        assert_eq!(session.mode, dune_proto::model::session::WorkMode::Worktree);
    }

    assert!(sessions.iter().all(|s| s.title != "/init quality"));
    finished(&mut env.client).await;
}

#[tokio::test]
async fn no_specialists_section_uses_the_default_list() {
    let seed: SeedFn = Arc::new(|dir, base, session| {
        if base != "main" {
            commit_file(dir, &format!("{session}.txt"), session);
        }
    });
    let (_env, _gate, run, _) = run_to_the_end(seed).await;

    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(
        states(&run),
        [
            ("architect", SpecialistState::Merged),
            ("quality", SpecialistState::Merged),
            ("developer", SpecialistState::Merged)
        ]
    );
}

#[tokio::test]
async fn finished_specialists_are_merged_and_the_coordinator_is_prompted_to_finish() {
    let (mut env, _gate, run, coordinator) =
        run_to_the_end(plain_seed(&["architect", "quality"])).await;

    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(
        states(&run),
        [
            ("architect", SpecialistState::Merged),
            ("quality", SpecialistState::Merged)
        ]
    );

    let prompts = user_texts(&transcript(&mut env.client, &coordinator).await);
    let finish = prompts
        .iter()
        .find(|text| text.starts_with("# /init finish"))
        .unwrap_or_else(|| panic!("no finish prompt in {prompts:?}"));

    assert!(finish.contains("architect: merged"), "{finish}");
    assert!(finish.contains("quality: merged"), "{finish}");

    // Both branches are in the coordinator's worktree.
    let tree = worktree(&env, "alpha", &coordinator);
    let files = git(&tree, &["ls-files"]);

    for role in ["architect", "quality"] {
        let session = init_sessions(&mut env.client)
            .await
            .into_iter()
            .find(|s| s.title == format!("/init {role}"))
            .unwrap();

        assert!(files.contains(&format!("{}.txt", session.id)), "{files}");
    }
}

#[tokio::test]
async fn a_failed_or_conflicting_specialist_is_reported_and_not_merged() {
    // Every specialist adds `shared.txt` with its own text: the second to merge conflicts.
    let seed: SeedFn = Arc::new(|dir, base, session| {
        if base == "main" {
            commit_file(
                dir,
                ".dune/init-progress.md",
                &progress(&["architect", "quality", "developer"]),
            );
        } else {
            commit_file(dir, "shared.txt", session);
        }
    });
    let (mut env, _file, _gate) = env_with_gate(seed).await;
    let alpha = project(&mut env.client, "alpha").await;
    let (_, coordinator) = init(
        &mut env.client,
        init_command(&alpha, DEFAULT_PROFILE, &[("developer", CRASHING)]),
    )
    .await;
    let run = finished(&mut env.client).await;

    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(
        states(&run),
        [
            ("architect", SpecialistState::Merged),
            ("quality", SpecialistState::Conflict),
            ("developer", SpecialistState::Failed)
        ]
    );
    assert!(
        run.specialists[1].note.contains("shared.txt"),
        "{:?}",
        run.specialists[1]
    );
    assert!(!run.specialists[2].note.is_empty());

    // Only the architect's file reached the coordinator's branch.
    let sessions = init_sessions(&mut env.client).await;
    let architect = by_title(&sessions, "/init architect");
    let tree = worktree(&env, "alpha", &coordinator);

    assert_eq!(
        std::fs::read_to_string(tree.join("shared.txt")).unwrap(),
        architect.id
    );

    // The conflicting branch is kept, and the finish prompt says what went wrong.
    let quality = by_title(&sessions, "/init quality");

    assert!(
        !git(
            &env.root.path().join("alpha"),
            &["branch", "--list", &format!("dune/{}", quality.id)]
        )
        .is_empty()
    );

    let prompts = user_texts(&transcript(&mut env.client, &coordinator).await);
    let finish = prompts
        .iter()
        .find(|t| t.starts_with("# /init finish"))
        .unwrap();

    assert!(finish.contains("quality: conflict"), "{finish}");
    assert!(finish.contains("developer: failed"), "{finish}");
}

#[tokio::test]
async fn role_profiles_override_the_profile_per_role() {
    let (mut env, _file, _gate) = env_with_gate(plain_seed(&["architect", "quality"])).await;
    let alpha = project(&mut env.client, "alpha").await;

    init(
        &mut env.client,
        init_command(&alpha, DEFAULT_PROFILE, &[("architect", OTHER)]),
    )
    .await;
    finished(&mut env.client).await;

    let sessions = init_sessions(&mut env.client).await;

    assert_eq!(by_title(&sessions, "/init").profile_id, DEFAULT_PROFILE);
    assert_eq!(by_title(&sessions, "/init architect").profile_id, OTHER);
    assert_eq!(
        by_title(&sessions, "/init quality").profile_id,
        DEFAULT_PROFILE
    );
}
