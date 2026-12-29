use serde_json::json;
use zalo_rust::citilap_bridge::{
    build_visible_read_request, format_desk_thread_preview, is_realtime_message_incomplete,
    merge_desk_messages, resolve_desk_quote_preview, resolve_desk_quote_target_index,
    upsert_desk_message_monotonic, DeskAttachment, DeskCallMetadata, DeskCapabilities, DeskCmd,
    DeskEvent, DeskMediaMetadata, DeskMessage, DeskMessageMention, DeskMessageReaction,
    DeskMessagesFetchMode, DeskReadOutcome, DeskSafetyState, DeskSyncEvent, DeskThread,
    DeskThreadDetailResponse,
};
use zalo_rust::gui::{render_desk_for_test, DeskNativeZaloTestHarness};

fn make_group_thread(id: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: "Nhóm Laptop CitiLap".to_string(),
        channel_type: "ZALO".to_string(),
        channel_short: "Zalo".to_string(),
        peer_kind: "GROUP".to_string(),
        account_id: "acc_1".to_string(),
        account_name: "Zalo Sale 1".to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        capabilities: DeskCapabilities {
            send_text: true,
            quote: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn make_msg(id: &str, sender_id: &str, sender_name: &str, ts_ms: i64, text: &str) -> DeskMessage {
    DeskMessage {
        id: id.to_string(),
        external_msg_id: format!("ext_{id}"),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: sender_id.to_string(),
        sender_name: sender_name.to_string(),
        content_kind: "TEXT".to_string(),
        content_text: text.to_string(),
        created_at_ms: ts_ms,
        created_at_vn: "10:00".to_string(),
        ..Default::default()
    }
}

#[test]
fn p0_realtime_group_missing_sender_triggers_rest_reconcile_and_upgrades_sender() {
    let mut safety = DeskSafetyState::default();
    safety.connected = true;
    safety.bootstrap_loaded = true;
    let conv = make_group_thread("conv_grp_1");
    safety.selected_conv_id = Some(conv.id.clone());
    safety.active_conv = Some(conv.clone());
    safety.active_messages = vec![make_msg("m1", "u_1", "Anh Nam", 1_700_000_000_000, "Chào shop")];
    safety.messages_latest_cursor = Some("cur_m1".to_string());
    let mut threads = vec![conv.clone()];

    // Realtime SSE arrives with missing sender_id and generic sender_name "Khách"
    let ev = DeskSyncEvent {
        cursor: 10,
        event_type: "message.created".to_string(),
        conversation_id: conv.id.clone(),
        account_id: "acc_1".to_string(),
        entity_id: "m2".to_string(),
        created_at_ms: 1_700_000_010_000,
        data: json!({
            "message_id": "m2",
            "external_msg_id": "ext_m2",
            "sender_origin": "CUSTOMER",
            "sender_name": "Khách",
            "content_kind": "TEXT",
            "content_text": "Cho mình xem ThinkPad X1",
            "created_at_ms": 1_700_000_010_000_i64
        }),
        ..Default::default()
    };

    let effect = safety.apply_sync_event(&ev, &mut threads);
    assert!(effect.applied);
    assert!(
        effect.refresh_active_messages,
        "incomplete group sender must trigger REST reconcile without reopening"
    );
    assert_eq!(safety.active_messages.len(), 2);

    // Simulate REST delta response returning full sender_id & sender_name
    let (_, req_seq, mode) = safety
        .begin_delta_refresh_messages(10)
        .expect("should allow delta refresh");
    let detail = DeskThreadDetailResponse {
        ok: true,
        delta: matches!(mode, DeskMessagesFetchMode::Delta { .. }),
        conversation: conv.clone(),
        messages: vec![DeskMessage {
            id: "m2".to_string(),
            external_msg_id: "ext_m2".to_string(),
            sender_origin: "CUSTOMER".to_string(),
            sender_id: "u_99".to_string(),
            sender_name: "Nguyễn Minh".to_string(),
            content_kind: "TEXT".to_string(),
            content_text: "Cho mình xem ThinkPad X1".to_string(),
            created_at_ms: 1_700_000_010_000,
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = safety.apply_messages_loaded_with_mode(req_seq, &mode, detail);

    assert_eq!(safety.active_messages.len(), 2);
    let m2 = safety
        .active_messages
        .iter()
        .find(|m| m.id == "m2")
        .expect("m2 present");
    assert_eq!(m2.sender_id, "u_99");
    assert_eq!(m2.sender_name, "Nguyễn Minh");
}

#[test]
fn p0_realtime_completeness_checks_media_and_unresolved_quote() {
    let existing = vec![make_msg("m1", "u_1", "Anh Nam", 1_700_000_000_000, "Tin gốc")];

    let complete = make_msg("m2", "u_2", "Chị Lan", 1_700_000_005_000, "OK shop");
    assert!(!is_realtime_message_incomplete(&complete, true, &existing));

    let missing_media = DeskMessage {
        id: "m3".to_string(),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "u_2".to_string(),
        sender_name: "Chị Lan".to_string(),
        content_kind: "IMAGE".to_string(),
        content_text: "[Hình ảnh]".to_string(),
        ..Default::default()
    };
    assert!(is_realtime_message_incomplete(&missing_media, true, &existing));

    let unresolved_scalar_quote = DeskMessage {
        id: "m4".to_string(),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "u_2".to_string(),
        sender_name: "Chị Lan".to_string(),
        content_kind: "TEXT".to_string(),
        content_text: "Đúng máy này".to_string(),
        reply_to: Some(json!("cli_not_in_window")),
        ..Default::default()
    };
    assert!(is_realtime_message_incomplete(
        &unresolved_scalar_quote,
        true,
        &existing
    ));

    let resolved_object_quote = DeskMessage {
        id: "m5".to_string(),
        sender_origin: "CUSTOMER".to_string(),
        sender_id: "u_2".to_string(),
        sender_name: "Chị Lan".to_string(),
        content_kind: "TEXT".to_string(),
        content_text: "Đúng máy này".to_string(),
        reply_to: Some(json!({
            "id": "m_older",
            "external_msg_id": "ext_older",
            "sender_name": "Anh Nam",
            "content_text": "Dell XPS 13 giá bao nhiêu?",
            "content_kind": "TEXT"
        })),
        ..Default::default()
    };
    assert!(!is_realtime_message_incomplete(
        &resolved_object_quote,
        true,
        &existing
    ));
}

#[test]
fn p0_group_never_clusters_different_or_unknown_members_for_bubbles_or_albums() {
    // Same display name "Minh" but different sender_id -> MUST NOT cluster or merge album
    let a = make_msg("m1", "uid_1", "Minh", 1_700_000_000_000, "Hello");
    let b = make_msg("m2", "uid_2", "Minh", 1_700_000_005_000, "Hi");
    assert!(!DeskNativeZaloTestHarness::messages_cluster_together_for_test(&a, &b, true));

    // Unknown group members (empty sender_id + empty or generic sender_name) -> MUST NOT cluster
    let u1 = make_msg("u1", "", "", 1_700_000_000_000, "A");
    let u2 = make_msg("u2", "", "Khách", 1_700_000_005_000, "B");
    assert!(!DeskNativeZaloTestHarness::messages_cluster_together_for_test(&u1, &u2, true));

    // Same verified sender_id -> MAY cluster
    let s1 = make_msg("s1", "uid_1", "Minh", 1_700_000_000_000, "A");
    let s2 = make_msg("s2", "uid_1", "Minh", 1_700_000_005_000, "B");
    assert!(DeskNativeZaloTestHarness::messages_cluster_together_for_test(&s1, &s2, true));

    // Album clustering: different sender_id with same display name must NOT merge
    let mut p1 = make_msg("p1", "uid_1", "Minh", 1_700_000_000_000, "");
    p1.content_kind = "IMAGE".to_string();
    p1.media_urls = vec!["https://cdn.zdn.vn/1.jpg".to_string()];
    let mut p2 = make_msg("p2", "uid_2", "Minh", 1_700_000_005_000, "");
    p2.content_kind = "IMAGE".to_string();
    p2.media_urls = vec!["https://cdn.zdn.vn/2.jpg".to_string()];
    assert_eq!(
        DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&[p1.clone(), p2], true),
        vec![1, 1]
    );

    // Unknown group members sending consecutive photos must NOT merge
    let mut up1 = make_msg("up1", "", "Khách", 1_700_000_000_000, "");
    up1.content_kind = "IMAGE".to_string();
    up1.media_urls = vec!["https://cdn.zdn.vn/3.jpg".to_string()];
    let mut up2 = make_msg("up2", "", "", 1_700_000_005_000, "");
    up2.content_kind = "IMAGE".to_string();
    up2.media_urls = vec!["https://cdn.zdn.vn/4.jpg".to_string()];
    assert_eq!(
        DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&[up1, up2], true),
        vec![1, 1]
    );

    // A verified sender alone cannot establish album membership.
    let mut p1b = p1.clone();
    p1b.id = "p1b".to_string();
    p1b.external_msg_id = "ext_p1b".to_string();
    p1b.created_at_ms = 1_700_000_004_000;
    p1b.media_urls = vec!["https://cdn.zdn.vn/1b.jpg".to_string()];
    let runs = |a: &DeskMessage, b: &DeskMessage| {
        DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&[a.clone(), b.clone()], true)
    };
    assert_eq!(runs(&p1, &p1b), [1,1]);
    let layout = |id: &str, index: u32, total: u32| serde_json::from_value(serde_json::json!({
        "album_layout":{"id":id,"index":index,"total":total}
    })).unwrap();
    p1.media_metadata = Some(layout("test", 0, 2));
    for other in [layout("other",1,2),layout("test",0,2),layout("test",1,3)] {
        p1b.media_metadata = Some(other);
        assert_eq!(runs(&p1,&p1b), [1,1]);
    }
    p1b.media_metadata = Some(layout("test",1,2));
    let mut replay = p1b.clone();
    replay.external_msg_id = p1.external_msg_id.clone();
    assert_eq!(runs(&p1, &replay), [1, 1]);
    let mut changed = p1b.clone();
    changed.sender_id = "other".into();
    assert_eq!(runs(&p1,&changed), [1,1]);
    assert_eq!(
        DeskNativeZaloTestHarness::album_run_lengths_for_peer_for_test(&[p1, p1b], true),
        vec![2, 0]
    );
}

#[test]
fn p0_quote_preview_and_jump_supports_new_object_old_scalar_cli_msg_id_and_hides_recalled() {
    let mut m1 = make_msg("br_1", "u1", "Anh Hùng", 1_700_000_000_000, "MacBook M3 còn không?");
    m1.external_msg_id = "90001".to_string();
    m1.cli_msg_id = "cli_native_555".to_string();

    let mut m2 = make_msg("br_2", "u2", "Chị Hoa", 1_700_000_010_000, "Tin mật đã thu hồi");
    m2.is_recalled = true;

    let msgs = vec![m1, m2];

    // 1) New resolved object payload
    let new_obj = json!({
        "id": "br_1",
        "external_msg_id": "90001",
        "sender_name": "Anh Hùng",
        "content_text": "MacBook M3 còn không?",
        "content_kind": "TEXT"
    });
    let p_new = resolve_desk_quote_preview(&msgs, &new_obj);
    assert_eq!(p_new.target_idx, Some(0));
    assert_eq!(p_new.target_msg_id.as_deref(), Some("br_1"));
    assert_eq!(p_new.sender_name, "Anh Hùng");
    assert_eq!(p_new.snippet, "MacBook M3 còn không?");

    // 2) Old scalar string / number referencing external_msg_id
    let old_scalar = json!(90001);
    let p_old = resolve_desk_quote_preview(&msgs, &old_scalar);
    assert_eq!(p_old.target_idx, Some(0));
    assert_eq!(p_old.sender_name, "Anh Hùng");
    assert_eq!(p_old.snippet, "MacBook M3 còn không?");

    // 3) Incoming reply_to_id using native cli_msg_id instead of server msg_id
    let cli_ref = json!("cli_native_555");
    assert_eq!(resolve_desk_quote_target_index(&msgs, &cli_ref), Some(0));
    let p_cli = resolve_desk_quote_preview(&msgs, &cli_ref);
    assert_eq!(p_cli.target_msg_id.as_deref(), Some("br_1"));
    assert_eq!(p_cli.sender_name, "Anh Hùng");

    // 4) Off-page resolved object still shows author and kind fallback
    let off_page_img = json!({
        "id": "br_old_99",
        "external_msg_id": "88888",
        "sender_name": "Sale Tú",
        "content_text": "",
        "content_kind": "IMAGE"
    });
    let p_off = resolve_desk_quote_preview(&msgs, &off_page_img);
    assert_eq!(p_off.target_idx, None);
    assert_eq!(p_off.sender_name, "Sale Tú");
    assert_eq!(p_off.snippet, "[Hình ảnh]");

    // 5) Recalled message MUST NOT expose original content in quote preview
    let recalled_ref = json!({
        "id": "br_2",
        "sender_name": "Chị Hoa",
        "content_text": "LEAKED CONTENT",
        "is_recalled": true
    });
    let p_rec = resolve_desk_quote_preview(&msgs, &recalled_ref);
    assert_eq!(p_rec.snippet, "[Tin nhắn đã thu hồi]");
    assert!(!p_rec.snippet.contains("LEAKED"));
    assert!(!p_rec.snippet.contains("Tin mật"));
}

#[test]
fn p1_dto_parses_parity_fields_and_recall_sanitizes_bubble_and_preview() {
    let raw = json!({
        "id": "m_parity",
        "external_msg_id": "ext_p1",
        "cli_msg_id": "cli_p1",
        "sender_origin": "CUSTOMER",
        "sender_id": "u_42",
        "sender_name": "Trần Khoa",
        "content_kind": "AUDIO",
        "content_text": "Tin thoại",
        "reactions": [
            {"icon": "👍", "count": 2, "sender_name": "Anh Nam", "sender_ids": ["u_1", "u_2"]}
        ],
        "is_pinned": true,
        "is_edited": true,
        "is_recalled": false,
        "media_metadata": {
            "thumbnail_url": "https://cdn.zdn.vn/thumb.jpg",
            "duration_seconds": 37,
            "size_bytes": 48200,
            "file_name": "voice.ogg",
            "mime_type": "audio/ogg"
        }
    });
    let parsed: DeskMessage = serde_json::from_value(raw).expect("deserialize DeskMessage");
    assert_eq!(parsed.sender_id, "u_42");
    assert_eq!(parsed.cli_msg_id, "cli_p1");
    assert_eq!(parsed.reactions.len(), 1);
    assert_eq!(parsed.reactions[0].icon, "👍");
    assert_eq!(parsed.reactions[0].count, 2);
    assert!(parsed.is_pinned);
    assert!(parsed.is_edited);
    assert_eq!(
        parsed.media_metadata.as_ref().and_then(|m| m.duration_seconds),
        Some(37)
    );

    // Upsert recall clears content and attachments
    let mut list = vec![parsed];
    let mut recall = DeskMessage::default();
    recall.id = "m_parity".to_string();
    recall.is_recalled = true;
    upsert_desk_message_monotonic(&mut list, recall);
    assert!(list[0].is_recalled);
    assert!(list[0].content_text.is_empty());
    assert!(list[0].attachments.is_empty());
}

#[test]
fn p2_group_thread_preview_formats_sender_and_skips_generic_names() {
    let mut grp = make_group_thread("g1");
    grp.last_sender_origin = "CUSTOMER".to_string();
    grp.last_sender_name = "Hải".to_string();
    grp.last_message_text = "Còn ThinkPad T14 không?".to_string();
    assert_eq!(
        format_desk_thread_preview(&grp),
        "Hải: Còn ThinkPad T14 không?"
    );

    // Generic name must not be shown as a fake prefix
    grp.last_sender_name = "Khách".to_string();
    assert_eq!(
        format_desk_thread_preview(&grp),
        "Còn ThinkPad T14 không?"
    );

    // AI & Sale origins
    grp.last_sender_origin = "AI".to_string();
    assert_eq!(
        format_desk_thread_preview(&grp),
        "AI · Còn ThinkPad T14 không?"
    );
    grp.last_sender_origin = "HUMAN_CHATWOOT".to_string();
    grp.last_sender_name = "Sale Linh".to_string();
    assert_eq!(
        format_desk_thread_preview(&grp),
        "Sale Linh · Còn ThinkPad T14 không?"
    );
}

#[test]
fn p1_gui_renders_all_media_kinds_mentions_reactions_and_quotes_cleanly() {
    let conv = make_group_thread("conv_render_all");
    let mut m_text = make_msg(
        "m1",
        "u1",
        "Anh Nam",
        1_700_000_000_000,
        "Chào @SaleLinh mình hỏi máy này",
    );
    m_text.is_pinned = true;
    m_text.is_edited = true;
    m_text.mentions = vec![DeskMessageMention {
        user_id: "sale_1".to_string(),
        name: "SaleLinh".to_string(),
        ..Default::default()
    }];
    m_text.reactions = vec![DeskMessageReaction {
        icon: "❤️".to_string(),
        count: 3,
        sender_name: "Sale Linh".to_string(),
        ..Default::default()
    }];

    let mut m_voice = make_msg("m2", "u2", "Chị Lan", 1_700_000_010_000, "");
    m_voice.content_kind = "VOICE".to_string();
    m_voice.media_metadata = Some(DeskMediaMetadata {
        duration_seconds: Some(15),
        size_bytes: Some(12_000),
        ..Default::default()
    });
    m_voice.attachments = vec![DeskAttachment {
        url: "https://cdn.zdn.vn/voice.ogg".to_string(),
        kind: "VOICE".to_string(),
        mime_type: "audio/ogg".to_string(),
        ..Default::default()
    }];

    let mut m_video = make_msg("m3", "u2", "Chị Lan", 1_700_000_020_000, "");
    m_video.content_kind = "VIDEO".to_string();
    m_video.media_metadata = Some(DeskMediaMetadata {
        duration_seconds: Some(62),
        ..Default::default()
    });

    let mut m_sticker = make_msg("m4", "u3", "Bạn Minh", 1_700_000_030_000, "");
    m_sticker.content_kind = "STICKER".to_string();

    let mut m_call = make_msg("m5", "u3", "Bạn Minh", 1_700_000_040_000, "");
    m_call.content_kind = "CALL".to_string();
    m_call.call_metadata = Some(DeskCallMetadata {
        status: "missed".to_string(),
        direction: "incoming".to_string(),
        call_type: "voice".to_string(),
        ..Default::default()
    });

    let mut m_recalled = make_msg("m6", "u1", "Anh Nam", 1_700_000_050_000, "");
    m_recalled.is_recalled = true;

    let mut m_quote = make_msg("m7", "u2", "Chị Lan", 1_700_000_060_000, "Chuẩn rồi ạ");
    m_quote.reply_to = Some(json!({
        "id": "m1",
        "external_msg_id": "ext_m1",
        "sender_name": "Anh Nam",
        "content_text": "Chào @SaleLinh mình hỏi máy này",
        "content_kind": "TEXT"
    }));

    let mut safety = DeskSafetyState::default();
    safety.connected = true;
    safety.bootstrap_loaded = true;
    safety.selected_conv_id = Some(conv.id.clone());
    safety.active_conv = Some(conv.clone());
    safety.active_messages = vec![
        m_text, m_voice, m_video, m_sticker, m_call, m_recalled, m_quote,
    ];

    let ctx = eframe::egui::Context::default();
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut threads = Some(vec![conv]);
    let mut safety_opt = Some(safety);
    let mut out = ctx.run_ui(input, |ui| {
        render_desk_for_test(
            ui,
            threads.take().unwrap_or_default(),
            safety_opt.take().unwrap_or_default(),
        );
    });
    out.textures_delta.clear();
}

#[test]
fn p1_scroll_preserved_and_unseen_counter_increments_on_realtime_when_scrolled_up() {
    let ctx = eframe::egui::Context::default();
    let conv = make_group_thread("conv_scroll_1");
    let mut h = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
    h.set_connected_and_bootstrap(true, true);
    h.select_thread(&conv.id);
    h.apply_event_for_test(
        &ctx,
        zalo_rust::citilap_bridge::DeskEvent::MessagesLoaded {
            request_seq: 1,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: conv.clone(),
                messages: vec![make_msg("m1", "u1", "Anh Nam", 1_700_000_000_000, "Tin 1")],
                ..Default::default()
            }),
        },
    );
    // Simulate user scrolled up reading history
    h.set_chat_at_bottom_for_test(&conv.id, false);
    assert_eq!(h.unseen_while_scrolled_up_for_test(&conv.id), 0);

    // Realtime message arrives while scrolled up -> unseen counter increments without snapping
    h.apply_event_for_test(
        &ctx,
        zalo_rust::citilap_bridge::DeskEvent::SseSyncEvent(DeskSyncEvent {
            cursor: 50,
            event_type: "message.created".to_string(),
            conversation_id: conv.id.clone(),
            account_id: "acc_1".to_string(),
            entity_id: "m2".to_string(),
            created_at_ms: 1_700_000_010_000,
            data: json!({
                "message_id": "m2",
                "sender_origin": "CUSTOMER",
                "sender_id": "u2",
                "sender_name": "Chị Lan",
                "content_kind": "TEXT",
                "content_text": "Tin mới khi đang cuộn lên",
                "created_at_ms": 1_700_000_010_000_i64
            }),
            ..Default::default()
        }),
    );
    assert_eq!(h.unseen_while_scrolled_up_for_test(&conv.id), 1);
}

