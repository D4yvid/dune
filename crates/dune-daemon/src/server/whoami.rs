//! `GET /v1/auth/session`: tells the PWA whether this device is still signed in.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use dune_proto::ErrorCode;

use super::SharedState;
use super::http::error_response;
use super::limits::ClientIp;
use super::ws::{check_token, token_from};
use crate::auth;

/// The device behind the token (Bearer or the device cookie), or `401`.
pub(crate) async fn session(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
) -> Response {
    let Some(token) = token_from(&headers) else {
        return error_response(StatusCode::UNAUTHORIZED, ErrorCode::Unauthorized);
    };

    match check_token(&state, ip, &auth::hash_token(token)).await {
        Ok(device) => (
            [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
            Json(serde_json::json!({
                "device_id": device.id,
                "device_name": device.name,
            })),
        )
            .into_response(),
        Err(response) => response,
    }
}
