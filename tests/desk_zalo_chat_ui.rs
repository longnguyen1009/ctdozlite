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
            ..Default::default()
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
    assert_eq!(harness.pending_zalo_actions_len(), 0, "no verified principal");
    harness.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        is_master_token: true, ..Default::default()
    }));
    let _ = render_frames(&ctx, bounds, &mut harness, Vec::new());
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
    let mut burst = vec![
        DeskMessage {
            id: "p1".into(),
            caption_text: "[Hình ảnh]".into(),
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
            reactions: vec![zalo_rust::citilap_bridge::DeskMessageReaction {
                icon: "👍".into(), count: 2, ..Default::default()
            }],
            sender_origin: "CUSTOMER".into(),
            sender_name: "Khách Ảnh".into(),
            content_kind: "IMAGE".into(),
            media_urls: vec!["/api/media/files/b2.png".into()],
            is_pinned: true,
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
            caption_text: "[Photo] 3 góc máy thực tế".into(),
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
    for (index, photo) in burst.iter_mut().take(3).enumerate() {
        photo.sender_id = "member".into();
        photo.media_metadata = Some(serde_json::from_value(serde_json::json!({
            "album_layout":{"id":"burst","index":index,"total":3}
        })).unwrap());
    }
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
    harness.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        permissions: [("view".into(), true), ("read_attachments".into(), true)].into(),
        ..Default::default()
    }));
    harness.set_active_conv_and_messages(ready_conv("conv_burst", "FANPAGE", "Fanpage"), burst);
    let out = render_frames(&ctx, bounds, &mut harness, Vec::new());
    let labels = collect_labels(&out);
    assert!(labels.iter().any(|l| l == "3 ảnh"), "missing '3 ảnh' in {labels:?}");
    assert!(labels.iter().any(|l| l == "3 góc máy thực tế"));
    assert!(labels.iter().all(|l| !l.contains("[Hình ảnh]") && !l.contains("[Photo]")));
    assert!(labels.iter().any(|l| l.contains("Ảnh 2") && l.contains("Thích 2")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Ghim (1)")));
    assert_eq!(labels.iter().filter(|l| l.contains("Đã ghim")).count(), 1,
        "the second photo should mark its album once");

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
    assert_eq!(viewer.urls, ["/api/media/files/b1.png", "/api/media/files/b2.png", "/api/media/files/b3.png"]);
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
    let rx = alb_harness.attach_mock_cmd_channel();
    let (shown, hidden) = zalo_rust::photo_album_layout::visible_tiles(twenty_urls.len(), false);
    assert_eq!((shown, hidden), (16, 5));
    let covered_url = twenty_urls[shown - 1].clone();
    alb_harness.apply_event_for_test(&ctx, zalo_rust::citilap_bridge::DeskEvent::ImageLoaded {
        url: covered_url.clone(),
        generation: alb_harness.current_media_generation(),
        image: None,
        raw_bytes: None,
    });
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
    assert!(!collect_labels(&alb_out).iter().any(|l| l == "Thử lại"));
    let plus_pos = collect_text_rects(&alb_out)
        .into_iter()
        .find(|(t, _)| t == "+5")
        .map(|(_, r)| r.center())
        .expect("+5 overflow tile");
    let _ = render_frames(&ctx, bounds, &mut alb_harness, click_events(plus_pos));
    assert!(alb_harness.is_album_expanded("alb20"));
    assert!(alb_harness.image_viewer_state().is_none());
    assert!(!rx.try_iter().any(|cmd| matches!(cmd,
        zalo_rust::citilap_bridge::DeskCmd::FetchImage { url, .. } if url == covered_url
    )));
    let expanded_out = render_frames(&ctx, bounds, &mut alb_harness, Vec::new());
    let exp_labels = collect_labels(&expanded_out);
    assert_eq!(exp_labels.iter().filter(|l| *l == "Thử lại").count(), 1);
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

#[test]
fn p2_loaded_pins_skip_recalls_and_jump_without_sending() {
    let ctx = egui::Context::default();
    let mut conv = ready_conv("pins", "ZALO", "Zalo");
    conv.peer_kind = "GROUP".into();
    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    let rx = desk.attach_mock_cmd_channel();
    let messages = (0..30)
        .map(|i| DeskMessage {
            id: format!("mid{i}"),
            sender_origin: "CUSTOMER".into(),
            sender_name: "Lan".into(),
            sender_id: "member".into(),
            content_kind: "TEXT".into(),
            content_text: format!("Nội dung {i}"),
            created_at_ms: 1700000000000 + i * 1000,
            is_pinned: matches!(i, 0 | 2 | 29),
            is_recalled: i == 29,
            reply_to: (i == 29).then(|| serde_json::json!({"content_text":"Trích dẫn đã thu hồi"})),
            ..Default::default()
        })
        .collect();
    desk.set_active_conv_and_messages(conv, messages);
    desk.set_draft_text("pins", "Đang soạn");
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 820.));
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let labels = collect_labels(&out);
    assert!(labels.iter().any(|l| l.contains("Ghim (2)")), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("Nội dung 29")));
    assert!(!labels.iter().any(|l| l.contains("Trích dẫn đã thu hồi")));
    let pos = collect_text_rects(&out)
        .into_iter()
        .find(|(l, _)| l == "Lan · Nội dung 2")
        .expect("compact pin preview")
        .1
        .center();
    render_frames(&ctx, bounds, &mut desk, click_events(pos));
    assert_eq!(desk.quote_jump_target_for_test(), Some("mid2"));
    assert_eq!(desk.draft_text_for_test("pins"), "Đang soạn");
    assert!(rx
        .try_iter()
        .all(|cmd| !matches!(cmd, DeskCmd::SendMessage { .. } | DeskCmd::MarkRead(_))));
}

#[test]
fn p2_tag_strip_requires_send_scope_and_online_bootstrap() {
    use zalo_rust::citilap_bridge::DeskRuntimeMode;
    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        check_tag_and_order_access(mode);
    }
}

