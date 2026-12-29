use std::collections::HashMap;

use zalo_rust::call::decode_polled_control_events;
use zalo_rust::chat::{
    extract_group_control_events, format_group_control_event_notice, group_control_event_msg_id,
    is_group_system_notice_text, ChatMessage, GroupControlEvent, GroupEventMember, Thread,
};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{MessageStore, StoredMessage};
use serde_json::json;

#[test]
fn extracts_join_and_remove_group_control_events_with_string_and_object_data() {
    let payload = json!({
        "controls": [
            {
                "content": {
                    "act_type": "group",
                    "act": "join",
                    "data": "{\"subType\":0,\"groupId\":\"g999000123456\",\"sourceId\":\"10001\",\"groupName\":\"Nhóm Dự Án\",\"updateMembers\":[{\"id\":\"20002\",\"dName\":\"Bình\",\"avatar\":\"https://example.invalid/a.jpg\"}],\"time\":\"1798188000000\"}"
                }
            },
            {
                "content": {
                    "act_type": "group",
                    "act": "remove_member",
                    "data": {
                        "subType": 0,
                        "groupId": 999000123456_u64,
                        "sourceId": 10001_u64,
                        "updateMembers": [
                            { "id": "30003", "dName": "Chi" }
                        ],
                        "time": 1798188060000_i64
                    }
                }
            },
            {
                "content": {
                    "act_type": "group",
                    "act": "join_reject",
                    "data": {
                        "groupId": "999000123456",
                        "sourceId": "10001",
                        "updateMembers": [{ "id": "40004", "dName": "Dũng" }],
                        "time": 1798188070000_i64
                    }
                }
            }
        ]
    });

    let events = extract_group_control_events(&payload);
    assert_eq!(events.len(), 2, "join_reject must be ignored");

    assert_eq!(events[0].group_id, "999000123456");
    assert_eq!(events[0].act, "join");
    assert_eq!(events[0].source_id, "10001");
    assert_eq!(events[0].ts_ms, 1_798_188_000_000);
    assert_eq!(events[0].update_members.len(), 1);
    assert_eq!(events[0].update_members[0].id, "20002");
    assert_eq!(events[0].update_members[0].d_name, "Bình");

    assert_eq!(events[1].group_id, "999000123456");
    assert_eq!(events[1].act, "remove_member");
    assert_eq!(events[1].source_id, "10001");
    assert_eq!(events[1].update_members[0].id, "30003");
    assert_eq!(events[1].update_members[0].d_name, "Chi");
}

#[test]
fn formats_all_group_membership_and_metadata_notices_cleanly() {
    let mut names = HashMap::new();
    names.insert("10001".to_string(), "An".to_string());
    names.insert("20002".to_string(), "Bình".to_string());
    names.insert("30003".to_string(), "Chi".to_string());

    let added_other = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "20002".into(),
            d_name: "Bình".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_188_000_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&added_other, "90009", &names).as_deref(),
        Some("An đã thêm Bình vào nhóm.")
    );
    assert_eq!(
        format_group_control_event_notice(&added_other, "10001", &names).as_deref(),
        Some("Bạn đã thêm Bình vào nhóm.")
    );
    assert_eq!(
        format_group_control_event_notice(&added_other, "20002", &names).as_deref(),
        Some("An đã thêm bạn vào nhóm.")
    );

    let self_join = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "join".into(),
        source_id: "20002".into(),
        update_members: vec![GroupEventMember {
            id: "20002".into(),
            d_name: "Bình".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_188_010_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&self_join, "90009", &names).as_deref(),
        Some("Bình đã tham gia nhóm.")
    );

    let removed = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "remove_member".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "30003".into(),
            d_name: "Chi".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_188_020_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&removed, "90009", &names).as_deref(),
        Some("An đã xóa Chi khỏi nhóm.")
    );
    assert_eq!(
        format_group_control_event_notice(&removed, "30003", &names).as_deref(),
        Some("An đã xóa bạn khỏi nhóm.")
    );
    assert_eq!(
        format_group_control_event_notice(&removed, "90009", &HashMap::new()).as_deref(),
        Some("Chi đã bị xóa khỏi nhóm."),
        "unknown actor UID must fall back gracefully without printing raw digits"
    );

    let blocked = GroupControlEvent {
        act: "block_member".into(),
        ..removed.clone()
    };
    assert_eq!(
        format_group_control_event_notice(&blocked, "90009", &names).as_deref(),
        Some("An đã chặn Chi khỏi nhóm.")
    );

    let left = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "leave".into(),
        source_id: "30003".into(),
        update_members: vec![GroupEventMember {
            id: "30003".into(),
            d_name: "Chi".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_188_030_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&left, "90009", &names).as_deref(),
        Some("Chi đã rời khỏi nhóm.")
    );

    let promoted = GroupControlEvent {
        act: "add_admin".into(),
        ..removed.clone()
    };
    assert_eq!(
        format_group_control_event_notice(&promoted, "90009", &names).as_deref(),
        Some("An đã bổ nhiệm Chi làm phó nhóm.")
    );

    let demoted = GroupControlEvent {
        act: "remove_admin".into(),
        ..removed.clone()
    };
    assert_eq!(
        format_group_control_event_notice(&demoted, "90009", &names).as_deref(),
        Some("An đã gỡ quyền phó nhóm của Chi.")
    );

    let renamed = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "update".into(),
        source_id: "10001".into(),
        group_name: "Nhóm Mới".into(),
        ts_ms: 1_798_188_040_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&renamed, "90009", &names).as_deref(),
        Some("An đã đổi tên nhóm thành \"Nhóm Mới\".")
    );

    let setting_only = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "update_setting".into(),
        source_id: "10001".into(),
        ts_ms: 1_798_188_050_000,
        ..Default::default()
    };
    assert_eq!(
        format_group_control_event_notice(&setting_only, "90009", &names),
        None
    );
}

