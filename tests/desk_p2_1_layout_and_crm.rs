use eframe::egui;
use zalo_rust::citilap_bridge::{
    format_verified_source_badge, DeskAccount, DeskAssignmentInfo, DeskBootstrap,
    DeskCapabilities, DeskCmd, DeskEvent, DeskMessage, DeskSavedView, DeskSavedViewFilters,
    DeskSourceRefs, DeskThread,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn make_synthetic_thread(
    id: &str,
    acc_id: &str,
    acc_name: &str,
    assignee: Option<&str>,
) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: format!("Khach {id}"),
        channel_type: "ZALO".to_string(),
        channel_short: "Zalo".to_string(),
        peer_kind: "PERSON".to_string(),
        account_id: acc_id.to_string(),
        account_name: acc_name.to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        capabilities: DeskCapabilities {
            send_text: true,
            quote: true,
            ..Default::default()
        },
        source_refs: DeskSourceRefs {
            verified: true,
            channel_label: "Zalo".to_string(),
            connection_label: Some(acc_name.to_string()),
            account_name: acc_name.to_string(),
            badge_text: format!("Zalo · {acc_name}"),
            ..Default::default()
        },
        assignment: assignee.map(|name| DeskAssignmentInfo {
            assigned_user_id: "usr_sale_1".to_string(),
            assigned_display_name: name.to_string(),
            is_night_shift_queued: false,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn make_synthetic_msg(id: &str, text: &str) -> DeskMessage {
    DeskMessage {
        id: id.to_string(),
        external_msg_id: format!("ext_{id}"),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "u_cust".to_string(),
        sender_name: "Khách Demo".to_string(),
        content_kind: "TEXT".to_string(),
        content_text: text.to_string(),
        created_at_ms: 1_700_000_000_000,
        created_at_vn: "09:15".to_string(),
        ..Default::default()
    }
}

fn find_text_shape_rect(
    output: &egui::FullOutput,
    needle: &str,
) -> Option<(egui::Rect, egui::Rect)> {
    output.shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(t) if t.galley.text().contains(needle) => {
            Some((egui::Rect::from_min_size(t.pos, t.galley.size()), clipped.clip_rect))
        }
        _ => None,
    })
}

#[test]
fn p21_desk_geometry_at_480_880_1280_1600_keeps_input_button_badge_and_messages_unoccluded() {
    let t1 = make_synthetic_thread("conv_p21_1", "acc_ok", "Zalo Long Citilap", Some("Sale Mai"));
    let t2 = make_synthetic_thread("conv_p21_2", "acc_ok", "Zalo Long Citilap", None);
    let mut harness = DeskNativeZaloTestHarness::new(vec![t1.clone(), t2], Vec::new());
    harness.set_accounts_and_stop_all(
        vec![DeskAccount {
            id: "acc_ok".to_string(),
            name: "Zalo Long Citilap".to_string(),
            status: "ACTIVE".to_string(),
            stop_flag: false,
            ..Default::default()
        }],
        false,
    );
    harness.set_active_conv_and_messages(
        t1.clone(),
        vec![
            make_synthetic_msg("m1", "Shop có ThinkPad T14 Gen 4 không ạ?"),
            make_synthetic_msg("m2", "Em cần bản 16GB RAM pin tốt"),
        ],
    );

    let (badge_text, verified) = format_verified_source_badge(&t1);
    assert!(verified);
    assert!(badge_text.contains("Gửi bằng:"));
    assert!(badge_text.contains("Zalo Long Citilap"));

    let height = 760.0_f32;
    for width in [480.0_f32, 880.0_f32, 1280.0_f32, 1600.0_f32] {
        for is_note in [false, true] {
            harness.set_composer_internal_note_mode_for_test(is_note);
            let ctx = egui::Context::default();
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(width, height));
            // Run two passes so egui layout sizes settle cleanly.
            let mut last_out = None;
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(raw, |ui| {
                    harness.render_full_desk_with_zalo_for_test(ui, false, "");
                });
                output.textures_delta.clear();
                last_out = Some(output);
            }
            let output = last_out.expect("rendered frame");
            let (composer_opt, input_opt, btn_opt, badge_opt) =
                harness.last_composer_layout_for_test();
            let composer_r = composer_opt
                .unwrap_or_else(|| panic!("missing composer frame rect at {width} (note={is_note})"));
            let input_r = input_opt
                .unwrap_or_else(|| panic!("missing composer input rect at {width} (note={is_note})"));
            let btn_r = btn_opt
                .unwrap_or_else(|| panic!("missing composer button rect at {width} (note={is_note})"));
            let badge_r = badge_opt
                .unwrap_or_else(|| panic!("missing composer badge rect at {width} (note={is_note})"));

            // Non-collapsed & fully inside viewport bounds (no clipping outside window).
            for (label, r, min_w, min_h) in [
                ("composer", composer_r, 180.0_f32, 60.0_f32),
                ("input", input_r, 80.0_f32, 18.0_f32),
                ("button", btn_r, 50.0_f32, 18.0_f32),
                ("badge", badge_r, 80.0_f32, 10.0_f32),
            ] {
                assert!(
                    r.width() >= min_w && r.height() >= min_h,
                    "{label} collapsed at {width}px (note={is_note}): {r:?}"
                );
                assert!(
                    r.left() >= -1.0
                        && r.right() <= width + 1.0
                        && r.top() >= 0.0
                        && r.bottom() <= height + 1.0,
                    "{label} clipped outside {width}x{height} (note={is_note}): {r:?}"
                );
            }

            // Input box and action button must sit side-by-side without overlapping.
            assert!(
                !input_r
                    .shrink2(egui::vec2(1.0, 1.0))
                    .intersects(btn_r.shrink2(egui::vec2(1.0, 1.0))),
                "input {input_r:?} overlaps button {btn_r:?} at {width}px (note={is_note})"
            );
            // Badge sits below input without covering it.
            assert!(
                badge_r.top() >= input_r.bottom() - 2.0,
                "badge {badge_r:?} overlaps input {input_r:?} at {width}px (note={is_note})"
            );

            // Verify painted text geometry & clipping for mode-specific button/badge and last message.
            if is_note {
                let (save_r, save_clip) = find_text_shape_rect(&output, "Lưu ghi chú")
                    .unwrap_or_else(|| panic!("missing 'Lưu ghi chú' text at {width}px"));
                assert!(
                    save_clip.intersects(save_r) && save_r.right() <= width + 1.0,
                    "'Lưu ghi chú' occluded at {width}px: rect={save_r:?} clip={save_clip:?}"
                );
                assert!(
                    find_text_shape_rect(&output, "Chế độ ghi chú nội bộ").is_some(),
                    "missing internal note safety badge at {width}px"
                );
                assert!(
                    find_text_shape_rect(&output, "Gửi bằng:").is_none(),
                    "'Gửi bằng:' leaked in internal note mode at {width}px"
                );
            } else {
                let (send_r, send_clip) = find_text_shape_rect(&output, "Gửi")
                    .unwrap_or_else(|| panic!("missing 'Gửi' button text at {width}px"));
                assert!(
                    send_clip.intersects(send_r) && send_r.right() <= width + 1.0,
                    "'Gửi' occluded at {width}px: rect={send_r:?} clip={send_clip:?}"
                );
                assert!(
                    find_text_shape_rect(&output, "Gửi bằng:").is_some(),
                    "missing verified source badge at {width}px"
                );
            }

            let (last_msg_r, last_msg_clip) =
                find_text_shape_rect(&output, "Em cần bản 16GB RAM pin tốt")
                    .unwrap_or_else(|| panic!("missing last message bubble at {width}px"));
            assert!(
                last_msg_clip.intersects(last_msg_r)
                    && last_msg_r.bottom() <= composer_r.top() + 2.0,
                "last message {last_msg_r:?} occluded by composer {composer_r:?} at {width}px (note={is_note})"
            );
        }
    }
}

