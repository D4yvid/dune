//! The `pwd` turn: the agent says where it runs.

use super::{Inner, end_turn};
use crate::Done;

impl Inner {
    /// `"cwd: <current dir>"`, then the end of the turn.
    pub(super) fn pwd(&self, done: Done) {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|error| format!("unknown ({error})"));

        self.chunk(&format!("cwd: {cwd}"));
        end_turn(done);
    }
}