fn check_tag_and_order_access(mode: zalo_rust::citilap_bridge::DeskRuntimeMode) {
    use zalo_rust::citilap_bridge::{
        DeskBootstrap, DeskCurrentUser, DeskEvent, DeskMessagesFetchMode, DeskTag,
        DeskThreadDetailResponse,
    };
    use zalo_rust::gui::DeskRuntimeModeTestHarness;
    for (send, scope, online, ready, group) in [
        (true, true, true, true, false),
        (true, true, true, true, true),
        (false, true, true, true, false),
        (true, false, true, true, false),
        (true, true, false, true, false),
        (true, true, true, false, false),
    ] {
        let ctx = egui::Context::default();
        let mut conv = ready_conv("tag1", "FANPAGE", "Fanpage");
        if group { conv.peer_kind = "GROUP".into(); }
        conv.account_id = "demo".into();
        let (runtime, _) =
            DeskRuntimeModeTestHarness::new(Default::default(), mode);
        let mut desk = runtime.into_sync_harness();
        let preset = DeskTag {
            key: "hen".into(),
            label: "Hẹn xem".into(),
            color: "#06b6d4".into(),
        };
        let rx = desk.attach_mock_cmd_channel();
        desk.apply_event_for_test(
            &ctx,
            DeskEvent::BootstrapLoaded(DeskBootstrap {
                ok: true,
                current_user: Some(DeskCurrentUser {
                    role: "SALE".into(),
                    account_scope_mode: "EXPLICIT".into(),
                    allowed_account_ids: vec![if scope { "demo" } else { "other" }.into()],
                    permissions: HashMap::from([("send".into(), send), ("view".into(), true)]),
                    ..Default::default()
                }),
                preset_tags: vec![preset.clone()],
                ..Default::default()
            }),
        );
        desk.set_active_conv_and_messages(conv.clone(), vec![]);
        desk.set_connected_and_bootstrap(online, ready);
        desk.set_draft_text("tag1", "Nháp Sale");
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 820.));
        let out = render_frames(&ctx, bounds, &mut desk, vec![]);
        let tag = collect_text_rects(&out)
            .into_iter()
            .find(|(text, _)| text == "Hẹn xem");
        let allowed = send && scope && online && ready;
        assert_eq!(tag.is_some(), allowed, "{:?}", collect_labels(&out));
        if let Some((_, rect)) = tag {
            assert!(bounds.contains_rect(rect));
            let send_rect = collect_text_rects(&out)
                .into_iter()
                .find(|(text, _)| text == "Gửi")
                .expect("send button")
                .1;
            assert!(bounds.contains_rect(send_rect) && send_rect.top() > rect.bottom());
            render_frames(&ctx, bounds, &mut desk, click_events(rect.center()));
        }
        let mut changes = 0;
        for cmd in rx.try_iter() {
            match cmd {
                DeskCmd::ToggleTag {
                    conv_id,
                    action,
                    tag_key,
                    ..
                } => {
                    assert_eq!(
                        (conv_id.as_str(), action.as_str(), tag_key.as_str()),
                        ("tag1", "add", "hen")
                    );
                    changes += 1;
                }
                DeskCmd::SendMessage { .. } => panic!("unexpected send"),
                _ => {}
            }
        }
        assert_eq!(changes, usize::from(allowed));
        if allowed {
            desk.apply_event_for_test(
                &ctx,
                DeskEvent::MessagesLoaded {
                    request_seq: 1,
                    mode: DeskMessagesFetchMode::Initial,
                    detail: Box::new(DeskThreadDetailResponse {
                        ok: true,
                        conversation: conv,
                        tags: vec![preset],
                        ..Default::default()
                    }),
                },
            );
            assert_eq!(desk.tags().len(), 1);
            let out = render_frames(&ctx, bounds, &mut desk, vec![]);
            let pos = collect_text_rects(&out)
                .into_iter()
                .filter(|(l, _)| l == "Hẹn xem")
                .map(|(_, r)| r.center())
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap();
            render_frames(&ctx, bounds, &mut desk, click_events(pos));
            assert!(rx.try_iter().any(|cmd|matches!(cmd,DeskCmd::ToggleTag{action,conv_id,..} if action=="remove" && conv_id=="tag1")));
        }
        desk.seed_catalog_for_test(vec![zalo_rust::citilap_bridge::DeskCatalogItem {
            sku: "TEST82".into(), model_name: "Fixture 82".into(), status: "CON_HANG".into(),
            ..Default::default()
        }]);
        let mut catalog = || ctx.run_ui(egui::RawInput { screen_rect: Some(bounds), ..Default::default() },
            |ui| desk.render_catalog_for_test(ui));
        catalog().textures_delta.clear();
        let mut output = catalog();
        output.textures_delta.clear();
        let labels = collect_labels(&output);
        assert_eq!(labels.iter().any(|l| l == "Lập đơn nháp"), allowed && !group, "{labels:?}");
        desk.set_composer_internal_note_mode_for_test(true);
        desk.set_note_input_for_test("Ghi chú 82");
        let out = render_frames(&ctx, bounds, &mut desk, vec![]);
        let save = collect_text_rects(&out).into_iter().find(|(l, _)| l == "Lưu ghi chú").unwrap().1;
        render_frames(&ctx, bounds, &mut desk, click_events(save.center()));
        assert_eq!(rx.try_iter().filter(|cmd| matches!(cmd, DeskCmd::AddNote { .. })).count(), usize::from(allowed));
        if !allowed {
            assert_eq!(desk.note_input_for_test(), "Ghi chú 82");
        }
        desk.set_note_input_for_test("Ghi chú CRM 82");
        let wide = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 1400.));
        for label in ["Lưu", "Chốt WON"] {
            let panel = render_frames(&ctx, wide, &mut desk, vec![]);
            let button = collect_text_rects(&panel).into_iter().find(|(l, _)| l == label);
            if group && label == "Chốt WON" {
                assert!(button.is_none());
                continue;
            }
            render_frames(&ctx, wide, &mut desk, click_events(button.expect(label).1.center()));
            let mut mutations = 0;
            for cmd in rx.try_iter() {
                match cmd {
                    DeskCmd::AddNote { .. } if label == "Lưu" => mutations += 1,
                    DeskCmd::SetOutcome { .. } if label == "Chốt WON" => mutations += 1,
                    DeskCmd::SendMessage { .. } => panic!("unexpected send"),
                    _ => {}
                }
            }
            assert_eq!(mutations, usize::from(allowed), "{label} send={send} scope={scope} online={online} ready={ready}");
        }
        assert_eq!(desk.draft_text_for_test("tag1"), "Nháp Sale");
    }
}

#[test]
fn p2_failed_image_needs_manual_retry_and_uncertain_draft_stays_locked() {
    check_failed_image_retry(false);
    check_failed_image_retry(true);
}