#[test]
fn p21_internal_note_keeps_separate_draft_and_emits_zero_send_message_commands() {
    let t1 = make_synthetic_thread("conv_p21_a", "acc_ok", "Zalo Long Citilap", Some("Sale Mai"));
    let t2 = make_synthetic_thread("conv_p21_b", "acc_ok", "Zalo Long Citilap", None);
    let mut harness = DeskNativeZaloTestHarness::new(vec![t1.clone(), t2.clone()], Vec::new());
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.set_active_conv_and_messages(t1.clone(), vec![make_synthetic_msg("m1", "Xin giá")]);

    harness.set_draft_text(&t1.id, "Dạ ThinkPad T14 giá 18.9 triệu ạ");

    harness.set_composer_internal_note_mode_for_test(true);
    assert!(harness.is_composer_internal_note_mode_for_test());
    harness.set_note_input_for_test("Khách đang so sánh với Dell Latitude");
    assert_eq!(
        harness.note_draft_for_test(&t1.id),
        Some("Khách đang so sánh với Dell Latitude")
    );
    assert_eq!(
        harness.draft_text_for_test(&t1.id),
        "Dạ ThinkPad T14 giá 18.9 triệu ạ"
    );

    harness.select_thread(&t2.id);
    assert_eq!(harness.note_input_for_test(), "");
    harness.select_thread(&t1.id);
    assert_eq!(
        harness.note_input_for_test(),
        "Khách đang so sánh với Dell Latitude"
    );
    assert_eq!(
        harness.draft_text_for_test(&t1.id),
        "Dạ ThinkPad T14 giá 18.9 triệu ạ"
    );

    assert!(harness.submit_internal_note_for_test());
    let mut saw_add_note = false;
    let mut saw_send_msg = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::AddNote {
                conv_id,
                note_text,
                ..
            } => {
                assert_eq!(conv_id, t1.id);
                assert_eq!(note_text, "Khách đang so sánh với Dell Latitude");
                saw_add_note = true;
            }
            DeskCmd::SendMessage { .. } => {
                saw_send_msg = true;
            }
            _ => {}
        }
    }
    assert!(saw_add_note, "Expected DeskCmd::AddNote when saving internal note");
    assert!(!saw_send_msg, "Saving internal note must NEVER emit DeskCmd::SendMessage");
    assert_eq!(
        harness.draft_text_for_test(&t1.id),
        "Dạ ThinkPad T14 giá 18.9 triệu ạ"
    );
}

