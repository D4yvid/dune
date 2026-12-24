use serde::{Deserialize, Serialize};

/// Machine-readable failure category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    Unknown,
}

/// Payload of an `error` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorData {
    pub id: Option<String>,
    pub code: ErrorCode,
    pub message: String,
}
