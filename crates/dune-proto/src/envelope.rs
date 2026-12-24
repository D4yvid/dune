use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::event::Event;

/// Server-to-client message wrapper; `ts` is unix milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Envelope {
    pub v: u32,
    pub seq: u64,
    pub ts: u64,
    #[serde(flatten)]
    #[ts(flatten)]
    pub event: Event,
}
