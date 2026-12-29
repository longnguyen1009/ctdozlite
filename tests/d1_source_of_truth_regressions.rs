use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::store::{
    persist_received_messages, persist_threads, persist_user_message_deltas, MessageStore,
    StoredMessage,
};

fn sample_msg(id: &str, cli_id: &str, text: &str, ts: i64) -> ChatMessage {
    ChatMessage {
        id: id.to_string(),
        client_message_id: cli_id.to_string(),
        sender: "Alice".to_string(),
        text: text.to_string(),
        time: "10:00".to_string(),
        ts,
        is_outgoing: false,
        ..Default::default()
    }
}

#[test]
fn deleted_message_is_tombstoned_and_never_resurrected_by_upsert() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10001".to_string(),
        name: "Alice".to_string(),
        messages: vec![sample_msg("srv-100", "1700000000100", "hello", 1700000000100)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread.clone()]).unwrap(), 1);

    store
        .delete_message("10001", "srv-100", 1700000000100)
        .expect("delete message");
    assert!(store.messages_for("10001", 50).unwrap().is_empty());

    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 0);
    for alias_id in [
        "srv-100",
        "1700000000100",
        "out_1700000000100",
        "backup:10001:srv-100",
    ] {
        let mut sm = StoredMessage::from(&sample_msg(
            alias_id,
            "1700000000100",
            "hello",
            1700000000100,
        ));
        sm.thread_id = "10001".to_string();
        assert!(
            !store.upsert_message(&sm).unwrap(),
            "alias {alias_id} must not resurrect deleted message"
        );
    }
    assert!(store.messages_for("10001", 50).unwrap().is_empty());
}

#[test]
fn deleted_message_by_timestamp_is_tombstoned() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10002".to_string(),
        name: "Bob".to_string(),
        messages: vec![sample_msg("srv-200", "", "secret", 1700000000200)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread.clone()]).unwrap(), 1);

    store
        .delete_message("10002", "", 1700000000200)
        .expect("delete by ts");
    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 0);
    assert!(store.messages_for("10002", 50).unwrap().is_empty());
}

#[test]
fn deleted_thread_tombstones_old_messages_but_allows_new_messages() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let old_thread = Thread {
        id: "10003".to_string(),
        name: "Carol".to_string(),
        messages: vec![sample_msg("srv-300", "1700000000300", "old", 1700000000300)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[old_thread.clone()]).unwrap(), 1);

    store.delete_thread("10003").expect("delete thread");
    assert!(store.messages_for("10003", 50).unwrap().is_empty());

    assert_eq!(persist_threads(&mut store, &[old_thread]).unwrap(), 0);
    assert!(store.messages_for("10003", 50).unwrap().is_empty());
    let thread_row_count: i64 = store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM threads WHERE thread_id = '10003'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        thread_row_count, 0,
        "replaying tombstoned thread must not recreate an empty threads row"
    );

    let fresh_thread = Thread {
        id: "10003".to_string(),
        name: "Carol".to_string(),
        messages: vec![sample_msg("srv-301", "1700000000301", "new", 1700000000301)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[fresh_thread]).unwrap(), 1);
    let loaded = store.messages_for("10003", 50).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].msg_id, "srv-301");
    let recreated_row_count: i64 = store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM threads WHERE thread_id = '10003'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(recreated_row_count, 1);
}

#[test]
fn thread_summary_clone_strips_messages_and_preserves_presentation() {
    let thread = Thread {
        id: "10004".to_string(),
        name: "Dave".to_string(),
        messages: vec![
            sample_msg("m1", "", "older", 1700000000100),
            sample_msg("m2", "", "newest line", 1700000000900),
        ],
        ..Default::default()
    };
    let summary = thread.summary_clone();
    assert!(summary.messages.is_empty());
    assert_eq!(summary.preview, "newest line");
    assert_eq!(summary.time, "10:00");
    assert_eq!(summary.presentation.last_message_id, "m2");
    assert_eq!(summary.presentation.last_message_ts, 1700000000900);
}

#[test]
fn thread_delta_clone_persists_only_changed_messages() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let msgs: Vec<ChatMessage> = (0..50)
        .map(|i| sample_msg(&format!("m-{i}"), "", &format!("msg {i}"), 1700000000000 + i))
        .collect();
    let thread = Thread {
        id: "10005".to_string(),
        name: "Eve".to_string(),
        messages: msgs,
        ..Default::default()
    };
    let delta = thread.delta_clone(vec![thread.messages[49].clone()]);
    assert_eq!(delta.messages.len(), 1);
    assert_eq!(persist_threads(&mut store, &[delta]).unwrap(), 1);
    let loaded = store.messages_for("10005", 100).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].msg_id, "m-49");
}