fn check_failed_image_retry(album: bool) {
    use zalo_rust::citilap_bridge::DeskEvent;
    let ctx = egui::Context::default();
    let mut conv = ready_conv("broken", "ZALO", "Zalo");
    conv.previous_send_uncertain = true;
    conv.has_unresolved_send = true;
    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    let rx = desk.attach_mock_cmd_channel();
    let url = "https://photo-stal-zpg.zdn.vn/broken.jpg";
    let mut urls = vec![url.into()];
    if album {
        let second = "/api/media/files/second.png";
        desk.seed_ready_image(&ctx, second, tiny_color_image(), tiny_png_bytes());
        urls.push(second.into());
    }
    desk.set_active_conv_and_messages(
        conv,
        vec![DeskMessage {
            id: "broken1".into(),
            sender_origin: "CUSTOMER".into(),
            content_kind: "IMAGE".into(),
            media_urls: urls,
            ..Default::default()
        }],
    );
    desk.set_draft_text("broken", "Không gửi lại");
    desk.apply_event_for_test(
        &ctx,
        DeskEvent::ImageLoaded {
            url: url.into(),
            generation: desk.current_media_generation(),
            image: None,
            raw_bytes: None,
        },
    );
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 950.));
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    assert!(!desk.can_click_send_for_test().0);
    assert!(rx.try_iter().all(|cmd| !matches!(
        cmd,
        DeskCmd::SendMessage { .. } | DeskCmd::FetchImage { .. }
    )));
    let pos = collect_text_rects(&out)
        .into_iter()
        .find(|(l, _)| l == "Thử lại")
        .expect("image retry")
        .1
        .center();
    render_frames(&ctx, bounds, &mut desk, click_events(pos));
    let mut loads = 0;
    for cmd in rx.try_iter() {
        match cmd {
            DeskCmd::FetchImage { url: src, .. } => {
                assert_eq!(src, url);
                loads += 1;
            }
            DeskCmd::SendMessage { .. } => panic!("unexpected resend"),
            _ => {}
        }
    }
    assert_eq!(loads, 1);
    assert_eq!(desk.draft_text_for_test("broken"), "Không gửi lại");
    assert!(desk.image_viewer_state().is_none(), "retry opened viewer, album={album}");
}

#[test]
fn p2_click_quote_fetches_two_older_pages_and_returns_to_reply() {
    use zalo_rust::citilap_bridge::{DeskEvent, DeskMessagesFetchMode, DeskThreadDetailResponse};
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(880., 900.));
    let conv = ready_conv("quote", "ZALO", "Zalo");
    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    let rx = desk.attach_mock_cmd_channel();
    desk.select_thread(&conv.id);
    desk.set_draft_text(&conv.id, "Giữ nguyên");
    let mut modes = Vec::new();
    for i in 0..3 {
        let (seq, mode) = rx
            .try_iter()
            .find_map(|cmd| match cmd {
                DeskCmd::FetchMessages {
                    request_seq,
                    mode,
                    conv_id,
                    ..
                } => {
                    assert_eq!(conv_id, "quote");
                    Some((request_seq, mode))
                }
                DeskCmd::SendMessage { .. } => panic!("unexpected send"),
                _ => None,
            })
            .expect("expected history request");
        if let DeskMessagesFetchMode::Older { before } = &mode {
            modes.push(before.clone());
        }
        let msg = DeskMessage{
            id:["reply","middle","original"][i].into(),sender_origin:"CUSTOMER".into(),
            sender_name:"Mai".into(),content_text:format!("Nội dung {i}"),content_kind:"TEXT".into(),
            created_at_ms:1700000000000-i as i64*60000,
            reply_to:(i==0).then(||serde_json::json!({"id":"original","sender_name":"Lan","content_text":"Hẹn chiều"})),
            ..Default::default()
        };
        desk.apply_event_for_test(
            &ctx,
            DeskEvent::MessagesLoaded {
                request_seq: seq,
                mode,
                detail: Box::new(DeskThreadDetailResponse {
                    ok: true,
                    conversation: conv.clone(),
                    messages: vec![msg],
                    has_more: i < 2,
                    next_cursor: (i < 2).then(|| format!("older{i}")),
                    ..Default::default()
                }),
            },
        );
        if i == 0 {
            let out = render_frames(&ctx, bounds, &mut desk, vec![]);
            let pos = collect_text_rects(&out)
                .into_iter()
                .find(|(l, _)| l.contains("Hẹn chiều"))
                .expect("quote excerpt")
                .1
                .center();
            render_frames(&ctx, bounds, &mut desk, click_events(pos));
        }
    }
    assert_eq!(modes, ["older0", "older1"]);
    assert_eq!(desk.quote_jump_target_for_test(), Some("original"));
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let pos = collect_text_rects(&out)
        .into_iter()
        .find(|(l, _)| l.contains("Quay lại vị trí cũ"))
        .expect("return to reply")
        .1
        .center();
    render_frames(&ctx, bounds, &mut desk, click_events(pos));
    assert_eq!(desk.quote_jump_target_for_test(), Some("reply"));
    assert_eq!(desk.draft_text_for_test("quote"), "Giữ nguyên");
}

#[test]
fn parity82_ready_image_hides_only_photo_markers_and_retains_fallback() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 860.));
    let url = "/api/media/files/ready.png";
    for (caption, ready, expected) in [
        ("[Hình ảnh]", true, ""),
        ("[Photo] Mặt trước", true, "Mặt trước"),
        ("Ảnh [Photo] test", true, "Ảnh [Photo] test"),
        ("[Hình ảnh]", false, "[Hình ảnh]"),
    ] {
        let mut desk = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
        desk.seed_ready_image(&ctx, url, tiny_color_image(), tiny_png_bytes());
        desk.set_active_conv_and_messages(ready_conv("single", "ZALO", "Zalo"), vec![DeskMessage {
            id: "photo".into(), sender_origin: "CUSTOMER".into(), content_kind: "IMAGE".into(),
            caption_text: caption.into(), content_text: caption.into(),
            media_urls: if ready { vec![url.into()] } else { vec![] },
            ..Default::default()
        }]);
        let labels = collect_labels(&render_frames(&ctx, bounds, &mut desk, Vec::new()));
        assert_eq!(labels.iter().any(|l| l == caption), caption == expected, "{labels:?}");
        if !expected.is_empty() {
            assert!(labels.iter().any(|l| l == expected), "{labels:?}");
        }
    }
}

#[test]
fn parity82_group_crm_keeps_conversation_controls_without_customer_order() {
    let ctx = egui::Context::default();
    let mut conv = ready_conv("group82", "ZALO", "Zalo");
    conv.peer_kind = "GROUP".into();
    conv.customer_name = "CitiGroup 82".into();
    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    desk.set_active_conv_and_messages(conv, vec![]);
    desk.set_draft_text("group82", "Nháp nhóm");
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 1200.));
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let labels = collect_labels(&out);
    assert!(!labels.iter().any(|l| l.contains("Chốt đơn") || l.contains("Đơn nháp") || l.contains("Lịch sử đơn")));
    assert!(labels.iter().any(|l| l.contains("Hội thoại nhóm")));
    assert!(labels.iter().any(|l| l.contains("Nhãn hội thoại")));
    assert!(labels.iter().any(|l| l.contains("Ghi chú nội bộ")));
    assert_eq!(desk.draft_text_for_test("group82"), "Nháp nhóm");
}

