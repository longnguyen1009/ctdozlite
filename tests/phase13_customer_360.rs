//! Phase 13 offline regression tests for Desk Authorized Customer 360
//! deserialization, thread-switch invalidation, SSE unlink invalidation,
//! and user/origin switch clearing.

use zalo_rust::citilap_bridge::{
    DeskSafetyState, DeskSyncEvent, DeskThread, DeskThreadDetailResponse, MessagesLoadedEffect,
};

fn sample_detail(conv_id: &str, verified_count: usize, peer_id: Option<&str>) -> DeskThreadDetailResponse {
    let linked_json = match peer_id {
        Some(pid) => format!(
            r#"[{{"conversation_id":"{pid}","customer_name":"Khach B","channel_type":"ZALO","channel_short":"Zalo","account_id":"acc_b","account_name":"Zalo B","source_badge":"Zalo · Zalo B","external_thread_id":"zalo:c:700"}}]"#
        ),
        None => "[]".to_string(),
    };
    let raw = format!(
        r#"{{
            "ok": true,
            "conversation": {{"id": "{conv_id}", "customer_name": "Khach A", "account_id": "acc_a"}},
            "tags": [],
            "notes": [],
            "messages": [],
            "customer_360": {{
                "conversation_id": "{conv_id}",
                "is_combined": {},
                "verified_link_count": {verified_count},
                "phone_masked": true,
                "phones": ["***5678"],
                "current_needs": ["Văn phòng"],
                "budget": {{"target_vnd": 15000000, "ceiling_vnd": 20000000, "display": "~15 triệu (tối đa 20 triệu)"}},
                "owner": {{"assigned_user_id": "u1", "assigned_display_name": "Sale A", "assignment_reason": "MANUAL"}},
                "linked_conversations": {linked_json},
                "linked_orders": [],
                "links": [],
                "projection_fingerprint": "fp_1"
            }}
        }}"#,
        verified_count > 0
    );
    serde_json::from_str::<DeskThreadDetailResponse>(&raw)
        .unwrap_or_else(|e| panic!("failed to deserialize DeskThreadDetailResponse: {e}"))
}

#[test]
fn customer_360_invalidates_on_thread_switch_sse_unlink_and_user_change() {
    let mut state = DeskSafetyState::new();
    let seq_a = state.select_thread("conv_a".to_string());
    let detail_a = sample_detail("conv_a", 1, Some("conv_b"));
    let eff = state.apply_messages_loaded(seq_a, detail_a);
    assert!(matches!(eff, MessagesLoadedEffect::Applied { .. }));
    let c360 = state
        .active_customer_360
        .as_ref()
        .unwrap_or_else(|| panic!("expected active_customer_360 after loading conv_a"));
    assert!(c360.is_combined);
    assert_eq!(c360.verified_link_count, 1);
    assert_eq!(c360.linked_conversations.len(), 1);
    assert_eq!(c360.linked_conversations[0].conversation_id, "conv_b");
    assert_eq!(c360.phones, vec!["***5678".to_string()]);

    // 1. SSE thread.updated with kind=identity_link_updated immediately invalidates active_customer_360
    let mut threads = vec![DeskThread {
        id: "conv_a".to_string(),
        ..DeskThread::default()
    }];
    let ev = DeskSyncEvent {
        cursor: 10,
        event_type: "thread.updated".to_string(),
        conversation_id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        data: serde_json::json!({"conversation_id": "conv_a", "kind": "identity_link_updated"}),
        ..DeskSyncEvent::default()
    };
    let sync_eff = state.apply_sync_event(&ev, &mut threads);
    assert!(sync_eff.refresh_active_messages);
    assert!(state.active_customer_360.is_none());

    // 2. Reloading after unlink populates unmerged projection
    let seq_a2 = state.begin_refresh_messages().map(|(_, s)| s).unwrap_or(0);
    let detail_a_unlinked = sample_detail("conv_a", 0, None);
    let _ = state.apply_messages_loaded(seq_a2, detail_a_unlinked);
    assert!(state
        .active_customer_360
        .as_ref()
        .is_some_and(|c| !c.is_combined && c.linked_conversations.is_empty()));

    // 3. Switching threads clears active_customer_360 immediately; stale conv_a response is ignored
    let seq_b = state.select_thread("conv_b".to_string());
    assert!(state.active_customer_360.is_none());
    let stale_eff = state.apply_messages_loaded(seq_a, sample_detail("conv_a", 1, Some("conv_b")));
    assert!(matches!(stale_eff, MessagesLoadedEffect::IgnoredStale));
    assert!(state.active_customer_360.is_none());

    let _ = state.apply_messages_loaded(seq_b, sample_detail("conv_b", 0, None));
    assert!(state.active_customer_360.is_some());

    // 4. Reconfigure / user switch / revoke clears active_customer_360
    state.on_reconfigure();
    assert!(state.active_customer_360.is_none());
}

