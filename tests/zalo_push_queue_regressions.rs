use std::collections::HashSet;

use eframe::egui;
use serde_json::json;
use tempfile::TempDir;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::citilap_bridge::{
    build_zalo_push_auth_error_events, build_zalo_push_message,
    extract_cli_msg_id_from_raw_json, DeskBootstrap, DeskCmd, DeskEvent, DeskZaloPushMessage,
    NativeZaloSnapshot,
};
use zalo_rust::gui::DeskNativeZaloTestHarness;
use zalo_rust::message_model::{MessageKind, WireMessageRef};
use zalo_rust::session_vault::is_vault_envelope;
use zalo_rust::store::MessageStore;
use zalo_rust::zalo_push_queue::{
    now_epoch_ms, sanitize_http_error_diagnostic, zalo_push_backoff_secs, DurableZaloPushQueue,
    ZaloPushFailureOutcome, ZaloPushQueueScope, DEFAULT_ZALO_PUSH_BATCH_SIZE,
    MAX_ZALO_PUSH_RETRY_ATTEMPTS,
};

fn sample_push_msg(thread_id: &str, msg_id: &str, cli_msg_id: Option<&str>, text: &str) -> DeskZaloPushMessage {
    DeskZaloPushMessage {
        thread_id: thread_id.to_string(),
        thread_name: Some("Khach Test".to_string()),
        thread_type: 0,
        msg_id: msg_id.to_string(),
        cli_msg_id: cli_msg_id.map(ToOwned::to_owned),
        is_self: false,
        ts: Some(1_735_689_600_000),
        sender_id: Some("sender_1".to_string()),
        sender_name: Some("Khach Test".to_string()),
        msg_type: "webchat".to_string(),
        image_url: None,
        reply_to_id: None,
        text: text.to_string(),
    }
}

