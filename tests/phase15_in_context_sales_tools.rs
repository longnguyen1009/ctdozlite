//! Phase 15 offline regression tests for Rust Desk in-context sales tools:
//! - Catalog search/compare/installment/sales-context wire deserialization & builders
//! - Spec-Card expected_price_vnd / expected_item_version verification
//! - Sales error parsing (401/403/409 QUOTE_CHANGED) & token redaction
//! - DeskSafetyState principal/thread/account binding, stale seq rejection, duplicate mutation guard,
//!   idempotency key stability & rotation, and SSE/reconfigure clearing
//! - Headless egui rendering of the right-panel sales tools (local-only status, changed-price warning,
//!   verified warranty, internal appointments, and permission-gated read-only Sale).

use eframe::egui;
use std::collections::HashMap;
use zalo_rust::citilap_bridge::{
    build_confirm_order_draft_body, build_create_appointment_body, build_create_order_draft_body,
    build_sales_compare_body, build_sales_installment_body, build_spec_card_body,
    build_update_order_draft_body, parse_sales_error_detail, DeskAppointmentCreateRequest,
    DeskCapabilities, DeskCatalogItem, DeskCatalogResponse, DeskCurrentUser, DeskEvent,
    DeskOrderDraftConfirmRequest, DeskOrderDraftCreateRequest, DeskOrderDraftUpdateRequest,
    DeskSafetyState, DeskSalesAppointment, DeskSalesCompareResponse, DeskSalesContextResponse,
    DeskSalesErrorDetail, DeskSalesInstallmentResponse, DeskSalesOrderDraft, DeskSyncEvent,
    DeskThread,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn sample_sales_context_json(conv_id: &str, account_id: &str, requires_reconfirm: bool) -> String {
    format!(
        r#"{{
            "ok": true,
            "conversation_id": "{conv_id}",
            "account_id": "{account_id}",
            "assignment_version": 3,
            "assigned_user_id": "usr_sale_1",
            "assigned_display_name": "Sale A",
            "stop_all": false,
            "catalog_stale": false,
            "catalog_snapshot_version": "snap_v1",
            "remote_order_connector": "LOCAL_ONLY_NO_CONNECTOR",
            "order_drafts": [
                {{
                    "id": "orddraft_001",
                    "conversation_id": "{conv_id}",
                    "account_id": "{account_id}",
                    "customer_name": "Khach Alpha",
                    "customer_phone": "***5678",
                    "sku": "CL-T14-G3",
                    "model_name": "ThinkPad T14 Gen 3",
                    "specs_summary": "i5-1245U / 16GB / 512GB",
                    "quoted_price_vnd": 14500000,
                    "quoted_price_display": "14.500.000đ",
                    "catalog_snapshot_version": "snap_v1",
                    "catalog_item_version": "iver_1",
                    "quantity": 1,
                    "total_vnd": 14500000,
                    "total_display": "14.500.000đ",
                    "deposit_vnd": 1000000,
                    "remaining_vnd": 13500000,
                    "payment_method": "COD",
                    "delivery_mode": "SHOWROOM",
                    "delivery_address": "",
                    "note": "Cai san Office",
                    "status": "DRAFT",
                    "status_label": "Đơn nháp cục bộ (chưa xác nhận)",
                    "remote_sync_status": "LOCAL_ONLY_NO_CONNECTOR",
                    "remote_confirmed": false,
                    "version": 1,
                    "live_quote_status": "{}",
                    "live_price_vnd": {},
                    "requires_reconfirmation": {}
                }}
            ],
            "has_verified_warranty_records": true,
            "warranty_records": [
                {{
                    "source_type": "WON_DEAL",
                    "record_id": "deal_won_1",
                    "conversation_id": "{conv_id}",
                    "account_id": "{account_id}",
                    "order_code": "CL-ORD-9001",
                    "sku": "CL-X1-G9",
                    "deal_value_vnd": 18500000,
                    "purchased_at": "2026-12-20T10:00:00Z",
                    "warranty_policy_summary": "Bảo hành 3 tháng tiêu chuẩn CitiLap",
                    "return_policy_summary": "Lỗi 1 đổi 1 trong 7 ngày",
                    "verified": true
                }}
            ],
            "post_purchase_care": [],
            "appointments": [
                {{
                    "id": "appt_001",
                    "conversation_id": "{conv_id}",
                    "account_id": "{account_id}",
                    "customer_name": "Khach Alpha",
                    "sku": "CL-T14-G3",
                    "location": "Showroom HN: 23/40 Tạ Quang Bửu",
                    "scheduled_at": "2026-12-27T07:00:00Z",
                    "purpose": "TEST_MACHINE",
                    "purpose_label": "Hẹn xem & test máy",
                    "note": "Test pin",
                    "status": "SCHEDULED",
                    "status_label": "Đã lên lịch nội bộ",
                    "internal_only": true,
                    "version": 1
                }}
            ]
        }}"#,
        if requires_reconfirm { "QUOTE_CHANGED" } else { "MATCHED" },
        if requires_reconfirm { 15100000 } else { 14500000 },
        requires_reconfirm
    )
}