#[test]
fn desk84_group_panel_acl_and_authoritative_four_photo_album() {
    let make_user = |view: bool, read_att: bool, allowed: &[&str]| {
        serde_json::from_value(serde_json::json!({
            "user_id": "usr_sale_84",
            "display_name": "Sale 84",
            "role": "SALE",
            "permissions": {"view": view, "send": true, "read_attachments": read_att},
            "account_scope_mode": "EXPLICIT",
            "allowed_account_ids": allowed,
        }))
        .unwrap()
    };
    let image_rects_in = |out: &egui::FullOutput, min_x: f32, max_x: f32| -> Vec<egui::Rect> {
        let mut rects = Vec::new();
        for cs in &out.shapes {
            let raw = match &cs.shape {
                egui::Shape::Mesh(m)
                    if m.texture_id != egui::TextureId::default() && !m.vertices.is_empty() =>
                {
                    let mut r = egui::Rect::NOTHING;
                    for v in &m.vertices {
                        r.extend_with(v.pos);
                    }
                    Some(r)
                }
                egui::Shape::Rect(rs) if rs.fill_texture_id() != egui::TextureId::default() => {
                    Some(rs.rect)
                }
                _ => None,
            };
            if let Some(r) = raw {
                let vis = r.intersect(cs.clip_rect);
                if vis.is_positive()
                    && vis.width() >= 30.0
                    && vis.height() >= 30.0
                    && vis.center().x >= min_x
                    && vis.center().x <= max_x
                {
                    rects.push(vis);
                }
            }
        }
        rects.sort_by(|a, b| a.top().total_cmp(&b.top()).then_with(|| a.left().total_cmp(&b.left())));
        rects
    };

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 1100.));
    let mut conv = ready_conv("group84", "ZALO", "Zalo");
    conv.peer_kind = "GROUP".into();
    conv.account_id = "acc_1".into();
    conv.customer_name = "CitiGroup 84".into();
    let base_ts = 1_735_689_600_000_i64;
    let pin_msg = DeskMessage {
        id: "pin84".into(),
        sender_origin: "CUSTOMER".into(),
        sender_id: "u_m1".into(),
        sender_name: "An".into(),
        content_kind: "TEXT".into(),
        content_text: "Nội quy nhóm 84".into(),
        is_pinned: true,
        created_at_ms: base_ts,
        created_at_vn: "09:00".into(),
        ..Default::default()
    };
    let ok_photo = DeskMessage {
        id: "p_ok".into(),
        sender_origin: "CUSTOMER".into(),
        sender_id: "u_m1".into(),
        sender_name: "An".into(),
        content_kind: "IMAGE".into(),
        media_urls: vec!["/api/media/files/g84_ok.png".into()],
        created_at_ms: base_ts + 1000,
        created_at_vn: "09:01".into(),
        ..Default::default()
    };
    let sticker_msg = DeskMessage {
        id: "p_stk".into(),
        sender_origin: "CUSTOMER".into(),
        sender_id: "u_m1".into(),
        sender_name: "An".into(),
        content_kind: "STICKER".into(),
        media_urls: vec!["/api/media/files/g84_stk.png".into()],
        created_at_ms: base_ts + 2000,
        created_at_vn: "09:02".into(),
        ..Default::default()
    };
    let failed_photo = DeskMessage {
        id: "p_fail".into(),
        sender_origin: "HUMAN_CHATWOOT".into(),
        sender_name: "Sale 84".into(),
        content_kind: "IMAGE".into(),
        media_urls: vec!["/api/media/files/g84_fail.png".into()],
        delivery_status: "failed".into(),
        created_at_ms: base_ts + 3000,
        created_at_vn: "09:03".into(),
        ..Default::default()
    };
    let file_msg = DeskMessage {
        id: "f_ok".into(),
        sender_origin: "CUSTOMER".into(),
        sender_id: "u_m1".into(),
        sender_name: "An".into(),
        content_kind: "FILE".into(),
        attachments: vec![
            zalo_rust::citilap_bridge::DeskAttachment {
                kind: "FILE".into(),
                file_name: "bao-gia.pdf".into(),
                url: "/api/media/files/g84_doc.pdf".into(),
                ..Default::default()
            },
            zalo_rust::citilap_bridge::DeskAttachment {
                kind: "FILE".into(),
                file_name: "bi-mat.pdf".into(),
                ..Default::default()
            },
        ],
        created_at_ms: base_ts + 4000,
        created_at_vn: "09:04".into(),
        ..Default::default()
    };

    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    let rx = desk.attach_mock_cmd_channel();
    desk.set_connected_and_bootstrap(true, true);
    desk.set_current_user_for_test(Some(make_user(true, true, &["acc_1"])));
    for u in [
        "/api/media/files/g84_ok.png",
        "/api/media/files/g84_stk.png",
        "/api/media/files/g84_fail.png",
    ] {
        desk.seed_ready_image(
            &ctx,
            u,
            egui::ColorImage::filled([120, 80], egui::Color32::from_rgb(90, 140, 200)),
            vec![],
        );
    }
    desk.set_active_conv_and_messages(
        conv.clone(),
        vec![pin_msg, ok_photo, sticker_msg, failed_photo, file_msg],
    );
    desk.set_draft_text("group84", "Nháp nhóm 84");
    while rx.try_recv().is_ok() {}

    let labels_in = |out: &egui::FullOutput, min_x: f32, max_x: f32| -> Vec<String> {
        collect_text_rects(out)
            .into_iter()
            .filter(|(_, r)| r.center().x >= min_x && r.center().x <= max_x)
            .map(|(text, _)| text)
            .collect()
    };
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let labels = labels_in(&out, bounds.width() * 0.68, bounds.width());
    assert!(labels.iter().any(|l| l.contains("Thông tin nhóm · Đã tải")));
    assert!(labels.iter().any(|l| l.contains("bao-gia.pdf")));
    assert!(!labels.iter().any(|l| l.contains("bi-mat.pdf")));
    let right_thumbs = image_rects_in(&out, bounds.width() * 0.68, bounds.width());
    assert_eq!(right_thumbs.len(), 1, "only valid non-sticker non-failed photo should appear");

    render_frames(&ctx, bounds, &mut desk, click_events(right_thumbs[0].center()));
    assert_eq!(desk.quote_jump_target_for_test(), Some("p_ok"));
    assert!(!rx.try_iter().any(|cmd| matches!(
        cmd,
        DeskCmd::SendMessage { .. } | DeskCmd::FetchImage { .. }
    )));

    desk.set_current_user_for_test(Some(make_user(true, false, &["acc_1"])));
    let no_att_out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let no_att_labels = labels_in(&no_att_out, bounds.width() * 0.68, bounds.width());
    assert!(no_att_labels.iter().any(|l| l.contains("Thông tin nhóm · Đã tải")));
    assert!(no_att_labels.iter().any(|l| l.contains("Nội quy nhóm 84")));
    assert!(!no_att_labels.iter().any(|l| l.contains("bao-gia.pdf")));
    assert_eq!(image_rects_in(&no_att_out, bounds.width() * 0.68, bounds.width()).len(), 0);

    desk.set_current_user_for_test(Some(make_user(true, true, &["acc_other"])));
    let out_scope_labels = collect_labels(&render_frames(&ctx, bounds, &mut desk, vec![]));
    assert!(!out_scope_labels.iter().any(|l| l.contains("Thông tin nhóm · Đã tải")));

    desk.set_current_user_for_test(Some(make_user(false, true, &["acc_1"])));
    let no_view_labels = collect_labels(&render_frames(&ctx, bounds, &mut desk, vec![]));
    assert!(!no_view_labels.iter().any(|l| l.contains("Thông tin nhóm · Đã tải")));

    desk.set_current_user_for_test(Some(make_user(true, true, &["acc_1"])));
    desk.set_connected_and_bootstrap(false, true);
    let offline_labels = collect_labels(&render_frames(&ctx, bounds, &mut desk, vec![]));
    assert!(!offline_labels.iter().any(|l| l.contains("Thông tin nhóm · Đã tải")));

    let mk_album = |total: usize| -> Vec<DeskMessage> {
        (0..total)
            .map(|idx| DeskMessage {
                id: format!("alb4_{idx}"),
                sender_origin: "CUSTOMER".into(),
                sender_id: "u_verified".into(),
                sender_name: "Minh".into(),
                content_kind: "IMAGE".into(),
                caption_text: "[Hình ảnh]".into(),
                media_urls: vec![format!("/api/media/files/a84_{idx}.png")],
                media_metadata: Some(
                    serde_json::from_value(serde_json::json!({
                        "album_layout": {"id": "lay84", "index": idx, "total": 4}
                    }))
                    .unwrap(),
                ),
                created_at_ms: base_ts + (idx as i64) * 1000,
                created_at_vn: "09:10".into(),
                ..Default::default()
            })
            .collect()
    };
    let four = mk_album(4);
    let incomplete = mk_album(3);
    // Group photo albums require matching nonblank stable sender_id across every cell (M2 / F04).
    let mut nine = mk_album(9);
    let grid_ctx = egui::Context::default();
    let mut grid = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    grid.set_connected_and_bootstrap(true, true);
    grid.set_current_user_for_test(Some(make_user(true, true, &["acc_1"])));
    for (idx, photo) in nine.iter_mut().enumerate() {
        photo.sender_id = "member_9".into();
        photo.external_msg_id = format!("external_{idx}");
        photo.created_at_ms = base_ts + idx as i64 * 106;
        photo.media_metadata.as_mut().unwrap().album_layout.as_mut().unwrap().total = 9;
        grid.seed_ready_image(
            &grid_ctx, &photo.media_urls[0],
            egui::ColorImage::filled([120, 160], egui::Color32::from_rgb(30 + idx as u8 * 20, 120, 170)),
            vec![1, 2, 3],
        );
    }
    let runs = |msgs: &[DeskMessage]| DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(msgs, true);
    assert_eq!(runs(&nine), [9, 0, 0, 0, 0, 0, 0, 0, 0]);
    // Negative controls: missing UID, whitespace UID, placeholder UID ("0"), and mixed UID never group.
    for bad_uid in ["", "   ", "0", "unknown"] {
        let mut no_uid = nine.clone();
        for photo in &mut no_uid {
            photo.sender_id = bad_uid.into();
        }
        assert_eq!(runs(&no_uid), [1; 9], "group album must reject sender_id={bad_uid:?}");
    }
    for case in 0..6 {
        let mut broken = nine.clone();
        match case {
            0 => broken[2].sender_id = "different".into(),
            1 => broken[3].sender_id = "   ".into(),
            2 => broken[4].external_msg_id = broken[0].external_msg_id.clone(),
            3 => broken[5].is_recalled = true,
            4 => broken[6].media_metadata = None,
            _ => broken[7].sender_origin = "HUMAN_CHATWOOT".into(),
        }
        assert_eq!(runs(&broken), [1; 9], "case {case} must not group");
    }
    grid.set_active_conv_and_messages(conv.clone(), nine);
    let out = render_frames(&grid_ctx, bounds, &mut grid, vec![]);
    let labels = collect_labels(&out);
    assert!(labels.iter().any(|l| l == "9 ảnh"));
    assert!(labels.iter().any(|l| l.contains("Tải tất cả")));
    let tiles = image_rects_in(&out, 0.0, bounds.width() * 0.72);
    assert_eq!(tiles.len(), 9);
    for (i, tile) in tiles.iter().enumerate() {
        assert!((tile.top() - tiles[i / 3 * 3].top()).abs() < 1.0);
        assert!((tile.left() - tiles[i % 3].left()).abs() < 1.0);
        assert!((tile.width() - tile.height()).abs() <= 2.0);
    }
    grid.sync_native(NativeZaloSnapshot {
        logged_in: true, user_uin: "111".into(), ..Default::default()
    });
    grid.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        is_master_token: true, ..Default::default()
    }));
    let mut reversed = four.clone();
    reversed.reverse();
    assert_eq!(runs(&reversed), [4, 0, 0, 0]);
    reversed[2].media_metadata = reversed[1].media_metadata.clone();
    assert_eq!(runs(&reversed), [1, 1, 1, 1]);
    let mut selected = four.clone();
    selected[2].external_msg_id = "777".into();
    grid.set_active_conv_and_messages(conv.clone(), selected);
    let out = render_frames(&grid_ctx, bounds, &mut grid, vec![]);
    let tiles = image_rects_in(&out, 0.0, bounds.width() * 0.72);
    assert_eq!(tiles.len(), 4);
    render_frames(&grid_ctx, bounds, &mut grid, vec![egui::Event::PointerMoved(tiles[2].center())]);
    let out = render_frames(&grid_ctx, bounds, &mut grid, vec![]);
    let more = collect_text_rects(&out).into_iter().find(|(t,_)| t == "•••").unwrap().1.center();
    assert!(tiles[2].contains(more));
    render_frames(&grid_ctx, bounds, &mut grid, click_events(more));
    let menu = render_frames(&grid_ctx, bounds, &mut grid, vec![]);
    let save = collect_text_rects(&menu).into_iter().find(|(t, _)| t == "Lưu riêng trong phiên Desk").unwrap().1.center();
    render_frames(&grid_ctx, bounds, &mut grid, click_events(save));
    assert!(grid.is_saved_in_session_for_test("alb4_2"));
    assert!(!grid.is_saved_in_session_for_test("alb4_1"));
    assert_eq!(grid.pending_zalo_actions_len(), 0);
    assert!(grid.image_viewer_state().is_none());
    assert_eq!(DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&four, true), vec![4, 0, 0, 0]);
    assert_eq!(DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&incomplete, true), vec![1, 1, 1]);

    // F03: Both 4-landscape and 4-portrait valid group albums render a stable 2x2 grid (no 2+1+1 drift).
    for dims in [[300usize, 112usize], [112usize, 300usize]] {
        let c = egui::Context::default();
        let mut d = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
        d.set_connected_and_bootstrap(true, true);
        d.set_current_user_for_test(Some(make_user(true, true, &["acc_1"])));
        for idx in 0..4 {
            d.seed_ready_image(
                &c,
                &format!("/api/media/files/a84_{idx}.png"),
                egui::ColorImage::filled(dims, egui::Color32::from_rgb(120, 160, 200)),
                vec![],
            );
        }
        d.set_active_conv_and_messages(conv.clone(), four.clone());
        d.set_draft_text("group84", "Nháp nhóm 84");
        let render = render_frames(&c, bounds, &mut d, vec![]);
        assert!(collect_labels(&render).iter().any(|l| l == "4 ảnh"));
        let tiles = image_rects_in(&render, 0.0, bounds.width() * 0.72);
        assert_eq!(tiles.len(), 4);
        assert!((tiles[0].top() - tiles[1].top()).abs() <= 1.0);
        assert!((tiles[2].top() - tiles[3].top()).abs() <= 1.0);
        assert!(tiles[2].top() > tiles[0].bottom());
        assert!((tiles[0].width() - tiles[2].width()).abs() <= 2.0);
        assert_eq!(d.draft_text_for_test("group84"), "Nháp nhóm 84");
    }
    assert_eq!(desk.draft_text_for_test("group84"), "Nháp nhóm 84");
}