#[test]
fn p0_cli_msg_id_extracted_from_wire_ref_and_raw_json_serialized_as_wire_cli_msg_id() {
    assert_eq!(
        extract_cli_msg_id_from_raw_json(r#"{"cli_msg_id":"1797357835578"}"#).as_deref(),
        Some("1797357835578")
    );
    assert_eq!(
        extract_cli_msg_id_from_raw_json(r#"{"cliMsgId":1797357835579}"#).as_deref(),
        Some("1797357835579")
    );
    assert_eq!(extract_cli_msg_id_from_raw_json(r#"{"cli_msg_id":"0"}"#), None);
    assert_eq!(extract_cli_msg_id_from_raw_json("{}"), None);

    let thread = Thread {
        id: "777001".into(),
        name: "CitiGroup".into(),
        is_group: true,
        ..Default::default()
    };
    let msg = ChatMessage {
        id: "srv_9001".into(),
        sender: "Anh Long".into(),
        text: "Bao gia ThinkPad X1".into(),
        ts: 1_735_689_600_000,
        kind: MessageKind::Text,
        reply_to_id: Some("1797357830001".into()),
        wire_ref: WireMessageRef {
            client_id: Some(json!("1797357835578")),
            sender: Some(json!("555001")),
            original_type: Some(json!("webchat")),
            ..Default::default()
        },
        ..Default::default()
    };

    let pushed = build_zalo_push_message("888001", &thread, &msg).expect("build push msg");
    assert_eq!(pushed.cli_msg_id.as_deref(), Some("1797357835578"));
    let wire = serde_json::to_value(&pushed).expect("serialize push msg");
    assert_eq!(wire["cliMsgId"], "1797357835578");
    assert_eq!(wire["replyToId"], "1797357830001");
    assert_eq!(wire["senderId"], "555001");
    assert_eq!(wire["senderName"], "Anh Long");
}

#[test]
fn p0_durable_queue_encrypted_native_db_ref_and_restart_recovery_with_idempotent_dedup() {
    let tmp = TempDir::new().expect("tempdir");
    let queue_dir = tmp.path().join("queue");
    let db_path = tmp.path().join("messages_888001.db");

    // Seed native SQLite DB with a message containing raw_json.cli_msg_id and sensitive text.
    {
        let _store = MessageStore::open(db_path.to_str().unwrap()).expect("open native db");
        let conn = rusqlite::Connection::open(&db_path).expect("open sqlite");
        conn.execute(
            "INSERT INTO threads (thread_id, name, is_group, last_ts) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params!["777100", "CitiGroup", 1i64, 1_735_689_600_000i64],
        )
        .expect("insert thread");
        conn.execute(
            "INSERT INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                "srv_1001",
                "777100",
                "555100",
                "Nguyen Van A",
                "SECRET_CUSTOMER_PHONE_0912345678",
                "webchat",
                1_735_689_600_000i64,
                0i64,
                r#"{"cli_msg_id":"1797357835578","replyToId":"1797357830001"}"#,
            ],
        )
        .expect("insert native message");
    }

    let scope = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080/", "888001")
        .expect("valid scope");
    let mut queue = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope.clone());

    let msg = sample_push_msg(
        "777100",
        "srv_1001",
        Some("1797357835578"),
        "SECRET_CUSTOMER_PHONE_0912345678",
    );
    let rep = queue.enqueue_messages(vec![msg.clone()], Some(&db_path));
    assert_eq!(rep.enqueued, 1);
    assert_eq!(queue.pending_count(), 1);

    // Verify encrypted vault envelope on disk and zero plaintext customer content.
    let vault_file = queue.file_path().expect("queue file path").to_path_buf();
    let on_disk = std::fs::read_to_string(&vault_file).expect("read vault file");
    assert!(
        is_vault_envelope(&on_disk),
        "durable queue must be sealed in session_vault envelope"
    );
    assert!(
        !on_disk.contains("SECRET_CUSTOMER_PHONE_0912345678"),
        "queue file must never contain plaintext customer text"
    );
    assert!(
        !on_disk.contains("Nguyen Van A"),
        "queue file must never contain plaintext sender name"
    );

    // Take batch -> in-flight, NOT yet acked.
    let batch1 = queue
        .take_next_batch(now_epoch_ms(), DEFAULT_ZALO_PUSH_BATCH_SIZE, Some(&db_path))
        .expect("take batch");
    assert_eq!(batch1.messages.len(), 1);
    assert_eq!(queue.pending_count(), 0);
    assert_eq!(queue.in_flight_count(), 1);
    assert_eq!(queue.total_unacked_count(), 1);

    // Simulate process crash/restart BEFORE HTTP 2xx ack.
    drop(queue);
    let mut recovered = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope.clone());
    assert_eq!(
        recovered.pending_count(),
        1,
        "unacked in-flight item must recover to pending on restart"
    );
    assert_eq!(recovered.in_flight_count(), 0);

    // Hydrate from native DB after restart and verify cli_msg_id & reply_to_id from raw_json.
    let batch2 = recovered
        .take_next_batch(now_epoch_ms(), DEFAULT_ZALO_PUSH_BATCH_SIZE, Some(&db_path))
        .expect("take recovered batch");
    assert_eq!(batch2.messages.len(), 1);
    assert_eq!(batch2.messages[0].msg_id, "srv_1001");
    assert_eq!(batch2.messages[0].cli_msg_id.as_deref(), Some("1797357835578"));
    assert_eq!(batch2.messages[0].reply_to_id.as_deref(), Some("1797357830001"));
    assert_eq!(batch2.messages[0].text, "SECRET_CUSTOMER_PHONE_0912345678");

    // Ack on HTTP 2xx success.
    assert_eq!(recovered.ack_in_flight(1), 1);
    assert_eq!(recovered.total_unacked_count(), 0);
    assert_eq!(recovered.acked_count(), 1);

    // Restart again and re-enqueue the same message -> idempotent dedup.
    drop(recovered);
    let mut after_ack = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope);
    assert_eq!(after_ack.total_unacked_count(), 0);
    let dedup_rep = after_ack.enqueue_messages(vec![msg], Some(&db_path));
    assert_eq!(dedup_rep.enqueued, 0);
    assert_eq!(dedup_rep.deduplicated, 1);
    assert_eq!(after_ack.total_unacked_count(), 0);
}

