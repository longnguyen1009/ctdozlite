//! P2 offline regressions for strictly read-only, account-scoped AI autonomy visibility on Desk.
//!
//! Verifies:
//! - Fail-closed `DeskCurrentUser::permits_ai_visibility_for_account` grant + scope checks
//! - Wire deserialization of `ai_autonomy` inside `DeskSalesContextResponse`
//! - Headless egui rendering inside `render_crm` for authorized `view+ai` user (read-only,
//!   account-scoped count, blocked reasons, unsupported P2 note, zero approval actions)
//! - Immediate hiding/clearing on `ai`-grant revocation, empty scope, 403 `SalesContextLoaded`,
//!   stale account/conversation mismatch, conversation switch
//! - `AuthDenied(403, revoked=false)` and disconnect (`Connected(false)`) invalidate cached
//!   `ai_autonomy` AND in-flight responses; reconnect alone (`Connected(true)`) does NOT resurrect
//!   cached status and late pre-disconnect replies remain rejected
//! - `BootstrapLoaded`, `system.updated`, `conversation.updated`, `HandoffFinished`, and
//!   `ThreadClaimed` invalidate cached status; live render-time guards enforce current `stop_all`,
//!   `handoff_state`, `handoff_version`, and account status/stop_flag
//! - Zero outbound `pending_zalo_actions` or mutation dispatches.

use eframe::egui;
use std::collections::HashMap;
use zalo_rust::citilap_bridge::{
    DeskAccount, DeskBootstrap, DeskCurrentUser, DeskEvent, DeskHandoffOutcome,
    DeskSalesContextResponse, DeskSalesErrorDetail, DeskSyncEvent, DeskThread,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn make_thread(id: &str, account_id: &str, handoff_state: &str, handoff_version: i64) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        account_id: account_id.to_string(),
        channel_type: "ZALO".to_string(),
        external_thread_id: format!("zalo:conn_{account_id}:12345"),
        customer_name: format!("Khach {id}"),
        handoff_state: handoff_state.to_string(),
        handoff_version: Some(handoff_version),
        peer_kind: "PERSON".to_string(),
        ..DeskThread::default()
    }
}

fn make_user(
    user_id: &str,
    scope_mode: &str,
    allowed_accounts: Vec<&str>,
    perms: &[(&str, bool)],
    is_master: bool,
) -> DeskCurrentUser {
    let mut map = HashMap::new();
    for (k, v) in perms {
        map.insert((*k).to_string(), *v);
    }
    DeskCurrentUser {
        user_id: user_id.to_string(),
        username: user_id.to_string(),
        display_name: "Synthetic Sale".to_string(),
        role: "SALE".to_string(),
        is_master_token: is_master,
        account_scope_mode: scope_mode.to_string(),
        allowed_account_ids: allowed_accounts.into_iter().map(str::to_string).collect(),
        permissions: map,
        ..DeskCurrentUser::default()
    }
}

fn sample_sales_context_with_ai(
    conv_id: &str,
    account_id: &str,
    ai_account_id: &str,
    visible: bool,
    pending_count: i64,
    stop_all: bool,
    handoff_state: &str,
    handoff_version: i64,
) -> DeskSalesContextResponse {
    let raw = format!(
        r#"{{
            "ok": true,
            "conversation_id": "{conv_id}",
            "account_id": "{account_id}",
            "assignment_version": {handoff_version},
            "stop_all": {stop_all},
            "catalog_stale": false,
            "ai_autonomy": {{
                "visible": {visible},
                "read_only": true,
                "approval_route_exposed": false,
                "conversation_id": "{conv_id}",
                "account_id": "{ai_account_id}",
                "effective_status": "BLOCKED",
                "effective_status_label": "AI tự động đang bị chặn",
                "autonomy_level": "ADVISORY",
                "account_messenger_mode": "HUMAN_ONLY",
                "account_status": "ACTIVE",
                "account_stop_flag": false,
                "handoff_state": "{handoff_state}",
                "handoff_version": {handoff_version},
                "stop_all": {stop_all},
                "source_identity_verified": true,
                "source_writable": false,
                "provider_config_status": "OFFLINE_FALLBACK",
                "provider_operational_verified": false,
                "provider_available": false,
                "pending_decisions_count": {pending_count},
                "pending_conversation_decisions_count": 1,
                "blocked_reasons": [
                    {{"code": "STOP_ALL", "label": "STOP_ALL đang bật — toàn hệ thống tạm dừng hành động AI tự động."}},
                    {{"code": "HUMAN_ACTIVE", "label": "Sale đang trực tiếp xử lý (HUMAN_ACTIVE) — AI không tự ghi đè."}}
                ],
                "unsupported_note": "Quản trị nhóm, kết bạn, gọi thoại/video hai đầu và dịch quản lý chưa hỗ trợ; duyệt quyết định AI không mở trong hộp thư Sale."
            }}
        }}"#
    );
    serde_json::from_str(&raw).expect("valid DeskSalesContextResponse with ai_autonomy")
}