fn active_thread(conv_id: &str, account_id: &str) -> DeskThread {
    DeskThread {
        id: conv_id.to_string(),
        account_id: account_id.to_string(),
        channel_type: "FANPAGE".to_string(),
        customer_name: "Khach Alpha".to_string(),
        handoff_version: Some(3),
        capabilities: DeskCapabilities {
            send_text: true,
            send_image: true,
            send_file: true,
            quote: true,
            spec_card: true,
            ..DeskCapabilities::default()
        },
        ..DeskThread::default()
    }
}

fn make_sale_user(user_id: &str, can_send: bool) -> DeskCurrentUser {
    let mut perms = HashMap::new();
    perms.insert("view".to_string(), true);
    perms.insert("send".to_string(), can_send);
    perms.insert("view_phone".to_string(), false);
    DeskCurrentUser {
        user_id: user_id.to_string(),
        username: user_id.to_string(),
        display_name: "Sale Test".to_string(),
        role: "SALE".to_string(),
        is_master_token: false,
        availability_status: "ONLINE".to_string(),
        allowed_account_ids: vec!["acc_a".to_string()],
        account_scope_mode: "EXPLICIT".to_string(),
        permissions: perms,
        policy_version: 1,
        grants_fingerprint: "fp_sale".to_string(),
    }
}

