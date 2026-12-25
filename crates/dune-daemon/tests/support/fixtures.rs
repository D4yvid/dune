//! Helpers for the fixtures-mode tests.

use dune_proto::{Command, Reply};

use std::time::Duration;

use super::{Setup, TestServer, WsClient, start, start_with};

pub async fn connected() -> (TestServer, WsClient) {
    let (server, ws, _) = connected_with_run().await;

    (server, ws)
}

/// Like `connected`, also returning the `run_id` from the welcome.
pub async fn connected_with_run() -> (TestServer, WsClient, String) {
    let server = start(true).await;
    let token = server.login("fixtures").await;
    let mut ws = server.ws(&token).await;
    let run_id = ws.hello(None).await.run_id;

    (server, ws, run_id)
}

pub fn list_threads(project: &str) -> Command {
    Command::ThreadList {
        project_id: project.to_owned(),
    }
}

pub async fn wa_thread_id(ws: &mut WsClient) -> String {
    let Reply::ThreadList { threads } = ws.request("t", list_threads("club-device")).await else {
        panic!("expected thread.list");
    };

    threads
        .into_iter()
        .find(|t| t.title == "WA login flow")
        .expect("WA login flow thread")
        .id
}

/// A fixtures server whose script publishes every `tick`, logged in and
/// connected.
pub async fn connected_with_tick(tick: Duration) -> (TestServer, WsClient) {
    let server = start_with(Setup {
        fixtures: true,
        fixtures_tick: tick,
        ..Setup::default()
    })
    .await;

    let token = server.login("fixtures").await;
    let mut ws = server.ws(&token).await;

    ws.hello(None).await;

    (server, ws)
}