fn render_crm_texts(harness: &mut DeskNativeZaloTestHarness, ctx: &egui::Context) -> String {
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 1400.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_crm(ui),
    );
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn load_valid_ai_ctx(
    harness: &mut DeskNativeZaloTestHarness,
    ctx: &egui::Context,
    conv_id: &str,
    account_id: &str,
    stop_all: bool,
    handoff_state: &str,
    handoff_version: i64,
) -> u64 {
    let seq = harness.sales_context_req_seq();
    let payload = sample_sales_context_with_ai(
        conv_id,
        account_id,
        account_id,
        true,
        2,
        stop_all,
        handoff_state,
        handoff_version,
    );
    harness.apply_event_for_test(
        ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: conv_id.to_string(),
            request_seq: seq,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(payload)),
        },
    );
    seq
}

#[test]
fn ai_visibility_permission_helper_fails_closed() {
    let empty_default = DeskCurrentUser::default();
    assert!(!empty_default.permits_ai_visibility_for_account("acc_a"));

    let empty_scope = make_user(
        "u_empty",
        "EXPLICIT",
        vec![],
        &[("view", true), ("ai", true)],
        false,
    );
    assert!(!empty_scope.permits_ai_visibility_for_account("acc_a"));

    let view_only = make_user(
        "u_view",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("ai", false), ("admin", false)],
        false,
    );
    assert!(!view_only.permits_ai_visibility_for_account("acc_a"));

    let ai_no_view = make_user(
        "u_ai_only",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", false), ("ai", true)],
        false,
    );
    assert!(!ai_no_view.permits_ai_visibility_for_account("acc_a"));

    let sale_a = make_user(
        "u_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("ai", true)],
        false,
    );
    assert!(sale_a.permits_ai_visibility_for_account("acc_a"));
    assert!(!sale_a.permits_ai_visibility_for_account("acc_b"));
    assert!(!sale_a.permits_ai_visibility_for_account(""));

    let unknown_scope = make_user(
        "u_unk",
        "UNKNOWN_MODE",
        vec!["acc_a"],
        &[("view", true), ("ai", true)],
        false,
    );
    assert!(!unknown_scope.permits_ai_visibility_for_account("acc_a"));
    let legacy = make_user(
        "legacy",
        "LEGACY_UNRESTRICTED",
        vec![],
        &[("view", true), ("ai", true)],
        false,
    );
    assert!(!legacy.permits_ai_visibility_for_account("acc_a"));

    let sale_admin = make_user(
        "u_admin",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("admin", true)],
        false,
    );
    assert!(sale_admin.permits_ai_visibility_for_account("acc_a"));
    assert!(!sale_admin.permits_ai_visibility_for_account("acc_b"));

    let master = make_user("u_master", "EXPLICIT", vec![], &[], true);
    assert!(master.permits_ai_visibility_for_account("acc_a"));
    assert!(!master.permits_ai_visibility_for_account(""));
}

