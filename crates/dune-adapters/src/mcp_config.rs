//! The MCP servers dune hands an engine (`session/new` `mcpServers`), and how each engine
//! takes them: a config file for Claude Code, `config.mcp_servers` for Codex.

use std::fmt;
use std::io::Write;
use std::path::Path;

use serde_json::{Map, Value, json};
use tempfile::NamedTempFile;

/// Tool calls may wait this long (`env_build`, `task_wait`): Claude Code's `MCP_TOOL_TIMEOUT`,
/// in milliseconds.
pub(crate) const CLAUDE_TOOL_TIMEOUT_MS: &str = "3600000";
/// Codex's `tool_timeout_sec` for each dune server.
const CODEX_TOOL_TIMEOUT_SEC: u64 = 3600;
/// Codex's `startup_timeout_sec` for each dune server.
const CODEX_STARTUP_TIMEOUT_SEC: u64 = 60;
/// The most of a project's `.mcp.json` that is read.
const MAX_PROJECT_JSON: u64 = 1 << 20;

/// A stdio MCP server the engine starts.
#[derive(Clone, PartialEq)]
pub struct McpServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// The env values hold the MCP token, so a `Debug` print never shows them.
impl fmt::Debug for McpServer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.env.iter().map(|(name, _)| name.as_str()).collect();

        formatter
            .debug_struct("McpServer")
            .field("name", &self.name)
            .field("command", &self.command)
            .field("args", &self.args)
            .field("env", &names)
            .finish()
    }
}

impl McpServer {
    /// One `mcpServers` entry; `None` unless it is stdio-shaped.
    fn from_value(entry: &Value) -> Option<Self> {
        let kind = entry["type"].as_str().unwrap_or("stdio");
        let name = entry["name"].as_str().filter(|name| !name.is_empty());
        let command = entry["command"]
            .as_str()
            .filter(|command| !command.is_empty());

        let (true, Some(name), Some(command)) = (kind == "stdio", name, command) else {
            return None;
        };

        let args = entry["args"]
            .as_array()
            .map(|args| {
                args.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let env = entry["env"]
            .as_array()
            .map(|env| env.iter().filter_map(env_pair).collect())
            .unwrap_or_default();

        Some(Self {
            name: name.to_owned(),
            command: command.to_owned(),
            args,
            env,
        })
    }

    fn env_map(&self) -> Map<String, Value> {
        self.env
            .iter()
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect()
    }

    /// Claude Code's `.mcp.json` shape.
    fn claude_entry(&self) -> Value {
        json!({"type": "stdio", "command": self.command, "args": self.args, "env": self.env_map()})
    }

    /// Codex's `config.mcp_servers.<name>` shape, with the long timeouts.
    fn codex_entry(&self) -> Value {
        json!({
            "command": self.command,
            "args": self.args,
            "env": self.env_map(),
            "startup_timeout_sec": CODEX_STARTUP_TIMEOUT_SEC,
            "tool_timeout_sec": CODEX_TOOL_TIMEOUT_SEC,
        })
    }
}

fn env_pair(entry: &Value) -> Option<(String, String)> {
    Some((
        entry["name"].as_str()?.to_owned(),
        entry["value"].as_str()?.to_owned(),
    ))
}

/// The stdio servers of `params.mcpServers`; the others are skipped with a warning.
pub(crate) fn from_params(params: &Value) -> Vec<McpServer> {
    let Some(entries) = params["mcpServers"].as_array() else {
        return Vec::new();
    };

    entries
        .iter()
        .filter_map(|entry| {
            let server = McpServer::from_value(entry);

            if server.is_none() {
                tracing::warn!(name = ?entry["name"], "an MCP server that is not stdio was skipped");
            }

            server
        })
        .collect()
}

/// Codex's `config.mcp_servers`, `None` when there are no servers.
pub(crate) fn codex_servers(servers: &[McpServer]) -> Option<Value> {
    if servers.is_empty() {
        return None;
    }

    let entries: Map<String, Value> = servers
        .iter()
        .map(|server| (server.name.clone(), server.codex_entry()))
        .collect();

    Some(Value::Object(entries))
}

/// Claude Code's `--mcp-config` content: the project's `.mcp.json` servers, then dune's, so
/// dune's names win.
pub(crate) fn claude_config(servers: &[McpServer], folder: &Path) -> Value {
    let mut all = project_servers(folder);

    for server in servers {
        all.insert(server.name.clone(), server.claude_entry());
    }

    json!({"mcpServers": all})
}

fn project_servers(folder: &Path) -> Map<String, Value> {
    let path = folder.join(".mcp.json");
    let read = std::fs::File::open(&path).and_then(|file| {
        let mut text = String::new();

        std::io::Read::read_to_string(&mut std::io::Read::take(file, MAX_PROJECT_JSON), &mut text)?;

        Ok(text)
    });

    let parsed = match read {
        Ok(text) => serde_json::from_str::<Value>(&text).ok(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Map::new(),
        Err(error) => {
            tracing::warn!(%error, "the project's .mcp.json could not be read");

            return Map::new();
        }
    };

    match parsed {
        Some(Value::Object(mut root)) => match root.remove("mcpServers") {
            Some(Value::Object(servers)) => servers,
            _ => Map::new(),
        },
        _ => {
            tracing::warn!("the project's .mcp.json is not a JSON object");

            Map::new()
        }
    }
}

/// Writes Claude's config to a 0600 temp file that lives as long as the returned handle.
pub(crate) fn write_claude_config(
    servers: &[McpServer],
    folder: &Path,
) -> std::io::Result<NamedTempFile> {
    let mut file = NamedTempFile::new()?;

    serde_json::to_writer(&mut file, &claude_config(servers, folder))?;
    file.flush()?;

    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_reads_stdio_mcp_servers_and_skips_others() {
        let params = json!({"mcpServers": [
            {"name": "dune", "command": "/bin/dune", "args": ["mcp"],
             "env": [{"name": "A", "value": "1"}, {"name": "bad"}]},
            {"type": "http", "name": "remote", "url": "https://x", "headers": []},
            {"name": "nocommand"},
            {"command": "noname"},
        ]});

        let servers = from_params(&params);

        assert_eq!(
            servers,
            [McpServer {
                name: "dune".to_owned(),
                command: "/bin/dune".to_owned(),
                args: vec!["mcp".to_owned()],
                env: vec![("A".to_owned(), "1".to_owned())],
            }]
        );
        assert!(from_params(&json!({})).is_empty());
    }

    #[test]
    fn debug_never_shows_env_values() {
        let params = json!({"mcpServers": [{"name": "d", "command": "c",
            "env": [{"name": "DUNE_MCP_TOKEN", "value": "s3cret"}]}]});
        let shown = format!("{:?}", from_params(&params));

        assert!(shown.contains("DUNE_MCP_TOKEN"));
        assert!(!shown.contains("s3cret"));
    }
}
