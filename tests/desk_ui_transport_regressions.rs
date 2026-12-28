//! Focused offline regression tests for CitiLap Desk UI usability, safety, and transport fixes.

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::json;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::citilap_bridge::{
    build_bridge_web_root_url, build_resolve_uncertain_body,
    build_unified_threads_with_server_filter, classify_transport_error,
    coalesce_pending_desk_cmds, coalesce_pending_desk_cmds_with_dropped,
    collect_live_zalo_push_messages, is_loopback_http_url, is_zalo_push_retryable_status,
    load_persisted_desk_settings_from_path,
    make_native_zalo_conv_id, next_fallback_poll_secs, next_sse_backoff_secs,
    parse_post_delivery_outcome, parse_read_outcome, parse_sse_frames_bytes,
    resolve_image_fetch_target, sanitize_desk_error_with_token,
    save_persisted_desk_settings_to_path, validate_bridge_base_url, BridgeConfig, DeskAccount,
    DeskBootstrap, DeskBridgeHandle, DeskCapabilities, DeskCatalogItem, DeskCmd,
    DeskConnectionInfo, DeskDeliveryOutcome, DeskDeliveryUpdate, DeskEnsureZaloThreadResponse,
    DeskEvent, DeskHandoffOutcome, DeskHealthResponse, DeskImageFetchTarget, DeskMessage,
    DeskMessagesFetchMode, DeskPostOutcome, DeskReadOutcome, DeskSafetyState, DeskThread,
    DeskThreadDetailResponse, DeskThreadsResponse, DeskUnresolvedSendTask, DeskWhoCounts,
    DeskZaloDedupCache, MessagesLoadedEffect, NativeZaloSnapshot, OutboundActionKind,
    ThreadQuery, MAX_DELTA_CATCHUP_STEPS, MAX_PENDING_DESK_CMDS, NATIVE_ZALO_STOP_ALL_REASON,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;

fn active_fp_thread(id: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: format!("Khách {id}"),
        external_thread_id: format!("meta_msg:page1:{id}"),
        channel_type: "FANPAGE".to_string(),
        channel_short: "Fanpage".to_string(),
        account_id: "acc_fp".to_string(),
        account_name: "CitiLap Page".to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        handoff_version: Some(3),
        context_version: Some(5),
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

fn latest_initial_fetch(rx: &std::sync::mpsc::Receiver<DeskCmd>, expected: &str) -> u64 {
    rx.try_iter().filter_map(|cmd| match cmd {
        DeskCmd::FetchMessages { conv_id, request_seq, mode: DeskMessagesFetchMode::Initial, .. }
            if conv_id == expected => Some(request_seq),
        _ => None,
    }).last().expect("initial fetch for selected conversation")
}

fn collect_text(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

fn make_msg(id: &str, ms: i64, text: &str, status: &str) -> DeskMessage {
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

#[test]
fn sse_resync_same_seq_split_utf8_and_bounded_backoff() {
    let part1 = "id: 12\ndata: {\"type\":\"resync\",\"seq\":12,\"conv_id\":\"c_vi_".as_bytes();
    let full_tail = "việt\"}\n\n".as_bytes();
    let split_idx = 3;
    let mut raw = Vec::new();
    raw.extend_from_slice(part1);
    raw.extend_from_slice(&full_tail[..split_idx]);
    assert!(parse_sse_frames_bytes(&mut raw).is_empty());
    raw.extend_from_slice(&full_tail[split_idx..]);
    let frames = parse_sse_frames_bytes(&mut raw);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].event_type, "resync");
    assert_eq!(frames[0].seq, Some(12));
    assert_eq!(frames[0].conv_id, "c_vi_việt");
    assert!(raw.is_empty());

    assert_eq!(next_sse_backoff_secs(0), 2);
    assert_eq!(next_sse_backoff_secs(1), 4);
    assert_eq!(next_sse_backoff_secs(2), 8);
    assert_eq!(next_sse_backoff_secs(3), 15);
    assert_eq!(next_sse_backoff_secs(4), 30);
    assert_eq!(next_sse_backoff_secs(99), 30);

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c1")], Vec::new());
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            latest_seq: 12,
            ..Default::default()
        }),
    );
    harness.select_thread("c1");
    while cmd_rx.try_recv().is_ok() {}

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseConnected {
            seq: Some(12),
            resync: false,
        },
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "connected frame at identical seq must not trigger resync"
    );

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseConnected {
            seq: Some(12),
            resync: true,
        },
    );
    let mut saw_boot = false;
    let mut saw_health = false;
    let mut saw_threads = false;
    let mut saw_msgs = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::Bootstrap => saw_boot = true,
            DeskCmd::FetchHealth => saw_health = true,
            DeskCmd::FetchThreads { append: false, .. } => saw_threads = true,
            DeskCmd::FetchMessages { conv_id, .. } if conv_id == "c1" => saw_msgs = true,
            _ => {}
        }
    }
    assert!(
        saw_boot && saw_health && saw_threads && saw_msgs,
        "explicit resync at same seq must refresh bootstrap, health, threads, and active messages"
    );
}

#[test]
fn coalesce_pending_desk_cmds_preserves_barriers_mutations_older_append_and_initial() {
    let mut q = VecDeque::from(vec![
        DeskCmd::Bootstrap,
        DeskCmd::FetchHealth,
        DeskCmd::TriggerSyncNow,
        DeskCmd::FetchThreads {
            request_seq: 1,
            query: ThreadQuery::default(),
            append: false,
        },
        DeskCmd::FetchThreads {
            request_seq: 2,
            query: ThreadQuery::default(),
            append: true,
        },
        DeskCmd::FetchThreads {
            request_seq: 3,
            query: ThreadQuery::default(),
            append: false,
        },
        DeskCmd::FetchMessages {
            conv_id: "c1".into(),
            request_seq: 10,
            mode: DeskMessagesFetchMode::Initial,
            client_request_id: Some("req_keep_1".into()),
        },
        DeskCmd::FetchMessages {
            conv_id: "c1".into(),
            request_seq: 11,
            mode: DeskMessagesFetchMode::Older {
                before: "cur_old".into(),
            },
            client_request_id: None,
        },
        DeskCmd::FetchMessages {
            conv_id: "c1".into(),
            request_seq: 12,
            mode: DeskMessagesFetchMode::Delta {
                after: "cur_new".into(),
                overlap: 10,
            },
            client_request_id: None,
        },
        DeskCmd::Bootstrap,
        DeskCmd::FetchHealth,
        DeskCmd::TriggerSyncNow,
        DeskCmd::AddNote {
            conv_id: "c1".into(),
            note_text: "Ghi chú".into(),
            author: "Sale".into(),
        },
        DeskCmd::Configure {
            cfg: BridgeConfig {
                base_url: "http://127.0.0.1:8081".into(),
                api_token: "tok".into(),
            },
            config_gen: 1,
        },
        DeskCmd::Bootstrap,
    ]);
    coalesce_pending_desk_cmds(&mut q);

    assert_eq!(
        q.iter()
            .filter(|c| matches!(c, DeskCmd::Bootstrap))
            .count(),
        2,
        "Configure barrier must keep one Bootstrap before and one after"
    );
    assert_eq!(
        q.iter()
            .filter(|c| matches!(c, DeskCmd::FetchHealth))
            .count(),
        1
    );
    assert_eq!(
        q.iter()
            .filter(|c| matches!(c, DeskCmd::TriggerSyncNow))
            .count(),
        1
    );
    let threads_cmds: Vec<(u64, bool)> = q
        .iter()
        .filter_map(|c| match c {
            DeskCmd::FetchThreads {
                request_seq,
                append,
                ..
            } => Some((*request_seq, *append)),
            _ => None,
        })
        .collect();
    assert_eq!(threads_cmds, vec![(2, true), (3, false)]);

    let mut saw_older = false;
    let mut saw_merged_c1 = false;
    let mut saw_note = false;
    for cmd in &q {
        match cmd {
            DeskCmd::FetchMessages {
                conv_id,
                request_seq,
                mode,
                client_request_id,
            } if conv_id == "c1" => {
                if matches!(mode, DeskMessagesFetchMode::Older { .. }) {
                    saw_older = true;
                    assert_eq!(*request_seq, 11);
                } else {
                    saw_merged_c1 = true;
                    assert_eq!(*request_seq, 12);
                    assert_eq!(*mode, DeskMessagesFetchMode::Initial);
                    assert_eq!(client_request_id.as_deref(), Some("req_keep_1"));
                }
            }
            DeskCmd::AddNote { .. } => saw_note = true,
            _ => {}
        }
    }
    assert!(saw_older && saw_merged_c1 && saw_note);
}

