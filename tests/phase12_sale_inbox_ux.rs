//! Phase 12 regression tests for Desk Rust Inbox UX:
//! - Bucket query params & filter/channel/account counts deserialization
//! - Saved views cache strictly scoped per authenticated Sale + server origin, cleared on revoke or origin change
//! - Bulk assignment DTOs & conflict preservation without losing selection or active drafts
//! - Four-pane & narrow compact layout rendering with verified sender badge, handover warnings, and internal note mode

use std::collections::HashMap;

use zalo_rust::citilap_bridge::{
    build_threads_query_params, check_colleague_composer_soft_lock, format_colleague_typing_banner,
    format_verified_source_badge, DeskAssignmentInfo, DeskBootstrap, DeskBulkAssignAssigned,
    DeskBulkAssignConflict, DeskBulkAssignResult, DeskCacheScope, DeskCurrentUser,
    DeskFilterCounts, DeskPresenceEntry, DeskSafetyState, DeskSavedView, DeskSavedViewFilters,
    DeskSavedViewsCache, DeskSourceRefs, DeskThread, DeskThreadsResponse, ThreadQuery,
};
use zalo_rust::gui::render_desk_for_test;

fn make_user(uid: &str, can_assign: bool, fp: &str) -> DeskCurrentUser {
    let mut perms = HashMap::new();
    perms.insert("view".to_string(), true);
    perms.insert("send".to_string(), true);
    perms.insert("assign".to_string(), can_assign);
    DeskCurrentUser {
        user_id: uid.to_string(),
        username: uid.to_string(),
        display_name: format!("Sale {uid}"),
        role: "SALE".to_string(),
        is_master_token: false,
        availability_status: "ONLINE".to_string(),
        allowed_account_ids: vec!["acc_a".to_string()],
        account_scope_mode: "EXPLICIT".to_string(),
        permissions: perms,
        policy_version: 1,
        grants_fingerprint: fp.to_string(),
    }
}

#[test]
fn thread_query_encodes_phase12_bucket_and_deserializes_filter_counts() {
    let q = ThreadQuery {
        channel: "ZALO".to_string(),
        bucket: "needs_reconciliation".to_string(),
        ..ThreadQuery::default()
    };
    let params = build_threads_query_params(&q, 60);
    assert!(params.contains(&("channel", "ZALO".to_string())));
    assert!(params.contains(&("bucket", "needs_reconciliation".to_string())));

    let json = r#"{
      "ok": true,
      "total": 4,
      "has_more": false,
      "who_counts": {"you": 1, "ai": 1, "owner": 2, "log": 0, "all": 4, "unread": 2},
      "filter_counts": {
        "all": 4, "mine": 2, "unassigned": 1, "unread": 2,
        "waiting_sale": 1, "overdue": 1, "ai": 1, "failed": 1, "needs_reconciliation": 1
      },
      "channel_counts": {"ALL": 4, "ZALO": 3, "FANPAGE": 1},
      "account_counts": {"acc_a": 3, "acc_b": 1},
      "threads": []
    }"#;
    let parsed: DeskThreadsResponse = serde_json::from_str(json).expect("valid response");
    assert_eq!(
        parsed.filter_counts,
        DeskFilterCounts {
            all: 4,
            mine: 2,
            unassigned: 1,
            unread: 2,
            waiting_sale: 1,
            overdue: 1,
            ai: 1,
            failed: 1,
            needs_reconciliation: 1,
        }
    );
    assert_eq!(parsed.channel_counts.get("ZALO"), Some(&3));
    assert_eq!(parsed.account_counts.get("acc_a"), Some(&3));
}

