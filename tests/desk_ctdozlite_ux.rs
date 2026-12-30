use eframe::egui;
use serde_json::json;
use zalo_rust::citilap_bridge::{
    build_native_zalo_thread_and_messages, build_unified_threads,
    decode_bounded_image_with_generation, is_desk_document_previewable, is_safe_https_external_url,
    is_video_thumbnail_url, make_native_zalo_conv_id, parse_desk_document_preview,
    parse_desk_document_preview_if_current, parse_post_delivery_outcome,
    read_bounded_stream_cancellable, resolve_desk_file_name, resolve_desk_quote_target_index,
    resolve_document_fetch_target, sanitize_desk_image_filename, DeskAccount, DeskBootstrap,
    DeskBoundedLru, DeskBoundedReadError, DeskCapabilities, DeskConnectionInfo, DeskEvent,
    DeskImageFetchTarget, DeskImageViewerState, DeskMessage, DeskSafetyState, DeskSendBlockReason,
    DeskThread, DeskThreadDetailResponse, MessagesLoadedEffect, NativeZaloSnapshot,
    OutboundActionKind, ThreadQuery, DESK_QUICK_EMOJIS, MAX_AVATAR_CACHE_ENTRIES,
    MAX_FETCH_DOCUMENT_BYTES, MAX_IMAGE_CACHE_ENTRIES, MAX_IMAGE_CACHE_RAW_BYTES,
    NATIVE_ZALO_READY_HANDOFF_LABEL,
};
use zalo_rust::gui::{
    image_viewer_wheel_zoom, render_desk_for_test, DeskNativeZaloTestHarness,
    IMAGE_VIEWER_WHEEL_ZOOM_STEP,
};
use zalo_rust::media_resources::RequestGeneration;
use zalo_rust::photo_album_layout::{
    album_columns, album_grid_width, album_row_plan, collapse_limit, row_height, row_tile_widths,
    visible_tiles,
};

fn tiny_png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(6, 4, image::Rgba([30, 120, 210, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("encode tiny png");
    out.into_inner()
}

fn tiny_color_image() -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([6, 4], &vec![180u8; 6 * 4 * 4])
}

fn ready_thread_state(conv_id: &str, stop_all: bool, handoff_state: &str) -> DeskSafetyState {
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all,
        ..Default::default()
    });
    let conv = DeskThread {
        id: conv_id.to_string(),
        customer_name: "Khách Laptop".to_string(),
        channel_type: "FANPAGE".to_string(),
        channel_short: "Fanpage".to_string(),
        handoff_state: handoff_state.to_string(),
        handoff_version: Some(1),
        context_version: Some(1),
        capabilities: DeskCapabilities {
            send_text: true,
            send_media: true,
            approve_draft: handoff_state != "HUMAN_ACTIVE",
            private_reply: false,
            spec_card: true,
            quote: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let seq = state.select_thread(conv_id.to_string());
    let detail = DeskThreadDetailResponse {
        ok: true,
        conversation: conv,
        messages: Vec::new(),
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded(seq, detail),
        MessagesLoadedEffect::Applied { .. }
    ));
    state
}

