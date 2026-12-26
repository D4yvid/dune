//! Serves the built PWA: hashed assets, the shell and the fallback for app routes.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Context;
use axum::Router;
use axum::extract::{Request, State};
use axum::handler::HandlerWithoutStateExt;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

use super::SharedState;
use super::web_policy::{cache_control, falls_back};

/// The files `ServeDir` may pick for one path: the file and its precompressed forms.
const SUFFIXES: [&str; 3] = ["", ".br", ".gz"];

/// Refuses a web directory that is not one, so a typo fails at start.
pub(super) async fn check_dir(dir: &Path) -> anyhow::Result<()> {
    let meta = tokio::fs::metadata(dir)
        .await
        .with_context(|| format!("cannot read the web directory {}", dir.display()))?;

    anyhow::ensure!(meta.is_dir(), "{} is not a directory", dir.display());

    Ok(())
}

/// The static files of `dir`, as the router's fallback.
pub(super) fn routes(dir: &Path) -> Router<SharedState> {
    let root = Arc::new(dir.canonicalize().unwrap_or_else(|_| dir.to_owned()));
    let index = Arc::new(dir.join("index.html"));
    let shell_root = Arc::clone(&root);
    let shell = move |request: Request| shell(Arc::clone(&shell_root), Arc::clone(&index), request);
    let files = ServeDir::new(dir)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(shell.into_service());

    Router::new()
        .fallback_service(files)
        .layer(middleware::from_fn(set_cache_control))
        .layer(middleware::from_fn_with_state(root, keep_inside))
        .layer(safety_header("x-content-type-options", "nosniff"))
        .layer(safety_header("referrer-policy", "same-origin"))
        .layer(safety_header("x-frame-options", "DENY"))
        .layer(CompressionLayer::new().br(true).gzip(true))
}

fn safety_header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

/// `index.html` for a missing path that looks like a route of the app; a
/// missing file (or a method that is not a read) is a plain `404`.
async fn shell(root: Arc<PathBuf>, index: Arc<PathBuf>, request: Request) -> Response {
    let is_read = matches!(*request.method(), Method::GET | Method::HEAD);

    if !is_read || !falls_back(request.uri().path()) {
        return StatusCode::NOT_FOUND.into_response();
    }

    match read_index(&root, &index).await {
        Some(page) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            page,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The shell's bytes, unless `index` is missing, unreadable or a link out of `root`.
async fn read_index(root: &Path, index: &Path) -> Option<Vec<u8>> {
    let inside = tokio::fs::canonicalize(index)
        .await
        .is_ok_and(|real| real.starts_with(root));

    if !inside {
        if first_time(&INDEX_WARNED) {
            tracing::warn!(
                "index.html is missing or leaves the web directory; no app shell served"
            );
        } else {
            tracing::debug!("index.html is missing or leaves the web directory");
        }

        return None;
    }

    tokio::fs::read(index)
        .await
        .inspect_err(|err| tracing::debug!(error = %err, "cannot read index.html"))
        .ok()
}

/// Set once the missing-index warning has been logged, so a request flood cannot flood the log.
static INDEX_WARNED: AtomicBool = AtomicBool::new(false);

/// True on the first call for `flag`, false after.
fn first_time(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::Relaxed)
}

/// Adds the cache policy of the path to a success; a response that set its own keeps it.
async fn set_cache_control(request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let cacheable = response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED;

    if cacheable {
        response
            .headers_mut()
            .append(header::VARY, HeaderValue::from_static("accept-encoding"));
    }

    if cacheable && !response.headers().contains_key(header::CACHE_CONTROL) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(cache_control(&path)),
        );
    }

    response
}

/// `404` for a path that is not plain names, and for a file that is a link leaving the web directory.
async fn keep_inside(State(root): State<Arc<PathBuf>>, request: Request, next: Next) -> Response {
    let Some(relative) = plain_path(request.uri().path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    if escapes(&root, &relative).await {
        tracing::warn!(
            path = request.uri().path(),
            "static file refused: a link leaves the web directory"
        );

        return StatusCode::NOT_FOUND.into_response();
    }

    next.run(request).await
}

/// The decoded request path as a relative path, or `None` when it holds anything but plain
/// names (`..`, a root or a prefix after the first slash) or is not UTF-8: `ServeDir`'s rules.
fn plain_path(uri_path: &str) -> Option<PathBuf> {
    let decoded = percent_decode_str(uri_path).decode_utf8().ok()?;
    let mut relative = PathBuf::new();

    for part in Path::new(decoded.trim_start_matches('/')).components() {
        match part {
            Component::Normal(name) => relative.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }

    Some(relative)
}

/// True when a file `ServeDir` could pick for `relative` resolves outside `root`.
async fn escapes(root: &Path, relative: &Path) -> bool {
    let base = root.join(relative);

    for stem in [base.clone(), base.join("index.html")] {
        for suffix in SUFFIXES {
            let mut candidate = OsString::from(&stem);

            candidate.push(suffix);

            if let Ok(real) = tokio::fs::canonicalize(&candidate).await
                && !real.starts_with(root)
            {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_flag_fires_once() {
        let flag = AtomicBool::new(false);

        assert!(first_time(&flag));
        assert!(!first_time(&flag));
        assert!(!first_time(&flag));
    }
}
