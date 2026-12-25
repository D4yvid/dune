//! Logging in and opening the WebSocket for `dune client`.

use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use anyhow::{Context, bail};
use tokio_tungstenite::tungstenite;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use super::{ClientArgs, DEVICE_COOKIE, DEVICE_NAME, Ws};

pub(super) fn check_url(url: &str) -> anyhow::Result<()> {
    if url.starts_with("https://") || url.starts_with("wss://") {
        bail!("dune client speaks plain HTTP only; run it inside the container");
    }

    Ok(())
}

fn stored_token(args: &ClientArgs) -> Option<String> {
    let stored = std::fs::read_to_string(args.token_file.as_ref()?).ok()?;
    let token = stored.trim();

    (!token.is_empty()).then(|| token.to_owned())
}

/// Whether the server refused the upgrade because of the token.
fn rejected(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Http(response)
        if response.status() == tungstenite::http::StatusCode::UNAUTHORIZED)
}

/// The WebSocket, with the stored token or else after a login (which is stored).
pub(super) async fn open(args: &ClientArgs, password: Option<&str>) -> anyhow::Result<Ws> {
    let stored = stored_token(args);

    if let Some(token) = &stored {
        match connect(&args.url, token).await {
            Ok(ws) => return Ok(ws),
            Err(error) if rejected(&error) => {}
            Err(error) => return Err(error).context("cannot open the WebSocket"),
        }
    }

    let Some(password) = password else {
        if stored.is_some() {
            bail!("the stored token was rejected: pass --password-stdin to log in again");
        }

        bail!("no stored token: pass --password-stdin and the owner password as the first line");
    };
    let token = login(&args.url, password).await?;

    if let Some(path) = &args.token_file {
        store_token(path, &token)?;
    }

    connect(&args.url, &token)
        .await
        .context("cannot open the WebSocket")
}

fn store_token(path: &Path, token: &str) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("cannot write {}", path.display()))?;

    // `mode` only applies to a new file.
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    writeln!(file, "{token}")?;

    Ok(())
}

/// `base` with a WebSocket scheme turned into HTTP, or the other way round.
fn with_scheme(base: &str, http: bool) -> String {
    let base = base.trim_end_matches('/');
    let (from, to) = if http {
        ("ws://", "http://")
    } else {
        ("http://", "ws://")
    };

    match base.strip_prefix(from) {
        Some(rest) => format!("{to}{rest}"),
        None => base.to_owned(),
    }
}

async fn login(url: &str, password: &str) -> anyhow::Result<String> {
    let response = reqwest::Client::new()
        .post(format!("{}/v1/auth/login", with_scheme(url, true)))
        .json(&serde_json::json!({ "password": password, "device_name": DEVICE_NAME }))
        .send()
        .await
        .context("the login request failed")?;
    let status = response.status();

    if !status.is_success() {
        bail!("login refused: {status}");
    }

    response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|cookie| cookie.split(';').next()?.strip_prefix(DEVICE_COOKIE))
        .map(str::to_owned)
        .context("the login answer has no device cookie")
}

pub(super) async fn connect(url: &str, token: &str) -> Result<Ws, tungstenite::Error> {
    let mut request = format!("{}/v1/ws", with_scheme(url, false)).into_client_request()?;
    let bearer = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|error| tungstenite::Error::HttpFormat(error.into()))?;

    request.headers_mut().insert("authorization", bearer);

    let (ws, _) = tokio_tungstenite::connect_async(request).await?;

    Ok(ws)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_switches_between_http_and_websocket() {
        assert_eq!(with_scheme("ws://h:1/", true), "http://h:1");
        assert_eq!(with_scheme("http://h:1", false), "ws://h:1");
        assert_eq!(with_scheme("http://h", true), "http://h");
    }
}