#[test]
fn review1_visible_mark_read_requires_focus_respects_manual_unread_and_acks_rendered_msg_only() {
    let mut conv = make_group_thread("conv_read_guard");
    conv.is_unread = true;
    conv.unread_count = 3;
    conv.context_version = Some(5);
    conv.unread_version = Some("uv_5".to_string());
    conv.last_message_id = Some("m_unloaded_newer".to_string());

    let rendered = vec![
        make_msg("m1", "u1", "Anh Nam", 1_700_000_000_000, "Tin 1"),
        make_msg("m2", "u2", "Chị Lan", 1_700_000_005_000, "Tin 2"),
    ];

    // Unfocused window MUST NOT mark read
    assert!(build_visible_read_request(&conv, &rendered, false, true).is_none());

    // Scrolled up MUST NOT mark read
    assert!(build_visible_read_request(&conv, &rendered, true, false).is_none());

    // Empty rendered list MUST NOT ack unloaded conv.last_message_id
    assert!(build_visible_read_request(&conv, &[], true, true).is_none());

    // Manual unread MUST NOT be overwritten automatically
    conv.marked_unread_manually = true;
    assert!(build_visible_read_request(&conv, &rendered, true, true).is_none());

    // Focused + at_bottom + not manually unread -> acks ONLY the last rendered message ("m2"),
    // NOT the unloaded conv.last_message_id ("m_unloaded_newer").
    conv.marked_unread_manually = false;
    let req = build_visible_read_request(&conv, &rendered, true, true)
        .expect("focused visible at-bottom thread should emit read ack");
    assert_eq!(req.conv_id, "conv_read_guard");
    assert_eq!(req.last_seen_message_id.as_deref(), Some("m2"));
    assert_eq!(req.expected_context_version, 5);
}

