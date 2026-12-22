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
