mod support;

use dune_daemon::auth::hash_password;
use dune_store::owner;
use support::{
    ALLOWED_ORIGIN, PASSWORD, rejected, rejected_status, start, start_without_owner, with_bearer,
};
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
    for expected in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=34560000",
    ] {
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
    let (status, body, _) = rejected(server.try_ws(request).await);

    assert_eq!(status, 403);
    assert_eq!(body["code"], "forbidden");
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

#[tokio::test]
async fn concurrent_wrong_logins_cannot_exceed_the_limit() {
    let server = start(false).await;
    let attempts = (0..20).map(|_| server.login_response("wrong", "laptop"));
    let statuses: Vec<u16> = futures_util::future::join_all(attempts)
        .await
        .iter()
        .map(|response| response.status().as_u16())
        .collect();

    let unauthorized = statuses.iter().filter(|s| **s == 401).count();
    let limited = statuses.iter().filter(|s| **s == 429).count();

    assert!(unauthorized <= 5, "{unauthorized} attempts got through");
    assert_eq!(unauthorized + limited, 20, "{statuses:?}");
}

#[tokio::test]
async fn malformed_login_body_is_json_bad_request() {
    let server = start(false).await;
    let response = server.post_login("{not json".into()).await;

    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn device_name_with_control_characters_is_bad_request() {
    let server = start(false).await;
    let response = server.login_response(PASSWORD, "evil\nname").await;

    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn serve_starts_without_owner_and_accepts_a_password_set_later() {
    let server = start_without_owner().await;

    assert_eq!(
        server.login_response(PASSWORD, "laptop").await.status(),
        401
    );

    let hash = hash_password(PASSWORD).unwrap();

    owner::set_password_hash_unlocked(&server.db_path(), &hash, 2).unwrap();

    assert_eq!(
        server.login_response(PASSWORD, "laptop").await.status(),
        200
    );
}

#[tokio::test]
async fn health_needs_no_auth_and_reports_version() {
    let server = start(false).await;
    let response = reqwest::get(format!("http://{}/v1/health", server.addr))
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

fn session_check(server: &support::TestServer) -> reqwest::RequestBuilder {
    reqwest::Client::new().get(format!("http://{}/v1/auth/session", server.addr))
}

#[tokio::test]
async fn the_session_check_answers_the_device_for_a_valid_cookie() {
    let server = start(false).await;
    let (device_id, token) = server.login_device("laptop").await;
    let response = session_check(&server)
        .header("cookie", format!("dune_device={token}"))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["device_id"], device_id);
    assert_eq!(body["device_name"], "laptop");
}

#[tokio::test]
async fn the_session_check_is_401_without_a_token() {
    let server = start(false).await;
    let response = session_check(&server).send().await.unwrap();

    assert_eq!(response.status(), 401);
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "unauthorized");
}

#[tokio::test]
async fn the_session_check_is_401_for_a_revoked_device() {
    let server = start(false).await;
    let (revoked_id, revoked_token) = server.login_device("old phone").await;
    let other_token = server.login("laptop").await;
    let mut other = server.ws(&other_token).await;

    other.hello(None).await;
    other
        .request(
            "r1",
            dune_proto::Command::DeviceRevoke {
                device_id: revoked_id,
            },
        )
        .await;

    let response = session_check(&server)
        .bearer_auth(&revoked_token)
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn unknown_tokens_on_the_session_check_count_as_failures() {
    let server = support::start_with_limits(dune_daemon::limits::Limits {
        ws_token_failures: 2,
        ..Default::default()
    })
    .await;

    for _ in 0..2 {
        let response = session_check(&server)
            .bearer_auth("nope")
            .send()
            .await
            .unwrap();

        assert_eq!(response.status(), 401);
    }

    let third = session_check(&server)
        .bearer_auth("nope")
        .send()
        .await
        .unwrap();

    assert_eq!(third.status(), 429);
}
