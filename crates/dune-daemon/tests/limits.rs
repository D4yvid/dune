//! HTTP rate limits: the per-IP request bucket, trusted proxies and the
//! password-check cap.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::limits::{Limits, Rate, TrustedProxies};
use support::{PASSWORD, TestServer, start_with_limits};

/// Limits with a small request bucket and everything else at its default.
fn http_burst(burst: u32) -> Limits {
    Limits {
        http: Rate { burst, per_sec: 1 },
        ..Limits::default()
    }
}

fn trusting(entries: &[&str], limits: Limits) -> Limits {
    Limits {
        trusted_proxies: TrustedProxies::parse(entries).unwrap(),
        ..limits
    }
}

/// A login with an invalid body (400, no Argon2), optionally forwarded.
async fn cheap_request(server: &TestServer, forwarded: Option<&str>) -> reqwest::Response {
    let mut request = reqwest::Client::new()
        .post(format!("http://{}/v1/auth/login", server.addr))
        .header("content-type", "application/json")
        .body("{}");

    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }

    request.send().await.unwrap()
}

async fn wrong_login(server: &TestServer, forwarded: &str) -> u16 {
    let body = serde_json::json!({ "password": "wrong", "device_name": "laptop" });

    reqwest::Client::new()
        .post(format!("http://{}/v1/auth/login", server.addr))
        .header("x-forwarded-for", forwarded)
        .json(&body)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

async fn assert_rate_limited(response: reqwest::Response) {
    assert_eq!(response.status(), 429);
    assert_eq!(response.headers()["retry-after"], "1");
    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "rate_limited");
}

#[tokio::test]
async fn requests_over_the_burst_are_429_with_retry_after() {
    let server = start_with_limits(http_burst(3)).await;

    for _ in 0..3 {
        assert_eq!(cheap_request(&server, None).await.status(), 400);
    }

    assert_rate_limited(cheap_request(&server, None).await).await;

    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(cheap_request(&server, None).await.status(), 400);
}

#[tokio::test]
async fn health_is_never_rate_limited() {
    let server = start_with_limits(http_burst(1)).await;
    let url = format!("http://{}/v1/health", server.addr);

    cheap_request(&server, None).await;
    assert_eq!(cheap_request(&server, None).await.status(), 429);

    for _ in 0..10 {
        assert_eq!(reqwest::get(&url).await.unwrap().status(), 200);
    }
}

#[tokio::test]
async fn an_untrusted_peer_is_limited_by_its_own_address_whatever_it_forwards() {
    let server = start_with_limits(trusting(&["10.0.0.1"], http_burst(2))).await;

    cheap_request(&server, Some("198.51.100.1")).await;
    cheap_request(&server, Some("198.51.100.2")).await;

    assert_rate_limited(cheap_request(&server, Some("198.51.100.3")).await).await;
}

#[tokio::test]
async fn a_trusted_proxy_is_limited_per_forwarded_client() {
    let server = start_with_limits(trusting(&["127.0.0.1"], http_burst(2))).await;

    for _ in 0..2 {
        assert_eq!(
            cheap_request(&server, Some("198.51.100.1")).await.status(),
            400
        );
    }

    assert_rate_limited(cheap_request(&server, Some("6.6.6.6, 198.51.100.1")).await).await;
    assert_eq!(
        cheap_request(&server, Some("198.51.100.2")).await.status(),
        400
    );
}

#[tokio::test]
async fn login_failures_count_per_forwarded_client() {
    let server = start_with_limits(trusting(&["127.0.0.1"], Limits::default())).await;

    for _ in 0..5 {
        assert_eq!(wrong_login(&server, "198.51.100.1").await, 401);
    }

    assert_eq!(wrong_login(&server, "198.51.100.1").await, 429);
    assert_eq!(wrong_login(&server, "198.51.100.2").await, 401);
}

#[tokio::test]
async fn logins_beyond_the_password_check_cap_are_429_retry_after_1() {
    let limits = Limits {
        password_checks: 1,
        password_wait: Duration::ZERO,
        login_failures: 100,
        ..Limits::default()
    };
    let server = start_with_limits(limits).await;
    let logins = (0..6).map(|i| {
        let server = &server;

        async move {
            server
                .login_response(PASSWORD, &format!("device {i}"))
                .await
        }
    });
    let responses = futures_util::future::join_all(logins).await;
    let statuses: Vec<u16> = responses.iter().map(|r| r.status().as_u16()).collect();

    assert!(statuses.contains(&200), "{statuses:?}");
    let busy = responses
        .into_iter()
        .find(|response| response.status() == 429)
        .unwrap_or_else(|| panic!("no login was refused: {statuses:?}"));

    assert_rate_limited(busy).await;
}
