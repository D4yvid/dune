//! Starting the launcher: refuse to run without root, resolve the users and tools, open the
//! socket, then serve requests while supervising `dune serve`.

use std::ffi::OsString;
use std::fs::Permissions;
use std::io;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::fs::{Gid, Uid};
use tokio::net::UnixListener;

use crate::engines::{EngineSlot, PROFILES_ROOT, check_nixpkgs};
use crate::gitargs::unaudited_git_warning;
use crate::policy::{check_users, root_is_host_root};
use crate::supervise::{ServeSpec, StopSignal, check_serve_args, serve_home};
use crate::users::{DirOwner, find_program, lookup_user, make_dir, mcp_dir_owner};
use crate::{Context, Holders, Identity, Pending, server, supervise};

/// The launcher's settings (`dune launcher --help`).
#[derive(Clone, Debug)]
pub struct LauncherConfig {
    pub serve_user: String,
    pub agent_user: String,
    pub socket: PathBuf,
    pub projects_root: PathBuf,
    pub agent_home: PathBuf,
    pub dune_bin: PathBuf,
    /// The folder of the daemon's MCP socket (`/run/dune-mcp`), made for serve and the agents.
    pub mcp_dir: PathBuf,
    /// The nixpkgs revision of every Nix command (`github:NixOS/nixpkgs/<40 hex digits>`).
    pub nixpkgs: String,
    /// The folder of the links to the projects' built package sets (made `root:root` 0755).
    pub envs_dir: PathBuf,
    /// Serve's `HOME` (`$DUNE_DATA_DIR`).
    pub data_dir: Option<PathBuf>,
    /// Arguments for `dune serve`.
    pub serve_args: Vec<OsString>,
}

/// The name of the daemon's MCP socket inside the MCP folder.
const MCP_SOCKET: &str = "mcp.sock";

/// Where `nix` is when root's `PATH` has none (the system-wide profile of the Docker image).
const NIX_FALLBACK: &str = "/nix/var/nix/profiles/default/bin/nix";

const HOST_ROOT_WARNING: &str = "container root is host root: /proc/sys is writable from the \
    container; use rootless Docker or userns-remap (docs/adr/0001-agent-sandbox-in-docker.md)";

/// Runs the launcher until SIGTERM or SIGINT.
pub async fn run(config: LauncherConfig) -> io::Result<()> {
    check_nixpkgs(&config.nixpkgs).map_err(io::Error::other)?;

    if !rustix::process::geteuid().is_root() {
        return Err(io::Error::other("the launcher must run as root"));
    }

    let mut stop = StopSignal::new()?;

    warn_if_host_root();
    check_serve_args(&config.serve_args).map_err(io::Error::other)?;

    let passwd = std::fs::read_to_string("/etc/passwd")?;
    let ctx = Arc::new(context(&config, &passwd)?);

    warn_if_unaudited_git(&ctx.git).await;

    let home = serve_home(config.data_dir.as_deref(), &passwd, &config.serve_user)
        .ok_or_else(|| io::Error::other(format!("{} has no home", config.serve_user)))?;

    // Before the umask below: missing parents of the socket dir (such as /run) must stay
    // reachable. The socket dir and the socket get their modes explicitly.
    let listener = bind_socket(&config.socket, ctx.serve.gid)?;

    make_dir(&config.mcp_dir, mcp_dir_owner(&ctx.serve, &ctx.agent))?;
    make_dir(
        &config.envs_dir,
        DirOwner {
            uid: 0,
            gid: 0,
            mode: 0o755,
        },
    )?;

    // Everything started from here (serve, holders, git) creates private files by default.
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));

    tracing::info!(socket = %config.socket.display(), "launcher listening");

    let server = tokio::spawn(server::serve(listener, Arc::clone(&ctx)));
    let spec = ServeSpec {
        setpriv: ctx.setpriv.clone(),
        serve_user: config.serve_user.clone(),
        dune_bin: config.dune_bin.clone(),
        home,
        socket: config.socket.clone(),
        agent_user: config.agent_user.clone(),
        mcp_socket: config.mcp_dir.join(MCP_SOCKET),
        nixpkgs: config.nixpkgs.clone(),
        args: config.serve_args.clone(),
    };

    // The socket closes as soon as the stop signal arrives: no spawn starts during shutdown.
    supervise::run(&spec, &ctx.holders, &ctx.pending, &mut stop, || {
        server.abort();
        let _ = std::fs::remove_file(&config.socket);
    })
    .await;

    Ok(())
}

