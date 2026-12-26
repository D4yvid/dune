//! `/init` runs that lose a session, finish together, or outlive the daemon.
#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use dune_proto::model::init::{InitPhase, SpecialistState};
use dune_proto::model::session::{Session, SessionState};
use dune_proto::{Command, Reply};
use support::init_env::*;
use support::sessions_env::{ask, transcript};
use support::worktree_env::{project, worktree};

#[tokio::test]
async fn a_deleted_specialist_counts_as_failed() {
    let (mut env, gate, _dir) = env_with_gate(plain_seed(&["architect", "quality"])).await;
    let alpha = project(&mut env.client, "alpha").await;

    init(
        &mut env.client,
        init_command(&alpha, DEFAULT_PROFILE, &[("architect", GATED)]),
    )
    .await;

    let run = run_until(&mut env.client, |run| {
        run.specialists
            .iter()
            .any(|s| s.role == "architect" && !s.session_id.is_empty())
    })
    .await;
    let architect = run.specialists[0].session_id.clone();
    let delete = Command::SessionDelete {
        session_id: architect,
    };

    assert_eq!(ask(&mut env.client, "delete", delete).await, Reply::Ok);

    let run = finished(&mut env.client).await;

    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(
        states(&run),
        [
            ("architect", SpecialistState::Failed),
            ("quality", SpecialistState::Merged)
        ]
    );
    assert!(
        run.specialists[0].note.contains("deleted"),
        "{:?}",
        run.specialists[0]
    );
    drop(gate);
}

#[tokio::test]
async fn two_specialists_ending_together_are_both_recorded() {
    let (mut env, gate, _dir) = env_with_gate(plain_seed(&["architect", "quality"])).await;
    let alpha = project(&mut env.client, "alpha").await;

    init(
        &mut env.client,
        init_command(
            &alpha,
            DEFAULT_PROFILE,
            &[("architect", GATED), ("quality", GATED)],
        ),
    )
    .await;
    run_until(&mut env.client, |run| {
        run.specialists.len() == 2 && run.specialists.iter().all(|s| !s.session_id.is_empty())
    })
    .await;

    // Both turns end within the same tenth of a second.
    std::fs::write(&gate, "").unwrap();

    let run = finished(&mut env.client).await;

    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(
        states(&run),
        [
            ("architect", SpecialistState::Merged),
            ("quality", SpecialistState::Merged)
        ]
    );
}

#[tokio::test]
async fn an_init_run_resumes_its_phase_after_a_restart() {
    let gate = tempfile::tempdir().unwrap();
    let seed = plain_seed(&["architect"]);
    let mut env = seeded_env(profiles(&gate.path().join("gate")), seed.clone()).await;
    let alpha = project(&mut env.client, "alpha").await;
    // A coordinator and a specialist (on the coordinator's branch), both idle: the state a
    // daemon that stopped between the specialist's turn end and its merge leaves.
    let coordinator = started_worktree(&mut env, &alpha, None, "coordinator").await;
    let branch = coordinator.branch.clone().unwrap();
    let specialist = started_worktree(&mut env, &alpha, Some(&branch), "specialist").await;
    let tree = worktree(&env, "alpha", &specialist.id);

    commit_file(&tree, "specialist.txt", "work");

    let parked = env.stop().await;
    let store = dune_store::Store::open(&parked.dir.path().join("dune.db")).unwrap();
    let row = dune_store::init_runs::InitRunRow {
        id: "i_crafted".to_owned(),
        project_id: alpha.clone(),
        coordinator_session: coordinator.id.clone(),
        phase: "specialists".to_owned(),
        specialists: format!(
            r#"[{{"role":"architect","session_id":"{}","state":"running","note":"because"}}]"#,
            specialist.id
        ),
        role_profiles: format!(r#"{{"architect":"{DEFAULT_PROFILE}"}}"#),
        note: String::new(),
        created_at: 1,
        updated_at: 1,
    };

    store
        .write(move |tx| dune_store::init_runs::insert_run(tx, &row))
        .await
        .unwrap();
    drop(store);

    let seeding = Seeding {
        inner: support::sessions_env::spawner(parked.root.path(), parked.state.path()),
        seed,
    };
    let mut env = parked.start_with(Arc::new(seeding)).await;
    // The run went on while no client was there: a client that resumes from the start of the
    // hub's ring sees it.
    let token = env.server.login("watcher").await;
    let mut watcher = env.server.ws(&token).await;

    watcher.resume(Some(0), Some(env.server.hub.run_id())).await;

    let run = finished(&mut watcher).await;

    assert_eq!(run.id, "i_crafted");
    assert_eq!(run.phase, InitPhase::Done);
    assert_eq!(states(&run), [("architect", SpecialistState::Merged)]);

    let tree = worktree(&env, "alpha", &coordinator.id);

    assert!(tree.join("specialist.txt").is_file());

    let prompts = user_texts(&transcript(&mut env.client, &coordinator.id).await);

    assert!(
        prompts.iter().any(|t| t.starts_with("# /init finish")),
        "{prompts:?}"
    );
    assert_eq!(
        support::sessions_env::listed(&mut env.client)
            .await
            .into_iter()
            .find(|s| s.id == coordinator.id)
            .unwrap()
            .state,
        SessionState::Idle
    );
}

async fn started_worktree(
    env: &mut support::sessions_env::Env,
    project: &str,
    base: Option<&str>,
    prompt: &str,
) -> Session {
    let command = support::worktree_env::worktree_start(Some(project), base, Some(prompt));
    let session = support::worktree_env::started(&mut env.client, command).await;

    support::sessions_env::turn_end(&mut env.client).await;
    support::sessions_env::state(&mut env.client, SessionState::Idle).await;

    session
}
