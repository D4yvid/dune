//! The daemon's MCP socket: the `dune mcp` server of each agent calls back through it.

mod conn;
pub mod listener;
mod reply;
pub mod token;
pub mod tools;

pub use listener::McpService;