#[test]
fn desk_host_hover_and_context_menu_target_the_selected_message() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 880.0));
    let mut harness = DeskNativeZaloTestHarness::new(vec![], vec![]);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true, user_uin: "111".into(), ..Default::default()
    });
    harness.set_current_user_for_test(Some(serde_json::from_value(serde_json::json!({
        "user_id": "owner", "role": "OWNER", "is_master_token": true
    })).unwrap()));
    let mut conv = ready_conv("con", "ZALO", "Zalo");
    conv.peer_kind = "GROUP".into();
    harness.set_active_conv_and_messages(conv, vec![DeskMessage {
        id: "bridge1".into(), external_msg_id: "900".into(),
        sender_origin: "CUSTOMER".into(), content_text: "ACTION_TARGET".into(),
        ..Default::default()
    }]);
    let out = render_frames(&ctx, bounds, &mut harness, vec![]);
    let pos = collect_text_rects(&out).into_iter().find(|(t,_)| t == "ACTION_TARGET").unwrap().1.center();
    render_frames(&ctx, bounds, &mut harness, vec![egui::Event::PointerMoved(pos)]);
    let out = render_frames(&ctx, bounds, &mut harness, vec![]);
    let more = collect_text_rects(&out).into_iter().find(|(t,_)| t == "•••").unwrap().1.center();
    assert_eq!(harness.pending_zalo_actions_len(), 0);
    render_frames(&ctx, bounds, &mut harness, click_events(more));
    let menu = render_frames(&ctx, bounds, &mut harness, vec![]);
    let hide = collect_text_rects(&menu).into_iter().find(|(t, _)| t.starts_with("Ẩn trong phiên")).unwrap().1.center();
    render_frames(&ctx, bounds, &mut harness, click_events(hide));
    let confirm = render_frames(&ctx, bounds, &mut harness, vec![]);
    let yes = collect_text_rects(&confirm).into_iter().find(|(t, _)| t.starts_with("Xác nhận ẩn")).unwrap().1.center();
    render_frames(&ctx, bounds, &mut harness, click_events(yes));
    let hidden = render_frames(&ctx, bounds, &mut harness, vec![]);
    assert!(!collect_labels(&hidden).iter().any(|l| l == "ACTION_TARGET"));
    let restore = collect_text_rects(&hidden).into_iter().find(|(t, _)| t.contains("Hiện lại")).unwrap().1.center();
    render_frames(&ctx, bounds, &mut harness, click_events(restore));
    assert!(collect_labels(&render_frames(&ctx, bounds, &mut harness, vec![])).iter().any(|l| l == "ACTION_TARGET"));
    assert_eq!(harness.pending_zalo_actions_len(), 0);
}

