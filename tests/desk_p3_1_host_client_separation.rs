use std::collections::HashMap;

use zalo_rust::citilap_bridge::{
    build_host_status_overview, default_bridge_url_hint, load_persisted_desk_settings_from_path,
    resolve_desk_runtime_mode, BridgeConfig, DeskAccount, DeskBootstrap, DeskCmd,
    DeskConnectionInfo, DeskCurrentUser, DeskMessage, DeskRuntimeMode, DeskSendBlockReason,
    DeskThread, DeskZaloPushMessage, HostStatusInput, LoadedDeskSettings,
    NativeZaloSnapshot, CLIENT_BRIDGE_URL_HINT,
};
use zalo_rust::gui::DeskRuntimeModeTestHarness;
use zalo_rust::single_instance;

fn s(v: &str) -> String {
    v.to_string()
}

fn collect_rendered_text(full_output: &mut eframe::egui::FullOutput) -> Vec<String> {
    full_output.textures_delta.clear();
    let mut out = Vec::new();
    fn visit(shape: &eframe::egui::epaint::Shape, out: &mut Vec<String>) {
        match shape {
            eframe::egui::epaint::Shape::Text(t) => {
                let txt = t.galley.text().trim();
                if !txt.is_empty() {
                    out.push(txt.to_string());
                }
            }
            eframe::egui::epaint::Shape::Vec(v) => {
                for item in v {
                    visit(item, out);
                }
            }
            _ => {}
        }
    }
    for clipped in &full_output.shapes {
        visit(&clipped.shape, &mut out);
    }
    out
}

fn sample_sale_user() -> DeskCurrentUser {
    DeskCurrentUser {
        user_id: "usr_sale_1".to_string(),
        username: "sale_a".to_string(),
        display_name: "Sale A".to_string(),
        role: "SALE".to_string(),
        is_master_token: false,
        availability_status: "ONLINE".to_string(),
        allowed_account_ids: vec!["acc_zalo_901122".to_string()],
        permissions: HashMap::from([
            ("view".to_string(), true),
            ("send".to_string(), true),
            ("admin".to_string(), false),
            ("assign".to_string(), false),
        ]),
        ..Default::default()
    }
}

fn sample_bridge_thread(send_text: bool, block_reason: &str) -> DeskThread {
    let mut t = DeskThread {
        id: "conv_p31_1".to_string(),
        account_id: "acc_zalo_901122".to_string(),
        account_name: "Zalo Long".to_string(),
        channel_type: "ZALO".to_string(),
        channel_short: "Zalo".to_string(),
        peer_kind: "PERSON".to_string(),
        customer_name: "Anh Minh".to_string(),
        context_version: Some(1),
        handoff_version: Some(1),
        ..Default::default()
    };
    t.capabilities.send_text = send_text;
    t.capabilities.send_media = send_text;
    let _ = block_reason;
    t
}