#[test]
fn additive_bridge_dtos_and_threads_never_clear_server_unresolved() {
    let task: DeskUnresolvedSendTask = serde_json::from_value(json!({
        "task_id": "t_gen_1",
        "status": "UNCERTAIN",
        "lease_generation": 4
    }))
    .expect("deserialize task with lease_generation");
    assert_eq!(task.lease_generation, Some(4));

    let body_with_gen = build_resolve_uncertain_body(
        "t_gen_1",
        "UNCERTAIN",
        "CANCELLED_STALE",
        "Sale",
        Some(4),
    );
    assert_eq!(body_with_gen["expected_generation"], 4);
    let body_legacy = build_resolve_uncertain_body(
        "t_gen_1",
        "UNCERTAIN",
        "CANCELLED_STALE",
        "Sale",
        None,
    );
    assert!(body_legacy.get("expected_generation").is_none());

    let read_ok = parse_read_outcome(
        "c1",
        200,
        &json!({
            "ok": true,
            "is_unread": false,
            "unread_count": 0,
            "unread_version": null,
            "provider_read_synced": true
        })
        .to_string(),
    );
    assert!(read_ok.ok);
    assert_eq!(read_ok.unread_version, None);
    assert_eq!(read_ok.provider_read_synced, Some(true));

    let ensure_resp: DeskEnsureZaloThreadResponse = serde_json::from_value(json!({
        "ok": true,
        "thread": { "id": "conv_z_ens", "channel_type": "ZALO" },
        "has_more": true,
        "next_cursor": "old_cur_1",
        "latest_cursor": "new_cur_9",
        "delivery_updates": {
            "m1": { "delivery_status": "sent", "delivery_error": null }
        },
        "messages": [
            { "id": "m1", "content_text": "hello", "delivery_status": "queued" }
        ]
    }))
    .expect("deserialize ensure-thread pagination");
    assert!(ensure_resp.has_more);
    assert_eq!(ensure_resp.next_cursor.as_deref(), Some("old_cur_1"));
    assert_eq!(ensure_resp.latest_cursor.as_deref(), Some("new_cur_9"));
    assert_eq!(
        ensure_resp.delivery_updates["m1"].delivery_status,
        "sent"
    );

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let seq = state.select_thread("c_srv".into());
    let mut conv = active_fp_thread("c_srv");
    conv.has_unresolved_send = true;
    conv.unresolved_send_task = Some(task);
    let _ = state.apply_messages_loaded(
        seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv.clone(),
            ..Default::default()
        },
    );
    assert!(!state.acknowledge_local_uncertain("c_srv"));

    let legacy_threads_seq = state.begin_fetch_threads(false);
    let legacy_thread = DeskThread {
        id: "c_srv".into(),
        has_unresolved_send: false,
        ..Default::default()
    };
    assert!(state.apply_threads_loaded(
        legacy_threads_seq,
        false,
        &DeskThreadsResponse {
            ok: true,
            threads: vec![legacy_thread],
            ..Default::default()
        }
    ));
    let mut clear_active = active_fp_thread("c_srv");
    clear_active.has_unresolved_send = false;
    state.active_conv = Some(clear_active);
    assert!(
        !state.acknowledge_local_uncertain("c_srv"),
        "legacy /threads omitting has_unresolved_send must not clear server_unresolved_convs"
    );
}

#[test]
fn slow_older_page_never_rolls_back_conv_or_fresher_message_and_sets_scroll_anchor() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.select_thread("c_race");
    let init_seq = latest_initial_fetch(&cmd_rx, "c_race");
    let mut init_conv = active_fp_thread("c_race");
    init_conv.handoff_state = "AI_DRAFT".into();
    init_conv.handoff_version = Some(1);
    init_conv.order_code = "CL-001".into();
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: init_seq,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                has_more: true,
                next_cursor: Some("before_m2".into()),
                latest_cursor: Some("after_m3".into()),
                conversation: init_conv,
                messages: vec![
                    make_msg("m2", 2000, "second", "queued"),
                    make_msg("m3", 3000, "third", "sent"),
                ],
                ..Default::default()
            }),
        },
    );
    harness.set_order_code_input("CL-USER-EDIT");

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let s_init = state.select_thread("c_race".into());
    let mut c_v1 = active_fp_thread("c_race");
    c_v1.handoff_state = "AI_DRAFT".into();
    c_v1.handoff_version = Some(1);
    let _ = state.apply_messages_loaded_with_mode(
        s_init,
        &DeskMessagesFetchMode::Initial,
        DeskThreadDetailResponse {
            ok: true,
            has_more: true,
            next_cursor: Some("before_m2".into()),
            latest_cursor: Some("after_m3".into()),
            conversation: c_v1.clone(),
            messages: vec![make_msg("m2", 2000, "second", "queued")],
            ..Default::default()
        },
    );
    let (_, s_old, m_old) = state.begin_load_older_messages().expect("older starts");
    let (_, s_delta, m_delta) = state
        .begin_delta_refresh_messages(10)
        .expect("delta starts");
    let mut c_v2 = c_v1.clone();
    c_v2.handoff_state = "HUMAN_ACTIVE".into();
    c_v2.handoff_version = Some(2);
    let _ = state.apply_messages_loaded_with_mode(
        s_delta,
        &m_delta,
        DeskThreadDetailResponse {
            ok: true,
            delta: true,
            latest_cursor: Some("after_m3".into()),
            conversation: c_v2,
            messages: vec![make_msg("m2", 2000, "second", "sent")],
            ..Default::default()
        },
    );
    let mut older_delivery_updates = std::collections::HashMap::new();
    older_delivery_updates.insert(
        "m1".to_string(),
        DeskDeliveryUpdate {
            delivery_status: "sent".to_string(),
            delivery_error: String::new(),
        },
    );
    older_delivery_updates.insert(
        "m2".to_string(),
        DeskDeliveryUpdate {
            delivery_status: "queued".to_string(),
            delivery_error: "stale queued".to_string(),
        },
    );
    let _ = state.apply_messages_loaded_with_mode(
        s_old,
        &m_old,
        DeskThreadDetailResponse {
            ok: true,
            has_more: false,
            next_cursor: None,
            delivery_updates: older_delivery_updates,
            conversation: c_v1,
            messages: vec![
                make_msg("m1", 1000, "first", "queued"),
                make_msg("m2", 2000, "second", "queued"),
            ],
            ..Default::default()
        },
    );
    assert_eq!(
        state.active_conv.as_ref().map(|c| c.handoff_state.as_str()),
        Some("HUMAN_ACTIVE")
    );
    assert_eq!(
        state.active_conv.as_ref().and_then(|c| c.handoff_version),
        Some(2)
    );
    assert_eq!(state.active_messages[0].id, "m1");
    assert_eq!(state.active_messages[0].delivery_status, "sent");
    assert_eq!(state.active_messages[1].delivery_status, "sent");
    assert_eq!(state.active_messages[1].delivery_error, "");

    assert_eq!(harness.order_code_input(), "CL-USER-EDIT");
    let mut updated_conv = active_fp_thread("c_race");
    updated_conv.order_code = "CL-REMOTE".into();
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: init_seq + 1,
            mode: DeskMessagesFetchMode::Delta {
                after: "after_m3".into(),
                overlap: 10,
            },
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                delta: true,
                latest_cursor: Some("after_m4".into()),
                conversation: updated_conv,
                messages: vec![make_msg("m4", 4000, "fourth", "sent")],
                ..Default::default()
            }),
        },
    );
    assert_eq!(
        harness.order_code_input(),
        "CL-USER-EDIT",
        "delta refresh must not clobber operator order code edit"
    );

    let mut cur_cursor = "after_m4".to_string();
    for step in 0..MAX_DELTA_CATCHUP_STEPS {
        let next_cursor = format!("after_m_{step}");
        harness.apply_event_for_test(
            &ctx,
            DeskEvent::MessagesLoaded {
                request_seq: init_seq + 10 + u64::from(step),
                mode: DeskMessagesFetchMode::Delta {
                    after: cur_cursor.clone(),
                    overlap: 10,
                },
                detail: Box::new(DeskThreadDetailResponse {
                    ok: true,
                    delta: true,
                    has_more: true,
                    latest_cursor: Some(next_cursor.clone()),
                    conversation: active_fp_thread("c_race"),
                    messages: Vec::new(),
                    ..Default::default()
                }),
            },
        );
        cur_cursor = next_cursor;
    }
    assert_eq!(harness.delta_catchup_steps(), MAX_DELTA_CATCHUP_STEPS);
    while cmd_rx.try_recv().is_ok() {}
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: init_seq + 10 + u64::from(MAX_DELTA_CATCHUP_STEPS),
            mode: DeskMessagesFetchMode::Delta {
                after: cur_cursor,
                overlap: 10,
            },
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                delta: true,
                has_more: true,
                latest_cursor: Some("after_m_cap".into()),
                conversation: active_fp_thread("c_race"),
                messages: Vec::new(),
                ..Default::default()
            }),
        },
    );
    assert_eq!(harness.delta_catchup_steps(), 0);
    let mut saw_initial_fallback = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::FetchMessages {
                conv_id,
                mode: DeskMessagesFetchMode::Initial,
                ..
            } if conv_id == "c_race" => {
                saw_initial_fallback = true;
            }
            DeskCmd::MarkRead(_) => {
                panic!("delta catch-up fallback must not emit MarkRead early");
            }
            other => panic!("unexpected command after delta catch-up cap: {other:?}"),
        }
    }
    assert!(
        saw_initial_fallback,
        "hitting MAX_DELTA_CATCHUP_STEPS must fall back to one Initial refresh so remaining deltas are not dropped"
    );
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: init_seq + 20 + u64::from(MAX_DELTA_CATCHUP_STEPS),
            mode: DeskMessagesFetchMode::Delta {
                after: "after_m_cap".into(),
                overlap: 10,
            },
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                delta: true,
                has_more: true,
                latest_cursor: Some("after_m_cap_2".into()),
                conversation: active_fp_thread("c_race"),
                messages: Vec::new(),
                ..Default::default()
            }),
        },
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "fallback must run at most once until a non-delta response resets it"
    );

    let mut mr_state = DeskSafetyState::new();
    mr_state.on_connected(true);
    mr_state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let mr_seq = mr_state.select_thread("c_no_last_id".into());
    let mut mr_conv = active_fp_thread("c_no_last_id");
    mr_conv.is_unread = true;
    mr_conv.unread_count = 2;
    mr_conv.last_message_id = None;
    match mr_state.apply_messages_loaded(
        mr_seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: mr_conv,
            messages: vec![make_msg("m_only", 1000, "unread", "sent")],
            ..Default::default()
        },
    ) {
        MessagesLoadedEffect::Applied { mark_read, .. } => {
            assert!(
                mark_read.is_none(),
                "Initial response omitting last_message_id with non-empty messages must not advance read watermark"
            );
        }
        MessagesLoadedEffect::IgnoredStale => panic!("expected applied"),
    }

    let mut anchor_harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    anchor_harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    let anchor_rx = anchor_harness.attach_mock_cmd_channel();
    anchor_harness.select_thread("c_anchor");
    let a_seq = latest_initial_fetch(&anchor_rx, "c_anchor");
    anchor_harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: a_seq,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                has_more: true,
                next_cursor: Some("before_m2".into()),
                conversation: active_fp_thread("c_anchor"),
                messages: vec![make_msg("m2", 2000, "second", "sent")],
                ..Default::default()
            }),
        },
    );
    anchor_harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: a_seq + 1,
            mode: DeskMessagesFetchMode::Older {
                before: "before_m2".into(),
            },
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                has_more: false,
                conversation: active_fp_thread("c_anchor"),
                messages: vec![
                    make_msg("m1", 1000, "first", "sent"),
                    make_msg("m2", 2000, "second", "sent"),
                ],
                ..Default::default()
            }),
        },
    );
    assert!(anchor_harness.has_older_scroll_anchor("c_anchor", "m2"));
}