#[test]
fn p0_account_and_origin_isolation_blocks_wrong_account_and_wrong_origin_on_disk_and_ui() {
    let tmp = TempDir::new().expect("tempdir");
    let queue_dir = tmp.path().join("queue");

    let scope_a = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let scope_b = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "999002").unwrap();
    let scope_origin_2 =
        ZaloPushQueueScope::from_validated("https://bridge.citilap.vn", "888001").unwrap();

    let mut qa = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_a.clone());
    qa.enqueue_messages(vec![sample_push_msg("t1", "m1", None, "Account A msg")], None);
    let file_a = qa.file_path().unwrap().to_path_buf();
    assert_eq!(qa.total_unacked_count(), 1);

    // Different account or different origin sees 0 items.
    let qb = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_b.clone());
    assert_eq!(qb.total_unacked_count(), 0);
    let q_origin2 = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_origin_2);
    assert_eq!(q_origin2.total_unacked_count(), 0);

    // Even if Account A's vault file is copied onto Account B's path, scope verification rejects it.
    let file_b = qb.file_path().unwrap().to_path_buf();
    std::fs::copy(&file_a, &file_b).expect("copy vault file to wrong account path");
    let qb_tampered = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_b);
    assert_eq!(
        qb_tampered.total_unacked_count(),
        0,
        "wrong account scope inside decrypted vault must be rejected"
    );

    // UI harness: Account A queues while offline -> switch to Account B -> connect/bootstrap ->
    // Account A's message must NOT flush under Account B -> switch back to Account A -> flushes!
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_iso");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("ui_queue"));
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    let thread_a = Thread {
        id: "70001".into(),
        name: "Khach A".into(),
        messages: vec![ChatMessage {
            id: "zm_a_1".into(),
            ts: 1_735_689_600_000,
            text: "Tin cua tai khoan A".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread_a], &[], &hidden);
    assert_eq!(harness.durable_zalo_unacked_count(), 1);

    // Switch to Account B before reconnecting.
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "999002".into(),
        ..Default::default()
    });
    assert_eq!(harness.durable_zalo_unacked_count(), 0);
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(cmd, DeskCmd::PushZaloEvents { .. }),
            "Account A events must never flush while Account B is active: {cmd:?}"
        );
    }

    // Switch back to Account A -> durable queue recovers and flushes under 888001.
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    let mut flushed_for_a = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if let DeskCmd::PushZaloEvents { uin, messages } = cmd {
            assert_eq!(uin, "888001");
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].msg_id, "zm_a_1");
            flushed_for_a = true;
        }
    }
    assert!(flushed_for_a, "Account A durable event must flush upon switching back");
}