/// A git other than the audited one may run what `GIT_BASE_ARGS` does not turn off: say so,
/// without refusing to start.
async fn warn_if_unaudited_git(git: &Path) {
    let ran = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        tokio::process::Command::new(git)
            .arg("--version")
            .env_clear()
            .current_dir("/")
            .kill_on_drop(true)
            .output(),
    )
    .await;

    let found = match ran {
        Ok(Ok(output)) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Ok(Err(error)) => error.to_string(),
        Err(_) => "no answer within 10 s".to_owned(),
    };

    if let Some(warning) = unaudited_git_warning(&found) {
        tracing::warn!("{warning}");
    }
}

fn warn_if_host_root() {
    match std::fs::read_to_string("/proc/self/uid_map") {
        Ok(map) if root_is_host_root(&map) => tracing::warn!("{HOST_ROOT_WARNING}"),
        Ok(_) => {}
        Err(error) => tracing::debug!(%error, "cannot read /proc/self/uid_map"),
    }
}

fn context(config: &LauncherConfig, passwd: &str) -> io::Result<Context> {
    let path = std::env::var("PATH").unwrap_or_default();
    let agent = identity(passwd, &config.agent_user)?;
    let serve = identity(passwd, &config.serve_user)?;

    check_users(&agent, &serve).map_err(io::Error::other)?;

    Ok(Context {
        projects_root: config.projects_root.clone(),
        agent_home: config.agent_home.clone(),
        dune_bin: config.dune_bin.clone(),
        mcp_dir: config.mcp_dir.clone(),
        agent,
        serve,
        setpriv: program(&path, "setpriv")?,
        bwrap: program(&path, "bwrap")?,
        sh: program(&path, "sh")?,
        git: program(&path, "git")?,
        holders: Holders::default(),
        pending: Pending::default(),
        nix: find_program(&path, "nix").unwrap_or_else(|| PathBuf::from(NIX_FALLBACK)),
        nixpkgs: config.nixpkgs.clone(),
        profiles_root: PathBuf::from(PROFILES_ROOT),
        engine_slot: EngineSlot::default(),
        envs_dir: config.envs_dir.clone(),
    })
}

fn identity(passwd: &str, name: &str) -> io::Result<Identity> {
    let (uid, gid) = lookup_user(passwd, name)
        .ok_or_else(|| io::Error::other(format!("no user {name} in /etc/passwd")))?;

    if uid == 0 {
        return Err(io::Error::other(format!("{name} must not be root")));
    }

    Ok(Identity {
        name: name.to_owned(),
        uid,
        gid,
    })
}

fn program(path: &str, name: &str) -> io::Result<PathBuf> {
    find_program(path, name).ok_or_else(|| io::Error::other(format!("{name} is not on PATH")))
}

/// Creates the socket dir (`root:<group>` 0750) and the socket (`root:<group>` 0660). Only
/// root and the serve group can reach it; agents cannot even enter the dir.
fn bind_socket(socket: &Path, group: u32) -> io::Result<UnixListener> {
    let dir = socket
        .parent()
        .ok_or_else(|| io::Error::other("the socket path has no folder"))?;

    std::fs::create_dir_all(dir)?;
    restrict(dir, group, 0o750)?;
    remove_stale(socket)?;

    let listener = UnixListener::bind(socket)?;

    restrict(socket, group, 0o660)?;

    Ok(listener)
}

fn restrict(path: &Path, group: u32, mode: u32) -> io::Result<()> {
    rustix::fs::chown(path, Some(Uid::ROOT), Some(Gid::from_raw(group)))?;
    std::fs::set_permissions(path, Permissions::from_mode(mode))
}

/// A socket left by an earlier launcher is removed; anything else at the path is an error.
fn remove_stale(socket: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(socket) {
        Ok(meta) if meta.file_type().is_socket() => std::fs::remove_file(socket),
        Ok(_) => Err(io::Error::other(format!(
            "{} exists and is not a socket",
            socket.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