#[test]
fn resolve_runtime_mode_priority_matrix_and_fail_closed_conflicts() {
    // 1. Binary defaults: citilap-desk -> Client, ctdozlite -> Host
    assert_eq!(
        resolve_desk_runtime_mode(&[], None, false, None, Some("C:\\Apps\\citilap-desk.exe")),
        Ok(DeskRuntimeMode::Client)
    );
    assert_eq!(
        resolve_desk_runtime_mode(&[], None, false, None, Some("C:\\Apps\\ctdozlite.exe")),
        Ok(DeskRuntimeMode::Host)
    );

    // 2. Persisted mode overrides binary default
    assert_eq!(
        resolve_desk_runtime_mode(
            &[],
            None,
            false,
            Some(DeskRuntimeMode::Host),
            Some("citilap-desk.exe")
        ),
        Ok(DeskRuntimeMode::Host)
    );
    assert_eq!(
        resolve_desk_runtime_mode(
            &[],
            None,
            false,
            Some(DeskRuntimeMode::Client),
            Some("ctdozlite.exe")
        ),
        Ok(DeskRuntimeMode::Client)
    );

    // 3. Env CITILAP_DESK_MODE overrides persisted mode; invalid value fails closed
    assert_eq!(
        resolve_desk_runtime_mode(
            &[],
            Some("client"),
            false,
            Some(DeskRuntimeMode::Host),
            Some("ctdozlite.exe")
        ),
        Ok(DeskRuntimeMode::Client)
    );
    assert_eq!(
        resolve_desk_runtime_mode(
            &[],
            Some("host"),
            false,
            Some(DeskRuntimeMode::Client),
            Some("citilap-desk.exe")
        ),
        Ok(DeskRuntimeMode::Host)
    );
    assert!(resolve_desk_runtime_mode(
        &[],
        Some("superadmin"),
        false,
        None,
        Some("citilap-desk.exe")
    )
    .is_err());

    // 4. Traditional Host-only flags promote to Host when --client is not set
    for flag in [
        vec![s("--api-only")],
        vec![s("--api-port"), s("17890")],
        vec![s("--qr")],
        vec![s("--tui")],
        vec![s("--mcp")],
        vec![s("--agent")],
        vec![s("--tg-bridge")],
        vec![s("--phone"), s("0901234567")],
    ] {
        assert_eq!(
            resolve_desk_runtime_mode(&flag, None, false, None, Some("citilap-desk.exe")),
            Ok(DeskRuntimeMode::Host),
            "expected Host for {flag:?}"
        );
    }
    assert_eq!(
        resolve_desk_runtime_mode(&[], None, true, None, Some("citilap-desk.exe")),
        Ok(DeskRuntimeMode::Host)
    );

    // 5. Explicit --mode client / --client combined with ANY Host-only flag or managed UIN MUST fail closed
    for conflict in [
        (vec![s("--mode"), s("client"), s("--api-port"), s("17890")], false),
        (vec![s("--client"), s("--api-only")], false),
        (vec![s("--mode=client"), s("--qr")], false),
        (vec![s("--client"), s("--tui")], false),
        (vec![s("--client"), s("--mcp")], false),
        (vec![s("--client"), s("--agent")], false),
        (vec![s("--client"), s("--tg-bridge")], false),
        (vec![s("--client"), s("--phone=0901234567")], false),
        (vec![s("--client"), s("--logout")], false),
        (vec![s("--mode=client"), s("--logout")], false),
        (vec![s("--mode"), s("client")], true),
        (vec![s("--client"), s("--host")], false),
    ] {
        assert!(
            resolve_desk_runtime_mode(&conflict.0, None, conflict.1, None, Some("citilap-desk.exe"))
                .is_err(),
            "expected fail-closed error for {conflict:?}"
        );
    }
    let logout_err = resolve_desk_runtime_mode(
        &[s("--client"), s("--logout")],
        None,
        false,
        None,
        Some("citilap-desk.exe"),
    )
    .expect_err("expected fail-closed error for --client --logout");
    assert!(logout_err.contains("--logout"), "err={logout_err}");

    // 6. Localhost URL + master token + legacy session.json on disk MUST NOT auto-promote citilap-desk to Host
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("session.json"), r#"{"login":{"uin":"901122"}}"#)
        .expect("write fake session");
    let cfg_path = dir.path().join("citilap_desk_config.json");
    std::fs::write(
        &cfg_path,
        r#"{"base_url":"http://127.0.0.1:8080","api_token":"master-secret","sender_name":"Owner"}"#,
    )
    .expect("write legacy config");
    let loaded = load_persisted_desk_settings_from_path(
        &cfg_path,
        "http://127.0.0.1:8080",
        "master-secret",
    );
    assert_eq!(loaded.desk_mode, None);
    assert_eq!(
        resolve_desk_runtime_mode(&[], None, false, loaded.desk_mode, Some("citilap-desk.exe")),
        Ok(DeskRuntimeMode::Client)
    );
}

