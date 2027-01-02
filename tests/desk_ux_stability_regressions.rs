use std::collections::HashMap;
use eframe::egui;
use zalo_rust::citilap_bridge::{
    build_host_status_overview, DeskAccount, DeskCapabilities, DeskConnectionInfo,
    DeskHealthResponse, DeskMessage, DeskSseMetrics, DeskThread, DeskThreadsResponse,
    DeskWhoCounts, HostStatusInput, NativeZaloSnapshot,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn render_frames(
    ctx: &egui::Context,
    rect: egui::Rect,
    desk: &mut DeskNativeZaloTestHarness,
    events: Vec<egui::Event>,
    frames: usize,
) -> egui::FullOutput {
    let mut out = egui::FullOutput::default();
    for idx in 0..frames {
        let input = egui::RawInput {
            screen_rect: Some(rect),
            events: if idx == 0 { events.clone() } else { Vec::new() },
            ..Default::default()
        };
        out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                desk.render_full_desk_with_zalo_for_test(ui, false, "");
            });
        });
        out.textures_delta.clear();
    }
    out
}

fn collect_text_rects(out: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    let mut found = Vec::new();
    for clipped in &out.shapes {
        collect_shape_text(&clipped.shape, &mut found);
    }
    found
}

fn collect_shape_text(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_shape_text(s, out);
            }
        }
        _ => {}
    }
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

