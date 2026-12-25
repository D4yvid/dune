//! HTTP rate limits: the per-IP request bucket, trusted proxies and the
//! password-check cap.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use dune_daemon::limits::{Limits, Rate, TrustedProxies};
use reqwest::header::HeaderValue;
use support::{PASSWORD, Setup, TestServer, start_with, start_with_limits};

/// Requests [`count_until_limited`] sends at most.
const ATTEMPTS: usize = 60;
/// Burst of the tests that compare buckets.
const BURST: u32 = 20;
const BURST_USIZE: usize = 20;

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

/// A login with an invalid body (400, no Argon2), optionally forwarded with
/// raw header bytes.
async fn cheap_request(server: &TestServer, forwarded: Option<&[u8]>) -> reqwest::Response {
    let mut request = reqwest::Client::new()
        .post(format!("http://{}/v1/auth/login", server.addr))
        .header("content-type", "application/json")
        .body("{}");

    if let Some(forwarded) = forwarded {
        request = request.header(
            "x-forwarded-for",
            HeaderValue::from_bytes(forwarded).unwrap(),
        );
    }

    request.send().await.unwrap()
}

/// Sends cheap requests until one is refused; returns it with the number of
/// requests let through first. The bucket refills at 1 per second, so dozens
/// of requests outrun it even on a slow machine.
async fn count_until_limited(
    server: &TestServer,
    forwarded: &[&[u8]],
) -> (reqwest::Response, usize) {
    for attempt in 0..ATTEMPTS {
        let response = cheap_request(server, Some(forwarded[attempt % forwarded.len()])).await;

        if response.status() == 429 {
            return (response, attempt);
        }

        assert_eq!(response.status(), 400);
    }

    panic!("never rate limited");
}

async fn until_limited(server: &TestServer, forwarded: &[&[u8]]) -> reqwest::Response {
    count_until_limited(server, forwarded).await.0
}

/// Asserts that requests with `then` hit the bucket that `first` emptied:
/// with a burst of [`BURST`], a separate bucket would let `BURST` through.
async fn assert_same_bucket(server: &TestServer, first: &[u8], then: &[u8]) {
    until_limited(server, &[first]).await;
    let (response, through) = count_until_limited(server, &[then]).await;

    assert!(through < BURST_USIZE / 2, "{through} requests got through");
    assert_rate_limited(response).await;
}

async fn wrong_login(server: &TestServer, forwarded: &str) -> reqwest::Response {
    let body = serde_json::json!({ "password": "wrong", "device_name": "laptop" });

    reqwest::Client::new()
        .post(format!("http://{}/v1/auth/login", server.addr))
        .header("x-forwarded-for", forwarded)
        .json(&body)
        .send()
        .await
        .unwrap()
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

    assert_rate_limited(until_limited(&server, &[b"x"]).await).await;

    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(cheap_request(&server, None).await.status(), 400);
}

#[tokio::test]
async fn health_is_never_rate_limited() {
    let server = start_with_limits(http_burst(1)).await;
    let url = format!("http://{}/v1/health", server.addr);

    until_limited(&server, &[b"x"]).await;

    for _ in 0..10 {
        assert_eq!(reqwest::get(&url).await.unwrap().status(), 200);
    }
}

#[tokio::test]
async fn an_untrusted_peer_is_limited_by_its_own_address_whatever_it_forwards() {
    let server = start_with_limits(trusting(&["10.0.0.1"], http_burst(2))).await;
    let spoofed: [&[u8]; 3] = [b"198.51.100.1", b"198.51.100.2", b"198.51.100.3"];

    assert_rate_limited(until_limited(&server, &spoofed).await).await;
}

#[tokio::test]
async fn a_trusted_proxy_is_limited_per_forwarded_client() {
    let server = start_with_limits(trusting(&["127.0.0.1"], http_burst(BURST))).await;

    assert_same_bucket(&server, b"198.51.100.1", b"6.6.6.6, 198.51.100.1").await;
    assert_eq!(
        cheap_request(&server, Some(b"198.51.100.2")).await.status(),
        400
    );
}

#[tokio::test]
async fn a_non_ascii_byte_in_x_forwarded_for_does_not_hide_the_client() {
    let server = start_with_limits(trusting(&["127.0.0.1"], http_burst(BURST))).await;

    assert_same_bucket(&server, b"\x80junk, 198.51.100.1", b"198.51.100.1").await;
    assert_eq!(
        cheap_request(&server, Some(b"198.51.100.2")).await.status(),
        400
    );
}

#[tokio::test]
async fn ipv6_clients_in_one_slash_64_share_a_login_window() {
    let server = start_with_limits(trusting(&["127.0.0.1"], Limits::default())).await;

    for host in 1..=5 {
        let response = wrong_login(&server, &format!("2001:db8:1:2::{host}")).await;

        assert_eq!(response.status(), 401);
    }

    let neighbour = wrong_login(&server, "2001:db8:1:2:ffff::9").await;

    assert_eq!(neighbour.status(), 429);
    let retry: u64 = neighbour.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();

    assert!((1..=60).contains(&retry), "retry-after {retry}");
    assert_eq!(wrong_login(&server, "2001:db8:1:3::1").await.status(), 401);
}

#[tokio::test]
async fn login_failures_count_per_forwarded_client() {
    let server = start_with_limits(trusting(&["127.0.0.1"], Limits::default())).await;

    for _ in 0..5 {
        assert_eq!(wrong_login(&server, "198.51.100.1").await.status(), 401);
    }

    assert_eq!(wrong_login(&server, "198.51.100.1").await.status(), 429);
    assert_eq!(wrong_login(&server, "198.51.100.2").await.status(), 401);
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

#[tokio::test]
async fn logins_without_an_owner_still_run_argon2_under_the_cap() {
    let server = start_with(Setup {
        with_owner: false,
        limits: Limits {
            password_checks: 1,
            password_wait: Duration::ZERO,
            login_failures: 100,
            ..Limits::default()
        },
        ..Setup::default()
    })
    .await;

    let logins = (0..6).map(|i| {
        let server = &server;

        async move {
            server
                .login_response(PASSWORD, &format!("device {i}"))
                .await
                .status()
                .as_u16()
        }
    });

    let statuses = futures_util::future::join_all(logins).await;

    // Each check holds the only slot for a whole Argon2 verification, so
    // concurrent logins are refused as busy, as they are with an owner.
    assert!(statuses.contains(&401), "{statuses:?}");
    assert!(statuses.contains(&429), "{statuses:?}");
}