#[test]
fn phase15_wire_deserialization_builders_and_error_redaction() {
    let cat_raw = r#"{
        "ok": true,
        "catalog_stale": false,
        "snapshot_version": "snap_abc",
        "items": [{
            "sku": "CL-T14-G3",
            "model_name": "ThinkPad T14 Gen 3",
            "status": "CON_HANG",
            "price_vnd": 14500000,
            "price_display": "14.500.000đ",
            "specs_summary": "i5-1245U / 16GB / 512GB",
            "warranty_note": "BH 6 thang",
            "battery_test": "Pin 91%",
            "image_urls": ["https://cdn.citilap.vn/t14.jpg"],
            "item_version": "iver_1",
            "snapshot_version": "snap_abc",
            "spec_card_url": "/api/autosale/spec-card/CL-T14-G3?persona_id=sale_1"
        }]
    }"#;
    let cat: DeskCatalogResponse = serde_json::from_str(cat_raw)
        .unwrap_or_else(|e| panic!("DeskCatalogResponse parse failed: {e}"));
    assert!(cat.ok && !cat.catalog_stale);
    assert_eq!(cat.items.len(), 1);
    assert_eq!(cat.items[0].item_version, "iver_1");
    assert_eq!(cat.items[0].image_urls, vec!["https://cdn.citilap.vn/t14.jpg"]);

    let cmp_raw = r#"{
        "ok": true,
        "price_diff_vnd": 4000000,
        "cheaper_sku": "CL-T14-G3",
        "copy_text": "So sanh nhanh...",
        "snapshot_version": "snap_abc",
        "item_a": {"sku": "CL-T14-G3", "model_name": "T14", "price_vnd": 14500000, "status": "CON_HANG"},
        "item_b": {"sku": "CL-X1-G9", "model_name": "X1", "price_vnd": 18500000, "status": "CON_HANG"}
    }"#;
    let cmp: DeskSalesCompareResponse = serde_json::from_str(cmp_raw)
        .unwrap_or_else(|e| panic!("DeskSalesCompareResponse parse failed: {e}"));
    assert_eq!(cmp.cheaper_sku, "CL-T14-G3");
    assert_eq!(cmp.price_diff_vnd, 4_000_000);

    let ins_raw = r#"{
        "ok": true,
        "sku": "CL-T14-G3",
        "model_name": "ThinkPad T14 Gen 3",
        "price_vnd": 14500000,
        "down_payment_pct": 20,
        "down_payment_vnd": 2900000,
        "principal_vnd": 11600000,
        "monthly_fee_rate": 0.018,
        "plans": [{"months": 6, "monthly_vnd": 2142133, "total_payable_vnd": 12852800}],
        "copy_text": "Bang tinh tra gop...",
        "item_version": "iver_1",
        "snapshot_version": "snap_abc"
    }"#;
    let ins: DeskSalesInstallmentResponse = serde_json::from_str(ins_raw)
        .unwrap_or_else(|e| panic!("DeskSalesInstallmentResponse parse failed: {e}"));
    assert_eq!(ins.down_payment_vnd, 2_900_000);
    assert_eq!(ins.plans.len(), 1);
    assert_eq!(ins.plans[0].months, 6);

    // Payload builders include exact expected price, version, source account & handoff version
    let cmp_body = build_sales_compare_body("CL-T14-G3", "CL-X1-G9", Some(14_500_000), Some(18_500_000));
    assert_eq!(cmp_body["expected_price_a_vnd"], 14_500_000);

    let ins_body = build_sales_installment_body("CL-T14-G3", 20, &[3, 6, 12], Some(14_500_000), Some("iver_1"));
    assert_eq!(ins_body["down_payment_pct"], 20);
    assert_eq!(ins_body["expected_item_version"], "iver_1");

    let create_body = build_create_order_draft_body(&DeskOrderDraftCreateRequest {
        sku: "CL-T14-G3".into(),
        quantity: 1,
        deposit_vnd: 1_000_000,
        payment_method: "COD".into(),
        delivery_mode: "SHOWROOM".into(),
        expected_price_vnd: Some(14_500_000),
        expected_item_version: Some("iver_1".into()),
        expected_account_id: Some("acc_a".into()),
        expected_assignment_version: Some(3),
        ..DeskOrderDraftCreateRequest::default()
    });
    assert_eq!(create_body["expected_account_id"], "acc_a");
    assert_eq!(create_body["expected_assignment_version"], 3);

    let upd_body = build_update_order_draft_body(&DeskOrderDraftUpdateRequest {
        expected_version: 1,
        accept_updated_quote: true,
        expected_account_id: Some("acc_a".into()),
        ..DeskOrderDraftUpdateRequest::default()
    });
    assert_eq!(upd_body["accept_updated_quote"], true);

    let conf_body = build_confirm_order_draft_body(&DeskOrderDraftConfirmRequest {
        confirm_explicit: true,
        idempotency_key: "desk_ord_1".into(),
        expected_version: 2,
        expected_price_vnd: 15_100_000,
        expected_item_version: Some("iver_2".into()),
        expected_account_id: Some("acc_a".into()),
        expected_assignment_version: Some(3),
    });
    assert_eq!(conf_body["confirm_explicit"], true);
    assert_eq!(conf_body["idempotency_key"], "desk_ord_1");

    let appt_body = build_create_appointment_body(&DeskAppointmentCreateRequest {
        scheduled_at: "2026-12-27T14:00:00+07:00".into(),
        location: "Showroom HN".into(),
        purpose: "TEST_MACHINE".into(),
        sku: Some("CL-T14-G3".into()),
        note: "Test pin".into(),
        expected_account_id: Some("acc_a".into()),
        expected_assignment_version: Some(3),
    });
    assert_eq!(appt_body["expected_account_id"], "acc_a");

    // 409 QUOTE_CHANGED & token redaction in error parser
    let err_409 = parse_sales_error_detail(
        409,
        r#"{"detail":{"code":"QUOTE_CHANGED","message":"Gia kho da doi secret_tok_999","requires_reconfirmation":true,"old_price_vnd":14500000,"current_price_vnd":15100000,"current_item_version":"iver_2"}}"#,
        "secret_tok_999",
    );
    assert_eq!(err_409.http_status, 409);
    assert_eq!(err_409.code, "QUOTE_CHANGED");
    assert!(err_409.requires_reconfirmation);
    assert_eq!(err_409.current_price_vnd, Some(15_100_000));
    assert!(!err_409.message.contains("secret_tok_999"));

    let err_401 = parse_sales_error_detail(401, "", "tok");
    assert_eq!(err_401.http_status, 401);
    assert!(err_401.message.contains("401"));

    let err_403 = parse_sales_error_detail(403, "", "tok");
    assert_eq!(err_403.http_status, 403);
    assert!(err_403.message.contains("403"));
}

