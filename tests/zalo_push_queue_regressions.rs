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
        media_metadata: None,
        mentions: Vec::new(),
        thread_id: thread_id.to_string(),
        thread_name: Some("Khach Test".to_string()),
        sender_avatar: None,
        group_avatar: None,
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
        reply_to_sender: None,
        reply_to_text: None,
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
            fields: [("mentions".into(), json!([{"uid": 42, "pos": "0", "len": 3, "token": "private"}]))].into(),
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
    assert_eq!(wire["mentions"], json!([{"uid": "42", "pos": 0, "len": 3}]));
    let stored = zalo_rust::store::StoredMessage::from(&msg);
    let saved: serde_json::Value = serde_json::from_str(&stored.raw_json).expect("stored metadata");
    assert_eq!(saved["mentions"], wire["mentions"]);
    assert!(!stored.raw_json.contains("private"));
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
                r#"{"cli_msg_id":"1797357835578","replyToId":"1797357830001","mentions":"[{\"uid\":42,\"pos\":0,\"len\":3}]"}"#,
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
    assert_eq!(batch2.messages[0].mentions, vec![json!({"uid": "42", "pos": 0, "len": 3})]);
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

    // A sealed fallback payload without groupAvatar uses the pre-avatar wire shape.
    let raw = std::fs::read_to_string(&file_a).unwrap();
    let opened = zalo_rust::session_vault::open_session_json(&raw).unwrap();
    assert!(!opened.was_legacy_plaintext);
    let saved: serde_json::Value = serde_json::from_str(&opened.plaintext).unwrap();
    let payload = &saved["items"][0]["fallback_payload"];
    assert!(payload.is_object() && payload.get("groupAvatar").is_none());
    drop(qa);
    let mut replay = DurableZaloPushQueue::open_scoped(Some(&queue_dir), scope_a.clone());
    let batch = replay.take_next_batch(now_epoch_ms(), 1, None).unwrap();
    assert_eq!(batch.messages.len(), 1);
    assert_eq!(batch.messages[0].msg_id, "m1");
    assert_eq!(batch.messages[0].group_avatar, None);
    drop(replay);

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
        let delay_secs = match out {
            ZaloPushFailureOutcome::ScheduledRetry {
                delay_secs,
                attempt: got_attempt,
            } => {
                assert_eq!(got_attempt, attempt + 1);
                let min_d = (expected_delay - (expected_delay * 0.15).min(6.0)).max(1.0);
                let max_d = (expected_delay + (expected_delay * 0.15).min(6.0)).min(60.0);
                assert!(
                    (min_d..=max_d).contains(&delay_secs),
                    "jittered delay {delay_secs} out of bounds [{min_d}, {max_d}]"
                );
                delay_secs
            }
            other => panic!("expected ScheduledRetry, got {other:?}"),
        };
        // Before backoff expires, batch is not ready.
        assert!(queue.take_next_batch(t_ms + 1_000, 50, None).is_none());
        t_ms += (delay_secs * 1000.0).ceil() as i64 + 1;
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
            acked_msg_ids: None,
            rejected_items: Vec::new(),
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
            acked_msg_ids: None,
            rejected_items: Vec::new(),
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
            acked_msg_ids: None,
            rejected_items: Vec::new(),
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

