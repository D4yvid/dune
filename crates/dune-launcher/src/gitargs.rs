//! The options before every git subcommand dune runs on a project repo. The agent controls the
//! repo and its config, so none of what it configures may run a program: no hook (neither
//! `core.hooksPath` nor a configured `hook.<name>`, which git 2.54+ runs whatever `core.hooksPath`
//! says), no fsmonitor, no signing program, no external diff, no submodule recursion and no
//! automatic gc. Commits need no identity from a config the agent wrote, and no attributes file
//! outside the repo applies. The repo's own attribute files and the filter and merge drivers
//! they name are the worktree code's business (`worktrees::guard`).

/// The git this list was audited against (`git --version`). A test fails when the git in use
/// differs, so that a new git, with new hook events or new programs it may run, is audited
/// before it is trusted.
pub const AUDITED_GIT_VERSION: &str = "git version 2.56.1";

/// Put before every git subcommand dune runs; each `hook.<event>.enabled=false` turns off the
/// configured hooks of one event of githooks(5), all 28 of them.
pub const GIT_BASE_ARGS: [&str; 80] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "user.name=dune",
    "-c",
    "user.email=dune@localhost",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "tag.gpgSign=false",
    "-c",
    "core.attributesFile=/dev/null",
    "-c",
    "diff.external=",
    "-c",
    "submodule.recurse=false",
    "-c",
    "merge.verifySignatures=false",
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
    "-c",
    "hook.applypatch-msg.enabled=false",
    "-c",
    "hook.pre-applypatch.enabled=false",
    "-c",
    "hook.post-applypatch.enabled=false",
    "-c",
    "hook.pre-commit.enabled=false",
    "-c",
    "hook.pre-merge-commit.enabled=false",
    "-c",
    "hook.prepare-commit-msg.enabled=false",
    "-c",
    "hook.commit-msg.enabled=false",
    "-c",
    "hook.post-commit.enabled=false",
    "-c",
    "hook.pre-rebase.enabled=false",
    "-c",
    "hook.post-checkout.enabled=false",
    "-c",
    "hook.post-merge.enabled=false",
    "-c",
    "hook.pre-push.enabled=false",
    "-c",
    "hook.pre-receive.enabled=false",
    "-c",
    "hook.update.enabled=false",
    "-c",
    "hook.proc-receive.enabled=false",
    "-c",
    "hook.post-receive.enabled=false",
    "-c",
    "hook.post-update.enabled=false",
    "-c",
    "hook.reference-transaction.enabled=false",
    "-c",
    "hook.push-to-checkout.enabled=false",
    "-c",
    "hook.pre-auto-gc.enabled=false",
    "-c",
    "hook.post-rewrite.enabled=false",
    "-c",
    "hook.sendemail-validate.enabled=false",
    "-c",
    "hook.fsmonitor-watchman.enabled=false",
    "-c",
    "hook.p4-changelist.enabled=false",
    "-c",
    "hook.p4-prepare-changelist.enabled=false",
    "-c",
    "hook.p4-post-changelist.enabled=false",
    "-c",
    "hook.p4-pre-submit.enabled=false",
    "-c",
    "hook.post-index-change.enabled=false",
];

/// The warning for what `git --version` printed, when it is not the audited git.
pub fn unaudited_git_warning(version: &str) -> Option<String> {
    let version = version.trim();

    (version != AUDITED_GIT_VERSION).then(|| {
        format!(
            "git is {version:?}, not the audited {AUDITED_GIT_VERSION:?}: \
             audit GIT_BASE_ARGS and the worktree guard against it"
        )
    })
}
