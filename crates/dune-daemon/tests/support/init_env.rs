//! Helpers for the `/init` tests: a spawner that seeds each new worktree, gated shell agents, and
//! waiting for a run to reach a state.
#![allow(dead_code, clippy::unwrap_used)]

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, MergeOutcome, SpawnFuture, Spawner, WorktreeHandle,
};
use dune_proto::model::init::{InitPhase, InitRun, SpecialistState};
use dune_proto::model::session::Session;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, Event, Reply};
use dune_store::profiles::ProfileRow;

use super::sessions_doubles::{END_TURN, shell_profile};
use super::sessions_env::{
    Env, FAKE, FAKE_NAME, ask, connect, fake_profile, listed, profile, spawner,
};
use super::worktree_env::git;
use super::{Setup, WsClient, start_in};

/// What a seeded worktree gets: called with its directory, its base branch and its session.
pub type SeedFn = Arc<dyn Fn(&Path, &str, &str) + Send + Sync>;

/// The direct spawner, which runs `seed` right after each worktree is made.
pub struct Seeding {
    pub inner: DirectSpawner,
    pub seed: SeedFn,
}

impl fmt::Debug for Seeding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seeding")
    }
}

impl Spawner for Seeding {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        self.inner.spawn_holder(request)
    }

    forward_base!();
    forward_close!();

    fn create_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
    ) -> SpawnFuture<'a, WorktreeHandle> {
        Box::pin(async move {
            let made = self.inner.create_worktree(project, session, base).await?;

            (self.seed)(&made.workdir, base, session);

            Ok(made)
        })
    }

    fn merge_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
        into: Option<&'a str>,
    ) -> SpawnFuture<'a, MergeOutcome> {
        self.inner.merge_worktree(project, session, base, into)
    }
}

/// The second echo profile, to tell `role_profiles` apart from the default.
pub const OTHER: &str = "e_00000000000000fb";
/// A shell agent that waits for a gate file, then ends its turn (and every later turn).
pub const GATED: &str = "e_00000000000000fc";
/// A shell agent that dies in its first turn.
pub const CRASHING: &str = "e_00000000000000fd";

fn renamed(id: &str, name: &str, base: ProfileRow) -> ProfileRow {
    ProfileRow {
        id: id.to_owned(),
        name: name.to_owned(),
        ..base
    }
}

/// The profiles every `/init` test has: the echo agent, another echo agent, a gated agent that
/// waits for `gate` in its first turn, and one that crashes.
pub fn profiles(gate: &Path) -> Vec<ProfileRow> {
    let wait = format!(
        "until [ -e '{}' ]; do sleep 0.1; done; {END_TURN}",
        gate.display()
    );
    let gated = shell_profile(&[&wait, END_TURN, END_TURN]);
    let crashing = shell_profile(&["exit 3"]);

    vec![
        fake_profile(),
        profile(OTHER, "other", &["dune", "acp", "fake"]),
        renamed(GATED, "gated", gated),
        renamed(CRASHING, "crashing", crashing),
    ]
}

/// A server whose spawner seeds each worktree with `seed`.
pub async fn seeded_env(profiles: Vec<ProfileRow>, seed: SeedFn) -> Env {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let seeding = Seeding {
        inner: spawner(root.path(), state.path()),
        seed,
    };
    let setup = Setup {
        spawner: Some(Arc::new(seeding)),
        profiles,
        ..Setup::default()
    };

    connect(
        start_in(tempfile::tempdir().unwrap(), setup).await,
        root,
        state,
    )
    .await
}

/// Writes `text` to `rel` in `dir` and commits it.
pub fn commit_file(dir: &Path, rel: &str, text: &str) {
    let file = dir.join(rel);

    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, text).unwrap();
    git(dir, &["add", rel]);
    git(dir, &["commit", "-q", "-m", &format!("seed {rel}")]);
}

/// A progress file naming `roles`, each with the reason `because`.
pub fn progress(roles: &[&str]) -> String {
    let mut text = String::from("# /init progress\n\n- [x] survey\n\n## Specialists\n\n");

    for role in roles {
        text.push_str(&format!("- {role}: because\n"));
    }

    text
}

/// A seed for the coordinator (its base is `main`) that lists `roles`; a specialist gets the
/// file `<session>.txt` of its own, so no two of them conflict.
pub fn plain_seed(roles: &'static [&'static str]) -> SeedFn {
    Arc::new(move |dir, base, session| {
        if base == "main" {
            commit_file(dir, ".dune/init-progress.md", &progress(roles));
        } else {
            commit_file(dir, &format!("{session}.txt"), session);
        }
    })
}

pub fn init_command(project: &str, profile: &str, roles: &[(&str, &str)]) -> Command {
    let role_profiles = (!roles.is_empty()).then(|| {
        roles
            .iter()
            .map(|(role, profile)| ((*role).to_owned(), (*profile).to_owned()))
            .collect()
    });

    Command::ProjectInit {
        project_id: project.to_owned(),
        profile_id: profile.to_owned(),
        role_profiles,
    }
}

/// Starts `/init`; the run id and the coordinator's session id.
pub async fn init(client: &mut WsClient, command: Command) -> (String, String) {
    match ask(client, "init", command).await {
        Reply::Init {
            run_id,
            coordinator_session,
        } => (run_id, coordinator_session),
        other => panic!("expected an init, got {other:?}"),
    }
}

/// Reads events until a run update matches `stop` (at most 60 s); that run.
pub async fn run_until(client: &mut WsClient, stop: impl Fn(&InitRun) -> bool) -> InitRun {
    let wait = async {
        loop {
            if let Event::InitUpdated { run } = client.next_envelope().await.event
                && stop(&run)
            {
                return run;
            }
        }
    };

    tokio::time::timeout(Duration::from_secs(60), wait)
        .await
        .expect("the run never reached the wanted state")
}

pub async fn finished(client: &mut WsClient) -> InitRun {
    run_until(client, |run| {
        matches!(run.phase, InitPhase::Done | InitPhase::Failed)
    })
    .await
}

/// The sessions whose title starts with `/init`, by title.
pub async fn init_sessions(client: &mut WsClient) -> Vec<Session> {
    let mut found: Vec<Session> = listed(client)
        .await
        .into_iter()
        .filter(|session| session.title.starts_with("/init"))
        .collect();

    found.sort_by(|a, b| a.title.cmp(&b.title));

    found
}

pub async fn titled(client: &mut WsClient, title: &str) -> Session {
    init_sessions(client)
        .await
        .into_iter()
        .find(|session| session.title == title)
        .unwrap_or_else(|| panic!("no session titled {title:?}"))
}

pub const DEFAULT_PROFILE: &str = FAKE;
pub const DEFAULT_NAME: &str = FAKE_NAME;

pub fn states(run: &InitRun) -> Vec<(&str, SpecialistState)> {
    run.specialists
        .iter()
        .map(|specialist| (specialist.role.as_str(), specialist.state))
        .collect()
}

pub fn user_texts(items: &[SessionItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            SessionItem::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub async fn env_with_gate(seed: SeedFn) -> (Env, std::path::PathBuf, tempfile::TempDir) {
    let gate = tempfile::tempdir().unwrap();
    let file = gate.path().join("gate");
    let env = seeded_env(profiles(&file), seed).await;

    (env, file, gate)
}

pub fn by_title<'a>(sessions: &'a [Session], title: &str) -> &'a Session {
    sessions
        .iter()
        .find(|session| session.title == title)
        .unwrap_or_else(|| panic!("no session titled {title:?} in {sessions:?}"))
}
