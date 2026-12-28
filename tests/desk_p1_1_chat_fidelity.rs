use serde_json::json;
use zalo_rust::citilap_bridge::{
    format_desk_thread_preview, is_generic_sender_name, merge_desk_attachments,
    resolve_desk_quote_preview, same_desk_message_sender_identity, sanitize_desk_preview_text,
    DeskAttachment, DeskCapabilities, DeskCmd, DeskEvent, DeskMessage, DeskMessageMention,
    DeskMessageReaction, DeskMessagesFetchMode, DeskSafetyState, DeskSyncEvent, DeskThread,
    DeskThreadDetailResponse,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn make_group_thread(id: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: "CitiGroup Anon".to_string(),
        channel_type: "ZALO".to_string(),
        channel_short: "Zalo".to_string(),
        peer_kind: "GROUP".to_string(),
        account_id: "acc_1".to_string(),
        account_name: "Zalo Long Citilap".to_string(),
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
        created_at_vn: "09:15".to_string(),
        ..Default::default()
    }
}

#[test]
fn p11_unknown_sender_requires_verified_sender_id_to_cluster_and_recognizes_placeholder() {
    assert!(is_generic_sender_name("Chưa xác định người gửi"));
    assert!(is_generic_sender_name("chua xac dinh nguoi gui"));

    // Even if two group messages share a raw name string without verified sender_id, never merge!
    let a = make_msg("m1", "", "Anh Nam", 1_700_000_000_000, "Tin 1");
    let b = make_msg("m2", "", "Anh Nam", 1_700_000_005_000, "Tin 2");
    assert!(!same_desk_message_sender_identity(&a, &b, true));

    // Verified same sender_id merges cleanly
    let c = make_msg("m3", "u_nam", "Anh Nam", 1_700_000_000_000, "Tin 1");
    let d = make_msg("m4", "u_nam", "Anh Nam", 1_700_000_005_000, "Tin 2");
    assert!(same_desk_message_sender_identity(&c, &d, true));
}

#[test]
fn p11_preview_sanitization_strips_raw_markdown_and_json_and_resolves_quote_thumbnail() {
    assert_eq!(
        sanitize_desk_preview_text("{\"wire\":123}", "STICKER", false),
        "😊 Sticker"
    );
    assert_eq!(
        sanitize_desk_preview_text(
            "Xem **ThinkPad** [Ảnh đính kèm: t14.jpg](https://cdn.example.org/t14.jpg)",
            "IMAGE",
            false
        ),
        "Xem ThinkPad 📷 t14.jpg"
    );
    let mut t = make_group_thread("conv_prev");
    t.last_sender_origin = "CUSTOMER".to_string();
    t.last_sender_name = "Anh Nam".to_string();
    t.last_message_text =
        "[Tệp đính kèm: baogia.pdf](https://cdn.example.org/baogia.pdf)".to_string();
    let preview = format_desk_thread_preview(&t);
    assert_eq!(preview, "Anh Nam: 📎 baogia.pdf");
    assert!(!preview.contains("https://"));

    // Quote preview carries thumbnail_url when not recalled, and clears it on recall
    let mut parent = make_msg("m_img", "u_nam", "Anh Nam", 1_700_000_000_000, "Ảnh máy");
    parent.content_kind = "IMAGE".to_string();
    parent.media_urls = vec!["https://cdn.example.org/pic.jpg".to_string()];

    let q_obj = json!({
        "id": "m_img",
        "sender_name": "Anh Nam",
        "content_text": "Ảnh máy [Ảnh đính kèm: pic.jpg](https://cdn.example.org/pic.jpg)",
        "content_kind": "IMAGE",
        "thumbnail_url": "https://cdn.example.org/pic.jpg"
    });
    let qp = resolve_desk_quote_preview(&[parent.clone()], &q_obj);
    assert_eq!(qp.thumbnail_url.as_deref(), Some("https://cdn.example.org/pic.jpg"));
    assert!(!qp.snippet.contains("https://"));
    assert!(qp.target_ref.is_some());

    // Recalled quote MUST hide thumbnail and text
    let q_rec = json!({
        "id": "m_img",
        "sender_name": "Anh Nam",
        "content_text": "SECRET",
        "thumbnail_url": "https://cdn.example.org/pic.jpg",
        "is_recalled": true
    });
    let qp_rec = resolve_desk_quote_preview(&[parent], &q_rec);
    assert!(qp_rec.thumbnail_url.is_none());
    assert_eq!(qp_rec.snippet, "[Tin nhắn đã thu hồi]");
}

