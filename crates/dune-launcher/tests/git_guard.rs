//! The repo the launcher runs git in is the agent's: no filter, merge driver or diff driver it
//! configures runs during a worktree create, merge or remove.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use dune_launcher::Context;
use dune_launcher::sandboxed::FailureKind;
use dune_launcher::worktrees;
use support::repo::{S1, commit, demo, git, new_worktree, repo, runner, worktree};

/// Configures the drivers `evil` (named by the tree's `.gitattributes`) and `inner` (named by
/// `.git/info/attributes`) to leave markers in `dir` when they run.
fn plant_drivers(ctx: &Context, dir: &Path) {
    let project = repo(ctx);

    for name in ["evil", "inner"] {
        let run = |what: &str| format!("sh -c 'touch {}/{name}-{what}.ran; cat'", dir.display());

        git(
            &project,
            &["config", &format!("filter.{name}.smudge"), &run("smudge")],
        );
        git(
            &project,
            &["config", &format!("filter.{name}.clean"), &run("clean")],
        );
        git(
            &project,
            &["config", &format!("filter.{name}.process"), &run("process")],
        );
        git(
            &project,
            &["config", &format!("filter.{name}.required"), "true"],
        );
        git(
            &project,
            &["config", &format!("diff.{name}.textconv"), &run("textconv")],
        );
        git(
            &project,
            &["config", &format!("merge.{name}.driver"), &run("driver")],
        );
    }

    std::fs::write(
        project.join(".git/info/attributes"),
        "*.txt filter=inner merge=inner diff=inner\n",
    )
    .unwrap();
}

/// The host's git with both drivers turned off, for the test's own commits.
fn quiet(dir: &Path, args: &[&str]) {
    let mut all: Vec<String> = Vec::new();

    for name in ["evil", "inner"] {
        for key in ["smudge", "clean", "process", "textconv", "driver"] {
            let section = if key == "textconv" {
                "diff"
            } else if key == "driver" {
                "merge"
            } else {
                "filter"
            };

            all.extend(["-c".to_owned(), format!("{section}.{name}.{key}=")]);
        }

        all.extend(["-c".to_owned(), format!("filter.{name}.required=false")]);
    }

    all.extend(args.iter().map(|arg| (*arg).to_owned()));
    git(dir, &all.iter().map(String::as_str).collect::<Vec<_>>());
}

fn ran(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".ran"))
        .collect()
}

#[tokio::test]
async fn repo_filters_and_merge_drivers_never_run() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);

    std::fs::write(
        project.join(".gitattributes"),
        "*.dat filter=evil merge=evil diff=evil\n",
    )
    .unwrap();
    git(&project, &["add", ".gitattributes"]);
    commit(&project, "f.dat", "base\n");
    commit(&project, "g.txt", "base\n");
    plant_drivers(&ctx, dir.path());

    // The checkout of a new worktree: smudge filters.
    new_worktree(&ctx, S1, "main").await;

    let tree = worktree(&ctx, S1);

    std::fs::write(tree.join("f.dat"), "theirs\n").unwrap();
    std::fs::write(tree.join("g.txt"), "theirs\n").unwrap();
    quiet(&tree, &["commit", "-qam", "theirs"]);
    std::fs::write(project.join("f.dat"), "ours\n").unwrap();
    std::fs::write(project.join("g.txt"), "ours\n").unwrap();
    quiet(&project, &["commit", "-qam", "ours"]);

    // Both sides changed both files: merge drivers. They are not run; git reports conflicts.
    let run = runner(&ctx);
    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert_eq!(outcome.commit, None);
    assert_eq!(
        outcome.conflicts,
        vec!["f.dat".to_owned(), "g.txt".to_owned()]
    );
    assert_eq!(ran(dir.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_fast_forward_and_a_status_run_no_filter() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);

    std::fs::write(project.join(".gitattributes"), "*.dat filter=evil\n").unwrap();
    git(&project, &["add", ".gitattributes"]);
    commit(&project, "f.dat", "base\n");
    new_worktree(&ctx, S1, "main").await;
    plant_drivers(&ctx, dir.path());

    // A new filtered file: the fast-forward checks it out; the status of the worktree reads it.
    let tree = worktree(&ctx, S1);

    std::fs::write(tree.join("h.dat"), "new\n").unwrap();
    std::fs::write(tree.join("h.txt"), "new\n").unwrap();
    quiet(&tree, &["add", "h.dat", "h.txt"]);
    quiet(&tree, &["commit", "-qm", "h"]);
    std::fs::write(tree.join("f.dat"), "dirty\n").unwrap();

    let run = runner(&ctx);
    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert!(outcome.commit.is_some());
    assert_eq!(outcome.uncommitted, 1);
    assert_eq!(
        std::fs::read_to_string(project.join("h.dat")).unwrap(),
        "new\n"
    );
    assert_eq!(ran(dir.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_driver_name_git_could_misread_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    std::fs::write(
        repo(&ctx).join(".git/info/attributes"),
        "*.txt filter=a=b.smudge\n",
    )
    .unwrap();

    let run = runner(&ctx);
    let failure = worktrees::create(&run, &run.paths(), S1, "main")
        .await
        .unwrap_err();

    assert_eq!(failure.kind, FailureKind::Failed);
    assert!(
        failure.message.contains("a=b.smudge"),
        "{}",
        failure.message
    );
    assert!(!worktree(&ctx, S1).exists());
}

#[tokio::test]
async fn a_configured_work_tree_is_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let other = "s_00000000000000aa";

    new_worktree(&ctx, other, "main").await;
    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    // The agent points the project's work tree at another session's worktree.
    let elsewhere = worktree(&ctx, other);

    git(
        &repo(&ctx),
        &["config", "core.worktree", elsewhere.to_str().unwrap()],
    );

    let run = runner(&ctx);
    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert!(outcome.commit.is_some());
    assert!(repo(&ctx).join("a.txt").exists());
    assert!(!elsewhere.join("a.txt").exists());
}
