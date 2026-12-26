//! The guard scenarios of the launcher, run through the direct spawner's [`DirectGit`]: a
//! worktree create and a merge on host paths run none of the programs the repo configures.

use std::path::Path;

use dune_launcher::guard_check::{Scene, git};
use dune_launcher::worktrees::BoxFuture;

use super::direct_git::DirectGit;

const S1: &str = "s_0000000000000001";

/// `scenario` on the project `alpha` (a first commit on `main`) under a fresh projects root.
async fn scene_test(scenario: for<'s> fn(&'s Scene<'s>) -> BoxFuture<'s, ()>) {
    let dir = tempfile::tempdir().unwrap();
    let (root, markers) = (dir.path().join("root"), dir.path().join("markers"));
    let project = root.join("alpha");

    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&markers).unwrap();
    git(&project, &["init", "--quiet", "-b", "main"]);
    git(
        &project,
        &["commit", "--quiet", "--allow-empty", "-m", "first"],
    );

    let run = DirectGit::new("git".as_ref(), &root, "alpha").unwrap();
    let tree = run.paths().worktree(S1);
    let scene = Scene {
        run: &run,
        paths: run.paths(),
        project: &project,
        session: S1,
        tree: &tree,
        markers: Path::new(&markers),
    };

    scenario(&scene).await;
}

dune_launcher::guard_scenario_tests!(scene_test);
