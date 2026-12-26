//! HTTP glue for the limits: the client address extractor, the per-IP
//! request bucket and the `429` response.

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use dune_proto::ErrorCode;

use super::SharedState;
use super::http::error_response;
use crate::limits::{limit_key, retry_after_secs};

/// Exempt from the request bucket: health checks poll it.
const HEALTH_PATH: &str = "/v1/health";

/// Paths under it are the API; every other path is a static file.
const API_PREFIX: &str = "/v1/";
/// The API's bare root, which is no static file either.
const API_ROOT: &str = "/v1";

/// The key a request is limited under: its client address (see
/// [`crate::limits::TrustedProxies`]), with IPv6 truncated to the configured
/// prefix (see [`crate::limits::limit_key`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClientIp(pub IpAddr);

impl FromRequestParts<SharedState> for ClientIp {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<ClientIp, Response> {
        let Some(ConnectInfo(peer)) = parts.extensions.get::<ConnectInfo<SocketAddr>>() else {
            tracing::error!("request without peer address");

            return Err(error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
            ));
        };

        let forwarded = parts
            .headers
            .get_all("x-forwarded-for")
            .iter()
            .map(HeaderValue::as_bytes);

        let client = state.trusted_proxies.client_ip(peer.ip(), forwarded);

        Ok(ClientIp(limit_key(client, state.ipv6_prefix)))
    }
}

/// Middleware: one token per request from the client's bucket (the API's or the static files').
pub(crate) async fn http_rate_limit(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    request: Request,
    next: Next,
) -> Response {
    if request.uri().path() == HEALTH_PATH {
        return next.run(request).await;
    }

    // Static files have a bucket of their own, so loading the app never eats the API's budget.
    let path = request.uri().path();
    let buckets = if path == API_ROOT || path.starts_with(API_PREFIX) {
        &state.http_buckets
    } else {
        &state.static_buckets
    };

    match buckets.check(ip, Instant::now()) {
        Ok(()) => next.run(request).await,
        Err(wait) => {
            tracing::warn!(%ip, "request refused: rate limited");

            rate_limited(wait)
        }
    }
}

/// `429 {"code":"rate_limited"}` with `Retry-After` in whole seconds.
pub(crate) fn rate_limited(wait: Duration) -> Response {
    let mut response = error_response(StatusCode::TOO_MANY_REQUESTS, ErrorCode::RateLimited);

    response.headers_mut().insert(
        header::RETRY_AFTER,
        HeaderValue::from(retry_after_secs(wait)),
    );

    response
}