#[test]
fn legacy_thread_detail_without_customer_360_still_deserializes() {
    let raw = r#"{"ok": true, "conversation": {"id": "conv_legacy"}, "tags": [], "notes": [], "messages": []}"#;
    let detail = serde_json::from_str::<DeskThreadDetailResponse>(raw)
        .unwrap_or_else(|e| panic!("legacy response should deserialize cleanly: {e}"));
    assert!(detail.ok);
    assert!(detail.customer_360.is_none());
}

#[test]
fn empty_or_missing_customer_360_on_refresh_clears_stale_active_data() {
    let mut state = DeskSafetyState::new();
    let seq1 = state.select_thread("conv_a".to_string());
    let _ = state.apply_messages_loaded(seq1, sample_detail("conv_a", 1, Some("conv_b")));
    assert!(state.active_customer_360.is_some());

    // Refresh response with customer_360: None (omitted/empty) MUST clear stale active_customer_360
    let seq2 = state.begin_refresh_messages().map(|(_, s)| s).unwrap_or(0);
    let mut empty_detail = sample_detail("conv_a", 0, None);
    empty_detail.customer_360 = None;
    let eff = state.apply_messages_loaded(seq2, empty_detail);
    assert!(matches!(eff, MessagesLoadedEffect::Applied { .. }));
    assert!(state.active_customer_360.is_none());

    // Re-populate and verify delta refresh with customer_360: None also clears stale active_customer_360
    let seq3 = state.begin_refresh_messages().map(|(_, s)| s).unwrap_or(0);
    let _ = state.apply_messages_loaded(seq3, sample_detail("conv_a", 1, Some("conv_b")));
    assert!(state.active_customer_360.is_some());

    let seq4 = state.begin_refresh_messages().map(|(_, s)| s).unwrap_or(0);
    let mut delta_empty = sample_detail("conv_a", 0, None);
    delta_empty.delta = true;
    delta_empty.customer_360 = None;
    let eff_delta = state.apply_messages_loaded(seq4, delta_empty);
    assert!(matches!(eff_delta, MessagesLoadedEffect::Applied { .. }));
    assert!(state.active_customer_360.is_none());
}

#[test]
fn history_requires_current_source_or_authorized_link_and_keeps_more_than_five() {
    use zalo_rust::citilap_bridge::DeskCustomer360;
    let mut customer: DeskCustomer360 = serde_json::from_value(serde_json::json!({
        "conversation_id":"a",
        "linked_conversations":[{"conversation_id":"b","account_id":"two","channel_type":"FB"}],
        "linked_orders":[
            {"conversation_id":"a","account_id":"one","channel_type":"ZALO","kind":"ORDER_CODE"},
            {"conversation_id":"a","account_id":"two","channel_type":"ZALO"},
            {"conversation_id":"a","account_id":"one","channel_type":"FB"},
            {"conversation_id":"b","account_id":"two","channel_type":"FB","kind":"WON_ORDER"},
            {"conversation_id":"b","account_id":"one","channel_type":"FB"},
            {"conversation_id":"c","account_id":"two","channel_type":"FB"}
        ]
    })).unwrap();
    let mut conv = DeskThread { id: "a".into(), account_id: "one".into(), channel_type: "ZALO".into(), ..Default::default() };
    customer.linked_orders.extend(vec![customer.linked_orders[0].clone(); 6]);
    assert_eq!(customer.order_history(&conv, false).len(), 7);
    let peers = customer.order_history(&conv, true);
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].kind, "WON_ORDER");
    conv.id = "b".into();
    assert!(customer.order_history(&conv, true).is_empty());
}
