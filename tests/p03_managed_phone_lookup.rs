//! Offline managed lookup boundary. No session file or channel network use.
use std::sync::Arc;

use serde_json::json;
use tokio::sync::Mutex;
use zalo_rust::api_mcp::{handle_rest_request, handle_rest_request_with_managed};
use zalo_rust::background_accounts::{ManagedState, ManagedStatusContext};
use zalo_rust::session::{LoginInfo, Session};

const PATH: &str = "/api/v1/lookup/phone";

#[tokio::test]
async fn lookup_is_managed_only_and_requires_a_ready_matching_profile() {
    let session = Arc::new(Mutex::new(
        Session::new(false, false, false).expect("offline session"),
    ));
    let body = json!({"uin": "990000001", "phone": "0912345678"}).to_string();
    let (status, value) = handle_rest_request(&session, "POST", PATH, &body, ":memory:").await;
    assert_eq!(status, 403);
    assert_eq!(value, json!({"status": "OFFLINE"}));
    let ctx = ManagedStatusContext::new("990000001".into(), ManagedState::Connected);
    let (status, value) =
        handle_rest_request_with_managed(&session, "POST", PATH, &body, ":memory:", Some(&ctx))
            .await;
    assert_eq!(status, 403);
    assert_eq!(value, json!({"status": "OFFLINE"}));

    session.lock().await.login = Some(LoginInfo {
        uin: "990000002".into(),
        ..Default::default()
    });
    let (status, value) =
        handle_rest_request_with_managed(&session, "POST", PATH, &body, ":memory:", Some(&ctx))
            .await;
    assert_eq!(status, 403);
    assert_eq!(value, json!({"status": "OFFLINE"}));
}

#[tokio::test]
async fn lookup_rejects_extra_fields_invalid_phone_wrong_uin_and_query() {
    let session = Arc::new(Mutex::new(
        Session::new(false, false, false).expect("offline session"),
    ));
    let ctx = ManagedStatusContext::new("990000001".into(), ManagedState::NeedsQr);
    for body in [
        json!({"uin":"990000002","phone":"0912345678"}),
        json!({"uin":"990000001","phone":"0912345678,0987654321"}),
        json!({"uin":"990000001","phone":"0912345678","target":"untrusted"}),
        json!({"uin":"990000001","phone":"+84912345678"}),
    ] {
        let (status, value) = handle_rest_request_with_managed(
            &session,
            "POST",
            PATH,
            &body.to_string(),
            ":memory:",
            Some(&ctx),
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(value, json!({"status": "INVALID_REQUEST"}));
    }
    let (status, value) = handle_rest_request_with_managed(
        &session,
        "POST",
        "/api/v1/lookup/phone?phone=0912345678",
        "{}",
        ":memory:",
        Some(&ctx),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(value, json!({"status": "INVALID_REQUEST"}));
}

#[test]
fn desk_worker_phone_actions_require_explicit_open_and_do_not_send() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;
    use zalo_rust::citilap_bridge::{
        BridgeConfig, DeskBridgeHandle, DeskCmd, DeskEvent, PhoneAction, PhoneReply,
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let (desk, _) = DeskBridgeHandle::spawn_with_join_handle(
        BridgeConfig {
            base_url,
            api_token: "fixture-session".into(),
        },
        eframe::egui::Context::default(),
    );
    let account = "acc_zalo_777001";
    let phone = "0912345678";
    let query = PhoneAction::Lookup {
        account_id: account.into(),
        phone: phone.into(),
    };
    assert!(!format!("{query:?}").contains(phone));
    let ticket = "a".repeat(32);
    let responses = [
        (
            PhoneAction::Accounts,
            "GET /api/inbox/v2/bootstrap",
            json!({"accounts":[{"id":account,"name":"Desk","lookup_available":true},
                {"id":"other","name":"Other","lookup_available":false}]}),
        ),
        (
            query,
            "POST /api/inbox/v2/zalo/phone-lookups",
            json!({"account_id":account, "lookup_id":ticket, "status":"FOUND","display_name":"Customer"}),
        ),
        (
            PhoneAction::Open {
                account_id: account.into(),
                lookup_id: ticket.clone(),
            },
            "POST /api/inbox/v2/zalo/open-conversation",
            json!({"account_id":account,"conversation_id":"conv1"}),
        ),
    ];
    let actions = responses.clone().map(|v| v.0);
    let server = std::thread::spawn(move || {
        for (_, expected, data) in responses {
            let (mut socket, headers, mut reader) = loop {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut headers = String::new();
                while reader.read_line(&mut headers).unwrap() > 0 && !headers.ends_with("\r\n\r\n")
                {
                }
                if headers.starts_with("GET /api/desk/v1/stream ") {
                    write!(socket, "HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    continue;
                }
                break (socket, headers, reader);
            };

            assert_eq!(
                headers.lines().next().unwrap(),
                format!("{expected} HTTP/1.1")
            );
            assert!(headers
                .to_lowercase()
                .contains("authorization: bearer fixture-session"));
            let len: usize = headers
                .lines()
                .find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|n| n.parse().ok())
                })
                .unwrap_or(0);
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            if len > 0 {
                let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(body["account_id"], account);
                if expected.ends_with("phone-lookups") {
                    assert_eq!(body["phone"], phone);
                    assert_eq!(body["request_id"].as_str().unwrap().len(), 32);
                } else {
                    assert_eq!(
                        body,
                        json!({"account_id": account,"lookup_id":"a".repeat(32)})
                    );
                }
            }
            let body = data.to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    for (seq, action) in actions.into_iter().enumerate() {
        desk.cmd_tx
            .send(DeskCmd::Phone(seq as u64, action))
            .unwrap();
        let event = loop {
            let event = desk
                .evt_rx
                .recv_timeout(Duration::from_secs(8))
                .unwrap()
                .event;
            if !matches!(
                event,
                DeskEvent::SseDisconnected | DeskEvent::Connected(false)
            ) {
                break event;
            }
        };
        match event {
            DeskEvent::Phone(0, PhoneReply::Accounts(a)) => {
                assert_eq!(a, vec![(account.to_string(), "Desk".to_string())])
            }
            DeskEvent::Phone(1, PhoneReply::Found(id, _)) => assert_eq!(id, ticket),
            DeskEvent::Phone(2, PhoneReply::Opened(id)) => assert_eq!(id, "conv1"),
            DeskEvent::Phone(_, reply) => panic!("Unexpected phone reply {reply:?}"),
            _ => panic!("Unexpected event during phone request"),
        }
    }
    server.join().unwrap();
}