#[test]
fn phase15_safety_state_binding_idempotency_mutation_guard_and_spec_card_verification() {
    let mut state = DeskSafetyState::new();
    state.connected = true;
    state.bootstrap_loaded = true;
    let _ = state.select_thread("conv_a".to_string());
    state.active_conv = Some(active_thread("conv_a", "acc_a"));

    let seq1 = state.begin_fetch_sales_context();
    let ctx_a: DeskSalesContextResponse =
        serde_json::from_str(&sample_sales_context_json("conv_a", "acc_a", false))
            .unwrap_or_else(|e| panic!("ctx parse failed: {e}"));

    // Wrong principal rejected
    assert!(!state.apply_sales_context_loaded("conv_a", seq1, "usr_sale_1", "usr_sale_2", ctx_a.clone()));
    assert!(state.active_sales_context.is_none());

    // Wrong source account rejected (cross-account / unverified source protection)
    let ctx_wrong_acc: DeskSalesContextResponse =
        serde_json::from_str(&sample_sales_context_json("conv_a", "acc_other", false))
            .unwrap_or_else(|e| panic!("ctx parse failed: {e}"));
    assert!(!state.apply_sales_context_loaded("conv_a", seq1, "usr_sale_1", "usr_sale_1", ctx_wrong_acc));
    assert!(state.active_sales_context.is_none());

    // Exact match applies cleanly
    assert!(state.apply_sales_context_loaded("conv_a", seq1, "usr_sale_1", "usr_sale_1", ctx_a.clone()));
    assert!(state.active_sales_context.is_some());

    // Switching to conv_b immediately clears active_sales_context & rejects delayed conv_a response
    let _ = state.select_thread("conv_b".to_string());
    assert!(state.active_sales_context.is_none());
    assert!(!state.apply_sales_context_loaded("conv_a", seq1, "usr_sale_1", "usr_sale_1", ctx_a.clone()));

    // Back on conv_a: SSE sales_draft_updated invalidates cached sales context
    let _ = state.select_thread("conv_a".to_string());
    state.active_conv = Some(active_thread("conv_a", "acc_a"));
    let seq2 = state.begin_fetch_sales_context();
    assert!(state.apply_sales_context_loaded("conv_a", seq2, "usr_sale_1", "usr_sale_1", ctx_a));
    let mut threads = vec![active_thread("conv_a", "acc_a")];
    let sse_ev = DeskSyncEvent {
        cursor: 21,
        event_type: "sales_draft_updated".to_string(),
        conversation_id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        ..DeskSyncEvent::default()
    };
    let eff = state.apply_sync_event(&sse_ev, &mut threads);
    assert!(eff.refresh_active_messages);
    assert!(state.active_sales_context.is_none());

    // Idempotency key stays stable across retries for same version/price, rotates on change
    let k1 = state.stable_draft_confirm_key("conv_a", "orddraft_001", 1, 14_500_000);
    let k2 = state.stable_draft_confirm_key("conv_a", "orddraft_001", 1, 14_500_000);
    let k3 = state.stable_draft_confirm_key("conv_a", "orddraft_001", 2, 15_100_000);
    assert_eq!(k1, k2);
    assert_ne!(k1, k3);

    // Duplicate mutation guard blocks concurrent duplicate submits
    assert!(state.begin_sales_mutation("draft:conv_a:orddraft_001"));
    assert!(!state.begin_sales_mutation("draft:conv_a:orddraft_001"));
    state.finish_sales_mutation("draft:conv_a:orddraft_001");
    assert!(state.begin_sales_mutation("draft:conv_a:orddraft_001"));

    // Verified Spec-Card request carries expected_price_vnd and expected_item_version
    let spec_req = state
        .prepare_send_spec_card_verified(
            "conv_a",
            "CL-T14-G3",
            "Sale A",
            Some(14_500_000),
            Some("iver_1".to_string()),
        )
        .unwrap_or_else(|e| panic!("prepare_send_spec_card_verified failed: {e:?}"));
    let spec_body = build_spec_card_body(&spec_req);
    assert_eq!(spec_body["expected_price_vnd"], 14_500_000);
    assert_eq!(spec_body["expected_item_version"], "iver_1");

    // Reconfigure clears sales context and in-flight mutations
    state.on_reconfigure();
    assert!(state.active_sales_context.is_none());
    assert!(!state.is_sales_mutation_in_flight("draft:conv_a:orddraft_001"));
}

