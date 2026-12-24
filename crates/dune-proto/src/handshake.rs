use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// First client frame: protocol version and optional resume point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Hello {
    pub protocol: u32,
    pub client: String,
    pub resume_from: Option<u64>,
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
        } = wire;

        Self {
            protocol_min,
            protocol_max,
            head_seq,
            server_version,
            fixtures,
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
        }
    }
}