#[test]
fn deterministic_msg_id_deduplicates_regardless_of_member_order() {
    let ev_a = GroupControlEvent {
        group_id: "999000123456".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![
            GroupEventMember {
                id: "20002".into(),
                d_name: "Bình".into(),
                avatar: String::new(),
            },
            GroupEventMember {
                id: "30003".into(),
                d_name: "Chi".into(),
                avatar: String::new(),
            },
        ],
        ts_ms: 1_798_188_000_000,
        ..Default::default()
    };
    let mut ev_b = ev_a.clone();
    ev_b.update_members.reverse();

    let id_a = group_control_event_msg_id(&ev_a);
    let id_b = group_control_event_msg_id(&ev_b);
    assert!(id_a.starts_with("sys_grp_join_"));
    assert_eq!(id_a, id_b);
}

#[test]
fn decode_polled_control_events_filters_old_group_events_on_initial_cursor() {
    let now_sec: i64 = 1_798_188_000;
    let recent_ms = (now_sec - 3600) * 1000;
    let stale_ms = (now_sec - 48 * 3600) * 1000;
    let payload = json!({
        "controls": [
            {
                "content": {
                    "act_type": "group",
                    "act": "join",
                    "data": {
                        "groupId": "999000123456",
                        "sourceId": "10001",
                        "updateMembers": [{ "id": "20002", "dName": "Bình" }],
                        "time": recent_ms
                    }
                }
            },
            {
                "content": {
                    "act_type": "group",
                    "act": "remove_member",
                    "data": {
                        "groupId": "999000123456",
                        "sourceId": "10001",
                        "updateMembers": [{ "id": "30003", "dName": "Chi" }],
                        "time": stale_ms
                    }
                }
            }
        ]
    });

    let initial = decode_polled_control_events(&payload, true, now_sec);
    assert_eq!(initial.group.len(), 1);
    assert_eq!(initial.group[0].act, "join");

    let live = decode_polled_control_events(&payload, false, now_sec);
    assert_eq!(live.group.len(), 2);
}

#[test]
fn group_system_notice_text_matches_legacy_notices_without_false_positives() {
    assert!(is_group_system_notice_text("Bình rời khỏi nhóm."));
    assert!(is_group_system_notice_text("Bình đã rời khỏi nhóm."));
    assert!(is_group_system_notice_text(
        "Bình, Chi được An thêm vào nhóm."
    ));
    assert!(is_group_system_notice_text("An đã thêm Bình vào nhóm."));
    assert!(is_group_system_notice_text("An đã xóa Chi khỏi nhóm."));
    assert!(is_group_system_notice_text("Chi đã bị xóa khỏi nhóm."));
    assert!(is_group_system_notice_text("An đã chặn Chi khỏi nhóm."));
    assert!(is_group_system_notice_text(
        "An đã bổ nhiệm Bình làm phó nhóm."
    ));
    assert!(is_group_system_notice_text(
        "An đổi tên nhóm từ Nhóm Cũ thành Nhóm Mới"
    ));

    assert!(!is_group_system_notice_text(
        "@An ơi sáng mở mắt ra thấy được add vào nhóm gì thế"
    ));
    assert!(!is_group_system_notice_text(
        "cho em vào nhóm với anh ơi"
    ));
    assert!(!is_group_system_notice_text(
        "Hôm nay là ngày cuối nên mình xin phép rời nhóm.\nCảm ơn mọi người."
    ));
}

#[test]
fn group_system_notice_persists_and_reloads_as_system_kind_in_sqlite() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");

    let mut msg = ChatMessage {
        id: "sys_grp_remove_member_1798188020000_1234abcd".into(),
        kind: MessageKind::System,
        sender: String::new(),
        text: "An đã xóa Chi khỏi nhóm.".into(),
        time: "16:40".into(),
        is_outgoing: false,
        ts: 1_798_188_020_000,
        ..Default::default()
    };
    msg.wire_ref.original_type = Some(serde_json::Value::String("chat.system".into()));

    let mut stored = StoredMessage::from(&msg);
    stored.thread_id = "g999000123456".into();
    assert_eq!(stored.msg_type, "chat.system");
    store.upsert_message(&stored).expect("upsert system notice");

    let mut hydrated = vec![Thread {
        id: "g999000123456".into(),
        name: "Nhóm Dự Án".into(),
        is_group: true,
        ..Default::default()
    }];
    store
        .hydrate_threads(&mut hydrated, 20)
        .expect("hydrate thread");
    assert_eq!(hydrated[0].messages.len(), 1);
    let restored = &hydrated[0].messages[0];
    assert_eq!(restored.id, msg.id);
    assert_eq!(restored.kind, MessageKind::System);
    assert_eq!(restored.text, "An đã xóa Chi khỏi nhóm.");
}
