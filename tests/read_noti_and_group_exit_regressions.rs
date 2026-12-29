//! Regression tests for #433 (monotonic read-point & deterministic notification dedup)
//! and #422 (group disbanded / kicked / blocked / left classification, persistence, and UI lock).

use serde_json::json;
use std::collections::HashMap;
use zalo_rust::chat::{
    apply_group_exit_reason_for_event, classify_self_group_exit_reason,
    extract_group_control_events, format_group_control_event_notice, group_control_event_msg_id,
    is_group_system_notice_text, merge_thread_into, GroupControlEvent, GroupEventMember,
    GroupExitReason, SidebarPresentation, Thread,
};
use zalo_rust::mem_compact::{should_notify_message_id, BoundedIdSet};
use zalo_rust::store::{MessageStore, StoredThread};

fn temp_db_path(tag: &str) -> std::path::PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "zalo_read_noti_group_exit_{tag}_{}_{ts}.db",
        std::process::id()
    ))
}

#[test]
fn store_upsert_thread_enforces_monotonic_numeric_last_read_msg_id() {
    let db = temp_db_path("upsert_mono");
    let db_str = db.to_string_lossy().to_string();
    let mut store = MessageStore::open(&db_str).expect("open store");

    let make = |read_id: &str| StoredThread {
        thread_id: "u_433".into(),
        name: "Alice".into(),
        is_group: false,
        last_ts: 1_700_000_000_000,
        vanish_duration_sec: 0,
        vanish_started_at_sec: 0,
        last_read_msg_id: read_id.into(),
    };

    store.upsert_thread(&make("999")).expect("insert 999");
    assert_eq!(
        store
            .all_threads()
            .expect("list")
            .into_iter()
            .find(|t| t.thread_id == "u_433")
            .expect("row")
            .last_read_msg_id,
        "999"
    );

    store.upsert_thread(&make("1000")).expect("advance to 1000");
    assert_eq!(
        store
            .all_threads()
            .expect("list")
            .into_iter()
            .find(|t| t.thread_id == "u_433")
            .expect("row")
            .last_read_msg_id,
        "1000"
    );

    for stale in ["999", "0999", "00001000", "50", "", "sys_grp_99999"] {
        store
            .upsert_thread(&make(stale))
            .expect("stale upsert must not fail");
        assert_eq!(
            store
                .all_threads()
                .expect("list")
                .into_iter()
                .find(|t| t.thread_id == "u_433")
                .expect("row")
                .last_read_msg_id,
            "1000",
            "upsert_thread must not regress last_read_msg_id with {stale:?}"
        );
    }

    let _ = std::fs::remove_file(&db);
}

#[test]
fn store_set_thread_read_monotonic_and_canonical_group_id() {
    let db = temp_db_path("set_read_canon");
    let db_str = db.to_string_lossy().to_string();
    let mut store = MessageStore::open(&db_str).expect("open store");

    store
        .set_thread_read("g888123456", "500")
        .expect("set_thread_read with g-prefix");

    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].thread_id, "888123456");
    assert!(rows[0].is_group);
    assert_eq!(rows[0].last_read_msg_id, "500");

    store
        .set_thread_read("group_888123456", "499")
        .expect("older group_ prefix must not regress");
    store
        .set_thread_read("888123456", "0499")
        .expect("leading-zero older must not regress");
    store
        .set_thread_read("888123456", "not_numeric")
        .expect("non-numeric must be ignored");
    store
        .set_thread_read("888123456", "")
        .expect("empty must be ignored");

    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "500");

    store
        .set_thread_read("group/888123456", "1000")
        .expect("numeric advance across digit boundary");
    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "1000");

    store
        .upsert_thread(&StoredThread {
            thread_id: "g888123456".into(),
            name: "Group 433".into(),
            is_group: true,
            last_ts: 1_700_000_000_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: "900".into(),
        })
        .expect("upsert with older read id");
    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "1000");

    let _ = std::fs::remove_file(&db);
}

#[test]
fn bounded_id_set_deterministic_fifo_eviction_and_trim() {
    let mut set = BoundedIdSet::new(4);
    for i in 1..=6 {
        assert!(set.insert(format!("m{i}")));
    }
    assert_eq!(set.len(), 4);
    assert!(!set.contains("m1"));
    assert!(!set.contains("m2"));
    assert!(set.contains("m3"));
    assert!(set.contains("m4"));
    assert!(set.contains("m5"));
    assert!(set.contains("m6"));

    assert!(!set.insert("m6".into()));
    assert_eq!(set.len(), 4);
    assert!(set.contains("m3"));

    let evicted = set.trim_to(2);
    assert_eq!(evicted, 2);
    assert_eq!(set.len(), 2);
    assert!(!set.contains("m3"));
    assert!(!set.contains("m4"));
    assert!(set.contains("m5"));
    assert!(set.contains("m6"));
}

