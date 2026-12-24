//! `POST /v1/auth/login`: password in, per-device token cookie out.

use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use dune_proto::ErrorCode;
use dune_store::{devices, owner};
use serde::Deserialize;

use super::SharedState;
use crate::auth;
use crate::hub::now_ms;
use crate::rate_limit::Attempt;

/// Cookie lifetime in seconds: 400 days, the longest browsers keep one.
/// The device itself stays valid on the server until it is revoked.
const COOKIE_MAX_AGE: u32 = 34_560_000;

/// Name of the cookie carrying the device token.
pub(crate) const DEVICE_COOKIE: &str = "dune_device";
const MAX_DEVICE_NAME: usize = 100;

#[derive(Deserialize)]
pub(crate) struct LoginRequest {
    password: String,
    device_name: String,
}

/// A JSON error body `{"code": ...}` with `status`.
pub(crate) fn error_response(status: StatusCode, code: ErrorCode) -> Response {
    (status, Json(serde_json::json!({ "code": code }))).into_response()
}

/// `GET /v1/health`: no auth, no rate limit.
pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

pub(crate) async fn login(
    State(state): State<SharedState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Result<Json<LoginRequest>, JsonRejection>,
) -> Response {
    let Ok(Json(request)) = request else {
        return error_response(StatusCode::BAD_REQUEST, ErrorCode::BadRequest);
    };

    match try_login(&state, peer.ip(), request).await {
        Ok(response) | Err(response) => response,
    }
}

async fn try_login(
    state: &SharedState,
    ip: IpAddr,
    request: LoginRequest,
) -> Result<Response, Response> {
    let name = device_name(&request.device_name)?;
    let attempt = begin_attempt(state, ip)?;
    let matches = password_matches(state, request.password)
        .await
        .map_err(|err| internal(&err))?;

    if !matches {
        attempt.fail(Instant::now());
        tracing::warn!(%ip, "login failed: wrong password");

        return Err(error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthorized,
        ));
    }

    let (device_id, token) = create_device(state, name.clone())
        .await
        .map_err(|err| internal(&err))?;

    tracing::info!(%ip, %device_id, device_name = %name, "device logged in");

    Ok(logged_in(&device_id, &token, state.insecure_http))
}

fn begin_attempt(state: &SharedState, ip: IpAddr) -> Result<Attempt<'_>, Response> {
    state.limiter.try_begin(ip, Instant::now()).ok_or_else(|| {
        tracing::warn!(%ip, "login refused: rate limited");

        error_response(StatusCode::TOO_MANY_REQUESTS, ErrorCode::RateLimited)
    })
}

fn device_name(given: &str) -> Result<String, Response> {
    let name = given.trim();

    if name.is_empty()
        || name.chars().count() > MAX_DEVICE_NAME
        || name.chars().any(char::is_control)
    {
        return Err(error_response(
            StatusCode::BAD_REQUEST,
            ErrorCode::BadRequest,
        ));
    }

    Ok(name.to_owned())
}

async fn password_matches(state: &SharedState, password: String) -> anyhow::Result<bool> {
    let reader = state.store.reader()?;
    let Some(phc) = owner::password_hash(&reader)? else {
        return Ok(false);
    };

    // Argon2 is deliberately slow; keep it off the async workers.
    Ok(tokio::task::spawn_blocking(move || auth::verify_password(&password, &phc)).await?)
}

async fn create_device(state: &SharedState, name: String) -> anyhow::Result<(String, String)> {
    let token = auth::generate_token()?;
    let token_hash = auth::hash_token(&token);
    let device_id = auth::generate_device_id()?;
    let id = device_id.clone();

    state
        .store
        .write(move |tx| devices::insert_device(tx, &id, &name, &token_hash, now_ms()))
        .await?;

    Ok((device_id, token))
}

fn logged_in(device_id: &str, token: &str, insecure_http: bool) -> Response {
    let secure = if insecure_http { "" } else { "; Secure" };
    let cookie = format!(
        "{DEVICE_COOKIE}={token}; HttpOnly{secure}; SameSite=Strict; Path=/; \
         Max-Age={COOKIE_MAX_AGE}"
    );
    let body = Json(serde_json::json!({ "device_id": device_id }));

    match HeaderValue::from_str(&cookie) {
        Ok(value) => ([(header::SET_COOKIE, value)], body).into_response(),
        Err(_) => error_response(StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal),
    }
}

fn internal(err: &anyhow::Error) -> Response {
    tracing::error!(error = %err, "login failed");

    error_response(StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(insecure_http: bool) -> String {
        let response = logged_in("dev", "tok", insecure_http);

        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn cookie_is_secure_unless_insecure_http() {
        assert_eq!(
            cookie(false),
            "dune_device=tok; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=34560000"
        );
        assert_eq!(
            cookie(true),
            "dune_device=tok; HttpOnly; SameSite=Strict; Path=/; Max-Age=34560000"
        );
    }
}