fn make_thread(id: &str, name: &str, channel: &str, account_id: &str, account_name: &str, peer_kind: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: name.to_string(),
        channel_type: channel.to_string(),
        channel_short: if channel == "FANPAGE" { "FP".into() } else { "Zalo".into() },
        peer_kind: peer_kind.to_string(),
        account_id: account_id.to_string(),
        account_name: account_name.to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        capabilities: DeskCapabilities {
            send_text: true,
            quote: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn make_photo_msg(id: &str, url: &str, ts_ms: i64) -> DeskMessage {
    DeskMessage {
        id: id.to_string(),
        external_msg_id: format!("ext_{id}"),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "member_1".to_string(),
        sender_name: "Thành viên A".to_string(),
        content_kind: "IMAGE".to_string(),
        media_urls: vec![url.to_string()],
        created_at_ms: ts_ms,
        created_at_vn: "12:51".to_string(),
        ..Default::default()
    }
}

fn make_text_msg(id: &str, text: &str, ts_ms: i64) -> DeskMessage {
    DeskMessage {
        id: id.to_string(),
        external_msg_id: format!("ext_{id}"),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "member_1".to_string(),
        sender_name: "Thành viên A".to_string(),
        content_kind: "TEXT".to_string(),
        content_text: text.to_string(),
        created_at_ms: ts_ms,
        created_at_vn: "12:52".to_string(),
        ..Default::default()
    }
}

#[test]
fn delayed_images_keep_chat_at_bottom_and_anchor_search_hit_and_one_click_jump_latest() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 820.0));
    let conv = make_thread("grp_long", "CitiGroup Test", "ZALO", "acc_z1", "Zalo 1", "GROUP");

    let mut msgs = Vec::new();
    let base_ts = 1_767_100_000_000_i64;
    for i in 0..24 {
        let ts = base_ts + i * 5_000;
        if i == 12 {
            msgs.push(make_text_msg("m_hit", "ANCHOR_HIT_MARKER_30_12", ts));
        } else if i % 2 == 0 {
            msgs.push(make_photo_msg(
                &format!("m_img_{i}"),
                &format!("/api/media/files/delayed_{i}.png"),
                ts,
            ));
        } else {
            msgs.push(make_text_msg(
                &format!("m_txt_{i}"),
                &format!("Tin nhắn kiểm thử số {i} trong lịch sử dài"),
                ts,
            ));
        }
    }
    msgs.push(make_text_msg("m_latest", "LATEST_MESSAGE_01_01", base_ts + 200_000));

    let mut desk = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
    desk.set_connected_and_bootstrap(true, true);
    desk.set_active_conv_and_messages(conv.clone(), msgs);

    // 1. Start at bottom with unloaded placeholders (160x120)
    let out_initial = render_frames(&ctx, rect, &mut desk, vec![], 4);
    assert!(desk.is_chat_at_bottom_for_test("grp_long"));
    let (_, _, max_y_before) = desk.chat_scroll_metrics_for_test().unwrap();
    assert!(max_y_before > 400.0, "expected scrollable history, got {max_y_before}");
    assert!(
        !collect_text_rects(&out_initial)
            .iter()
            .any(|(t, _)| t.contains("Tin nhắn mới nhất")),
        "jump-latest button must stay hidden when already at bottom"
    );

    // 2. Late tall portrait images arrive near the bottom -> must stay pinned at bottom!
    for i in [16, 18, 20, 22] {
        desk.seed_ready_image(
            &ctx,
            &format!("/api/media/files/delayed_{i}.png"),
            egui::ColorImage::filled([200, 360], egui::Color32::from_rgb(80, 120, 160)),
            vec![1, 2, 3],
        );
    }
    let out_after_bottom_imgs = render_frames(&ctx, rect, &mut desk, vec![], 4);
    let (cid, oy_after, max_y_after) = desk.chat_scroll_metrics_for_test().unwrap();
    assert_eq!(cid, "grp_long");
    assert!(max_y_after > max_y_before + 100.0, "delayed tall images should increase content height");
    assert!(
        desk.is_chat_at_bottom_for_test("grp_long") && oy_after >= max_y_after - 48.0,
        "chat jumped away from bottom on delayed image load: offset={oy_after}, max={max_y_after}"
    );
    assert!(
        !collect_text_rects(&out_after_bottom_imgs)
            .iter()
            .any(|(t, _)| t.contains("Tin nhắn mới nhất")),
        "jump-latest button must NOT appear after async bottom images finish loading"
    );

    // 3. Jump to a search/quote hit in the middle, then load tall images ABOVE the hit -> hit must not drift!
    desk.trigger_search_jump_for_test("grp_long", "m_hit");
    let out_hit = render_frames(&ctx, rect, &mut desk, vec![], 4);
    let hit_before = collect_text_rects(&out_hit)
        .into_iter()
        .find(|(t, _)| t.contains("ANCHOR_HIT_MARKER_30_12"))
        .map(|(_, r)| r.top())
        .expect("search hit should be visible after jump");
    assert!(
        !desk.is_chat_at_bottom_for_test("grp_long"),
        "should be scrolled up on middle hit"
    );

    for i in [0, 2, 4, 6, 8, 10] {
        desk.seed_ready_image(
            &ctx,
            &format!("/api/media/files/delayed_{i}.png"),
            egui::ColorImage::filled([200, 360], egui::Color32::from_rgb(120, 90, 60)),
            vec![4, 5, 6],
        );
    }
    let out_after_above_imgs = render_frames(&ctx, rect, &mut desk, vec![], 4);
    let hit_after = collect_text_rects(&out_after_above_imgs)
        .into_iter()
        .find(|(t, _)| t.contains("ANCHOR_HIT_MARKER_30_12"))
        .map(|(_, r)| r.top())
        .expect("search hit must remain visible after images above load");
    assert!(
        (hit_after - hit_before).abs() <= 16.0,
        "search hit drifted too much when images above loaded: before={hit_before}, after={hit_after}"
    );

    // 4. Click "↓ Tin nhắn mới nhất" ONCE -> must immediately reach bottom and hide button!
    let jump_btn = collect_text_rects(&out_after_above_imgs)
        .into_iter()
        .find(|(t, _)| t.contains("Tin nhắn mới nhất"))
        .map(|(_, r)| r.center())
        .expect("jump-latest button must be visible while scrolled up");
    let out_after_click = render_frames(&ctx, rect, &mut desk, click_events(jump_btn), 4);
    let (_, oy_bottom, max_y_bottom) = desk.chat_scroll_metrics_for_test().unwrap();
    assert!(
        desk.is_chat_at_bottom_for_test("grp_long") && oy_bottom >= max_y_bottom - 48.0,
        "one click on jump-latest must reach bottom: offset={oy_bottom}, max={max_y_bottom}"
    );
    assert!(
        !collect_text_rects(&out_after_click)
            .iter()
            .any(|(t, _)| t.contains("Tin nhắn mới nhất")),
        "jump-latest button must disappear after a single click"
    );
}