fn collect_text_labels(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn request_generation_cancels_stale_media_and_lru_stays_bounded_at_48() {
    let gen = RequestGeneration::default();
    let old_ticket = gen.capture();
    let png = tiny_png_bytes();

    let (img, raw) = decode_bounded_image_with_generation(&png, &gen, old_ticket)
        .expect("current ticket decodes");
    assert_eq!(img.resolution(), [6, 4]);
    assert_eq!(*raw, png);

    let doc_ok = parse_desk_document_preview_if_current(b"Xin chao CitiLap", "baogia.txt", &gen, old_ticket)
        .expect("current ticket parses document");
    assert!(doc_ok.error.is_none());
    assert!(doc_ok.text.contains("CitiLap"));

    gen.cancel();
    assert!(!gen.is_current(old_ticket));
    assert!(decode_bounded_image_with_generation(&png, &gen, old_ticket).is_none());
    assert!(
        parse_desk_document_preview_if_current(b"Xin chao", "baogia.txt", &gen, old_ticket)
            .is_none()
    );

    let new_ticket = gen.capture();
    assert!(gen.is_current(new_ticket));
    assert!(decode_bounded_image_with_generation(&png, &gen, new_ticket).is_some());

    assert_eq!(MAX_IMAGE_CACHE_ENTRIES, 48);
    let mut cache: DeskBoundedLru<usize> = DeskBoundedLru::new(MAX_IMAGE_CACHE_ENTRIES);
    for i in 0..70 {
        cache.insert(format!("img_{i}"), i);
        assert!(cache.len() <= MAX_IMAGE_CACHE_ENTRIES);
    }
    assert_eq!(cache.len(), 48);
    assert!(!cache.contains_key("img_0"));
    assert!(!cache.contains_key("img_21"));
    assert!(cache.contains_key("img_22"));
    assert!(cache.contains_key("img_69"));

    assert_eq!(cache.get_touch("img_22"), Some(&22));
    let evicted = cache.insert("img_hot_new".to_string(), 999);
    assert_eq!(evicted, vec!["img_23".to_string()]);
    assert!(cache.contains_key("img_22"));
    assert!(!cache.contains_key("img_23"));
    assert_eq!(cache.keys_lru_order().last().map(String::as_str), Some("img_hot_new"));
}

#[test]
fn mosaic_photo_album_renders_for_2_4_9_and_20_images_at_narrow_and_desktop_widths() {
    assert_eq!(album_row_plan(2, album_columns(2)), vec![2]);
    assert_eq!(album_row_plan(4, album_columns(4)), vec![2, 2]);
    assert_eq!(album_row_plan(9, album_columns(9)), vec![3, 3, 3]);
    assert_eq!(collapse_limit(9), None);
    assert_eq!(collapse_limit(20), Some(16));
    assert_eq!(visible_tiles(20, false), (16, 5));
    assert_eq!(visible_tiles(20, true), (20, 0));
    for count in [2usize, 4, 9, 20] {
        let gw = album_grid_width(count, 380.0);
        let cols = album_columns(count);
        for row_cols in album_row_plan(count, cols) {
            let ws = row_tile_widths(row_cols, gw);
            assert_eq!(ws.len(), row_cols);
            assert!(row_height(row_cols, gw) > 0.0);
        }
    }

    for count in [2usize, 4, 9, 20] {
        for width in [480.0_f32, 1280.0_f32] {
            let ctx = egui::Context::default();
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0));
            let urls: Vec<String> = (0..count)
                .map(|i| format!("/api/media/files/album_{count}_{i}.png"))
                .collect();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| {
                    let conv = DeskThread {
                        id: "conv_album".into(),
                        customer_name: "Khách Album".into(),
                        channel_type: "FANPAGE".into(),
                        channel_short: "Fanpage".into(),
                        ..Default::default()
                    };
                    let mut state = ready_thread_state("conv_album", false, "HUMAN_ACTIVE");
                    state.active_conv = Some(conv.clone());
                    state.active_messages = vec![DeskMessage {
                        id: format!("m_alb_{count}"),
                        sender_origin: "CUSTOMER".into(),
                        sender_name: "Khách".into(),
                        content_kind: "IMAGE_LIST".into(),
                        caption_text: "Bộ ảnh thực tế máy".into(),
                        media_urls: urls.clone(),
                        created_at_ms: 1_735_689_600_000,
                        ..Default::default()
                    }];
                    render_desk_for_test(ui, vec![conv], state);
                },
            );
            output.textures_delta.clear();
            let labels = collect_text_labels(&output);
            let expected_count = format!("{count} ảnh");
            assert!(
                labels.iter().any(|l| l == &expected_count),
                "missing '{expected_count}' at width {width}: {labels:?}"
            );
            if count == 20 {
                assert!(
                    labels.iter().any(|l| l == "+5"),
                    "missing '+5' overflow badge at width {width}: {labels:?}"
                );
            }
        }
    }
}