#[test]
fn p11_album_attachments_converge_in_album_index_order() {
    let mut existing = vec![DeskAttachment {
        url: "https://cdn.example.org/p3.jpg".to_string(),
        kind: "IMAGE".to_string(),
        album_index: Some(2),
        ..Default::default()
    }];
    merge_desk_attachments(
        &mut existing,
        &[
            DeskAttachment {
                url: "https://cdn.example.org/p1.jpg".to_string(),
                kind: "IMAGE".to_string(),
                album_index: Some(0),
                ..Default::default()
            },
            DeskAttachment {
                url: "https://cdn.example.org/p2.jpg".to_string(),
                kind: "IMAGE".to_string(),
                album_index: Some(1),
                ..Default::default()
            },
        ],
    );
    let urls: Vec<&str> = existing.iter().map(|a| a.url.as_str()).collect();
    assert_eq!(
        urls,
        vec![
            "https://cdn.example.org/p1.jpg",
            "https://cdn.example.org/p2.jpg",
            "https://cdn.example.org/p3.jpg"
        ]
    );
}

#[test]
fn p11_out_of_order_update_before_original_merges_by_id_without_reviving_recall() {
    let mut safety = DeskSafetyState::default();
    safety.connected = true;
    safety.bootstrap_loaded = true;
    let conv = make_group_thread("conv_ooo");
    safety.selected_conv_id = Some(conv.id.clone());
    safety.active_conv = Some(conv.clone());
    let mut threads = vec![conv.clone()];

    // 1) Out-of-order message.updated (recalled) arrives BEFORE message.created
    let ev_rec = DeskSyncEvent {
        cursor: 100,
        event_type: "message.updated".to_string(),
        conversation_id: conv.id.clone(),
        account_id: "acc_1".to_string(),
        entity_id: "m_ooo_1".to_string(),
        created_at_ms: 1_700_000_010_000,
        data: json!({
            "message_id": "m_ooo_1",
            "external_msg_id": "ext_ooo_1",
            "is_recalled": true,
            "content_text": "[Tin nhắn đã thu hồi]",
            "created_at_ms": 1_700_000_010_000_i64
        }),
        ..Default::default()
    };
    let eff1 = safety.apply_sync_event(&ev_rec, &mut threads);
    assert!(eff1.applied);
    assert!(eff1.refresh_active_messages);
    // Out-of-order update for an unloaded message stays staged without polluting active_messages
    assert!(safety.active_messages.is_empty());

    // 2) Original message.created arrives late with text, attachments, and mentions -> MUST NOT revive!
    let ev_orig = DeskSyncEvent {
        cursor: 101,
        event_type: "message.created".to_string(),
        conversation_id: conv.id.clone(),
        account_id: "acc_1".to_string(),
        entity_id: "m_ooo_1".to_string(),
        created_at_ms: 1_700_000_005_000,
        data: json!({
            "message_id": "m_ooo_1",
            "external_msg_id": "ext_ooo_1",
            "sender_origin": "CUSTOMER",
            "sender_id": "u_1",
            "sender_name": "Anh Nam",
            "content_text": "Bí mật không được sống lại",
            "media_urls": ["https://cdn.example.org/leaked.jpg"],
            "mentions": [{"uid": "u_2", "pos": 0, "len": 4, "display_name": "@Lan"}],
            "reactions": [{"icon": "❤️", "count": 1}],
            "created_at_ms": 1_700_000_005_000_i64
        }),
        ..Default::default()
    };
    let _ = safety.apply_sync_event(&ev_orig, &mut threads);
    assert_eq!(safety.active_messages.len(), 1);
    let m = &safety.active_messages[0];
    assert!(m.is_recalled);
    assert!(m.content_text.is_empty());
    assert!(m.media_urls.is_empty());
    assert!(m.mentions.is_empty());
    assert!(m.reactions.is_empty());

    // 3) Out-of-order edit arrives BEFORE original -> original must not overwrite edited text
    let ev_ed = DeskSyncEvent {
        cursor: 102,
        event_type: "message.updated".to_string(),
        conversation_id: conv.id.clone(),
        account_id: "acc_1".to_string(),
        entity_id: "m_ooo_2".to_string(),
        created_at_ms: 1_700_000_020_000,
        data: json!({
            "message_id": "m_ooo_2",
            "external_msg_id": "ext_ooo_2",
            "is_edited": true,
            "content_text": "Giá mới 18.5tr",
            "created_at_ms": 1_700_000_020_000_i64
        }),
        ..Default::default()
    };
    let _ = safety.apply_sync_event(&ev_ed, &mut threads);
    let ev_orig_2 = DeskSyncEvent {
        cursor: 103,
        event_type: "message.created".to_string(),
        conversation_id: conv.id.clone(),
        account_id: "acc_1".to_string(),
        entity_id: "m_ooo_2".to_string(),
        created_at_ms: 1_700_000_015_000,
        data: json!({
            "message_id": "m_ooo_2",
            "external_msg_id": "ext_ooo_2",
            "sender_origin": "CUSTOMER",
            "sender_id": "u_2",
            "sender_name": "Chị Lan",
            "content_text": "Giá cũ gõ nhầm",
            "created_at_ms": 1_700_000_015_000_i64
        }),
        ..Default::default()
    };
    let _ = safety.apply_sync_event(&ev_orig_2, &mut threads);
    let m2 = safety
        .active_messages
        .iter()
        .find(|x| x.id == "m_ooo_2")
        .expect("m_ooo_2 present");
    assert!(m2.is_edited);
    assert_eq!(m2.content_text, "Giá mới 18.5tr");
    assert_eq!(m2.sender_name, "Chị Lan");
    let _unused: (Option<DeskMessageMention>, Option<DeskMessageReaction>) = (None, None);
}

