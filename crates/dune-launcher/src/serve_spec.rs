//! How `dune serve` is started: its command line, its `HOME` and the arguments it must not get.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::users::lookup_home;

/// How `dune serve` is started.
#[derive(Clone, Debug)]
pub struct ServeSpec {
    pub setpriv: PathBuf,
    pub serve_user: String,
    pub dune_bin: PathBuf,
    /// Serve's `HOME`: the data dir, else the serve user's home (see [`serve_home`]).
    pub home: PathBuf,
    /// The launcher socket, passed as `--launcher`.
    pub socket: PathBuf,
    /// The agent user and the MCP socket, passed to serve as `DUNE_AGENT_USER` and
    /// `DUNE_MCP_SOCKET` (the dune binary goes as `DUNE_BIN`).
    pub agent_user: String,
    pub mcp_socket: PathBuf,
    /// The pinned nixpkgs, passed to serve as `DUNE_NIXPKGS`.
    pub nixpkgs: String,
    /// The arguments after `--` on the launcher's command line.
    pub args: Vec<OsString>,
}

/// `setpriv --reuid <user> --regid <user> --init-groups env HOME=<home> DUNE_BIN=<dune>
/// DUNE_AGENT_USER=<agent> DUNE_MCP_SOCKET=<socket> DUNE_NIXPKGS=<pin> <dune> serve <args>
/// --launcher <socket>`.
pub fn serve_argv(spec: &ServeSpec) -> Vec<OsString> {
    let user = spec.serve_user.as_str();
    let mut argv: Vec<OsString> = vec![
        spec.setpriv.clone().into(),
        "--reuid".into(),
        user.into(),
        "--regid".into(),
        user.into(),
        "--init-groups".into(),
    ];

    let mut home = OsString::from("HOME=");

    home.push(&spec.home);
    argv.extend(["env".into(), home]);
    argv.push(env_pair("DUNE_BIN", spec.dune_bin.as_os_str()));
    argv.push(env_pair("DUNE_AGENT_USER", spec.agent_user.as_ref()));
    argv.push(env_pair("DUNE_MCP_SOCKET", spec.mcp_socket.as_os_str()));
    argv.push(env_pair("DUNE_NIXPKGS", spec.nixpkgs.as_ref()));
    argv.extend([spec.dune_bin.clone().into(), "serve".into()]);
    argv.extend(spec.args.iter().cloned());
    argv.extend(["--launcher".into(), spec.socket.clone().into()]);

    argv
}

fn env_pair(name: &str, value: &std::ffi::OsStr) -> OsString {
    let mut pair = OsString::from(name);

    pair.push("=");
    pair.push(value);

    pair
}

/// Serve's `HOME`: the data dir when set, else the serve user's home in passwd-format
/// `passwd` (never root's own `HOME`).
pub fn serve_home(data_dir: Option<&Path>, passwd: &str, serve_user: &str) -> Option<PathBuf> {
    data_dir
        .map(Path::to_path_buf)
        .or_else(|| lookup_home(passwd, serve_user))
}

/// Flags the launcher sets for serve itself (the socket flag by environment): one among the
/// serve arguments is refused.
const RESERVED: [&str; 2] = ["--launcher", "--mcp-socket"];

pub fn check_serve_args(args: &[OsString]) -> Result<(), String> {
    for arg in args {
        let arg = arg.to_string_lossy();

        if let Some(flag) = RESERVED
            .iter()
            .find(|flag| arg == **flag || arg.starts_with(&format!("{flag}=")))
        {
            return Err(format!(
                "do not pass {flag} to dune serve: the launcher sets it itself"
            ));
        }
    }

    Ok(())
}