#[test]
fn review4_rest_delta_refresh_clears_unpinned_and_removed_reactions() {
    let mut existing = vec![{
        let mut m = make_msg("m_pin", "u1", "Anh Nam", 1_700_000_000_000, "Ghim tin này");
        m.is_pinned = true;
        m.reactions = vec![DeskMessageReaction {
            icon: "👍".to_string(),
            count: 2,
            ..Default::default()
        }];
        m
    }];

    // Authoritative REST delta returns explicit is_pinned=false and reactions=[]
    let mut updated = make_msg("m_pin", "u1", "Anh Nam", 1_700_000_000_000, "Ghim tin này");
    updated.is_pinned = false;
    updated.reactions = Vec::new();
    merge_desk_messages(
        &mut existing,
        vec![updated],
        false,
        &std::collections::HashMap::new(),
    );

    assert!(!existing[0].is_pinned, "REST delta must clear unpinned state");
    assert!(
        existing[0].reactions.is_empty(),
        "REST delta must clear removed reactions"
    );
}

#[test]
fn review6_edited_target_message_updates_object_quote_preview() {
    let mut target = make_msg(
        "br_edit_1",
        "u1",
        "Anh Nam",
        1_700_000_000_000,
        "Giá mới sau chỉnh sửa: 15 triệu",
    );
    target.external_msg_id = "ext_edit_1".to_string();
    target.is_edited = true;

    let stale_reply_obj = json!({
        "id": "br_edit_1",
        "external_msg_id": "ext_edit_1",
        "sender_name": "Anh Nam",
        "content_text": "Giá cũ trước chỉnh sửa: 18 triệu",
        "content_kind": "TEXT"
    });

    let preview = resolve_desk_quote_preview(&[target], &stale_reply_obj);
    assert_eq!(preview.target_msg_id.as_deref(), Some("br_edit_1"));
    assert_eq!(preview.snippet, "Giá mới sau chỉnh sửa: 15 triệu");
}

