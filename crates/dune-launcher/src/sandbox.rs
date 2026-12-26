//! The bubblewrap arguments for one session (ADR 0001, option A): its own PID, IPC and UTS
//! namespaces and a fresh `/proc`; the Nix store, the dune binary and a few `/etc` files
//! read-only; its work dir and account dir read-write; nothing else of the host. The session dir
//! (`hold.sock`, `hold.log`) is never mounted: the holder runs outside the sandbox.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::protocol::SpawnHolder;

/// Where the work dir appears inside the sandbox.
pub const SANDBOX_WORK: &str = "/work";

/// Where a repo's worktrees appear inside the sandbox, one folder per project.
pub const SANDBOX_WORKTREES: &str = "/work/.dune-worktrees";

/// Files under `/etc` that name resolution, user lookups and TLS need. Missing ones are skipped.
const ETC_FILES: [&str; 6] = [
    "/etc/passwd",
    "/etc/group",
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/nsswitch.conf",
    "/etc/ssl",
];

/// The work dir the sandbox shows for `project`, or for a projectless session.
pub fn sandbox_work_dir(project: Option<&str>) -> PathBuf {
    Path::new(SANDBOX_WORK).join(project.unwrap_or("scratch"))
}

/// The work dir of a session's worktree, as the sandbox shows it.
pub fn sandbox_worktree_dir(project: &str, session: &str) -> PathBuf {
    Path::new(SANDBOX_WORKTREES).join(project).join(session)
}

/// The work dir the agent of `request` sees: its worktree, its project or its scratch dir. The
/// sandbox of its holder (`SandboxSpec::work_dir`) shows the same path.
pub fn sandbox_work_dir_for(request: &SpawnHolder) -> PathBuf {
    match (&request.project, request.worktree) {
        (Some(project), true) => sandbox_worktree_dir(project, &request.session),
        (project, _) => sandbox_work_dir(project.as_deref()),
    }
}

/// What the session works in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkDir {
    /// A project (`source` is its canonical path), at `/work/<name>`.
    Project { source: PathBuf, name: String },
    /// A projectless session's scratch dir, at `/work/scratch`.
    Scratch { source: PathBuf },
    /// A project repo for the launcher's own git commands (never for agents), at `/work/<name>`,
    /// with its worktrees folder, when set, at `/work/.dune-worktrees/<name>`; both read-write.
    Repo {
        source: PathBuf,
        name: String,
        worktrees: Option<PathBuf>,
    },
    /// The worktree of `session` in project `name` (`source`, its canonical path), at
    /// `/work/.dune-worktrees/<name>/<session>`, with the repo's git dir at `/work/<name>/.git`
    /// for its commits. The project's main working tree is not shown.
    Worktree {
        git_dir: PathBuf,
        source: PathBuf,
        name: String,
        session: String,
    },
}

/// An engine account dir, bound at its own path; `var` names the engine variable set to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub dir: PathBuf,
    pub var: Option<&'static str>,
}

/// Everything [`sandbox_argv`] needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxSpec {
    pub agent_user: String,
    /// A fresh tmpfs inside the sandbox; only the account dir shows through.
    pub agent_home: PathBuf,
    pub dune_bin: PathBuf,
    pub work: WorkDir,
    pub account: Option<Account>,
    /// More variables set inside the sandbox, after `HOME` and `PATH`.
    pub setenv: Vec<(String, OsString)>,
}

impl SandboxSpec {
    /// The work dir as the sandbox sees it.
    pub fn work_dir(&self) -> PathBuf {
        match &self.work {
            WorkDir::Project { name, .. } | WorkDir::Repo { name, .. } => {
                sandbox_work_dir(Some(name))
            }
            WorkDir::Scratch { .. } => sandbox_work_dir(None),
            WorkDir::Worktree { name, session, .. } => sandbox_worktree_dir(name, session),
        }
    }

    /// The work dir on the host (where the holder outside the sandbox starts bwrap).
    pub fn work_source(&self) -> &Path {
        match &self.work {
            WorkDir::Project { source, .. }
            | WorkDir::Scratch { source }
            | WorkDir::Repo { source, .. }
            | WorkDir::Worktree { source, .. } => source,
        }
    }

