//! The MCP servers dune hands an engine (`session/new` `mcpServers`), and how each engine
//! takes them: a config file for Claude Code, `config.mcp_servers` for Codex.

use std::fmt;
use std::io::Write;
use std::path::Path;

use rustix::fs::OFlags;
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
    let Some(text) = read_project_json(&folder.join(".mcp.json")) else {
        return Map::new();
    };

    let root = match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(mut root)) => root.remove("mcpServers"),
        Ok(_) => {
            tracing::warn!("the project's .mcp.json is not a JSON object");

            return Map::new();
        }
        Err(error) => {
            tracing::warn!(%error, "the project's .mcp.json is not valid JSON");

            return Map::new();
        }
    };

    let Some(Value::Object(entries)) = root else {
        return Map::new();
    };

    entries
        .into_iter()
        .filter(|(name, entry)| {
            let usable = entry["command"].is_string() || entry["url"].is_string();

            if !usable {
                tracing::warn!(
                    name,
                    "a project MCP server without a command or url was dropped"
                );
            }

            usable
        })
        .collect()
}

/// Logs why the project's `.mcp.json` was skipped.
fn skipped<T>(reason: &dyn fmt::Display) -> Option<T> {
    tracing::warn!(%reason, "the project's .mcp.json was skipped");

    None
}

/// The project's `.mcp.json`, up to the cap. It is opened once, without following a symlink
/// and without blocking on a FIFO, and the open file is checked: `None` when it is missing, is
/// not a regular file, is over the cap or cannot be read.
fn read_project_json(path: &Path) -> Option<String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;

    let flags = (OFlags::NOFOLLOW | OFlags::NONBLOCK).bits();
    let opened = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(i32::try_from(flags).unwrap_or(0))
        .open(path);

    let file = match opened {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => return skipped(&error),
    };

    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return skipped(&"not a regular file");
    }

    let mut text = String::new();
    let read = file.take(MAX_PROJECT_JSON + 1).read_to_string(&mut text);

    if let Err(error) = read {
        return skipped(&error);
    }

    if u64::try_from(text.len()).is_ok_and(|len| len <= MAX_PROJECT_JSON) {
        Some(text)
    } else {
        skipped(&format_args!("over the {MAX_PROJECT_JSON} byte cap"))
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
mod tests;
