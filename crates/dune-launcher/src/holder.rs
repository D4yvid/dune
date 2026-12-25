//! `spawn_holder`: check the request, prepare the session's folders, start the sandboxed holder
//! and answer once its socket accepts.

use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::Context;
use crate::fsdirs::{Owner, ensure_dir, is_socket, open_log, read_tail};
use crate::holders::Busy;
use crate::policy::{
    PolicyError, check_env, check_name, check_session_id, engine_program, project_dir,
};
use crate::protocol::{ErrorCode, Reply, SpawnHolder};
use crate::reaper::{Holder, READY_TIMEOUT, Ready, start, wait_ready};
use crate::sandbox::{Account, SandboxSpec, WorkDir};
use crate::spawn::{HolderSpec, holder_argv, holder_env};

const SOCKET: &str = "hold.sock";
const LOG: &str = "hold.log";
const TAIL_LINES: usize = 20;

/// Handles one `spawn_holder` request. Blocking: run it off the async runtime.
pub fn spawn_holder(ctx: &Context, request: &SpawnHolder) -> Reply {
    let spec = match holder_spec(ctx, request) {
        Ok(spec) => spec,
        Err(error) => return Reply::bad_request(error.0),
    };

    // Released when this function returns, whatever the outcome.
    let _claim = match ctx.pending.claim(&request.session) {
        Ok(claim) => claim,
        Err(Busy::InFlight) => {
            return Reply::error(
                ErrorCode::Conflict,
                format!(
                    "a holder is already being started for session {}",
                    request.session
                ),
            );
        }
        Err(Busy::Stopping) => return Reply::failed("the launcher is stopping"),
    };

    match prepare(ctx, &spec, request) {
        Ok(session_dir) => launch(ctx, &spec, request, &session_dir),
        Err(reply) => reply,
    }
}

/// Everything about the request that can be refused, checked before anything is created.
fn holder_spec(ctx: &Context, request: &SpawnHolder) -> Result<HolderSpec, PolicyError> {
    check_session_id(&request.session)?;
    check_env(&request.env)?;

    let (argv0, args) = request
        .engine_argv
        .split_first()
        .ok_or_else(|| PolicyError("engine_argv is empty".to_owned()))?;

    let program = engine_program(argv0, &ctx.dune_bin)?;

    if !program.is_file() {
        return Err(PolicyError(format!(
            "the engine program {} is not installed",
            program.display()
        )));
    }

    let account = match &request.account {
        Some(name) => {
            check_name("account", name)?;

            Some(Account {
                dir: ctx.agent_home.join(".config/dune/accounts").join(name),
                var: request.engine_kind.account_var(),
            })
        }
        None => None,
    };

    let work = match &request.project {
        Some(name) => WorkDir::Project {
            source: project_dir(&ctx.projects_root, name)?,
            name: name.clone(),
        },
        None => WorkDir::Scratch {
            source: ctx.agent_home.join("scratch").join(&request.session),
        },
    };

    let mut engine_argv = vec![OsString::from(program)];

    engine_argv.extend(args.iter().map(OsString::from));

    Ok(HolderSpec {
        setpriv: ctx.setpriv.clone(),
        bwrap: ctx.bwrap.clone(),
        sandbox: SandboxSpec {
            agent_user: ctx.agent.name.clone(),
            agent_home: ctx.agent_home.clone(),
            dune_bin: ctx.dune_bin.clone(),
            work,
            account,
            setenv: Vec::new(),
        },
        session: request.session.clone(),
        session_dir: session_dir(&ctx.agent_home, &request.session),
        client_uid: ctx.serve.uid,
        engine_argv,
    })
}

fn session_dir(agent_home: &Path, session: &str) -> PathBuf {
    agent_home.join(".local/state/dune/sessions").join(session)
}

/// Creates the scratch, account and session dirs and refuses a session whose holder still runs.
/// The session dir is `agent:serve-group` 2770, so `hold.sock` gets the daemon's group.
fn prepare(ctx: &Context, spec: &HolderSpec, request: &SpawnHolder) -> Result<OwnedFd, Reply> {
    let agent = |mode| Owner {
        uid: ctx.agent.uid,
        gid: ctx.agent.gid,
        mode,
    };

    let home = &ctx.agent_home;
    let failed =
        |what: &str, error: io::Error| Reply::failed(format!("cannot prepare the {what}: {error}"));

    if matches!(spec.sandbox.work, WorkDir::Scratch { .. }) {
        ensure_dir(
            home,
            &["scratch", &request.session],
            agent(0o755),
            agent(0o700),
        )
        .map_err(|error| failed("scratch dir", error))?;
    }

    if let Some(name) = &request.account {
        ensure_dir(
            home,
            &[".config", "dune", "accounts", name],
            agent(0o755),
            agent(0o700),
        )
        .map_err(|error| failed("account dir", error))?;
    }

    let parts = [
        ".local",
        "state",
        "dune",
        "sessions",
        request.session.as_str(),
    ];

    let leaf = Owner {
        uid: ctx.agent.uid,
        gid: ctx.serve.gid,
        mode: 0o2770,
    };

    let dir = ensure_dir(home, &parts, agent(0o755), leaf)
        .map_err(|error| failed("session dir", error))?;

    if is_socket(&dir, SOCKET) && UnixStream::connect(spec.session_dir.join(SOCKET)).is_ok() {
        return Err(Reply::error(
            ErrorCode::Conflict,
            format!("a holder already runs for session {}", request.session),
        ));
    }

    Ok(dir)
}

fn launch(ctx: &Context, spec: &HolderSpec, request: &SpawnHolder, dir: &OwnedFd) -> Reply {
    // `dune` (the serve group) may read the log for diagnostics; the agent owns it.
    let log = Owner {
        uid: ctx.agent.uid,
        gid: ctx.serve.gid,
        mode: 0o640,
    };

    let started = command(spec, request, dir, log)
        .and_then(|command| start(command, &ctx.holders, &request.session));
    let Holder { pid, group, exited } = match started {
        Ok(holder) => holder,
        Err(error) => return Reply::failed(format!("cannot start the holder: {error}")),
    };

    let socket = spec.session_dir.join(SOCKET);

    match wait_ready(dir, SOCKET, &socket, &exited) {
        Ready::Listening => Reply::Holder { socket, pid },
        Ready::Exited(status) => Reply::failed(format!(
            "the holder exited ({status}) before listening: {}",
            read_tail(dir, LOG, TAIL_LINES)
        )),
        Ready::Lost => Reply::failed(format!(
            "the holder's reaper ended without its exit status: {}",
            read_tail(dir, LOG, TAIL_LINES)
        )),
        Ready::TimedOut => {
            group.kill();

            Reply::failed(format!(
                "the holder did not listen within {} s: {}",
                READY_TIMEOUT.as_secs(),
                read_tail(dir, LOG, TAIL_LINES)
            ))
        }
    }
}

fn command(
    spec: &HolderSpec,
    request: &SpawnHolder,
    dir: &OwnedFd,
    owner: Owner,
) -> io::Result<Command> {
    let log = open_log(dir, LOG, owner)?;
    let argv = holder_argv(spec);
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| io::Error::other("empty holder command"))?;

    let mut command = Command::new(program);

    command
        .args(args)
        .env_clear()
        .envs(holder_env(spec, &request.env, |name| {
            std::env::var_os(name)
        }))
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);

    Ok(command)
}