#[test]
fn image_viewer_wheel_zoom_navigation_render_and_save_filename_sanitization() {
    let (z_up, acc_up) = image_viewer_wheel_zoom(1.0, 0.0, 40.0, 40.0);
    assert!((z_up - (1.0 + IMAGE_VIEWER_WHEEL_ZOOM_STEP)).abs() < f32::EPSILON);
    assert!(acc_up.abs() < f32::EPSILON);

    let (z_down, _) = image_viewer_wheel_zoom(1.0, 0.0, -40.0, 40.0);
    assert!((z_down - (1.0 - IMAGE_VIEWER_WHEEL_ZOOM_STEP)).abs() < f32::EPSILON);

    let (z_min, _) = image_viewer_wheel_zoom(0.25, 0.0, -400.0, 40.0);
    assert!((z_min - 0.25).abs() < f32::EPSILON);
    let (z_max, _) = image_viewer_wheel_zoom(8.0, 0.0, 400.0, 40.0);
    assert!((z_max - 8.0).abs() < f32::EPSILON);

    assert!(DeskImageViewerState::open(vec![], 0, "A".into(), "".into()).is_none());
    let mut viewer = DeskImageViewerState::open(
        vec![
            "/api/media/files/p1.png".into(),
            "/api/media/files/p2.png".into(),
            "/api/media/files/p3.png".into(),
        ],
        0,
        "Sale Lan".into(),
        "10:00 22/12".into(),
    )
    .expect("viewer created");
    assert!(!viewer.step_prev());
    assert!(viewer.step_next());
    assert_eq!(viewer.index, 1);
    assert!(viewer.step_next());
    assert_eq!(viewer.index, 2);
    assert!(!viewer.step_next());
    viewer.set_actual_size();
    assert!(!viewer.fit_mode);
    assert!((viewer.zoom - 1.0).abs() < f32::EPSILON);
    viewer.zoom_in();
    assert!((viewer.zoom - 1.25).abs() < f32::EPSILON);
    viewer.set_fit_screen();
    assert!(viewer.fit_mode);

    let png = tiny_png_bytes();
    assert_eq!(sanitize_desk_image_filename("../../etc/passwd", Some(&png)), "passwd.png");
    assert_eq!(
        sanitize_desk_image_filename("photo.png:Zone.Identifier", Some(&png)),
        "photo.png"
    );
    assert_eq!(
        sanitize_desk_image_filename("evil\0name.exe", Some(&[0xff, 0xd8, 0xff, 0xe0])),
        "evilname.jpg"
    );
    assert_eq!(sanitize_desk_image_filename("CON.png", Some(&png)), "citilap_image.png");
    let bad_chars = sanitize_desk_image_filename("a<b>c:d\"e/f\\g|h?i*j.webp?tok=1", None);
    assert!(!bad_chars.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*', '\0']));
    assert!(bad_chars.ends_with(".png") || bad_chars.ends_with(".webp"));

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.seed_ready_image(&ctx, "/api/media/files/v1.png", tiny_color_image(), png);
    harness.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        permissions: [("view".into(), true), ("read_attachments".into(), true)].into(),
        ..Default::default()
    }));
    harness.open_image_viewer(
        vec![
            "/api/media/files/v1.png".into(),
            "/api/media/files/v2.png".into(),
            "/api/media/files/v3.png".into(),
        ],
        0,
        "Khách A",
        "10:15",
    );
    assert_eq!(harness.image_cache_len(), 1);
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let mut output = egui::FullOutput::default();
    for _ in 0..2 {
        output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                harness.render_full_desk(ui);
            },
        );
        output.textures_delta.clear();
    }
    let labels = collect_text_labels(&output);
    for expected in ["1 / 3", "100%", "Vừa màn hình", "Sao chép ảnh", "Lưu ảnh..."] {
        assert!(
            labels.iter().any(|l| l.contains(expected)),
            "missing viewer control '{expected}' in {labels:?}"
        );
    }
}

