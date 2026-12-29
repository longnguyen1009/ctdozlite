use serde_json::json;
use zalo_rust::chat::{
    is_hidden_deleted_or_empty_message, merge_group_history, merge_previews, merge_thread_into,
    ChatMessage, Thread,
};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{persist_threads, MessageStore, StoredMessage};
use zalo_rust::sync_proto::format_sync_v2_call_text;

#[test]
fn issue_353_deleted_and_blank_stubs_are_hidden_and_skipped_on_merge() {
    assert_eq!(MessageKind::from_wire_name("chat.delete"), MessageKind::Delete);
    assert_eq!(MessageKind::from_wire_name("chat.deleted"), MessageKind::Delete);
    assert_eq!(MessageKind::from_wire_name("-27"), MessageKind::Delete);

    let deleted_msg = ChatMessage {
        kind: MessageKind::Delete,
        id: "9001".into(),
        text: "stale text".into(),
        ts: 1_700_000_000_000,
        ..Default::default()
    };
    assert!(is_hidden_deleted_or_empty_message(&deleted_msg));

    let blank_stub = ChatMessage {
        id: "9002".into(),
        text: "   ".into(),
        ts: 1_700_000_001_000,
        ..Default::default()
    };
    assert!(is_hidden_deleted_or_empty_message(&blank_stub));

    let normal_msg = ChatMessage {
        id: "9003".into(),
        text: "Xin chào".into(),
        ts: 1_700_000_002_000,
        ..Default::default()
    };
    assert!(!is_hidden_deleted_or_empty_message(&normal_msg));

    let sticker_msg = ChatMessage {
        id: "9004".into(),
        sticker_id: Some(12345),
        ts: 1_700_000_003_000,
        ..Default::default()
    };
    assert!(!is_hidden_deleted_or_empty_message(&sticker_msg));

    let mut target = Thread {
        id: "user_1".into(),
        name: "Test".into(),
        messages: vec![normal_msg],
        ..Default::default()
    };
    let incoming = Thread {
        id: "user_1".into(),
        name: "Test".into(),
        messages: vec![deleted_msg, blank_stub, sticker_msg],
        ..Default::default()
    };
    merge_thread_into(&mut target, incoming, false);
    assert_eq!(target.messages.len(), 2);
    assert_eq!(target.messages[0].id, "9003");
    assert_eq!(target.messages[1].id, "9004");
}

