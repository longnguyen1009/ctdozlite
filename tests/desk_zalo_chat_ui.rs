use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use eframe::egui;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::citilap_bridge::{
    make_native_zalo_conv_id, DeskAccount, DeskCapabilities, DeskCmd, DeskConnectionInfo,
    DeskMessage, DeskThread, DeskUnresolvedSendTask, NativeZaloSnapshot,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

const DARK_OUT_BG: egui::Color32 = egui::Color32::from_rgb(31, 52, 77);
const DARK_IN_BG: egui::Color32 = egui::Color32::from_rgb(40, 45, 51);

fn tiny_color_image() -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([8, 8], &vec![180u8; 8 * 8 * 4])
}

fn tiny_png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([37, 99, 235, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("encode tiny png");
    out.into_inner()
}

fn collect_text_rects(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_string(),
                egui::Rect::from_min_size(t.pos, t.galley.size()),
            )),
            _ => None,
        })
        .collect()
}

fn collect_labels(output: &egui::FullOutput) -> Vec<String> {
    collect_text_rects(output)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

fn bubble_rect_containing(
    output: &egui::FullOutput,
    expected_fill: egui::Color32,
    text_rect: egui::Rect,
) -> Option<egui::Rect> {
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill == expected_fill && r.rect.contains_rect(text_rect) => {
                Some(r.rect)
            }
            _ => None,
        })
        .min_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
}

fn has_circle_accent(output: &egui::FullOutput, is_red: bool) -> bool {
    output.shapes.iter().any(|c| match &c.shape {
        egui::Shape::Circle(cir) if cir.radius >= 16.0 => {
            let check = |col: egui::Color32| {
                if col.a() == 0 {
                    false
                } else if is_red {
                    col.r() > col.g().saturating_add(20) && col.r() > col.b().saturating_add(20)
                } else {
                    col.g() > col.r().saturating_add(20) && col.g() > col.b().saturating_add(10)
                }
            };
            check(cir.fill) || (cir.stroke.width > 0.0 && check(cir.stroke.color))
        }
        _ => false,
    })
}

fn click_events(pos: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn render_frames(
    ctx: &egui::Context,
    bounds: egui::Rect,
    harness: &mut DeskNativeZaloTestHarness,
    events_on_last: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut out = egui::FullOutput::default();
    for _ in 0..2 {
        out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                focused: true,
                ..Default::default()
            },
            |ui| harness.render_full_desk(ui),
        );
        out.textures_delta.clear();
    }
    if !events_on_last.is_empty() {
        out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                focused: true,
                events: events_on_last,
                ..Default::default()
            },
            |ui| harness.render_full_desk(ui),
        );
        out.textures_delta.clear();
    }
    out
}

fn ready_conv(id: &str, channel_type: &str, channel_short: &str) -> DeskThread {
    DeskThread {
        id: id.into(),
        customer_name: "Nguyễn Minh Anh".into(),
        channel_type: channel_type.into(),
        channel_short: channel_short.into(),
        peer_kind: "PERSON".into(),
        account_name: "CitiLap Sale".into(),
        handoff_state: "HUMAN_ACTIVE".into(),
        handoff_version: Some(1),
        context_version: Some(1),
        capabilities: DeskCapabilities {
            send_text: true,
            send_media: true,
            approve_draft: false,
            private_reply: false,
            spec_card: true,
            quote: true,
        },
        ..Default::default()
    }
}