#[test]
fn p01_per_item_ack_jitter_and_four_notification_states() {
    use zalo_rust::citilap_bridge::parse_zalo_push_ack_response;
    use zalo_rust::zalo_push_queue::zalo_push_backoff_secs_with_jitter;

    // 1. Bounded deterministic jitter <= 60s
    for attempt in 0..=6u8 {
        let d1 = zalo_push_backoff_secs_with_jitter(attempt, 42);
        let d2 = zalo_push_backoff_secs_with_jitter(attempt, 42);
        let d3 = zalo_push_backoff_secs_with_jitter(attempt, 99_999);
        assert_eq!(d1, d2, "jitter must be deterministic for same seed");
        assert!((1.0..=60.0).contains(&d1), "jittered backoff must stay within [1, 60]s");
        assert!((1.0..=60.0).contains(&d3), "jittered backoff must stay within [1, 60]s");
    }

    // 2. parse_zalo_push_ack_response handles per-item ACK, ok=false, and legacy {"ok": true}
    let parsed_partial = parse_zalo_push_ack_response(
        r#"{"ok":true,"acked_msg_ids":["m1"],"rejected_items":[{"msg_id":"m2","reason":"OWNER_MISMATCH"}]}"#,
    );
    assert!(parsed_partial.ok);
    assert_eq!(parsed_partial.acked_msg_ids, Some(vec!["m1".to_string()]));
    assert_eq!(
        parsed_partial.rejected_items,
        vec![("m2".to_string(), "OWNER_MISMATCH".to_string())]
    );
    assert!(!parse_zalo_push_ack_response(r#"{"ok":false}"#).ok);
    let legacy = parse_zalo_push_ack_response(r#"{"ok":true}"#);
    assert!(legacy.ok);
    assert_eq!(legacy.acked_msg_ids, None);

    // 3. Partial ACK removes confirmed, quarantines rejected, and requeues unconfirmed
    let scope = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888099").unwrap();
    let mut q = DurableZaloPushQueue::open_scoped(None, scope);
    q.enqueue_messages(
        vec![
            sample_push_msg("t1", "m1", None, "Valid 1"),
            sample_push_msg("t1", "m2", None, "Bad owner"),
            sample_push_msg("t1", "m3", None, "Unconfirmed"),
        ],
        None,
    );
    let batch = q.take_next_batch(now_epoch_ms(), 10, None).expect("batch");
    assert_eq!(batch.messages.len(), 3);
    let report = q.ack_in_flight_partial(
        3,
        Some(&["m1".to_string()]),
        &[("m2".to_string(), "OWNER_MISMATCH".to_string())],
        now_epoch_ms(),
    );
    assert_eq!(report.acked, 1);
    assert_eq!(report.quarantined, 1);
    assert_eq!(report.requeued, 1);
    assert_eq!(q.pending_count(), 1, "unconfirmed m3 must stay pending");
    assert_eq!(q.quarantined_count(), 1, "rejected m2 must be quarantined");

    // 4. Four distinct Vietnamese notification states in CitiLapDeskPanel
    let tmp = TempDir::new().expect("tempdir");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_states");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("states_q"));
    let _cmd_rx = harness.attach_mock_cmd_channel();
    harness.set_connected_and_bootstrap(true, true);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888099".into(),
        ..Default::default()
    });
    let msg = sample_push_msg("t1", "m_s1", None, "State test");

    // (a) Chờ đồng bộ (ScheduledRetry -> notice, not error)
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888099".into(),
            messages: vec![msg.clone()],
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    );
    let (banner_retry, is_err_retry) = harness.status_banner_for_test();
    assert!(!is_err_retry, "ScheduledRetry should be a non-error notice");
    assert!(banner_retry.contains("Đang chờ đồng bộ"), "got: {banner_retry}");

    // (b) Cần đăng nhập (PausedForAuth -> error)
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888099".into(),
            messages: vec![msg.clone()],
            retryable: true,
            status_code: Some(401),
            error_code: Some("HTTP_401".into()),
        },
    );
    let (banner_auth, is_err_auth) = harness.status_banner_for_test();
    assert!(is_err_auth);
    assert!(banner_auth.contains("Cần đăng nhập"), "got: {banner_auth}");

    // (c) Dữ liệu sai (QuarantinedInvalid -> error)
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888099".into(),
            messages: vec![msg],
            retryable: false,
            status_code: Some(422),
            error_code: Some("HTTP_422".into()),
        },
    );
    let (banner_bad, is_err_bad) = harness.status_banner_for_test();
    assert!(is_err_bad);
    assert!(banner_bad.contains("Dữ liệu đồng bộ Zalo không hợp lệ"), "got: {banner_bad}");

    // (d) Lỗi đã phục hồi (ZaloEventsPushed clears error & sets recovery notice)
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888099".into(),
            count: 1,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        },
    );
    let (banner_ok, is_err_ok) = harness.status_banner_for_test();
    assert!(!is_err_ok, "Recovery must clear error flag");
    assert!(banner_ok.contains("Đã phục hồi đồng bộ"), "got: {banner_ok}");
}

