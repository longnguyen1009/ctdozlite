use eframe::egui::{self, Event, Pos2};
use zalo_rust::citilap_bridge::{DeskBootstrap, DeskRuntimeMode};
use zalo_rust::citilap_bridge::{DeskCurrentUser, DeskSalesAppointment, DeskThread};
use zalo_rust::gui::DeskRuntimeModeTestHarness;

fn bootstrap(master: Option<bool>) -> DeskBootstrap {
    DeskBootstrap {
        ok: true,
        host_authorized: true,
        current_user: master.map(|is_master_token| DeskCurrentUser {
            role: "ADMIN".into(),
            is_master_token,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn toolbar(
    h: &mut DeskRuntimeModeTestHarness,
    ctx: &egui::Context,
    events: Vec<Event>,
) -> std::collections::HashMap<String, Pos2> {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(1800., 900.),
        )),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(raw, |ui| h.render_full_headless(ui, true, "Synthetic"));
    output.textures_delta.clear();
    output
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.visual_bounding_rect().center(),
            )),
            _ => None,
        })
        .collect()
}

fn click(h: &mut DeskRuntimeModeTestHarness, ctx: &egui::Context, label: &str) {
    let pos = toolbar(h, ctx, vec![])[label];
    for pressed in [true, false] {
        toolbar(
            h,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}

#[test]
fn native_toolbar_requires_host_master_even_when_host_authorized() {
    for (mode, master) in [
        (DeskRuntimeMode::Host, None),
        (DeskRuntimeMode::Host, Some(false)),
        (DeskRuntimeMode::Client, Some(true)),
    ] {
        let (mut h, _rx) = DeskRuntimeModeTestHarness::new(Default::default(), mode);
        h.apply_bootstrap(bootstrap(master));
        let labels = toolbar(&mut h, &egui::Context::default(), vec![]);
        for label in ["Zalo gốc", "Đăng nhập Zalo", "Đồng bộ ĐT"] {
            assert!(!labels.contains_key(label));
        }
        assert!(!h.mode_is_zalo_native());
        assert!(!h.take_phone_sync_for_test());
    }
}

#[test]
fn host_master_toolbar_rechecks_queued_sync_and_exits_native_on_revocation() {
    let (mut h, _rx) = DeskRuntimeModeTestHarness::new(Default::default(), DeskRuntimeMode::Host);
    let ctx = egui::Context::default();
    h.apply_bootstrap(bootstrap(Some(true)));
    click(&mut h, &ctx, "Đồng bộ ĐT");
    assert!(h.take_phone_sync_for_test());
    click(&mut h, &ctx, "Đồng bộ ĐT");
    h.apply_bootstrap(bootstrap(Some(false)));
    assert!(!h.take_phone_sync_for_test());
    h.apply_bootstrap(bootstrap(Some(true)));
    click(&mut h, &ctx, "Zalo gốc");
    assert!(h.mode_is_zalo_native());
    h.revoke_for_test();
    let labels = toolbar(&mut h, &ctx, vec![]);
    assert!(!h.mode_is_zalo_native());
    assert!(!labels.contains_key("Zalo gốc"));
    assert!(!labels.contains_key("Đồng bộ ĐT"));
}

#[test]
fn managed_call_target_rejects_missing_grant_and_readonly_connection() {
    use zalo_rust::citilap_bridge::{DeskConnectionInfo, DeskZaloCallBlockReason};
    use zalo_rust::gui::DeskNativeZaloTestHarness;
    let conn = DeskConnectionInfo {
        id: "z".into(),
        account_id: Some("a".into()),
        connector_type: "zalo_personal".into(),
        external_id: Some("888001".into()),
        perm_level: "readonly".into(),
        label: "Test".into(),
        enabled: true,
        status: "CONNECTED".into(),
    };
    let mut harness = DeskNativeZaloTestHarness::new(vec![], vec![conn]);
    let mut thread = DeskThread {
        id: "managed".into(),
        account_id: "a".into(),
        channel_type: "ZALO".into(),
        external_thread_id: "zalo:z:123".into(),
        ..Default::default()
    };
    thread.capabilities.call = true;
    harness.set_active_conv_and_messages(thread, vec![]);
    assert_eq!(
        harness.selected_call_target_for_test(),
        Err(DeskZaloCallBlockReason::CallPermissionDenied)
    );
    harness.set_current_user_for_test(Some(DeskCurrentUser {
        is_master_token: true,
        ..Default::default()
    }));
    assert_eq!(
        harness.selected_call_target_for_test(),
        Err(DeskZaloCallBlockReason::CallPermissionDenied)
    );
    assert_eq!(harness.pending_zalo_actions_len(), 0);
}

#[test]
fn calls_require_explicit_grants_and_matching_scope() {
    let mut user = DeskCurrentUser::default();
    let mut thread = DeskThread {
        id: "managed".into(),
        account_id: "a".into(),
        ..Default::default()
    };
    assert!(!user.permits_host_call(&thread));
    user.account_scope_mode = "EXPLICIT".into();
    user.allowed_account_ids = vec!["a".into()];
    user.permissions.insert("view".into(), true);
    assert!(!user.permits_host_call(&thread));
    user.permissions.insert("send".into(), true);
    assert!(!user.permits_host_call(&thread));
    thread.capabilities.call = true;
    assert!(user.permits_host_call(&thread));
    thread.account_id = "b".into();
    assert!(!user.permits_host_call(&thread));
    user.account_scope_mode = "LEGACY_UNRESTRICTED".into();
    assert!(user.permits_host_call(&thread));
    thread.id = "native_zalo:123:456".into();
    assert!(!user.permits_host_call(&thread));
    user.is_master_token = true;
    assert!(user.permits_host_call(&thread));
}

#[test]
fn scheduled_internal_reminders_use_vietnam_time() {
    let mut a = DeskSalesAppointment {
        scheduled_at: "2026-12-27T07:00:00Z".into(),
        status: "SCHEDULED".into(),
        internal_only: true,
        ..Default::default()
    };
    let due = chrono::DateTime::parse_from_rfc3339(&a.scheduled_at)
        .unwrap()
        .timestamp();
    assert_eq!(a.vietnam_time(), "27/12/2026 14:00 (VN)");
    assert_eq!(
        DeskSalesAppointment::parse_input("2026-12-27T14:00").as_deref(),
        Some("2026-12-27T14:00:00+07:00")
    );
    assert_eq!(
        DeskSalesAppointment::parse_input(&a.scheduled_at).unwrap(),
        a.scheduled_at
    );
    assert!(DeskSalesAppointment::parse_input("bad").is_none());
    assert!(a.local_reminder(due - 1801).is_none());
    assert_eq!(a.local_reminder(due - 1800).unwrap(), "Còn 30 phút");
    assert_eq!(a.local_reminder(due).unwrap(), "Đến giờ hẹn");
    assert_eq!(a.local_reminder(due + 60).unwrap(), "Quá hẹn 1 phút");
    assert!(a.local_reminder(due + 86401).is_none());
    a.internal_only = false;
    assert!(a.local_reminder(due).is_none());
    a.internal_only = true;
    for status in ["COMPLETED", "CANCELLED"] {
        a.status = status.into();
        assert!(a.local_reminder(due).is_none());
    }
}
