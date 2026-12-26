//! The launcher picks the git dir and the work tree of every command itself: what the agent
//! writes into a worktree (its `.git` file, a symlink in its place) never redirects git.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::Context;
use dune_launcher::delete::delete_session;
use dune_launcher::protocol::{MergeOutcome, Reply};
use dune_launcher::sandboxed::FailureKind;
use dune_launcher::worktrees::{self, MergeRefusal};
use support::repo::{S1, S2, commit, demo, git, new_worktree, repo, runner, worktree};
use support::script;

async fn merge(ctx: &Context) -> Result<MergeOutcome, MergeRefusal> {
    let run = runner(ctx);

    worktrees::merge(&run, &run.paths(), S1, "main", None).await
}

#[tokio::test]
async fn a_rewritten_worktree_gitfile_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let tree = worktree(&ctx, S1);
    let marker = dir.path().join("fake.ran");

    commit(&repo(&ctx), "README", "one\n");
    new_worktree(&ctx, S1, "main").await;
    commit(&tree, "a.txt", "a\n");
    std::fs::write(tree.join("README"), "edited\n").unwrap();

    // The agent points its worktree at a git dir of its own, whose config and attributes run a
    // clean filter on every file git reads.
    let fake = tree.join(".fake");
    let clean = format!("sh -c 'touch {}; cat'", marker.display());

    git(
        &repo(&ctx),
        &[
            "clone",
            "--quiet",
            "--no-checkout",
            ".",
            fake.to_str().unwrap(),
        ],
    );
    std::fs::rename(fake.join(".git"), tree.join(".fakegit")).unwrap();
    std::fs::remove_dir_all(&fake).unwrap();
    git(&tree, &["--git-dir=.fakegit", "read-tree", "HEAD"]);
    git(
        &tree,
        &["--git-dir=.fakegit", "config", "filter.evil.clean", &clean],
    );
    std::fs::write(tree.join(".fakegit/info/attributes"), "* filter=evil\n").unwrap();
    std::fs::write(tree.join(".git"), "gitdir: .fakegit\n").unwrap();

    let outcome = merge(&ctx).await.unwrap();

    assert!(outcome.commit.is_some());
    assert!(!marker.exists(), "git used the agent's git dir");
}

#[tokio::test]
async fn a_fast_forward_that_leaves_the_base_behind_fails() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    // A git whose fast-forward succeeds without moving anything.
    let body = format!(
        "#!/bin/sh\ncase \"$*\" in *' merge --ff-only '*) exit 0 ;; esac\nexec '{}' \"$@\"\n",
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("lazy-git"), &body);

    let Err(MergeRefusal::Failed(failure)) = merge(&ctx).await else {
        panic!("the merge was not refused");
    };

    assert_eq!(failure.kind, FailureKind::Failed);
    assert!(failure.message.contains("main"), "{failure:?}");
}

#[tokio::test]
async fn a_merge_without_its_worktree_folder_counts_nothing_uncommitted() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");
    std::fs::remove_dir_all(worktree(&ctx, S1)).unwrap();

    let outcome = merge(&ctx).await.unwrap();

    assert!(outcome.commit.is_some());
    assert_eq!(outcome.uncommitted, 0);
    assert!(repo(&ctx).join("a.txt").exists());
}

#[tokio::test]
async fn untracked_files_in_the_way_are_uncommitted_changes() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let before = git(&repo(&ctx), &["rev-parse", "main"]);

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "theirs\n");
    std::fs::write(repo(&ctx).join("a.txt"), "mine\n").unwrap();

    let Err(MergeRefusal::Dirty(reason)) = merge(&ctx).await else {
        panic!("the merge was not refused as dirty");
    };

    assert!(reason.contains("untracked"), "{reason}");
    assert_eq!(git(&repo(&ctx), &["rev-parse", "main"]), before);
    assert_eq!(
        std::fs::read_to_string(repo(&ctx).join("a.txt")).unwrap(),
        "mine\n"
    );
}

