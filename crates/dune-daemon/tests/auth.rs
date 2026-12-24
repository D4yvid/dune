mod support;

use support::{ALLOWED_ORIGIN, PASSWORD, rejected_status, start, with_bearer};
use tokio_tungstenite::tungstenite::http::HeaderValue;

#[tokio::test]
async fn login_with_correct_password_sets_device_cookie() {
    let server = start(false).await;
    let response = server.login_response(PASSWORD, "laptop").await;

    assert_eq!(response.status(), 200);
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_owned();
    let attributes: Vec<&str> = cookie.split("; ").collect();

    assert!(attributes[0].starts_with("dune_device="));
    assert!(attributes[0].len() > "dune_device=".len());
    for expected in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"] {
        assert!(
            attributes.contains(&expected),
            "missing {expected} in {cookie}"
        );
    }

    let body: serde_json::Value = response.json().await.unwrap();

    assert!(!body["device_id"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn login_with_wrong_password_is_401() {
    let server = start(false).await;
    let response = server.login_response("wrong", "laptop").await;

    assert_eq!(response.status(), 401);
    assert!(response.headers().get("set-cookie").is_none());
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "unauthorized");
}

#[tokio::test]
async fn sixth_failed_login_within_a_minute_is_429_rate_limited() {
    let server = start(false).await;

    for _ in 0..5 {
        let response = server.login_response("wrong", "laptop").await;

        assert_eq!(response.status(), 401);
    }

    let sixth = server.login_response("wrong", "laptop").await;

    assert_eq!(sixth.status(), 429);
    let body: serde_json::Value = sixth.json().await.unwrap();

    assert_eq!(body["code"], "rate_limited");

    let correct = server.login_response(PASSWORD, "laptop").await;

    assert_eq!(correct.status(), 429);
}

#[tokio::test]
async fn ws_without_token_is_401() {
    let server = start(false).await;
    let status = rejected_status(server.try_ws(server.ws_request()).await);

    assert_eq!(status, 401);
}

#[tokio::test]
async fn ws_with_unknown_token_is_401() {
    let server = start(false).await;
    let request = with_bearer(server.ws_request(), "not-a-token");

    assert_eq!(rejected_status(server.try_ws(request).await), 401);
}

#[tokio::test]
async fn ws_with_disallowed_origin_is_403() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut request = with_bearer(server.ws_request(), &token);

    request
        .headers_mut()
        .insert("origin", HeaderValue::from_static("https://evil.example"));

    assert_eq!(rejected_status(server.try_ws(request).await), 403);
}

#[tokio::test]
async fn ws_with_allowed_origin_and_cookie_connects() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut request = server.ws_request();
    let headers = request.headers_mut();

    headers.insert("origin", HeaderValue::from_static(ALLOWED_ORIGIN));
    headers.insert(
        "cookie",
        HeaderValue::from_str(&format!("other=1; dune_device={token}")).unwrap(),
    );

    let mut client = server.try_ws(request).await.unwrap();

    assert_eq!(client.hello(None).await.protocol_max, 1);
}