#[test]
fn bridge_list_owns_order_and_excludes_local_only_zalo_threads() {
    let native = NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        threads: vec![Thread {
            id: "2001".into(),
            name: "Local only".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let rows = vec![
        DeskThread { id: "first".into(), ..Default::default() },
        DeskThread { id: "pinned".into(), is_pinned: true, ..Default::default() },
    ];
    let render = |page: &[DeskThread]| {
        build_unified_threads_with_server_filter(
            page, &native, &[], &[], false, &ThreadQuery::default(), true,
        )
    };
    assert!(render(&[]).is_empty());
    let result = render(&rows);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].id, "first");
}

#[test]
fn server_search_hits_preserved_and_cache_does_not_resurrect_stale_threads() {
    let server_hit = DeskThread {
        id: "conv_unaccented".into(),
        customer_name: "Nguyễn Văn Đức".into(),
        channel_type: "FANPAGE".into(),
        channel_short: "Fanpage".into(),
        last_message_text: "Ghi chú riêng: cần bảo hành pin".into(),
        ..Default::default()
    };
    let q = ThreadQuery {
        q: "nguyen van duc thinkpad".into(),
        ..Default::default()
    };
    let kept = build_unified_threads_with_server_filter(
        std::slice::from_ref(&server_hit),
        &NativeZaloSnapshot::default(),
        &[],
        &[],
        false,
        &q,
        true,
    );
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id, "conv_unaccented");

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ThreadsLoaded {
            request_seq: 1,
            append: false,
            response: DeskThreadsResponse {
                ok: true,
                threads: vec![active_fp_thread("c_old")],
                ..Default::default()
            },
        },
    );
    assert!(harness.threads().iter().any(|t| t.id == "c_old"));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ThreadsLoaded {
            request_seq: 2,
            append: false,
            response: DeskThreadsResponse {
                ok: true,
                threads: vec![active_fp_thread("c_new")],
                ..Default::default()
            },
        },
    );
    let ids: Vec<&str> = harness.threads().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["c_new"]);
}

#[test]
fn note_drafts_isolated_deselect_rejects_late_response_and_initial_error_renders_retry() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(
        vec![active_fp_thread("c1"), active_fp_thread("c2")],
        Vec::new(),
    );
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.select_thread("c1");
    let seq_1 = latest_initial_fetch(&cmd_rx, "c1");
    harness.set_note_input("Ghi chú riêng C1");
    harness.select_thread("c2");
    assert_eq!(harness.note_input(), "");
    harness.set_note_input("Ghi chú riêng C2");
    harness.select_thread("c1");
    assert_eq!(harness.note_input(), "Ghi chú riêng C1");

    harness.deselect_active_thread();
    assert_eq!(harness.selected_conv_id(), None);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesLoaded {
            request_seq: seq_1,
            mode: DeskMessagesFetchMode::Initial,
            detail: Box::new(DeskThreadDetailResponse {
                ok: true,
                conversation: active_fp_thread("c1"),
                messages: vec![make_msg("m1", 1000, "late", "sent")],
                ..Default::default()
            }),
        },
    );
    assert!(harness.active_conv().is_none());

    harness.select_thread("c1");
    let seq_err = latest_initial_fetch(&cmd_rx, "c1");
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::MessagesFetchFailed {
            conv_id: "c1".into(),
            request_seq: seq_err,
            mode: DeskMessagesFetchMode::Initial,
        },
    );
    assert!(harness.messages_initial_load_failed());

    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 760.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out.textures_delta.clear();
    let labels = collect_text(&out);
    assert!(labels.iter().any(|l| l == "Không tải được nội dung hội thoại."));
    assert!(labels.iter().any(|l| l == "Thử tải lại"));
}

#[test]
fn zalo_autobind_conflict_stops_retry_and_stop_all_updates_open_native_thread() {
    let ctx = egui::Context::default();
    let conn = DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 1".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some("888001".into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    };
    let acc = DeskAccount {
        id: "acc_z1".into(),
        name: "Sale Zalo".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    };
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), vec![conn]);
    harness.set_accounts_and_stop_all(vec![acc], false);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo".into(),
        threads: vec![Thread {
            id: "2001".into(),
            name: "Khách Zalo".into(),
            messages: vec![ChatMessage {
                id: "m1".into(),
                ts: 1_735_689_600_000,
                text: "Chào shop".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    let native_id = make_native_zalo_conv_id("888001", "2001");
    harness.select_thread(&native_id);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloAutoBindFailed {
            uin: "888001".into(),
            conflict: true,
            error: "Tài khoản Zalo đã bị tắt trên Bridge (HTTP 409).".into(),
        },
    );
    assert_eq!(harness.pending_send_after_ensure(), None);
    assert!(harness.status_banner().1);
    assert!(harness.status_banner().0.contains("409"));

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ThreadsLoaded {
            request_seq: 1,
            append: false,
            response: DeskThreadsResponse {
                ok: true,
                stop_all: Some(true),
                threads: Vec::new(),
                ..Default::default()
            },
        },
    );
    assert_eq!(
        harness
            .active_conv()
            .map(|c| c.send_block_reason.as_str()),
        Some(NATIVE_ZALO_STOP_ALL_REASON)
    );
}

#[test]
fn zalo_header_call_buttons_enforce_safety_guards_without_emitting_start_call() {
    let ctx = egui::Context::default();
    let conn = DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 1".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some("888001".into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    };
    let acc = DeskAccount {
        id: "acc_z1".into(),
        name: "Sale Zalo".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    };
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), vec![conn]);
    harness.set_accounts_and_stop_all(vec![acc], true);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo".into(),
        threads: vec![Thread {
            id: "2001".into(),
            name: "Khách Zalo".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let native_id = make_native_zalo_conv_id("888001", "2001");
    harness.select_thread(&native_id);
    harness.set_native_zalo_call_runtime(true, true);

    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 760.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out.textures_delta.clear();

    let call_center = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "Gọi" => {
                Some(egui::Rect::from_min_size(t.pos, t.galley.size()).center())
            }
            _ => None,
        })
        .expect("Gọi button present");
    let mut click_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            events: vec![
                egui::Event::PointerMoved(call_center),
                egui::Event::PointerButton {
                    pos: call_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: call_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    click_out.textures_delta.clear();
    assert_eq!(
        harness.pending_zalo_actions_len(),
        0,
        "disabled Zalo header call button must never emit StartCall"
    );
}

#[test]
fn error_redaction_and_url_hardening_protect_credentials_and_inbound_media() {
    assert!(is_loopback_http_url("http://127.0.0.1:8080"));
    assert!(is_loopback_http_url("http://localhost:8080"));
    assert!(is_loopback_http_url("http://[::1]:8080"));
    assert!(!is_loopback_http_url("http://localhost.evil.com:8080"));
    assert!(!is_loopback_http_url("http://127.0.0.1.nip.io:8080"));
    assert!(!is_loopback_http_url("http://admin:pw@127.0.0.1:8080"));

    assert_eq!(
        build_bridge_web_root_url("https://bridge.citilap.vn/"),
        Ok("https://bridge.citilap.vn".to_string())
    );
    assert!(build_bridge_web_root_url("http://evil.example.com").is_err());
    assert!(build_bridge_web_root_url("http://user:pw@127.0.0.1:8080").is_err());
    assert!(build_bridge_web_root_url("http://127.0.0.1:8080?tok=x").is_err());

    assert_eq!(
        resolve_image_fetch_target("http://127.0.0.1:8080", "/api/media/inbound/img_1.png"),
        Ok(DeskImageFetchTarget::BridgeRelative {
            full_url: "http://127.0.0.1:8080/api/media/inbound/img_1.png".to_string()
        })
    );
    for ext in ["jpg", "png", "gif", "webp"] {
        let path = format!("/api/media/inbound/inb_0123456789abcdef.{ext}");
        assert_eq!(
            resolve_image_fetch_target("http://127.0.0.1:8080", &path),
            Ok(DeskImageFetchTarget::BridgeRelative {
                full_url: format!("http://127.0.0.1:8080{path}")
            })
        );
        assert_eq!(
            resolve_image_fetch_target("https://bridge.citilap.vn/", &path),
            Ok(DeskImageFetchTarget::BridgeRelative {
                full_url: format!("https://bridge.citilap.vn{path}")
            })
        );
        assert!(resolve_image_fetch_target("http://evil.example.com", &path).is_err());
    }
    for bad_path in [
        "/api/media/inbound/.",
        "/api/media/inbound/.hidden",
        "/api/media/inbound/inb_0123456789abcdef.",
        "/api/media/inbound/../secret.png",
        "/api/media/inbound/inb_0123456789abcdef.png?token=leak",
        "/api/media/inbound/inb_0123456789abcdef.png#frag",
        "/api/media/inbound/sub/inb_0123456789abcdef.png",
        "/api/media/inbound/%2e%2e/secret.png",
    ] {
        assert!(
            resolve_image_fetch_target("http://127.0.0.1:8080", bad_path).is_err(),
            "unsafe inbound path must be rejected: {bad_path}"
        );
    }
    assert!(resolve_image_fetch_target("http://evil.example.com", "/api/media/inbound/img_1.png").is_err());

    let post_leak = parse_post_delivery_outcome(
        500,
        r#"{"detail":"upstream failed Bearer sk-secret-123456"}"#,
    );
    assert!(!post_leak.detail.contains("sk-secret-123456"));
    let transport_leak = classify_transport_error(true, false, "access_token=EAAB99999");
    assert!(!transport_leak.detail.contains("EAAB99999"));
    let tok_leak = sanitize_desk_error_with_token(
        "failed with my-super-secret-admin-tok",
        "my-super-secret-admin-tok",
        200,
    );
    assert!(!tok_leak.contains("my-super-secret-admin-tok"));
}

#[test]
fn uncertain_banner_renders_redacted_summary_cancel_action_and_safe_link_across_widths() {
    for width in [480.0_f32, 880.0_f32, 1280.0_f32, 1600.0_f32] {
        for (status, expect_cancel, base_url, expect_link) in [
            ("UNCERTAIN", true, "http://127.0.0.1:8080", true),
            ("SENDING", false, "http://evil.example.com", false),
        ] {
            let ctx = egui::Context::default();
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 820.0));
            let mut conv = active_fp_thread("c_unc");
            conv.has_unresolved_send = true;
            conv.previous_send_uncertain = status == "UNCERTAIN";
            conv.unresolved_send_task = Some(DeskUnresolvedSendTask {
                task_id: "tsk_unc_42".into(),
                status: status.into(),
                origin: "HUMAN".into(),
                created_at_vn: "10:12 22/12".into(),
                error_message: "failed with access_token=EAAB_SECRET_XYZ".into(),
                lease_generation: Some(2),
                ..Default::default()
            });
            let mut harness = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
            harness.set_base_url(base_url);
            harness.set_active_conv_and_messages(
                conv,
                vec![DeskMessage {
                    id: "m_err".into(),
                    sender_origin: "HUMAN_CHATWOOT".into(),
                    content_text: "Tin lỗi".into(),
                    delivery_status: "uncertain".into(),
                    delivery_error: "Bearer EAAB_SECRET_XYZ".into(),
                    ..Default::default()
                }],
            );
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| harness.render_full_desk(ui),
            );
            out.textures_delta.clear();
            let labels = collect_text(&out);
            let joined = labels.join("\n");
            assert!(
                !joined.contains("EAAB_SECRET_XYZ"),
                "secret leaked at width {width}: {joined}"
            );
            assert!(
                labels.iter().any(|l| l == "Chưa xác nhận · cần đối soát"),
                "missing uncertain status at width {width}"
            );
            assert!(
                labels.iter().any(|l| l == "Làm mới kiểm tra"),
                "missing refresh button at width {width}"
            );
            assert_eq!(
                labels.iter().any(|l| l == "Bỏ lệnh kẹt"),
                expect_cancel,
                "status={status} width={width}"
            );
            assert_eq!(
                labels
                    .iter()
                    .any(|l| l == "Mở đối soát trên Bridge" || l == "Mở Hệ thống Bridge"),
                expect_link,
                "base_url={base_url} width={width}"
            );
        }
    }
}