#[tokio::test]
async fn a_symlinked_worktree_is_never_removed_through() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    new_worktree(&ctx, S2, "main").await;
    commit(&worktree(&ctx, S2), "keep.txt", "keep\n");
    std::fs::write(worktree(&ctx, S2).join("loose.txt"), "loose\n").unwrap();

    // The agent swaps its worktree for a link to another session's.
    std::fs::remove_dir_all(worktree(&ctx, S1)).unwrap();
    std::os::unix::fs::symlink(worktree(&ctx, S2), worktree(&ctx, S1)).unwrap();

    let reply = delete_session(&ctx, S1, Some("demo"), Some("main")).await;

    assert!(matches!(reply, Reply::Deleted { .. }), "{reply:?}");
    assert!(worktree(&ctx, S1).symlink_metadata().is_err());
    assert!(worktree(&ctx, S2).join("keep.txt").exists());
    assert!(worktree(&ctx, S2).join("loose.txt").exists());
    assert_eq!(
        git(&worktree(&ctx, S2), &["status", "--porcelain"]),
        "?? loose.txt"
    );
}

#[tokio::test]
async fn untracked_files_past_the_stderr_tail_are_still_dirty() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let tree = worktree(&ctx, S1);

    new_worktree(&ctx, S1, "main").await;

    // So many files in the way that git's header falls out of the last 4 KiB of stderr.
    let names: Vec<String> = (0..300)
        .map(|n| format!("a-rather-long-file-name-in-the-way-{n:04}.txt"))
        .collect();

    for name in &names {
        std::fs::write(tree.join(name), "theirs\n").unwrap();
        std::fs::write(repo(&ctx).join(name), "mine\n").unwrap();
    }

    git(&tree, &["add", "--all"]);
    git(&tree, &["commit", "--quiet", "-m", "many"]);

    let Err(MergeRefusal::Dirty(reason)) = merge(&ctx).await else {
        panic!("the merge was not refused as dirty");
    };

    assert!(reason.contains("untracked"), "{reason}");
}

#[tokio::test]
async fn a_worktree_list_that_lies_about_into_moves_no_other_branch() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let third = "s_0000000000000003";

    git(&repo(&ctx), &["branch", "trunk"]);
    new_worktree(&ctx, S2, "main").await;
    new_worktree(&ctx, third, "main").await;
    git(&worktree(&ctx, third), &["switch", "--quiet", "trunk"]);
    new_worktree(&ctx, S1, "trunk").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    // The agent makes git list the worktree holding `trunk` at the path of S2's worktree.
    let gitdir = repo(&ctx).join(".git/worktrees").join(third).join("gitdir");

    std::fs::write(&gitdir, format!("{}/.git\n", worktree(&ctx, S2).display())).unwrap();

    let s2 = git(&repo(&ctx), &["rev-parse", &format!("dune/{S2}")]);
    let trunk = git(&repo(&ctx), &["rev-parse", "trunk"]);
    let run = runner(&ctx);
    let refused = worktrees::merge(&run, &run.paths(), S1, "trunk", Some(S2)).await;

    assert!(
        matches!(refused, Err(MergeRefusal::Failed(_))),
        "{refused:?}"
    );
    assert_eq!(git(&repo(&ctx), &["rev-parse", &format!("dune/{S2}")]), s2);
    assert_eq!(git(&repo(&ctx), &["rev-parse", "trunk"]), trunk);
}

#[tokio::test]
async fn files_in_the_way_are_seen_by_git_s_closing_line_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    // A git whose refusal is so long that only its closing line is in the stderr tail.
    let body = format!(
        "#!/bin/bash\ncase \" $* \" in *' --ff-only '*) \
         for n in $(seq 1 200); do echo \"\ta-rather-long-file-name-in-the-way-$n.txt\"; done >&2; \
         echo 'Please move or remove them before you merge.' >&2; exit 1 ;; esac\n\
         exec '{}' \"$@\"\n",
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("long-git"), &body);

    let Err(MergeRefusal::Dirty(reason)) = merge(&ctx).await else {
        panic!("the merge was not refused as dirty");
    };

    assert!(reason.contains("untracked"), "{reason}");
}