#[test]
fn fts5_search_matches_vietnamese_and_tracks_deletes() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10006".to_string(),
        name: "Minh".to_string(),
        messages: vec![
            sample_msg("f1", "", "Họp triển khai kiến trúc ctdozlite", 1700000001000),
            sample_msg("f2", "", "ok", 1700000002000),
            sample_msg("f3", "", "Kiểm tra tìm kiếm tiếng Việt", 1700000003000),
        ],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 3);

    let hits = store.search_messages("kiến trúc", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].msg_id, "f1");

    // Short query (< 3 chars) still works via LIKE fallback.
    let short_hits = store.search_messages("ok", 10).unwrap();
    assert_eq!(short_hits.len(), 1);
    assert_eq!(short_hits[0].msg_id, "f2");

    // Deleting a message removes it from FTS5 search results.
    store.delete_message("10006", "f1", 1700000001000).unwrap();
    assert!(store.search_messages("kiến trúc", 10).unwrap().is_empty());
}

#[test]
fn upgrading_v9_database_creates_deleted_messages_and_backfills_fts5() {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("legacy_v9.db");
    let db_str = db_path.to_str().expect("utf8 path");

    // Simulate an existing v9 database without deleted_messages or messages_fts.
    {
        let conn = rusqlite::Connection::open(&db_path).expect("open raw v9 db");
        conn.execute_batch(
            "CREATE TABLE messages (
                msg_id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL,
                sender_id TEXT,
                sender_name TEXT,
                text TEXT,
                msg_type TEXT,
                ts INTEGER,
                is_outgoing INTEGER,
                raw_json TEXT,
                startup_snapshot_json TEXT NOT NULL DEFAULT '',
                cli_msg_id TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE threads (
                thread_id TEXT PRIMARY KEY,
                name TEXT,
                is_group INTEGER,
                last_ts INTEGER,
                vanish_duration_sec INTEGER NOT NULL DEFAULT 0,
                vanish_started_at_sec INTEGER NOT NULL DEFAULT 0,
                last_read_msg_id TEXT NOT NULL DEFAULT '',
                contact_name INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO threads (thread_id, name, is_group, last_ts)
            VALUES ('10007', 'Lan', 0, 1700000001000);
            INSERT INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json, cli_msg_id)
            VALUES ('v9-msg-1', '10007', '10007', 'Lan', 'Dữ liệu cũ phiên bản chín', 'chat.text', 1700000001000, 0, '{}', '1700000001000');
            PRAGMA user_version = 9;",
        )
        .expect("seed v9 db");
    }

    let mut store = MessageStore::open(db_str).expect("upgrade v9 -> v10");
    let ver: i64 = store
        .conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ver, 10);

    // Backfilled FTS5 index finds existing v9 rows immediately.
    let hits = store.search_messages("phiên bản chín", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].msg_id, "v9-msg-1");

    // Delete via cli_msg_id alias tombstones and prevents resurrection.
    store.delete_message("10007", "out_1700000001000", 0).unwrap();
    assert!(store.messages_for("10007", 10).unwrap().is_empty());
    assert!(store.search_messages("phiên bản chín", 10).unwrap().is_empty());

    let mut replay = StoredMessage::from(&sample_msg(
        "v9-msg-1",
        "1700000001000",
        "Dữ liệu cũ phiên bản chín",
        1700000001000,
    ));
    replay.thread_id = "10007".to_string();
    assert!(!store.upsert_message(&replay).unwrap());
}

#[test]
fn transport_delta_preserves_local_flags_while_user_delta_clears_them() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");

    let mut msg_with_cli = sample_msg("srv-900", "1700000000900", "starred msg", 1700000000900);
    msg_with_cli.is_starred = true;
    msg_with_cli.is_pinned = true;
    msg_with_cli.edited = true;
    msg_with_cli.reactions = vec!["❤️".to_string()];

    let mut plain_msg = sample_msg("srv-901", "", "plain pinned", 1700000000901);
    plain_msg.is_pinned = true;

    let thread = Thread {
        id: "10008".to_string(),
        name: "Hoa".to_string(),
        messages: vec![msg_with_cli.clone(), plain_msg.clone()],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread.clone()]).unwrap(), 2);

    // Transport delta carrying cli_msg_id with default false flags must preserve local star/pin/reactions.
    let transport_replay = Thread {
        id: "10008".to_string(),
        name: "Hoa".to_string(),
        messages: vec![sample_msg(
            "srv-900",
            "1700000000900",
            "starred msg",
            1700000000900,
        )],
        ..Default::default()
    };
    persist_received_messages(&mut store, &[transport_replay]).unwrap();
    let rows = store.messages_for("10008", 10).unwrap();
    let r900 = rows.iter().find(|r| r.msg_id == "srv-900").unwrap();
    assert!(r900.raw_json.contains("\"is_starred\":true"));
    assert!(r900.raw_json.contains("\"is_pinned\":true"));
    assert!(r900.raw_json.contains("\"is_edited\":true"));
    assert!(r900.raw_json.contains("\"reactions\""));

    // Explicit GUI user delta clearing flags (including metadata-free plain message) clears them in SQLite.
    let mut cleared_900 = msg_with_cli;
    cleared_900.is_starred = false;
    cleared_900.is_pinned = false;
    cleared_900.reactions.clear();
    let mut cleared_901 = plain_msg;
    cleared_901.is_pinned = false;
    let user_delta = thread.delta_clone(vec![cleared_900, cleared_901]);
    persist_user_message_deltas(&mut store, &[user_delta]).unwrap();

    let rows_after = store.messages_for("10008", 10).unwrap();
    let r900_after = rows_after.iter().find(|r| r.msg_id == "srv-900").unwrap();
    assert!(!r900_after.raw_json.contains("is_starred"));
    assert!(!r900_after.raw_json.contains("is_pinned"));
    assert!(!r900_after.raw_json.contains("reactions"));

    let r901_after = rows_after.iter().find(|r| r.msg_id == "srv-901").unwrap();
    assert!(!r901_after.raw_json.contains("is_pinned"));
}

