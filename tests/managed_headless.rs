//! Offline regression tests for Phase 9.2b managed headless `--api-only` mode.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::sync::{mpsc, watch, Mutex};
use zalo_rust::api_mcp::{handle_rest_request, handle_rest_request_with_managed};
use zalo_rust::background_accounts::{
    drive_managed_inbound, validate_managed_session, ManagedState, ManagedStatusContext,
};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::single_instance::{self, Acquired};
use zalo_rust::socket::{LinkStatus, WsEvent, CMD_PUSH_MSG_1_1};
use zalo_rust::store::MessageStore;

static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "ctdz-p92b-{tag}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create isolated temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn make_session(uin: Option<&str>, sek: Option<&str>, expired: bool) -> Session {
    let mut s = Session::new(false, false, false).expect("new session");
    if let Some(u) = uin {
        s.login = Some(LoginInfo {
            uin: u.to_string(),
            display_name: format!("Shop {u}"),
            ..Default::default()
        });
    }
    s.zpw_sek = sek.map(str::to_string);
    if expired {
        s.mark_expired();
    }
    s
}

fn fake_push_event(from_uid: &str, to_uid: &str, msg_id: &str, text: &str, ts_ms: i64) -> WsEvent {
    WsEvent {
        version: 1,
        cmd: CMD_PUSH_MSG_1_1,
        sub_cmd: 0,
        payload: json!({
            "data": {
                "msgs": [{
                    "msgId": msg_id,
                    "uidFrom": from_uid,
                    "idTo": to_uid,
                    "dName": "Khach A",
                    "content": text,
                    "ts": ts_ms.to_string(),
                    "msgType": "webchat"
                }]
            }
        }),
    }
}

#[test]
fn single_instance_exclusive_lock_blocks_duplicate_and_gui_collision() {
    let dir = TempDirGuard::new("lock");
    let first = single_instance::acquire_strict(&dir.path).expect("first acquire");
    let Acquired::Primary(guard) = first else {
        panic!("expected Primary guard");
    };
    assert!(guard.has_exclusive_lock());

    let second = single_instance::acquire_strict(&dir.path).expect("second acquire");
    assert!(
        matches!(second, Acquired::AlreadyRunning),
        "duplicate managed or GUI launch on same data-dir must be refused"
    );

    drop(guard);
    let after_release = single_instance::acquire_strict(&dir.path).expect("reacquire after drop");
    assert!(matches!(after_release, Acquired::Primary(_)));
}

#[cfg(windows)]
#[test]
fn windows_acquire_strict_fails_closed_without_show_event() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = TempDirGuard::new("win-strict-no-event");
    let foreign_lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.path.join(single_instance::LOCK_FILE))
        .expect("hold lock without creating Local\\ show event");

    let second = single_instance::acquire_strict(&dir.path).expect("acquire_strict");
    assert!(
        matches!(second, Acquired::AlreadyRunning),
        "Windows acquire_strict must fail closed on ERROR_SHARING_VIOLATION even without show event"
    );
    drop(foreign_lock);

    let after = single_instance::acquire_strict(&dir.path).expect("reacquire after drop");
    let Acquired::Primary(guard) = after else {
        panic!("expected Primary after foreign lock released");
    };
    assert!(guard.has_exclusive_lock());
}

#[test]
fn validate_managed_session_checks_identity_expiry_and_db_owner() {
    let dir = TempDirGuard::new("validate");
    let db_path = dir.path.join("history_201.db");
    let db_str = db_path.to_string_lossy().into_owned();

    let valid = make_session(Some("201"), Some("sek_valid"), false);
    assert_eq!(
        validate_managed_session(&valid, "201", &db_str),
        ManagedState::Starting
    );
    assert_eq!(
        validate_managed_session(&valid, "202", &db_str),
        ManagedState::WrongUin
    );
    assert_eq!(
        validate_managed_session(&valid, "../bad", &db_str),
        ManagedState::WrongUin
    );

    let logged_out = make_session(None, None, false);
    assert_eq!(
        validate_managed_session(&logged_out, "201", &db_str),
        ManagedState::NeedsQr
    );

    let expired = make_session(Some("201"), Some("sek_valid"), true);
    assert_eq!(
        validate_managed_session(&expired, "201", &db_str),
        ManagedState::NeedsQr
    );

    let mut store = MessageStore::open(&db_str).expect("open store");
    store
        .ensure_storage_owner("999")
        .expect("claim db for another uin");
    drop(store);

    assert_eq!(
        validate_managed_session(&valid, "201", &db_str),
        ManagedState::WrongUin
    );
}