#[test]
fn phase15_desk_ui_events_409_preserve_draft_and_headless_render() {
    let conv_a = active_thread("conv_a", "acc_a");
    let mut harness = DeskNativeZaloTestHarness::new(vec![conv_a.clone()], Vec::new());
    harness.set_current_user_for_test(Some(make_sale_user("usr_sale_1", true)));
    harness.set_active_conv_and_messages(conv_a, Vec::new());
    harness.seed_catalog_for_test(vec![DeskCatalogItem {
        sku: "CL-T14-G3".into(),
        model_name: "ThinkPad T14 Gen 3".into(),
        status: "CON_HANG".into(),
        price_vnd: 14_500_000,
        price_display: "14.500.000đ".into(),
        specs_summary: "i5-1245U / 16GB / 512GB".into(),
        warranty_note: "BH 6 tháng".into(),
        battery_test: "Pin 91%".into(),
        image_urls: vec!["https://cdn.citilap.vn/t14.jpg".into()],
        item_version: "iver_1".into(),
        ..DeskCatalogItem::default()
    }]);

    let egui_ctx = egui::Context::default();

    // Inject SalesContextLoaded with changed-price warning, local-only draft, verified warranty, and appointment
    let ctx_json = sample_sales_context_json("conv_a", "acc_a", true);
    let ctx_parsed: DeskSalesContextResponse =
        serde_json::from_str(&ctx_json).unwrap_or_else(|e| panic!("parse ctx failed: {e}"));
    let seq = harness.sales_context_req_seq();
    harness.apply_event_for_test(
        &egui_ctx,
        DeskEvent::SalesContextLoaded {
            conv_id: "conv_a".to_string(),
            request_seq: seq,
            principal_user_id: "usr_sale_1".to_string(),
            result: Ok(Box::new(ctx_parsed)),
        },
    );
    assert!(harness.active_sales_context().is_some());

    // Inject 409 QUOTE_CHANGED on OrderDraftMutated -> preserves draft identity & sets reconfirm notice
    harness.set_sales_draft_editing_id_for_test(Some("orddraft_001"));
    harness.apply_event_for_test(
        &egui_ctx,
        DeskEvent::OrderDraftMutated {
            conv_id: "conv_a".to_string(),
            draft_id: "orddraft_001".to_string(),
            request_seq: 1,
            principal_user_id: "usr_sale_1".to_string(),
            action: "confirm".to_string(),
            idempotent_replay: false,
            result: Err(DeskSalesErrorDetail {
                http_status: 409,
                code: "QUOTE_CHANGED".to_string(),
                message: "Giá kho đã thay đổi từ 14.500.000đ sang 15.100.000đ.".to_string(),
                requires_reconfirmation: true,
                old_price_vnd: Some(14_500_000),
                current_price_vnd: Some(15_100_000),
                current_item_version: Some("iver_2".to_string()),
            }),
        },
    );
    assert_eq!(harness.sales_draft_editing_id(), Some("orddraft_001"));
    assert!(harness
        .sales_reconfirm_notice()
        .is_some_and(|n| n.code == "QUOTE_CHANGED" && n.requires_reconfirmation));

    // Render headless egui catalog + Phase 15 sales panel for a send-enabled Sale
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(340.0, 1400.0));
    let mut out = egui_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_catalog_for_test(ui),
    );
    out.textures_delta.clear();
    let texts: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    let joined = texts.join("\n");
    assert!(joined.contains("Đơn nháp cục bộ (Chưa kết nối ngoài)"), "missing local-only header: {joined}");
    assert!(joined.contains("LOCAL_ONLY_NO_CONNECTOR"), "missing local-only remote_sync_status: {joined}");
    assert!(joined.contains("Cần xác nhận lại giá kho"), "missing reconfirmation warning: {joined}");
    assert!(joined.contains("CL-ORD-9001"), "missing verified warranty record: {joined}");
    assert!(joined.contains("Showroom HN"), "missing internal appointment: {joined}");

    // Render for a read-only Sale (send=false) -> shows permission restriction banner
    harness.set_current_user_for_test(Some(make_sale_user("usr_sale_ro", false)));
    let mut out_ro = egui_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_catalog_for_test(ui),
    );
    out_ro.textures_delta.clear();
    let ro_joined: String = out_ro
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        ro_joined.contains("chỉ có quyền xem"),
        "expected read-only permission notice for send=false Sale: {ro_joined}"
    );

    // 401 AuthDenied clears sales context and session state
    harness.apply_event_for_test(
        &egui_ctx,
        DeskEvent::AuthDenied {
            status: 401,
            detail: "Token bị thu hồi".to_string(),
            revoked: true,
        },
    );
    assert!(harness.active_sales_context().is_none());
    assert!(harness.sales_draft_editing_id().is_none());
}

