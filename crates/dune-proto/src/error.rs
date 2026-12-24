use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Machine-readable failure category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    UnknownCommand,
    Unauthorized,
    NotAvailable,
    UnsupportedProtocol,
    RateLimited,
    Internal,
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Payload of an `error` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorData {
    pub id: Option<String>,
    pub code: ErrorCode,
    pub message: String,
}
