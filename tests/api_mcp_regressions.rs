use rusqlite::Connection;
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;
use zalo_rust::api_mcp::{
    handle_mcp_request, handle_mcp_request_bound, handle_rest_request,
    handle_rest_request_with_managed, read_http_request, run_local_http_server,
};
use zalo_rust::background_accounts::{ManagedState, ManagedStatusContext};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::store::{self, MessageStore, StoredMessage, StoredThread};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

#[tokio::test]
async fn local_http_requires_an_api_token_before_listening() {
    if std::env::var("CTDOZLITE_API_TOKEN").is_ok_and(|value| !value.trim().is_empty()) {
        return;
    }
    let session = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    let error = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        run_local_http_server(session, 0, String::new()),
    )
    .await
    .expect("tokenless server must exit before listening")
    .unwrap_err();
    assert!(error.to_string().contains("CTDOZLITE_API_TOKEN"));
}

struct TempCwdGuard {
    original: PathBuf,
    temp_dir: PathBuf,
}

impl TempCwdGuard {
    fn new() -> Self {
        let original = std::env::current_dir().unwrap();
        let temp_dir = std::env::temp_dir().join(format!(
            "ctdo-api-mcp-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_current_dir(&temp_dir).unwrap();
        Self { original, temp_dir }
    }
}

impl Drop for TempCwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
        let _ = fs::remove_dir_all(&self.temp_dir);
    }
}