#[test]
fn compact_bubbles_right_blue_outbound_left_charcoal_inbound_timestamps_and_avatars() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let conv = ready_conv("conv_bubbles", "ZALO", "Zalo");
    let base_ts = 1_735_689_600_000_i64;
    harness.set_active_conv_and_messages(
        conv,
        vec![
            DeskMessage {
                id: "m_in_1".into(),
                sender_origin: "CUSTOMER".into(),
                sender_name: "Nguyễn Minh Anh".into(),
                content_text: "Shop còn ThinkPad X1 không ạ?".into(),
                created_at_vn: "09:10".into(),
                created_at_ms: base_ts,
                ..Default::default()
            },
            DeskMessage {
                id: "m_in_2".into(),
                sender_origin: "CUSTOMER".into(),
                sender_name: "Nguyễn Minh Anh".into(),
                content_text: "Cho em xin giá bản 16GB.".into(),
                created_at_vn: "09:10".into(),
                created_at_ms: base_ts + 20_000,
                ..Default::default()
            },
            DeskMessage {
                id: "m_out_1".into(),
                sender_origin: "HUMAN_CHATWOOT".into(),
                sender_name: "Sale Lan".into(),
                content_text: "Dạ shop còn sẵn hàng nhé ạ!".into(),
                created_at_vn: "09:11".into(),
                created_at_ms: base_ts + 120_000,
                delivery_status: "sent".into(),
                ..Default::default()
            },
        ],
    );

    let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
    let text_rects = collect_text_rects(&out);
    let in_text_rect = text_rects
        .iter()
        .find(|(t, _)| t.contains("Shop còn ThinkPad X1"))
        .map(|(_, r)| *r)
        .expect("inbound message text rect");
    let out_text_rect = text_rects
        .iter()
        .find(|(t, _)| t.contains("Dạ shop còn sẵn hàng"))
        .map(|(_, r)| *r)
        .expect("outbound message text rect");
    let out_rect = bubble_rect_containing(&out, DARK_OUT_BG, out_text_rect)
        .expect("blue outbound bubble fill");
    let in_rect = bubble_rect_containing(&out, DARK_IN_BG, in_text_rect)
        .expect("charcoal inbound bubble fill");
    assert!(
        out_rect.center().x > in_rect.center().x,
        "outbound bubble must sit right of inbound bubble: out={out_rect:?}, in={in_rect:?}"
    );
    let avatar_initials_count = text_rects
        .iter()
        .filter(|(t, r)| {
            t == "NA"
                && r.left() < in_rect.left()
                && r.center().y >= in_rect.top() - 8.0
                && r.center().y <= in_rect.bottom() + 8.0
        })
        .count();
    assert_eq!(
        avatar_initials_count, 1,
        "clustered inbound bubbles must draw exactly one avatar to the left of the first bubble"
    );
    let labels = collect_labels(&out);
    for expected in ["09:10", "09:11", "Đã gửi", "01/01/2025"] {
        assert!(
            labels.iter().any(|l| l == expected),
            "missing '{expected}' in {labels:?}"
        );
    }
}