#[test]
fn clean_client_creates_no_zalo_files_and_emits_zero_native_commands() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg_path = dir.path().join("citilap_desk_config.json");
    let loaded = load_persisted_desk_settings_from_path(&cfg_path, "", "");
    let (mut harness, cmd_rx) = DeskRuntimeModeTestHarness::new(loaded, DeskRuntimeMode::Client);

    assert_eq!(harness.runtime_mode(), DeskRuntimeMode::Client);
    assert_eq!(harness.base_url(), "");
    assert!(harness.should_show_client_login_screen());
    assert!(!harness.has_zalo_push_queue());
    assert!(!harness.zalo_push_queue_root_is_some());

    // Even if someone tries to inject a logged-in native snapshot and trigger all native paths:
    harness.set_connected_and_bootstrap(true, true);
    let mut snap = NativeZaloSnapshot::default();
    snap.logged_in = true;
    snap.user_uin = "901122".to_string();
    snap.user_name = "Long Citilap".to_string();
    snap.threads.push(zalo_rust::chat::Thread {
        id: "778899".to_string(),
        name: "Khach Native".to_string(),
        ..Default::default()
    });
    harness.sync_native(snap);
    let push_msg: DeskZaloPushMessage = serde_json::from_str(
        r#"{"threadId":"778899","msgId":"m1","text":"hi"}"#,
    )
    .expect("push msg");
    harness.enqueue_push_for_test("901122", push_msg);
    let ctx = eframe::egui::Context::default();
    harness.try_trigger_all_native_paths(&ctx, "native_zalo:901122:778899");

    // Zero native threads injected, zero push queue opened, zero native commands emitted
    assert!(harness.threads().is_empty());
    assert!(!harness.has_zalo_push_queue());
    for cmd in cmd_rx.try_iter() {
        assert!(
            !matches!(
                cmd,
                DeskCmd::AutoBindZalo { .. }
                    | DeskCmd::PushZaloEvents { .. }
                    | DeskCmd::EnsureZaloThread { .. }
                    | DeskCmd::PollZaloOutboundRelay { .. }
                    | DeskCmd::CompleteZaloOutboundRelay { .. }
            ),
            "Client mode must never emit native Host command: {cmd:?}"
        );
    }

    // L2: Ambient CITILAP_BRIDGE_TOKEN without explicit CITILAP_BRIDGE_URL must be cleared on clean Client
    let loaded_ambient = load_persisted_desk_settings_from_path(&cfg_path, "", "ambient-master-token");
    assert!(loaded_ambient.token_from_ambient);
    let (clean_ambient_client, _rx_amb) =
        DeskRuntimeModeTestHarness::new(loaded_ambient, DeskRuntimeMode::Client);
    assert_eq!(clean_ambient_client.base_url(), "");
    assert!(!clean_ambient_client.has_api_token());
    assert!(!clean_ambient_client.token_from_ambient());
    assert!(clean_ambient_client.should_show_client_login_screen());

    // Verify clean directory has zero Zalo artifacts
    assert!(!dir.path().join("session.json").exists());
    assert!(!dir.path().join("threads_cache.json").exists());
    assert!(!dir.path().join("accounts").exists());
    assert!(!dir.path().join("desk_zalo_push_queue").exists());
}

#[test]
fn client_works_without_native_zalo_and_blocks_send_cleanly_when_host_is_off() {
    let loaded = LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: "https://desk.shop.local".to_string(),
            api_token: "sale-session-token".to_string(),
        },
        sender_name: "Sale A".to_string(),
        has_explicit_base_url: true,
        ..Default::default()
    };
    let (mut harness, _cmd_rx) = DeskRuntimeModeTestHarness::new(loaded, DeskRuntimeMode::Client);

    // Connected with Host ON (send_text = true) -> Client can view and send via Bridge without native_zalo.logged_in
    harness.apply_bootstrap(DeskBootstrap {
        ok: true,
        current_user: Some(sample_sale_user()),
        host_authorized: false,
        server_role: "SALE".to_string(),
        accounts: vec![DeskAccount {
            id: "acc_zalo_901122".to_string(),
            name: "Zalo Long".to_string(),
            status: "ACTIVE".to_string(),
            stop_flag: false,
        }],
        connections: vec![DeskConnectionInfo {
            id: "conn_ctdo_901122".to_string(),
            connector_type: "zalo_ctdozlite".to_string(),
            label: "Long Citilap".to_string(),
            account_id: Some("acc_zalo_901122".to_string()),
            external_id: Some("901122".to_string()),
            perm_level: "full".to_string(),
            enabled: true,
            status: "CONNECTED".to_string(),
        }],
        ..Default::default()
    });
    harness.set_bridge_threads(vec![sample_bridge_thread(true, "")]);
    harness.select_thread("conv_p31_1");
    let mut msg = DeskMessage::default();
    msg.id = "msg_1".to_string();
    harness.set_active_messages(vec![msg]);
    harness.set_draft_text("conv_p31_1", "Da chao anh a");
    assert!(harness.check_send_message("conv_p31_1").is_ok());

    // Now Host turns OFF (connection disabled, send_text = false with clear block reason)
    harness.set_bridge_threads(vec![sample_bridge_thread(
        false,
        "Kênh Zalo đang tạm ngừng gửi (Host đang tắt).",
    )]);
    harness.select_thread("conv_p31_1");
    assert_eq!(harness.threads().len(), 1);
    let send_err = harness.check_send_message("conv_p31_1");
    assert!(
        matches!(send_err, Err(DeskSendBlockReason::CapabilityDisabled(_))),
        "expected CapabilityDisabled when Host is off, got {send_err:?}"
    );
}

