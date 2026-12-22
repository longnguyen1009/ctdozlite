use eframe::egui;
use zalo_rust::citilap_bridge::{DeskMessage, DeskSafetyState, DeskThread};
use zalo_rust::gui::{render_desk_for_test, render_zalo_utility_for_test};

#[test]
fn mixed_sidebar_and_message_controls_fit_desktop_and_mobile() {
    let channels = ["Zalo", "Pancake", "Messenger", "TikTok", "Website"];
    for width in [480., 880., 1280., 1600.] {
        for selected in [false, true] {
            let ctx = egui::Context::default();
            let height = if selected { 720. } else { 1150. };
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| {
                    let rows: Vec<_> = channels
                        .iter()
                        .map(|name| DeskThread {
                            id: name.to_string(),
                            customer_name: format!("Khách thử {name}"),
                            channel_short: name.to_string(),
                            account_name: "Chi nhánh".into(),
                            last_message_text: "Nội dung gần nhất".into(),
                            ..Default::default()
                        })
                        .collect();
                    let mut state = DeskSafetyState::new();
                    state.connected = true;
                    state.bootstrap_loaded = true;
                    state.stop_all = false;
                    if selected {
                        state.select_thread(rows[0].id.clone());
                        state.active_conv = Some(rows[0].clone());
                        state.active_messages = vec![
                            DeskMessage {
                                id: "1".into(),
                                sender_origin: "CUSTOMER".into(),
                                created_at_ms: 1_735_689_600_000,
                                content_text: "Tin gốc".into(),
                                ..Default::default()
                            },
                            DeskMessage {
                                id: "2".into(),
                                sender_origin: "HUMAN_CHATWOOT".into(),
                                created_at_ms: 1_735_689_610_000,
                                content_kind: "IMAGE".into(),
                                media_urls: vec!["/api/media/files/example".into()],
                                caption_text: "Ảnh thử".into(),
                                reply_to: Some(serde_json::json!("1")),
                                delivery_status: "uncertain".into(),
                                ..Default::default()
                            },
                        ];
                        let draft = state.draft_mut("Zalo");
                        draft.text = "Nhiều dòng\n".repeat(40);
                        draft.reply_to_id = "1".into();
                        draft.media_asset_ids = vec!["ảnh".into()];
                    }
                    render_desk_for_test(ui, rows, state);
                },
            );
            output.textures_delta.clear();
            let mut labels = Vec::new();
            for clipped in &output.shapes {
                if let egui::Shape::Text(t) = &clipped.shape {
                    let text = t.galley.text();
                    if text == "Gửi" || text == "Cấu hình" || text == "Bỏ trích dẫn" {
                        let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                        assert!(
                            bounds.contains_rect(rect)
                                && clipped.clip_rect.expand(1.).contains_rect(rect),
                            "{width} {text} {rect:?} clip {:?}",
                            clipped.clip_rect
                        );
                        if text == "Gửi" && width >= 1120. {
                            assert!(rect.right() < width - 270.);
                        }
                    }
                    labels.push(text);
                }
            }
            if selected {
                for label in [
                    "Gửi",
                    "Bỏ trích dẫn",
                    "Trả lời · Tin gốc",
                    "Chưa xác nhận · cần đối soát",
                    "01/01/2025",
                    "Ảnh thử",
                ] {
                    assert!(
                        labels.contains(&label),
                        "{width} missing {label} {labels:?}"
                    );
                }
            } else {
                let customers: Vec<_> = labels
                    .iter()
                    .filter(|s| s.starts_with("Khách thử "))
                    .copied()
                    .collect();
                assert_eq!(
                    customers,
                    channels.map(|ch| format!("Khách thử {ch}")),
                    "{width}"
                );
            }
        }
    }
}