#[test]
fn review7_unread_finished_preserves_manual_unread_across_focused_render_and_read_finished_clears_it()
{
    let ctx = eframe::egui::Context::default();
    let mut conv = make_group_thread("conv_manual_unread");
    conv.context_version = Some(5);
    conv.unread_version = Some("uv_1".to_string());
    conv.last_message_id = Some("m2".to_string());
    conv.is_unread = false;
    conv.unread_count = 0;

    let mut h = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
    let cmd_rx = h.attach_mock_cmd_channel();
    h.set_connected_and_bootstrap(true, true);
    h.select_thread(&conv.id);
    while cmd_rx.try_recv().is_ok() {}

    h.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: 1,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: conv.clone(),
                messages: vec![
                    make_msg("m1", "u1", "Anh Nam", 1_700_000_000_000, "Tin 1"),
                    make_msg("m2", "u2", "Chị Lan", 1_700_000_005_000, "Tin 2"),
                ],
                ..Default::default()
            }),
        },
    );
    while cmd_rx.try_recv().is_ok() {}

    // User marks thread unread; server omits explicit marked_unread_manually (defaults true).
    h.apply_event_for_test(
        &ctx,
        DeskEvent::UnreadFinished(DeskReadOutcome {
            conv_id: conv.id.clone(),
            ok: true,
            conflict: false,
            is_unread: Some(true),
            unread_count: Some(1),
            marked_unread_manually: None,
            unread_version: Some("uv_2".to_string()),
            sync_cursor: Some(10),
            provider_read_synced: None,
            detail: String::new(),
        }),
    );
    assert_eq!(
        h.active_conv_marked_unread_manually(),
        Some(true),
        "UnreadFinished must set marked_unread_manually (defaulting true)"
    );

    // Render a focused frame at bottom -> MUST NOT auto-send DeskCmd::MarkRead.
    let focused_input = eframe::egui::RawInput {
        focused: true,
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(focused_input, |ui| {
        h.render_full_desk(ui);
    });
    out.textures_delta.clear();
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(cmd, DeskCmd::MarkRead(_)),
            "focused render must not overwrite manual unread with MarkRead: {cmd:?}"
        );
    }
    assert_eq!(h.active_conv_marked_unread_manually(), Some(true));

    // ReadFinished clears marked_unread_manually.
    h.apply_event_for_test(
        &ctx,
        DeskEvent::ReadFinished(DeskReadOutcome {
            conv_id: conv.id.clone(),
            ok: true,
            conflict: false,
            is_unread: Some(false),
            unread_count: Some(0),
            marked_unread_manually: Some(false),
            unread_version: Some("uv_3".to_string()),
            sync_cursor: Some(11),
            provider_read_synced: Some(true),
            detail: String::new(),
        }),
    );
    assert_eq!(
        h.active_conv_marked_unread_manually(),
        Some(false),
        "ReadFinished must clear marked_unread_manually"
    );
}

