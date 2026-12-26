//! The dune daemon: CLI, HTTP and WebSocket server, auth and event hub.

pub mod agents;
pub mod auth;
pub mod cli;
pub mod client;
pub mod config;
pub mod fixtures;
pub mod hub;
pub mod limits;
pub mod mcp;
pub mod owner_env;
mod quota;
pub mod server;