#[test]
fn phase15_create_mutation_lock_clears_on_success_for_draft_and_appointment() {
    let egui_ctx = egui::Context::default();
    let conv_a = active_thread("conv_a", "acc_a");
    let mut harness = DeskNativeZaloTestHarness::new(vec![conv_a.clone()], Vec::new());
    harness.set_current_user_for_test(Some(make_sale_user("usr_sale_1", true)));
    harness.set_active_conv_and_messages(conv_a, Vec::new());

    // 1. Draft create lock acquired under "draft_create:conv_a" MUST clear when OrderDraftMutated(action="create") arrives with non-empty draft_id
    assert!(harness.begin_sales_mutation_for_test("draft_create:conv_a"));
    assert!(harness.is_sales_mutation_in_flight_for_test("draft_create:conv_a"));

    let created_draft = DeskSalesOrderDraft {
        id: "orddraft_1".to_string(),
        conversation_id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        sku: "CL-T14-G3".to_string(),
        status: "DRAFT".to_string(),
        version: 1,
        ..DeskSalesOrderDraft::default()
    };
    harness.apply_event_for_test(
        &egui_ctx,
        DeskEvent::OrderDraftMutated {
            conv_id: "conv_a".to_string(),
            draft_id: "orddraft_1".to_string(),
            request_seq: 1,
            principal_user_id: "usr_sale_1".to_string(),
            action: "create".to_string(),
            idempotent_replay: false,
            result: Ok(Box::new(created_draft)),
        },
    );
    assert!(
        !harness.is_sales_mutation_in_flight_for_test("draft_create:conv_a"),
        "draft_create lock leaked after successful create"
    );
    assert!(
        harness.begin_sales_mutation_for_test("draft_create:conv_a"),
        "subsequent draft create must be allowed after first create settles"
    );

    // 2. Appointment create lock acquired under "appt_create:conv_a" MUST clear when AppointmentMutated(action="create") arrives with non-empty appointment_id
    assert!(harness.begin_sales_mutation_for_test("appt_create:conv_a"));
    assert!(harness.is_sales_mutation_in_flight_for_test("appt_create:conv_a"));

    let created_appt = DeskSalesAppointment {
        id: "appt_1".to_string(),
        conversation_id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        location: "Showroom HN".to_string(),
        status: "SCHEDULED".to_string(),
        version: 1,
        ..DeskSalesAppointment::default()
    };
    harness.apply_event_for_test(
        &egui_ctx,
        DeskEvent::AppointmentMutated {
            conv_id: "conv_a".to_string(),
            appointment_id: "appt_1".to_string(),
            request_seq: 2,
            principal_user_id: "usr_sale_1".to_string(),
            action: "create".to_string(),
            result: Ok(Box::new(created_appt)),
        },
    );
    assert!(
        !harness.is_sales_mutation_in_flight_for_test("appt_create:conv_a"),
        "appt_create lock leaked after successful create"
    );
    assert!(
        harness.begin_sales_mutation_for_test("appt_create:conv_a"),
        "subsequent appointment create must be allowed after first create settles"
    );
}

