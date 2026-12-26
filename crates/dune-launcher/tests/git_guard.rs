//! The repo the launcher runs git in is the agent's: no filter, merge driver or diff driver it
//! configures runs during a worktree create, merge or remove.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::sandboxed::FailureKind;
use dune_launcher::worktrees;
use support::guard::{plant_drivers, quiet, ran};
use support::repo::{S1, commit, demo, git, new_worktree, repo, runner, worktree};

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

#[tokio::test]
async fn a_configured_default_merge_driver_never_runs() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);
    let marker = dir.path().join("default.ran");

    commit(&project, "f", "base\n");
    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "f", "theirs\n");
    commit(&project, "f", "ours\n");

    // With no attribute naming a driver, git falls back to `merge.default`.
    git(&project, &["config", "merge.default", "evil"]);
    git(
        &project,
        &[
            "config",
            "merge.evil.driver",
            &format!("touch {}", marker.display()),
        ],
    );

    let run = runner(&ctx);
    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert_eq!(outcome.conflicts, vec!["f".to_owned()]);
    assert!(!marker.exists(), "merge.default ran");
}

#[tokio::test]
async fn a_driver_name_with_a_blank_git_keeps_is_refused() {
    // git splits attributes on space, tab, CR and LF only: a VT, FF or NBSP is part of a name.
    for blank in ["\u{b}", "\u{c}", "\u{a0}"] {
        let dir = tempfile::tempdir().unwrap();
        let ctx = demo(&dir).await;
        let line = format!("*.txt merge=ev{blank}il filter=ev{blank}il\n");

        std::fs::write(repo(&ctx).join(".git/info/attributes"), line).unwrap();

        let run = runner(&ctx);
        let failure = worktrees::create(&run, &run.paths(), S1, "main")
            .await
            .unwrap_err();

        assert_eq!(failure.kind, FailureKind::Failed, "{blank:?}");
        assert!(failure.message.contains("names the driver"), "{failure:?}");
    }
}

#[tokio::test]
async fn a_checkout_keeps_the_tree_conversions_and_runs_no_tree_driver() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);
    let attributes = "*.id ident\n*.crlf text eol=crlf\n*.dat filter=evil\n*.bin filter=lfs\n";

    std::fs::write(project.join(".gitattributes"), attributes).unwrap();
    git(&project, &["add", ".gitattributes"]);
    commit(&project, "a.id", "$Id$\n");
    commit(&project, "a.crlf", "x\n");
    commit(&project, "f.dat", "base\n");
    plant_drivers(&ctx, dir.path());

    let run = runner(&ctx);
    let created = worktrees::create(&run, &run.paths(), S1, "main")
        .await
        .unwrap();
    let tree = worktree(&ctx, S1);
    let id = std::fs::read_to_string(tree.join("a.id")).unwrap();

    assert!(id.starts_with("$Id: ") && id.len() > 10, "{id:?}");
    assert_eq!(
        std::fs::read_to_string(tree.join("a.crlf")).unwrap(),
        "x\r\n"
    );
    assert_eq!(ran(dir.path()), Vec::<String>::new());
    assert!(
        created.warnings.iter().any(|w| w.contains("LFS")),
        "{created:?}"
    );

    // The fast-forward into the project folder converts the same way.
    std::fs::write(tree.join("b.crlf"), "y\n").unwrap();
    std::fs::write(tree.join("g.dat"), "new\n").unwrap();
    quiet(&tree, &["add", "b.crlf", "g.dat"]);
    quiet(&tree, &["commit", "-qm", "more"]);

    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert!(outcome.commit.is_some());
    assert_eq!(
        std::fs::read_to_string(project.join("b.crlf")).unwrap(),
        "y\r\n"
    );
    assert_eq!(ran(dir.path()), Vec::<String>::new());
    assert!(
        outcome.warnings.iter().any(|w| w.contains("LFS")),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn nested_attributes_and_macros_name_no_driver_that_runs() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);

    // `evil` through a macro of the top file, `inner` through a nested file.
    std::fs::write(
        project.join(".gitattributes"),
        "[attr]boom filter=evil\n*.m boom\n",
    )
    .unwrap();
    std::fs::create_dir(project.join("sub")).unwrap();
    std::fs::write(project.join("sub/.gitattributes"), "*.dat filter=inner\n").unwrap();
    git(&project, &["add", ".gitattributes", "sub/.gitattributes"]);
    commit(&project, "a.m", "macro\n");
    commit(&project, "sub/f.dat", "nested\n");
    plant_drivers(&ctx, dir.path());
    std::fs::remove_file(project.join(".git/info/attributes")).unwrap();

    new_worktree(&ctx, S1, "main").await;

    assert_eq!(ran(dir.path()), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(worktree(&ctx, S1).join("sub/f.dat")).unwrap(),
        "nested\n"
    );
}
