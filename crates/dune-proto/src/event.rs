use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::error::ErrorData;
use crate::reply::ResultData;

/// A server event, tagged by `type` with its payload under `data`.
///
/// Decoding is lenient: any unknown `type` becomes [`Event::Unknown`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "data")]
pub enum Event {
    #[serde(rename = "result")]
    Result(ResultData),
    #[serde(rename = "error")]
    Error(ErrorData),
    #[serde(rename = "resync")]
    Resync { head_seq: u64 },
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Deserialize)]
struct RawEvent {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    data: Value,
}

#[derive(Deserialize)]
struct ResyncData {
    head_seq: u64,
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawEvent::deserialize(deserializer)?;

        match raw.kind.as_str() {
            "result" => ResultData::deserialize(raw.data)
                .map(Event::Result)
                .map_err(D::Error::custom),
            "error" => ErrorData::deserialize(raw.data)
                .map(Event::Error)
                .map_err(D::Error::custom),
            "resync" => ResyncData::deserialize(raw.data)
                .map(|d| Event::Resync {
                    head_seq: d.head_seq,
                })
                .map_err(D::Error::custom),
            _ => Ok(Event::Unknown),
        }
    }
}
