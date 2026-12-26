//! The repo cannot make git fetch (and so run a transport program it names) or swap the objects
//! git reads (a replace ref), and git never falls back to the work tree's attributes when the
//! attribute source dune names is bad.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::sandboxed::FailureKind;
use dune_launcher::worktrees::{self, MergeRefusal};
use support::repo::{S1, commit, demo, git, new_worktree, repo, runner, worktree};
use support::script;

#[tokio::test]
async fn a_missing_object_is_never_fetched_from_a_promisor_remote() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;
    let project = repo(&ctx);
    let marker = dir.path().join("upload-pack.ran");

    new_worktree(&ctx, S1, "main").await;

    // The agent makes the repo a partial clone whose promisor remote runs its program, and
    // moves its branch to a commit whose `.gitattributes` blob is missing.
    let blob = git(&project, &["hash-object", "--stdin"]);
    let entry = format!("100644 blob {blob}\t.gitattributes\n");
    let tree = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!(
            "printf '{entry}' | git -C '{}' mktree --missing",
            project.display()
        ))
        .output()
        .unwrap();
    let tree = String::from_utf8(tree.stdout).unwrap();
    let tip = git(
        &project,
        &["commit-tree", tree.trim(), "-p", "main", "-m", "missing"],
    );
    let remote = project.to_str().unwrap();
    let upload = format!("touch '{}'; false", marker.display());

    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "r"),
        ("remote.r.url", remote),
        ("remote.r.promisor", "true"),
        ("remote.r.uploadpack", &upload),
        ("core.sshCommand", &upload),
    ] {
        git(&project, &["config", key, value]);
    }

    git(
        &project,
        &["update-ref", &format!("refs/heads/dune/{S1}"), &tip],
    );

    // Without the harness's widened `GIT_ALLOW_PROTOCOL`, which would override `protocol.allow`.
    let path = std::env::var("PATH").unwrap();

    ctx.setpriv = script(
        &dir.path().join("setpriv-strict"),
        &format!("#!/bin/sh\nshift 5\nPATH='{path}' exec \"$@\"\n"),
    );

    let run = runner(&ctx);
    let refused = worktrees::merge(&run, &run.paths(), S1, "main", None).await;

    assert!(
        matches!(refused, Err(MergeRefusal::Failed(_))),
        "{refused:?}"
    );
    assert!(!marker.exists(), "the promisor remote's program ran");
}

#[tokio::test]
async fn a_bad_attribute_source_fails_instead_of_reading_the_work_tree() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;

    // git looks the source up when it first needs an attribute: when it checks out a file.
    commit(&repo(&ctx), "a.txt", "a\n");

    // A git that swaps the attribute source dune names (either way) for one that does not resolve. (A
    // well-formed oid of no object is not fatal: git then reads no attributes at all.)
    let bogus = "refs/heads/nowhere";
    let body = format!(
        "#!/bin/bash\n[ -n \"${{GIT_ATTR_SOURCE+x}}\" ] && export GIT_ATTR_SOURCE={bogus}\n\
         args=(); for a in \"$@\"; do [[ $a == attr.tree=* ]] && a=attr.tree={bogus}; \
         args+=(\"$a\"); done\nexec '{}' \"${{args[@]}}\"\n",
        ctx.git.display()
    );

    ctx.git = script(&dir.path().join("bogus-git"), &body);

    let run = runner(&ctx);
    let failure = worktrees::create(&run, &run.paths(), S1, "main")
        .await
        .unwrap_err();

    assert_eq!(failure.kind, FailureKind::Failed);
    assert!(failure.message.contains("attr-source"), "{failure:?}");
}

/// Makes `refs/replace/<commit>` a commit of the same parents whose `a.txt` says `fake`.
fn replace(project: &std::path::Path, commit: &str) {
    let blob = std::process::Command::new("git")
        .args([
            "-C",
            project.to_str().unwrap(),
            "hash-object",
            "-w",
            "--stdin",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    std::io::Write::write_all(&mut blob.stdin.as_ref().unwrap(), b"fake\n").unwrap();

    let blob = String::from_utf8(blob.wait_with_output().unwrap().stdout).unwrap();
    let tree = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!(
            "printf '100644 blob {}\\ta.txt\\n' | git -C '{}' mktree",
            blob.trim(),
            project.display()
        ))
        .output()
        .unwrap();
    let tree = String::from_utf8(tree.stdout).unwrap();
    let fake = git(project, &["commit-tree", tree.trim(), "-m", "fake"]);

    git(project, &["replace", "-f", commit, &fake]);
}

#[tokio::test]
async fn a_replace_ref_never_swaps_what_git_checks_out_or_merges() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let project = repo(&ctx);
    let real = commit(&project, "a.txt", "real\n");

    replace(&project, &real);
    new_worktree(&ctx, S1, "main").await;

    assert_eq!(
        std::fs::read_to_string(worktree(&ctx, S1).join("a.txt")).unwrap(),
        "real\n"
    );

    let tip = commit(&worktree(&ctx, S1), "a.txt", "real tip\n");

    commit(&project, "b.txt", "b\n");
    replace(&project, &tip);

    let run = runner(&ctx);

    worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    let truth = |path: &str| git(&project, &["--no-replace-objects", "show", path]);

    assert_eq!(truth("main:a.txt"), "real tip");
    assert_eq!(truth("main:b.txt"), "b");
    assert_eq!(
        std::fs::read_to_string(project.join("a.txt")).unwrap(),
        "real tip\n"
    );
}
