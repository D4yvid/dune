//! The fake's MCP words: echo the servers it got, or call a tool on the first one.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Inner, end_turn};
use crate::Done;

/// The longest line a server may write.
const MAX_LINE: u64 = 1 << 20;
/// How long a whole call may take, unless the server's env sets `DUNE_FAKE_MCP_TIMEOUT_MS`.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);
const TIMEOUT_ENV: &str = "DUNE_FAKE_MCP_TIMEOUT_MS";

impl Inner {
    /// One `"mcp: <name> <command> <args>"` message per server.
    pub(super) fn mcp_servers(&self, done: Done) {
        for server in &self.mcp {
            self.chunk(&format!(
                "mcp: {} {} {}",
                server.name,
                server.command,
                server.args.join(" ")
            ));
        }

        end_turn(done);
    }

    /// One `"mcp-env: <name>=<value>"` message per env entry of the first server.
    pub(super) fn mcp_env(&self, done: Done) {
        for (name, value) in self.mcp.first().map_or(&[][..], |server| &server.env[..]) {
            self.chunk(&format!("mcp-env: {name}={value}"));
        }

        end_turn(done);
    }

    /// Calls `tool` on the first server on its own thread, then ends the turn.
    pub(super) fn mcp_call(this: &Arc<Self>, tool: String, args: String, done: Done) {
        let inner = Arc::clone(this);

        // The thread owns `done`; a failed spawn is the one case it is lost, and the turn then
        // never ends, which a test sees at once.
        let spawned = std::thread::Builder::new()
            .name("dune-fake-mcp".to_owned())
            .spawn(move || {
                let text = match inner.call_first(&tool, &args) {
                    Ok(text) => format!("mcp: {text}"),
                    Err(reason) => format!("mcp error: {reason}"),
                };

                inner.chunk(&text);
                end_turn(done);
            });

        if let Err(error) = spawned {
            tracing::error!(%error, "the fake could not start its MCP thread");
        }
    }

    fn call_first(&self, tool: &str, args: &str) -> Result<String, String> {
        let server = self.mcp.first().ok_or("no MCP server")?;
        let args: Value = serde_json::from_str(args).map_err(|error| error.to_string())?;
        let mut child = Command::new(&server.command)
            .args(&server.args)
            .envs(server.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| error.to_string())?;

        let timeout = server
            .env
            .iter()
            .find(|(name, _)| name == TIMEOUT_ENV)
            .and_then(|(_, value)| value.parse().ok())
            .map_or(DEFAULT_TIMEOUT, Duration::from_millis);
        let result = round_trip(&mut child, tool, &args, Instant::now() + timeout);

        child.kill().ok();
        child.wait().ok();

        result
    }
}

fn round_trip(
    child: &mut Child,
    tool: &str,
    args: &Value,
    deadline: Instant,
) -> Result<String, String> {
    let stdin = child.stdin.as_mut().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let lines = read_lines(stdout);

    send(
        stdin,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "dune-fake", "version": "0"},
        }}),
    )?;
    reply(&lines, 1, deadline)?;
    send(
        stdin,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )?;
    send(
        stdin,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": tool, "arguments": args}}),
    )?;

    let result = reply(&lines, 2, deadline)?;
    let text = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();

    if result["result"]["isError"] == true {
        return Err(text);
    }

    Ok(text)
}

fn send(stdin: &mut ChildStdin, message: &Value) -> Result<(), String> {
    writeln!(stdin, "{message}").map_err(|error| error.to_string())
}

/// Reads `stdout` line by line on its own thread, each line capped at `MAX_LINE`.
fn read_lines(stdout: impl Read + Send + 'static) -> Receiver<Result<String, String>> {
    let (sender, lines) = channel();

    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);

        loop {
            let mut line = String::new();
            let read = reader.by_ref().take(MAX_LINE).read_line(&mut line);
            let item = match read {
                Ok(0) => Err("the MCP server closed its output".to_owned()),
                Ok(_) if !line.ends_with('\n') && u64::try_from(line.len()) == Ok(MAX_LINE) => {
                    Err("line too long".to_owned())
                }
                Ok(_) => Ok(line),
                Err(error) => Err(error.to_string()),
            };

            let stop = item.is_err();

            if sender.send(item).is_err() || stop {
                return;
            }
        }
    });

    lines
}

/// The response to request `id`; other lines are skipped. `timeout` when `deadline` passes.
fn reply(
    lines: &Receiver<Result<String, String>>,
    id: u64,
    deadline: Instant,
) -> Result<Value, String> {
    loop {
        let wait = deadline.saturating_duration_since(Instant::now());
        let line = lines
            .recv_timeout(wait)
            .map_err(|_| "timeout".to_owned())??;

        let Ok(message) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };

        if message["id"] == id {
            if let Some(error) = message.get("error") {
                return Err(error.to_string());
            }

            return Ok(message);
        }
    }
}
