//! The tools `dune mcp` forwards to the daemon.

use dune_store::sessions::SessionRow;
use serde_json::Value;

use crate::agents::envs;
use crate::server::SharedState;

/// Runs `tool` for `session`. `Err` is the text the agent sees as the tool's error.
/// Every session gets every tool: roles arrive with milestone 2.
pub(crate) async fn dispatch(
    state: &SharedState,
    session: &SessionRow,
    tool: &str,
    _args: Value,
) -> Result<String, String> {
    match tool {
        "env_build" => envs::build_for_session(state, session).await,
        other => Err(format!("unknown tool: {other}")),
    }
}