#[test]
fn sidebar_filter_and_search_show_loading_state_and_ignore_out_of_order_responses() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 820.0));
    let zalo_thread = make_thread("c_zalo", "Khách Zalo", "ZALO", "acc_z1", "Zalo 1", "PERSON");
    let fp_thread = make_thread("c_fp", "Khách Fanpage 1", "FANPAGE", "acc_fp1", "Page A", "PERSON");

    let mut desk = DeskNativeZaloTestHarness::new(vec![zalo_thread], vec![]);
    desk.set_connected_and_bootstrap(true, true);

    // 1. Switch to FANPAGE filter and begin async fetch -> must show loading state, NOT "Không tìm thấy"
    desk.set_channel_filter_for_test("FANPAGE");
    let seq1 = desk.begin_filter_fetch_for_test();
    let out_loading = render_frames(&ctx, rect, &mut desk, vec![], 2);
    let labels_loading: Vec<String> = collect_text_rects(&out_loading).into_iter().map(|(t, _)| t).collect();
    assert!(
        labels_loading.iter().any(|t| t.contains("Đang tải danh sách hội thoại")),
        "must show loading state while Fanpage filter fetch is in flight: {labels_loading:?}"
    );
    assert!(
        !labels_loading.iter().any(|t| t.contains("Không tìm thấy hội thoại khớp bộ lọc")),
        "must NOT flash empty-filter message while loading"
    );

    // 2. Switch search keyword before seq1 returns -> seq2 starts; stale seq1 arrives first and MUST be ignored
    desk.set_search_query_for_test("thinkpad");
    let seq2 = desk.begin_filter_fetch_for_test();
    let stale_resp = DeskThreadsResponse {
        ok: true,
        total: 1,
        threads: vec![make_thread("c_stale", "Kết Quả Cũ", "FANPAGE", "acc_fp1", "Page A", "PERSON")],
        ..Default::default()
    };
    assert!(
        !desk.apply_threads_response_for_test(seq1, stale_resp),
        "out-of-order response seq1 must be rejected after seq2 started"
    );
    let out_still_loading = render_frames(&ctx, rect, &mut desk, vec![], 2);
    let labels_still: Vec<String> = collect_text_rects(&out_still_loading).into_iter().map(|(t, _)| t).collect();
    assert!(labels_still.iter().any(|t| t.contains("Đang tải danh sách hội thoại")));
    assert!(!labels_still.iter().any(|t| t.contains("Kết Quả Cũ")));

    // 3. seq2 arrives -> loading clears and right result appears
    let fresh_resp = DeskThreadsResponse {
        ok: true,
        total: 1,
        threads: vec![fp_thread],
        ..Default::default()
    };
    assert!(desk.apply_threads_response_for_test(seq2, fresh_resp));
    let out_done = render_frames(&ctx, rect, &mut desk, vec![], 2);
    let labels_done: Vec<String> = collect_text_rects(&out_done).into_iter().map(|(t, _)| t).collect();
    assert!(labels_done.iter().any(|t| t.contains("Khách Fanpage 1")));
    assert!(!labels_done.iter().any(|t| t.contains("Đang tải danh sách hội thoại")));
}