#[test]
fn p0_invalid_event_isolation_and_bisection_preserves_all_valid_messages() {
    let tmp = TempDir::new().expect("tempdir");
    let scope = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let mut queue = DurableZaloPushQueue::open_scoped(Some(tmp.path()), scope);

    // 1. Local pre-validation isolates invalid items without blocking valid ones.
    let rep = queue.enqueue_messages(
        vec![
            sample_push_msg("0", "bad_tid", None, "bad"),
            sample_push_msg("t1", "backup:123", None, "bad backup"),
            sample_push_msg("t1", "empty_1", None, "   "),
            sample_push_msg("t1", "good_1", None, "Valid 1"),
            sample_push_msg("t1", "good_2", None, "Valid 2"),
            sample_push_msg("t1", "good_3", None, "Valid 3"),
            sample_push_msg("t1", "poison_4", None, "Poison 4"),
        ],
        None,
    );
    assert_eq!(rep.quarantined_invalid, 3);
    assert_eq!(rep.enqueued, 4);

    // 2. Server returns HTTP 422 on batch of 4 -> bisects to 2 -> left half (good_1, good_2) succeeds.
    let now = now_epoch_ms();
    let b1 = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(b1.messages.len(), 4);
    let out1 = queue.handle_batch_failure(now, false, Some(422), "HTTP_422", &b1.messages, None);
    assert_eq!(out1, ZaloPushFailureOutcome::Bisecting { next_batch_limit: 2 });

    let b2 = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(b2.messages.len(), 2);
    assert_eq!(b2.messages[0].msg_id, "good_1");
    assert_eq!(b2.messages[1].msg_id, "good_2");
    assert_eq!(queue.ack_in_flight(2), 2);

    // Next batch has (good_3, poison_4) -> 422 -> bisects to 1 -> good_3 acks -> poison_4 quarantined.
    let b3 = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(b3.messages.len(), 2);
    let out2 = queue.handle_batch_failure(now, false, Some(422), "HTTP_422", &b3.messages, None);
    assert_eq!(out2, ZaloPushFailureOutcome::Bisecting { next_batch_limit: 1 });

    let b4 = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(b4.messages.len(), 1);
    assert_eq!(b4.messages[0].msg_id, "good_3");
    assert_eq!(queue.ack_in_flight(1), 1);

    let b5 = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(b5.messages.len(), 1);
    assert_eq!(b5.messages[0].msg_id, "poison_4");
    let out3 = queue.handle_batch_failure(now, false, Some(422), "HTTP_422", &b5.messages, None);
    assert_eq!(out3, ZaloPushFailureOutcome::QuarantinedInvalid { count: 1 });

    assert_eq!(queue.total_unacked_count(), 0);
    assert_eq!(queue.acked_count(), 3);
    assert_eq!(queue.quarantined_count(), 4);
    assert_eq!(queue.active_batch_limit(), DEFAULT_ZALO_PUSH_BATCH_SIZE);
}

#[test]
fn p0_bounded_retries_backoff_auth_pause_sanitized_diagnostics_and_no_lost_batches() {
    let tmp = TempDir::new().expect("tempdir");
    let scope = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let mut queue = DurableZaloPushQueue::open_scoped(Some(tmp.path()), scope);

    // Multi-chunk burst (75 messages > 50 batch size) — zero lost batches.
    let burst: Vec<DeskZaloPushMessage> = (1..=75)
        .map(|i| sample_push_msg("t_burst", &format!("m_{i:03}"), None, &format!("Msg {i}")))
        .collect();
    let rep = queue.enqueue_messages(burst, None);
    assert_eq!(rep.enqueued, 75);

    let now = now_epoch_ms();
    let first = queue.take_next_batch(now, 50, None).unwrap();
    assert_eq!(first.messages.len(), 50);
    assert_eq!(queue.pending_count(), 25);
    assert_eq!(queue.in_flight_count(), 50);
    assert!(
        queue.take_next_batch(now, 50, None).is_none(),
        "must not overlap a second in-flight batch for the same scope"
    );

    // Auth 401 pauses without dropping or quarantining items.
    let auth_out =
        queue.handle_batch_failure(now, true, Some(401), "HTTP_401", &first.messages, None);
    assert_eq!(auth_out, ZaloPushFailureOutcome::PausedForAuth);
    assert_eq!(queue.total_unacked_count(), 75);
    assert_eq!(queue.quarantined_count(), 0);
    assert!(queue.take_next_batch(now, 50, None).is_none());

    // Reconnect/auth refresh resets pause and retry budget.
    queue.reset_retry_budget();

    // Bounded retries with exponential backoff (5, 10, 20, 40, 60s), then RetryBudgetExhausted.
    let mut t_ms = now;
    for attempt in 0..MAX_ZALO_PUSH_RETRY_ATTEMPTS {
        let b = queue.take_next_batch(t_ms, 50, None).expect("take retry batch");
        let out = queue.handle_batch_failure(t_ms, true, Some(503), "HTTP_5XX", &b.messages, None);
        let expected_delay = zalo_push_backoff_secs(attempt);
        assert_eq!(
            out,
            ZaloPushFailureOutcome::ScheduledRetry {
                delay_secs: expected_delay,
                attempt: attempt + 1,
            }
        );
        // Before backoff expires, batch is not ready.
        assert!(queue.take_next_batch(t_ms + 1_000, 50, None).is_none());
        t_ms += (expected_delay * 1000.0) as i64 + 1;
    }
    let last_try = queue.take_next_batch(t_ms, 50, None).expect("final try");
    let exhausted =
        queue.handle_batch_failure(t_ms, true, Some(503), "HTTP_5XX", &last_try.messages, None);
    assert_eq!(exhausted, ZaloPushFailureOutcome::RetryBudgetExhausted);
    assert_eq!(
        queue.total_unacked_count(),
        75,
        "retry exhaustion must preserve durable items for next reconnect"
    );

    // Reconnect drains both batches cleanly (50 + 25 = 75).
    queue.reset_retry_budget();
    let drain1 = queue.take_next_batch(t_ms, 50, None).unwrap();
    assert_eq!(drain1.messages.len(), 50);
    assert_eq!(queue.ack_in_flight(50), 50);
    let drain2 = queue.take_next_batch(t_ms, 50, None).unwrap();
    assert_eq!(drain2.messages.len(), 25);
    assert_eq!(queue.ack_in_flight(25), 25);
    assert_eq!(queue.total_unacked_count(), 0);
    assert_eq!(queue.acked_count(), 75);

    // Verify sanitized diagnostics contain only codes/status/counts/correlation, never customer text.
    let diag_http = sanitize_http_error_diagnostic(503, 50, "zp-0001");
    assert_eq!(diag_http.code, "HTTP_5XX");
    assert_eq!(diag_http.status_code, Some(503));
    assert!(diag_http.retryable);
    for d in queue.diagnostics() {
        assert!(!d.code.contains("Msg "));
        assert!(!d.correlation_id.is_empty());
    }
}