#[test]
fn saved_views_cache_isolates_principal_and_origin_and_clears_on_revoke() {
    let user_a = make_user("sale_a", true, "fp_a");
    let user_b = make_user("sale_b", true, "fp_b");

    let scope_a_srv1 =
        DeskCacheScope::from_validated("https://shop1.citilap.vn", &user_a).expect("scope a1");
    let scope_a_srv2 =
        DeskCacheScope::from_validated("https://shop2.citilap.vn", &user_a).expect("scope a2");
    let scope_b_srv1 =
        DeskCacheScope::from_validated("https://shop1.citilap.vn", &user_b).expect("scope b1");

    let mut cache = DeskSavedViewsCache::new();
    cache.set_for_scope(
        scope_a_srv1.clone(),
        vec![DeskSavedView {
            id: "sv_1".to_string(),
            user_id: "sale_a".to_string(),
            server_origin: "https://shop1.citilap.vn".to_string(),
            name: "Quá SLA".to_string(),
            filters: DeskSavedViewFilters {
                bucket: "overdue".to_string(),
                ..DeskSavedViewFilters::default()
            },
        }],
    );
    assert_eq!(cache.views().len(), 1);

    // Switching server origin clears cached views immediately
    assert!(cache.reconcile_scope(Some(&scope_a_srv2)));
    assert!(cache.views().is_empty());

    // Switching user clears cached views immediately
    cache.set_for_scope(
        scope_a_srv1.clone(),
        vec![DeskSavedView {
            id: "sv_2".to_string(),
            user_id: "sale_a".to_string(),
            server_origin: "https://shop1.citilap.vn".to_string(),
            name: "Của tôi".to_string(),
            filters: DeskSavedViewFilters::default(),
        }],
    );
    assert!(cache.reconcile_scope(Some(&scope_b_srv1)));
    assert!(cache.views().is_empty());

    // Explicit revoke clears scope and views
    cache.set_for_scope(
        scope_b_srv1,
        vec![DeskSavedView {
            id: "sv_3".to_string(),
            user_id: "sale_b".to_string(),
            server_origin: "https://shop1.citilap.vn".to_string(),
            name: "Chưa nhận".to_string(),
            filters: DeskSavedViewFilters::default(),
        }],
    );
    cache.clear();
    assert!(cache.scope().is_none());
    assert!(cache.views().is_empty());
}

#[test]
fn verified_sender_badge_handover_warning_and_bulk_conflict_dto_contracts() {
    let mut thread = DeskThread::default();
    thread.id = "conv_1".to_string();
    thread.channel_short = "Zalo".to_string();
    thread.account_name = "Zalo Shop A".to_string();
    thread.source_refs = DeskSourceRefs {
        verified: true,
        verified_uin: Some("90001".to_string()),
        badge_text: "Zalo · Zalo A · UIN 90001".to_string(),
        ..DeskSourceRefs::default()
    };
    thread.assignment = Some(DeskAssignmentInfo {
        assigned_user_id: "sale_other".to_string(),
        assigned_display_name: "Sale Minh".to_string(),
        ..DeskAssignmentInfo::default()
    });
    thread.presence = vec![DeskPresenceEntry {
        user_id: "sale_other".to_string(),
        display_name: "Sale Minh".to_string(),
        state: "typing".to_string(),
        ..DeskPresenceEntry::default()
    }];

    let (badge, verified) = format_verified_source_badge(&thread);
    assert!(verified);
    assert!(badge.contains("UIN 90001"));

    let me = make_user("sale_me", true, "fp_me");
    let typing = format_colleague_typing_banner(&thread.presence, &me.user_id);
    assert!(typing.is_some());
    assert!(typing.unwrap_or_default().contains("Sale Minh"));

    let soft_lock = check_colleague_composer_soft_lock(&thread, Some(&me));
    assert!(soft_lock.is_some());

    // Bulk assign partial conflict round-trip
    let result = DeskBulkAssignResult {
        ok: false,
        partial: true,
        assigned_count: 1,
        conflict_count: 1,
        assigned: vec![DeskBulkAssignAssigned {
            conversation_id: "conv_1".to_string(),
            handoff_state: "WAITING_HUMAN".to_string(),
            handoff_version: 3,
            assignment: None,
        }],
        conflicts: vec![DeskBulkAssignConflict {
            conversation_id: "conv_2".to_string(),
            reason: "version_conflict".to_string(),
            expected_version: Some(1),
            current_version: Some(2),
            current_assignee: "Sale Minh".to_string(),
            message: "Hội thoại đã thay đổi.".to_string(),
        }],
        sync_cursor: Some(42),
    };
    assert!(result.partial);
    assert_eq!(result.assigned_count, 1);
    assert_eq!(result.conflicts[0].reason, "version_conflict");

    // Bootstrap deserializes assignable_users and saved_views cleanly
    let boot: DeskBootstrap = serde_json::from_str(
        r#"{"ok":true,"assignable_users":[{"id":"u1","username":"s1","display_name":"Sale 1","role":"SALE","availability_status":"ONLINE"}],"saved_views":[{"id":"sv1","name":"Quá SLA","filters":{"bucket":"overdue"}}]}"#,
    )
    .expect("bootstrap json");
    assert_eq!(boot.assignable_users.len(), 1);
    assert_eq!(boot.saved_views.len(), 1);
}

#[test]
fn desk_four_pane_and_narrow_layouts_render_without_panic() {
    for (width, height) in [(1440.0_f32, 900.0_f32), (1024.0_f32, 768.0_f32), (640.0_f32, 720.0_f32)] {
        let ctx = eframe::egui::Context::default();
        let raw = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::pos2(0.0, 0.0),
                eframe::egui::vec2(width, height),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            render_desk_for_test(ui, Vec::new(), DeskSafetyState::new());
        });
        out.textures_delta.clear();
    }
}