#[test]
fn narrow_layout_preserves_pin_unread_date_and_inline_block_or_delivery_errors() {
    for width in [420., 480., 760.] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 760.));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                let rows = vec![
                    DeskThread {
                        id: "native_zalo:999:t1".into(),
                        customer_name: "Khách Zalo Ghim".into(),
                        channel_type: "ZALO".into(),
                        channel_short: "Zalo".into(),
                        account_name: "Zalo · Sale".into(),
                        last_message_text: "Còn máy ThinkPad không shop".into(),
                        last_message_at: "09:15 22/12".into(),
                        is_pinned: true,
                        is_unread: true,
                        unread_count: 5,
                        ..Default::default()
                    },
                    DeskThread {
                        id: "conv_fp_1".into(),
                        customer_name: "Khách Fanpage".into(),
                        channel_type: "FANPAGE".into(),
                        channel_short: "Fanpage".into(),
                        account_name: "CitiLap Page".into(),
                        last_message_text: "Xin giá XPS".into(),
                        last_message_at: "08:40 22/12".into(),
                        ..Default::default()
                    },
                ];
                let mut state = DeskSafetyState::new();
                state.connected = true;
                state.bootstrap_loaded = true;
                render_desk_for_test(ui, rows, state);
            },
        );
        output.textures_delta.clear();
        let mut labels = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let text = t.galley.text();
                if matches!(text, "Cấu hình" | "Kênh" | "Ghim" | "5" | "09:15 22/12") {
                    let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                    assert!(
                        bounds.contains_rect(rect)
                            && clipped.clip_rect.expand(1.5).contains_rect(rect),
                        "clipped at width {width}: {text} {rect:?} clip {:?}",
                        clipped.clip_rect
                    );
                }
                labels.push(text.to_string());
            }
        }
        for required in ["Khách Zalo Ghim", "Khách Fanpage", "Ghim", "5", "09:15 22/12", "Chỉ đọc"] {
            assert!(
                labels.iter().any(|l| l == required),
                "width {width} missing {required} in {labels:?}"
            );
        }
    }

    // Selected view must visibly render send_block_reason and delivery_error on queued & failed messages
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640., 760.));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| {
            let conv = DeskThread {
                id: "conv_pers".into(),
                customer_name: "Khách FB".into(),
                channel_type: "PERSONAL".into(),
                channel_short: "Messenger".into(),
                send_block_reason: "Mở trình duyệt và đăng nhập Facebook đúng tài khoản Sale".into(),
                ..Default::default()
            };
            let mut state = DeskSafetyState::new();
            state.connected = true;
            state.bootstrap_loaded = true;
            state.select_thread(conv.id.clone());
            state.active_conv = Some(conv.clone());
            state.active_messages = vec![
                DeskMessage {
                    id: "m_q".into(),
                    sender_origin: "HUMAN_CHATWOOT".into(),
                    content_text: "Tin đang chờ".into(),
                    delivery_status: "queued".into(),
                    delivery_error: "Thiếu cửa sổ trình duyệt FB".into(),
                    ..Default::default()
                },
                DeskMessage {
                    id: "m_f".into(),
                    sender_origin: "HUMAN_CHATWOOT".into(),
                    content_text: "Tin lỗi 24h".into(),
                    delivery_status: "failed".into(),
                    delivery_error: "Đã quá 24 giờ kể từ tin cuối".into(),
                    ..Default::default()
                },
            ];
            render_desk_for_test(ui, vec![conv], state);
        },
    );
    output.textures_delta.clear();
    let labels: Vec<&str> = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    for expected in [
        "Mở trình duyệt và đăng nhập Facebook đúng tài khoản Sale",
        "Đang chờ",
        "Thiếu cửa sổ trình duyệt FB",
        "Gửi lỗi",
        "Đã quá 24 giờ kể từ tin cuối",
    ] {
        assert!(
            labels.iter().any(|l| l.contains(expected)),
            "missing visible error/status {expected} in {labels:?}"
        );
    }
}