#[test]
fn review7_unfocused_initial_messages_loaded_suppresses_mark_read_until_focused_render() {
    let ctx = eframe::egui::Context::default();
    let mut conv = make_group_thread("conv_unfocused_init");
    conv.context_version = Some(7);
    conv.unread_version = Some("uv_7".to_string());
    conv.last_message_id = Some("m_unloaded_newer".to_string());
    conv.is_unread = true;
    conv.unread_count = 2;

    let mut h = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
    let cmd_rx = h.attach_mock_cmd_channel();
    h.set_connected_and_bootstrap(true, true);
    h.select_thread(&conv.id);
    while cmd_rx.try_recv().is_ok() {}

    // Put egui context into unfocused state BEFORE initial MessagesLoaded arrives.
    let unfocused_input = eframe::egui::RawInput {
        focused: false,
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut out_unfocused = ctx.run_ui(unfocused_input, |_| {});
    out_unfocused.textures_delta.clear();

    h.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: 1,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: conv.clone(),
                messages: vec![
                    make_msg("m1", "u1", "Anh Nam", 1_700_000_000_000, "Tin 1"),
                    make_msg("m2", "u2", "Chị Lan", 1_700_000_005_000, "Tin 2"),
                ],
                ..Default::default()
            }),
        },
    );
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(cmd, DeskCmd::MarkRead(_)),
            "unfocused initial MessagesLoaded must NOT dispatch MarkRead: {cmd:?}"
        );
    }

    // Once window becomes focused and renders the thread at bottom, MarkRead fires ONLY for
    // the last rendered message ("m2"), not unloaded conv.last_message_id ("m_unloaded_newer").
    let focused_input = eframe::egui::RawInput {
        focused: true,
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(focused_input, |ui| {
        h.render_full_desk(ui);
    });
    out.textures_delta.clear();
    let mut mark_read_req = None;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if let DeskCmd::MarkRead(req) = cmd {
            mark_read_req = Some(req);
        }
    }
    let req = mark_read_req.expect("focused render at bottom must dispatch MarkRead");
    assert_eq!(req.conv_id, "conv_unfocused_init");
    assert_eq!(
        req.last_seen_message_id.as_deref(),
        Some("m2"),
        "MarkRead must ack only the last rendered message, not unloaded conv.last_message_id"
    );
}

