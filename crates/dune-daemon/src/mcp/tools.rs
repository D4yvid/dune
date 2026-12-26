//! The tools `dune mcp` forwards to the daemon.

use dune_store::sessions::SessionRow;
use serde_json::Value;

use crate::server::SharedState;

/// Runs `tool` for `session`. `Err` is the text the agent sees as the tool's error.
/// Every session gets every tool: roles arrive with milestone 2.
pub(crate) async fn dispatch(
    _state: &SharedState,
    _session: &SessionRow,
    tool: &str,
    _args: Value,
) -> Result<String, String> {
    match tool {
        "env_build" => Err("env_build is not available yet".to_owned()),
        other => Err(format!("unknown tool: {other}")),
    }
}
