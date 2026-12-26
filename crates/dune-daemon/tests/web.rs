//! The daemon serving the built PWA from `--web-dir`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;

use dune_daemon::config::ServiceConfig;
use dune_daemon::limits::{Limits, Rate};
use support::{Setup, TestServer, start_with, test_services};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const INDEX: &str = "<!doctype html><title>dune</title>";

struct Site {
    server: TestServer,
    _dir: TempDir,
}

fn build_site(dir: &Path) {
    std::fs::create_dir_all(dir.join("_app/immutable")).unwrap();
    std::fs::write(dir.join("index.html"), INDEX.repeat(64)).unwrap();
    std::fs::write(dir.join("_app/immutable/a.js"), "export {};").unwrap();
    std::fs::write(dir.join("service-worker.js"), "self.skipWaiting();").unwrap();
    std::fs::write(dir.join("favicon.png"), [0x89, b'P', b'N', b'G']).unwrap();
}

async fn site_with(limits: Limits) -> Site {
    let outer = tempfile::tempdir().unwrap();
    let web = outer.path().join("web");

    std::fs::create_dir(&web).unwrap();
    build_site(&web);
    std::fs::write(outer.path().join("dune.db"), "secret").unwrap();
    std::fs::write(outer.path().join("outside.js"), "secret").unwrap();
    std::os::unix::fs::symlink("../outside.js", web.join("leak.js")).unwrap();
    std::os::unix::fs::symlink("..", web.join("up")).unwrap();

    let server = start_with(Setup {
        limits,
        services: ServiceConfig {
            web_dir: Some(web),
            ..test_services()
        },
        ..Setup::default()
    })
    .await;

    Site {
        server,
        _dir: outer,
    }
}

async fn site() -> Site {
    site_with(Limits::default()).await
}

async fn get(site: &Site, path: &str) -> reqwest::Response {
    reqwest::Client::new()
        .get(format!("http://{}{path}", site.server.addr))
        .send()
        .await
        .unwrap()
}

/// The status line of a raw request, so the path reaches the server unnormalised.
async fn raw_status(site: &Site, path: &str) -> String {
    let mut stream = TcpStream::connect(site.server.addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");

    stream.write_all(request.as_bytes()).await.unwrap();

    let mut reply = String::new();

    stream.read_to_string(&mut reply).await.unwrap();

    reply.lines().next().unwrap().to_owned()
}

fn header(response: &reqwest::Response, name: &str) -> String {
    response.headers()[name].to_str().unwrap().to_owned()
}

#[tokio::test]
async fn the_root_serves_index_html_with_no_cache() {
    let site = site().await;
    let response = get(&site, "/").await;

    assert_eq!(response.status(), 200);
    assert!(header(&response, "content-type").starts_with("text/html"));
    assert_eq!(header(&response, "cache-control"), "no-cache");
}

#[tokio::test]
async fn immutable_assets_are_cached_for_a_year() {
    let site = site().await;
    let response = get(&site, "/_app/immutable/a.js").await;

    assert_eq!(response.status(), 200);
    assert_eq!(
        header(&response, "cache-control"),
        "public, max-age=31536000, immutable"
    );
}

#[tokio::test]
async fn the_service_worker_is_never_cached() {
    let site = site().await;
    let response = get(&site, "/service-worker.js").await;

    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "cache-control"), "no-cache");
}

#[tokio::test]
async fn an_app_path_falls_back_to_index_html() {
    let site = site().await;
    let response = get(&site, "/p/club/docs").await;

    assert_eq!(response.status(), 200);
    assert!(header(&response, "content-type").starts_with("text/html"));
    assert_eq!(header(&response, "cache-control"), "no-cache");
}

#[tokio::test]
async fn a_missing_asset_is_a_404_not_the_page() {
    let site = site().await;

    assert_eq!(get(&site, "/_app/immutable/gone.js").await.status(), 404);
    assert_eq!(get(&site, "/gone.png").await.status(), 404);
}

#[tokio::test]
async fn an_unknown_v1_path_is_a_json_404() {
    let site = site().await;
    let response = get(&site, "/v1/nothing/here").await;

    assert_eq!(response.status(), 404);

    let body: serde_json::Value = response.json().await.unwrap();

    assert_eq!(body["code"], "not_available");
}

#[tokio::test]
async fn path_traversal_stays_inside_the_web_dir() {
    let site = site().await;

    for path in ["/../dune.db", "/%2e%2e/dune.db", "/..%2Fdune.db"] {
        assert!(raw_status(&site, path).await.contains("404"), "{path}");
    }
}

#[tokio::test]
async fn a_symlink_out_of_the_web_dir_is_never_served() {
    let site = site().await;

    for path in ["/leak.js", "/up/outside.js", "/up/dune.db"] {
        assert!(raw_status(&site, path).await.contains("404"), "{path}");
    }
}

#[tokio::test]
async fn responses_are_compressed_when_asked() {
    let site = site().await;
    let response = reqwest::Client::new()
        .get(format!("http://{}/index.html", site.server.addr))
        .header("accept-encoding", "br")
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "content-encoding"), "br");
}

#[tokio::test]
async fn static_responses_carry_the_safety_headers() {
    let site = site().await;

    for path in ["/", "/favicon.png", "/p/club/docs"] {
        let response = get(&site, path).await;

        assert_eq!(header(&response, "x-content-type-options"), "nosniff");
        assert_eq!(header(&response, "referrer-policy"), "same-origin");
        assert_eq!(header(&response, "x-frame-options"), "DENY");
    }
}

#[tokio::test]
async fn static_files_use_their_own_bucket() {
    let site = site_with(Limits {
        http: Rate {
            burst: 1,
            per_sec: 1,
        },
        static_files: Rate {
            burst: 50,
            per_sec: 50,
        },
        ..Limits::default()
    })
    .await;

    for _ in 0..10 {
        assert_eq!(get(&site, "/favicon.png").await.status(), 200);
    }

    assert_eq!(get(&site, "/v1/auth/session").await.status(), 401);
    assert_eq!(get(&site, "/v1/auth/session").await.status(), 429);
}

#[tokio::test]
async fn without_a_web_dir_the_root_is_404() {
    let server = support::start(false).await;
    let response = reqwest::get(format!("http://{}/", server.addr))
        .await
        .unwrap();

    assert_eq!(response.status(), 404);
}