#[test]
fn p21_account_filter_drops_only_after_successful_load_including_empty_permissions() {
    let t1 = make_synthetic_thread("conv_ok", "acc_ok", "Zalo Long Citilap", None);
    let mut harness = DeskNativeZaloTestHarness::new(vec![t1], Vec::new());
    let ctx = egui::Context::default();

    // 1) Before authorized accounts are loaded, active filter and saved-view filter are NOT dropped early.
    harness.set_account_filter_for_test("acc_old");
    assert!(!harness.sanitize_filters_for_test());
    assert_eq!(harness.account_filter_for_test(), "acc_old");

    let saved_old = DeskSavedView {
        id: "sv_old".to_string(),
        name: "Tài khoản cũ".to_string(),
        filters: DeskSavedViewFilters {
            channel: "ZALO".to_string(),
            account_id: "acc_old".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };
    harness.apply_saved_view_for_test(&saved_old);
    assert_eq!(harness.account_filter_for_test(), "acc_old");

    // 2) Failed bootstrap (ok = false) must NOT drop account_filter prematurely.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: false,
            accounts: Vec::new(),
            ..Default::default()
        }),
    );
    assert_eq!(harness.account_filter_for_test(), "acc_old");

    // 3) Successful bootstrap with EMPTY authorized accounts list MUST drop stale account_filter!
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            accounts: Vec::new(),
            ..Default::default()
        }),
    );
    assert_eq!(harness.account_filter_for_test(), "");

    // Applying a saved view while confirmed-empty authorized list is loaded also drops account_id.
    harness.apply_saved_view_for_test(&saved_old);
    assert_eq!(harness.account_filter_for_test(), "");

    // 4) Non-empty authorized list keeps authorized account and drops revoked account.
    harness.set_accounts_and_stop_all(
        vec![DeskAccount {
            id: "acc_ok".to_string(),
            name: "Zalo Long Citilap".to_string(),
            status: "ACTIVE".to_string(),
            stop_flag: false,
            ..Default::default()
        }],
        false,
    );
    let saved_ok = DeskSavedView {
        id: "sv_ok".to_string(),
        name: "Tài khoản hợp lệ".to_string(),
        filters: DeskSavedViewFilters {
            channel: "ZALO".to_string(),
            account_id: "acc_ok".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };
    harness.apply_saved_view_for_test(&saved_ok);
    assert_eq!(harness.account_filter_for_test(), "acc_ok");

    harness.apply_saved_view_for_test(&saved_old);
    assert_eq!(harness.account_filter_for_test(), "");
}

