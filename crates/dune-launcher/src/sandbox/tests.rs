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
        mcp_dir: None,
        env: None,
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