#[test]
fn p01_review_h1_h2_m3_fail_closed_ack_partial_backoff_and_banner_isolation() {
    use zalo_rust::citilap_bridge::parse_zalo_push_ack_response;

    // H1: parse_zalo_push_ack_response fails closed on empty body, {}, HTML 200, or ok=false
    for bad_body in ["", "   ", "{}", "<html><body>200 OK</body></html>", r#"{"ok":false}"#, r#"{"ok":"true"}"#] {
        let parsed = parse_zalo_push_ack_response(bad_body);
        assert!(
            !parsed.ok,
            "H1 fail-closed: expected ok=false for body={bad_body:?}, got {parsed:?}"
        );
    }
    assert!(parse_zalo_push_ack_response(r#"{"ok":true}"#).ok);

    // H1: HTTP_BODY_READ_ERROR keeps in-flight item durably preserved (never deletes InFlight)
    let scope_h1 = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888101").unwrap();
    let mut q_h1 = DurableZaloPushQueue::open_scoped(None, scope_h1);
    q_h1.enqueue_messages(vec![sample_push_msg("t1", "m_h1", None, "Keep me")], None);
    let b_h1 = q_h1.take_next_batch(now_epoch_ms(), 10, None).expect("batch");
    assert_eq!(q_h1.in_flight_count(), 1);
    let out_h1 = q_h1.handle_batch_failure(
        now_epoch_ms(),
        true,
        Some(200),
        "HTTP_BODY_READ_ERROR",
        &b_h1.messages,
        None,
    );
    assert!(matches!(out_h1, ZaloPushFailureOutcome::ScheduledRetry { .. }));
    assert_eq!(q_h1.total_unacked_count(), 1, "HTTP_BODY_READ_ERROR must preserve unacked item");
    assert_eq!(q_h1.acked_count(), 0);

    // H2: Partial ACK with unconfirmed msg_id applies bounded backoff and exhausts at MAX_ZALO_PUSH_RETRY_ATTEMPTS
    let scope_h2 = ZaloPushQueueScope::from_validated("http://127.0.0.1:8080", "888102").unwrap();
    let mut q_h2 = DurableZaloPushQueue::open_scoped(None, scope_h2);
    q_h2.enqueue_messages(vec![sample_push_msg("t1", "m_unconf", None, "Missing from acked")], None);
    let mut t_ms = now_epoch_ms();
    for expected_attempt in 1..=MAX_ZALO_PUSH_RETRY_ATTEMPTS {
        let b = q_h2.take_next_batch(t_ms, 10, None).expect("ready batch");
        assert_eq!(b.messages.len(), 1);
        let rep = q_h2.ack_in_flight_partial(1, Some(&[]), &[], t_ms);
        assert_eq!(rep.requeued, 1);
        assert!(!rep.retry_budget_exhausted);
        let delay = rep.next_retry_delay_secs.expect("must schedule backoff delay");
        assert!((1.0..=60.0).contains(&delay));
        assert_eq!(q_h2.consecutive_retry_attempts(), expected_attempt);
        assert!(
            q_h2.take_next_batch(t_ms + 500, 10, None).is_none(),
            "requeued item must not be immediately re-taken at 0ms"
        );
        t_ms += (delay * 1000.0).ceil() as i64 + 1;
    }
    let last_b = q_h2.take_next_batch(t_ms, 10, None).expect("final attempt");
    assert_eq!(last_b.messages.len(), 1);
    let final_rep = q_h2.ack_in_flight_partial(1, Some(&[]), &[], t_ms);
    assert_eq!(final_rep.requeued, 1);
    assert!(final_rep.retry_budget_exhausted);
    assert!(q_h2.is_retry_exhausted());
    assert!(q_h2.take_next_batch(t_ms + 120_000, 10, None).is_none());

    // H2 (GUI) + M3 (Banner isolation):
    let tmp = TempDir::new().expect("tempdir");
    let ctx = egui::Context::default();
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), Vec::new());
    harness.set_api_token("tok_h2_m3");
    harness.set_zalo_push_queue_root_for_test(tmp.path().join("h2_m3_q"));
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.set_connected_and_bootstrap(true, true);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888103".into(),
        ..Default::default()
    });
    while cmd_rx.try_recv().is_ok() {}

    // H2 GUI: Partial ACK with requeued > 0 schedules retry timer and does NOT flush immediately
    let thread = Thread {
        id: "t_h2".into(),
        name: "Khach H2".into(),
        messages: vec![ChatMessage {
            id: "m_h2_1".into(),
            ts: 1_735_689_600_000,
            text: "Partial ack test".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let hidden = HashSet::new();
    harness.push_live_zalo_for_test(&ctx, "888103", &[thread], &[], &hidden);
    while cmd_rx.try_recv().is_ok() {}
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888103".into(),
            count: 1,
            acked_msg_ids: Some(Vec::new()),
            rejected_items: Vec::new(),
        },
    );
    assert!(
        harness.next_zalo_push_retry_at_for_test().is_some(),
        "requeued partial ACK must set retry timer"
    );
    while let Ok(cmd) = cmd_rx.try_recv() {
        assert!(
            !matches!(cmd, DeskCmd::PushZaloEvents { .. }),
            "requeued partial ACK must NOT immediately flush in a 0ms loop: {cmd:?}"
        );
    }

    // M3: Push 503 -> Sale encounters unrelated send error -> push recovers -> Sale error must remain intact!
    let msg_m3 = sample_push_msg("t_m3", "m_m3_1", None, "M3 test");
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushFailed {
            uin: "888103".into(),
            messages: vec![msg_m3],
            retryable: true,
            status_code: Some(503),
            error_code: Some("HTTP_5XX".into()),
        },
    );
    harness.set_error_for_test("Không gửi được tin nhắn cho khách do mất kết nối.");
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloEventsPushed {
            uin: "888103".into(),
            count: 1,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        },
    );
    let (banner_after, is_err_after) = harness.status_banner_for_test();
    assert!(is_err_after, "unrelated Sale error flag must NOT be cleared by push recovery");
    assert_eq!(
        banner_after, "Không gửi được tin nhắn cho khách do mất kết nối.",
        "push recovery must NOT overwrite unrelated Sale error banner"
    );
}