#[test]
fn p0_review2_http_401_403_transports_through_gui_into_paused_for_auth_with_status_diagnostics() {
    let tmp = TempDir::new().expect("tempdir");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_auth");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("auth_queue"));
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while cmd_rx.try_recv().is_ok() {}

    let thread = Thread {
        id: "70101".into(),
        name: "Khach Auth".into(),
        messages: vec![ChatMessage {
            id: "zm_auth_1".into(),
            ts: 1_735_689_600_000,
            text: "Can tu van may".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread], &[], &hidden);
    let pushed_msgs = match cmd_rx.try_recv().expect("dispatched PushZaloEvents") {
        DeskCmd::PushZaloEvents { uin, messages } => {
            assert_eq!(uin, "888001");
            messages
        }
        other => panic!("unexpected cmd: {other:?}"),
    };
    assert_eq!(harness.durable_zalo_in_flight_count(), 1);

    // Bridge returns HTTP 401 -> GUI enters PausedForAuth, preserves item, records HTTP_401/401.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888001".into(),
            messages: pushed_msgs,
            retryable: true,
            status_code: Some(401),
            error_code: Some("HTTP_401".into()),
        },
    );
    assert!(
        harness.is_zalo_push_paused_for_auth(),
        "HTTP 401 must enter PausedForAuth through GUI event path"
    );
    assert_eq!(harness.pending_zalo_push_count(), 1);
    assert_eq!(harness.durable_zalo_quarantined_count(), 0);
    assert!(harness.next_zalo_push_retry_at_for_test().is_none());
    let diags = harness.zalo_push_diagnostics();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].status_code, Some(401));
    assert_eq!(diags[0].code, "HTTP_401");
    assert!(diags[0].is_auth_error);

    // Polling while paused for auth must NOT spam or burn retry budget.
    harness.poll_events_for_test(&ctx, 100.0);
    assert!(cmd_rx.try_recv().is_err());

    // After re-auth / BootstrapLoaded, auth pause clears and item flushes cleanly.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    assert!(!harness.is_zalo_push_paused_for_auth());
    let mut reflushed = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if let DeskCmd::PushZaloEvents { uin, messages } = cmd {
            assert_eq!(uin, "888001");
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].msg_id, "zm_auth_1");
            reflushed = true;
        }
    }
    assert!(reflushed, "auth-paused item must flush after BootstrapLoaded");
}