#[test]
fn p01_preview_only_quote_never_jumps_never_refreshes_and_yields_to_resolved_or_recall() {
    use serde_json::json;
    use zalo_rust::citilap_bridge::{
        is_realtime_message_incomplete, resolve_desk_quote_preview,
        resolve_desk_quote_target_index, upsert_desk_message_monotonic,
    };

    let parent = make_msg("m_parent", "u1", "Thắng", 1_700_000_000_000, "Máy còn sẵn");
    let preview_only_val = json!({
        "id": "m_parent",
        "sender_name": "",
        "content_text": "Đoạn xem trước chỉ xem",
        "content_kind": "TEXT",
        "preview_only": true
    });

    assert_eq!(
        resolve_desk_quote_target_index(&[parent.clone()], &preview_only_val),
        None,
        "preview_only must never resolve a jump target even if id collides"
    );
    let preview = resolve_desk_quote_preview(&[parent.clone()], &preview_only_val);
    assert!(preview.preview_only);
    assert_eq!(preview.target_idx, None);
    assert_eq!(preview.target_msg_id, None);
    assert_eq!(preview.snippet, "Đoạn xem trước chỉ xem");

    let mut msg = make_msg("m_child", "u2", "Vương", 1_700_000_010_000, "Ok chốt");
    msg.reply_to = Some(preview_only_val.clone());
    assert!(
        !is_realtime_message_incomplete(&msg, true, &[parent.clone()]),
        "preview_only with text must not trigger repeated authoritative refreshes"
    );

    let mut list = vec![msg.clone()];
    let mut resolved_update = make_msg("m_child", "u2", "Vương", 1_700_000_010_000, "Ok chốt");
    resolved_update.reply_to = Some(json!({
        "id": "m_parent",
        "sender_name": "Thắng",
        "content_text": "Máy còn sẵn",
        "content_kind": "TEXT"
    }));
    upsert_desk_message_monotonic(&mut list, resolved_update);
    assert_eq!(
        list[0]
            .reply_to
            .as_ref()
            .and_then(|v| v.get("preview_only"))
            .and_then(|v| v.as_bool()),
        None,
        "resolved reply_to must upgrade preview_only"
    );

    // Incoming preview_only must NOT downgrade resolved reply_to
    let mut downgrade_attempt = make_msg("m_child", "u2", "Vương", 1_700_000_010_000, "Ok chốt");
    downgrade_attempt.reply_to = Some(preview_only_val);
    upsert_desk_message_monotonic(&mut list, downgrade_attempt);
    assert_eq!(
        list[0]
            .reply_to
            .as_ref()
            .and_then(|v| v.get("id"))
            .and_then(|v| v.as_str()),
        Some("m_parent")
    );

    // Recalling the message must clear reply_to
    let mut recall_update = make_msg("m_child", "u2", "Vương", 1_700_000_010_000, "");
    recall_update.is_recalled = true;
    upsert_desk_message_monotonic(&mut list, recall_update);
    assert!(list[0].is_recalled);
    assert!(list[0].reply_to.is_none(), "recalled message must clear reply_to");
}

