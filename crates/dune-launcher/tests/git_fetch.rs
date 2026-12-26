//! The repo cannot make git fetch (and so run a transport program it names), and git never
//! falls back to the work tree's attributes when the attribute source dune names is bad.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::sandboxed::FailureKind;
use dune_launcher::worktrees::{self, MergeRefusal};
use support::repo::{S1, commit, demo, git, new_worktree, repo, runner};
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