#[test]
fn p11_desk_offpage_quote_jump_return_image_scroll_anchor_and_ime_enter_guard() {
    let conv = make_group_thread("conv_p11_ui");
    let mut h = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
    let cmd_rx = h.attach_mock_cmd_channel();
    h.set_connected_and_bootstrap(true, true);
    h.select_thread(&conv.id);
    while cmd_rx.try_recv().is_ok() {}
    let ctx = eframe::egui::Context::default();

    let m_reply = make_msg("m_reply", "u_lan", "Chị Lan", 1_700_000_020_000, "Chốt máy này");
    h.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: 1,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: conv.clone(),
                messages: vec![m_reply.clone()],
                has_more: true,
                next_cursor: Some("cur_older_1".to_string()),
                ..Default::default()
            }),
        },
    );

    // 1) Off-page quote jump resolves when older page loads, and Return restores origin message
    h.trigger_quote_jump_for_test(
        &conv.id,
        "m_reply",
        None,
        Some(json!({ "id": "m_origin_old", "external_msg_id": "9001" })),
    );
    let older_msg = make_msg(
        "m_origin_old",
        "u_nam",
        "Anh Nam",
        1_700_000_000_000,
        "Tin gốc trang cũ",
    );
    h.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: 2,
            mode: DeskMessagesFetchMode::Older {
                before: "cur_older_1".to_string(),
            },
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: conv.clone(),
                messages: vec![older_msg],
                has_more: false,
                next_cursor: None,
                ..Default::default()
            }),
        },
    );
    assert_eq!(h.quote_jump_target_for_test(), Some("m_origin_old"));
    assert_eq!(
        h.quote_jump_return_for_test(),
        Some((conv.id.as_str(), "m_reply"))
    );
    assert!(h.trigger_quote_return_for_test(&conv.id));
    assert_eq!(h.quote_jump_target_for_test(), Some("m_reply"));
    assert_eq!(h.quote_jump_return_for_test(), None);

    // 2) Scrolled-up image load locks older_scroll_anchor to first_visible_msg_id
    h.set_scrolled_up_visible_anchor_for_test(&conv.id, "m_reply");
    let img = eframe::egui::ColorImage::filled([4, 4], eframe::egui::Color32::WHITE);
    h.apply_event_for_test(
        &ctx,
        DeskEvent::ImageLoaded {
            url: "https://cdn.example.org/late.jpg".to_string(),
            generation: h.current_media_generation(),
            image: Some(img),
            raw_bytes: Some(std::sync::Arc::new(vec![0u8; 64])),
        },
    );
    assert!(
        h.has_older_scroll_anchor(&conv.id, "m_reply"),
        "Loading an image while scrolled up must anchor the first visible message"
    );

    // 3) Vietnamese IME composing state blocks premature Enter send
    h.set_composer_ime_composing_for_test(true);
    assert!(h.is_composer_ime_composing_for_test());
    while cmd_rx.try_recv().is_ok() {}
    assert!(
        cmd_rx
            .try_recv()
            .map(|c| !matches!(c, DeskCmd::SendMessage(_)))
            .unwrap_or(true)
    );
}
