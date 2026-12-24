use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// First client frame: protocol version and optional resume point.
///
/// `resume_from` only replays when `resume_run` names the daemon run that
/// produced that sequence number (the `run_id` of an earlier `welcome`);
/// otherwise the server answers with `resync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Hello {
    pub protocol: u32,
    pub client: String,
    pub resume_from: Option<u64>,
    pub resume_run: Option<String>,
}

/// Server answer to `hello`, serialized as `{"type":"welcome",...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(from = "WelcomeWire", into = "WelcomeWire")]
#[ts(export, as = "WelcomeWire")]
pub struct Welcome {
    pub protocol_min: u32,
    pub protocol_max: u32,
    pub head_seq: u64,
    pub server_version: String,
    pub fixtures: bool,
    /// Random id of this daemon run; sequence numbers restart with each run.
    pub run_id: String,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "type", rename = "welcome")]
enum WelcomeWire {
    #[serde(rename = "welcome")]
    Welcome {
        protocol_min: u32,
        protocol_max: u32,
        head_seq: u64,
        server_version: String,
        fixtures: bool,
        run_id: String,
    },
}

impl From<WelcomeWire> for Welcome {
    fn from(wire: WelcomeWire) -> Self {
        let WelcomeWire::Welcome {
            protocol_min,
            protocol_max,
            head_seq,
            server_version,
            fixtures,
            run_id,
        } = wire;

        Self {
            protocol_min,
            protocol_max,
            head_seq,
            server_version,
            fixtures,
            run_id,
        }
    }
}

impl From<Welcome> for WelcomeWire {
    fn from(w: Welcome) -> Self {
        Self::Welcome {
            protocol_min: w.protocol_min,
            protocol_max: w.protocol_max,
            head_seq: w.head_seq,
            server_version: w.server_version,
            fixtures: w.fixtures,
            run_id: w.run_id,
        }
    }
}