#[test]
fn should_notify_message_id_suppresses_at_or_behind_last_read_and_dedups() {
    let mut notified = BoundedIdSet::new(16);

    assert!(!should_notify_message_id("", Some("1000"), &mut notified));
    assert!(!should_notify_message_id("999", Some("1000"), &mut notified));
    assert!(!should_notify_message_id(
        "1000",
        Some("1000"),
        &mut notified
    ));
    assert!(!should_notify_message_id(
        "001000",
        Some("1000"),
        &mut notified
    ));
    assert!(notified.is_empty());

    assert!(should_notify_message_id(
        "1001",
        Some("1000"),
        &mut notified
    ));
    assert!(!should_notify_message_id(
        "1001",
        Some("1000"),
        &mut notified
    ));

    assert!(should_notify_message_id("50", None, &mut notified));
    assert!(!should_notify_message_id("50", None, &mut notified));
}

#[test]
fn extract_and_classify_group_exit_reasons_from_extra_data() {
    let my_uid = "90009";
    let mut names = HashMap::new();
    names.insert("10001".into(), "An".into());
    names.insert("30003".into(), "Chi".into());

    let payload = json!([
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777001",
                "sourceId": "10001",
                "time": 1_798_200_001_000i64,
                "extraData": { "featureId": 42, "prjName": "zalo_pc" },
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777002",
                "sourceId": "10001",
                "time": 1_798_200_002_000i64,
                "extraData": "{\"prjName\":\"zalo_pc\"}",
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777003",
                "sourceId": "10001",
                "time": 1_798_200_003_000i64,
                "extraData": "{}",
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777004",
                "sourceId": "90009",
                "time": 1_798_200_004_000i64,
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777005",
                "sourceId": "30003",
                "time": 1_798_200_005_000i64,
                "updateMembers": [{ "id": "30003", "dName": "Chi" }]
            }
        },
        {
            "act_type": "group",
            "act": "block_member",
            "data": {
                "groupId": "777006",
                "sourceId": "10001",
                "time": 1_798_200_006_000i64,
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        }
    ]);

    let events = extract_group_control_events(&payload);
    assert_eq!(events.len(), 6);

    assert_eq!(
        classify_self_group_exit_reason(&events[0], my_uid),
        Some(GroupExitReason::Left)
    );
    assert_eq!(
        format_group_control_event_notice(&events[0], my_uid, &names).as_deref(),
        Some("Bạn đã rời khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[1], my_uid),
        Some(GroupExitReason::Disbanded)
    );
    assert_eq!(
        format_group_control_event_notice(&events[1], my_uid, &names).as_deref(),
        Some("Nhóm đã được giải tán.")
    );
    assert!(is_group_system_notice_text("Nhóm đã được giải tán."));

    assert_eq!(
        classify_self_group_exit_reason(&events[2], my_uid),
        Some(GroupExitReason::Removed)
    );
    assert_eq!(
        format_group_control_event_notice(&events[2], my_uid, &names).as_deref(),
        Some("An đã xóa bạn khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[3], my_uid),
        Some(GroupExitReason::Left)
    );
    assert_eq!(
        format_group_control_event_notice(&events[3], my_uid, &names).as_deref(),
        Some("Bạn đã rời khỏi nhóm.")
    );

    assert_eq!(classify_self_group_exit_reason(&events[4], my_uid), None);
    assert_eq!(
        format_group_control_event_notice(&events[4], my_uid, &names).as_deref(),
        Some("Chi đã rời khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[5], my_uid),
        Some(GroupExitReason::Blocked)
    );
    assert_eq!(
        format_group_control_event_notice(&events[5], my_uid, &names).as_deref(),
        Some("An đã chặn bạn khỏi nhóm.")
    );
}

#[test]
fn disband_event_dedup_across_source_id_change_and_no_overwrite_with_left() {
    let my_uid = "90009";
    let ev_owner = GroupControlEvent {
        group_id: "777002".into(),
        act: "leave".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: my_uid.into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_200_002_000,
        extra_has_prj_name: true,
        ..Default::default()
    };
    let ev_replayed_self_source = GroupControlEvent {
        source_id: my_uid.into(),
        ..ev_owner.clone()
    };
    let ev_replayed_empty_source = GroupControlEvent {
        source_id: String::new(),
        ..ev_owner.clone()
    };

    let id1 = group_control_event_msg_id(&ev_owner);
    let id2 = group_control_event_msg_id(&ev_replayed_self_source);
    let id3 = group_control_event_msg_id(&ev_replayed_empty_source);
    assert_eq!(id1, id2);
    assert_eq!(id1, id3);

    let mut pres = SidebarPresentation::default();
    assert!(apply_group_exit_reason_for_event(&mut pres, &ev_owner, my_uid));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));

    let ev_plain_leave = GroupControlEvent {
        group_id: "777002".into(),
        act: "leave".into(),
        source_id: my_uid.into(),
        update_members: vec![GroupEventMember {
            id: my_uid.into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_200_002_500,
        ..Default::default()
    };
    assert!(!apply_group_exit_reason_for_event(
        &mut pres,
        &ev_plain_leave,
        my_uid
    ));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));
}

