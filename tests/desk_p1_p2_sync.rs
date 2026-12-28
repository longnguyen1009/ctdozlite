//! Offline P1 native Zalo push and P2 Desk cursor/filter/delta/SSE sync regression tests.

use std::collections::HashMap;

use serde_json::json;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::citilap_bridge::{
    build_fetch_messages_query_with_mode, build_threads_query_params,
    collect_live_zalo_push_messages, mark_known_zalo_messages, merge_desk_threads,
    parse_sse_frames, sort_public_addrs_ipv4_first, DeskBootstrap, DeskCapabilities,
    DeskDeliveryUpdate, DeskMessage, DeskMessagesFetchMode, DeskSafetyState, DeskSseAction,
    DeskThread, DeskThreadDetailResponse, DeskThreadsResponse, DeskWhoCounts, DeskZaloDedupCache,
    MessagesLoadedEffect, ThreadQuery, DEFAULT_DELTA_OVERLAP,
};
use zalo_rust::message_model::{MessageKind, WireMessageRef};

#[test]
fn sync_replay_keeps_account_and_history_window_isolated() {
    use zalo_rust::citilap_bridge::DeskSyncEvent;
    let mut state = DeskSafetyState::default();
    let mut rows = vec![DeskThread {
        id: "conv".into(),
        account_id: "alpha".into(),
        is_unread: true,
        unread_version: Some("v3".into()),
        last_message_ts_ms: 2000,
        ..Default::default()
    }];
    state.active_conv = Some(rows[0].clone());
    state.selected_conv_id = Some("conv".into());
    let mut ev = DeskSyncEvent {
        cursor: 1,
        event_type: "message.updated".into(),
        account_id: "alpha".into(),
        conversation_id: "conv".into(),
        created_at_ms: 9999,
        data: json!({"message_id":"old","media_urls":["https://cdn.example.org/photo.jpg"]}),
        ..Default::default()
    };
    assert!(state.apply_sync_event(&ev, &mut rows).refresh_active_messages);
    assert!(state.active_messages.is_empty());
    ev.cursor += 1;
    ev.event_type = "message.created".into();
    ev.data = json!({"message_id":"old","content_text":"history","created_at_ms":1000});
    assert!(state.apply_sync_event(&ev, &mut rows).refresh_threads);
    assert_eq!(rows[0].last_message_ts_ms, 2000);
    assert!(state.apply_sync_event(&ev, &mut rows).duplicate_cursor);
    assert_eq!(state.active_messages.len(), 1);
    ev.cursor += 1;
    ev.event_type = "read_watermark.updated".into();
    ev.data = json!({"is_unread":false,"unread_version":"v2"});
    state.apply_sync_event(&ev, &mut rows);
    assert!(rows[0].is_unread);
    ev.cursor += 1;
    ev.account_id = "beta".into();
    ev.data = json!({"is_unread":false,"unread_version":"v4"});
    state.apply_sync_event(&ev, &mut rows);
    assert!(rows[0].is_unread && state.active_conv.as_ref().unwrap().is_unread);
    ev.cursor += 1;
    ev.account_id = "alpha".into();
    state.apply_sync_event(&ev, &mut rows);
    assert!(!rows[0].is_unread && !state.active_conv.as_ref().unwrap().is_unread);
}

fn make_zalo_thread(id: &str, is_group: bool, messages: Vec<ChatMessage>) -> Thread {
    Thread {
        presentation: Default::default(),
        id: id.to_string(),
        name: format!("Thread {id}"),
        preview: String::new(),
        time: String::new(),
        avatar: None,
        is_group,
        messages,
        unread: Default::default(),
        vanish: None,
    }
}

fn make_desk_msg(id: &str, ms: i64, text: &str, status: &str) -> DeskMessage {
    DeskMessage {
        id: id.to_string(),
        sender_origin: "HUMAN_CHATWOOT".to_string(),
        sender_name: "Sale".to_string(),
        content_kind: "TEXT".to_string(),
        content_text: text.to_string(),
        created_at_ms: ms,
        delivery_status: status.to_string(),
        ..Default::default()
    }
}

fn make_desk_thread(id: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: format!("Khach {id}"),
        context_version: Some(4),
        handoff_version: Some(2),
        last_message_id: Some("m_latest".to_string()),
        ..Default::default()
    }
}