fn find_text_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(egui::Rect::from_min_size(t.pos, t.galley.size()).center())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("button/label not found: {label}"))
}

fn render_and_click(
    ctx: &egui::Context,
    harness: &mut DeskNativeZaloTestHarness,
    bounds: egui::Rect,
    label: &str,
) -> Vec<String> {
    let mut first = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    first.textures_delta.clear();
    let pos = find_text_center(&first, label);
    let mut clicked = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            events: vec![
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
            ],
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    clicked.textures_delta.clear();
    let mut settled = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    settled.textures_delta.clear();
    collect_text(&settled)
}

#[test]
fn resolve_cancel_requires_explicit_duplicate_warning_even_when_send_text_disabled() {
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    for (status, btn_label) in [("UNCERTAIN", "Bỏ lệnh kẹt"), ("PENDING", "Bỏ lệnh chờ")] {
        let ctx = egui::Context::default();
        let mut conv = active_fp_thread("c_confirm");
        conv.capabilities.send_text = false;
        conv.has_unresolved_send = true;
        conv.previous_send_uncertain = status == "UNCERTAIN";
        conv.send_block_reason = if status == "PENDING" {
            "Có lệnh gửi đang chờ xử lý trên Bridge.".into()
        } else {
            String::new()
        };
        conv.unresolved_send_task = Some(DeskUnresolvedSendTask {
            task_id: format!("tsk_{status}"),
            status: status.into(),
            origin: "HUMAN".into(),
            lease_generation: Some(7),
            ..Default::default()
        });
        let mut harness = DeskNativeZaloTestHarness::new(vec![conv.clone()], Vec::new());
        harness.apply_event_for_test(
            &ctx,
            DeskEvent::BootstrapLoaded(DeskBootstrap {
                ok: true,
                ..Default::default()
            }),
        );
        let cmd_rx = harness.attach_mock_cmd_channel();
        harness.set_active_conv_and_messages(conv, Vec::new());
        while cmd_rx.try_recv().is_ok() {}

        let labels_after_first = render_and_click(&ctx, &mut harness, bounds, btn_label);
        assert!(
            labels_after_first
                .iter()
                .any(|l| l.contains("Cảnh báo nguy cơ gửi trùng tin nhắn")),
            "must show duplicate-send warning for {status}: {labels_after_first:?}"
        );
        assert_eq!(
            harness.pending_cancel_confirm(),
            Some(("c_confirm", format!("tsk_{status}").as_str()))
        );
        assert!(
            cmd_rx.try_recv().is_err(),
            "first click on {btn_label} must not emit ResolveUncertainTask"
        );

        let labels_after_keep = render_and_click(&ctx, &mut harness, bounds, "Giữ nguyên");
        assert!(harness.pending_cancel_confirm().is_none());
        assert!(
            !labels_after_keep
                .iter()
                .any(|l| l.contains("Cảnh báo nguy cơ gửi trùng tin nhắn"))
        );
        assert!(cmd_rx.try_recv().is_err());

        let _ = render_and_click(&ctx, &mut harness, bounds, btn_label);
        let _ = render_and_click(
            &ctx,
            &mut harness,
            bounds,
            "Xác nhận hủy lệnh (đã kiểm tra)",
        );
        assert!(harness.pending_cancel_confirm().is_none());
        match cmd_rx.try_recv().expect("confirm emits ResolveUncertainTask") {
            DeskCmd::ResolveUncertainTask {
                conv_id,
                task_id,
                expected_status,
                expected_generation,
                resolution,
                ..
            } => {
                assert_eq!(conv_id, "c_confirm");
                assert_eq!(task_id, format!("tsk_{status}"));
                assert_eq!(expected_status, status);
                assert_eq!(expected_generation, Some(7));
                assert_eq!(resolution, "CANCELLED_STALE");
            }
            other => panic!("expected ResolveUncertainTask, got {other:?}"),
        }

        harness.apply_event_for_test(
            &ctx,
            DeskEvent::UncertainTaskResolved {
                conv_id: "c_confirm".into(),
                task_id: format!("tsk_{status}"),
            },
        );
        let _ = cmd_rx.try_recv();
    }

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let seq = state.select_thread("c_keep_id".into());
    let _ = state.apply_messages_loaded(
        seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: active_fp_thread("c_keep_id"),
            ..Default::default()
        },
    );
    state.draft_mut("c_keep_id").text = "Báo giá máy".into();
    let req = state
        .prepare_send_message("c_keep_id", "Sale")
        .expect("prepare send");
    let _ = state.apply_send_result(
        "c_keep_id",
        OutboundActionKind::SendMessage,
        &req.client_request_id,
        DeskPostOutcome {
            action: "send".into(),
            client_request_id: Some(req.client_request_id.clone()),
            outcome: DeskDeliveryOutcome::Uncertain,
            delivery_status: "uncertain".into(),
            detail: "timeout".into(),
            http_status: 0,
            stop_all_triggered: false,
            version_conflict: false,
            message_id: None,
            created_task_id: None,
        },
    );
    assert_eq!(
        state.pending_uncertain_request_id("c_keep_id").as_deref(),
        Some(req.client_request_id.as_str())
    );
    assert!(state.acknowledge_local_uncertain("c_keep_id"));
    let req_after = state
        .prepare_send_message("c_keep_id", "Sale")
        .expect("prepare after manual unlock");
    assert_eq!(
        req_after.client_request_id, req.client_request_id,
        "client_request_id must remain preserved until proven terminal receipt"
    );
}

