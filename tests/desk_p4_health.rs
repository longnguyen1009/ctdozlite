//! Offline P4 Desk health DTO, quote+media guard, and Vietnamese health panel UI tests.

use eframe::egui;
use serde_json::json;
use zalo_rust::citilap_bridge::{
    DeskBootstrap, DeskCapabilities, DeskConnectionHealth, DeskDeliveryReceipts,
    DeskHealthResponse, DeskMessage, DeskProviderHealth, DeskQueueMetrics, DeskSafetyState,
    DeskSendBlockReason, DeskSseMetrics, DeskThread, DeskThreadDetailResponse,
    MessagesLoadedEffect,
};
use zalo_rust::gui::render_desk_health_for_test;

#[test]
fn p4_health_dto_deserializes_full_and_null_safe_payloads() {
    let full_json = json!({
        "ok": true,
        "generated_at": "2026-12-21T16:00:00+00:00",
        "stop_all": false,
        "latest_seq": 42,
        "sse": {
            "active_subscribers": 2,
            "active_realtime_subscribers": 1,
            "reconnect_count": 3,
            "resync_count": 2,
            "overflow_count": 1
        },
        "queue": {
            "depth": 5,
            "pending_count": 2,
            "leased_count": 1,
            "sending_count": 2,
            "oldest_queue_age_seconds": 125,
            "uncertain_count": 1,
            "quarantined_count": 1,
            "unattributed_queue_depth": 1,
            "unattributed_uncertain_count": 0
        },
        "delivery_receipts": {
            "window_hours": 24,
            "queued": 2,
            "sending": 1,
            "sent": 8,
            "failed": 1,
            "uncertain": 1,
            "sent_with_receipt": 7,
            "receipt_rate": 0.7
        },
        "providers": [
            {
                "provider": "meta_page",
                "connections_total": 2,
                "connections_enabled": 2,
                "connections_ok": 1,
                "connections_writable": 1,
                "max_sync_lag_seconds": 65,
                "p50_ms": 48,
                "p95_ms": 95,
                "queue_depth": 2,
                "oldest_queue_age_seconds": 90,
                "uncertain_count": 1,
                "receipt_rate": 0.75,
                "dedup_rate": 0.25
            }
        ],
        "connections": [
            {
                "id": "conn_meta_1",
                "provider": "meta_page",
                "label": "Fanpage Chính",
                "status": "CONNECTED",
                "state": "OK",
                "perm_level": "safe",
                "effective_writable": true,
                "last_success_at": "2026-12-21T15:59:00+00:00",
                "sync_lag_seconds": 60,
                "cursor": "sha256:0123456789abcdef",
                "last_error_code": null,
                "p50_ms": 40,
                "p95_ms": 80,
                "queue_depth": 2,
                "oldest_queue_age_seconds": 90,
                "uncertain_count": 0,
                "receipt_rate": 0.8,
                "dedup_rate": 0.2
            }
        ]
    });
    let parsed: DeskHealthResponse =
        serde_json::from_value(full_json).expect("full health deserializes");
    assert!(parsed.ok);
    assert!(!parsed.stop_all);
    assert_eq!(parsed.latest_seq, 42);
    assert_eq!(parsed.sse.reconnect_count, 3);
    assert_eq!(parsed.sse.resync_count, 2);
    assert_eq!(parsed.sse.overflow_count, 1);
    assert_eq!(parsed.queue.depth, 5);
    assert_eq!(parsed.queue.uncertain_count, 1);
    assert_eq!(parsed.queue.quarantined_count, 1);
    assert_eq!(parsed.delivery_receipts.window_hours, 24);
    assert_eq!(parsed.delivery_receipts.receipt_rate, Some(0.7));
    assert_eq!(parsed.providers.len(), 1);
    assert_eq!(parsed.providers[0].provider, "meta_page");
    assert_eq!(parsed.providers[0].dedup_rate, Some(0.25));
    assert_eq!(parsed.connections.len(), 1);
    assert_eq!(parsed.connections[0].cursor.as_deref(), Some("sha256:0123456789abcdef"));
    assert_eq!(parsed.connections[0].last_error_code, None);
    assert!(parsed.connections[0].effective_writable);

    let partial_health: DeskHealthResponse = serde_json::from_value(json!({
        "ok": true,
        "sse": null,
        "queue": { "oldest_queue_age_seconds": null },
        "delivery_receipts": { "receipt_rate": null },
        "providers": null,
        "connections": [
            {
                "id": "conn_ro",
                "effective_writable": null,
                "cursor": null,
                "last_error_code": null,
                "receipt_rate": null,
                "dedup_rate": null
            }
        ]
    }))
    .expect("partial null-safe health deserializes");
    assert!(partial_health.providers.is_empty());
    assert!(!partial_health.connections[0].effective_writable);
    assert_eq!(partial_health.connections[0].cursor, None);
    assert_eq!(partial_health.connections[0].receipt_rate, None);
    assert_eq!(partial_health.connections[0].dedup_rate, None);
    assert_eq!(partial_health.delivery_receipts.receipt_rate, None);

    let boot_missing: DeskBootstrap = serde_json::from_value(json!({
        "ok": true,
        "connections": null
    }))
    .expect("bootstrap with null connections deserializes");
    assert!(boot_missing.connections.is_empty());

    let boot_full: DeskBootstrap = serde_json::from_value(json!({
        "ok": true,
        "connections": [
            {
                "id": "conn_1",
                "connector_type": "meta_page",
                "label": "Page 1",
                "account_id": "acc_1",
                "external_id": "pg_1",
                "perm_level": "safe",
                "enabled": true,
                "status": "CONNECTED"
            }
        ]
    }))
    .expect("bootstrap with connections deserializes");
    assert_eq!(boot_full.connections.len(), 1);
    assert_eq!(boot_full.connections[0].connector_type, "meta_page");
    assert!(boot_full.connections[0].enabled);
}