#[test]
fn call_and_video_call_cards_render_distinct_red_and_green_styles_and_safe_callback() {
    let missed_voice = DeskMessage {
        id: "c_miss_v".into(),
        sender_origin: "CUSTOMER".into(),
        sender_name: "Khách A".into(),
        content_text: "Bạn bị nhỡ".into(),
        created_at_vn: "10:00".into(),
        created_at_ms: 1_735_689_600_000,
        ..Default::default()
    };
    let missed_video = DeskMessage {
        id: "c_miss_vid".into(),
        sender_origin: "CUSTOMER".into(),
        sender_name: "Khách A".into(),
        content_kind: "VIDEO_CALL".into(),
        content_text: "Missed video call".into(),
        created_at_vn: "10:02".into(),
        created_at_ms: 1_735_689_720_000,
        ..Default::default()
    };
    let ok_voice = DeskMessage {
        id: "c_ok_v".into(),
        sender_origin: "HUMAN_CHATWOOT".into(),
        sender_name: "Sale Lan".into(),
        content_text: "Cuộc gọi thoại đi (95s)".into(),
        created_at_vn: "10:05".into(),
        created_at_ms: 1_735_689_900_000,
        ..Default::default()
    };
    let ok_video = DeskMessage {
        id: "c_ok_vid".into(),
        sender_origin: "CUSTOMER".into(),
        sender_name: "Khách A".into(),
        content_kind: "VIDEO_CALL".into(),
        content_text: "Video call · 02:05".into(),
        created_at_vn: "10:10".into(),
        created_at_ms: 1_735_690_200_000,
        ..Default::default()
    };

    assert_eq!(
        DeskNativeZaloTestHarness::extract_call_card_summary_for_test(&missed_voice)
            .map(|(_, _, is_vid, is_missed)| (is_vid, is_missed)),
        Some((false, true))
    );
    assert_eq!(
        DeskNativeZaloTestHarness::extract_call_card_summary_for_test(&missed_video)
            .map(|(_, _, is_vid, is_missed)| (is_vid, is_missed)),
        Some((true, true))
    );
    assert_eq!(
        DeskNativeZaloTestHarness::extract_call_card_summary_for_test(&ok_voice)
            .map(|(_, badge, is_vid, is_missed)| (badge.contains("1 phút 35 giây"), is_vid, is_missed)),
        Some((true, false, false))
    );
    assert_eq!(
        DeskNativeZaloTestHarness::extract_call_card_summary_for_test(&ok_video)
            .map(|(_, badge, is_vid, is_missed)| (badge.contains("2 phút 5 giây"), is_vid, is_missed)),
        Some((true, true, false))
    );

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0));
    let uin = "777001";
    let tid = "501";
    let conns = vec![DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo Sale".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some(uin.into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    }];
    let accounts = vec![DeskAccount {
        id: "acc_z1".into(),
        name: "Zalo Sale".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    }];
    let snap = NativeZaloSnapshot {
        logged_in: true,
        user_uin: uin.into(),
        user_name: "Sale Zalo".into(),
        threads: vec![Thread {
            id: tid.into(),
            name: "Khách Zalo Gọi".into(),
            messages: vec![
                ChatMessage {
                    id: "call_1".into(),
                    text: "Bạn bị nhỡ".into(),
                    ts: 1_735_689_600_000,
                    ..Default::default()
                },
                ChatMessage {
                    id: "call_2".into(),
                    is_outgoing: true,
                    text: "Cuộc gọi video đi (125s)".into(),
                    ts: 1_735_689_700_000,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    };

    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), conns);
    harness.set_accounts_and_stop_all(accounts.clone(), false);
    harness.sync_native(snap);
    let native_id = make_native_zalo_conv_id(uin, tid);
    harness.select_thread(&native_id);

    let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
    assert!(has_circle_accent(&out, true), "missed call card must render red circle accent");
    assert!(has_circle_accent(&out, false), "connected call card must render green circle accent");
    let text_rects = collect_text_rects(&out);
    for expected in ["Bạn bị nhỡ", "Cuộc gọi video đi", "2 phút 5 giây", "Gọi lại", "Gọi video lại"] {
        assert!(
            text_rects.iter().any(|(t, _)| t.contains(expected)),
            "missing call card label '{expected}'"
        );
    }

    let callback_pos = text_rects
        .iter()
        .find(|(t, _)| t.contains("Gọi lại") && !t.contains("video"))
        .map(|(_, r)| r.center())
        .expect("Gọi lại button rect");
    let _ = render_frames(&ctx, bounds, &mut harness, click_events(callback_pos));
    assert_eq!(harness.pending_zalo_actions_len(), 1);

    let mut stopped_harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    stopped_harness.set_accounts_and_stop_all(accounts, true);
    stopped_harness.set_active_conv_and_messages(
        ready_conv("conv_fp_call", "FANPAGE", "Fanpage"),
        vec![missed_voice, ok_video],
    );
    let stopped_out = render_frames(&ctx, bounds, &mut stopped_harness, Vec::new());
    let stopped_pos = collect_text_rects(&stopped_out)
        .into_iter()
        .find(|(t, _)| t.contains("Gọi lại") && !t.contains("video"))
        .map(|(_, r)| r.center())
        .expect("disabled Gọi lại rect");
    let _ = render_frames(&ctx, bounds, &mut stopped_harness, click_events(stopped_pos));
    assert_eq!(stopped_harness.pending_zalo_actions_len(), 0);
}

#[test]
fn grouped_photo_burst_and_album_grids_open_image_viewer_and_expand_collapse() {
    let base_ts = 1_735_689_600_000_i64;
    let burst = vec![
        DeskMessage {
            id: "p1".into(),
            sender_origin: "CUSTOMER".into(),
            sender_name: "Khách Ảnh".into(),
            content_kind: "IMAGE".into(),
            media_urls: vec!["/api/media/files/b1.png".into()],
            created_at_vn: "11:00".into(),
            created_at_ms: base_ts,
            ..Default::default()
        },
        DeskMessage {
            id: "p2".into(),
            sender_origin: "CUSTOMER".into(),
            sender_name: "Khách Ảnh".into(),
            content_kind: "IMAGE".into(),
            media_urls: vec!["/api/media/files/b2.png".into()],
            created_at_vn: "11:00".into(),
            created_at_ms: base_ts + 4_000,
            ..Default::default()
        },
        DeskMessage {
            id: "p3".into(),
            sender_origin: "CUSTOMER".into(),
            sender_name: "Khách Ảnh".into(),
            content_kind: "PHOTO".into(),
            media_urls: vec!["/api/media/files/b3.png".into()],
            caption_text: "3 góc máy thực tế".into(),
            created_at_vn: "11:00".into(),
            created_at_ms: base_ts + 8_000,
            ..Default::default()
        },
        DeskMessage {
            id: "p4_other".into(),
            sender_origin: "HUMAN_CHATWOOT".into(),
            sender_name: "Sale Lan".into(),
            content_kind: "IMAGE".into(),
            media_urls: vec!["/api/media/files/b4.png".into()],
            created_at_vn: "11:00".into(),
            created_at_ms: base_ts + 10_000,
            ..Default::default()
        },
        DeskMessage {
            id: "p5_err".into(),
            sender_origin: "HUMAN_CHATWOOT".into(),
            sender_name: "Sale Lan".into(),
            content_kind: "IMAGE".into(),
            media_urls: vec!["/api/media/files/b5.png".into()],
            delivery_status: "failed".into(),
            created_at_vn: "11:00".into(),
            created_at_ms: base_ts + 12_000,
            ..Default::default()
        },
    ];
    assert_eq!(
        DeskNativeZaloTestHarness::album_run_lengths_for_test(&burst),
        vec![3, 0, 0, 1, 1]
    );

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1400.0));
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    for u in ["/api/media/files/b1.png", "/api/media/files/b2.png", "/api/media/files/b3.png"] {
        harness.seed_ready_image(&ctx, u, tiny_color_image(), tiny_png_bytes());
    }
    harness.set_active_conv_and_messages(ready_conv("conv_burst", "FANPAGE", "Fanpage"), burst);
    let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
    let labels = collect_labels(&out);
    assert!(labels.iter().any(|l| l == "3 ảnh"), "missing '3 ảnh' in {labels:?}");
    assert!(labels.iter().any(|l| l == "3 góc máy thực tế"));

    let mut image_rects: Vec<egui::Rect> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Mesh(m) if !m.vertices.is_empty() => {
                let mut r = egui::Rect::NOTHING;
                for v in &m.vertices {
                    r.extend_with(v.pos);
                }
                (r.width() >= 60.0 && r.height() >= 60.0).then_some(r)
            }
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill_texture_id() != egui::TextureId::default()
                    && rect_shape.rect.width() >= 60.0
                    && rect_shape.rect.height() >= 60.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .collect();
    image_rects.sort_by(|a, b| a.top().total_cmp(&b.top()).then_with(|| a.left().total_cmp(&b.left())));
    assert!(
        image_rects.len() >= 3,
        "expected 3 grouped tile rects, got {} (shapes={})",
        image_rects.len(),
        out.shapes.len()
    );

    let viewer_out = render_frames(&ctx, bounds, &mut harness, click_events(image_rects[1].center()));
    let viewer = harness.image_viewer_state().expect("clicking tile opens image viewer");
    assert_eq!(viewer.index, 1);
    assert_eq!(viewer.urls.len(), 3);
    let viewer_out_2 = render_frames(&ctx, bounds, &mut harness, Vec::new());
    let v_labels = collect_labels(&viewer_out_2);
    let _ = viewer_out;
    for expected in ["2 / 3", "Sao chép ảnh", "Lưu ảnh..."] {
        assert!(
            v_labels.iter().any(|l| l.contains(expected)),
            "missing viewer control '{expected}' in {v_labels:?}"
        );
    }

    let mut alb_harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let twenty_urls: Vec<String> = (0..20)
        .map(|i| format!("/api/media/files/alb20_{i}.png"))
        .collect();
    alb_harness.set_active_conv_and_messages(
        ready_conv("conv_alb20", "FANPAGE", "Fanpage"),
        vec![DeskMessage {
            id: "alb20".into(),
            sender_origin: "CUSTOMER".into(),
            sender_name: "Khách Album".into(),
            content_kind: "IMAGE_LIST".into(),
            media_urls: twenty_urls,
            created_at_vn: "11:30".into(),
            created_at_ms: base_ts,
            ..Default::default()
        }],
    );
    let alb_out = render_frames(&ctx, bounds, &mut alb_harness, Vec::new());
    let plus_pos = collect_text_rects(&alb_out)
        .into_iter()
        .find(|(t, _)| t == "+5")
        .map(|(_, r)| r.center())
        .expect("+5 overflow tile");
    let _ = render_frames(&ctx, bounds, &mut alb_harness, click_events(plus_pos));
    assert!(alb_harness.is_album_expanded("alb20"));
    let expanded_out = render_frames(&ctx, bounds, &mut alb_harness, Vec::new());
    let exp_labels = collect_labels(&expanded_out);
    assert!(
        exp_labels.iter().any(|l| l.contains("Thu gọn")),
        "missing 'Thu gọn' after expanding album: {exp_labels:?}"
    );
}