#[test]
fn sse_event_header_resync_and_bounded_offline_fallback_polling() {
    let mut raw = b"id: 9\nevent: resync\ndata: {\"seq\":9,\"conv_id\":\"\"}\n\n".to_vec();
    let frames = parse_sse_frames_bytes(&mut raw);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].event_type, "resync");
    assert_eq!(frames[0].seq, Some(9));

    assert_eq!(next_fallback_poll_secs(true, 0), 6.0);
    assert_eq!(next_fallback_poll_secs(false, 0), 5.0);
    assert_eq!(next_fallback_poll_secs(false, 1), 10.0);
    assert_eq!(next_fallback_poll_secs(false, 2), 20.0);
    assert_eq!(next_fallback_poll_secs(false, 5), 30.0);

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_fb")], Vec::new());
    harness.set_api_token("tok_offline");
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.select_thread("c_fb");
    while cmd_rx.try_recv().is_ok() {}

    harness.apply_event_for_test(&ctx, DeskEvent::SseDisconnected);
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    assert!(!harness.sse_connected());

    harness.poll_events_at_for_test(&ctx, 1.0);
    assert!(cmd_rx.try_recv().is_err(), "fallback must schedule first, not spam immediately");
    harness.poll_events_at_for_test(&ctx, 12.0);
    let mut boot_count = 0usize;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::Bootstrap => boot_count += 1,
            other => panic!("offline fallback must only probe Bootstrap, got {other:?}"),
        }
    }
    assert_eq!(boot_count, 1);

    harness.poll_events_at_for_test(&ctx, 60.0);
    assert!(
        cmd_rx.try_recv().is_err(),
        "must not queue another Bootstrap while one fallback probe is still in flight"
    );

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            latest_seq: 9,
            ..Default::default()
        }),
    );
    let mut saw_threads = false;
    let mut saw_msgs = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::FetchThreads { append: false, .. } => saw_threads = true,
            DeskCmd::FetchMessages { conv_id, .. } if conv_id == "c_fb" => saw_msgs = true,
            _ => {}
        }
    }
    assert!(
        saw_threads && saw_msgs,
        "recovering from offline fallback must refresh threads and active messages"
    );
}

#[test]
fn bridge_worker_thread_exits_cleanly_on_handle_drop() {
    for token in ["", "test_token_shutdown"] {
        let ctx = egui::Context::default();
        let cfg = BridgeConfig {
            base_url: "http://127.0.0.1:1".into(),
            api_token: token.into(),
        };
        let (handle, join) = DeskBridgeHandle::spawn_with_join_handle(cfg, ctx);
        let join = join.expect("worker thread spawned");
        let start = Instant::now();
        drop(handle);
        while !join.is_finished() {
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "bridge worker hung on drop for token_empty={}",
                token.is_empty()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        join.join().expect("worker joined cleanly");
    }
}

#[test]
fn transient_zalo_live_push_failure_preserves_identity_and_never_replays_sends() {
    assert!(is_zalo_push_retryable_status(404));
    assert!(is_zalo_push_retryable_status(408));
    assert!(is_zalo_push_retryable_status(429));
    assert!(is_zalo_push_retryable_status(503));
    assert!(!is_zalo_push_retryable_status(422));
    assert!(!is_zalo_push_retryable_status(400));

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_zalo");
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo".into(),
        ..Default::default()
    });
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();
    let thread = Thread {
        id: "777001".into(),
        name: "Khách Zalo A".into(),
        messages: vec![ChatMessage {
            id: "zm_live_1".into(),
            ts: 1_735_689_600_000,
            text: "Shop còn ThinkPad không?".into(),
            ..Default::default()
        }],
        ..Default::default()
    };

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    harness.push_live_zalo_for_test(&ctx, "888001", std::slice::from_ref(&thread), &[], &hidden);
    assert_eq!(harness.pending_zalo_push_count(), 1);
    assert!(cmd_rx.try_recv().is_err(), "offline push must queue instead of dropping or spamming");

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    assert_eq!(harness.pending_zalo_push_count(), 0);
    let mut pushed_msgs = None;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            DeskCmd::PushZaloEvents { uin, messages } => {
                assert_eq!(uin, "888001");
                assert_eq!(messages.len(), 1);
                assert_eq!(messages[0].thread_id, "777001");
                assert_eq!(messages[0].msg_id, "zm_live_1");
                assert!(pushed_msgs.is_none(), "expected single PushZaloEvents flush");
                pushed_msgs = Some(messages);
            }
            DeskCmd::AutoBindZalo { uin, .. } => {
                assert_eq!(uin, "888001");
            }
            other => panic!("unexpected command during Zalo live push flush: {other:?}"),
        }
    }
    let pushed_msgs = pushed_msgs.expect("flushed PushZaloEvents");

    let mut dedup = DeskZaloDedupCache::new();
    let sample_msgs = collect_live_zalo_push_messages(&mut dedup, "888001", &[thread], &[]);
    assert_eq!(sample_msgs.len(), 1);

    for _ in 0..5 {
        harness.apply_event_for_test(
            &ctx,
            DeskEvent::ZaloEventsPushFailed {
                uin: "888001".into(),
                messages: pushed_msgs.clone(),
                retryable: true,
                status_code: Some(503),
                error_code: Some("HTTP_5XX".into()),
            },
        );
    }
    assert_eq!(harness.pending_zalo_push_count(), 1);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888001".into(),
            messages: sample_msgs.clone(),
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    );
    assert!(harness.status_banner().1);
    assert!(harness
        .status_banner()
        .0
        .contains("Chưa đẩy được tin nhắn Zalo trực tiếp"));

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888001".into(),
            messages: sample_msgs,
            retryable: false,
            status_code: Some(422),
            error_code: Some("HTTP_422".into()),
        },
    );
    assert!(harness.status_banner().1);
    assert!(harness.status_banner().0.contains("không hợp lệ"));

    harness.apply_event_for_test(&ctx, DeskEvent::ZaloAutoBound { uin: "888001".into() });
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(
                cmd,
                DeskCmd::SendMessage(_) | DeskCmd::SendPrivateReply(_) | DeskCmd::SendSpecCard(_)
            ),
            "Zalo live push retry must never replay outbound sends: {cmd:?}"
        );
    }
}

#[test]
fn high1_sse_connect_before_bootstrap_forces_resync_and_retries_bootstrap() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_h1")], Vec::new());
    harness.set_api_token("tok_h1");
    let cmd_rx = harness.attach_mock_cmd_channel();

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: false,
            ..Default::default()
        }),
    );
    assert!(!harness.bootstrap_loaded());
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    while cmd_rx.try_recv().is_ok() {}

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseConnected {
            seq: Some(5),
            resync: false,
        },
    );
    assert!(harness.sse_connected());
    let mut saw_boot = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if matches!(cmd, DeskCmd::Bootstrap) {
            saw_boot = true;
        }
    }
    assert!(
        saw_boot,
        "SseConnected while bootstrap_loaded=false must force full resync including Bootstrap"
    );

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: false,
            ..Default::default()
        }),
    );
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::SseConnected {
            seq: Some(5),
            resync: false,
        },
    );
    while cmd_rx.try_recv().is_ok() {}

    harness.poll_events_at_for_test(&ctx, 1.0);
    harness.poll_events_at_for_test(&ctx, 20.0);
    let mut retried_boot = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if matches!(cmd, DeskCmd::Bootstrap) {
            retried_boot = true;
        }
    }
    assert!(
        retried_boot,
        "fallback poll must retry Bootstrap when SSE is up but bootstrap_loaded is still false"
    );
}

