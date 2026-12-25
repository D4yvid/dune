#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;
use std::time::Duration;

use dune_acp::client::{AcpClient, AcpError, AcpEvent};
use serde_json::{Value, json};
use support::{config, join, start};
use tokio::sync::mpsc::UnboundedReceiver;

const LIMIT: Duration = Duration::from_secs(10);
const HELPERS: &str = r#"
idof() { echo "$1" | sed 's/.*"id":\([0-9]*\).*/\1/'; }
reply() { echo "{\"jsonrpc\":\"2.0\",\"id\":$1,\"result\":$2}"; }
"#;

fn script(body: &str) -> String {
    format!("{HELPERS}\n{body}")
}

async fn events_until_exit(events: &mut UnboundedReceiver<AcpEvent>) -> Vec<AcpEvent> {
    let mut all = Vec::new();

    while let Some(event) = events.recv().await {
        let done = matches!(event, AcpEvent::Exited(_));

        all.push(event);

        if done {
            break;
        }
    }

    all
}

async fn open(sock: &Path, meta: Value) -> (AcpClient, String) {
    let (client, _events, _hello) = AcpClient::attach(sock, 0).await.unwrap();
    let id = client
        .open_session(Path::new("/work"), vec![], meta, LIMIT)
        .await
        .unwrap();

    (client, id)
}

#[tokio::test(flavor = "multi_thread")]
async fn open_session_uses_session_new_without_load_support() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let holder = start(
        &script(&format!(
            r#"read l; reply $(idof "$l") '{{"agentCapabilities":{{"loadSession":false}}}}'
read l; echo "$l" > {seen}; reply $(idof "$l") '{{"sessionId":"sess-1"}}'
read l"#,
            seen = seen.display()
        )),
        config(),
    );
    let (client, id) = open(&holder.sock, json!({"resume": "old", "model": "m"})).await;
    let request: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();

    assert_eq!(id, "sess-1");
    assert_eq!(request["method"], "session/new");
    assert_eq!(request["params"]["cwd"], "/work");
    assert_eq!(request["params"]["_meta"]["dune"]["resume"], "old");
    client.kill();
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn open_session_uses_session_load_when_supported_and_resuming() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let init = dir.path().join("init");
    let holder = start(
        &script(&format!(
            r#"read l; echo "$l" > {init}; reply $(idof "$l") '{{"agentCapabilities":{{"loadSession":true}}}}'
read l; echo "$l" > {seen}; reply $(idof "$l") 'null'
read l"#,
            seen = seen.display(),
            init = init.display()
        )),
        config(),
    );
    let (client, id) = open(&holder.sock, json!({"resume": "old-1"})).await;
    let request: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
    let init: Value = serde_json::from_str(&std::fs::read_to_string(&init).unwrap()).unwrap();

    assert_eq!(id, "old-1");
    assert_eq!(request["method"], "session/load");
    assert_eq!(request["params"]["sessionId"], "old-1");
    assert_eq!(init["params"]["protocolVersion"], 1);
    assert_eq!(init["params"]["clientInfo"]["name"], "dune");
    assert_eq!(init["params"]["clientCapabilities"]["terminal"], false);
    client.kill();
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn seq_events_follow_the_updates_of_their_line() {
    let holder = start(
        r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"n":1}}'
