//! The connection from `dune mcp` to the daemon, over a token-checked Unix socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::McpError;

/// The longest line either side may send.
const LINE_MAX: u64 = 1024 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Bridge {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
}

impl Bridge {
    /// Connects and presents the token. A refused token is an error carrying the daemon's reason.
    pub fn connect(socket: &Path, token: &str) -> Result<Self, McpError> {
        let stream = UnixStream::connect(socket)?;
        let writer = stream.try_clone()?;
        let mut bridge = Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 1,
        };

        bridge.writer.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
        bridge.send(&json!({"v": 1, "token": token}))?;
        let hello = bridge.receive().map_err(McpError::Bridge)?;
        bridge.writer.set_read_timeout(None)?;

        if hello["ok"].as_bool() == Some(true) {
            return Ok(bridge);
        }
        let code = hello["error"].as_str().unwrap_or("refused");
        let message = hello["message"]
            .as_str()
            .unwrap_or("the daemon refused the token");

        Err(McpError::Bridge(format!("{code}: {message}")))
    }

    /// Calls a daemon-side tool. `Err` is the tool's error text.
    pub fn call(&mut self, tool: &str, args: Value) -> Result<String, String> {
        let id = self.next_id;

        self.next_id += 1;
        self.send(&json!({"id": id, "tool": tool, "args": args}))
            .map_err(|err| format!("bridge: {err}"))?;
        let reply = self.receive()?;

        if reply["id"].as_u64() != Some(id) {
            return Err("bridge: the daemon answered another request".to_owned());
        }
        let text = reply["text"].as_str().unwrap_or_default().to_owned();

        if reply["ok"].as_bool() == Some(true) {
            Ok(text)
        } else {
            Err(text)
        }
    }

    fn send(&mut self, message: &Value) -> Result<(), McpError> {
        writeln!(self.writer, "{message}")?;
        self.writer.flush()?;

        Ok(())
    }

    fn receive(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        let read = self
            .reader
            .by_ref()
            .take(LINE_MAX + 1)
            .read_line(&mut line)
            .map_err(|err| format!("bridge: {err}"))?;

        if read == 0 {
            return Err("bridge: the daemon closed the connection".to_owned());
        }

        if !line.ends_with('\n') && u64::try_from(read).is_ok_and(|n| n > LINE_MAX) {
            return Err("bridge: the daemon sent a line over 1 MiB".to_owned());
        }

        serde_json::from_str(&line).map_err(|err| format!("bridge: unreadable answer: {err}"))
    }
}