fn seed_account_message(uin: &str, thread_id: &str, msg_id: &str, text: &str) {
    let db_path = store::db_path_for_account(uin);
    let mut store = MessageStore::open(&db_path).unwrap();
    store
        .upsert_thread(&StoredThread {
            thread_id: thread_id.into(),
            name: format!("Thread {thread_id}"),
            is_group: false,
            last_ts: 1_795_000_000_000,
            ..Default::default()
        })
        .unwrap();
    store
        .upsert_message(&StoredMessage {
            msg_id: msg_id.into(),
            thread_id: thread_id.into(),
            sender_id: "sender_1".into(),
            sender_name: "Alice".into(),
            text: text.into(),
            msg_type: "text".into(),
            ts: 1_795_000_000_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();
}

fn set_logged_in(session: &mut Session, uin: &str, display_name: &str) {
    session.login = Some(LoginInfo {
        uin: uin.into(),
        display_name: display_name.into(),
        zpw_sek: format!("sek_{uin}"),
        ..Default::default()
    });
    session.zpw_sek = Some(format!("sek_{uin}"));
}

#[tokio::test]
async fn group_snapshot_exposes_total_and_avatar_only_for_current_account() {
    let _guard = TempCwdGuard::new();
    let mut base = Session::new(false, false, false).unwrap();
    set_logged_in(&mut base, "acc_1", "One");
    let session = Arc::new(Mutex::new(base));
    let avatar = "https://s120-ava-talk.zadn.vn/group/1.jpg";
    let mut thread = zalo_rust::chat::Thread {
        id: "222".into(),
        name: "Group".into(),
        avatar: Some(avatar.into()),
        is_group: true,
        ..Default::default()
    };
    thread.apply_group_sidebar_metadata(&json!({"totalMember": "25"}));
    let mut partial_only = zalo_rust::chat::Thread {
        id: "223".into(),
        name: "Partial Roster".into(),
        is_group: true,
        ..Default::default()
    };
    partial_only.apply_group_sidebar_metadata(&json!({
        "memVerList": ["10_0", "11_0", "12_0"],
        "topMember": [{"id": "10", "displayName": "Alice"}]
    }));
    assert_eq!(partial_only.presentation.members.len(), 3);
    assert_eq!(partial_only.presentation.member_count, None);
    let mut existing = thread.clone();
    existing.presentation.member_count = None;
    zalo_rust::chat::merge_thread_into(&mut existing, thread, true);
    zalo_rust::chat::save_threads_cache_for("acc_1", &[existing, partial_only]);
    let (code, page) = handle_rest_request(&session, "GET", "/api/v1/threads", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["member_count"], 25);
    assert_eq!(page["threads"][0]["group_avatar"], avatar);
    assert!(page["threads"][1]["member_count"].is_null());
    set_logged_in(&mut *session.lock().await, "acc_2", "Two");
    let (_, page) = handle_rest_request(&session, "GET", "/api/v1/threads", "", "").await;
    assert_eq!(page["threads"], json!([]));
}

#[tokio::test]
async fn managed_group_enrichment_is_account_scoped_and_ignores_stale_or_partial_counts() {
    let _guard = TempCwdGuard::new();
    let mut base = Session::new(false, false, false).unwrap();
    set_logged_in(&mut base, "acc_m1", "Managed One");
    let session = Arc::new(Mutex::new(base));

    let cached_avatar = "https://s120-ava-talk.zadn.vn/group/cached.jpg";
    let fresh_avatar = "https://s120-ava-talk.zadn.vn/group/fresh.jpg";
    let mut group_known = zalo_rust::chat::Thread {
        id: "333".into(),
        name: "Stale Name".into(),
        avatar: Some(cached_avatar.into()),
        is_group: true,
        ..Default::default()
    };
    group_known.presentation.member_count = Some(3);
    let mut group_partial = zalo_rust::chat::Thread {
        id: "group_444".into(),
        name: "Cached Partial".into(),
        avatar: Some(cached_avatar.into()),
        is_group: true,
        ..Default::default()
    };
    group_partial.presentation.member_count = Some(2);
    zalo_rust::chat::save_threads_cache_for("acc_m1", &[group_known, group_partial]);

    let mut info = serde_json::Map::new();
    info.insert(
        "333".into(),
        json!({
            "name": "Fresh Group",
            "fullAvt": fresh_avatar,
            "totalMember": 42,
            "memVerList": ["1_0", "2_0"]
        }),
    );
    info.insert(
        "444".into(),
        json!({
            "name": "Partial Roster Group",
            "avt": "https://s120-ava-talk.zadn.vn/group/default",
            "memVerList": ["1_0", "2_0", "3_0"]
        }),
    );
    let ids = vec!["333".into(), "group_444".into()];
    let empty_removed = HashSet::new();

    let ctx = ManagedStatusContext::new("acc_m1".into(), ManagedState::Starting);
    ctx.apply_group_profiles("acc_m1", &ids, &info, &empty_removed);
    let (code, page) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["name"], "Stale Name");
    assert!(page["threads"][0]["member_count"].is_null());
    assert!(page["threads"][1]["member_count"].is_null());

    ctx.set_state(ManagedState::Connected);
    ctx.apply_group_profiles("acc_m2", &ids, &info, &empty_removed);
    let (code, page) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["name"], "Stale Name");
    assert!(page["threads"][0]["member_count"].is_null());

    ctx.apply_group_profiles("acc_m1", &ids, &info, &empty_removed);
    let (code, page) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["name"], "Fresh Group");
    assert_eq!(page["threads"][0]["member_count"], 42);
    assert_eq!(page["threads"][0]["group_avatar"], fresh_avatar);
    assert_eq!(page["threads"][1]["name"], "Partial Roster Group");
    assert!(page["threads"][1]["member_count"].is_null());
    assert_eq!(page["threads"][1]["group_avatar"], cached_avatar);

    let mut wrong_owner = zalo_rust::chat::Thread {
        id: "333".into(),
        name: "Other Account Group".into(),
        avatar: Some(cached_avatar.into()),
        is_group: true,
        ..Default::default()
    };
    wrong_owner.presentation.member_count = Some(9);
    ctx.enrich_group("acc_m2", &mut wrong_owner);
    assert_eq!(wrong_owner.name, "Other Account Group");
    assert_eq!(wrong_owner.avatar.as_deref(), Some(cached_avatar));
    assert_eq!(wrong_owner.presentation.member_count, None);

    let removed = HashSet::from(["333".to_string()]);
    ctx.apply_group_profiles("acc_m1", &["333".into()], &serde_json::Map::new(), &removed);
    let (code, page) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["name"], "Stale Name");
    assert!(page["threads"][0]["member_count"].is_null());

    ctx.apply_group_profiles("acc_m1", &ids, &info, &empty_removed);
    ctx.set_state(ManagedState::Error);
    ctx.set_state(ManagedState::Connected);
    let (code, page) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(page["threads"][0]["name"], "Stale Name");
    assert!(page["threads"][0]["member_count"].is_null());

    set_logged_in(&mut *session.lock().await, "acc_m2", "Wrong Owner");
    let (code, _) = handle_rest_request_with_managed(
        &session,
        "GET",
        "/api/v1/threads",
        "",
        "",
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 403);
}

