//! What the fake agent does for a prompt text; see the keywords in `fake.rs`.

const MAX_FLOOD_MIB: usize = 1024;

pub(crate) enum Script {
    Echo(String),
    Sleep(u64),
    Crash,
    Flood(usize),
    Ask,
    Instructions,
    Pwd,
    /// `mcp-servers`: echo the servers `session/new` carried.
    McpServers,
    /// `mcp-env`: echo the env of the first server.
    McpEnv,
    /// `mcp <tool> <json args>`: call a tool on the first server.
    Mcp {
        tool: String,
        args: String,
    },
}

impl Script {
    pub(crate) fn parse(text: &str) -> Self {
        let text = text.trim();
        let number = |prefix: &str| text.strip_prefix(prefix)?.trim().parse::<u64>().ok();

        if text == "crash" {
            Self::Crash
        } else if text == "ask" {
            Self::Ask
        } else if text == "instructions" {
            Self::Instructions
        } else if text == "pwd" {
            Self::Pwd
        } else if text == "mcp-servers" {
            Self::McpServers
        } else if text == "mcp-env" {
            Self::McpEnv
        } else if let Some((tool, args)) = mcp_call(text) {
            Self::Mcp { tool, args }
        } else if let Some(secs) = number("sleep ") {
            Self::Sleep(secs)
        } else if let Some(mib) = number("flood ") {
            Self::Flood(usize::try_from(mib).map_or(MAX_FLOOD_MIB, |mib| mib.min(MAX_FLOOD_MIB)))
        } else {
            Self::Echo(text.to_owned())
        }
    }
}

/// `mcp <tool> <json args>`: the tool name and the arguments text (`{}` when none).
fn mcp_call(text: &str) -> Option<(String, String)> {
    let rest = text.strip_prefix("mcp ")?.trim();
    let (tool, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, "{}"));

    (!tool.is_empty()).then(|| (tool.to_owned(), args.trim().to_owned()))
}
