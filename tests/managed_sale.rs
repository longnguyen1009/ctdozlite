use serde_json::json;
use std::sync::Arc;
use tokio::sync::Mutex;
use zalo_rust::api_mcp::handle_rest_request_with_managed;
use zalo_rust::background_accounts::{ManagedState, ManagedStatusContext};
use zalo_rust::chat::ChatMessage;
use zalo_rust::session::Session;
use zalo_rust::store::{MessageStore, StoredMessage};

#[test]
fn wire_sender_survives_display_name_and_repairs_missing_uid() {
    let mut msg = ChatMessage { id: "91001".into(), sender: "Tên nhóm".into(), ts: 1234567890000, ..Default::default() };
    let mut store = MessageStore::open(":memory:").unwrap();
    let mut row = StoredMessage::from(&msg);
    row.thread_id = "1234".into();
    assert!(row.sender_id.is_empty());
    store.upsert_message(&row).unwrap();
    for uid in ["551", "552"] {
        msg.wire_ref.sender = Some(json!(uid));
        let mut next = StoredMessage::from(&msg);
        assert_eq!(next.sender_id, uid);
        next.thread_id = row.thread_id.clone();
        store.upsert_message(&next).unwrap();
    }
    assert_eq!(store.messages_for("1234", 2).unwrap()[0].sender_id, "551");
}

#[tokio::test]
async fn reaction_requires_managed_session_and_valid_target() {
    let session = Arc::new(Mutex::new(Session::new(false,false,false).unwrap()));
    let ctx = ManagedStatusContext::new("123".into(), ManagedState::Connected);
    let mut body = json!({"uin":"123","thread":"456","is_group":true,
        "reaction":{"message_id":"77","client_id":"88","icon":"👍"}});
    for (context, status) in [(None,403), (Some(&ctx),403), (Some(&ctx),400)] {
        if status == 400 { body["reaction"]["client_id"] = json!("77"); }
        let (code, _) = handle_rest_request_with_managed(&session, "POST", "/api/v1/managed/reaction",
            &body.to_string(), ":memory:", context).await;
        assert_eq!(code,status);
    }
}