#[test]
fn document_preview_url_gating_extract_text_sheets_visual_and_rendering() {
    let base = "http://127.0.0.1:8080";
    assert_eq!(
        resolve_document_fetch_target(base, "/api/media/files/spec.pdf"),
        Ok(DeskImageFetchTarget::BridgeRelative {
            full_url: "http://127.0.0.1:8080/api/media/files/spec.pdf".to_string()
        })
    );
    assert!(matches!(
        resolve_document_fetch_target(base, "https://content.pancake.vn/files/baogia.xlsx"),
        Ok(DeskImageFetchTarget::TrustedCdnHttps { .. })
    ));
    for unsafe_url in [
        "http://content.pancake.vn/files/baogia.pdf",
        "https://127.0.0.1/secret.pdf",
        "https://localhost/secret.pdf",
        "https://example.com/evil.pdf",
        "/api/media/files/../secret.pdf",
        "file:///etc/passwd",
    ] {
        assert!(
            resolve_document_fetch_target(base, unsafe_url).is_err(),
            "document SSRF URL must fail: {unsafe_url}"
        );
    }

    assert!(is_safe_https_external_url("https://example.com/doc.pdf"));
    assert!(!is_safe_https_external_url("http://example.com/doc.pdf"));
    assert!(!is_safe_https_external_url("https://127.0.0.1/doc.pdf"));
    assert!(is_desk_document_previewable("baogia.pdf", ""));
    assert!(is_desk_document_previewable("bang_gia.csv", ""));
    assert!(!is_desk_document_previewable("setup.exe", ""));

    let msg_csv = DeskMessage {
        content_kind: "FILE".into(),
        caption_text: "[Tệp đính kèm] bang_gia_thinkpad.csv".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_desk_file_name(&msg_csv, "https://content.pancake.vn/abc"),
        ("bang_gia_thinkpad.csv".to_string(), "csv".to_string())
    );

    let txt_doc = parse_desk_document_preview(b"ThinkPad X1 Carbon Gen 11\nGia: 24.900.000d", "info.txt");
    assert!(txt_doc.error.is_none());
    assert!(txt_doc.text.contains("ThinkPad X1"));

    let csv_doc = parse_desk_document_preview(b"SKU,Ten,Gia\nTP01,ThinkPad X1,24900000\n", "bang_gia.csv");
    assert!(csv_doc.error.is_none());
    assert_eq!(csv_doc.sheets.len(), 1);
    assert_eq!(csv_doc.sheets[0].rows.len(), 2);

    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="#0068ff"/></svg>"##;
    let svg_doc = parse_desk_document_preview(svg, "spec.svg");
    assert!(svg_doc.error.is_none());
    assert_eq!(svg_doc.visual_pages.len(), 1);

    let exe_doc = parse_desk_document_preview(b"MZ", "setup.exe");
    assert!(exe_doc.error.is_some());
    let corrupt_pdf = parse_desk_document_preview(b"not a pdf", "broken.pdf");
    assert!(corrupt_pdf.error.is_some());
    let big_bytes = vec![b'a'; MAX_FETCH_DOCUMENT_BYTES + 1];
    let big_doc = parse_desk_document_preview(&big_bytes, "huge.txt");
    assert!(big_doc.error.as_deref().is_some_and(|e| e.contains("16 MB")));

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let conv = DeskThread {
        id: "conv_doc".into(),
        customer_name: "Khách File".into(),
        channel_type: "ZALO".into(),
        channel_short: "Zalo".into(),
        ..Default::default()
    };
    harness.set_active_conv_and_messages(
        conv,
        vec![
            DeskMessage {
                id: "f_csv".into(),
                sender_origin: "CUSTOMER".into(),
                sender_name: "Khách".into(),
                content_kind: "FILE".into(),
                caption_text: "bao_gia.csv".into(),
                media_urls: vec!["https://content.pancake.vn/bao_gia.csv".into()],
                ..Default::default()
            },
            DeskMessage {
                id: "f_exe".into(),
                sender_origin: "CUSTOMER".into(),
                sender_name: "Khách".into(),
                content_kind: "FILE".into(),
                caption_text: "tool.exe".into(),
                media_urls: vec!["https://content.pancake.vn/tool.exe".into()],
                ..Default::default()
            },
        ],
    );
    harness.set_current_user_for_test(Some(zalo_rust::citilap_bridge::DeskCurrentUser {
        permissions: [("view".into(), true), ("read_attachments".into(), true)].into(),
        ..Default::default()
    }));
    harness.open_doc_viewer_parsed("https://content.pancake.vn/bao_gia.csv", csv_doc);
    let mut output = egui::FullOutput::default();
    for _ in 0..2 {
        output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                harness.render_full_desk(ui);
            },
        );
        output.textures_delta.clear();
    }
    let labels = collect_text_labels(&output);
    assert!(labels.iter().any(|l| l == "bao_gia.csv"));
    assert!(labels.iter().any(|l| l == "Xem trước"));
    assert!(labels.iter().any(|l| l == "Mở bản gốc"));
    assert!(labels.iter().any(|l| l == "ThinkPad X1"));
    assert!(labels.iter().any(|l| l == "24900000"));
}

#[test]
fn resolve_desk_quote_target_index_handles_ids_external_ids_missing_and_malformed_json() {
    let messages = vec![
        DeskMessage {
            id: "msg_local_1".into(),
            external_msg_id: "9001".into(),
            content_text: "Chào shop".into(),
            ..Default::default()
        },
        DeskMessage {
            id: "msg_local_2".into(),
            external_msg_id: "9002".into(),
            content_text: "Còn XPS 13 không?".into(),
            ..Default::default()
        },
    ];

    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!("msg_local_1")),
        Some(0)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!("9002")),
        Some(1)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!(9002)),
        Some(1)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!({"id": "msg_local_2"})),
        Some(1)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!({"external_msg_id": "9001"})),
        Some(0)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!({"msg_id": "9002"})),
        Some(1)
    );
    assert_eq!(
        resolve_desk_quote_target_index(&messages, &json!("older_unloaded_id")),
        None
    );

    for malformed in [
        json!(null),
        json!([]),
        json!(true),
        json!({}),
        json!({"id": ""}),
        json!({"id": {}}),
        json!({"id": [1, 2]}),
    ] {
        assert_eq!(resolve_desk_quote_target_index(&messages, &malformed), None);
    }
}

