use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Machine-readable failure category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    UnknownCommand,
    Unauthorized,
    /// Authenticated or not, the request is not allowed (for example a
    /// WebSocket from an origin that is not listed).
    Forbidden,
    NotAvailable,
    UnsupportedProtocol,
    RateLimited,
    /// The server is at capacity (for example its session cap); try again
    /// later.
    Busy,
    Internal,
    /// A name or path is already taken.
    Conflict,
    /// Decode-only sentinel for a code this build does not know; never sent
    /// on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Payload of an `error` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ErrorData {
    pub id: Option<String>,
    pub code: ErrorCode,
    pub message: String,
}
