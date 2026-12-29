//! Follow-ups to the review of the MCP unread/mark-read/scheduled tools and the hydration index:
//! unread previews come from the unread rows, ids compare without leading zeros, a claimed
//! scheduled message cannot be cancelled (nor sent twice by "send now"), `zalo_mark_read` saves
//! no read point for a refused receipt, and re-registering a merged message adds no text
//! candidate. No test touches the network.
//!
//! Scheduler and MCP history calls reopen the database by path, so those tests use a file in a
//! temporary directory; the store-only tests use `:memory:`.

use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;
use zalo_rust::api_mcp::handle_mcp_request;
use zalo_rust::chat::ChatMessage;
use zalo_rust::hydrate_match::HydrateMatchIndex;
use zalo_rust::scheduler;
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::store::{MessageStore, StoredMessage, StoredThread};

fn thread(id: &str, read_point: &str) -> StoredThread {
    StoredThread {
        thread_id: id.into(),
        name: id.into(),
        last_read_msg_id: read_point.into(),
        ..Default::default()
    }
}

fn incoming(id: &str, thread: &str, sender: &str, text: &str, ts: i64) -> StoredMessage {
    StoredMessage {
        msg_id: id.into(),
        thread_id: thread.into(),
        sender_id: format!("{sender}_id"),
        sender_name: sender.into(),
        text: text.into(),
        msg_type: "webchat".into(),
        ts,
        is_outgoing: false,
        raw_json: "{}".into(),
    }
}

#[test]
fn unread_preview_comes_from_the_newest_unread_message() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store.upsert_thread(&thread("t", "10")).unwrap();
    store.upsert_message(&incoming("11", "t", "Lan", "tin chưa đọc", 100)).unwrap();
    // Newer incoming rows that are not unread: a local id, and a read id with a later time.
    store.upsert_message(&incoming("backup:7", "t", "Minh", "bản sao lưu", 300)).unwrap();
    store.upsert_message(&incoming("9", "t", "Hoa", "tin đã đọc", 200)).unwrap();

    let list = store.list_unread_threads(10).unwrap();
    assert_eq!(list.len(), 1);
    let entry = &list[0];
    assert_eq!(entry.unread_count, 1);
    assert_eq!(entry.latest_ts, 100);
    assert_eq!(entry.latest_text, "tin chưa đọc");
    assert_eq!(entry.latest_sender, "Lan");
    assert_eq!(store.unread_thread("t").unwrap().as_ref(), Some(entry));
}

#[test]
fn unread_ids_compare_without_leading_zeros() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store.upsert_thread(&thread("zeros-read", "0012")).unwrap();
    store.upsert_message(&incoming("12", "zeros-read", "An", "đã đọc", 1)).unwrap();
    store.upsert_message(&incoming("013", "zeros-read", "An", "mới", 2)).unwrap();
    store.upsert_thread(&thread("zeros-msg", "12")).unwrap();
    store.upsert_message(&incoming("0012", "zeros-msg", "Bình", "đã đọc", 3)).unwrap();
    store.upsert_message(&incoming("00011", "zeros-msg", "Bình", "cũ hơn", 4)).unwrap();

    let read = store.unread_thread("zeros-read").unwrap().expect("013 is after 0012");
    assert_eq!(read.unread_count, 1);
    assert_eq!(read.latest_text, "mới");
    assert!(store.unread_thread("zeros-msg").unwrap().is_none(), "0012 and 00011 are not after 12");
}

#[test]
fn claimed_scheduled_messages_cannot_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    let db = path.to_str().unwrap();
    let now = 1_800_000_000;
    let pending = scheduler::schedule_message(db, "t", "T", false, "chờ", now + 600, now).unwrap();
    let due = scheduler::schedule_message(db, "t", "T", false, "đến giờ", now + 60, now).unwrap();
    let failed = scheduler::schedule_message(db, "t", "T", false, "lỗi", now + 900, now).unwrap();
    scheduler::mark_scheduled_failed(db, failed.id, "mạng").unwrap();

    let claimed = scheduler::claim_due_scheduled_messages(db, now + 120).unwrap();
    assert_eq!(claimed.iter().map(|m| m.id).collect::<Vec<_>>(), [due.id]);

    let sending = scheduler::cancel_scheduled_message(db, due.id);
    assert!(matches!(sending, Ok(false)), "the worker is delivering it");
    assert_eq!(
        scheduler::cancel_result_message(&sending),
        "Tin nhắn hẹn giờ đang được gửi hoặc đã gửi, không thể hủy"
    );
    let left: Vec<i64> = scheduler::list_pending_scheduled(db, None)
        .unwrap()
        .iter()
        .map(|m| m.id)
        .collect();
    assert!(left.contains(&due.id), "a claimed row stays until the worker settles it");

    let ok = scheduler::cancel_scheduled_message(db, pending.id);
    assert!(matches!(ok, Ok(true)));
    assert_eq!(scheduler::cancel_result_message(&ok), "Đã hủy tin nhắn hẹn giờ");
    assert!(matches!(scheduler::cancel_scheduled_message(db, failed.id), Ok(true)));

    scheduler::mark_scheduled_sent(db, due.id).unwrap();
    assert!(matches!(scheduler::cancel_scheduled_message(db, due.id), Ok(false)));
    let err: anyhow::Result<bool> = Err(anyhow::anyhow!("khóa CSDL"));
    assert_eq!(
        scheduler::cancel_result_message(&err),
        "⚠️ Lỗi hủy tin nhắn hẹn giờ: khóa CSDL"
    );
}