#[test]
fn attachment_menu_image_and_file_picker_pending_strip_and_remove_controls() {
    for width in [480.0_f32, 1280.0_f32] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 760.0));
        let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
        harness.set_active_conv_and_messages(ready_conv("conv_att", "FANPAGE", "Fanpage"), Vec::new());
        harness.set_attach_menu_open(true);
        let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
        let text_rects = collect_text_rects(&out);
        let all_texts: Vec<&str> = text_rects.iter().map(|(t, _)| t.as_str()).collect();
        for required in ["Chọn ảnh (PNG, JPG, WebP)", "Chọn tệp đính kèm", "Chọn thư mục"] {
            let hit = text_rects
                .iter()
                .find(|(t, _)| t.contains(required))
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("width {width} missing '{required}' in {all_texts:?}"));
            assert!(
                bounds.contains_rect(hit),
                "width {width} menu item '{required}' clipped outside bounds: {hit:?}"
            );
        }
    }

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.set_active_conv_and_messages(ready_conv("conv_mix", "FANPAGE", "Fanpage"), Vec::new());
    harness.queue_picked_attachments_for_test(
        "conv_mix",
        vec![
            PathBuf::from("photo.png"),
            PathBuf::from("baogia.pdf"),
            PathBuf::from("hopdong.docx"),
        ],
    );
    let mut uploaded_paths = Vec::new();
    while let Ok(cmd) = cmd_rx.try_recv() {
        if let DeskCmd::UploadImage { path, .. } = cmd {
            uploaded_paths.push(path);
        }
    }
    assert_eq!(uploaded_paths, vec![PathBuf::from("photo.png")]);
    assert_eq!(harness.uploading_count("conv_mix"), 1);
    assert_eq!(
        harness.pending_local_attachment_names("conv_mix"),
        vec!["baogia.pdf".to_string(), "hopdong.docx".to_string()]
    );

    let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
    let labels = collect_labels(&out);
    for expected in ["PDF", "DOCX", "Chưa hỗ trợ", "Hủy tất cả", "chưa hỗ trợ gửi tệp đính kèm"] {
        assert!(
            labels.iter().any(|l| l.contains(expected)),
            "missing pending strip label '{expected}' in {labels:?}"
        );
    }

    harness.clear_pending_local_attachments("conv_mix");
    assert!(harness.pending_local_attachment_names("conv_mix").is_empty());
}