#[test]
fn parity82_group_sender_and_quote_use_loaded_identity() {
    use zalo_rust::citilap_bridge::same_desk_message_sender_identity;
    let mut a = make_msg("g1", "member", "Mai Anh", 1, "Đã cập nhật");
    let preview = resolve_desk_quote_preview(&[a.clone()], &json!({
        "id":"g1", "sender_name":"Tên cũ", "content_text":"Đã cập nhật"
    }));
    assert_eq!(preview.sender_name, "Mai Anh");
    for origin in ["CUSTOMER", "HUMAN_CHATWOOT"] {
        a.sender_origin = origin.into();
        for id in ["", "0", "unknown"] {
            a.sender_id = id.into();
            assert!(!same_desk_message_sender_identity(&a, &a, true));
        }
    }
}

#[test]
fn parity82_group_mention_and_avatar_permissions() {
    use eframe::egui;
    let url = "https://s120-ava-talk.zadn.vn/member/123.jpg";
    for (allowed, scope, expected) in [(true, "acc_1", true), (false, "acc_1", false), (true, "acc_2", false)] {
        let conv = make_group_thread("grp");
        let mut h = DeskNativeZaloTestHarness::new(vec![conv.clone()], vec![]);
        h.set_current_user_for_test(Some(serde_json::from_value(json!({
            "user_id":"sale", "role":"SALE", "account_scope_mode":"EXPLICIT",
            "allowed_account_ids":[scope], "permissions":{"view":true, "read_attachments":allowed}
        })).unwrap()));
        let m: DeskMessage = serde_json::from_value(json!({
            "id":"g1", "sender_origin":"CUSTOMER", "sender_name":"A", "sender_id":"123",
            "sender_avatar_url":url, "content_kind":"TEXT", "content_text":"😀 @Mai Anh ơi",
            "mentions":[{"uid":"321","pos":3,"len":8}]
        })).unwrap();
        h.set_active_conv_and_messages(conv, vec![m]);
        let rx = h.attach_mock_cmd_channel();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.))),
            ..Default::default()
        }, |ui| h.render_full_desk_with_zalo_for_test(ui, false, ""));
        out.textures_delta.clear();
        assert!(out.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Text(t) => t.galley.job.sections.iter().any(|s| {
                s.format.background != egui::Color32::TRANSPARENT && &t.galley.text()[s.byte_range.start.0..s.byte_range.end.0] == "@Mai Anh"
            }),
            _ => false,
        }), "full UTF-16 mention");
        assert_eq!(rx.try_iter().any(|cmd| matches!(cmd, DeskCmd::FetchAvatar { url: u, .. } if u == url)), expected);
    }
}

#[test]
fn parity82_member_avatar_bound_to_exact_wire_id() {
    use zalo_rust::chat::{ChatMessage, SidebarMember, Thread};
    use zalo_rust::citilap_bridge::{build_zalo_push_message, clamp_zalo_push_message};
    let url = "https://s120-ava-talk.zadn.vn/member/123.jpg";
    let mut thread = Thread { id:"50001".into(), is_group:true, ..Default::default() };
    thread.presentation.members.push(SidebarMember {
        id:"123".into(), name:"Mai Anh".into(), avatar:Some(url.into()), ..Default::default()
    });
    for (sender, expected) in [(Some("123"), Some(url)), (None, None), (Some("456"), None)] {
        let mut m = ChatMessage { id:"777".into(), sender:"Mai Anh".into(), text:"hello".into(), ..Default::default() };
        m.wire_ref.sender = sender.map(|id| json!(id));
        let push = build_zalo_push_message("9010021", &thread, &m).unwrap();
        let wire = serde_json::to_value(clamp_zalo_push_message(&push)).unwrap();
        assert_eq!(wire["senderAvatar"].as_str(), expected);
    }
}
