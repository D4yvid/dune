//! A built web directory beside a `dune.db` and a file to leak, served by a test daemon.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::Path;

use dune_daemon::config::ServiceConfig;
use dune_daemon::limits::Limits;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{Setup, TestServer, start_with, test_services};

pub const INDEX: &str = "<!doctype html><title>dune</title>";

pub struct Site {
    pub server: TestServer,
    _dir: TempDir,
}

pub fn build_site(dir: &Path) {
    std::fs::create_dir_all(dir.join("_app/immutable")).unwrap();
    std::fs::write(dir.join("index.html"), INDEX.repeat(64)).unwrap();
    std::fs::write(dir.join("_app/immutable/a.js"), "export {};").unwrap();
    std::fs::write(dir.join("service-worker.js"), "self.skipWaiting();").unwrap();
    std::fs::write(dir.join("favicon.png"), [0x89, b'P', b'N', b'G']).unwrap();
}

pub async fn site_with(limits: Limits) -> Site {
    site_prepared(limits, |_| {}).await
}

/// A site whose web dir `prepare` may change before the server starts.
pub async fn site_prepared(limits: Limits, prepare: impl FnOnce(&Path)) -> Site {
    let outer = tempfile::tempdir().unwrap();
    let web = outer.path().join("web");

    std::fs::create_dir(&web).unwrap();
    build_site(&web);
    std::fs::write(outer.path().join("dune.db"), "secret").unwrap();
    std::fs::write(outer.path().join("outside.js"), "secret").unwrap();
    std::os::unix::fs::symlink("../outside.js", web.join("leak.js")).unwrap();
    std::os::unix::fs::symlink("..", web.join("up")).unwrap();
    std::fs::write(web.join("b.js"), "export {};").unwrap();
    std::fs::write(web.join("c.js"), "export {};").unwrap();
    std::fs::write(web.join("c.js.br"), "not really brotli").unwrap();
    std::os::unix::fs::symlink("../outside.js", web.join("b.js.br")).unwrap();
    prepare(&web);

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

pub async fn site() -> Site {
    site_with(Limits::default()).await
}

pub async fn get(site: &Site, path: &str) -> reqwest::Response {
    reqwest::Client::new()
        .get(format!("http://{}{path}", site.server.addr))
        .send()
        .await
        .unwrap()
}

/// The status line of a raw request, so the path reaches the server unnormalised.
pub async fn raw_status(site: &Site, path: &str) -> String {
    let mut stream = TcpStream::connect(site.server.addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");

    stream.write_all(request.as_bytes()).await.unwrap();

    let mut reply = String::new();

    stream.read_to_string(&mut reply).await.unwrap();

    reply.lines().next().unwrap().to_owned()
}

pub fn header(response: &reqwest::Response, name: &str) -> String {
    response.headers()[name].to_str().unwrap().to_owned()
}
