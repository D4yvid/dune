use serde::{Deserialize, Serialize};

use crate::event::Event;

/// Server-to-client message wrapper; `ts` is unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub v: u32,
    pub seq: u64,
    pub ts: u64,
    #[serde(flatten)]
    pub event: Event,
}
