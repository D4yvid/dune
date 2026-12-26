//! What the fake agent does for each prompt word; each word is one arm here.

use std::sync::Arc;

use super::{Inner, crash, end_turn};
use crate::Done;
use crate::fake_script::Script;

const MIB: usize = 1 << 20;

impl Inner {
    /// Runs the turn `script` asks for; `done` ends it.
    pub(super) fn dispatch(this: &Arc<Self>, script: Script, done: Done) {
        match script {
            Script::Echo(text) => this.echo(&text, done),
            Script::Sleep(secs) => Self::sleep(this, secs, done),
            Script::Crash => crash(),
            Script::Flood(mib) => {
                this.chunk(&"x".repeat(mib * MIB));
                end_turn(done);
            }
            Script::Ask => this.ask(done),
            Script::Instructions => {
                this.chunk(&this.instructions);
                end_turn(done);
            }
            Script::Pwd => this.pwd(done),
            Script::McpServers => this.mcp_servers(done),
            Script::McpEnv => this.mcp_env(done),
            Script::Mcp { tool, args } => Self::mcp_call(this, tool, args, done),
        }
    }
}