    /// The read-write binds of the work: host path, then where the sandbox shows it.
    fn work_binds(&self) -> Vec<(&Path, PathBuf)> {
        let mut binds = Vec::new();

        if let WorkDir::Worktree { git_dir, name, .. } = &self.work {
            binds.push((git_dir.as_path(), sandbox_work_dir(Some(name)).join(".git")));
        }

        binds.push((self.work_source(), self.work_dir()));

        if let WorkDir::Repo {
            name,
            worktrees: Some(worktrees),
            ..
        } = &self.work
        {
            binds.push((worktrees.as_path(), Path::new(SANDBOX_WORKTREES).join(name)));
        }

        binds
    }
}

/// The agent's `PATH`: its own Nix profile, then the system-wide one.
pub fn agent_path(agent_user: &str) -> String {
    format!(
        "/nix/var/nix/profiles/per-user/{agent_user}/profile/bin:/nix/var/nix/profiles/default/bin"
    )
}

/// The bwrap arguments before `--` and the command.
pub fn sandbox_argv(spec: &SandboxSpec) -> Vec<OsString> {
    let mut argv = Argv::default();

    argv.words(&[
        "--die-with-parent",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--new-session",
    ]);
    argv.same("--ro-bind", Path::new("/nix/store"));
    argv.same("--ro-bind", Path::new("/nix/var/nix/profiles"));
    argv.same("--bind-try", Path::new("/nix/var/nix/daemon-socket"));
    argv.words(&[
        "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs",
    ]);
    argv.path(&spec.agent_home);
    argv.same("--ro-bind", &spec.dune_bin);

    for file in ETC_FILES {
        argv.same("--ro-bind-try", Path::new(file));
    }

    for (source, target) in spec.work_binds() {
        argv.word("--bind");
        argv.path(source);
        argv.path(&target);
    }

    if let Some(account) = &spec.account {
        argv.same("--bind", &account.dir);
    }

    argv.word("--chdir");
    argv.path(&spec.work_dir());
    argv.setenv("HOME", spec.agent_home.as_os_str());
    argv.setenv("PATH", agent_path(&spec.agent_user).as_ref());

    for (key, value) in &spec.setenv {
        argv.setenv(key, value);
    }

    if let Some(Account {
        dir,
        var: Some(var),
    }) = &spec.account
    {
        argv.setenv(var, dir.as_os_str());
    }

    argv.0
}

#[derive(Default)]
struct Argv(Vec<OsString>);

impl Argv {
    fn word(&mut self, word: &str) {
        self.0.push(word.into());
    }

    fn words(&mut self, words: &[&str]) {
        self.0.extend(words.iter().map(OsString::from));
    }

    fn path(&mut self, path: &Path) {
        self.0.push(path.into());
    }

    /// `flag path path`: a mount at the same place inside.
    fn same(&mut self, flag: &str, path: &Path) {
        self.word(flag);
        self.path(path);
        self.path(path);
    }

    fn setenv(&mut self, key: &str, value: &std::ffi::OsStr) {
        self.word("--setenv");
        self.word(key);
        self.0.push(value.into());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::protocol::EngineKind;

    fn request(project: Option<&str>, worktree: bool) -> SpawnHolder {
        SpawnHolder {
            session: "s_0000000000000001".into(),
            engine_argv: vec!["dune".into()],
            engine_kind: EngineKind::Acp,
            project: project.map(str::to_owned),
            account: None,
            env: BTreeMap::new(),
            worktree,
        }
    }

    fn spec(work: WorkDir) -> SandboxSpec {
        SandboxSpec {
            agent_user: "dune-agent".into(),
            agent_home: "/home/dune-agent".into(),
            dune_bin: "/usr/local/bin/dune".into(),
            work,
            account: None,
            setenv: Vec::new(),
        }
    }

    #[test]
    fn the_agent_sees_the_work_dir_its_sandbox_shows() {
        let session = "s_0000000000000001".to_owned();
        let cases = [
            (
                request(Some("alpha"), true),
                WorkDir::Worktree {
                    git_dir: "/p/alpha/.git".into(),
                    source: "/p/.dune-worktrees/alpha/s".into(),
                    name: "alpha".into(),
                    session,
                },
            ),
            (
                request(Some("alpha"), false),
                WorkDir::Project {
                    source: "/p/alpha".into(),
                    name: "alpha".into(),
                },
            ),
            (
                request(None, false),
                WorkDir::Scratch {
                    source: "/s".into(),
                },
            ),
        ];

        for (request, work) in cases {
            assert_eq!(sandbox_work_dir_for(&request), spec(work).work_dir());
        }

        assert_eq!(
            sandbox_work_dir_for(&request(Some("alpha"), true)),
            Path::new("/work/.dune-worktrees/alpha/s_0000000000000001")
        );
    }
}