#[test]
fn p1_push_live_zalo_threads_no_truncation_scoped_dedup_metadata_and_media_only() {
    let mut dedup = DeskZaloDedupCache::new();

    let hist_msg = ChatMessage {
        id: "hist_1".to_string(),
        sender: "Khach".to_string(),
        text: "Old history message".to_string(),
        ts: 1_700_000_000_000,
        ..Default::default()
    };
    let existing = vec![make_zalo_thread("t_burst", false, vec![hist_msg.clone()])];
    mark_known_zalo_messages(&mut dedup, "111222", &existing);

    let mut burst = vec![hist_msg];
    for idx in 1..=12 {
        let mut msg = ChatMessage {
            id: format!("live_{idx}"),
            sender: "Khach A".to_string(),
            text: format!("Live msg {idx}"),
            ts: 1_700_000_100_000 + idx,
            is_outgoing: false,
            reply_to_id: if idx == 3 {
                Some("live_2".to_string())
            } else {
                None
            },
            wire_ref: WireMessageRef {
                sender: Some(json!("999001")),
                original_type: Some(json!("webchat")),
                ..Default::default()
            },
            ..Default::default()
        };
        if idx == 10 {
            msg.kind = MessageKind::Photo;
            msg.text.clear();
            msg.photo_original_url = Some("https://cdn.zdn.vn/photo10.jpg".to_string());
            msg.wire_ref.original_type = None;
        } else if idx == 11 {
            msg.kind = MessageKind::Sticker;
            msg.text.clear();
            msg.sticker_id = Some(42001);
            msg.wire_ref.original_type = None;
        } else if idx == 12 {
            msg.kind = MessageKind::Voice;
            msg.text.clear();
            msg.wire_ref.original_type = None;
        }
        burst.push(msg);
    }

    burst.push(ChatMessage {
        id: "backup:restored_1".to_string(),
        text: "Should never flood".to_string(),
        backup_local_id: Some("local_1".to_string()),
        ..Default::default()
    });
    burst.push(ChatMessage {
        id: "hist_src_1".to_string(),
        text: "From history source".to_string(),
        history_source: Some(json!({"source": "archive"})),
        ..Default::default()
    });
    burst.push(ChatMessage {
        id: "empty_text_only".to_string(),
        text: "   ".to_string(),
        kind: MessageKind::Text,
        ..Default::default()
    });

    let updates = vec![make_zalo_thread("t_burst", true, burst)];
    let pushed = collect_live_zalo_push_messages(&mut dedup, "111222", &updates, &existing);
    assert_eq!(pushed.len(), 12, "must not truncate bursts at 5 messages");
    assert_eq!(pushed[0].msg_id, "live_1");
    assert_eq!(pushed[11].msg_id, "live_12");

    let reply_json = serde_json::to_value(&pushed[2]).expect("serialize reply msg");
    assert_eq!(reply_json["senderId"], "999001");
    assert_eq!(reply_json["msgType"], "webchat");
    assert_eq!(reply_json["replyToId"], "live_2");
    assert!(reply_json.get("imageUrl").is_none());

    let photo_json = serde_json::to_value(&pushed[9]).expect("serialize media-only photo");
    assert_eq!(photo_json["msgType"], "chat.photo");
    assert_eq!(photo_json["imageUrl"], "https://cdn.zdn.vn/photo10.jpg");
    assert_eq!(photo_json["text"], "");

    assert_eq!(pushed[10].msg_type, "chat.sticker");
    assert_eq!(pushed[11].msg_type, "chat.voice");

    let replay = collect_live_zalo_push_messages(&mut dedup, "111222", &updates, &existing);
    assert!(replay.is_empty(), "same account/thread/msg must dedup");

    let same_msg_other_thread = vec![make_zalo_thread(
        "t_other",
        false,
        vec![ChatMessage {
            id: "live_1".to_string(),
            text: "Same msg id in another thread".to_string(),
            ..Default::default()
        }],
    )];
    let other_thread_pushed =
        collect_live_zalo_push_messages(&mut dedup, "111222", &same_msg_other_thread, &[]);
    assert_eq!(other_thread_pushed.len(), 1);
    assert_eq!(other_thread_pushed[0].sender_id.as_deref(), Some("t_other"));

    let other_account_pushed =
        collect_live_zalo_push_messages(&mut dedup, "333444", &same_msg_other_thread, &[]);
    assert_eq!(
        other_account_pushed.len(),
        1,
        "dedup must be scoped by account uin"
    );
}

