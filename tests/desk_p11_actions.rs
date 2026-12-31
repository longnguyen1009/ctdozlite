use serde_json::json;
use zalo_rust::citilap_bridge::{message_copy_allowed, ChatAction, ChatReply};

#[test]
fn copy_accepts_plain_links_but_refuses_sensitive_urls() {
    assert!(message_copy_allowed("Xem https://citilap.vn/laptop"));
    for value in [
        "https://a.example/file?token=secret",
        "https://u:p@example.com",
        "/api/media/files/a",
        "//cdn.example/a?sig=x",
    ] {
        assert!(!message_copy_allowed(value));
    }
}

#[test]
fn copy_revalidates_source_and_rejects_a_signed_link_on_refresh() {
    let action = ChatAction::Copy {
        cid: "c".into(),
        mid: "m".into(),
    };
    assert_eq!(
        action.request().unwrap().0,
        "/api/desk/v1/threads/c/messages/m/copy"
    );
    let mut data = json!({"conversation_id":"c","message_id":"m","text":"fresh"});
    assert!(matches!(action.parse(data.clone()), Ok(ChatReply::Copy(s)) if s == "fresh"));
    data["message_id"] = json!("other");
    assert!(action.parse(data.clone()).is_err());
    data["message_id"] = json!("m");
    data["text"] = json!("https://cdn.example/p?token=secret");
    assert!(action.parse(data).is_err());
}

#[test]
fn reaction_is_separate_and_requires_matching_receipt() {
    let action = ChatAction::Reaction {
        cid: "c".into(),
        mid: "m".into(),
        icon: "clear".into(),
        previous: "prev".into(),
        handoff: 2,
        context: 3,
    };
    let (path, body) = action.request().unwrap();
    assert_eq!(path, "/api/desk/v1/threads/c/messages/m/reaction");
    assert_eq!(body["previous_task_id"], "prev");
    assert_eq!(body["expected_handoff_version"], 2);
    assert_eq!(body["expected_context_version"], 3);
    assert_eq!(body["request_id"].as_str().unwrap().len(), 32);
    assert!(body.get("text").is_none());
    assert!(action
        .parse(json!({"icon":"👍","task_id":"t","status":"SUCCEEDED"}))
        .is_err());
    assert!(
        matches!(action.parse(json!({"icon":"clear","task_id":"t","status":"PENDING"})),
        Ok(ChatReply::Notice(s)) if s.contains("đang chờ"))
    );
}

#[test]
fn forward_ticket_bound_to_target_and_not_logged() {
    let make = |mid: &str, ticket: &str| ChatAction::Forward {
        cid: "source".into(),
        mid: mid.into(),
        target: "dest".into(),
        ticket: ticket.into(),
    };
    assert!(make("../bad", "").request().is_err());
    let preview = make("original", "");
    let (path, body) = preview.request().unwrap();
    assert_eq!(
        path,
        "/api/desk/v1/threads/source/messages/original/forward"
    );
    assert_eq!(body, json!({"target_id":"dest","confirmation":""}));
    let mut result = json!({"preview":{"recipient":"Lan","account":"Nick A","text":"Hi",
        "group":false,"target_id":"wrong","client_request_id":"req"},"confirmation":"secret"});
    assert!(preview.parse(result.clone()).is_err());
    result["preview"]["target_id"] = json!("dest");
    let Ok(ChatReply::Preview(p, t)) = preview.parse(result) else {
        panic!("missing preview")
    };
    assert_eq!(p.recipient, "Lan");
    let confirm = make("original", &t);
    assert_eq!(confirm.request().unwrap().1["confirmation"], "secret");
    assert!(!format!("{confirm:?}").contains("secret"));
    assert!(confirm.parse(json!({"ok":true,"conversation_id":"wrong","created_task_id":"t","delivery_status":"sent"})).is_err());
}