#[test]
fn p11_menu_actions_stay_on_bridge_and_forward_needs_confirmation() {
    use zalo_rust::citilap_bridge::{ChatAction, ChatReply, DeskEvent, ForwardPreview};
    for operation in ["forward", "reaction", "copy", "copy_after_switch"] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 880.));
        let source = ready_conv("src", "ZALO", "Zalo");
        let mut dst = ready_conv("dst", "ZALO", "Zalo");
        dst.customer_name = "DESTINATION".into();
        let mut desk = DeskNativeZaloTestHarness::new(vec![source.clone(), dst], vec![]);
        desk.set_connected_and_bootstrap(true, true);
        desk.set_active_conv_and_messages(source, vec![DeskMessage {
            id: "chosen".into(), sender_origin: "CUSTOMER".into(), content_text: "SOURCE_TEXT".into(),
            can_react: true, can_forward_text: true, ..Default::default()
        }]);
        let rx = desk.attach_mock_cmd_channel();
        let find = |out: &egui::FullOutput, needle: &str| {
            collect_text_rects(out).into_iter().find(|(t,_)| t == needle)
                .unwrap_or_else(|| panic!("missing {needle}: {:?}", collect_labels(out))).1.center()
        };
        let pos = find(&render_frames(&ctx, bounds, &mut desk, vec![]), "SOURCE_TEXT");
        let mut events = click_events(pos);
        for e in &mut events {
            if let egui::Event::PointerButton { button, .. } = e { *button = egui::PointerButton::Secondary; }
        }
        render_frames(&ctx, bounds, &mut desk, events);
        let menu = render_frames(&ctx, bounds, &mut desk, vec![]);
        let button = find(&menu, match operation {
            "reaction" => "Bỏ cảm xúc",
            "forward" => "Chuyển tiếp…",
            _ => "Sao chép nội dung",
        });
        render_frames(&ctx, bounds, &mut desk, click_events(button));
        let next = || rx.try_iter().find_map(|cmd| match cmd {
            DeskCmd::ChatAction(_, seq, action) => Some((seq, action)),
            _ => None,
        });
        if operation.starts_with("copy") {
            let (seq, cmd) = next().unwrap();
            assert!(matches!(cmd, ChatAction::Copy {cid, mid} if cid == "src" && mid == "chosen"));
            let copied = || ctx.output(|o| o.commands.iter().any(|c| matches!(c,
                egui::OutputCommand::CopyText(s) if s == "fresh")));
            assert!(!copied());
            if operation == "copy_after_switch" {
                desk.select_thread("dst");
            }
            desk.apply_event_for_test(&ctx, DeskEvent::ChatReply(seq, ChatReply::Copy("fresh".into())));
            assert_eq!(copied(), operation == "copy");
        } else if operation == "reaction" {
            assert!(matches!(next(), Some((_, ChatAction::Reaction {cid, mid, icon,..}))
                if cid == "src" && mid == "chosen" && icon == "clear"));
        } else {
            assert!(next().is_none());
            let picker = render_frames(&ctx, bounds, &mut desk, vec![]);
            let pos = find(&picker, "CitiLap Sale · DESTINATION");
            render_frames(&ctx, bounds, &mut desk, click_events(pos));
            let (seq, req) = next().unwrap();
            assert!(matches!(req, ChatAction::Forward {target,ticket,..} if target == "dst" && ticket.is_empty()));
            let preview = ForwardPreview {target_id:"dst".into(), account:"Nick B".into(),
                recipient:"Lan".into(), text:"Filtered text".into(), group:false, client_request_id:"r".into()};
            desk.apply_event_for_test(&ctx, DeskEvent::ChatReply(seq, ChatReply::Preview(preview, "ticket".into())));
            let out = render_frames(&ctx, bounds, &mut desk, vec![]);
            find(&out, "Filtered text");
            find(&out, "Nick gửi · Nick B");
            assert!(next().is_none());
            render_frames(&ctx, bounds, &mut desk, click_events(find(&out, "Xác nhận chuyển tiếp")));
            assert!(matches!(next(), Some((_, ChatAction::Forward {cid,mid,target,ticket}))
                if cid == "src" && mid == "chosen" && target == "dst" && ticket == "ticket"));
        }
        assert_eq!(desk.pending_zalo_actions_len(), 0);
        assert!(next().is_none());
    }
}

