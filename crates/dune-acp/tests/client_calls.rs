#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use dune_acp::client::{AcpClient, AcpEvent};
use serde_json::{Value, json};
use support::{config, events_until_exit, join, start};

#[tokio::test(flavor = "multi_thread")]
async fn permission_requests_keep_their_ids_and_respond_echoes_them() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (dir.path().join("a"), dir.path().join("b"));
    let holder = start(
        &format!(
            r#"echo '{{"jsonrpc":"2.0","id":3,"method":"session/request_permission","params":{{"p":1}}}}'
echo '{{"jsonrpc":"2.0","id":"perm-x","method":"session/request_permission","params":{{"p":2}}}}'
read a; read b; echo "$a" > {}; echo "$b" > {}"#,
            first.display(),
            second.display()
        ),
        config(),
    );

    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();

    for expected in [json!(3), json!("perm-x")] {
        match events.recv().await {
            Some(AcpEvent::Permission { id, .. }) => {
                assert_eq!(id, expected);
                client.respond(id, json!({"outcome": "ok"}));
            }
            other => panic!("unexpected {other:?}"),
        }

        assert!(matches!(events.recv().await, Some(AcpEvent::Seq(_))));
    }

    events_until_exit(&mut events).await;

    for (path, id) in [(first, json!(3)), (second, json!("perm-x"))] {
        let answer: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

        assert_eq!(answer["id"], id);
        assert_eq!(answer["result"], json!({"outcome": "ok"}));
    }

    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn prompt_steer_and_cancel_send_the_right_methods() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let holder = start(
        &format!(
            r#"read a; read b; read c; echo "$a" >> {0}; echo "$b" >> {0}; echo "$c" >> {0}"#,
            seen.display()
        ),
        config(),
    );

    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let blocks = vec![json!({"type": "text", "text": "hi"})];

    drop(client.prompt("s1", blocks.clone(), json!({"model": "m"})));
    drop(client.steer("s1", &blocks, 4));
    client.cancel("s1");
    events_until_exit(&mut events).await;

    let lines: Vec<Value> = std::fs::read_to_string(&seen)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    assert_eq!(lines[0]["method"], "session/prompt");

    assert_eq!(
        lines[0]["params"],
        json!({"sessionId": "s1", "prompt": blocks, "_meta": {"dune": {"model": "m"}}})
    );
    assert_eq!(lines[1]["method"], "_dune/steer");
    assert_eq!(
        lines[1]["params"],
        json!({"sessionId": "s1", "prompt": blocks, "messageIndex": 4})
    );
    assert_eq!(lines[2]["method"], "session/cancel");
    assert!(lines[2].get("id").is_none());
    assert_eq!(lines[2]["params"], json!({"sessionId": "s1"}));
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tracked_prompt_reports_the_request_id_it_sent() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let holder = start(
        &format!(r#"read a; echo "$a" > {}"#, seen.display()),
        config(),
    );
    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let (id, reply) = client.prompt_tracked("s1", Vec::new(), json!({}));

    drop(reply);
    events_until_exit(&mut events).await;

    let sent: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();

    assert_eq!(sent["id"], json!(id));
    assert_eq!(sent["method"], "session/prompt");
    join(holder);
}