#[test]
fn desk_p1_fold_crm_and_resume_narrow_chat_without_resetting_draft() {
    use zalo_rust::citilap_bridge::DeskRuntimeMode;
    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        let mut elapsed = [0_u128; 5];
        for sample in &mut elapsed {
            *sample = docs77_navigation(mode);
        }
        elapsed.sort_unstable();
        println!("docs77 {mode:?} five synthetic clicks, microseconds {elapsed:?}, median {}", elapsed[2]);
    }
}

fn docs77_navigation(mode: zalo_rust::citilap_bridge::DeskRuntimeMode) -> u128 {
    let (mut desk, _rx) = docs77_fixture(mode);
    let ctx = egui::Context::default();
    let mut frame = |width: f32, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 860.0))),
            events,
            ..Default::default()
        }, |ui| desk.render_full_desk_with_zalo_for_test(ui, false, ""));
        output.textures_delta.clear();
        output
    };
    let mut click = |width: f32, label: &str| {
        frame(width, vec![]);
        let before = frame(width, vec![]);
        let (rect, clip) = find_text_shape_rect(&before, label)
            .unwrap_or_else(|| panic!("missing {label} at {width}"));
        let pos = rect.center();
        assert!(clip.contains(pos), "{label} clipped {rect:?} {clip:?}");
        for pressed in [true, false] {
            frame(width, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        frame(width, vec![]);
        frame(width, vec![])
    };
    let start = std::time::Instant::now();
    let folded = click(1280., "Thu CRM");
    assert!(find_text_shape_rect(&folded, "CRM & Đơn").is_none());
    assert!(find_text_shape_rect(&folded, "Hàng đợi").is_none());
    let opened = click(1600., "Mở CRM");
    assert!(find_text_shape_rect(&opened, "CRM & Đơn").is_some());
    let list = click(480., "‹ Hội thoại");
    assert!(find_text_shape_rect(&list, "Bộ lọc").is_some());
    let chat = click(480., "Trở lại chat");
    assert!(find_text_shape_rect(&chat, "Fixture 77").is_some());
    let drawer = click(880., "CRM · Kho · Ảnh");
    let elapsed = start.elapsed().as_micros();
    let (tab, clip) = find_text_shape_rect(&drawer, "CRM & Đơn").expect("open CRM at 880");
    assert!(clip.contains(tab.center()));
    assert_eq!(desk.draft_text_for_test("demo_1"), "Nháp chat 77");
    assert_eq!(desk.note_input_for_test(), "Ghi chú 77");
    assert_eq!(desk.selected_conv_id(), Some("demo_1"));
    elapsed
}

#[test]
fn quick_queue_and_individual_filters_keep_search_and_draft() {
    let row = make_synthetic_thread("quick", "demo", "Demo", None);
    let mut desk = DeskNativeZaloTestHarness::new(vec![row.clone()], vec![]);
    let commands = desk.attach_mock_cmd_channel();
    desk.set_connected_and_bootstrap(true, true);
    desk.set_accounts_and_stop_all(vec![DeskAccount {
        id: "demo".into(), name: "Demo".into(), ..Default::default()
    }], false);
    desk.set_active_conv_and_messages(row, vec![]);
    desk.set_draft_text("quick", "Giữ nháp");
    desk.apply_saved_view_for_test(&DeskSavedView {
        filters: DeskSavedViewFilters {
            account_id: "demo".into(), peer: "PERSON".into(), q: "quick".into(),
            ..Default::default()
        },
        ..Default::default()
    });
    let ctx = egui::Context::default();
    for (label, bucket, peer) in [
        ("Quá SLA", "overdue", "PERSON"),
        ("Cá nhân ×", "overdue", ""),
        ("Chưa nhận", "unassigned", ""),
        ("Của tôi", "mine", ""),
        ("Của tôi", "", ""),
    ] {
        let mut frame = |events| {
            let mut output = ctx.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.))),
                events, ..Default::default()
            }, |ui| desk.render_full_desk_with_zalo_for_test(ui, false, ""));
            output.textures_delta.clear();
            output
        };
        frame(vec![]);
        let (rect, clip) = find_text_shape_rect(&frame(vec![]), label)
            .unwrap_or_else(|| panic!("missing {label}"));
        let pos = rect.center();
        assert!(clip.contains(pos));
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        let queries: Vec<_> = commands.try_iter().filter_map(|cmd| match cmd {
            DeskCmd::FetchThreads { query, append: false, .. } => Some(query),
            DeskCmd::SendMessage { .. } => panic!("unexpected send"),
            _ => None,
        }).collect();
        assert_eq!(queries.len(), 1, "{label}");
        let query = &queries[0];
        assert_eq!(query.bucket, bucket);
        assert_eq!(query.peer, peer);
        assert_eq!(query.account_id, "demo");
        assert_eq!(query.q, "quick");
        assert_eq!(desk.draft_text_for_test("quick"), "Giữ nháp");
        assert_eq!(desk.selected_conv_id(), Some("quick"));
        if !bucket.is_empty() {
            assert!(desk.threads().is_empty());
        }
    }
}