#[test]
fn p2_dto_defaults_and_null_safety_for_new_fields() {
    let raw_detail = json!({
        "ok": true,
        "delta": true,
        "has_more": true,
        "next_cursor": "cur_older_1",
        "latest_cursor": "cur_latest_9",
        "delivery_updates": {
            "m1": { "delivery_status": "sent", "delivery_error": null }
        },
        "conversation": {
            "id": "conv_1",
            "capabilities": { "send_text": true, "quote": true }
        },
        "messages": [
            {
                "id": "m1",
                "content_text": "hello",
                "created_at_ms": 1700000001234_i64,
                "caption_text": "cap",
                "media_urls": ["https://cdn.example/1.jpg"],
                "delivery_status": "queued",
                "delivery_error": null,
                "reply_to": { "id": "m0", "text": "quoted" }
            },
            {
                "id": "m2",
                "created_at_ms": null,
                "caption_text": null,
                "media_urls": null,
                "delivery_status": null,
                "delivery_error": null,
                "reply_to": null
            }
        ]
    });

    let detail: DeskThreadDetailResponse =
        serde_json::from_value(raw_detail).expect("detail deserializes");
    assert!(detail.delta);
    assert!(detail.has_more);
    assert_eq!(detail.next_cursor.as_deref(), Some("cur_older_1"));
    assert_eq!(detail.latest_cursor.as_deref(), Some("cur_latest_9"));
    assert!(detail.conversation.capabilities.quote);
    assert_eq!(detail.messages[0].created_at_ms, 1_700_000_001_234);
    assert_eq!(detail.messages[0].caption_text, "cap");
    assert_eq!(detail.messages[0].media_urls, vec!["https://cdn.example/1.jpg"]);
    assert_eq!(detail.messages[0].delivery_status, "queued");
    assert_eq!(detail.messages[0].delivery_error, "");
    assert!(detail.messages[0].reply_to.is_some());
    assert_eq!(detail.messages[1].created_at_ms, 0);
    assert_eq!(detail.messages[1].caption_text, "");
    assert!(detail.messages[1].media_urls.is_empty());
    assert_eq!(detail.messages[1].delivery_status, "");
    assert_eq!(detail.messages[1].delivery_error, "");
    assert!(detail.messages[1].reply_to.is_none());

    let default_caps: DeskCapabilities =
        serde_json::from_value(json!({})).expect("default capabilities");
    assert!(!default_caps.quote);

    let threads_res: DeskThreadsResponse = serde_json::from_value(json!({
        "ok": true,
        "total": 42,
        "has_more": true,
        "next_cursor": "cur_list_2",
        "who_counts": { "you": 2, "ai": 10, "owner": 3, "log": 1, "all": 16, "unread": 7 },
        "threads": []
    }))
    .expect("threads response");
    assert!(threads_res.has_more);
    assert_eq!(threads_res.next_cursor.as_deref(), Some("cur_list_2"));
    assert_eq!(threads_res.who_counts.unread, 7);
    assert_eq!(threads_res.who_counts.all, 16);
}

#[test]
fn p2_thread_list_cursor_filters_append_dedup_and_stale_guard() {
    let q = ThreadQuery {
        channel: "FANPAGE".to_string(),
        peer: "COMMENT".to_string(),
        account_id: "acc_fp_1".to_string(),
        who: "you".to_string(),
        handoff: "AI_DRAFT".to_string(),
        outcome: "QUALIFIED".to_string(),
        q: "thinkpad".to_string(),
        unread_only: true,
        cursor: Some("cur_page_2".to_string()),
        ..ThreadQuery::default()
    };
    let params = build_threads_query_params(&q, 60);
    assert!(params.contains(&("limit", "60".to_string())));
    assert!(params.contains(&("channel", "FANPAGE".to_string())));
    assert!(params.contains(&("peer", "COMMENT".to_string())));
    assert!(params.contains(&("account_id", "acc_fp_1".to_string())));
    assert!(params.contains(&("who", "you".to_string())));
    assert!(params.contains(&("handoff", "AI_DRAFT".to_string())));
    assert!(params.contains(&("outcome", "QUALIFIED".to_string())));
    assert!(params.contains(&("q", "thinkpad".to_string())));
    assert!(params.contains(&("unread_only", "true".to_string())));
    assert!(params.contains(&("cursor", "cur_page_2".to_string())));

    let mut state = DeskSafetyState::new();
    let mut threads = Vec::new();

    let seq1 = state.begin_fetch_threads(true);
    let page1 = DeskThreadsResponse {
        ok: true,
        has_more: true,
        next_cursor: Some("cur_2".to_string()),
        who_counts: DeskWhoCounts {
            you: 1,
            unread: 5,
            ..Default::default()
        },
        threads: vec![make_desk_thread("c1"), make_desk_thread("c2")],
        ..Default::default()
    };
    assert!(state.apply_threads_loaded(seq1, false, &page1));
    merge_desk_threads(&mut threads, page1.threads, false);
    assert_eq!(threads.len(), 2);

    let (seq2, cursor2) = state
        .begin_load_more_threads()
        .expect("cursor pagination starts");
    assert_eq!(cursor2, "cur_2");
    assert!(
        state.begin_load_more_threads().is_none(),
        "prevent duplicate concurrent load more"
    );

    let page2 = DeskThreadsResponse {
        ok: true,
        has_more: false,
        next_cursor: None,
        threads: vec![make_desk_thread("c2"), make_desk_thread("c3")],
        ..Default::default()
    };
    assert!(state.apply_threads_loaded(seq2, true, &page2));
    merge_desk_threads(&mut threads, page2.threads.clone(), true);
    let ids: Vec<&str> = threads.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["c1", "c2", "c3"]);
    assert!(!state.threads_has_more);

    let seq_filter = state.begin_fetch_threads(true);
    assert!(!state.apply_threads_loaded(seq2, false, &page2));
    assert!(state.apply_threads_loaded(
        seq_filter,
        false,
        &DeskThreadsResponse {
            ok: true,
            ..Default::default()
        }
    ));
}