#[test]
fn high2_config_gen_rejects_stale_bridge_events_and_same_origin_preserves_uncertainty() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_h2")], Vec::new());
    harness.set_base_url("http://127.0.0.1:8080");
    let cmd_rx = harness.attach_mock_cmd_channel();
    let mut unc = active_fp_thread("c_h2");
    unc.has_unresolved_send = true;
    harness.set_active_conv_and_messages(unc, Vec::new());
    assert!(harness.is_uncertain_blocked("c_h2"));

    let gen_a = harness.current_config_generation();
    harness
        .reconfigure_for_test("http://127.0.0.1:8080/", "tok_a2", "Sale", false)
        .expect("same origin reconfigure succeeds");
    assert!(
        !harness.is_uncertain_blocked("c_h2"),
        "active_conv is cleared during reload"
    );
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let s = state.select_thread("c_same".into());
    let mut srv_unc = active_fp_thread("c_same");
    srv_unc.has_unresolved_send = true;
    let _ = state.apply_messages_loaded(
        s,
        DeskThreadDetailResponse {
            ok: true,
            conversation: srv_unc,
            ..Default::default()
        },
    );
    state.draft_mut("c_same").text = "Tin đang gửi".into();
    let mut st2 = DeskSafetyState::new();
    st2.on_connected(true);
    st2.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        ..Default::default()
    });
    let s2 = st2.select_thread("c_same".into());
    let _ = st2.apply_messages_loaded(
        s2,
        DeskThreadDetailResponse {
            ok: true,
            conversation: active_fp_thread("c_same"),
            ..Default::default()
        },
    );
    st2.draft_mut("c_same").text = "Tin cục bộ".into();
    let req = st2.prepare_send_message("c_same", "Sale").expect("req");
    let _ = st2.apply_send_result(
        "c_same",
        OutboundActionKind::SendMessage,
        &req.client_request_id,
        DeskPostOutcome {
            action: "send".into(),
            client_request_id: Some(req.client_request_id.clone()),
            outcome: DeskDeliveryOutcome::Uncertain,
            delivery_status: "uncertain".into(),
            detail: "timeout".into(),
            http_status: 0,
            stop_all_triggered: false,
            version_conflict: false,
            message_id: None,
            created_task_id: None,
        },
    );
    st2.on_reconfigure_for_origin("http://127.0.0.1:8080", "http://127.0.0.1:8080/");
    assert!(
        st2.is_uncertain_blocked("c_same"),
        "same-origin reconfigure must preserve local uncertainty"
    );
    assert_eq!(
        st2.pending_uncertain_request_id("c_same").as_deref(),
        Some(req.client_request_id.as_str())
    );
    st2.on_reconfigure_for_origin("http://127.0.0.1:8080", "https://bridge-b.citilap.vn");
    assert!(!st2.is_uncertain_blocked("c_same"));
    assert_eq!(st2.pending_uncertain_request_id("c_same"), None);
    state.on_reconfigure_for_origin("http://127.0.0.1:8080", "http://127.0.0.1:8080/");
    assert!(!state.acknowledge_local_uncertain("c_same"));
    state.on_reconfigure_for_origin("http://127.0.0.1:8080", "https://bridge-b.citilap.vn");
    let mut cleared = active_fp_thread("c_same");
    cleared.has_unresolved_send = false;
    state.active_conv = Some(cleared);
    assert!(!state.is_uncertain_blocked("c_same"));

    let gen_b = harness.current_config_generation();
    assert_ne!(gen_a, gen_b);
    harness
        .reconfigure_for_test("https://bridge-b.citilap.vn", "tok_b", "Sale", false)
        .expect("cross origin reconfigure succeeds");
    let gen_b2 = harness.current_config_generation();
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_b2,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            stop_all: true,
            latest_seq: 99,
            ..Default::default()
        }),
    );
    assert!(harness.stop_all());
    while cmd_rx.try_recv().is_ok() {}

    for stale_ev in [
        DeskEvent::Connected(false),
        DeskEvent::SseConnected {
            seq: Some(1),
            resync: true,
        },
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            stop_all: false,
            latest_seq: 1,
            ..Default::default()
        }),
        DeskEvent::HealthLoaded(Box::new(DeskHealthResponse {
            ok: true,
            stop_all: false,
            ..Default::default()
        })),
        DeskEvent::RealtimeBump {
            conv_id: "c_old".into(),
            seq: Some(2),
            from_sse: true,
        },
        DeskEvent::SendFinished {
            conv_id: "c_old".into(),
            action_kind: OutboundActionKind::SendMessage,
            client_request_id: "req_old".into(),
            outcome: DeskPostOutcome {
                action: "send".into(),
                client_request_id: Some("req_old".into()),
                outcome: DeskDeliveryOutcome::Failed,
                delivery_status: "failed".into(),
                detail: "stale".into(),
                http_status: 500,
                stop_all_triggered: false,
                version_conflict: false,
                message_id: None,
                created_task_id: None,
            },
        },
        DeskEvent::HandoffFinished(DeskHandoffOutcome {
            conv_id: "c_old".into(),
            ok: false,
            conflict: true,
            handoff_state: None,
            handoff_version: None,
            detail: "stale".into(),
        }),
        DeskEvent::ReadFinished(DeskReadOutcome {
            conv_id: "c_old".into(),
            ok: false,
            conflict: true,
            is_unread: None,
            unread_count: None,
            unread_version: None,
            marked_unread_manually: None,
            sync_cursor: None,
            provider_read_synced: None,
            detail: "stale".into(),
        }),
        DeskEvent::ZaloAutoBound {
            uin: "888001".into(),
        },
        DeskEvent::ZaloAutoBindFailed {
            uin: "888001".into(),
            conflict: true,
            error: "stale".into(),
        },
        DeskEvent::UncertainTaskResolved {
            conv_id: "c_old".into(),
            task_id: "tsk_old".into(),
        },
        DeskEvent::ZaloEventsPushFailed {
            uin: "888001".into(),
            messages: Vec::new(),
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    ] {
        harness.apply_event_with_config_gen_for_test(&ctx, gen_a, stale_ev);
    }
    assert!(
        harness.stop_all(),
        "stale Bridge A events must never overwrite Bridge B stop_all"
    );
    assert!(harness.bootstrap_loaded());
    assert!(cmd_rx.try_recv().is_err());
}

#[test]
fn high3_rejects_non_loopback_http_at_configure_and_worker_without_leaking_token() {
    assert!(validate_bridge_base_url("http://127.0.0.1:8080").is_ok());
    assert!(validate_bridge_base_url("http://localhost:8080").is_ok());
    assert!(validate_bridge_base_url("http://[::1]:8080").is_ok());
    assert!(validate_bridge_base_url("https://bridge.citilap.vn").is_ok());
    for bad in [
        "http://remote.example.com:8080",
        "http://10.0.0.5:8080",
        "http://user:pw@127.0.0.1:8080",
        "https://bridge.citilap.vn?token=x",
        "https://bridge.citilap.vn#frag",
    ] {
        assert!(
            validate_bridge_base_url(bad).is_err(),
            "unsafe base URL must be rejected: {bad}"
        );
    }

    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let cmd_rx = harness.attach_mock_cmd_channel();
    let err = harness
        .reconfigure_for_test("http://remote.example.com:8080", "SECRET_TOK_H3", "Sale", false)
        .expect_err("non-loopback HTTP must be rejected");
    assert!(!err.contains("SECRET_TOK_H3"));
    assert!(err.contains("HTTPS"));
    assert!(cmd_rx.try_recv().is_err());

    let ctx = egui::Context::default();
    let cfg = BridgeConfig {
        base_url: "http://remote.invalid:8080".into(),
        api_token: "SECRET_TOK_H3_WORKER".into(),
    };
    let (handle, join) = DeskBridgeHandle::spawn_with_join_handle(cfg, ctx);
    let _ = handle.cmd_tx.send(DeskCmd::Bootstrap);
    let mut saw_conn_false = false;
    let mut saw_sse_disc = false;
    let mut saw_url_err = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && !(saw_conn_false && saw_sse_disc && saw_url_err) {
        if let Ok(env) = handle.evt_rx.recv_timeout(Duration::from_millis(50)) {
            match env.event {
                DeskEvent::Connected(false) => saw_conn_false = true,
                DeskEvent::SseDisconnected => saw_sse_disc = true,
                DeskEvent::Error(msg) => {
                    assert!(!msg.contains("SECRET_TOK_H3_WORKER"));
                    if msg.contains("HTTPS") {
                        saw_url_err = true;
                    }
                }
                _ => {}
            }
        }
    }
    drop(handle);
    if let Some(j) = join {
        let _ = j.join();
    }
    assert!(saw_conn_false && saw_sse_disc && saw_url_err);
}

#[test]
fn medium1_pending_banner_nonblocking_and_provider_receipt_hides_cancel() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));

    let mut pending_conv = active_fp_thread("c_pend_real");
    pending_conv.has_unresolved_send = false;
    pending_conv.previous_send_uncertain = false;
    pending_conv.send_block_reason.clear();
    pending_conv.capabilities.send_text = true;
    pending_conv.unresolved_send_task = Some(DeskUnresolvedSendTask {
        task_id: "tsk_pend_real".into(),
        status: "PENDING".into(),
        has_provider_receipt: false,
        ..Default::default()
    });
    let mut harness = DeskNativeZaloTestHarness::new(vec![pending_conv.clone()], Vec::new());
    harness.set_draft_text("c_pend_real", "Tin tiếp theo");
    harness.set_active_conv_and_messages(pending_conv, Vec::new());
    assert!(
        harness.check_send_message("c_pend_real").is_ok(),
        "real Bridge PENDING task must stay nonblocking for sends"
    );
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out.textures_delta.clear();
    let labels = collect_text(&out);
    assert!(
        labels.iter().any(|l| l == "Bỏ lệnh chờ"),
        "PENDING task must render Bỏ lệnh chờ even when send_block_reason is empty: {labels:?}"
    );

    for status in ["UNCERTAIN", "PENDING"] {
        let mut rcpt_conv = active_fp_thread("c_rcpt");
        rcpt_conv.has_unresolved_send = status == "UNCERTAIN";
        rcpt_conv.previous_send_uncertain = status == "UNCERTAIN";
        rcpt_conv.unresolved_send_task = Some(DeskUnresolvedSendTask {
            task_id: format!("tsk_rcpt_{status}"),
            status: status.into(),
            has_provider_receipt: true,
            ..Default::default()
        });
        let mut r_harness = DeskNativeZaloTestHarness::new(vec![rcpt_conv.clone()], Vec::new());
        r_harness.set_active_conv_and_messages(rcpt_conv, Vec::new());
        let mut rout = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| r_harness.render_full_desk(ui),
        );
        rout.textures_delta.clear();
        let rlabels = collect_text(&rout);
        assert!(
            !rlabels.iter().any(|l| l == "Bỏ lệnh kẹt" || l == "Bỏ lệnh chờ"),
            "task with provider receipt must never offer cancel for {status}"
        );
        assert!(
            rlabels.iter().any(|l| l.contains("đã có biên nhận")),
            "must explain receipt guidance for {status}"
        );
    }
}

#[test]
fn medium2_autobind_conflict_recovers_send_button_and_clears_on_enabled_connection() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_accounts_and_stop_all(Vec::new(), false);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo".into(),
        threads: vec![Thread {
            id: "2001".into(),
            name: "Khách Zalo".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let native_id = make_native_zalo_conv_id("888001", "2001");
    harness.select_thread(&native_id);
    harness.set_draft_text(&native_id, "Xin chào");
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloAutoBindFailed {
            uin: "888001".into(),
            conflict: true,
            error: "Kết nối Zalo bị tắt trên Bridge (HTTP 409).".into(),
        },
    );
    assert_eq!(harness.pending_send_after_ensure(), None);
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out.textures_delta.clear();
    let labels = collect_text(&out);
    assert!(!labels.iter().any(|l| l == "Đang gửi"));
    assert!(labels
        .iter()
        .any(|l| l.contains("Kết nối Zalo bị tắt trên Bridge")));

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            connections: vec![DeskConnectionInfo {
                id: "conn_z1".into(),
                connector_type: "zalo_ctdozlite".into(),
                label: "Zalo 1".into(),
                account_id: Some("acc_z1".into()),
                external_id: Some("888001".into()),
                perm_level: "full".into(),
                enabled: true,
                status: "CONNECTED".into(),
            }],
            accounts: vec![DeskAccount {
                id: "acc_z1".into(),
                name: "Sale".into(),
                status: "ACTIVE".into(),
                stop_flag: false,
            }],
            ..Default::default()
        }),
    );
    let mut out2 = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out2.textures_delta.clear();
    let labels2 = collect_text(&out2);
    assert!(labels2.iter().any(|l| l == "Gửi"));
}