#[test]
fn quote_with_media_is_blocked_client_side() {
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: false,
        ..Default::default()
    });
    let seq = state.select_thread("conv_qm".to_string());
    let detail = DeskThreadDetailResponse {
        ok: true,
        conversation: DeskThread {
            id: "conv_qm".to_string(),
            channel_type: "ZALO".to_string(),
            handoff_state: "HUMAN_ACTIVE".to_string(),
            capabilities: DeskCapabilities {
                send_text: true,
                send_media: true,
                quote: true,
                ..Default::default()
            },
            ..Default::default()
        },
        messages: vec![DeskMessage {
            id: "m_q".to_string(),
            external_msg_id: "123456".to_string(),
            can_quote: true,
            content_kind: "TEXT".to_string(),
            content_text: "Gia bao nhieu?".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded(seq, detail),
        MessagesLoadedEffect::Applied { .. }
    ));

    let draft = state.draft_mut("conv_qm");
    draft.text = "Da 14.5tr a".to_string();
    draft.reply_to_id = "m_q".to_string();
    draft.media_asset_ids = vec!["ast_1".to_string()];

    assert_eq!(
        state.check_send_message("conv_qm"),
        Err(DeskSendBlockReason::QuoteWithMediaUnsupported)
    );
    assert!(
        DeskSendBlockReason::QuoteWithMediaUnsupported
            .vietnamese_message()
            .contains("văn bản")
    );
}