#[test]
fn p2_load_older_and_after_overlap_delta_merge_with_delivery_updates_and_stale_guards() {
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });

    let seq_init = state.select_thread("conv_1".to_string());
    let init_detail = DeskThreadDetailResponse {
        ok: true,
        has_more: true,
        next_cursor: Some("before_m2".to_string()),
        latest_cursor: Some("after_m3".to_string()),
        conversation: make_desk_thread("conv_1"),
        messages: vec![
            make_desk_msg("m2", 2000, "second", "queued"),
            make_desk_msg("m3", 3000, "third", "queued"),
        ],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded_with_mode(seq_init, &DeskMessagesFetchMode::Initial, init_detail),
        MessagesLoadedEffect::Applied { .. }
    ));
    assert_eq!(state.active_messages.len(), 2);
    assert_eq!(state.messages_older_cursor.as_deref(), Some("before_m2"));
    assert_eq!(state.messages_latest_cursor.as_deref(), Some("after_m3"));

    let (cid_old, seq_old, mode_old) = state
        .begin_load_older_messages()
        .expect("load older available");
    assert_eq!(cid_old, "conv_1");
    let q_old = build_fetch_messages_query_with_mode(120, &mode_old);
    assert!(q_old.contains(&("before", "before_m2".to_string())));
    assert!(q_old.iter().all(|(k, _)| *k != "mark_read"));

    let (cid_delta, seq_delta, mode_delta) = state
        .begin_delta_refresh_messages(DEFAULT_DELTA_OVERLAP)
        .expect("delta refresh available");
    assert_eq!(cid_delta, "conv_1");
    let q_delta = build_fetch_messages_query_with_mode(120, &mode_delta);
    assert!(q_delta.contains(&("after", "after_m3".to_string())));
    assert!(q_delta.contains(&("overlap", DEFAULT_DELTA_OVERLAP.to_string())));

    let mut delivery_updates = HashMap::new();
    delivery_updates.insert(
        "m2".to_string(),
        DeskDeliveryUpdate {
            delivery_status: "sent".to_string(),
            delivery_error: String::new(),
        },
    );
    delivery_updates.insert(
        "m3".to_string(),
        DeskDeliveryUpdate {
            delivery_status: "failed".to_string(),
            delivery_error: "network error".to_string(),
        },
    );
    let delta_detail = DeskThreadDetailResponse {
        ok: true,
        delta: true,
        has_more: false,
        latest_cursor: Some("after_m4".to_string()),
        delivery_updates,
        conversation: make_desk_thread("conv_1"),
        messages: vec![
            make_desk_msg("m3", 3000, "third", "failed"),
            make_desk_msg("m2_delayed", 2500, "delayed import", "sent"),
            make_desk_msg("m4", 4000, "fourth", "sent"),
        ],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded_with_mode(seq_delta, &mode_delta, delta_detail),
        MessagesLoadedEffect::Applied { .. }
    ));

    let older_detail = DeskThreadDetailResponse {
        ok: true,
        has_more: false,
        next_cursor: None,
        conversation: make_desk_thread("conv_1"),
        messages: vec![
            make_desk_msg("m1", 1000, "first", "sent"),
            make_desk_msg("m2", 2000, "second", "sent"),
        ],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded_with_mode(seq_old, &mode_old, older_detail),
        MessagesLoadedEffect::Applied { .. }
    ));

    let ids: Vec<&str> = state.active_messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, vec!["m1", "m2", "m2_delayed", "m3", "m4"]);
    assert_eq!(state.active_messages[1].delivery_status, "sent");
    assert_eq!(state.active_messages[3].delivery_status, "failed");
    assert_eq!(state.active_messages[3].delivery_error, "network error");
    assert!(!state.messages_has_more_older);
    assert_eq!(state.messages_latest_cursor.as_deref(), Some("after_m4"));

    let _seq_other = state.select_thread("conv_2".to_string());
    let stale_delta = DeskThreadDetailResponse {
        ok: true,
        delta: true,
        conversation: make_desk_thread("conv_1"),
        messages: vec![make_desk_msg("m5", 5000, "stale", "sent")],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded_with_mode(seq_delta + 1, &mode_delta, stale_delta),
        MessagesLoadedEffect::IgnoredStale
    ));
    assert!(state.active_messages.is_empty());
}

#[test]
fn p2_sse_parsing_missed_sequence_resync_reconnect_and_connected_false() {
    let mut buf = String::from(
        ": keepalive\r\n\r\ndata: {\"type\":\"connected\",\"seq\":10,\"conv_id\":\"\"}\r\n\r\ndata: {\"seq\":11,\"conv_id\":\"c1\"}\n\npartial",
    );
    let frames = parse_sse_frames(&mut buf);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].event_type, "connected");
    assert_eq!(frames[0].seq, Some(10));
    assert_eq!(frames[1].conv_id, "c1");
    assert_eq!(frames[1].seq, Some(11));
    assert_eq!(buf, "partial");

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        latest_seq: 10,
        ..Default::default()
    });

    assert_eq!(
        state.on_sse_event(true, Some(10), ""),
        DeskSseAction::IgnoreDuplicate
    );
    assert_eq!(
        state.on_sse_event(false, Some(11), "c1"),
        DeskSseAction::RefreshTarget {
            conv_id: "c1".to_string()
        }
    );
    assert_eq!(
        state.on_sse_event(false, Some(11), "c1"),
        DeskSseAction::IgnoreDuplicate
    );
    assert_eq!(
        state.on_sse_event(false, Some(14), "c2"),
        DeskSseAction::ResyncAll
    );
    assert_eq!(state.last_seen_seq(), Some(14));

    state.on_connected(false);
    assert!(!state.connected);
    state.on_connected(true);
    assert_eq!(
        state.on_sse_event(true, Some(14), ""),
        DeskSseAction::ResyncAll
    );

    state.on_connected(false);
    state.on_connected(true);
    assert_eq!(
        state.on_sse_event(true, Some(2), ""),
        DeskSseAction::ResyncAll
    );
    assert_eq!(state.last_seen_seq(), Some(2));
}

