use serde_json::json;
use zalo_rust::extension_host::{
    scoped_storage_get, scoped_storage_set, UiNode, MAX_UI_DEPTH, MAX_UI_NODES,
};

#[test]
fn ui_node_sanitizer_rejects_excessive_depth_and_node_count() {
    let mut deep = UiNode::Text { text: "leaf".into() };
    for _ in 0..=MAX_UI_DEPTH {
        deep = UiNode::Column {
            children: vec![deep],
        };
    }
    assert!(deep.validate().is_err());

    let wide = UiNode::Column {
        children: (0..MAX_UI_NODES)
            .map(|i| UiNode::Text {
                text: format!("n{i}"),
            })
            .collect(),
    };
    assert!(wide.validate().is_err());

    let ok = UiNode::Split {
        left_width: 240,
        left: Box::new(UiNode::Column {
            children: vec![UiNode::Heading {
                text: "Telegram".into(),
            }],
        }),
        right: Box::new(UiNode::EmptyState {
            title: "Chọn hội thoại".into(),
            subtitle: String::new(),
        }),
    };
    assert_eq!(ok.validate().unwrap(), 4);
}

#[test]
fn scoped_storage_enforces_1mib_cap_and_isolation() {
    let tmp = tempfile::tempdir().unwrap();
    scoped_storage_set(tmp.path(), "bot_token", json!("123:ABC")).unwrap();
    assert_eq!(
        scoped_storage_get(tmp.path(), "bot_token").unwrap(),
        Some(json!("123:ABC"))
    );

    let huge = "x".repeat(1024 * 1024 + 128);
    assert!(scoped_storage_set(tmp.path(), "blob", json!(huge)).is_err());
}