#[test]
fn desk_renders_readonly_ai_status_and_clears_on_switch_revocation_or_403() {
    let conv_a = make_thread("conv_a", "acc_a", "HUMAN_ACTIVE", 1);
    let conv_b = make_thread("conv_b", "acc_b", "AI_DRAFT", 1);
    let mut harness = DeskNativeZaloTestHarness::new(vec![conv_a.clone(), conv_b.clone()], vec![]);
    harness.set_active_conv_and_messages(conv_a.clone(), vec![]);
    harness.set_current_user_for_test(Some(make_user(
        "usr_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("send", true), ("ai", true)],
        false,
    )));
    let ctx = egui::Context::default();

    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", true, "HUMAN_ACTIVE", 1);
    assert!(harness.active_sales_context().is_some());

    let text_ok = render_crm_texts(&mut harness, &ctx);
    assert!(
        text_ok.contains("Trạng thái tự chủ AI (chỉ xem)"),
        "expected read-only AI card header: {text_ok}"
    );
    assert!(text_ok.contains("Đề xuất chờ duyệt: 2"), "missing pending count: {text_ok}");
    assert!(text_ok.contains("STOP_ALL đang bật"), "missing STOP_ALL reason: {text_ok}");
    assert!(text_ok.contains("HUMAN_ACTIVE"), "missing HUMAN_ACTIVE reason: {text_ok}");
    assert!(text_ok.contains("Quản trị nhóm, kết bạn"), "missing unsupported note: {text_ok}");
    assert!(!text_ok.contains("Phê duyệt ngay"));
    assert!(!text_ok.contains("/ai-hub"));
    assert_eq!(harness.pending_zalo_actions_len(), 0);

    // 1. Revoking `ai` permission on current_user hides card immediately even before refetch
    harness.set_current_user_for_test(Some(make_user(
        "usr_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("send", true), ("ai", false)],
        false,
    )));
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    harness.set_current_user_for_test(Some(make_user(
        "usr_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("send", true), ("ai", true)],
        false,
    )));
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 2. Receiving HTTP 403 on SalesContextLoaded clears active_sales_context & hides card
    let seq_403 = harness.sales_context_req_seq();
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: seq_403,
            principal_user_id: "usr_sale_a".to_string(),
            result: Err(DeskSalesErrorDetail {
                http_status: 403,
                code: "FORBIDDEN".to_string(),
                message: "Forbidden".to_string(),
                ..DeskSalesErrorDetail::default()
            }),
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 3. Stale/mismatched ai_autonomy.account_id != conv.account_id is never rendered
    let seq_mismatch = harness.sales_context_req_seq();
    let bad_ai = sample_sales_context_with_ai("conv_a", "acc_a", "acc_b", true, 9, true, "HUMAN_ACTIVE", 1);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: seq_mismatch,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(bad_ai)),
        },
    );
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 4. Reload valid conv_a context, then switch to conv_b -> clears stale context & hides card
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", true, "HUMAN_ACTIVE", 1);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    harness.select_thread("conv_b");
    harness.set_active_conv_and_messages(conv_b, vec![]);
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    assert_eq!(harness.pending_zalo_actions_len(), 0);
}

#[test]
fn desk_auth_denied_403_and_disconnect_invalidate_cache_and_block_late_reply_and_reconnect() {
    let conv_a = make_thread("conv_a", "acc_a", "HUMAN_ACTIVE", 1);
    let mut harness = DeskNativeZaloTestHarness::new(vec![conv_a.clone()], vec![]);
    harness.set_active_conv_and_messages(conv_a, vec![]);
    harness.set_current_user_for_test(Some(make_user(
        "usr_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("send", true), ("ai", true)],
        false,
    )));
    let ctx = egui::Context::default();

    // Load valid AI visibility
    let inflight_seq = load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "HUMAN_ACTIVE", 1);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 1. AuthDenied(403, revoked=false) MUST immediately clear cached ai_autonomy and bump req_seq
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::AuthDenied {
            status: 403,
            detail: "Forbidden".to_string(),
            revoked: false,
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // Late in-flight SalesContextLoaded with pre-403 seq MUST NOT restore cached AI visibility
    let late_payload = sample_sales_context_with_ai("conv_a", "acc_a", "acc_a", true, 2, false, "HUMAN_ACTIVE", 1);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: inflight_seq,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(late_payload.clone())),
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 2. Reload valid AI visibility, then disconnect -> clears cache & bumps req_seq
    let pre_disc_seq = load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "HUMAN_ACTIVE", 1);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // Late response while disconnected is rejected
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: pre_disc_seq,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(late_payload.clone())),
        },
    );
    assert!(harness.active_sales_context().is_none());

    // 3. Reconnect ALONE (Connected(true)) MUST NOT resurrect cached AI visibility
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // Late pre-disconnect reply arriving AFTER reconnect is STILL rejected
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: pre_disc_seq,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(late_payload)),
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    assert_eq!(harness.pending_zalo_actions_len(), 0);
}