#[test]
fn sort_public_addrs_ipv4_first_and_desk_thread_avatar_url_defaults() {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    let v6_a = SocketAddr::new(IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0, 0, 0, 0, 0, 1)), 443);
    let v4_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443);
    let v6_b = SocketAddr::new(IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888)), 443);
    let v4_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 443);
    let v4_c = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(104, 16, 1, 1)), 443);

    assert_eq!(
        sort_public_addrs_ipv4_first(vec![v6_a, v4_a, v6_b, v4_b, v4_c]),
        vec![v4_a, v4_b, v4_c, v6_a, v6_b]
    );
    assert!(sort_public_addrs_ipv4_first(Vec::new()).is_empty());
    assert_eq!(sort_public_addrs_ipv4_first(vec![v4_b, v4_a]), vec![v4_b, v4_a]);
    assert_eq!(sort_public_addrs_ipv4_first(vec![v6_b, v6_a]), vec![v6_b, v6_a]);

    let with_av: DeskThread = serde_json::from_value(json!({
        "id": "conv_av_1",
        "avatar_url": "https://s120-ava-talk.zadn.vn/a/b.jpg"
    }))
    .expect("deserialize avatar_url");
    assert_eq!(with_av.avatar_url, "https://s120-ava-talk.zadn.vn/a/b.jpg");

    let null_av: DeskThread = serde_json::from_value(json!({
        "id": "conv_av_2",
        "avatar_url": null
    }))
    .expect("deserialize null avatar_url");
    assert_eq!(null_av.avatar_url, "");

    let missing_av: DeskThread = serde_json::from_value(json!({
        "id": "conv_av_3"
    }))
    .expect("deserialize missing avatar_url");
    assert_eq!(missing_av.avatar_url, "");
}