#[test]
fn issue_355_calltime_not_missed_and_server_call_replaces_local_synthetic_card() {
    let (txt_no_dur, is_vid, dur) = format_sync_v2_call_text(
        "",
        Some("recommened.calltime"),
        None,
        Some("Cuộc gọi"),
        false,
    );
    assert!(!is_vid);
    assert_eq!(dur, None);
    assert!(
        !txt_no_dur.contains("nhỡ") && !txt_no_dur.contains("(0s)"),
        "recommened.calltime must not be mislabeled as missed: {txt_no_dur}"
    );

    let (txt_calltime_key, _, dur2) = format_sync_v2_call_text(
        "",
        Some("recommened.calltime"),
        Some(r#"{"callTime": 42}"#),
        Some("Cuộc gọi"),
        false,
    );
    assert_eq!(dur2, Some(42));
    assert!(txt_calltime_key.contains("(42s)"), "got: {txt_calltime_key}");

    let (txt_missed, _, _) = format_sync_v2_call_text(
        "",
        Some("recommened.misscall"),
        None,
        Some("Cuộc gọi"),
        false,
    );
    assert!(txt_missed.contains("nhỡ"), "got: {txt_missed}");

    let local_card = ChatMessage {
        id: "call_1700000100".into(),
        text: "📞 Cuộc gọi đến (42s)".into(),
        is_outgoing: true,
        ts: 1_700_000_100,
        ..Default::default()
    };
    let server_card = ChatMessage {
        id: "777888999".into(),
        text: "📞 Cuộc gọi thoại đến (42s)".into(),
        is_outgoing: false,
        ts: 1_700_000_105_000,
        ..Default::default()
    };

    let mut target = Thread {
        id: "user_2".into(),
        name: "Caller".into(),
        messages: vec![local_card],
        ..Default::default()
    };
    let incoming = Thread {
        id: "user_2".into(),
        name: "Caller".into(),
        messages: vec![server_card],
        ..Default::default()
    };
    merge_thread_into(&mut target, incoming, false);
    assert_eq!(target.messages.len(), 1, "local synthetic call card must be replaced by server card");
    assert_eq!(target.messages[0].id, "777888999");
}

const PEER: &str = "1000000000000000001";
const OTHER_PEER: &str = "1000000000000000002";

/// Wire shape of a "delete for me" event: the content is an array of deleted message refs.
fn delete_event(peer: &str, msg_type: serde_json::Value, ts: i64) -> serde_json::Value {
    json!({
        "msgId": "7000000000002",
        "cliMsgId": "1700000001000",
        "msgType": msg_type,
        "uidFrom": "0",
        "idTo": peer,
        "ts": ts.to_string(),
        "content": [{ "globalMsgId": "7000000000001", "cliMsgId": "1700000000000", "idTo": peer }]
    })
}

fn thread_with_text(peer: &str) -> Thread {
    Thread {
        id: peer.into(),
        name: "User A".into(),
        preview: "Xin chào".into(),
        messages: vec![ChatMessage {
            id: "7000000000001".into(),
            text: "Xin chào".into(),
            ts: 1_700_000_000_000,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn delete_events_never_become_preview_messages_or_new_threads() {
    for msg_type in [json!("chat.delete"), json!("chat.deleted"), json!(-27)] {
        let mut threads = vec![thread_with_text(PEER)];
        let payload = json!({ "data": { "msgs": [
            delete_event(PEER, msg_type.clone(), 1_700_000_001_000),
            delete_event(OTHER_PEER, msg_type.clone(), 1_700_000_001_000),
        ] } });
        merge_previews(&mut threads, &payload);

        assert_eq!(threads.len(), 1, "{msg_type}: a delete event must not open a conversation");
        assert_eq!(threads[0].messages.len(), 1, "{msg_type}: a delete event is not a message");
        assert_eq!(threads[0].preview, "Xin chào");
    }
}

#[test]
fn delete_events_in_group_history_are_typed_and_not_persisted() {
    let mut group = thread_with_text(PEER);
    group.is_group = true;
    let payload = json!({ "data": { "groupMsgs": [
        delete_event(PEER, json!("chat.delete"), 1_700_000_001_000)
    ] } });
    merge_group_history(&mut group, &payload);
    let stub = group.messages.iter().find(|m| m.id == "7000000000002");
    assert_eq!(
        stub.map(|m| m.kind),
        Some(MessageKind::Delete),
        "the page cursor still needs the event, typed as Delete"
    );

    let mut store = MessageStore::open(":memory:").unwrap();
    persist_threads(&mut store, std::slice::from_ref(&group)).unwrap();
    let stored = store.messages_for(PEER, 20).unwrap();
    assert_eq!(
        stored.iter().map(|m| m.msg_id.as_str()).collect::<Vec<_>>(),
        ["7000000000001"]
    );
    let row = store.all_threads().unwrap().into_iter().find(|t| t.thread_id == PEER);
    assert_eq!(row.map(|t| t.last_ts), Some(1_700_000_000_000));
}

#[test]
fn sidebar_summary_skips_blank_stubs_saved_by_older_versions() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let row = |id: &str, thread_id: &str, text: &str, ts: i64| StoredMessage {
        msg_id: id.into(),
        thread_id: thread_id.into(),
        sender_id: "0".into(),
        sender_name: "Tôi".into(),
        text: text.into(),
        msg_type: "chat.text".into(),
        ts,
        is_outgoing: true,
        raw_json: json!({ "cli_msg_id": format!("cli{id}") }).to_string(),
    };
    store.upsert_message(&row("7000000000001", PEER, "Xin chào", 1_700_000_000_000)).unwrap();
    store.upsert_message(&row("7000000000002", PEER, "", 1_700_000_001_000)).unwrap();
    store.upsert_message(&row("7000000000003", OTHER_PEER, "", 1_700_000_001_000)).unwrap();

    assert_eq!(store.messages_for(PEER, 20).unwrap().len(), 2, "fixture must keep the blank row");

    let shell = |id: &str| Thread {
        id: id.into(),
        name: format!("User {id}"),
        ..Default::default()
    };
    // Startup snapshot of a group whose newest entry was the blank row.
    let mut from_snapshot = shell(PEER);
    from_snapshot.is_group = true;
    from_snapshot.preview = "Nhóm · 12 thành viên".into();
    from_snapshot.presentation.last_message_id = "7000000000002".into();
    from_snapshot.presentation.last_message_ts = 1_700_000_001_000;
    let mut snapshot_threads = vec![from_snapshot];
    store.hydrate_thread_summaries(&mut snapshot_threads).unwrap();
    assert_eq!(
        snapshot_threads[0].preview, "Xin chào",
        "a snapshot that points at a blank row must be refreshed from the newest real message"
    );
    assert_eq!(snapshot_threads[0].presentation.last_message_id, "7000000000001");

    let mut threads = vec![shell(PEER), shell(OTHER_PEER)];
    store.hydrate_thread_summaries(&mut threads).unwrap();

    assert_eq!(threads[0].preview, "Xin chào");
    assert_eq!(threads[0].presentation.last_message_id, "7000000000001");
    assert_eq!(threads[0].presentation.last_message_ts, 1_700_000_000_000);
    assert_eq!(threads[1].preview, "");
}