/// "Gửi ngay" claims the row atomically (`sending`) via `trigger_send_scheduled_now` before
/// dispatching to the worker, preventing both double-send and losing the row on offline send (#388).
#[test]
fn send_now_and_cancel_follow_the_cancel_result() {
    let modals = std::fs::read_to_string("src/gui/modals.rs")
        .expect("modals")
        .replace("\r\n", "\n");
    let start = modals.find("if let Some(item) = action_send_now {").expect("send now");
    let block = &modals[start..start + modals[start..].find("\n        }\n").expect("end")];
    assert!(
        block.contains("self.trigger_send_scheduled_now(item.id)"),
        "send now must route through atomic claim helper trigger_send_scheduled_now"
    );
    let gui = std::fs::read_to_string("src/gui.rs")
        .expect("gui")
        .replace("\r\n", "\n");
    let fn_start = gui
        .find("pub(super) fn trigger_send_scheduled_now(")
        .expect("trigger_send_scheduled_now");
    let fn_block = &gui[fn_start..gui.len().min(fn_start + 1600)];
    let claim = fn_block
        .find("claim_scheduled_message_now(")
        .expect("atomic claim");
    let send = fn_block
        .find("WorkerCmd::SendScheduledNow")
        .expect("send scheduled now");
    assert!(
        claim < send,
        "send now must atomically claim before dispatching SendScheduledNow"
    );
    for file in ["src/gui/modals.rs", "src/gui/workspace.rs"] {
        let src = std::fs::read_to_string(file).expect("gui").replace("\r\n", "\n");
        assert!(
            !src.contains("let _ = crate::scheduler::cancel_scheduled_message("),
            "{file} ignores the cancel result"
        );
    }
}

#[test]
fn re_registering_a_merged_message_adds_no_text_candidate() {
    let base = ChatMessage {
        id: "100".into(),
        text: "ok".into(),
        ts: 0,
        ..Default::default()
    };
    let mut messages = vec![base];
    let mut index = HydrateMatchIndex::new(&messages);
    for i in 0..1_000 {
        // Each merge changes the id but keeps the text, as zero-time duplicates do.
        messages[0].id = format!("{}", 200 + i);
        index.insert(0, &messages[0]);
    }
    assert_eq!(index.text_positions(false, " ok "), [0]);
    messages.push(ChatMessage {
        id: "999".into(),
        text: "ok".into(),
        ..Default::default()
    });
    index.insert(1, &messages[1]);
    assert_eq!(index.text_positions(false, "ok"), [0, 1]);
    assert!(index.text_positions(true, "ok").is_empty());
}

fn tool_call(name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

fn tool_payload(response: &Value) -> Value {
    serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

/// With "seen" receipts blocked nothing is sent, so the whole tool runs offline: the read point
/// is saved for the account captured once at the start and the answer says no receipt went out.
#[tokio::test]
async fn mark_read_with_receipts_blocked_saves_the_read_point_offline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    let db = path.to_str().unwrap();
    {
        let mut store = MessageStore::open(db).unwrap();
        store.ensure_profile_owner("owner-1").unwrap();
        store.upsert_thread(&thread("thread-a", "10")).unwrap();
        store.upsert_message(&incoming("11", "thread-a", "Lan", "chưa đọc", 5)).unwrap();
    }
    let mut session = Session::new(false, false, false).unwrap();
    session.login = Some(LoginInfo {
        uin: "owner-1".into(),
        display_name: "Owner".into(),
        ..Default::default()
    });
    let session = Arc::new(Mutex::new(session));

    zalo_rust::session::set_privacy_blocker(false, false, true);
    let marked =
        handle_mcp_request(&session, &tool_call("zalo_mark_read", json!({ "thread_id": "thread-a" })), db)
            .await
            .unwrap();
    zalo_rust::session::set_privacy_blocker(false, false, false);
    assert_eq!(marked["result"]["isError"], false, "{marked}");
    let marked = tool_payload(&marked);
    assert_eq!(marked["msg_id"], "11");
    assert_eq!(marked["seen_receipt_sent"], false);

    let store = MessageStore::open(db).unwrap();
    assert!(store.unread_thread("thread-a").unwrap().is_none(), "read point saved");
}

/// A receipt the server refuses (non-zero `error_code`) fails the tool before the read point is
/// saved, and the tool reads the account once.
#[test]
fn mark_read_checks_the_receipt_before_saving() {
    let src = std::fs::read_to_string("src/api_mcp.rs").expect("api").replace("\r\n", "\n");
    let start = src.find("\"zalo_mark_read\" => {").expect("arm");
    let arm = &src[start..start + src[start..].find("\"zalo_send_file\" => {").expect("next")];
    let check = arm.find(".and_then(Session::check_api_error)").expect("receipt checked");
    let save = arm.find("store.set_thread_read(").expect("save");
    assert!(check < save);
    assert!(!arm.contains("session_account(session)"), "one account snapshot for the whole call");
}