#[test]
fn p10_verified_source_badge_and_unverified_hides_uin() {
    use zalo_rust::citilap_bridge::{DeskSourceRefs, format_verified_source_badge};

    let verified_thread = DeskThread {
        id: "conv_z1".to_string(),
        channel_short: "Zalo".to_string(),
        account_id: "acc_zalo_10001".to_string(),
        account_name: "Zalo Shop 01".to_string(),
        source_refs: DeskSourceRefs {
            provider: "zalo_ctdozlite".to_string(),
            connection_id: Some("conn_ctdo_10001".to_string()),
            connection_label: Some("Zalo Shop 01".to_string()),
            channel_label: "Zalo".to_string(),
            verified_uin: Some("10001".to_string()),
            verified: true,
            badge_text: "Zalo · Zalo Shop 01 · UIN 10001".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };
    let (badge, ok) = format_verified_source_badge(&verified_thread);
    assert!(ok);
    assert_eq!(badge, "Gửi bằng: Zalo · Zalo Shop 01 · UIN 10001");

    // Disabled / unverified thread must NOT claim verified and must NOT expose UIN
    let unverified_thread = DeskThread {
        id: "conv_z2".to_string(),
        channel_short: "Zalo".to_string(),
        account_id: "acc_zalo_10002".to_string(),
        account_name: "Zalo Shop 02".to_string(),
        send_block_reason: "Kết nối đã tắt".to_string(),
        source_refs: DeskSourceRefs {
            provider: "zalo_ctdozlite".to_string(),
            verified_uin: Some("10002".to_string()),
            verified: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let (bad_badge, bad_ok) = format_verified_source_badge(&unverified_thread);
    assert!(!bad_ok);
    assert!(bad_badge.starts_with("Nguồn chưa xác minh:"));
    assert!(!bad_badge.contains("10002"));
}

#[test]
fn p10_filtered_sync_empty_page_drain_sse_next_cursor_and_resync_preserves_uncertain() {
    use zalo_rust::citilap_bridge::{DeskSyncEvent, DeskSyncResponse};

    let mut safety = DeskSafetyState::default();
    safety.set_sync_cursor_monotonic(10);
    let mut threads = vec![DeskThread {
        id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        ..Default::default()
    }];

    // 1. Filtered sync response for account A must NOT advance global sync_cursor past B events
    let filt_resp = DeskSyncResponse {
        ok: true,
        after_cursor: 10,
        next_cursor: 15,
        latest_cursor: 15,
        filtered: true,
        has_more: false,
        resync_required: false,
        events: vec![DeskSyncEvent {
            cursor: 15,
            event_type: "thread.updated".to_string(),
            conversation_id: "conv_a".to_string(),
            account_id: "acc_a".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = safety.apply_sync_response(&filt_resp, &mut threads);
    assert_eq!(safety.sync_cursor(), Some(10));

    // 2. Unfiltered empty permission-filtered page with has_more=true MUST advance next_cursor
    let perm_empty_page = DeskSyncResponse {
        ok: true,
        after_cursor: 10,
        next_cursor: 13,
        latest_cursor: 15,
        filtered: false,
        has_more: true,
        resync_required: false,
        events: vec![],
        ..Default::default()
    };
    let b1 = safety.apply_sync_response(&perm_empty_page, &mut threads);
    assert!(!b1.resync_required);
    assert_eq!(safety.sync_cursor(), Some(13));

    // 3. SSE init frame parses next_cursor and has_more cleanly
    let mut sse_buf = "id: 25\ndata: {\"type\":\"connected\",\"latest_cursor\":25,\"next_cursor\":20,\"replay_count\":3,\"has_more\":true}\n\n".to_string();
    let frames = parse_sse_frames(&mut sse_buf);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].latest_cursor, Some(25));
    assert_eq!(frames[0].next_cursor, Some(20));
    assert!(frames[0].has_more);

    // 4. resync_required + apply_threads_loaded anchors to snapshot sync_cursor without
    // dropping concurrent commits or local uncertain request identity
    safety.on_connected(true);
    safety.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        latest_cursor: 13,
        ..Default::default()
    });
    let sel_seq = safety.select_thread("conv_a".to_string());
    let _ = safety.apply_messages_loaded(
        sel_seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: DeskThread {
                id: "conv_a".to_string(),
                account_id: "acc_a".to_string(),
                capabilities: DeskCapabilities {
                    send_text: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        },
    );
    use zalo_rust::citilap_bridge::{DeskDeliveryOutcome, DeskPostOutcome, OutboundActionKind};

    safety.draft_mut("conv_a").text = "Tin gui truoc resync".to_string();
    let req = safety
        .prepare_send_message("conv_a", "Sale A")
        .expect("prepare send");
    let req_id = req.client_request_id.clone();
    let _ = safety.apply_send_result(
        "conv_a",
        OutboundActionKind::SendMessage,
        &req_id,
        DeskPostOutcome {
            outcome: DeskDeliveryOutcome::Uncertain,
            action: "SEND".to_string(),
            client_request_id: Some(req_id.clone()),
            delivery_status: "uncertain".to_string(),
            detail: "Mat ket noi khi gui".to_string(),
            http_status: 200,
            stop_all_triggered: false,
            version_conflict: false,
            message_id: None,
            created_task_id: None,
        },
    );
    assert!(safety.is_uncertain_blocked("conv_a"));
    assert_eq!(
        safety.pending_uncertain_request_id("conv_a").as_deref(),
        Some(req_id.as_str())
    );

    safety.mark_resync_required(30);
    assert!(safety.is_resync_pending());
    let req_seq = safety.begin_fetch_threads(false);
    let threads_resp = DeskThreadsResponse {
        ok: true,
        sync_cursor: Some(28),
        threads: vec![DeskThread {
            id: "conv_a".to_string(),
            account_id: "acc_a".to_string(),
            has_unresolved_send: true,
            previous_send_uncertain: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(safety.apply_threads_loaded(req_seq, false, &threads_resp));
    assert!(!safety.is_resync_pending());
    assert_eq!(safety.sync_cursor(), Some(28));
    assert!(safety.is_uncertain_blocked("conv_a"));
    assert_eq!(
        safety.pending_uncertain_request_id("conv_a").as_deref(),
        Some(req_id.as_str())
    );
}

#[test]
fn p33_read_ack_does_not_skip_unrelated_events_and_retry_is_bounded() {
    use zalo_rust::citilap_bridge::{sse_retry_delay, DeskEvent, DeskReadOutcome};
    use zalo_rust::gui::DeskNativeZaloTestHarness;
    for (attempt, cap) in [2, 4, 8, 15, 30, 30].into_iter().enumerate() {
        let low = sse_retry_delay(attempt as u32, 0).as_millis();
        let high = sse_retry_delay(attempt as u32, 255).as_millis();
        assert_eq!((low, high), (cap * 750, cap * 1000));
    }
    let mut h = DeskNativeZaloTestHarness::new(vec![], vec![]);
    h.set_sync_cursor_for_test(12);
    let ctx = eframe::egui::Context::default();
    let ack = DeskReadOutcome {
        conv_id: "a".into(), ok: true, conflict: false, is_unread: Some(false),
        unread_count: Some(0), marked_unread_manually: Some(false),
        unread_version: None, sync_cursor: Some(99), provider_read_synced: None,
        detail: String::new(),
    };
    h.apply_event_for_test(&ctx, DeskEvent::ReadFinished(ack.clone()));
    h.apply_event_for_test(&ctx, DeskEvent::UnreadFinished(ack));
    assert_eq!(h.sync_cursor_for_test(), Some(12));
}

#[test]
fn p10_real_gui_event_path_sse_multipage_replay_cut_and_catchup() {
    use zalo_rust::citilap_bridge::{
        DeskCmd, DeskEvent, DeskEventEnvelope, DeskSyncEvent, DeskSyncResponse,
    };
    use zalo_rust::gui::DeskNativeZaloTestHarness;

    let ctx = eframe::egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(
        vec![DeskThread {
            id: "conv_p10".to_string(),
            account_id: "acc_zalo_10001".to_string(),
            customer_name: "Khach P10".to_string(),
            ..Default::default()
        }],
        vec![],
    );
    let (evt_tx, cmd_rx) = harness.attach_mock_channel_pair_for_test();
    let cfg_gen = harness.current_config_gen_for_test();
    let send_ev = |event: DeskEvent| {
        evt_tx
            .send(DeskEventEnvelope {
                config_gen: cfg_gen,
                event,
            })
            .expect("send mock event");
    };
    let drain_cmds = || -> Vec<DeskCmd> {
        let mut out = Vec::new();
        while let Ok(cmd) = cmd_rx.try_recv() {
            out.push(cmd);
        }
        out
    };

    // 1. Multi-page SSE replay (has_more=true, replay_count=3) MUST apply all page-1 events
    //    (11, 12, 13) before starting /sync catch-up at 13, and suppress live events during catchup.
    harness.set_sync_cursor_for_test(10);
    send_ev(DeskEvent::SseSyncConnected {
        latest_cursor: 16,
        next_cursor: Some(13),
        replay_count: 3,
        has_more: true,
        resync_required: false,
        resync_reason: None,
    });
    harness.poll_events_at_for_test(&ctx, 1.0);
    assert!(!harness.sync_catchup_pending_for_test());
    assert_eq!(harness.sse_replay_remaining_for_test(), 3);
    assert!(drain_cmds()
        .iter()
        .all(|c| !matches!(c, DeskCmd::FetchSync { .. })));

    // Deliver page-1 replayed events 11, 12, duplicate 12, then 13
    for (cur, text) in [(11, "msg 11"), (12, "msg 12"), (12, "dup 12"), (13, "msg 13")] {
        send_ev(DeskEvent::SseSyncEvent(DeskSyncEvent {
            cursor: cur,
            event_type: "message.created".to_string(),
            conversation_id: "conv_p10".to_string(),
            account_id: "acc_zalo_10001".to_string(),
            entity_id: format!("m_{cur}"),
            created_at_ms: cur * 1000,
            data: json!({"message_id": format!("m_{cur}"), "content_text": text}),
            ..Default::default()
        }));
    }
    harness.poll_events_at_for_test(&ctx, 2.0);
    assert_eq!(harness.sync_cursor_for_test(), Some(13));
    assert!(harness.sync_catchup_pending_for_test());
    let cmds_after_p1 = drain_cmds();
    let fetch_after: Vec<i64> = cmds_after_p1
        .iter()
        .filter_map(|c| match c {
            DeskCmd::FetchSync { query } => Some(query.after_cursor),
            _ => None,
        })
        .collect();
    assert_eq!(fetch_after, vec![13]);

    // Live SSE event 17 arriving while /sync catch-up is pending MUST be suppressed (no cursor jump)
    send_ev(DeskEvent::SseSyncEvent(DeskSyncEvent {
        cursor: 17,
        event_type: "message.created".to_string(),
        conversation_id: "conv_p10".to_string(),
        account_id: "acc_zalo_10001".to_string(),
        entity_id: "m_17".to_string(),
        created_at_ms: 17000,
        data: json!({"message_id": "m_17", "content_text": "live 17"}),
        ..Default::default()
    }));
    harness.poll_events_at_for_test(&ctx, 3.0);
    assert_eq!(harness.sync_cursor_for_test(), Some(13));

    // Deliver /sync catch-up page 14..16 (has_more=false)
    send_ev(DeskEvent::SyncDeltaLoaded(DeskSyncResponse {
        ok: true,
        after_cursor: 13,
        next_cursor: 16,
        latest_cursor: 16,
        filtered: false,
        has_more: false,
        resync_required: false,
        events: vec![14, 15, 16]
            .into_iter()
            .map(|cur| DeskSyncEvent {
                cursor: cur,
                event_type: "thread.updated".to_string(),
                conversation_id: "conv_p10".to_string(),
                account_id: "acc_zalo_10001".to_string(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }));
    harness.poll_events_at_for_test(&ctx, 4.0);
    assert_eq!(harness.sync_cursor_for_test(), Some(16));
    assert!(harness.sync_catchup_pending_for_test());
    assert!(drain_cmds().iter().any(|c| matches!(
        c, DeskCmd::FetchSync { query } if query.after_cursor == 16
    )));
    send_ev(DeskEvent::SyncDeltaLoaded(DeskSyncResponse {
        ok: true,
        after_cursor: 16,
        next_cursor: 17,
        latest_cursor: 17,
        events: vec![DeskSyncEvent {
            cursor: 17,
            event_type: "message.created".into(),
            conversation_id: "conv_p10".into(),
            account_id: "acc_zalo_10001".into(),
            entity_id: "m_17".into(),
            data: json!({"message_id": "m_17", "content_text": "live 17"}),
            ..Default::default()
        }],
        ..Default::default()
    }));
    harness.poll_events_at_for_test(&ctx, 4.5);
    assert_eq!(harness.sync_cursor_for_test(), Some(17));
    assert!(!harness.sync_catchup_pending_for_test());
    assert!(drain_cmds()
        .iter()
        .any(|c| matches!(c, DeskCmd::SeedSyncCursor { cursor: 17 })));

    // 2. Cut right after init (before any replay frame arrives) -> reconnect cursor stays 17
    send_ev(DeskEvent::SseSyncConnected {
        latest_cursor: 25,
        next_cursor: Some(20),
        replay_count: 4,
        has_more: true,
        resync_required: false,
        resync_reason: None,
    });
    send_ev(DeskEvent::SseDisconnected);
    harness.poll_events_at_for_test(&ctx, 5.0);
    assert_eq!(harness.sync_cursor_for_test(), Some(17));
    assert!(drain_cmds()
        .iter()
        .any(|c| matches!(c, DeskCmd::SeedSyncCursor { cursor: 17 })));

    // 3. Cut mid-replay after applying 17 & 18 -> reconnect cursor advances ONLY to 18
    send_ev(DeskEvent::SseSyncConnected {
        latest_cursor: 25,
        next_cursor: Some(20),
        replay_count: 4,
        has_more: true,
        resync_required: false,
        resync_reason: None,
    });
    for cur in [17, 18] {
        send_ev(DeskEvent::SseSyncEvent(DeskSyncEvent {
            cursor: cur,
            event_type: "thread.updated".to_string(),
            conversation_id: "conv_p10".to_string(),
            account_id: "acc_zalo_10001".to_string(),
            ..Default::default()
        }));
    }
    send_ev(DeskEvent::SseDisconnected);
    harness.poll_events_at_for_test(&ctx, 6.0);
    assert_eq!(harness.sync_cursor_for_test(), Some(18));
    assert!(drain_cmds()
        .iter()
        .any(|c| matches!(c, DeskCmd::SeedSyncCursor { cursor: 18 })));

    // 4. Empty permission-filtered replay page (replay_count=0, has_more=true, next_cursor=21, latest=25)
    //    -> immediately fetches /sync starting at 21 without jumping to 25
    send_ev(DeskEvent::SseSyncConnected {
        latest_cursor: 25,
        next_cursor: Some(21),
        replay_count: 0,
        has_more: true,
        resync_required: false,
        resync_reason: None,
    });
    harness.poll_events_at_for_test(&ctx, 7.0);
    assert!(harness.sync_catchup_pending_for_test());
    let perm_fetch: Vec<i64> = drain_cmds()
        .iter()
        .filter_map(|c| match c {
            DeskCmd::FetchSync { query } => Some(query.after_cursor),
            _ => None,
        })
        .collect();
    assert_eq!(perm_fetch, vec![21]);
}

#[test]
fn desk_p1_cursor_pages_preserve_135_unique_threads_and_replayed_read_state() {
    use zalo_rust::citilap_bridge::DeskSyncEvent;
    let mut state = DeskSafetyState::new();
    let mut rows = Vec::new();
    let mut seq = state.begin_fetch_threads(true);
    for (page, range) in [0..60, 59..119, 118..135].into_iter().enumerate() {
        if page > 0 {
            let (next, cursor) = state.begin_load_more_threads().expect("next page");
            assert_eq!(cursor, format!("page{page}"));
            seq = next;
        }
        let response = DeskThreadsResponse {
            ok: true, total: 135, has_more: page < 2,
            next_cursor: (page < 2).then(|| format!("page{}", page + 1)),
            threads: range.map(|i| DeskThread {
                id: format!("c{i}"), account_id: format!("a{}", i % 2),
                peer_kind: "GROUP".into(), avatar_url: format!("group{i}"),
                last_sender_name: format!("sender{i}"), last_message_text: format!("text{i}"),
                is_unread: true, unread_count: 1, unread_version: Some("v1".into()),
                ..Default::default()
            }).collect(),
            ..Default::default()
        };
        assert!(state.apply_threads_loaded(seq, page > 0, &response));
        merge_desk_threads(&mut rows, response.threads, page > 0);
    }
    assert_eq!(rows.len(), 135);
    assert!(state.begin_load_more_threads().is_none());
    let read = DeskSyncEvent {
        cursor: 1, event_type: "read_watermark.updated".into(),
        account_id: "a0".into(), conversation_id: "c118".into(),
        data: json!({"is_unread":false,"unread_count":0,"unread_version":"v2"}),
        ..Default::default()
    };
    state.apply_sync_event(&read, &mut rows);
    assert!(state.apply_sync_event(&read, &mut rows).duplicate_cursor);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.id, format!("c{i}"));
        assert_eq!(row.account_id, format!("a{}", i % 2));
        assert_eq!(row.avatar_url, format!("group{i}"));
        assert_eq!(row.last_sender_name, format!("sender{i}"));
        assert_eq!(row.last_message_text, format!("text{i}"));
        assert_eq!(row.is_unread, i != 118);
        assert_eq!(row.unread_count, usize::from(i != 118));
    }
}