#[test]
fn p0_review3_clock_skew_reschedules_retry_instead_of_stalling() {
    let tmp = TempDir::new().expect("tempdir");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_skew");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("skew_queue"));
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while cmd_rx.try_recv().is_ok() {}

    let thread = Thread {
        id: "70201".into(),
        name: "Khach Skew".into(),
        messages: vec![ChatMessage {
            id: "zm_skew_1".into(),
            ts: 1_735_689_600_000,
            text: "Test retry skew".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread], &[], &hidden);
    let pushed_msgs = match cmd_rx.try_recv().expect("initial flush") {
        DeskCmd::PushZaloEvents { messages, .. } => messages,
        other => panic!("unexpected cmd: {other:?}"),
    };

    // Simulate HTTP 503 -> schedules 5.0s wall-clock & egui retry.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888001".into(),
            messages: pushed_msgs,
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    );
    let scheduled_at = harness
        .next_zalo_push_retry_at_for_test()
        .expect("retry timer must be scheduled");

    // Simulate clock skew: egui monotonic time reaches `scheduled_at` immediately while wall-clock
    // `now_epoch_ms()` has not yet advanced 5 seconds. `poll_events` MUST reschedule instead of
    // leaving `next_zalo_push_retry_at == None` (permanent stall).
    harness.poll_events_for_test(&ctx, scheduled_at + 0.01);
    assert_eq!(harness.durable_zalo_in_flight_count(), 0);
    assert_eq!(harness.pending_zalo_push_count(), 1);
    assert!(
        harness.next_zalo_push_retry_at_for_test().is_some(),
        "clock-skew early wakeup must reschedule retry timer instead of stalling"
    );

    // Also verify DurableZaloPushQueue bounds delay even if OS wall clock jumps backward by 1 hour.
    let scope = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let mut q = DurableZaloPushQueue::open_scoped(None, scope);
    let now = now_epoch_ms();
    q.enqueue_messages(vec![sample_push_msg("t_b", "m_b", None, "hello")], None);
    let b = q.take_next_batch(now, 50, None).unwrap();
    q.handle_batch_failure(now, true, Some(503), "HTTP_5XX", &b.messages, None);
    let one_hour_earlier = now - 3_600_000;
    let delay = q
        .next_retry_delay_secs(one_hour_earlier)
        .expect("must still report bounded delay");
    assert!(
        delay <= 60.0 && delay > 0.0,
        "backward wall-clock jump must clamp retry delay to <= 60s, got {delay}"
    );
}

