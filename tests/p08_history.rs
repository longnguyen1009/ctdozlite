//! Optional cross-repo harness driven by Bridge's synthetic P0.8 test.
use serde_json::Value;
use zalo_rust::citilap_bridge::{merge_desk_messages, DeskThreadDetailResponse};
use zalo_rust::store::{MessageStore, StoredMessage};

#[test]
#[ignore = "run through bridge/tests/test_p08_history.py with P08_RUST=1"]
fn bridge_history_roundtrip() {
    let path = std::env::var("P08_FIXTURE").expect("synthetic input");
    let input: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let rows: Vec<StoredMessage> = serde_json::from_value(input["native"].clone()).unwrap();
    let mut store = MessageStore::open(":memory:").unwrap();
    for row in rows.iter().rev().chain(rows.iter()) {
        store.upsert_message(row).unwrap();
    }
    let loaded = store.messages_for_all("333001").unwrap();
    assert_eq!(loaded, rows);
    if input["pages"].is_null() {
        println!("P08_NATIVE={}", serde_json::to_string(&loaded).unwrap());
        return;
    }
    let pages: Vec<DeskThreadDetailResponse> =
        serde_json::from_value(input["pages"].clone()).unwrap();
    assert!(pages.len() > 1);
    let mut merged = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        assert!(page.ok);
        assert_eq!(page.has_more, i + 1 < pages.len());
        let thread = &page.conversation;
        let wire = &input["pages"][i]["conversation"];
        assert_eq!(thread.id, pages[0].conversation.id);
        assert_eq!(thread.account_id, wire["account_id"]);
        assert_eq!(thread.peer_kind, "GROUP");
        assert_eq!(thread.member_count, Some(25));
        assert_eq!(thread.customer_name, "Nhóm mới P08");
        assert_eq!(thread.crm_alias, "Khách CRM P08");
        assert_eq!(thread.is_unread, wire["is_unread"]);
        assert_eq!(thread.unread_count, wire["unread_count"]);
        assert_eq!(
            thread.unread_version.as_deref(),
            wire["unread_version"].as_str()
        );
        for _ in 0..2 {
            merge_desk_messages(
                &mut merged,
                page.messages.clone(),
                i > 0,
                &page.delivery_updates,
            );
        }
    }
    assert_eq!(merged.len(), loaded.len());
    for (msg, native) in merged.iter().zip(&loaded) {
        assert_eq!(msg.external_msg_id, native.msg_id);
        assert_eq!(msg.created_at_ms, native.ts);
        assert_eq!(msg.sender_id, native.sender_id);
        let raw: Value = serde_json::from_str(&native.raw_json).unwrap();
        if let Some(url) = raw["photo_original_url"].as_str() {
            assert!(msg.media_urls.iter().any(|s| s == url));
        } else if raw["vanished"] == true {
            assert!(msg.is_recalled);
            assert!(!msg.content_text.contains(&native.text));
        } else {
            assert_eq!(msg.content_text, native.text);
        }
        if let Some(parent) = raw["reply_to_id"].as_str() {
            assert_eq!(msg.reply_to.as_ref().unwrap()["external_msg_id"], parent);
        }
    }
}