#[test]
fn medium3_rest_realtime_bump_does_not_mark_sse_connected() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_m3")], Vec::new());
    harness.set_api_token("tok_m3");
    let _cmd_rx = harness.attach_mock_cmd_channel();
    harness.apply_event_for_test(&ctx, DeskEvent::SseDisconnected);
    assert!(!harness.sse_connected());
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::RealtimeBump {
            conv_id: "c_m3".into(),
            seq: None,
            from_sse: false,
        },
    );
    assert!(
        !harness.sse_connected(),
        "REST CRM RealtimeBump must not mark SSE connected or disable fallback polling"
    );
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::RealtimeBump {
            conv_id: "c_m3".into(),
            seq: Some(3),
            from_sse: true,
        },
    );
    assert!(harness.sse_connected());
}

#[test]
fn medium5_queue_overflow_returns_dropped_and_avatar_cancel_clears_loading() {
    let mut q = VecDeque::new();
    q.push_back(DeskCmd::Configure {
        cfg: BridgeConfig {
            base_url: "http://127.0.0.1:8080".into(),
            api_token: "tok".into(),
        },
        config_gen: 1,
    });
    for i in 0..(MAX_PENDING_DESK_CMDS + 10) {
        q.push_back(DeskCmd::FetchAvatar {
            url: format!("https://s120-ava-talk.zadn.vn/{i}.jpg"),
            generation: i as u64,
        });
    }
    let dropped = coalesce_pending_desk_cmds_with_dropped(&mut q);
    assert_eq!(q.len(), MAX_PENDING_DESK_CMDS);
    assert_eq!(dropped.len(), 11);
    assert!(q.iter().any(|c| matches!(c, DeskCmd::Configure { .. })));

    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let av_gen = harness.insert_loading_avatar_for_test("https://s120-ava-talk.zadn.vn/a.jpg");
    assert_eq!(harness.loading_avatars_len(), 1);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::AvatarFetchCancelled {
            url: "https://s120-ava-talk.zadn.vn/a.jpg".into(),
            generation: av_gen,
        },
    );
    assert_eq!(harness.loading_avatars_len(), 0);
}

#[test]
fn medium6_zalo_push_resets_retry_on_success_and_ignores_stale_uin_failure() {
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_m6");
    let _cmd_rx = harness.attach_mock_cmd_channel();
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale 1".into(),
        ..Default::default()
    });
    let t = Thread {
        id: "7001".into(),
        name: "Khách".into(),
        messages: vec![ChatMessage {
            id: "zm_1".into(),
            ts: 1_735_689_600_000,
            text: "Hello".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut dedup = DeskZaloDedupCache::new();
    let msgs = collect_live_zalo_push_messages(&mut dedup, "888001", &[t], &[]);
    assert_eq!(msgs.len(), 1);

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "999999".into(),
            messages: msgs.clone(),
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    );
    assert_eq!(
        harness.pending_zalo_push_count(),
        0,
        "stale UIN failure must not enter retry queue"
    );

    for _ in 0..4 {
        harness.apply_event_for_test(
            &ctx,
            DeskEvent::ZaloEventsPushFailed {
                uin: "888001".into(),
                messages: msgs.clone(),
                retryable: true,
                status_code: Some(503),
                error_code: Some("HTTP_5XX".into()),
            },
        );
    }
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888001".into(),
            count: 1,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        },
    );
    for _ in 0..4 {
        harness.apply_event_for_test(
            &ctx,
            DeskEvent::ZaloEventsPushFailed {
                uin: "888001".into(),
                messages: msgs.clone(),
                retryable: true,
                status_code: Some(503),
                error_code: Some("HTTP_5XX".into()),
            },
        );
    }
    assert!(
        !harness
            .status_banner()
            .0
            .contains("sau nhiều lần thử"),
        "retry attempts must reset after a successful push chunk"
    );
}

#[test]
fn low1_mode_strip_and_catalog_have_no_overlaps_across_critical_widths() {
    for width in [480.0_f32, 880.0, 940.0, 1000.0, 1110.0, 1180.0, 1280.0, 1600.0] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 760.0));
        let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_l1")], Vec::new());
        harness.set_who_counts_for_test(DeskWhoCounts {
            unread: 25,
            you: 7,
            all: 40,
            ..Default::default()
        });
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                harness.render_full_desk_with_zalo_for_test(
                    ui,
                    true,
                    "Nguyễn Văn Quản Lý CitiLap",
                );
            },
        );
        out.textures_delta.clear();
        let strip_rects: Vec<(String, egui::Rect)> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => {
                    let r = egui::Rect::from_min_size(t.pos, t.galley.size());
                    if r.bottom() <= 42.0 {
                        Some((t.galley.text().to_string(), r))
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();
        for i in 0..strip_rects.len() {
            for j in (i + 1)..strip_rects.len() {
                let (la, ra) = &strip_rects[i];
                let (lb, rb) = &strip_rects[j];
                assert!(
                    !ra.shrink2(egui::vec2(1.0, 1.0)).intersects(rb.shrink2(egui::vec2(1.0, 1.0))),
                    "top-strip overlap at width {width}: '{la}' {ra:?} vs '{lb}' {rb:?}"
                );
            }
        }
    }

    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(270.0, 640.0));
    let mut harness = DeskNativeZaloTestHarness::new(vec![active_fp_thread("c_cat")], Vec::new());
    harness.set_active_conv_and_messages(active_fp_thread("c_cat"), Vec::new());
    harness.seed_catalog_for_test(vec![DeskCatalogItem {
        sku: "TP-X1C-G11".into(),
        model_name: "ThinkPad X1 Carbon Gen 11".into(),
        price_display: "28.900.000đ".into(),
        specs_summary: "i7-1365U / 16GB / 512GB / 2.8K".into(),
        ..Default::default()
    }]);
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            ..Default::default()
        },
        |ui| harness.render_catalog_for_test(ui),
    );
    out.textures_delta.clear();
    let find_rect = |needle: &str| {
        out.shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == needle => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing catalog text: {needle}"))
    };
    let price_r = find_rect("28.900.000đ");
    let quote_r = find_rect("Chèn giá");
    let card_r = find_rect("Gửi Spec-Card");
    assert!(!price_r.intersects(quote_r), "price overlapped Chèn giá");
    assert!(!price_r.intersects(card_r), "price overlapped Gửi Spec-Card");
    assert!(!quote_r.intersects(card_r), "Chèn giá overlapped Gửi Spec-Card");
}

#[test]
fn low2_save_persisted_settings_omits_ambient_token_when_disabled() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg_path = dir.path().join("citilap_desk_config.json");
    let cfg = BridgeConfig {
        base_url: "https://bridge.citilap.vn/".into(),
        api_token: "AMBIENT_SECRET_TOK".into(),
    };
    save_persisted_desk_settings_to_path(&cfg_path, &cfg, "Long Sale", false).expect("save");
    let raw_no_tok: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cfg_path).expect("read cfg"))
            .expect("json");
    assert!(raw_no_tok.get("api_token").is_none());
    assert!(raw_no_tok.get("api_token_protected").is_none());
    assert_eq!(raw_no_tok["base_url"], "https://bridge.citilap.vn");
    assert_eq!(raw_no_tok["sender_name"], "Long Sale");

    let loaded = load_persisted_desk_settings_from_path(&cfg_path, &cfg.base_url, &cfg.api_token);
    assert!(loaded.token_from_ambient);
    let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(loaded);
    let rx = harness.attach_mock_cmd_channel();
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    render_and_click(&ctx, &mut harness, bounds, "Cấu hình");
    render_and_click(&ctx, &mut harness, bounds, "Lưu & Kết nối");
    assert!(matches!(rx.try_recv(), Ok(DeskCmd::Configure { cfg: next, .. })
        if next.api_token == cfg.api_token));
    let raw = std::fs::read_to_string(&cfg_path).expect("read after explicit save");
    assert!(!raw.contains(&cfg.api_token));
    assert!(!raw.contains("api_token"));
    assert!(load_persisted_desk_settings_from_path(&cfg_path, "", "").cfg.api_token.is_empty());
}