#[test]
fn client_headless_ui_hides_native_zalo_localhost_and_admin_controls() {
    // 1. Unconfigured Client shows Sale login screen with neutral HTTPS hint
    assert_eq!(
        default_bridge_url_hint(DeskRuntimeMode::Client),
        CLIENT_BRIDGE_URL_HINT
    );
    let (mut unconf, _rx1) =
        DeskRuntimeModeTestHarness::new(LoadedDeskSettings::default(), DeskRuntimeMode::Client);
    let ctx1 = eframe::egui::Context::default();
    let raw1 = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1400.0, 900.0),
        )),
        ..Default::default()
    };
    let mut out1 = ctx1.run_ui(raw1, |ui| {
        unconf.render_full_headless(ui, false, "");
    });
    let texts1 = collect_rendered_text(&mut out1).join("\n");
    assert!(texts1.contains("Kết nối máy chủ & Đăng nhập Sale"), "texts={texts1}");
    assert!(texts1.contains("Chưa cấu hình máy chủ"), "expected neutral unconfigured status: {texts1}");
    assert!(!texts1.contains("Bridge: URL không an toàn"), "must not show red invalid URL badge when empty: {texts1}");
    assert!(texts1.contains("Token phiên Sale"), "texts={texts1}");
    assert!(!texts1.contains("127.0.0.1:8080"), "must hide localhost hint: {texts1}");
    assert!(!texts1.contains("ADMIN_API_TOKEN"), "must hide admin token label: {texts1}");
    assert!(!texts1.contains("Zalo gốc"), "must hide Zalo gốc: {texts1}");
    assert!(!texts1.contains("Đăng nhập Zalo"), "must hide Đăng nhập Zalo: {texts1}");
    assert!(!texts1.contains("Đồng bộ ĐT"), "must hide Đồng bộ ĐT: {texts1}");
    assert!(!texts1.contains("Tìm SĐT"), "must hide Tìm SĐT: {texts1}");
    assert!(!texts1.contains("Web Auto"), "must hide admin Web Auto: {texts1}");
    assert!(!unconf.mode_is_zalo_native());

    // L1: render_workspace must NOT start background Bridge worker while on unconfigured Client login screen
    let mut started_handle = false;
    let mut out_ws = ctx1.run_ui(
        eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1400.0, 900.0),
            )),
            ..Default::default()
        },
        |ui| {
            started_handle = unconf.render_workspace_without_handle(ui);
        },
    );
    out_ws.textures_delta.clear();
    assert!(!started_handle, "unconfigured Client login screen must not call ensure_started");

    // 2. Connected Sale Client still hides all native Zalo and admin buttons
    let loaded = LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: "https://desk.shop.local".to_string(),
            api_token: "sale-token".to_string(),
        },
        sender_name: "Sale A".to_string(),
        has_explicit_base_url: true,
        ..Default::default()
    };
    let (mut conn_client, _rx2) = DeskRuntimeModeTestHarness::new(loaded, DeskRuntimeMode::Client);
    conn_client.apply_bootstrap(DeskBootstrap {
        ok: true,
        current_user: Some(sample_sale_user()),
        host_authorized: false,
        server_role: "SALE".to_string(),
        ..Default::default()
    });
    let ctx2 = eframe::egui::Context::default();
    let raw2 = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1400.0, 900.0),
        )),
        ..Default::default()
    };
    let mut out2 = ctx2.run_ui(raw2, |ui| {
        conn_client.render_full_headless(ui, true, "Long Citilap");
    });
    let texts2 = collect_rendered_text(&mut out2).join("\n");
    assert!(texts2.contains("CitiLap Desk Sale"), "{texts2}");
    assert_eq!(DeskRuntimeMode::Host.window_title(), "CitiLap Desk Host");
    assert!(!texts2.contains("Zalo:"), "{texts2}");
    assert!(!texts2.lines().any(|line| line == "Trạng thái"), "{texts2}");
    assert!(!texts2.contains("Zalo gốc"), "must hide Zalo gốc: {texts2}");
    assert!(!texts2.contains("Đăng nhập Zalo"), "must hide Đăng nhập Zalo: {texts2}");
    assert!(!texts2.contains("Đồng bộ ĐT"), "must hide Đồng bộ ĐT: {texts2}");
    assert!(!texts2.contains("Tìm SĐT"), "must hide Tìm SĐT: {texts2}");
    assert!(!texts2.contains("Web Auto"), "must hide Web Auto for non-admin Sale: {texts2}");
    assert!(!conn_client.mode_is_zalo_native());
}