#[test]
fn desk84_push_ensure_and_sqlite_hydrate_propagate_valid_album_layout_only() {
    use zalo_rust::chat::MediaGroupLayout;
    use zalo_rust::citilap_bridge::{build_zalo_push_message, collect_recent_zalo_ensure_messages};
    use zalo_rust::zalo_push_queue::hydrate_zalo_push_message_from_native_db;

    let valid = MediaGroupLayout {
        id: "1796926849554".into(),
        index: 1,
        total: 4,
    };
    let invalids = [
        MediaGroupLayout { id: "0".into(), index: 0, total: 2 },
        MediaGroupLayout { id: "ok_id".into(), index: 0, total: 1 },
        MediaGroupLayout { id: "ok_id".into(), index: 2, total: 2 },
    ];
    let mk_msg = |id: &str, group: Option<MediaGroupLayout>| ChatMessage {
        id: id.into(),
        sender: "Mai".into(),
        text: "[Hình ảnh]".into(),
        ts: 1_735_689_600_000,
        kind: MessageKind::Photo,
        media_group: group,
        ..Default::default()
    };
    let mut thread = Thread {
        id: "777840".into(),
        name: "CitiGroup 84".into(),
        is_group: true,
        ..Default::default()
    };
    let m_ok = mk_msg("m_ok", Some(valid.clone()));
    let pushed_ok = build_zalo_push_message("888840", &thread, &m_ok).expect("valid push");
    assert_eq!(
        pushed_ok.media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref()),
        Some(&valid)
    );
    let ser = serde_json::to_value(&pushed_ok).expect("serialize push");
    assert_eq!(ser["mediaMetadata"]["album_layout"]["id"], "1796926849554");
    let rt_snake: DeskZaloPushMessage = serde_json::from_value(serde_json::json!({
        "threadId": "777840",
        "msgId": "m_snake",
        "media_metadata": {"album_layout": {"id": "snake_84", "index": 0, "total": 2}}
    }))
    .expect("deserialize snake_case alias");
    assert_eq!(
        rt_snake.media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref()).map(|g| g.id.as_str()),
        Some("snake_84")
    );

    thread.messages.push(m_ok);
    for (idx, bad) in invalids.iter().enumerate() {
        let m_bad = mk_msg(&format!("m_bad_{idx}"), Some(bad.clone()));
        let pushed_bad = build_zalo_push_message("888840", &thread, &m_bad).expect("bad push");
        assert!(pushed_bad.media_metadata.is_none(), "invalid layout must be dropped: {bad:?}");
        thread.messages.push(m_bad);
    }
    let ensured = collect_recent_zalo_ensure_messages("888840", &thread, 10);
    let ens_by: std::collections::HashMap<_, _> =
        ensured.iter().map(|m| (m.msg_id.as_str(), m)).collect();
    assert_eq!(
        ens_by["m_ok"].media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref()),
        Some(&valid)
    );
    for idx in 0..invalids.len() {
        assert!(ens_by[format!("m_bad_{idx}").as_str()].media_metadata.is_none());
    }

    let tmp = TempDir::new().expect("tempdir");
    let db_path = tmp.path().join("native84.db");
    {
        let _store = MessageStore::open(db_path.to_str().unwrap()).expect("open native db");
        let conn = rusqlite::Connection::open(&db_path).expect("open sqlite");
        conn.execute(
            "INSERT INTO threads (thread_id, name, is_group, last_ts) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params!["777840", "CitiGroup 84", 1i64, 1_735_689_600_000i64],
        )
        .expect("insert thread");
        for (mid, raw) in [
            ("h_ok", r#"{"media_group":{"id":"1796926849554","index":1,"total":4}}"#),
            ("h_zero", r#"{"media_group":{"id":"0","index":0,"total":2}}"#),
            ("h_one", r#"{"media_group":{"id":"ok_id","index":0,"total":1}}"#),
            ("h_oob", r#"{"media_group":{"id":"ok_id","index":2,"total":2}}"#),
        ] {
            conn.execute(
                "INSERT INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    mid, "777840", "555840", "Mai", "[Hình ảnh]", "chat.photo",
                    1_735_689_600_000i64, 0i64, raw,
                ],
            )
            .expect("insert msg");
        }
    }
    let h_ok = hydrate_zalo_push_message_from_native_db(&db_path, "888840", "777840", "h_ok")
        .expect("hydrate valid");
    assert_eq!(
        h_ok.media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref()),
        Some(&valid)
    );
    for bad_mid in ["h_zero", "h_one", "h_oob"] {
        let h_bad = hydrate_zalo_push_message_from_native_db(&db_path, "888840", "777840", bad_mid)
            .expect("hydrate bad");
        assert!(h_bad.media_metadata.is_none(), "invalid hydrated layout must be dropped: {bad_mid}");
    }
}