#[test]
fn health_panel_renders_vietnamese_metrics_at_mobile_and_desktop_widths() {
    let health = DeskHealthResponse {
        ok: true,
        generated_at: "2026-12-21T16:00:00+00:00".to_string(),
        stop_all: false,
        latest_seq: 99,
        sse: DeskSseMetrics {
            active_subscribers: 2,
            active_realtime_subscribers: 1,
            reconnect_count: 4,
            resync_count: 3,
            overflow_count: 1,
        },
        queue: DeskQueueMetrics {
            depth: 6,
            pending_count: 3,
            leased_count: 1,
            sending_count: 2,
            oldest_queue_age_seconds: Some(125),
            uncertain_count: 2,
            quarantined_count: 1,
            unattributed_queue_depth: 1,
            unattributed_uncertain_count: 0,
        },
        delivery_receipts: DeskDeliveryReceipts {
            window_hours: 24,
            queued: 3,
            sending: 2,
            sent: 10,
            failed: 1,
            uncertain: 2,
            sent_with_receipt: 8,
            receipt_rate: Some(0.8),
        },
        providers: vec![DeskProviderHealth {
            provider: "meta_page".to_string(),
            connections_total: 2,
            connections_enabled: 2,
            connections_ok: 1,
            connections_writable: 1,
            max_sync_lag_seconds: Some(75),
            p50_ms: Some(42),
            p95_ms: Some(110),
            queue_depth: 3,
            oldest_queue_age_seconds: Some(125),
            uncertain_count: 1,
            receipt_rate: Some(0.8),
            dedup_rate: Some(0.25),
        }],
        connections: vec![
            DeskConnectionHealth {
                id: "c_meta".to_string(),
                provider: "meta_page".to_string(),
                label: "Fanpage Chính".to_string(),
                status: "CONNECTED".to_string(),
                state: "OK".to_string(),
                perm_level: "safe".to_string(),
                effective_writable: true,
                last_success_at: Some("2026-12-21T15:59:00+00:00".to_string()),
                sync_lag_seconds: Some(12),
                cursor: Some("sha256:abcdef0123456789".to_string()),
                last_error_code: None,
                p50_ms: Some(42),
                p95_ms: Some(110),
                queue_depth: 3,
                oldest_queue_age_seconds: Some(125),
                uncertain_count: 0,
                receipt_rate: Some(0.8),
                dedup_rate: Some(0.25),
            },
            DeskConnectionHealth {
                id: "c_tt".to_string(),
                provider: "tiktok_business".to_string(),
                label: "TikTok Shop".to_string(),
                status: "ERROR".to_string(),
                state: "ERROR".to_string(),
                perm_level: "readonly".to_string(),
                effective_writable: false,
                last_success_at: None,
                sync_lag_seconds: Some(75),
                cursor: None,
                last_error_code: Some("AUTH_ERROR".to_string()),
                p50_ms: None,
                p95_ms: None,
                queue_depth: 0,
                oldest_queue_age_seconds: None,
                uncertain_count: 1,
                receipt_rate: None,
                dedup_rate: None,
            },
        ],
    };

    for width in [480.0_f32, 1280.0_f32] {
        let ctx = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0));
        // The second connection can be below the fold. Exercise the actual scroll area.
        let mut all_text = String::new();
        for frame in 0..12 {
            let mut events = vec![egui::Event::PointerMoved(egui::pos2(240.0, 460.0))];
            if (2..8).contains(&frame) {
                events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: Default::default(),
                });
            }
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut safety = DeskSafetyState::new();
                    safety.connected = true;
                    safety.bootstrap_loaded = true;
                    render_desk_health_for_test(ui.ctx(), health.clone(), safety);
                },
            );
            output.textures_delta.clear();
            if frame > 0 {
                for clipped in &output.shapes {
                    if let egui::Shape::Text(t) = &clipped.shape {
                        all_text.push_str(t.galley.text());
                        all_text.push('\n');
                    }
                }
            }
        }

        for expected in [
            "Trạng thái kênh & Hàng đợi",
            "Hoạt động bình thường",
            "Tổng hợp theo nhà cung cấp",
            "Chi tiết kết nối",
            "Fanpage Chính",
            "Có thể gửi",
            "Chỉ đọc / Khóa",
            "sha256:abcdef0123456789",
            "AUTH_ERROR",
            "12s",
            "1m15s",
            "2m5s",
            "80.0%",
            "25.0%",
        ] {
            assert!(
                all_text.contains(expected),
                "width={width} missing '{expected}' in rendered health window:\n{all_text}"
            );
        }
    }
}