fn docs77_fixture(
    mode: zalo_rust::citilap_bridge::DeskRuntimeMode,
) -> (DeskNativeZaloTestHarness, std::sync::mpsc::Receiver<DeskCmd>) {
    use zalo_rust::citilap_bridge::LoadedDeskSettings;
    use zalo_rust::gui::DeskRuntimeModeTestHarness;
    let (mut runtime, rx) = DeskRuntimeModeTestHarness::new(LoadedDeskSettings::default(), mode);
    runtime.apply_bootstrap(serde_json::from_value(serde_json::json!({
        "ok":true, "accounts":[{"id":"demo","name":"Demo","status":"ACTIVE"}],
        "current_user":{"user_id":"usr_sale_1","display_name":"Sale Mai","role":"SALE",
            "permissions":{"view":true,"send":true,"assign":true},
            "account_scope_mode":"EXPLICIT","allowed_account_ids":["demo"]}
    })).unwrap());
    let row = make_synthetic_thread("demo_1", "demo", "Demo", Some("Sale Mai"));
    runtime.set_bridge_threads(vec![row.clone()]);
    let mut desk = runtime.into_sync_harness();
    desk.set_active_conv_and_messages(row, vec![make_synthetic_msg("one", "Fixture 77")]);
    desk.set_draft_text("demo_1", "Nháp chat 77");
    desk.set_note_input_for_test("Ghi chú 77");
    (desk, rx)
}