#[test]
fn zalo_native_screen_is_qr_account_call_utility_only_with_no_second_chat_list() {
    use zalo_rust::citilap_bridge::{DeskZaloCallBlockReason, DeskZaloCallTarget};

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640., 680.));
    let saved = vec![("888002".to_string(), "Sale Zalo 2".to_string())];
    let ready_target = Ok(DeskZaloCallTarget {
        partner_id: "2001".into(),
        partner_name: "Khach Zalo A".into(),
        is_group: false,
    });
    let mut triggered = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| {
            triggered = render_zalo_utility_for_test(
                ui,
                "Sale Zalo 1",
                "888001",
                &saved,
                &ready_target,
            );
        },
    );
    output.textures_delta.clear();
    // Must never auto-start a call without explicit user click
    assert!(triggered.is_none());
    let labels: Vec<&str> = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    for required in [
        "Tiện ích Zalo (QR · Tài khoản · Cuộc gọi)",
        "← Quay lại CitiLap Desk",
        "Thêm tài khoản (QR)",
        "Đăng xuất Zalo",
        "Gọi thoại",
        "Gọi video",
        "Khach Zalo A (ID: 2001)",
        "Chuyển sang Sale Zalo 2 (888002)",
    ] {
        assert!(
            labels.iter().any(|l| l.contains(required)),
            "missing utility control {required} in {labels:?}"
        );
    }
    // Must never render native chat list / composer controls
    for forbidden in ["Tất cả", "Cá nhân", "Nhóm", "Nhập tin nhắn"] {
        assert!(
            !labels.iter().any(|l| l.contains(forbidden)),
            "unexpected second chat UI element {forbidden} in {labels:?}"
        );
    }

    // Blocked state must display clear Vietnamese reason
    let blocked_target: Result<DeskZaloCallTarget, DeskZaloCallBlockReason> =
        Err(DeskZaloCallBlockReason::StopAllActive);
    let mut out_blocked = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| {
            assert!(render_zalo_utility_for_test(
                ui,
                "Sale Zalo 1",
                "888001",
                &saved,
                &blocked_target,
            )
            .is_none());
        },
    );
    out_blocked.textures_delta.clear();
    let blocked_labels: Vec<&str> = out_blocked
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(blocked_labels
        .iter()
        .any(|l| l.contains(DeskZaloCallBlockReason::StopAllActive.vietnamese_message())));

    // Invariant check: update_frame in src/gui.rs must never call render_chat_workspace
    let gui_src = include_str!("../src/gui.rs");
    assert!(
        !gui_src.contains("self.render_chat_workspace("),
        "ZaloNative mode must not call render_chat_workspace"
    );
    assert!(
        gui_src.contains("self.render_zalo_utility_screen(ui, &pal)"),
        "ZaloNative logged-in branch must render utility screen"
    );
}

#[test]
fn pending_banner_shows_refresh_even_when_bridge_url_fails_validation() {
    use zalo_rust::citilap_bridge::DeskUnresolvedSendTask;
    use zalo_rust::gui::render_desk_with_base_url_for_test;

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640., 760.));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| {
            let conv = DeskThread {
                id: "conv_pending_bad_url".into(),
                customer_name: "Khách Pending".into(),
                channel_type: "FANPAGE".into(),
                channel_short: "Fanpage".into(),
                send_block_reason: "Tin nhắn trước đang chờ gửi.".into(),
                unresolved_send_task: Some(DeskUnresolvedSendTask {
                    task_id: "tsk_pending_1".into(),
                    status: "PENDING".into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut state = DeskSafetyState::new();
            state.connected = true;
            state.bootstrap_loaded = true;
            state.select_thread(conv.id.clone());
            state.active_conv = Some(conv.clone());
            render_desk_with_base_url_for_test(
                ui,
                "http://evil.example.com",
                vec![conv],
                state,
            );
        },
    );
    output.textures_delta.clear();
    let labels: Vec<&str> = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Làm mới kiểm tra")),
        "missing refresh button when base_url is invalid: {labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l.contains("Xem tin đang chờ trên Bridge")),
        "unsafe base_url must not render bridge link button: {labels:?}"
    );
}
