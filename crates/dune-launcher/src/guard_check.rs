//! The guard scenarios, for tests only (feature `test-support`): the repo dune runs git in is
//! the agent's, so no filter, merge or diff driver, fsmonitor or hook it configures may run while
//! dune makes a worktree or merges one. Each scenario takes any [`GitRun`], so the launcher's
//! runner and the daemon's direct one are held to the same payloads.
//!
//! A failed step panics: these run inside tests.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::worktrees::{self, GitRun, RepoPaths};

/// The guard scenarios as `#[tokio::test]`s, each run through `$scene`, a test's own
/// `async fn(for<'s> fn(&'s Scene<'s>) -> BoxFuture<'s, ()>)` that builds the [`Scene`] for its
/// runner.
#[macro_export]
macro_rules! guard_scenario_tests {
    ($scene:ident) => {
        #[tokio::test]
        async fn repo_filters_and_merge_drivers_never_run() {
            $scene(|scene| {
                Box::pin($crate::guard_check::repo_filters_and_merge_drivers_never_run(scene))
            })
            .await;
        }

        #[tokio::test]
        async fn fsmonitor_and_hooks_never_run() {
            $scene(|scene| Box::pin($crate::guard_check::fsmonitor_and_hooks_never_run(scene)))
                .await;
        }
    };
}

/// The driver commands each planted name gets.
const KEYS: [(&str, &str); 5] = [
    ("filter", "smudge"),
    ("filter", "clean"),
    ("filter", "process"),
    ("diff", "textconv"),
    ("merge", "driver"),
];

/// The hooks a scenario plants; each leaves a marker if it runs.
const HOOKS: [&str; 4] = [
    "post-checkout",
    "post-merge",
    "reference-transaction",
    "post-index-change",
];

/// A project dune runs git in, its runner, and where markers go.
pub struct Scene<'a> {
    pub run: &'a dyn GitRun,
    /// The repo as `run` sees it.
    pub paths: &'a RepoPaths,
    /// The project folder on the host, with a first commit on `main`.
    pub project: &'a Path,
    /// The session whose worktree the scenario makes.
    pub session: &'a str,
    /// The session's worktree on the host.
    pub tree: &'a Path,
    /// Where the planted programs leave their markers (`*.ran`).
    pub markers: &'a Path,
}

/// The host's git in `dir`; panics if it fails. Its stdout, trimmed.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@localhost", "-C"])
        .arg(dir)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("git {args:?}: {error}"));

    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Writes `file` in the work tree `dir` and commits it; the commit.
pub fn commit(dir: &Path, file: &str, content: &str) -> String {
    let path = dir.join(file);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap_or_else(|error| panic!("mkdir: {error}"));
    }

    write(&path, content);
    git(dir, &["add", "--", file]);
    git(dir, &["commit", "--quiet", "-m", file]);

    git(dir, &["rev-parse", "HEAD"])
}

fn write(path: &Path, content: &str) {
    std::fs::write(path, content)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
}

/// An executable script at `path` that touches `marker`.
fn marker_script(path: &Path, marker: &Path) {
    write(path, &format!("#!/bin/sh\ntouch '{}'\n", marker.display()));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("chmod: {error}"));
}

/// Configures the drivers `evil` (named by the tree's `.gitattributes`) and `inner` (named by
/// `.git/info/attributes`) in `project` to leave markers in `markers` when they run.
pub fn plant_drivers(project: &Path, markers: &Path) {
    for name in ["evil", "inner"] {
        let run =
            |what: &str| format!("sh -c 'touch {}/{name}-{what}.ran; cat'", markers.display());

        for (section, key) in KEYS {
            git(
                project,
                &["config", &format!("{section}.{name}.{key}"), &run(key)],
            );
        }

        git(
            project,
            &["config", &format!("filter.{name}.required"), "true"],
        );
    }

    write(
        &project.join(".git/info/attributes"),
        "*.txt filter=inner merge=inner diff=inner\n",
    );
}