#[test]
fn docs77_same_sale_host_client_layout_matrix() {
    use zalo_rust::citilap_bridge::DeskRuntimeMode;

    let mut cases = 0;
    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            for scale in [1.0_f32, 1.25, 1.5] {
                let (mut desk, rx) = docs77_fixture(mode);
                let ctx = egui::Context::default();
                ctx.set_theme(theme);
                for width in [1600., 1280., 880., 480.] {
                    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 760.));
                    let case = format!("{mode:?} {theme:?} {scale}x {width}");
                    for note in [false, true] {
                        desk.set_composer_internal_note_mode_for_test(note);
                        let mut frame = || {
                            let mut raw = egui::RawInput { screen_rect: Some(bounds), ..Default::default() };
                            raw.viewports.get_mut(&raw.viewport_id).unwrap().native_pixels_per_point = Some(scale);
                            let mut out = ctx.run_ui(raw, |ui| desk.render_full_desk_with_zalo_for_test(ui, false, ""));
                            out.textures_delta.clear();
                            out
                        };
                        frame();
                        let out = frame();
                        assert_eq!(ctx.theme(), theme);
                        assert_eq!(out.pixels_per_point, scale);
                        let (panel, input, action, badge) = desk.last_composer_layout_for_test();
                        let (panel, input, action, badge) =
                            (panel.unwrap(), input.unwrap(), action.unwrap(), badge.unwrap());
                        for r in [panel, input, action, badge] {
                            assert!(r.is_positive() && bounds.expand(1.).contains_rect(r), "{case}: {r:?}");
                        }
                        assert!(input.width() >= 80. && action.width() >= 50., "{case}");
                        assert!(!input.shrink(1.).intersects(action.shrink(1.)), "{case}");
                        assert!(badge.top() >= input.bottom() - 2., "{case}");
                        let (last, clip) = find_text_shape_rect(&out, "Fixture 77").expect("last bubble");
                        if scale == 1.0 && theme == egui::Theme::Light {
                            eprintln!("geometry82 {case} note={note} composer={panel:?} chat={clip:?}");
                        }
                        if width >= 1280. {
                            // The message viewport excludes the two 10-point central margins.
                            let center = (clip.width() + 20.) / width;
                            for side in [clip.left() - 10., width - clip.right() - 10.] {
                                assert!((0.235..=0.275).contains(&(side / width)), "{case} side={side}");
                            }
                            assert!(clip.height() >= bounds.height() * 0.48 && panel.height() <= bounds.height() * 0.27, "{case} {clip:?} {panel:?}");
                            assert!((0.45..=0.52).contains(&center), "{case} center={center}");
                        }
                        assert!(clip.contains(last.center()) && last.bottom() <= panel.top() + 2., "{case}");
                        let label = if note { "Lưu ghi chú" } else { "Gửi" };
                        assert!(out.shapes.iter().any(|shape| match &shape.shape {
                            egui::Shape::Text(t) if t.galley.text() == label => {
                                if note {
                                    let fg = t.galley.job.sections[0].format.color;
                                    let expected = match theme {
                                        egui::Theme::Dark => egui::Color32::BLACK,
                                        egui::Theme::Light => egui::Color32::WHITE,
                                    };
                                    assert_eq!(fg, expected, "{case} note button");
                                }
                                let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                                action.contains(rect.center()) && shape.clip_rect.expand(1.).contains_rect(rect)
                            }
                            _ => false,
                        }), "{case} clipped action {label}");
                        assert_eq!(find_text_shape_rect(&out, "Gửi bằng:").is_some(), !note, "{case}");
                        assert_eq!(find_text_shape_rect(&out, "CRM & Đơn").is_some(), width >= 1280., "{case}");
                        assert_eq!(find_text_shape_rect(&out, "Bộ lọc").is_some(), width >= 880., "{case}");
                        assert_eq!(desk.selected_conv_id(), Some("demo_1"));
                        assert_eq!(desk.draft_text_for_test("demo_1"), "Nháp chat 77");
                        assert_eq!(desk.note_input_for_test(), "Ghi chú 77");
                        cases += 1;
                    }
                }
                assert!(!rx.try_iter().any(|cmd| matches!(cmd, DeskCmd::SendMessage { .. })));
            }
        }
    }
    assert_eq!(cases, 96);
}

#[test]
fn docs77_narrow_list_return_preserves_scrolled_message() {
    use zalo_rust::citilap_bridge::DeskRuntimeMode;

    fn anchor(out: &egui::FullOutput) -> (String, f32) {
        out.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with("Row-")
                && shape.clip_rect.contains(t.pos) => Some((t.galley.text().to_owned(), t.pos.y)),
            _ => None,
        }).expect("visible history row")
    }

    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        let (mut desk, _rx) = docs77_fixture(mode);
        let row = desk.threads()[0].clone();
        let msgs = (0..40).map(|i| {
            let mut m = make_synthetic_msg(&format!("id{i}"), &format!("Row-{i:02}"));
            m.created_at_ms += i * 1000;
            m
        }).collect();
        desk.set_active_conv_and_messages(row, msgs);
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let mut out = ctx.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 860.))),
                events, ..Default::default()
            }, |ui| desk.render_full_desk_with_zalo_for_test(ui, false, ""));
            out.textures_delta.clear();
            out
        };
        frame(vec![]);
        let bottom = anchor(&frame(vec![]));
        frame(vec![egui::Event::PointerMoved(egui::pos2(210., 420.)), egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0., 550.),
            phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        }]);
        for _ in 0..40 { frame(vec![]); }
        let before = anchor(&frame(vec![]));
        assert_ne!(bottom.0, before.0, "wheel must change the visible row");
        for label in ["‹ Hội thoại", "Trở lại chat"] {
            let (rect, clip) = find_text_shape_rect(&frame(vec![]), label).unwrap();
            let pos = rect.center();
            assert!(clip.contains(pos));
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
            }
            frame(vec![]);
        }
        let after = anchor(&frame(vec![]));
        assert_eq!(before.0, after.0);
        assert!((before.1 - after.1).abs() <= 1., "{before:?} vs {after:?}");
        assert_eq!(desk.draft_text_for_test("demo_1"), "Nháp chat 77");
    }
}

#[path = "visual/group.rs"]
mod visual_group;