#[test]
fn native_action_lookup_rejects_ambiguous_or_missing_ids() {
    use zalo_rust::message_navigation::unique_reference_index;
    let first = ChatMessage { id: "101".into(), ..Default::default() };
    let second = ChatMessage { id: "102".into(), client_message_id: "101".into(), ..Default::default() };
    let rows = [first, second];
    assert_eq!(unique_reference_index(&rows, "101"), None);
    assert_eq!(unique_reference_index(&rows, "103"), None);
    assert_eq!(unique_reference_index(&rows, "102"), Some(1));
}

#[test]
fn desk_inline_find_folds_vietnamese_and_skips_recalled_messages() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 900.));
    let mut desk = DeskNativeZaloTestHarness::new(vec![], vec![]);
    desk.set_active_conv_and_messages(ready_conv("find", "ZALO", "Zalo"),
        (0..3).map(|i| DeskMessage {
            id: format!("m{i}"), content_text: format!("Điện thoại {i}"),
            sender_origin: "CUSTOMER".into(), is_recalled: i == 2, ..Default::default()
        }).collect());
    desk.set_draft_text("find", "Nháp");
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let button = collect_text_rects(&out).into_iter().find(|(s,_)| s.contains("Tìm tin")).unwrap().1;
    render_frames(&ctx, bounds, &mut desk, click_events(button.center()));
    let out = render_frames(&ctx, bounds, &mut desk, vec![egui::Event::Text("dien thoai".into())]);
    assert_eq!(desk.quote_jump_target_for_test(), Some("m1"));
    let up = collect_text_rects(&out).into_iter().find(|(s,_)| s == "↑").unwrap().1;
    render_frames(&ctx, bounds, &mut desk, click_events(up.center()));
    assert_eq!(desk.quote_jump_target_for_test(), Some("m0"));
    assert_eq!(desk.draft_text("find"), "Nháp");
    desk.set_active_conv_and_messages(ready_conv("other", "ZALO", "Zalo"), vec![]);
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    assert!(!collect_labels(&out).iter().any(|s| s.contains("dien thoai")));
}