#[tokio::test]
async fn dynamic_rest_and_mcp_track_account_switches_and_logout_isolation() {
    let guard = TempCwdGuard::new();

    let mut base_session = Session::new(false, false, false).unwrap();
    set_logged_in(&mut base_session, "acc_1", "Account One");
    let session = Arc::new(Mutex::new(base_session));

    seed_account_message("acc_1", "t_shared", "m_1", "hello from acc_1");
    seed_account_message("acc_2", "t_shared", "m_2", "hello from acc_2");

    let (status_code, status_body) =
        handle_rest_request(&session, "GET", "/api/v1/status", "", "").await;
    assert_eq!(status_code, 200);
    assert_eq!(status_body["logged_in"], true);
    assert_eq!(status_body["uin"], "acc_1");
    assert_eq!(status_body["display_name"], "Account One");
    assert_eq!(status_body["threads_in_db"], 1);
    assert_eq!(status_body["pending_scheduled"], 0);

    let sched_req_1 = json!({
        "to_id": "t_shared",
        "thread_name": "Thread One",
        "text": "scheduled for acc_1",
        "when": "+15m"
    })
    .to_string();
    let (code, body) =
        handle_rest_request(&session, "POST", "/api/v1/messages/schedule", &sched_req_1, "").await;
    assert_eq!(code, 200);
    assert_eq!(body["ok"], true);
    assert_eq!(body["scheduled"]["text"], "scheduled for acc_1");

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/scheduled", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(body["scheduled"].as_array().unwrap().len(), 1);
    assert_eq!(body["scheduled"][0]["text"], "scheduled for acc_1");

    let (code, body) =
        handle_rest_request(&session, "GET", "/api/v1/threads/t_shared/messages", "", "").await;
    assert_eq!(code, 200);
    let msgs_1 = body["messages"].as_array().unwrap();
    assert_eq!(msgs_1.len(), 1);
    assert_eq!(msgs_1[0]["text"], "hello from acc_1");
    let (code, page) =
        handle_rest_request(&session, "GET", "/api/v1/threads?offset=1&limit=12", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(page["total"], 1);
    assert_eq!(page["offset"], 1);
    assert_eq!(page["threads"], json!([]));

    {
        let mut s = session.lock().await;
        set_logged_in(&mut s, "acc_2", "Account Two");
    }

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/status", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(body["logged_in"], true);
    assert_eq!(body["uin"], "acc_2");
    assert_eq!(body["display_name"], "Account Two");
    assert_eq!(body["threads_in_db"], 1);
    assert_eq!(body["pending_scheduled"], 0);

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/scheduled", "", "").await;
    assert_eq!(code, 200);
    assert!(body["scheduled"].as_array().unwrap().is_empty());

    let (code, body) =
        handle_rest_request(&session, "GET", "/api/v1/threads/t_shared/messages", "", "").await;
    assert_eq!(code, 200);
    let msgs_2 = body["messages"].as_array().unwrap();
    assert_eq!(msgs_2.len(), 1);
    assert_eq!(msgs_2[0]["text"], "hello from acc_2");

    let sched_req_2 = json!({
        "to_id": "t_shared",
        "thread_name": "Thread Two",
        "text": "scheduled for acc_2",
        "when": "+15m"
    })
    .to_string();
    let (code, body) =
        handle_rest_request(&session, "POST", "/api/v1/messages/schedule", &sched_req_2, "").await;
    assert_eq!(code, 200);
    assert_eq!(body["scheduled"]["text"], "scheduled for acc_2");

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/scheduled", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(body["scheduled"].as_array().unwrap().len(), 1);
    assert_eq!(body["scheduled"][0]["text"], "scheduled for acc_2");

    {
        let mut s = session.lock().await;
        s.login = None;
        s.zpw_sek = None;
    }

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/status", "", "").await;
    assert_eq!(code, 200);
    assert_eq!(body["logged_in"], false);
    assert_eq!(body["uin"], "");
    assert_eq!(body["threads_in_db"], 0);
    assert_eq!(body["pending_scheduled"], 0);

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/scheduled", "", "").await;
    assert_eq!(code, 200);
    assert!(body["scheduled"].as_array().unwrap().is_empty());

    let (code, body) =
        handle_rest_request(&session, "GET", "/api/v1/threads/t_shared/messages", "", "").await;
    assert_eq!(code, 200);
    assert!(body["messages"].as_array().unwrap().is_empty());

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/threads", "", "").await;
    assert_eq!(code, 200);
    assert!(body["threads"].as_array().unwrap().is_empty());

    let (code, body) =
        handle_rest_request(&session, "GET", "/api/v1/search?q=hello", "", "").await;
    assert_eq!(code, 200);
    assert!(body["results"].as_array().unwrap().is_empty());

    let (code, body) = handle_rest_request(&session, "GET", "/api/v1/export", "", "").await;
    assert_eq!(code, 200);
    assert!(body["threads"].as_array().unwrap().is_empty());
    assert!(body["scheduled_messages"].as_array().unwrap().is_empty());

    let (code, body) =
        handle_rest_request(&session, "POST", "/api/v1/messages/schedule", &sched_req_1, "").await;
    assert_eq!(code, 400);
    assert_eq!(body["error"], "Chưa đăng nhập phiên Zalo");

    let (code, body) = handle_rest_request(&session, "DELETE", "/api/v1/scheduled/1", "", "").await;
    assert_eq!(code, 400);
    assert_eq!(body["error"], "Chưa đăng nhập phiên Zalo");

    let mcp_threads = handle_mcp_request(
        &session,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": { "uri": "zalo://threads" }
        }),
        "",
    )
    .await
    .unwrap();
    assert_eq!(mcp_threads["result"]["contents"][0]["text"], "[]");

    let mcp_privacy = handle_mcp_request(
        &session,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "zalo_privacy",
                "arguments": { "action": "status", "thread_id": "t_shared" }
            }
        }),
        "",
    )
    .await
    .unwrap();
    assert_eq!(mcp_privacy["result"]["isError"], true);
    assert!(mcp_privacy["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Chưa đăng nhập phiên Zalo"));

    assert!(!guard.temp_dir.join("zalo_history.db").exists());

    let explicit_db = guard.temp_dir.join("explicit_cli.db");
    let explicit_db_str = explicit_db.to_str().unwrap();
    let (code, body) = handle_rest_request(
        &session,
        "POST",
        "/api/v1/messages/schedule",
        &sched_req_1,
        explicit_db_str,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(body["scheduled"]["text"], "scheduled for acc_1");
    assert!(explicit_db.exists());
}