echo 'not json'
echo '{"jsonrpc":"2.0","method":"session/update","params":{"n":2}}'"#,
        config(),
    );
    let (client, mut events, hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let all = events_until_exit(&mut events).await;

    assert_eq!((hello.v, hello.oldest, hello.last), (1, 1, 3));
    assert_eq!(
        all,
        vec![
            AcpEvent::Update(json!({"n": 1})),
            AcpEvent::Seq(1),
            AcpEvent::Seq(2),
            AcpEvent::Update(json!({"n": 2})),
            AcpEvent::Seq(3),
            AcpEvent::Exited(String::new()),
        ]
    );
    assert_eq!(client.seq(), 3);
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_to_an_id_from_a_previous_daemon_is_an_orphan() {
    let holder = start(
        r#"echo '{"jsonrpc":"2.0","id":5,"result":{"stopReason":"end_turn"}}'"#,
        config(),
    );
    let (_client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let all = events_until_exit(&mut events).await;

    assert_eq!(
        all[0],
        AcpEvent::Orphan(json!({"jsonrpc":"2.0","id":5,"result":{"stopReason":"end_turn"}}))
    );
    assert_eq!(all[1], AcpEvent::Seq(1));
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn pending_requests_fail_with_exited_when_the_agent_ends() {
    let holder = start("read l; echo boom >&2", config());
    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let pending = client.request("session/prompt", json!({}));
    let all = events_until_exit(&mut events).await;

    assert!(matches!(pending.await.unwrap(), Err(AcpError::Exited)));
    assert_eq!(all.last(), Some(&AcpEvent::Exited("boom".to_owned())));
    assert!(matches!(
        client.request("again", json!({})).await.unwrap(),
        Err(AcpError::Exited)
    ));
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unhandled_agent_request_gets_method_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let holder = start(
        &format!(
            r#"echo '{{"jsonrpc":"2.0","id":7,"method":"fs/read_text_file","params":{{}}}}'
read l; echo "$l" > {}"#,
            seen.display()
        ),
        config(),
    );
    let (_client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();

    events_until_exit(&mut events).await;

    let answer: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();

    assert_eq!(answer["id"], 7);
    assert_eq!(answer["error"]["code"], -32601);
    assert_eq!(
        answer["error"]["message"],
        "dune does not handle fs/read_text_file"
    );
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn open_session_times_out_and_kills_the_holder() {
    let holder = start("read l; sleep 60", config());
    let (client, _events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let opened = client
        .open_session(
            Path::new("/work"),
            vec![],
            json!({}),
            Duration::from_secs(1),
        )
        .await;

    assert!(matches!(opened, Err(AcpError::Timeout(1))));
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_speaking_v2_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("fake.sock");
    let listener = tokio::net::UnixListener::bind(&sock).unwrap();

    tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;

        let (mut stream, _) = listener.accept().await.unwrap();

        stream
            .write_all(b"{\"dune_hold\":\"hello\",\"v\":2,\"oldest\":1,\"last\":1}\n")
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
    });

    let refused = AcpClient::attach(&sock, 0).await;

    assert!(matches!(refused, Err(AcpError::HolderVersion(2))));
    assert!(matches!(
        AcpClient::attach(&sock, u64::MAX).await,
        Err(AcpError::Protocol(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_requests_correlate_by_id_even_when_answered_out_of_order() {
    let holder = start(
        &script(
            r#"read a; read b
reply $(idof "$b") '"second"'
reply $(idof "$a") '"first"'
read l"#,
        ),
        config(),
    );
    let (client, _events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let first = client.request("one", json!({}));
    let second = client.request("two", json!({}));

    assert_eq!(second.await.unwrap().unwrap(), json!("second"));
    assert_eq!(first.await.unwrap().unwrap(), json!("first"));
    client.kill();
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_agent_line_arrives_as_a_marker_and_the_client_keeps_going() {
    let holder = start(
        r#"head -c 9000000 /dev/zero | tr '\0' a; echo
echo '{"jsonrpc":"2.0","method":"session/update","params":{"after":true}}'"#,
        config(),
    );
    let (_client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let all = events_until_exit(&mut events).await;

    assert!(all.contains(&AcpEvent::Update(json!({"after": true}))));
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reattach_from_the_last_seq_replays_each_line_once() {
    let holder = start(
        &script(
            r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"n":1}}'
read l
echo '{"jsonrpc":"2.0","method":"session/update","params":{"n":2}}'
read l"#,
        ),
        config(),
    );
    let (first, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();

    assert_eq!(events.recv().await, Some(AcpEvent::Update(json!({"n": 1}))));
    assert_eq!(events.recv().await, Some(AcpEvent::Seq(1)));
    first.notify("go", json!({}));

    while first.seq() < 2 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let (second, mut events, hello) = AcpClient::attach(&holder.sock, 1).await.unwrap();

    assert_eq!(hello.last, 2);
    assert_eq!(events.recv().await, Some(AcpEvent::Update(json!({"n": 2}))));
    assert_eq!(events.recv().await, Some(AcpEvent::Seq(2)));
    second.kill();
    join(holder);
}