/// The host's git with the planted drivers turned off, for the test's own commits.
pub fn quiet(dir: &Path, args: &[&str]) {
    let mut all: Vec<String> = Vec::new();

    for name in ["evil", "inner", "lfs"] {
        for (section, key) in KEYS {
            all.extend(["-c".to_owned(), format!("{section}.{name}.{key}=")]);
        }

        all.extend(["-c".to_owned(), format!("filter.{name}.required=false")]);
    }

    all.extend(args.iter().map(|arg| (*arg).to_owned()));
    git(dir, &all.iter().map(String::as_str).collect::<Vec<_>>());
}

/// The markers of the programs that ran.
pub fn ran(markers: &Path) -> Vec<String> {
    let entries =
        std::fs::read_dir(markers).unwrap_or_else(|error| panic!("cannot list markers: {error}"));

    entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".ran"))
        .collect()
}

/// The repo's attributes name drivers for every file the merge touches, on both sides: neither
/// the checkout of the new worktree (smudge) nor the merge (merge drivers, textconv) runs one,
/// and git reports the conflicts instead.
pub async fn repo_filters_and_merge_drivers_never_run(scene: &Scene<'_>) {
    let (project, tree) = (scene.project, scene.tree);

    write(
        &project.join(".gitattributes"),
        "*.dat filter=evil merge=evil diff=evil\n",
    );
    git(project, &["add", ".gitattributes"]);
    commit(project, "f.dat", "base\n");
    commit(project, "g.txt", "base\n");
    plant_drivers(project, scene.markers);

    worktrees::create(scene.run, scene.paths, scene.session, "main")
        .await
        .unwrap_or_else(|failure| panic!("create: {failure:?}"));

    write(&tree.join("f.dat"), "theirs\n");
    write(&tree.join("g.txt"), "theirs\n");
    quiet(tree, &["commit", "-qam", "theirs"]);
    write(&project.join("f.dat"), "ours\n");
    write(&project.join("g.txt"), "ours\n");
    quiet(project, &["commit", "-qam", "ours"]);

    let outcome = worktrees::merge(scene.run, scene.paths, scene.session, "main", None)
        .await
        .unwrap_or_else(|refusal| panic!("merge: {refusal:?}"));

    assert_eq!(outcome.commit, None);
    assert_eq!(
        outcome.conflicts,
        vec!["f.dat".to_owned(), "g.txt".to_owned()]
    );
    assert_eq!(ran(scene.markers), Vec::<String>::new());
}

/// The repo configures `core.fsmonitor` and hooks: neither the worktree's checkout, the status
/// of its work tree (which reads its index) nor the fast-forward of the project folder runs
/// them.
pub async fn fsmonitor_and_hooks_never_run(scene: &Scene<'_>) {
    let (project, tree, markers) = (scene.project, scene.tree, scene.markers);
    let monitor = markers.join("fsmonitor.sh");

    marker_script(&monitor, &markers.join("fsmonitor.ran"));

    for hook in HOOKS {
        let path = project.join(".git/hooks").join(hook);

        marker_script(&path, &markers.join(format!("{hook}.ran")));
    }

    git(
        project,
        &["config", "core.fsmonitor", &monitor.display().to_string()],
    );

    worktrees::create(scene.run, scene.paths, scene.session, "main")
        .await
        .unwrap_or_else(|failure| panic!("create: {failure:?}"));

    // The test's own git runs neither (it is the host's, outside the guard).
    let off = [
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ];

    write(&tree.join("work.txt"), "work\n");
    git(tree, &[&off[..], &["add", "work.txt"]].concat());
    git(tree, &[&off[..], &["commit", "-qm", "work"]].concat());
    write(&tree.join("dirty.txt"), "dirty\n");

    let outcome = worktrees::merge(scene.run, scene.paths, scene.session, "main", None)
        .await
        .unwrap_or_else(|refusal| panic!("merge: {refusal:?}"));

    assert!(outcome.commit.is_some(), "{outcome:?}");
    assert_eq!(outcome.uncommitted, 1);
    assert!(project.join("work.txt").exists());
    assert_eq!(ran(markers), Vec::<String>::new());
}