#[tokio::test]
async fn send_uses_session_and_thread_validation_with_a_bound_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    let db = path.to_str().unwrap();
    MessageStore::open(db)
        .unwrap()
        .ensure_profile_owner("owner-1")
        .unwrap();
    let session = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    let send_args = json!({"to_id": "thread-1", "text": "test message"});
    let (status, response) = handle_rest_request(
        &session,
        "POST",
        "/api/v1/messages/send",
        &send_args.to_string(),
        db,
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(response["error"], "chưa đăng nhập");

    let send = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "zalo_send_message", "arguments": send_args }
    });
    let response = handle_mcp_request(&session, &send, db).await.unwrap();
    assert_eq!(response["result"]["isError"], true);

    set_logged_in(&mut *session.lock().await, "other-1", "Another account");
    let response = handle_mcp_request_bound(&session, &send, db, &Some("other-thread".into()))
        .await
        .unwrap();
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("wrong_thread"));
}

#[tokio::test]
async fn configured_history_requires_its_owner() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    let db = path.to_str().unwrap();
    let mut history = MessageStore::open(db).unwrap();
    history.ensure_profile_owner("owner-1").unwrap();
    history
        .upsert_thread(&StoredThread {
            thread_id: "thread-1".into(),
            name: "Owner thread".into(),
            ..Default::default()
        })
        .unwrap();
    let journal_mode: String = history
        .conn
        .query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "delete");
    drop(history);
    let session = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    for path in [
        "/api/v1/status",
        "/api/v1/threads",
        "/api/v1/threads/thread-1/messages",
        "/api/v1/search?q=test",
        "/api/v1/scheduled",
        "/api/v1/export",
    ] {
        let (status, _) = handle_rest_request(&session, "GET", path, "", db).await;
        assert_eq!(status, 403, "{path}");
    }

    let read = json!({
        "jsonrpc": "2.0", "id": 2, "method": "resources/read",
        "params": { "uri": "zalo://threads" }
    });
    let response = handle_mcp_request(&session, &read, db).await.unwrap();
    assert_eq!(response["error"]["code"], -32000);
    let (status, response) =
        handle_rest_request(&session, "POST", "/api/v1/mcp", &read.to_string(), db).await;
    assert_eq!(status, 403);
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 2);
    assert_eq!(response["error"]["code"], -32000);

    set_logged_in(&mut *session.lock().await, "other-1", "Another account");
    let response = handle_mcp_request(&session, &read, db).await.unwrap();
    assert_eq!(response["error"]["code"], -32000);

    let journal_mode: String = Connection::open(db)
        .unwrap()
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "delete");

    set_logged_in(&mut *session.lock().await, "owner-1", "Profile owner");
    let (status, response) = handle_rest_request(&session, "GET", "/api/v1/status", "", db).await;
    assert_eq!(status, 200);
    assert_eq!(response["threads_in_db"], 1);
    let journal_mode: String = Connection::open(db)
        .unwrap()
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "wal");
}