#[test]
fn tombstone_lookup_uses_composite_primary_key_index() {
    let store = MessageStore::open(":memory:").expect("open in-memory store");
    let mut stmt = store
        .conn
        .prepare(
            "EXPLAIN QUERY PLAN
             SELECT EXISTS(
                 SELECT 1 FROM deleted_messages
                 WHERE thread_id = ?1
                   AND msg_id IN (?2, ?3, ?4, ?5)
             )",
        )
        .unwrap();
    let plans: Vec<String> = stmt
        .query_map(
            rusqlite::params!["10001", "srv-1", "backup:10001:srv-1", Option::<&str>::None, Option::<&str>::None],
            |r| r.get::<_, String>(3),
        )
        .unwrap()
        .flatten()
        .collect();
    let joined = plans.join(" | ");
    assert!(
        joined.contains("thread_id=? AND msg_id=?"),
        "expected composite PK lookup, got: {joined}"
    );
}

#[test]
fn concurrent_wal_persist_threads_honors_busy_timeout_without_busy_snapshot() {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("concurrent_immediate.db");
    let db_str = db_path.to_str().expect("utf8 path").to_string();

    // Initialize schema once before spawning concurrent writers.
    let _ = MessageStore::open(&db_str).expect("init wal db");

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(4));
    let mut handles = Vec::new();
    for worker_idx in 0..4_i64 {
        let db = db_str.clone();
        let b = std::sync::Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            let mut store = MessageStore::open(&db).expect("open writer");
            b.wait();
            for i in 0..30_i64 {
                let id = format!("w{worker_idx}_m{i}");
                let ts = 1_700_000_000_000 + worker_idx * 1000 + i;
                let thread = Thread {
                    id: "10099".to_string(),
                    name: "BusyTest".to_string(),
                    messages: vec![sample_msg(&id, "", "hi", ts)],
                    ..Default::default()
                };
                persist_threads(&mut store, &[thread])
                    .expect("BEGIN IMMEDIATE must wait on busy_timeout instead of BUSY_SNAPSHOT");
            }
        }));
    }
    for h in handles {
        h.join().expect("writer thread panicked");
    }
    let store = MessageStore::open(&db_str).expect("verify open");
    assert_eq!(store.count_messages("10099").unwrap(), 120);
}

#[test]
fn settings_save_preserves_previous_account_preferences_while_active_uin_drains() {
    let initial = serde_json::json!({
        "pinned_threads": ["1000000000000000001"],
        "muted_threads": { "1000000000000000002": -1 },
        "hidden_threads": ["1000000000000000003"],
        "thread_labels": { "1000000000000000001": "VIP" },
        "chat_folders": [{
            "name": "Work",
            "labels": ["VIP"],
            "only_direct": true,
            "only_groups": false,
            "only_unread": false
        }],
        "active_chat_folder": "Work"
    })
    .to_string();

    zalo_rust::account_manager::set_active_uin("111000111");
    let saved = zalo_rust::gui::switch_account_settings_json(
        &initial,
        Some("111000111"),
        "",
        1_795_977_678,
    )
    .expect("serialize settings for login screen");
    zalo_rust::account_manager::set_active_uin("");

    let parsed: serde_json::Value = serde_json::from_str(&saved).expect("parse saved settings");
    assert_eq!(parsed["pinned_threads"], serde_json::json!([]));
    assert_eq!(parsed["muted_threads"], serde_json::json!({}));
    assert_eq!(parsed["hidden_threads"], serde_json::json!([]));
    assert_eq!(parsed["thread_labels"], serde_json::json!({}));
    assert_eq!(parsed["chat_folders"], serde_json::json!([]));
    assert_eq!(parsed["active_chat_folder"], serde_json::json!(""));

    assert_eq!(
        parsed["pinned_threads_by_uin"]["111000111"],
        serde_json::json!(["1000000000000000001"])
    );
    assert_eq!(
        parsed["muted_threads_by_uin"]["111000111"],
        serde_json::json!({ "1000000000000000002": -1 })
    );
    assert_eq!(
        parsed["hidden_threads_by_uin"]["111000111"],
        serde_json::json!(["1000000000000000003"])
    );
    assert_eq!(
        parsed["thread_labels_by_uin"]["111000111"],
        serde_json::json!({ "1000000000000000001": "VIP" })
    );
    assert_eq!(
        parsed["active_chat_folder_by_uin"]["111000111"],
        serde_json::json!("Work")
    );
}
