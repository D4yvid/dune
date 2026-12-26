//! The ACP entry that starts dune's own MCP server inside an agent's sandbox.

use std::path::Path;

use serde_json::{Value, json};

/// The `mcpServers` entry of `session/new` for `dune mcp`. The token goes in the environment,
/// never on the command line. `base` is the base branch of a worktree session.
#[must_use]
pub fn dune_mcp_server(dune_bin: &Path, socket: &Path, token: &str, base: Option<&str>) -> Value {
    let mut env = vec![
        json!({"name": "DUNE_MCP_SOCKET", "value": socket.display().to_string()}),
        json!({"name": "DUNE_MCP_TOKEN", "value": token}),
    ];

    if let Some(base) = base {
        env.push(json!({"name": "DUNE_BASE_BRANCH", "value": base}));
    }

    json!({
        "name": "dune",
        "command": dune_bin.display().to_string(),
        "args": ["mcp"],
        "env": env,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_carries_the_socket_and_token_in_env_only() {
        let entry = dune_mcp_server(
            Path::new("/bin/dune"),
            Path::new("/run/m.sock"),
            "tok",
            None,
        );

        assert_eq!(entry["name"], "dune");
        assert_eq!(entry["command"], "/bin/dune");
        assert_eq!(entry["args"], json!(["mcp"]));
        assert_eq!(
            entry["env"],
            json!([
                {"name": "DUNE_MCP_SOCKET", "value": "/run/m.sock"},
                {"name": "DUNE_MCP_TOKEN", "value": "tok"},
            ])
        );
    }

    #[test]
    fn a_worktree_base_is_added() {
        let entry = dune_mcp_server(Path::new("d"), Path::new("s"), "t", Some("main"));

        assert_eq!(
            entry["env"][2],
            json!({"name": "DUNE_BASE_BRANCH", "value": "main"})
        );
    }
}
