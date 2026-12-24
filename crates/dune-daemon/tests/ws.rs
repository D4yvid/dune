mod support;

use std::time::Duration;

use dune_proto::{Command, ErrorCode, Event, Reply};
use support::{WsClient, rejected_status, start, with_bearer};

async fn connected() -> (support::TestServer, WsClient) {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;

    (server, client)
}

fn expect_reply(event: Event, id: &str) -> Reply {
    match event {
        Event::Result(result) => {
            assert_eq!(result.id, id);
            result.reply
        }
        other => panic!("expected a result, got {other:?}"),
    }
}

fn expect_error(event: Event) -> (Option<String>, ErrorCode) {
    match event {
        Event::Error(error) => (error.id, error.code),
        other => panic!("expected an error, got {other:?}"),
    }
}

#[tokio::test]
async fn hello_gets_welcome_with_protocol_range() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let welcome = server.ws(&token).await.hello(None).await;

    assert_eq!(welcome.protocol_min, 1);
    assert_eq!(welcome.protocol_max, 1);
    assert!(!welcome.fixtures);
}

#[tokio::test]
async fn run_id_is_random_per_daemon_start_and_shared_by_its_sessions() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let first = server.ws(&token).await.hello(None).await.run_id;
    let second = server.ws(&token).await.hello(None).await.run_id;
    let restarted = start(false).await;
    let token = restarted.login("laptop").await;
    let other = restarted.ws(&token).await.hello(None).await.run_id;

    assert!(first.len() >= 16, "run_id too short: {first}");
    assert_eq!(first, second);
    assert_ne!(first, other);
}

#[tokio::test]
async fn unsupported_protocol_gets_error_and_close() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.send_hello(9, None).await;
    let envelope = client.next_envelope().await;

    assert_eq!(envelope.seq, 0);
    assert_eq!(
        expect_error(envelope.event).1,
        ErrorCode::UnsupportedProtocol
    );
    assert_eq!(client.close_code(Duration::from_secs(1)).await, 1008);
}

#[tokio::test]
async fn first_frame_that_is_not_hello_gets_bad_request_and_close() {
    let server = start(false).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.send_command("c1", Command::Ping).await;

    assert_eq!(
        expect_error(client.next_envelope().await.event).1,
        ErrorCode::BadRequest
    );
    assert_eq!(client.close_code(Duration::from_secs(1)).await, 1008);
}

#[tokio::test]
async fn ping_gets_pong_with_same_id() {
    let (_server, mut client) = connected().await;

    client.send_command("p1", Command::Ping).await;
    let envelope = client.next_envelope().await;

    assert_eq!(envelope.v, 1);
    assert_eq!(envelope.seq, 0);
    assert_eq!(expect_reply(envelope.event, "p1"), Reply::Pong);
}

#[tokio::test]
async fn unknown_command_gets_unknown_command_error_with_id() {
    let (_server, mut client) = connected().await;

    client
        .send_text(r#"{"type":"command","id":"u1","command":{"kind":"warp.drive"}}"#.into())
        .await;
    let (id, code) = expect_error(client.next_envelope().await.event);

    assert_eq!(id.as_deref(), Some("u1"));
    assert_eq!(code, ErrorCode::UnknownCommand);
}

#[tokio::test]
async fn invalid_json_gets_bad_request_and_stays_open() {
    let (_server, mut client) = connected().await;

    client.send_text("{not json".into()).await;
    let (id, code) = expect_error(client.next_envelope().await.event);

    assert_eq!(id, None);
    assert_eq!(code, ErrorCode::BadRequest);

    client.send_command("p2", Command::Ping).await;

    assert_eq!(
        expect_reply(client.next_envelope().await.event, "p2"),
        Reply::Pong
    );
}

#[tokio::test]
async fn command_with_bad_fields_gets_bad_request_with_its_id() {
    let (_server, mut client) = connected().await;

    client
        .send_text(r#"{"type":"command","id":"b1","command":{"kind":"team.list"}}"#.into())
        .await;
    let (id, code) = expect_error(client.next_envelope().await.event);

    assert_eq!(id.as_deref(), Some("b1"));
    assert_eq!(code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn oversized_frame_closes_with_1009() {
    let (_server, mut client) = connected().await;

    client.send_text("a".repeat(1024 * 1024 + 1)).await;

    assert_eq!(client.close_code(Duration::from_secs(5)).await, 1009);
}

#[tokio::test]
async fn frame_of_exactly_one_mebibyte_is_accepted() {
    let (_server, mut client) = connected().await;

    client.send_text(" ".repeat(1024 * 1024)).await;

    assert_eq!(
        expect_error(client.next_envelope().await.event).1,
        ErrorCode::BadRequest
    );
}

#[tokio::test]
async fn device_list_returns_logged_in_devices() {
    let (server, mut client) = connected().await;

    server.login("phone").await;
    client.send_command("d1", Command::DeviceList).await;

    match expect_reply(client.next_envelope().await.event, "d1") {
        Reply::DeviceList { devices } => {
            let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();

            assert_eq!(names, vec!["laptop", "phone"]);
            assert!(devices[0].last_seen.is_some());
        }
        other => panic!("expected a device list, got {other:?}"),
    }
}

#[tokio::test]
async fn revoking_a_device_closes_its_open_socket() {
    let server = start(false).await;
    let token_a = server.login("device-a").await;
    let (id_b, token_b) = server.login_device("device-b").await;
    let mut client_b = server.ws(&token_b).await;

    client_b.hello(None).await;
    let mut client_a = server.ws(&token_a).await;

    client_a.hello(None).await;
    client_a
        .send_command("r1", Command::DeviceRevoke { device_id: id_b })
        .await;

    assert_eq!(
        expect_reply(client_a.next_envelope().await.event, "r1"),
        Reply::Ok
    );
    assert_eq!(client_b.close_code(Duration::from_secs(1)).await, 1008);

    let request = with_bearer(server.ws_request(), &token_b);

    assert_eq!(rejected_status(server.try_ws(request).await), 401);
}

#[tokio::test]
async fn revoking_an_unknown_device_is_bad_request() {
    let (_server, mut client) = connected().await;

    client
        .send_command(
            "r2",
            Command::DeviceRevoke {
                device_id: "nope".into(),
            },
        )
        .await;
    let (id, code) = expect_error(client.next_envelope().await.event);

    assert_eq!(id.as_deref(), Some("r2"));
    assert_eq!(code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn not_yet_implemented_commands_are_not_available() {
    let (_server, mut client) = connected().await;

    client.send_command("i1", Command::InboxList).await;
    let (id, code) = expect_error(client.next_envelope().await.event);

    assert_eq!(id.as_deref(), Some("i1"));
    assert_eq!(code, ErrorCode::NotAvailable);
}

#[tokio::test]
async fn two_mebibyte_frame_closes_with_1009() {
    let (_server, mut client) = connected().await;

    client.send_text("a".repeat(2 * 1024 * 1024)).await;

    assert_eq!(client.close_code(Duration::from_secs(5)).await, 1009);
}