#[test]
fn composer_emoji_insertion_respects_isolation_sending_lock_and_safety_invariants() {
    assert!(DESK_QUICK_EMOJIS.len() >= 24);
    let mut state = ready_thread_state("conv_a", false, "HUMAN_ACTIVE");
    assert!(state.insert_draft_emoji("conv_a", "😊"));
    assert!(state.insert_draft_emoji("conv_a", "💻"));
    assert_eq!(state.draft("conv_a").text, "😊💻");
    assert!(state.draft("conv_b").text.is_empty());

    let req = state
        .prepare_send_message("conv_a", "Sale")
        .expect("send starts");
    assert!(state.is_sending("conv_a"));
    assert!(!state.insert_draft_emoji("conv_a", "🔥"));
    assert_eq!(state.draft("conv_a").text, "😊💻");

    let fail = parse_post_delivery_outcome(503, r#"{"detail":"down"}"#);
    state.apply_send_result(
        "conv_a",
        OutboundActionKind::SendMessage,
        &req.client_request_id,
        fail,
    );
    assert_eq!(state.draft("conv_a").text, "😊💻");
    assert_eq!(
        state.check_approve_draft("conv_a"),
        Err(DeskSendBlockReason::HumanActiveBlocksAi)
    );

    let stopped = ready_thread_state("conv_stop", true, "AI_DRAFT");
    assert_eq!(
        stopped.check_send_message("conv_stop"),
        Err(DeskSendBlockReason::StopAllActive)
    );

    for width in [480.0_f32, 1280.0_f32] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.0));
        let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
        let conv = DeskThread {
            id: "conv_emoji".into(),
            customer_name: "Khách Emoji".into(),
            channel_type: "FANPAGE".into(),
            channel_short: "Fanpage".into(),
            capabilities: DeskCapabilities {
                send_text: true,
                send_media: true,
                ..Default::default()
            },
            ..Default::default()
        };
        harness.set_active_conv_and_messages(conv, Vec::new());
        harness.set_emoji_popover_open(true);
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| {
                    harness.render_full_desk(ui);
                },
            );
            output.textures_delta.clear();
        }
        let labels = collect_text_labels(&output);
        assert!(
            labels.iter().any(|l| l == "Biểu tượng nhanh"),
            "missing emoji popover title at width {width}: {labels:?}"
        );
        assert!(
            labels.iter().any(|l| l == "😊"),
            "missing emoji button at width {width}: {labels:?}"
        );
    }
}

