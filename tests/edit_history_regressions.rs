//! Regression tests for message edit history persistence, chained edit migration,
//! and timestamp formatting (#397).

use std::collections::HashMap;

use chrono::{FixedOffset, TimeZone};
use zalo_rust::gui::{edit_history_entry_label_in, record_edit_history_cache_entry};
use zalo_rust::store::{MessageEditRecord, MessageStore};

const THREAD: &str = "thread-397";

#[test]
fn single_edit_saves_history_under_replacement_msg_id() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let ts_ms = 1_799_983_800_000_i64;

    store
        .record_message_edit("123", "456", THREAD, "Old time", ts_ms)
        .expect("record single edit");

    assert!(
        store.list_message_edits("123").is_empty(),
        "old msg_id should not retain orphaned history after replacement"
    );
    let edits = store.list_message_edits("456");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].msg_id, "456");
    assert_eq!(edits[0].thread_id, THREAD);
    assert_eq!(edits[0].old_text, "Old time");
    assert_eq!(edits[0].edited_at, ts_ms);
}

#[test]
fn chained_multi_edits_migrate_prior_history_to_newest_msg_id() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let t1 = 1_799_983_800_000_i64;
    let t2 = 1_799_983_860_000_i64;
    let t3 = 1_799_983_920_000_i64;

    store
        .record_message_edit("123", "456", THREAD, "v1", t1)
        .expect("edit 1");
    store
        .record_message_edit("456", "789", THREAD, "v2", t2)
        .expect("edit 2");
    store
        .record_message_edit("789", "999", THREAD, "v3", t3)
        .expect("edit 3");

    assert!(store.list_message_edits("123").is_empty());
    assert!(store.list_message_edits("456").is_empty());
    assert!(store.list_message_edits("789").is_empty());

    let edits = store.list_message_edits("999");
    let texts: Vec<&str> = edits.iter().map(|r| r.old_text.as_str()).collect();
    assert_eq!(texts, vec!["v1", "v2", "v3"]);
    assert!(edits.iter().all(|r| r.msg_id == "999"));
}

#[test]
fn chained_edits_with_same_timestamp_preserve_all_versions() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let same_ts = 1_799_983_800_000_i64;

    store
        .record_message_edit("123", "456", THREAD, "v1", same_ts)
        .expect("edit 1");
    store
        .record_message_edit("456", "789", THREAD, "v2", same_ts)
        .expect("edit 2");

    let edits = store.list_message_edits("789");
    let texts: Vec<&str> = edits.iter().map(|r| r.old_text.as_str()).collect();
    assert_eq!(texts, vec!["v1", "v2"]);
    assert!(edits[1].edited_at > edits[0].edited_at);
}

#[test]
fn cache_migration_tracks_chained_edits_under_latest_msg_id() {
    let mut cache: HashMap<String, Vec<MessageEditRecord>> = HashMap::new();
    let t1 = 1_799_983_800_000_i64;
    let t2 = 1_799_983_860_000_i64;

    record_edit_history_cache_entry(&mut cache, "123", "456", THREAD, "Old time", t1);
    record_edit_history_cache_entry(&mut cache, "456", "789", THREAD, "Mid time", t2);

    assert!(!cache.contains_key("123"));
    assert!(!cache.contains_key("456"));
    let entries = cache.get("789").expect("latest msg_id present in cache");
    let texts: Vec<&str> = entries.iter().map(|r| r.old_text.as_str()).collect();
    assert_eq!(texts, vec!["Old time", "Mid time"]);
    assert!(entries.iter().all(|r| r.msg_id == "789"));
}

#[test]
fn edit_history_timestamp_formats_ms_and_legacy_seconds_without_1000x_inflation() {
    let utc_plus_7 = FixedOffset::east_opt(7 * 3600).expect("valid UTC+7 offset");
    let dt = utc_plus_7
        .with_ymd_and_hms(2027, 1, 15, 10, 30, 0)
        .single()
        .expect("valid 2027-01-15 10:30+07:00 datetime");
    let ts_ms = dt.timestamp_millis();
    let ts_sec = dt.timestamp();

    assert_eq!(
        edit_history_entry_label_in(0, ts_ms, &utc_plus_7),
        "Bản 1 · 10:30"
    );
    assert_eq!(
        edit_history_entry_label_in(1, ts_sec, &utc_plus_7),
        "Bản 2 · 10:30"
    );
}