#[cfg(windows)]
#[test]
fn desk_token_dpapi_round_trip_rejects_corruption_and_changed_origin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("citilap_desk_config.json");
    let cfg = BridgeConfig {
        base_url: "https://Bridge-A.invalid:443/desk/".into(),
        api_token: "fake-manual-bridge-credential".into(),
    };
    save_persisted_desk_settings_to_path(&path, &cfg, "Ngọc", true).expect("protect");
    let bytes = std::fs::read_to_string(&path).expect("read");
    assert!(!bytes.contains(&cfg.api_token));
    assert!(!format!("{cfg:?}").contains(&cfg.api_token));
    let mut settings: serde_json::Value = serde_json::from_str(&bytes).expect("settings");
    assert!(settings.get("api_token").is_none());
    let envelope = settings["api_token_protected"].as_str().expect("protected");
    let mut vault: serde_json::Value = serde_json::from_str(envelope).expect("vault");
    assert_eq!(vault["backend"], "dpapi-aes256gcm-v1");
    let loaded = load_persisted_desk_settings_from_path(&path, "https://bridge-a.invalid/v2", "");
    assert_eq!(loaded.cfg.api_token, cfg.api_token);
    assert_eq!(loaded.sender_name, "Ngọc");
    assert!(loaded.error.is_none());
    assert!(!loaded.token_from_ambient);
    let other = load_persisted_desk_settings_from_path(&path, "https://bridge-a.invalid:9443", "");
    assert!(other.cfg.api_token.is_empty());
    assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), bytes);

    settings["base_url"] = json!("https://bridge-b.invalid");
    settings["api_token"] = json!("fake-legacy-fallback");
    std::fs::write(&path, settings.to_string()).expect("swap origin");
    let swapped = load_persisted_desk_settings_from_path(&path, "", "");
    assert!(swapped.cfg.api_token.is_empty());
    assert!(swapped.error.is_some());

    settings["base_url"] = json!(cfg.base_url);
    settings["api_token_protected"] = serde_json::Value::Null;
    std::fs::write(&path, settings.to_string()).expect("invalid envelope");
    let invalid = load_persisted_desk_settings_from_path(&path, "", "");
    assert!(invalid.cfg.api_token.is_empty());
    assert!(invalid.error.is_some());
    let mut ciphertext = vault["ciphertext_b64"].as_str().expect("ciphertext").to_owned();
    ciphertext.replace_range(..1, if ciphertext.starts_with('A') { "B" } else { "A" });
    vault["ciphertext_b64"] = json!(ciphertext);
    for corrupt in [vault.to_string(), r#"["https://bridge-a.invalid","fake"]"#.into()] {
        settings["api_token_protected"] = json!(corrupt);
        let before = settings.to_string();
        std::fs::write(&path, &before).expect("tamper");
        let rejected = load_persisted_desk_settings_from_path(&path, "", "");
        assert!(rejected.cfg.api_token.is_empty());
        assert!(rejected.error.is_some_and(|e| e.contains("token") && !e.contains("fake")));
        assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), before);
    }
}

#[test]
fn desk_settings_legacy_and_ambient_credentials_do_not_cross_origins() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("citilap_desk_config.json");
    let legacy = json!({
        "base_url": "https://bridge-a.invalid",
        "api_token": "fake-legacy", "sender_name": "Bình"
    }).to_string();
    std::fs::write(&path, &legacy).expect("legacy");
    for (url, token, expected) in [
        ("https://BRIDGE-A.invalid:443/desk", "", "fake-legacy"),
        ("https://bridge-b.invalid", "", ""),
        ("http://127.0.0.1:8080", "", ""),
        ("", "fake-ambient", "fake-legacy"),
        ("https://bridge-b.invalid", "fake-ambient", "fake-ambient"),
        ("http://bridge-b.invalid", "fake-ambient", ""),
    ] {
        let loaded = load_persisted_desk_settings_from_path(&path, url, token);
        assert_eq!(loaded.cfg.api_token, expected);
        assert_eq!(loaded.sender_name, "Bình");
    }
    assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), legacy);
}

fn edit_settings_field(
    ctx: &egui::Context,
    harness: &mut DeskNativeZaloTestHarness,
    bounds: egui::Rect,
    field: &str,
    text: &str,
) -> Vec<String> {
    render_and_click(ctx, harness, bounds, field);
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(bounds),
            events: vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Text(text.into()),
            ],
            ..Default::default()
        },
        |ui| harness.render_full_desk(ui),
    );
    out.textures_delta.clear();
    let mut settled = ctx.run_ui(
        egui::RawInput { screen_rect: Some(bounds), ..Default::default() },
        |ui| harness.render_full_desk(ui),
    );
    settled.textures_delta.clear();
    collect_text(&settled)
}

#[test]
fn desk_settings_cancel_discards_url_token_and_sender_without_configure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("citilap_desk_config.json");
    let base = "https://bridge-a.invalid";
    let loaded = load_persisted_desk_settings_from_path(&path, base, "fake-ambient");
    let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(loaded);
    let rx = harness.attach_mock_cmd_channel();
    let generation = harness.current_config_generation();
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    render_and_click(&ctx, &mut harness, bounds, "Cấu hình");
    for (field, text) in [
        (base, "https://bridge-b.invalid"),
        ("Nhập token kết nối...", "fake-new-token"),
        ("Sale", "Tên mới"),
    ] {
        let drawn = edit_settings_field(&ctx, &mut harness, bounds, field, text);
        assert!(!drawn.iter().any(|s| s.contains("fake-")));
        assert!(!drawn.iter().any(|s| s == field), "unchanged {field}");
        if field == base || field == "Sale" {
            assert!(drawn.iter().any(|s| s == text), "{field} must change in modal");
        }
        let (active, name) = harness.active_settings_for_test();
        assert_eq!(active.base_url, base);
        assert_eq!(active.api_token, "fake-ambient");
        assert_eq!(name, "Sale");
    }
    render_and_click(&ctx, &mut harness, bounds, "Đóng");
    let reopened = render_and_click(&ctx, &mut harness, bounds, "Cấu hình");
    assert!(reopened.iter().any(|s| s == base));
    assert!(!reopened.iter().any(|s| s.contains("bridge-b") || s == "Tên mới"));
    assert_eq!(harness.current_config_generation(), generation);
    assert!(rx.try_recv().is_err());
    assert!(!path.exists());
}

#[cfg(windows)]
#[test]
fn desk_settings_launcher_save_does_not_replace_a_remembered_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("citilap_desk_config.json");
    let cfg = BridgeConfig {
        base_url: "https://bridge-a.invalid".into(),
        api_token: "fake-remembered".into(),
    };
    save_persisted_desk_settings_to_path(&path, &cfg, "Bình", true).expect("save");
    let before = std::fs::read(&path).expect("read");
    for url in [cfg.base_url.as_str(), "http://127.0.0.1:8080"] {
        let loaded = load_persisted_desk_settings_from_path(&path, url, "fake-ambient");
        let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(loaded);
        let rx = harness.attach_mock_cmd_channel();
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
        render_and_click(&ctx, &mut harness, bounds, "Cấu hình");
        edit_settings_field(&ctx, &mut harness, bounds, "Bình", "Tên tạm");
        render_and_click(&ctx, &mut harness, bounds, "Lưu & Kết nối");
        assert!(matches!(rx.try_recv(), Ok(DeskCmd::Configure { cfg: next, .. })
            if next.api_token == "fake-ambient" && next.base_url == url));
        assert_eq!(harness.active_settings_for_test().1, "Tên tạm");
        assert_eq!(std::fs::read(&path).expect("unchanged"), before);
    }
}

#[cfg(windows)]
#[test]
fn desk_settings_failed_replace_keeps_previous_file_and_active_connection() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("citilap_desk_config.json");
    let cfg = BridgeConfig {
        base_url: "https://bridge-a.invalid".into(),
        api_token: "fake-manual".into(),
    };
    save_persisted_desk_settings_to_path(&path, &cfg, "Bình", true).expect("save");
    let before = std::fs::read(&path).expect("read");
    let loaded = load_persisted_desk_settings_from_path(&path, "", "");
    let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(loaded);
    let rx = harness.attach_mock_cmd_channel();
    let generation = harness.current_config_generation();
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    render_and_click(&ctx, &mut harness, bounds, "Cấu hình");
    edit_settings_field(&ctx, &mut harness, bounds, "Bình", "Tên mới");
    let lock = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).expect("lock");
    let drawn = render_and_click(&ctx, &mut harness, bounds, "Lưu & Kết nối");
    assert!(drawn.iter().any(|s| s.contains("Không lưu được cấu hình Desk")));
    assert_eq!(std::fs::read(&path).expect("unchanged"), before);
    assert_eq!(harness.active_settings_for_test().1, "Bình");
    assert_eq!(harness.current_config_generation(), generation);
    assert!(rx.try_recv().is_err());
    drop(lock);
    render_and_click(&ctx, &mut harness, bounds, "Lưu & Kết nối");
    assert_eq!(harness.active_settings_for_test().1, "Tên mới");
    let loaded = load_persisted_desk_settings_from_path(&path, "", "");
    assert_eq!(loaded.sender_name, "Tên mới");
    assert_eq!(loaded.cfg.api_token, cfg.api_token);
}

#[test]
fn desk_settings_switch_requires_fresh_token_and_resets_only_cross_origin_drafts() {
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    let rx = harness.attach_mock_cmd_channel();
    harness.set_base_url("https://bridge-a.invalid");
    harness.set_api_token("fake-old");
    harness.select_thread("1");
    harness.set_note_input("Nháp nội bộ");
    harness.set_draft_text("1", "Nháp cũ");
    harness.set_draft_media_ids("1", vec!["asset-a".into()]);
    while rx.try_recv().is_ok() {}
    for token in ["", " fake-old "] {
        let err = harness.reconfigure_for_test("https://bridge-b.invalid", token, "Sale", true)
            .expect_err("must not reuse prior token");
        assert!(!err.contains("fake-old"));
        assert!(rx.try_recv().is_err());
        assert_eq!(harness.note_input(), "Nháp nội bộ");
    }
    harness.reconfigure_for_test("https://BRIDGE-A.invalid:443/path", "fake-old", "Sale", false)
        .expect("same origin");
    harness.select_thread("1");
    assert_eq!(harness.draft_text("1"), "Nháp cũ");
    assert_eq!(harness.draft_media_ids("1"), vec!["asset-a"]);
    assert_eq!(harness.note_input(), "Nháp nội bộ");
    harness.reconfigure_for_test("https://bridge-b.invalid", "fake-new", "Sale", false)
        .expect("new origin");
    harness.select_thread("1");
    assert!(harness.draft_text("1").is_empty());
    assert!(harness.draft_media_ids("1").is_empty());
    assert!(harness.note_input().is_empty());
    assert_eq!(harness.active_settings_for_test().0.api_token, "fake-new");
}
