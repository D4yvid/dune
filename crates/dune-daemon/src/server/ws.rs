//! `GET /v1/ws`: origin, failure-limit and token checks, then the upgrade.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use dune_proto::ErrorCode;
use dune_store::devices;

use super::SharedState;
use super::http::{DEVICE_COOKIE, error_response};
use super::limits::{ClientIp, rate_limited};
use super::session;
use crate::auth;
use crate::hub::now_ms;

/// Largest text message a client may send.
pub(crate) const MAX_MESSAGE: usize = 1024 * 1024;
/// What the WebSocket library reads at most, per frame and per message: a
/// session may buffer this much. A message up to this size is read whole and,
/// when over [`MAX_MESSAGE`], answered with close code 1009, so a client that
/// overshoots by up to 1 MiB learns why. The library checks a frame's length
/// from its header, so a bigger frame fails the read before its payload is
/// buffered; the connection is then dropped without a close frame, because
/// the unread payload would turn the close into a TCP reset anyway.
const LIBRARY_LIMIT: usize = 2 * MAX_MESSAGE;
/// `Retry-After` when every session slot is taken.
const BUSY_RETRY_SECS: u32 = 1;

pub(crate) async fn upgrade(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !origin_allowed(&headers, &state.allowed_origins) {
        tracing::warn!("websocket refused: origin not allowed");

        return error_response(StatusCode::FORBIDDEN, ErrorCode::Forbidden);
    }

    let Some(token) = token_from(&headers) else {
        return error_response(StatusCode::UNAUTHORIZED, ErrorCode::Unauthorized);
    };

    let token_hash = auth::hash_token(token);

    let device_id = match check_token(&state, ip, &token_hash).await {
        Ok(device_id) => device_id,
        Err(response) => return response,
    };

    let Some(slot) = state.slots.try_take() else {
        tracing::warn!(%ip, "websocket refused: every session slot is taken");

        return unavailable();
    };

    // `None` when the device is at its cap: the session closes with 1013.
    let registration = state
        .connections
        .register(&device_id, state.max_device_sessions);

    ws.max_message_size(LIBRARY_LIMIT)
        .max_frame_size(LIBRARY_LIMIT)
        .on_upgrade(move |socket| session::run(socket, state, slot, registration, token_hash))
}

/// `503 {"code":"unavailable"}` with `Retry-After`.
fn unavailable() -> Response {
    let mut response = error_response(StatusCode::SERVICE_UNAVAILABLE, ErrorCode::Unavailable);

    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(BUSY_RETRY_SECS));

    response
}

/// Looks the token up unless `ip` already failed too often; an unknown token
/// counts as a failure, a valid one does not.
async fn check_token(
    state: &SharedState,
    ip: IpAddr,
    token_hash: &str,
) -> Result<String, Response> {
    let attempt = state
        .token_failures
        .try_begin(ip, Instant::now())
        .map_err(|wait| too_many_failures(ip, wait))?;

    match authenticate(state, token_hash).await {
        Ok(Some(device_id)) => Ok(device_id),
        Ok(None) => {
            attempt.fail(Instant::now());
            tracing::warn!(%ip, "websocket refused: unknown token");

            Err(error_response(
                StatusCode::UNAUTHORIZED,
                ErrorCode::Unauthorized,
            ))
        }
        Err(err) => Err(internal(&err)),
    }
}

fn too_many_failures(ip: IpAddr, wait: Duration) -> Response {
    tracing::warn!(%ip, "websocket refused: too many failed token checks");

    rate_limited(wait)
}

fn internal(err: &anyhow::Error) -> Response {
    tracing::error!(error = %err, "websocket authentication failed");

    error_response(StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
}

/// No `Origin` (a non-browser client) passes; a present one must be listed.
fn origin_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };

    origin
        .to_str()
        .is_ok_and(|origin| allowed.iter().any(|a| a == origin))
}

/// The device token from `Authorization: Bearer` or the device cookie.
fn token_from(headers: &HeaderMap) -> Option<&str> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));

    bearer
        .or_else(|| {
            headers
                .get_all(header::COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .flat_map(|value| value.split(';'))
                .find_map(|pair| {
                    pair.trim()
                        .strip_prefix(DEVICE_COOKIE)
                        .and_then(|rest| rest.strip_prefix('='))
                })
        })
        .filter(|token| !token.is_empty())
}

/// The device id for a token hash, touching `last_seen` on success.
async fn authenticate(state: &SharedState, token_hash: &str) -> anyhow::Result<Option<String>> {
    let hash = token_hash.to_owned();
    let found = state
        .read(move |reader| devices::device_by_token_hash(reader, &hash))
        .await?;

    let Some(device) = found else {
        return Ok(None);
    };

    let id = device.id.clone();

    state
        .store
        .write(move |tx| devices::touch_device(tx, &id, now_ms()))
        .await?;

    Ok(Some(device.id))
}