#[test]
fn p0_review5_stale_logged_out_enqueue_rejected_and_late_ack_after_account_switch_persists() {
    let tmp = TempDir::new().expect("tempdir");
    let queue_dir = tmp.path().join("switch_queue");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_sw");
    harness.set_zalo_push_queue_root_for_test(queue_dir.clone());
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while cmd_rx.try_recv().is_ok() {}

    // 1. Logged-out push_live_zalo_threads must be rejected and never enqueue or flush.
    let stale_thread = Thread {
        id: "70300".into(),
        name: "Logged Out".into(),
        messages: vec![ChatMessage {
            id: "zm_logged_out".into(),
            ts: 1_735_689_600_000,
            text: "Should not queue when logged out".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[stale_thread.clone()], &[], &hidden);
    assert_eq!(harness.durable_zalo_unacked_count(), 0);
    assert!(cmd_rx.try_recv().is_err());

    // 2. Log in as Account A (888001). Stale push for Account B (999002) must be rejected.
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    while cmd_rx.try_recv().is_ok() {}
    harness.push_live_zalo_for_test(&ctx, "999002", &[stale_thread], &[], &hidden);
    assert_eq!(harness.durable_zalo_unacked_count(), 0);
    assert!(cmd_rx.try_recv().is_err());

    // 3. Account A dispatches a live message (now InFlight).
    let thread_a = Thread {
        id: "70301".into(),
        name: "Khach A".into(),
        messages: vec![ChatMessage {
            id: "zm_inflight_a".into(),
            ts: 1_735_689_600_000,
            text: "In-flight before switch".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread_a], &[], &hidden);
    assert_eq!(harness.durable_zalo_in_flight_count(), 1);
    let _ = cmd_rx.try_recv().expect("Account A PushZaloEvents");

    // 4. Switch to Account B (999002) BEFORE Account A's HTTP 2xx ACK arrives.
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "999002".into(),
        ..Default::default()
    });
    while cmd_rx.try_recv().is_ok() {}
    assert_eq!(harness.durable_zalo_unacked_count(), 0);

    // 5. Late ACK for Account A arrives while Account B is active -> must persist ACK for A
    //    without touching Account B or flushing Account A.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888001".into(),
            count: 1,
        },
    );
    assert!(cmd_rx.try_recv().is_err(), "late ACK for A must not flush while B is active");

    // 6. Switch back to Account A -> 0 pending, 0 duplicate re-push!
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    assert_eq!(
        harness.durable_zalo_unacked_count(),
        0,
        "late ACK must have cleared Account A's in-flight batch on disk"
    );
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(cmd, DeskCmd::PushZaloEvents { .. }),
            "already-acked Account A message must not be re-pushed on switch back: {cmd:?}"
        );
    }

    // 7. Origin isolation: switching Bridge origin bumps config_gen, so stale-origin ACKs are ignored
    //    and cannot ack a different origin's durable queue.
    let gen_before_origin_switch = harness.current_config_generation();
    let thread_a2 = Thread {
        id: "70302".into(),
        name: "Khach A2".into(),
        messages: vec![ChatMessage {
            id: "zm_origin_iso".into(),
            ts: 1_735_689_601_000,
            text: "Origin 1 msg".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread_a2], &[], &hidden);
    assert_eq!(harness.durable_zalo_unacked_count(), 1);

    harness
        .reconfigure_for_test("https://bridge.citilap.vn", "tok_origin2", "Sale", false)
        .expect("switch origin");
    assert_eq!(
        harness.durable_zalo_unacked_count(),
        0,
        "new Bridge origin must have isolated empty queue"
    );
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_before_origin_switch,
        DeskEvent::ZaloEventsPushed {
            uin: "888001".into(),
            count: 1,
        },
    );
    // Original origin's durable file on disk must STILL have its unacked message intact!
    let scope_origin1 =
        ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let q_origin1 = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_origin1);
    assert_eq!(
        q_origin1.total_unacked_count(),
        1,
        "stale-origin ACK must never mutate another origin's durable queue"
    );
}

