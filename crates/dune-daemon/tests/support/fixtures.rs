//! Helpers for the fixtures-mode tests.

use std::time::Duration;

use dune_proto::{Command, Reply};

use super::{Setup, TestServer, WsClient, start_with};

pub async fn connected() -> (TestServer, WsClient) {
    let (server, ws, _) = connected_with_run().await;

    (server, ws)
}

/// Like `connected`, also returning the `run_id` from the welcome.
pub async fn connected_with_run() -> (TestServer, WsClient, String) {
    connect(None).await
}

/// A connected fixtures server whose script publishes every `tick`.
pub async fn connected_with_tick(tick: Duration) -> (TestServer, WsClient) {
    let (server, ws, _) = connect(Some(tick)).await;

    (server, ws)
}

async fn connect(fixtures_tick: Option<Duration>) -> (TestServer, WsClient, String) {
    let server = start_with(Setup {
        fixtures: true,
        fixtures_tick,
        ..Setup::default()
    })
    .await;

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