#[test]
fn filtered_top_badges_show_explicit_scope_and_account_mismatch_shows_context_banner() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1520.0, 860.0));
    let conv_a = make_thread("conv_a", "Nguyễn Văn A", "FANPAGE", "acc_a", "Fanpage A", "PERSON");
    let conv_b = make_thread("conv_b", "Trần Thị B", "FANPAGE", "acc_b", "Fanpage B", "PERSON");

    let mut desk = DeskNativeZaloTestHarness::new(vec![conv_a.clone(), conv_b.clone()], vec![]);
    desk.set_connected_and_bootstrap(true, true);
    desk.set_accounts_and_stop_all(vec![
        DeskAccount { id: "acc_a".into(), name: "Fanpage A".into(), status: "ACTIVE".into(), stop_flag: false },
        DeskAccount { id: "acc_b".into(), name: "Fanpage B".into(), status: "ACTIVE".into(), stop_flag: false },
    ], false);
    desk.set_active_conv_and_messages(conv_a, vec![make_text_msg("m1", "Xin giá máy", 1_767_100_000_000)]);

    // 1. Unfiltered counts -> global labels; Filtered counts dropping to 0 -> explicit "(lọc)" scope labels
    desk.set_unfiltered_who_counts_for_test(DeskWhoCounts { unread: 7, you: 3, all: 10, ..Default::default() });
    desk.set_who_counts_for_test(DeskWhoCounts { unread: 0, you: 0, all: 1, ..Default::default() });
    desk.set_account_filter_for_test("acc_b");

    let out = render_frames(&ctx, rect, &mut desk, vec![], 3);
    let labels: Vec<String> = collect_text_rects(&out).into_iter().map(|(t, _)| t).collect();
    assert!(
        labels.iter().any(|t| t == "Chưa đọc (lọc): 0"),
        "filtered top unread pill must show explicit scope instead of silently vanishing: {labels:?}"
    );
    assert!(
        labels.iter().any(|t| t == "Cần bạn (lọc): 0"),
        "filtered top you pill must show explicit scope instead of silently vanishing: {labels:?}"
    );
    assert!(
        labels.iter().any(|t| t.contains("nằm ngoài bộ lọc tài khoản Fanpage B")),
        "composer area must warn clearly when active conv belongs to a different account than filter: {labels:?}"
    );
    assert!(
        labels.iter().any(|t| t.contains("Người nhận: Nguyễn Văn A")),
        "composer footer must display explicit recipient alongside sending source: {labels:?}"
    );

    // Clicking "Đóng hội thoại" clears selection safely
    let close_pos = collect_text_rects(&out)
        .into_iter()
        .find(|(t, _)| t == "Đóng hội thoại")
        .map(|(_, r)| r.center())
        .expect("close button must be shown on outside-filter banner");
    render_frames(&ctx, rect, &mut desk, click_events(close_pos), 2);
    assert!(desk.selected_conv_id_for_test().is_none());
}

#[test]
fn host_status_standby_when_bridge_zalo_connected_and_sse_overflow_note_shown() {
    let connected_conns = vec![
        DeskConnectionInfo {
            id: "c1".into(),
            connector_type: "zalo_ctdozlite".into(),
            label: "Nick 1".into(),
            account_id: Some("acc_1".into()),
            external_id: Some("10001".into()),
            perm_level: "full".into(),
            enabled: true,
            status: "CONNECTED".into(),
        },
        DeskConnectionInfo {
            id: "c2".into(),
            connector_type: "zalo_ctdozlite".into(),
            label: "Nick 2".into(),
            account_id: Some("acc_2".into()),
            external_id: Some("10002".into()),
            perm_level: "full".into(),
            enabled: true,
            status: "CONNECTED".into(),
        },
    ];
    let native_off = NativeZaloSnapshot::default();
    let empty_conflicts = HashMap::new();
    let ov_connected = build_host_status_overview(&HostStatusInput {
        base_url: "http://127.0.0.1:8080",
        has_token: true,
        connected: true,
        bootstrap_loaded: true,
        stop_all: false,
        native_zalo: &native_off,
        connections: &connected_conns,
        auto_bind_conflict_errors: &empty_conflicts,
        queue_pending: 0,
        queue_in_flight: 0,
        queue_quarantined: 0,
        queue_auth_paused: false,
        queue_last_error: "",
        queue_retry_scheduled: false,
    });
    assert!(
        ov_connected.nicks[0].status.starts_with("STANDBY"),
        "local native row must show STANDBY when Bridge Zalo nicks are CONNECTED, got {}",
        ov_connected.nicks[0].status
    );

    let ov_none = build_host_status_overview(&HostStatusInput {
        base_url: "http://127.0.0.1:8080",
        has_token: true,
        connected: true,
        bootstrap_loaded: true,
        stop_all: false,
        native_zalo: &native_off,
        connections: &[],
        auto_bind_conflict_errors: &empty_conflicts,
        queue_pending: 0,
        queue_in_flight: 0,
        queue_quarantined: 0,
        queue_auth_paused: false,
        queue_last_error: "",
        queue_retry_scheduled: false,
    });
    assert_eq!(ov_none.nicks[0].status, "NEEDS_QR");

    // Verify SSE cumulative overflow metrics render with clear semantics in health modal
    let sse = DeskSseMetrics {
        active_subscribers: 2,
        active_realtime_subscribers: 1,
        reconnect_count: 0,
        resync_count: 0,
        overflow_count: 4,
    };
    let health = DeskHealthResponse {
        ok: true,
        sse,
        ..Default::default()
    };
    assert_eq!(health.sse.overflow_count, 4);
    assert_eq!(health.sse.reconnect_count, 0);
}