#[test]
fn sidebar_presentation_group_exit_reason_serde_compat_and_clear_on_join_or_get_groups() {
    let legacy_json = json!({
        "posting_restricted": false,
        "members": [],
        "last_message_ts": 100,
        "last_message_id": "500"
    });
    let legacy: SidebarPresentation =
        serde_json::from_value(legacy_json).expect("legacy json must deserialize");
    assert_eq!(legacy.group_exit_reason, None);

    let mut pres = SidebarPresentation {
        group_exit_reason: Some(GroupExitReason::Disbanded),
        ..Default::default()
    };
    let roundtrip: SidebarPresentation =
        serde_json::from_str(&serde_json::to_string(&pres).expect("serialize"))
            .expect("deserialize");
    assert_eq!(roundtrip.group_exit_reason, Some(GroupExitReason::Disbanded));

    let other_join = GroupControlEvent {
        group_id: "777002".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "30003".into(),
            d_name: "Chi".into(),
            avatar: String::new(),
        }],
        ..Default::default()
    };
    assert!(!apply_group_exit_reason_for_event(
        &mut pres,
        &other_join,
        "90009"
    ));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));

    let self_join = GroupControlEvent {
        group_id: "777002".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "90009".into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ..Default::default()
    };
    assert!(apply_group_exit_reason_for_event(
        &mut pres,
        &self_join,
        "90009"
    ));
    assert_eq!(pres.group_exit_reason, None);

    let mut target = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_exit_reason: Some(GroupExitReason::Disbanded),
            ..Default::default()
        },
        ..Default::default()
    };
    let history_delta = Thread {
        id: "777002".into(),
        is_group: true,
        ..Default::default()
    };
    merge_thread_into(&mut target, history_delta, false);
    assert_eq!(
        target.presentation.group_exit_reason,
        Some(GroupExitReason::Disbanded)
    );

    let left_delta = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_exit_reason: Some(GroupExitReason::Left),
            ..Default::default()
        },
        ..Default::default()
    };
    merge_thread_into(&mut target, left_delta, false);
    assert_eq!(
        target.presentation.group_exit_reason,
        Some(GroupExitReason::Disbanded)
    );

    let active_from_get_groups = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_membership_active: true,
            ..Default::default()
        },
        ..Default::default()
    };
    merge_thread_into(&mut target, active_from_get_groups, true);
    assert_eq!(target.presentation.group_exit_reason, None);
}

#[test]
fn gui_worker_and_workspace_source_wiring_for_433_and_422() {
    let worker_src = include_str!("../src/gui/worker.rs");
    assert!(worker_src.contains("seenv2 retry"));
    assert!(worker_src.contains("GuiEvent::SendSeenFailed"));
    assert!(worker_src.contains("WorkerCmd::FlushStorage"));
    assert!(worker_src.contains("ex.presentation.group_exit_reason = None;"));

    let gui_src = include_str!("../src/gui.rs");
    assert!(gui_src.contains("worker::flush_storage_blocking();"));
    assert!(gui_src.contains("self.notified_msg_ids.trim_to(2048);"));
    assert!(!gui_src.contains("cap_hash_set(&mut self.notified_msg_ids"));
    assert!(gui_src.contains("GuiEvent::SendSeenFailed"));

    let workspace_src = include_str!("../src/gui/workspace.rs");
    assert!(workspace_src.contains("let group_exited = is_group"));
    assert!(workspace_src.contains("&& !group_exited"));
    assert!(workspace_src.contains("let composer_locked = posting_restricted || group_exit_reason.is_some();"));
    assert!(workspace_src.contains("GroupExitReason::Disbanded"));
    assert!(workspace_src.contains("GroupExitReason::Removed"));
    assert!(workspace_src.contains("GroupExitReason::Blocked"));
    assert!(workspace_src.contains("GroupExitReason::Left"));
}