#[test]
fn deposit_validation_and_create_key_are_explicit() {
    use zalo_rust::citilap_bridge::checked_draft_deposit;
    for invalid in ["-1", "abc", "1.23", "1,000.000", "2 000 001", "999999999999999999999"] {
        assert_eq!(checked_draft_deposit(invalid, 1_000_000, 2), None);
    }
    assert_eq!(checked_draft_deposit("", 1_000_000, 2), Some(0));
    assert_eq!(checked_draft_deposit("2.000.000", 1_000_000, 2), Some(2_000_000));
    let request = DeskOrderDraftCreateRequest {
        idempotency_key: "desk_order_test_1".into(),
        ..Default::default()
    };
    assert_eq!(build_create_order_draft_body(&request)["idempotency_key"], "desk_order_test_1");
}

#[test]
fn order_editor_resets_on_switch_and_preserves_internal_note() {
    let a = active_thread("a", "one");
    let b = active_thread("b", "two");
    let mut h = DeskNativeZaloTestHarness::new(vec![a.clone(), b], Vec::new());
    h.set_active_conv_and_messages(a, Vec::new());
    h.set_note_input_for_test("private A");
    h.set_sales_draft_editing_id_for_test(Some("draft_a"));
    h.select_thread("a");
    assert_eq!(h.sales_draft_editing_id(), Some("draft_a"));
    h.select_thread("b");
    assert!(h.sales_draft_editing_id().is_none());
    assert_eq!(h.note_input_for_test(), "");
    assert_eq!(h.note_draft_for_test("a"), Some("private A"));
}

#[test]
fn catalog_changes_create_key_only_for_a_different_sku() {
    let mut h = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    assert!(h.pick_order_sku_for_test("CL-A", "CL-A"));
    assert!(!h.pick_order_sku_for_test("CL-A", "CL-B"));

    h.set_active_conv_and_messages(active_thread("conv_a", "acc_a"), Vec::new());
    assert!(h.begin_sales_mutation_for_test("draft_create:conv_a"));
    assert!(h.pick_order_sku_for_test("CL-A", "CL-B"));
    assert!(h.is_sales_mutation_in_flight_for_test("draft_create:conv_a"));
}
