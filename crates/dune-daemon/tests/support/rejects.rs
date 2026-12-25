//! What a refused WebSocket upgrade looks like.

use tokio_tungstenite::tungstenite;

use super::WsClient;

/// HTTP status of a rejected upgrade.
pub fn rejected_status(result: Result<WsClient, tungstenite::Error>) -> u16 {
    rejected(result).0
}

/// HTTP status, JSON body and `Retry-After` of a rejected upgrade.
pub fn rejected(
    result: Result<WsClient, tungstenite::Error>,
) -> (u16, serde_json::Value, Option<String>) {
    match result {
        Err(tungstenite::Error::Http(response)) => {
            let body = response
                .body()
                .as_deref()
                .and_then(|body| serde_json::from_slice(body).ok())
                .unwrap_or_default();

            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);

            (response.status().as_u16(), body, retry_after)
        }
        Err(other) => panic!("unexpected error: {other}"),
        Ok(_) => panic!("upgrade unexpectedly succeeded"),
    }
}