#[test]
fn desk_bootstrap_sse_handoff_claim_and_live_consistency_invalidate_stale_ai_status() {
    let conv_a = make_thread("conv_a", "acc_a", "AI_DRAFT", 1);
    let mut harness = DeskNativeZaloTestHarness::new(vec![conv_a.clone()], vec![]);
    harness.set_active_conv_and_messages(conv_a.clone(), vec![]);
    let user_a = make_user(
        "usr_sale_a",
        "EXPLICIT",
        vec!["acc_a"],
        &[("view", true), ("send", true), ("ai", true)],
        false,
    );
    harness.set_current_user_for_test(Some(user_a.clone()));
    let ctx = egui::Context::default();

    // 1. system.updated SSE event invalidates cached AI visibility
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "AI_DRAFT", 1);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseSyncEvent(DeskSyncEvent {
            cursor: 10,
            event_type: "system.updated".to_string(),
            conversation_id: String::new(),
            data: serde_json::json!({"stop_all": true}),
            ..DeskSyncEvent::default()
        }),
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 2. conversation.updated SSE event for selected thread invalidates cached AI visibility
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "AI_DRAFT", 1);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseSyncEvent(DeskSyncEvent {
            cursor: 11,
            event_type: "conversation.updated".to_string(),
            conversation_id: "conv_a".to_string(),
            data: serde_json::json!({"handoff_state": "HUMAN_ACTIVE", "handoff_version": 2}),
            ..DeskSyncEvent::default()
        }),
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 3. HandoffFinished invalidates cached AI visibility
    harness.set_active_conv_and_messages(make_thread("conv_a", "acc_a", "AI_DRAFT", 2), vec![]);
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "AI_DRAFT", 2);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::HandoffFinished(DeskHandoffOutcome {
            ok: true,
            conv_id: "conv_a".to_string(),
            handoff_state: Some("HUMAN_ACTIVE".to_string()),
            handoff_version: Some(3),
            conflict: false,
            detail: String::new(),
        }),
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 4. ThreadClaimed invalidates cached AI visibility
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "HUMAN_ACTIVE", 3);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ThreadClaimed {
            conv_id: "conv_a".to_string(),
            ok: true,
            conflict: false,
            handoff_state: "HUMAN_ACTIVE".to_string(),
            handoff_version: Some(4),
            assignment: None,
            detail: String::new(),
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 5. BootstrapLoaded invalidates cached AI visibility (e.g. STOP_ALL or account stop_flag changed)
    load_valid_ai_ctx(&mut harness, &ctx, "conv_a", "acc_a", false, "HUMAN_ACTIVE", 4);
    assert!(render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            stop_all: true,
            current_user: Some(user_a),
            accounts: vec![DeskAccount {
                id: "acc_a".to_string(),
                name: "Zalo A".to_string(),
                status: "ACTIVE".to_string(),
                stop_flag: true,
            }],
            ..DeskBootstrap::default()
        }),
    );
    assert!(harness.active_sales_context().is_none());
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));

    // 6. Live render-time consistency guard rejects stale handoff_state/version or account stop_flag
    // even if a mismatched payload were loaded
    let seq_stale = harness.sales_context_req_seq();
    let stale_payload = sample_sales_context_with_ai("conv_a", "acc_a", "acc_a", true, 2, true, "AI_DRAFT", 1);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: seq_stale,
            principal_user_id: "usr_sale_a".to_string(),
            result: Ok(Box::new(stale_payload)),
        },
    );
    assert!(!render_crm_texts(&mut harness, &ctx).contains("Trạng thái tự chủ AI (chỉ xem)"));
    assert_eq!(harness.pending_zalo_actions_len(), 0);
}