#[tokio::test]
async fn configured_scheduled_database_open_failure_is_operational() {
    let dir = tempfile::tempdir().unwrap();
    let session = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    let (status, response) = handle_rest_request(
        &session,
        "GET",
        "/api/v1/scheduled",
        "",
        dir.path().to_str().unwrap(),
    )
    .await;
    assert_eq!(status, 500);
    assert_eq!(response["ok"], false);
    assert!(response["error"].as_str().unwrap().contains("database"));
}

#[tokio::test]
async fn scheduled_reads_leave_schema_uninitialized() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    let db = path.to_str().unwrap();
    assert!(zalo_rust::scheduler::list_pending_scheduled(db, None)
        .unwrap()
        .is_empty());

    let session = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    let (status, response) = handle_rest_request(
        &session,
        "GET",
        "/api/v1/scheduled?thread_id=thread-1",
        "",
        db,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(response["scheduled"], json!([]));

    let scheduled_table_exists: bool = Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'scheduled_messages')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!scheduled_table_exists);
}

#[tokio::test]
async fn read_http_request_reassembles_split_header_and_chunked_body_writes() {
    let body = r#"{"rules":[{"id":"verify-rule-1","keyword":"ping"}]}"#;
    let head = format!(
        "POST /api/v1/autoreply HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let (mut client, mut server) = tokio::io::duplex(256);
    let writer = tokio::spawn(async move {
        client.write_all(head.as_bytes()).await.unwrap();
        client.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(15)).await;
        let mid = body.len() / 2;
        client.write_all(&body.as_bytes()[..mid]).await.unwrap();
        client.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(15)).await;
        client.write_all(&body.as_bytes()[mid..]).await.unwrap();
        client.flush().await.unwrap();
    });

    let (parsed_head, parsed_body) = read_http_request(&mut server).await.unwrap();
    writer.await.unwrap();
    assert!(parsed_head.starts_with("POST /api/v1/autoreply HTTP/1.1"));
    assert_eq!(parsed_body, body);
}

#[tokio::test]
async fn read_http_request_rejects_oversized_and_malformed_content_length() {
    let (mut client, mut server) = tokio::io::duplex(256);
    client
        .write_all(b"POST /api/v1/autoreply HTTP/1.1\r\nContent-Length: 999999\r\n\r\n")
        .await
        .unwrap();
    drop(client);
    assert_eq!(read_http_request(&mut server).await.unwrap_err().0, 413);

    let (mut client2, mut server2) = tokio::io::duplex(256);
    client2
        .write_all(b"POST /api/v1/autoreply HTTP/1.1\r\nContent-Length: nope\r\n\r\n")
        .await
        .unwrap();
    drop(client2);
    assert_eq!(read_http_request(&mut server2).await.unwrap_err().0, 400);
}