#[test]
fn safe_bridge_send_gating_blocks_unsupported_files_capabilities_stop_all_uncertain_and_unsafe_url() {
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let cmd_rx = harness.attach_mock_cmd_channel();
    let conv_ok = ready_conv("conv_gate", "FANPAGE", "Fanpage");
    harness.set_active_conv_and_messages(conv_ok.clone(), Vec::new());
    harness.set_draft_text("conv_gate", "Báo giá ThinkPad X1");
    assert_eq!(harness.can_click_send_for_test(), (true, None));

    harness.queue_picked_attachments_for_test("conv_gate", vec![PathBuf::from("spec.pdf")]);
    assert!(!harness.can_click_send_for_test().0);
    assert!(cmd_rx.try_recv().is_err(), "unsupported file must never dispatch upload");
    harness.clear_pending_local_attachments("conv_gate");
    assert_eq!(harness.can_click_send_for_test(), (true, None));

    let mut no_text_conv = conv_ok.clone();
    no_text_conv.capabilities.send_text = false;
    harness.set_active_conv_and_messages(no_text_conv, Vec::new());
    assert!(!harness.can_click_send_for_test().0);

    let mut no_media_conv = conv_ok.clone();
    no_media_conv.capabilities.send_media = false;
    harness.set_active_conv_and_messages(no_media_conv, Vec::new());
    harness.set_draft_media_ids("conv_gate", vec!["img_1".into()]);
    assert!(!harness.can_click_send_for_test().0);
    harness.queue_picked_attachments_for_test("conv_gate", vec![PathBuf::from("ok.png")]);
    assert!(cmd_rx.try_recv().is_err(), "send_media=false must block upload");
    harness.set_draft_media_ids("conv_gate", Vec::new());

    harness.set_active_conv_and_messages(conv_ok.clone(), Vec::new());
    harness.set_accounts_and_stop_all(Vec::new(), true);
    assert!(!harness.can_click_send_for_test().0);
    harness.set_accounts_and_stop_all(Vec::new(), false);

    let mut uncertain_conv = conv_ok.clone();
    uncertain_conv.previous_send_uncertain = true;
    uncertain_conv.unresolved_send_task = Some(DeskUnresolvedSendTask {
        task_id: "tsk_unc_1".into(),
        status: "UNCERTAIN".into(),
        ..Default::default()
    });
    harness.set_active_conv_and_messages(uncertain_conv, Vec::new());
    assert!(!harness.can_click_send_for_test().0);

    harness.set_active_conv_and_messages(conv_ok, Vec::new());
    harness.set_base_url("http://evil.example.com");
    assert!(!harness.can_click_send_for_test().0);
    harness.queue_picked_attachments_for_test("conv_gate", vec![PathBuf::from("ok.png")]);
    assert!(cmd_rx.try_recv().is_err(), "unsafe Bridge URL must block upload");
}