#[tokio::test]
async fn managed_inbound_connect_disconnect_persist_and_dedup() {
    let dir = TempDirGuard::new("inbound");
    let db_path = dir.path.join("history_301.db").to_string_lossy().into_owned();
    let sess = Arc::new(Mutex::new(make_session(Some("301"), Some("sek_301"), false)));
    let ctx = ManagedStatusContext::new("301".into(), ManagedState::Starting);

    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    let (link_tx, link_rx) = watch::channel(LinkStatus::Connecting);

    let pump = tokio::spawn(drive_managed_inbound(
        sess.clone(),
        "301".into(),
        db_path.clone(),
        ctx.clone(),
        ev_rx,
        link_rx,
    ));

    tokio::time::sleep(Duration::from_millis(30)).await;
    let (code, st) = handle_rest_request_with_managed(
        &sess,
        "GET",
        "/api/v1/status",
        "",
        &db_path,
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(st["managed_state"], "STARTING");
    assert_eq!(st["listener_active"], false);

    link_tx.send(LinkStatus::Online).expect("send online");
    tokio::time::sleep(Duration::from_millis(30)).await;
    let (code, st) = handle_rest_request_with_managed(
        &sess,
        "GET",
        "/api/v1/status",
        "",
        &db_path,
        Some(&ctx),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(st["managed_state"], "CONNECTED");
    assert_eq!(st["listener_active"], true);

    let ev = fake_push_event("555001", "301", "900001", "Xin chao shop", 1_700_000_001_000);
    ev_tx.send(ev.clone()).expect("send first");
    ev_tx.send(ev).expect("send duplicate replay");
    tokio::time::sleep(Duration::from_millis(80)).await;

    let (msg_code, msg_body) = handle_rest_request_with_managed(
        &sess,
        "GET",
        "/api/v1/threads/555001/messages?limit=20",
        "",
        &db_path,
        Some(&ctx),
    )
    .await;
    assert_eq!(msg_code, 200);
    let msgs = msg_body["messages"].as_array().expect("messages array");
    assert_eq!(msgs.len(), 1, "replayed message must be deduplicated");
    assert_eq!(msgs[0]["msg_id"], "900001");
    assert_eq!(msgs[0]["text"], "Xin chao shop");

    link_tx
        .send(LinkStatus::Reconnecting { attempt: 1 })
        .expect("send reconnecting");
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(ctx.state(), ManagedState::Starting);

    link_tx
        .send(LinkStatus::AuthRejected { code: -102 })
        .expect("send auth rejected");
    let _ = tokio::time::timeout(Duration::from_secs(2), pump)
        .await
        .expect("pump finishes on AuthRejected");
    assert_eq!(ctx.state(), ManagedState::NeedsQr);

    let (st_code, st_body) = handle_rest_request_with_managed(
        &sess,
        "GET",
        "/api/v1/status",
        "",
        &db_path,
        Some(&ctx),
    )
    .await;
    assert_eq!(st_code, 200);
    assert_eq!(st_body["managed_state"], "NEEDS_QR");
    assert_eq!(st_body["logged_in"], false);
    assert_eq!(st_body["listener_active"], false);
}

#[tokio::test]
async fn managed_mode_rejects_cross_uin_and_logout_while_preserving_legacy_status() {
    let dir = TempDirGuard::new("cross-uin");
    let db_path = dir.path.join("history_401.db").to_string_lossy().into_owned();
    let mut store = MessageStore::open(&db_path).expect("open store");
    store.ensure_storage_owner("401").expect("own 401");
    drop(store);

    let sess = Arc::new(Mutex::new(make_session(Some("402"), Some("sek_402"), false)));
    let ctx = ManagedStatusContext::new("401".into(), ManagedState::Connected);

    let (st_code, st_body) = handle_rest_request_with_managed(
        &sess,
        "GET",
        "/api/v1/status",
        "",
        &db_path,
        Some(&ctx),
    )
    .await;
    assert_eq!(st_code, 200);
    assert_eq!(st_body["managed_state"], "WRONG_UIN");
    assert_eq!(st_body["listener_active"], false);
    assert_eq!(st_body["threads_in_db"], 0);

    for (method, path, body) in [
        ("GET", "/api/v1/threads", ""),
        ("GET", "/api/v1/threads/555001/messages", ""),
        ("POST", "/api/v1/messages/send", r#"{"to_id":"555001","text":"hi"}"#),
        ("GET", "/api/v1/export", ""),
    ] {
        let (code, _) = handle_rest_request_with_managed(
            &sess,
            method,
            path,
            body,
            &db_path,
            Some(&ctx),
        )
        .await;
        assert_eq!(code, 403, "{method} {path} must reject cross-UIN in managed mode");
    }

    // Legacy standalone client (managed = None) must keep backwards-compatible status without managed_state.
    let legacy_sess = Arc::new(Mutex::new(make_session(Some("401"), Some("sek_401"), false)));
    let (legacy_code, legacy_body) =
        handle_rest_request(&legacy_sess, "GET", "/api/v1/status", "", &db_path).await;
    assert_eq!(legacy_code, 200);
    assert_eq!(legacy_body["app"], "ctdozlite");
    assert!(legacy_body.get("managed_state").is_none());
    assert!(legacy_body.get("managed_mode").is_none());
}

#[tokio::test]
async fn managed_inbound_stops_on_cross_uin_db_owner_without_writing() {
    let dir = TempDirGuard::new("db-mismatch");
    let db_path = dir.path.join("history_501.db").to_string_lossy().into_owned();
    let mut store = MessageStore::open(&db_path).expect("open store");
    store.ensure_storage_owner("999").expect("own by 999");
    drop(store);

    let sess = Arc::new(Mutex::new(make_session(Some("501"), Some("sek_501"), false)));
    let ctx = ManagedStatusContext::new("501".into(), ManagedState::Starting);
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    let (link_tx, link_rx) = watch::channel(LinkStatus::Online);

    let pump = tokio::spawn(drive_managed_inbound(
        sess.clone(),
        "501".into(),
        db_path.clone(),
        ctx.clone(),
        ev_rx,
        link_rx,
    ));

    ev_tx
        .send(fake_push_event("555002", "501", "900002", "Should reject", 1_700_000_002_000))
        .expect("send event");
    let _ = tokio::time::timeout(Duration::from_secs(2), pump)
        .await
        .expect("pump must stop on cross-UIN db owner");
    drop(link_tx);

    assert_eq!(ctx.state(), ManagedState::WrongUin);
    let check_store = MessageStore::open(&db_path).expect("reopen store");
    let msgs = check_store.messages_for("555002", 10).expect("query");
    assert!(msgs.is_empty(), "cross-UIN DB must not receive messages");
}