#[test]
fn desk_native_group_metadata_and_album_require_matching_account() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 1050.));
    let mut conv = ready_conv("group", "ZALO", "Zalo");
    conv.peer_kind = "GROUP".into();
    conv.account_id = "acc".into();
    conv.customer_name = "Nhóm 123".into();
    conv.external_thread_id = "zalo:conn:123".into();
    let conn = DeskConnectionInfo {
        id: "conn".into(), enabled: true, status: "CONNECTED".into(),
        external_id: Some("888".into()), account_id: Some("acc".into()),
        connector_type: "zalo_ctdozlite".into(), ..Default::default()
    };
    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![conn]);
    desk.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        is_master_token: true, ..Default::default()
    }));
    let mut g = Thread { id: "123".into(), name: "Nhóm kiểm thử".into(), is_group: true, ..Default::default() };
    g.presentation.member_count = Some(25);
    let mut rows = vec![];
    for i in 0..4 {
        let id = format!("9{i}");
        let url = format!("/api/media/files/a{i}.png");
        desk.seed_ready_image(&ctx, &url, tiny_color_image(), tiny_png_bytes());
        rows.push(DeskMessage {
            id: format!("bridge{i}"), external_msg_id: id.clone(), sender_origin: "CUSTOMER".into(),
            sender_id: "100".into(), content_kind: "IMAGE".into(), media_urls: vec![url],
            ..Default::default()
        });
        g.messages.push(ChatMessage {
            id, sender: "An".into(), text: "[Hình ảnh]".into(),
            media_group: Some(zalo_rust::chat::MediaGroupLayout { id:"album".into(), index:3-i, total:4 }),
            ..Default::default()
        });
    }
    desk.sync_native(NativeZaloSnapshot {
        logged_in: true, user_uin: "888".into(), threads: vec![g.clone()], ..Default::default()
    });
    desk.set_active_conv_and_messages(conv.clone(), rows.clone());
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let labels = collect_labels(&out);
    assert_eq!(desk.threads().iter().find(|t| t.id == "group").unwrap().customer_name, "Nhóm kiểm thử");
    assert!(labels.iter().any(|t| t.contains("25 thành viên")));
    assert!(labels.iter().any(|t| t == "4 ảnh"));
    let mut tiles: Vec<_> = out.shapes.iter().filter_map(|shape| match &shape.shape {
        egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default()
            && r.rect.width() >= 60.0 => Some(r.rect),
        egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default()
            && m.calc_bounds().width() >= 60.0 => Some(m.calc_bounds()),
        _ => None,
    }).collect();
    tiles.retain(|tile| tile.center().x < bounds.width() * 0.72);
    tiles.sort_by(|a, b| a.top().total_cmp(&b.top()).then_with(|| a.left().total_cmp(&b.left())));
    assert_eq!(tiles.len(), 4);
    render_frames(&ctx, bounds, &mut desk, click_events(tiles[0].center()));
    let viewer = desk.image_viewer_state().unwrap();
    assert_eq!(viewer.index, 0);
    assert_eq!(viewer.urls, rows.iter().rev().map(|r| r.media_urls[0].clone()).collect::<Vec<_>>());
    render_frames(&ctx, bounds, &mut desk, vec![egui::Event::Key {
        key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default(),
    }]);
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    let open = collect_text_rects(&out).into_iter().find(|(s,_)| s == "Chat Zalo gốc").unwrap().1;
    render_frames(&ctx, bounds, &mut desk, click_events(open.center()));
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    assert!(collect_labels(&out).iter().any(|t| t.contains("Chat Desk")));
    desk.sync_native(NativeZaloSnapshot {
        logged_in: true, user_uin: "999".into(), threads: vec![g], ..Default::default()
    });
    let out = render_frames(&ctx, bounds, &mut desk, vec![]);
    assert!(!collect_labels(&out).iter().any(|t| t.contains("25 thành viên") || t == "4 ảnh"));
}

#[test]
fn desk_bridge_group_header_member_count_crm_alias_and_account_separator() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0));

    let render_bridge_group = |payload: serde_json::Value| -> Vec<String> {
        let thread: DeskThread = serde_json::from_value(payload).expect("valid Bridge DeskThread");
        let mut desk = DeskNativeZaloTestHarness::new(vec![thread.clone()], vec![]);
        desk.set_active_conv_and_messages(thread, vec![]);
        collect_labels(&render_frames(&ctx, bounds, &mut desk, vec![]))
    };

    // 1. Official member_count=25 + distinct padded crm_alias + padded account_name -> trimmed badge & separator, no native group needed.
    let labels_full = render_bridge_group(serde_json::json!({
        "id": "conv_br_25",
        "customer_name": "  Nhóm Nguồn A  ",
        "crm_alias": "  Khách VIP Laptop  ",
        "external_thread_id": "zalo:conn_1:88001",
        "channel_type": "ZALO",
        "channel_short": "Zalo",
        "peer_kind": "GROUP",
        "member_count": 25,
        "account_id": "acc_1",
        "account_name": "  Zalo Sale A  ",
        "handoff_state": "HUMAN_ACTIVE"
    }));
    assert!(labels_full.iter().any(|l| l == "CRM: Khách VIP Laptop"), "{labels_full:?}");
    assert!(labels_full.iter().any(|l| l == "25 thành viên · Zalo Sale A"), "{labels_full:?}");

    // 2. Official member_count=25 + whitespace account_name -> NO trailing middot; whitespace crm_alias -> NO CRM badge.
    let labels_no_acc = render_bridge_group(serde_json::json!({
        "id": "conv_br_no_acc",
        "customer_name": "Nhóm Nguồn B",
        "crm_alias": "   ",
        "external_thread_id": "zalo:conn_1:88002",
        "channel_type": "ZALO",
        "channel_short": "Zalo",
        "peer_kind": "GROUP",
        "member_count": 25,
        "account_id": "acc_1",
        "account_name": "   ",
        "handoff_state": "HUMAN_ACTIVE"
    }));
    assert!(labels_no_acc.iter().any(|l| l == "25 thành viên"), "{labels_no_acc:?}");
    assert!(!labels_no_acc.iter().any(|l| l.contains("25 thành viên ·")), "{labels_no_acc:?}");
    assert!(!labels_no_acc.iter().any(|l| l.starts_with("CRM:")), "{labels_no_acc:?}");

    // 3. Missing (null) and zero member_count -> unknown fallback; duplicate crm_alias (after trim) -> NO CRM badge.
    for raw_count in [serde_json::Value::Null, serde_json::json!(0)] {
        let labels_unknown = render_bridge_group(serde_json::json!({
            "id": "conv_br_unk",
            "customer_name": "  Nhóm Trùng Tên  ",
            "crm_alias": "Nhóm Trùng Tên",
            "external_thread_id": "zalo:conn_1:88003",
            "channel_type": "ZALO",
            "channel_short": "Zalo",
            "peer_kind": "GROUP",
            "member_count": raw_count,
            "account_id": "acc_1",
            "account_name": "Zalo Sale B",
            "handoff_state": "HUMAN_ACTIVE"
        }));
        assert!(labels_unknown.iter().any(|l| l == "Chưa đồng bộ số thành viên · Zalo Sale B"), "{labels_unknown:?}");
        assert!(!labels_unknown.iter().any(|l| l.contains("0 thành viên")), "{labels_unknown:?}");
        assert!(!labels_unknown.iter().any(|l| l.starts_with("CRM:")), "{labels_unknown:?}");
    }

    // 4. Unknown member_count + whitespace account_name -> clean fallback without trailing middot.
    let labels_unk_no_acc = render_bridge_group(serde_json::json!({
        "id": "conv_br_unk_no_acc",
        "customer_name": "Nhóm Chưa Đồng Bộ",
        "crm_alias": "",
        "external_thread_id": "zalo:conn_1:88004",
        "channel_type": "ZALO",
        "channel_short": "Zalo",
        "peer_kind": "GROUP",
        "member_count": null,
        "account_id": "acc_1",
        "account_name": "  ",
        "handoff_state": "HUMAN_ACTIVE"
    }));
    assert!(labels_unk_no_acc.iter().any(|l| l == "Chưa đồng bộ số thành viên"), "{labels_unk_no_acc:?}");
    assert!(!labels_unk_no_acc.iter().any(|l| l.contains("Chưa đồng bộ số thành viên ·")), "{labels_unk_no_acc:?}");
}