#[test]
fn host_single_instance_lock_wrong_uin_and_three_part_status_overview() {
    // 1. Strict single-instance lock per profile folder
    let prof_a = tempfile::tempdir().expect("prof_a");
    let prof_b = tempfile::tempdir().expect("prof_b");
    let guard_a = match single_instance::acquire_strict(prof_a.path()).expect("lock a") {
        single_instance::Acquired::Primary(g) => g,
        single_instance::Acquired::AlreadyRunning => panic!("first lock must succeed"),
    };
    assert!(guard_a.has_exclusive_lock());
    assert!(matches!(
        single_instance::acquire_strict(prof_a.path()).expect("second lock a"),
        single_instance::Acquired::AlreadyRunning
    ));
    // Different profile directory is independent and succeeds
    let guard_b = match single_instance::acquire_strict(prof_b.path()).expect("lock b") {
        single_instance::Acquired::Primary(g) => g,
        single_instance::Acquired::AlreadyRunning => panic!("profile b lock must succeed"),
    };
    drop(guard_b);
    drop(guard_a);

    // 2. Host 3-part status overview reflects Bridge, per-nick (including WRONG_UIN), and push queue independently
    let mut native = NativeZaloSnapshot::default();
    native.logged_in = true;
    native.user_uin = "999999".to_string();
    native.user_name = "Nick Sai UIN".to_string();
    let conns = vec![
        DeskConnectionInfo {
            id: "conn_ctdo_901122".to_string(),
            connector_type: "zalo_ctdozlite".to_string(),
            label: "Long Citilap".to_string(),
            account_id: Some("acc_zalo_901122".to_string()),
            external_id: Some("901122".to_string()),
            perm_level: "full".to_string(),
            enabled: true,
            status: "CONNECTED".to_string(),
        },
        DeskConnectionInfo {
            id: "conn_ctdo_888888".to_string(),
            connector_type: "zalo_ctdozlite".to_string(),
            label: "Quyet Citilap".to_string(),
            account_id: Some("acc_zalo_888888".to_string()),
            external_id: Some("888888".to_string()),
            perm_level: "full".to_string(),
            enabled: false,
            status: "DISCONNECTED".to_string(),
        },
    ];
    let conflicts = HashMap::from([("999999".to_string(), "Cổng 17890 thuộc Long".to_string())]);
    let overview = build_host_status_overview(&HostStatusInput {
        base_url: "http://127.0.0.1:8080",
        has_token: true,
        connected: true,
        bootstrap_loaded: true,
        stop_all: false,
        native_zalo: &native,
        connections: &conns,
        auto_bind_conflict_errors: &conflicts,
        queue_pending: 3,
        queue_in_flight: 1,
        queue_quarantined: 2,
        queue_auth_paused: true,
        queue_last_error: "HTTP_401",
        queue_retry_scheduled: false,
    });
    assert!(overview.bridge.connected);
    assert_eq!(overview.bridge.label, "Đã kết nối");
    assert_eq!(overview.nicks.len(), 3);
    assert!(overview.nicks[0].is_active_native);
    assert!(overview.nicks[0].status.starts_with("WRONG_UIN"));
    assert_eq!(overview.nicks[1].status, "CONNECTED");
    assert_eq!(overview.nicks[2].status, "OFFLINE");
    assert_eq!(overview.push_queue.pending, 3);
    assert_eq!(overview.push_queue.in_flight, 1);
    assert_eq!(overview.push_queue.quarantined, 2);
    assert!(overview.push_queue.auth_paused);
    assert!(overview.push_queue.retry_label.contains("401/403"));

    // 3. Render Host health window headlessly and verify all 3 independent sections appear even when Bridge health JSON is None
    let loaded = LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: "http://127.0.0.1:8080".to_string(),
            api_token: "host-token".to_string(),
        },
        sender_name: "Host".to_string(),
        has_explicit_base_url: true,
        ..Default::default()
    };
    let (mut host_harness, _rx) = DeskRuntimeModeTestHarness::new(loaded, DeskRuntimeMode::Host);
    host_harness.apply_bootstrap(DeskBootstrap {
        ok: true,
        host_authorized: true,
        server_role: "OWNER".to_string(),
        connections: conns,
        ..Default::default()
    });
    host_harness.sync_native(native);
    host_harness.set_auto_bind_conflict("999999", "Lệch UIN");
    host_harness.set_show_health(true);

    let ctx = eframe::egui::Context::default();
    let raw = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1400.0, 900.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        host_harness.render_full_headless(ui, true, "Nick Sai UIN");
    });
    let texts = collect_rendered_text(&mut out).join("\n");
    assert!(texts.contains("1. Trạng thái kết nối Bridge"), "texts={texts}");
    assert!(texts.contains("2. Tình trạng từng nick Zalo"), "texts={texts}");
    assert!(texts.contains("3. Tình trạng hàng đợi đẩy Zalo"), "texts={texts}");
    assert!(texts.contains("WRONG_UIN"), "texts={texts}");
}