#[test]
fn p0_review6_http_401_worker_event_order_preserves_paused_for_auth_before_config_gen_cancel() {
    let tmp = TempDir::new().expect("tempdir");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_401_order");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("auth_401_order_queue"));
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while cmd_rx.try_recv().is_ok() {}

    let thread = Thread {
        id: "70401".into(),
        name: "Khach 401 Order".into(),
        messages: vec![ChatMessage {
            id: "zm_401_order_1".into(),
            ts: 1_735_689_600_000,
            text: "Kiem tra thu tu 401".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let req_gen = harness.current_config_generation();
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread], &[], &hidden);
    let pushed_msgs = match cmd_rx.try_recv().expect("dispatched PushZaloEvents") {
        DeskCmd::PushZaloEvents { uin, messages } => {
            assert_eq!(uin, "888001");
            messages
        }
        other => panic!("unexpected cmd: {other:?}"),
    };
    assert_eq!(harness.durable_zalo_in_flight_count(), 1);

    // Exercise the actual worker event sequence with the SAME request config_gen:
    // ZaloEventsPushFailed MUST precede AuthDenied so config_gen.cancel() never drops it.
    let worker_events =
        build_zalo_push_auth_error_events("888001".into(), pushed_msgs, 401, "HTTP_401".into());
    assert!(matches!(
        worker_events[0],
        DeskEvent::ZaloEventsPushFailed {
            status_code: Some(401),
            ..
        }
    ));
    assert!(matches!(
        worker_events[1],
        DeskEvent::AuthDenied {
            status: 401,
            revoked: true,
            ..
        }
    ));
    for ev in worker_events {
        harness.apply_event_with_config_gen_for_test(&ctx, req_gen, ev);
    }

    assert_ne!(
        harness.current_config_generation(),
        req_gen,
        "AuthDenied(401) must cancel config_gen"
    );
    assert!(
        harness.is_zalo_push_paused_for_auth(),
        "401 worker ordering must enter PausedForAuth before config_gen cancels"
    );
    assert_eq!(
        harness.durable_zalo_in_flight_count(),
        0,
        "401 must roll back in-flight batch instead of leaving it stuck InFlight"
    );
    assert_eq!(harness.pending_zalo_push_count(), 1);
    let diags = harness.zalo_push_diagnostics();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].status_code, Some(401));
    assert_eq!(diags[0].code, "HTTP_401");
    assert!(diags[0].is_auth_error);

    // After re-auth on the new config_gen, BootstrapLoaded clears PausedForAuth and flushes.
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    assert!(!harness.is_zalo_push_paused_for_auth());
    let mut reflushed = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        if let DeskCmd::PushZaloEvents { uin, messages } = cmd {
            assert_eq!(uin, "888001");
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].msg_id, "zm_401_order_1");
            reflushed = true;
        }
    }
    assert!(reflushed, "auth-paused item must flush cleanly after re-auth");
}

#[test]
fn p0_review6_ensure_zalo_push_queue_for_uin_stashes_displaced_in_flight_queue() {
    let tmp = TempDir::new().expect("tempdir");
    let queue_dir = tmp.path().join("stash_queue");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_stash");
    harness.set_zalo_push_queue_root_for_test(queue_dir.clone());
    let cmd_rx = harness.attach_mock_cmd_channel();
    let hidden = HashSet::new();

    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            ..Default::default()
        }),
    );
    while cmd_rx.try_recv().is_ok() {}

    let thread_a = Thread {
        id: "70501".into(),
        name: "Khach Stash A".into(),
        messages: vec![ChatMessage {
            id: "zm_stash_a".into(),
            ts: 1_735_689_600_000,
            text: "In-flight before direct ensure switch".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    harness.push_live_zalo_for_test(&ctx, "888001", &[thread_a], &[], &hidden);
    let _ = cmd_rx.try_recv().expect("Account A PushZaloEvents");
    assert_eq!(harness.durable_zalo_in_flight_count(), 1);
    assert_eq!(harness.in_flight_prior_zalo_queues_len_for_test(), 0);

    // Directly open scope B via ensure_zalo_push_queue_for_uin WITHOUT going through
    // sync_native_zalo_snapshot -> displaced in-flight queue A MUST be stashed.
    harness.ensure_zalo_push_queue_for_uin_for_test("999002");
    assert_eq!(
        harness.in_flight_prior_zalo_queues_len_for_test(),
        1,
        "ensure_zalo_push_queue_for_uin must stash displaced in-flight queue"
    );
    assert_eq!(harness.durable_zalo_unacked_count(), 0);

    // Switch active native UIN to B and deliver Account A's late ACK -> persists to A on disk.
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "999002".into(),
        ..Default::default()
    });
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888001".into(),
            count: 1,
        },
    );
    let scope_a = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888001").unwrap();
    let reopened_a = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_a);
    assert_eq!(
        reopened_a.total_unacked_count(),
        0,
        "stashed in-flight queue must persist late ACK to Account A's durable file"
    );
}