#[test]
fn read_bounded_stream_propagates_mid_stream_error_and_bounds() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let gen = RequestGeneration::default();
    let ticket = gen.capture();

    let mid_err_stream = futures_util::stream::iter(vec![
        Ok::<Vec<u8>, &'static str>(b"partial-chunk".to_vec()),
        Err("connection reset"),
    ]);
    let res = rt.block_on(read_bounded_stream_cancellable(
        None,
        1024,
        &gen,
        ticket,
        mid_err_stream,
    ));
    assert_eq!(res, Err(DeskBoundedReadError::EmptyOrIo));

    let ok_stream = futures_util::stream::iter(vec![
        Ok::<Vec<u8>, &'static str>(b"hello ".to_vec()),
        Ok(b"world".to_vec()),
    ]);
    assert_eq!(
        rt.block_on(read_bounded_stream_cancellable(
            Some(11),
            1024,
            &gen,
            ticket,
            ok_stream,
        )),
        Ok(b"hello world".to_vec())
    );

    let too_large_stream = futures_util::stream::iter(vec![
        Ok::<Vec<u8>, &'static str>(vec![1u8; 64]),
        Ok(vec![2u8; 64]),
    ]);
    assert_eq!(
        rt.block_on(read_bounded_stream_cancellable(
            None,
            100,
            &gen,
            ticket,
            too_large_stream,
        )),
        Err(DeskBoundedReadError::TooLarge)
    );

    gen.cancel();
    let cancelled_stream =
        futures_util::stream::iter(vec![Ok::<Vec<u8>, &'static str>(b"stale".to_vec())]);
    assert_eq!(
        rt.block_on(read_bounded_stream_cancellable(
            None,
            1024,
            &gen,
            ticket,
            cancelled_stream,
        )),
        Err(DeskBoundedReadError::Cancelled)
    );
}

#[test]
fn stale_document_loaded_event_is_ignored_and_current_generation_applies() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let url = "https://content.pancake.vn/files/baogia.pdf";
    harness.open_doc_viewer_loading(url, "baogia.pdf");
    let old_gen = harness.current_media_generation();
    harness.cancel_media_generation();
    let cur_gen = harness.current_media_generation();
    assert_ne!(old_gen, cur_gen);

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::DocumentLoaded {
            url: url.to_string(),
            filename: "baogia.pdf".to_string(),
            generation: old_gen,
            bytes: None,
            error: Some("stale error".to_string()),
        },
    );
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::DocumentLoaded {
            url: url.to_string(),
            filename: "baogia.pdf".to_string(),
            generation: old_gen,
            bytes: Some(b"stale bytes".to_vec()),
            error: None,
        },
    );
    assert_eq!(harness.doc_viewer_loading_and_error(), Some((true, None)));

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::DocumentLoaded {
            url: url.to_string(),
            filename: "baogia.pdf".to_string(),
            generation: cur_gen,
            bytes: None,
            error: Some("Lỗi tải hiện tại".to_string()),
        },
    );
    assert_eq!(
        harness.doc_viewer_loading_and_error(),
        Some((false, Some("Lỗi tải hiện tại")))
    );
}

#[test]
fn lru_never_self_evicts_new_ready_entry_and_enforces_raw_byte_budget() {
    let mut cache: DeskBoundedLru<(bool, usize)> = DeskBoundedLru::new(MAX_IMAGE_CACHE_ENTRIES);
    for i in 0..MAX_IMAGE_CACHE_ENTRIES {
        cache.insert_preferring_evict(format!("loading_{i}"), (false, 0), |v| v.0);
    }
    assert_eq!(cache.len(), MAX_IMAGE_CACHE_ENTRIES);

    let evicted = cache.insert_preferring_evict("ready_new".to_string(), (true, 1024), |v| v.0);
    assert_eq!(cache.len(), MAX_IMAGE_CACHE_ENTRIES);
    assert!(cache.contains_key("ready_new"));
    assert_eq!(evicted, vec!["loading_0".to_string()]);
    assert!(!cache.contains_key("loading_0"));

    let mut byte_cache: DeskBoundedLru<(bool, usize)> = DeskBoundedLru::new(MAX_IMAGE_CACHE_ENTRIES);
    let chunk_size = 9 * 1024 * 1024;
    for i in 0..8 {
        let key = format!("big_{i}");
        byte_cache.insert_with_limits(
            key.clone(),
            (true, chunk_size),
            MAX_IMAGE_CACHE_RAW_BYTES,
            |v| v.0,
            |v| v.1,
        );
        assert!(byte_cache.contains_key(&key));
        assert!(byte_cache.total_bytes(|v| v.1) <= MAX_IMAGE_CACHE_RAW_BYTES);
    }
    assert_eq!(byte_cache.len(), 7);
    assert!(!byte_cache.contains_key("big_0"));
    assert!(byte_cache.contains_key("big_7"));

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    for i in 0..8 {
        let raw = vec![0u8; chunk_size];
        harness.seed_ready_image(
            &ctx,
            &format!("/api/media/files/big_{i}.png"),
            tiny_color_image(),
            raw,
        );
        assert!(harness.image_cache_raw_bytes() <= MAX_IMAGE_CACHE_RAW_BYTES);
    }
    assert_eq!(harness.image_cache_len(), 7);
}

#[test]
fn sanitize_filename_neutralizes_first_dot_windows_reserved_device_names() {
    let png = tiny_png_bytes();
    assert_eq!(
        sanitize_desk_image_filename("CON.foo.png", Some(&png)),
        "citilap_image.png"
    );
    assert_eq!(
        sanitize_desk_image_filename("nul.bar.jpg", None),
        "citilap_image.jpg"
    );
    assert_eq!(
        sanitize_desk_image_filename("lpt1.extra.webp", None),
        "citilap_image.webp"
    );
    assert_eq!(
        sanitize_desk_image_filename("console.png", Some(&png)),
        "console.png"
    );
}

#[test]
fn avatars_propagate_persist_across_thread_switch_render_circular_and_video_thumbs_render() {
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::message_model::MessageKind;

    assert_eq!(MAX_AVATAR_CACHE_ENTRIES, 128);
    let mut avatar_lru: DeskBoundedLru<usize> = DeskBoundedLru::new(MAX_AVATAR_CACHE_ENTRIES);
    for i in 0..140 {
        avatar_lru.insert(format!("av_{i}"), i);
        assert!(avatar_lru.len() <= MAX_AVATAR_CACHE_ENTRIES);
    }
    assert_eq!(avatar_lru.len(), 128);
    assert!(!avatar_lru.contains_key("av_0"));
    assert!(avatar_lru.contains_key("av_139"));

    assert!(is_video_thumbnail_url("https://photo-stal-zpg.zdn.vn/thumb_1.jpg"));
    assert!(is_video_thumbnail_url("https://photo-stal-zpg.zdn.vn/1234/abc"));
    assert!(!is_video_thumbnail_url("https://video.zdn.vn/clip.mp4"));
    assert!(!is_video_thumbnail_url("https://example.com/page"));

    let av_native = "https://s120-ava-talk.zadn.vn/native/user.jpg";
    let av_bridge_fill = "https://s120-ava-talk.zadn.vn/bridge/fill.jpg";
    let av_existing = "https://s120-ava-talk.zadn.vn/bridge/keep.jpg";
    let thumb_url = "https://photo-stal-zpg.zdn.vn/video_thumb_1.jpg";
    let video_url = "https://video.zdn.vn/demo/laptop_test.mp4";

    let snap = NativeZaloSnapshot {
        logged_in: true,
        user_uin: "777001".into(),
        user_name: "Sale Zalo".into(),
        threads: vec![
            Thread {
                id: "501".into(),
                name: "Khach Native Ready".into(),
                avatar: Some(av_native.replace("https://", "http://")),
                messages: vec![
                    ChatMessage {
                        id: "vm1".into(),
                        kind: MessageKind::Video,
                        text: "Video test máy".into(),
                        ts: 1_735_689_600_000,
                        link_thumb: Some(thumb_url.into()),
                        link_url: Some(video_url.into()),
                        ..Default::default()
                    },
                    ChatMessage {
                        id: "vm2".into(),
                        kind: MessageKind::Video,
                        text: "Video thumb http".into(),
                        ts: 1_735_689_610_000,
                        link_thumb: Some("http://photo-stal-zpg.zdn.vn/video_thumb_http.jpg".into()),
                        link_url: Some(video_url.into()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            Thread {
                id: "502".into(),
                name: "Khach Bridge Empty Av".into(),
                avatar: Some(av_bridge_fill.into()),
                ..Default::default()
            },
            Thread {
                id: "503".into(),
                name: "Khach Bridge Keep Av".into(),
                avatar: Some("multi:3;A|https://example.com/a.jpg".into()),
                ..Default::default()
            },
        ],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    };
    let conns = vec![DeskConnectionInfo {
        id: "conn_z7".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 7".into(),
        account_id: Some("acc_z7".into()),
        external_id: Some("777001".into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    }];
    let accounts = vec![DeskAccount {
        id: "acc_z7".into(),
        name: "Zalo 7".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    }];
    let bridge_threads = vec![
        DeskThread {
            id: "br_502".into(),
            customer_name: "Khach Bridge Empty Av".into(),
            external_thread_id: "zalo:conn_z7:502".into(),
            channel_type: "ZALO".into(),
            channel_short: "Zalo".into(),
            account_id: "acc_z7".into(),
            avatar_url: String::new(),
            ..Default::default()
        },
        DeskThread {
            id: "br_503".into(),
            customer_name: "Khach Bridge Keep Av".into(),
            external_thread_id: "zalo:conn_z7:503".into(),
            channel_type: "ZALO".into(),
            channel_short: "Zalo".into(),
            account_id: "acc_z7".into(),
            avatar_url: av_existing.into(),
            ..Default::default()
        },
    ];

    let unified = build_unified_threads(
        &bridge_threads,
        &snap,
        &conns,
        &accounts,
        false,
        &ThreadQuery::default(),
    );
    let native_id = make_native_zalo_conv_id("777001", "501");
    let t_501 = unified.iter().find(|t| t.id == native_id).expect("native 501");
    assert_eq!(t_501.avatar_url, av_native);
    assert_eq!(t_501.handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
    let t_502 = unified.iter().find(|t| t.id == "br_502").expect("bridge 502");
    assert_eq!(t_502.avatar_url, av_bridge_fill);
    let t_503 = unified.iter().find(|t| t.id == "br_503").expect("bridge 503");
    assert_eq!(t_503.avatar_url, av_existing);

    let (_, native_msgs) = build_native_zalo_thread_and_messages(&snap, "501", &conns, &accounts, false)
        .expect("native 501 messages");
    assert_eq!(native_msgs[0].content_kind, "VIDEO");
    assert_eq!(native_msgs[0].media_urls, vec![thumb_url, video_url]);
    assert_eq!(native_msgs[1].content_kind, "VIDEO");
    assert_eq!(
        native_msgs[1].media_urls,
        vec!["https://photo-stal-zpg.zdn.vn/video_thumb_http.jpg", video_url]
    );
    assert!(is_video_thumbnail_url(&native_msgs[1].media_urls[0]));

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(bridge_threads, conns);
    harness.set_accounts_and_stop_all(accounts, false);
    harness.sync_native(snap);
    let av_gen_before = harness.current_avatar_generation();
    harness.seed_ready_avatar(&ctx, av_native, tiny_color_image());
    harness.seed_ready_avatar(&ctx, av_bridge_fill, tiny_color_image());
    harness.seed_ready_image(&ctx, thumb_url, tiny_color_image(), tiny_png_bytes());

    harness.select_thread(&native_id);
    assert_eq!(harness.current_avatar_generation(), av_gen_before);
    harness.select_thread("br_502");
    harness.select_thread(&native_id);
    assert_eq!(harness.current_avatar_generation(), av_gen_before);
    assert_eq!(harness.avatar_cache_len(), 2);

    // Keep the seeded thumbnail and its caption in view even at 480 x 820.
    harness.set_active_conv_and_messages(t_501.clone(), vec![native_msgs[0].clone()]);
    for width in [480.0_f32, 1280.0_f32] {
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 820.0));
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| harness.render_full_desk(ui),
            );
            output.textures_delta.clear();
        }
        let labels = collect_text_labels(&output);
        let video_text_pos = labels
            .iter()
            .position(|l| l == "Video test máy")
            .unwrap_or_else(|| panic!("video message caption at {width}: {labels:?}"));
        let open_video_pos = labels
            .iter()
            .position(|l| l == "▶ Mở video")
            .expect("missing 'Mở video'");
        assert!(
            video_text_pos < open_video_pos,
            "expected 'Mở video' after caption at width {width}: {labels:?}"
        );
        assert!(
            !labels[video_text_pos..=open_video_pos].iter().any(|l| l == "Ảnh"),
            "video thumbnail must not render 'Ảnh' placeholder at width {width}: {labels:?}"
        );
        assert!(
            labels[video_text_pos..open_video_pos].iter().any(|l| l == "▶"),
            "missing play badge overlay on ready video thumbnail at width {width}: {labels:?}"
        );
        assert!(
            !labels.iter().any(|l| l == "Chỉ đọc"),
            "ready-to-sync native thread must not render 'Chỉ đọc' pill at width {width}: {labels:?}"
        );
    }

    let unseeded_url = "https://photo-stal-zpg.zdn.vn/video_thumb_loading.jpg";
    harness.set_active_conv_and_messages(
        DeskThread {
            id: "vid_loading".into(),
            customer_name: "Khách Video Loading".into(),
            channel_type: "ZALO".into(),
            channel_short: "Zalo".into(),
            ..Default::default()
        },
        vec![DeskMessage {
            id: "m_v_load".into(),
            sender_origin: "CUSTOMER".into(),
            content_kind: "VIDEO".into(),
            media_urls: vec![unseeded_url.into(), video_url.into()],
            ..Default::default()
        }],
    );
    let mut out_load = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out_load.textures_delta.clear();
    let load_labels = collect_text_labels(&out_load);
    let play_pos = load_labels
        .iter()
        .position(|l| l == "▶ Video")
        .expect("missing '▶ Video'");
    let open_pos = load_labels
        .iter()
        .position(|l| l == "▶ Mở video")
        .expect("missing 'Mở video'");
    assert!(play_pos < open_pos);
    assert!(!load_labels[play_pos..=open_pos].iter().any(|l| l == "Ảnh"));

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "777002".into(),
        user_name: "Sale Zalo 2".into(),
        ..Default::default()
    });
    assert_eq!(harness.current_avatar_generation(), av_gen_before + 1);
    assert_eq!(harness.avatar_cache_len(), 0);
}
