use std::time::{SystemTime, UNIX_EPOCH};

use zalo_rust::citilap_bridge::{
    check_colleague_composer_soft_lock, classify_zalo_relay_send_outcome,
    format_colleague_typing_banner, is_safe_bridge_media_relative_path,
    parse_zalo_relay_leased_json, resolve_image_fetch_target, should_use_zalo_relay_mode,
    DeskAssignmentInfo, DeskAttachment, DeskBootstrap, DeskCurrentUser, DeskImageFetchTarget,
    DeskLocalCacheStore, DeskMessage, DeskPresenceEntry, DeskThread,
    DESK_CACHED_THREAD_MAX_MESSAGES,
};

fn unique_temp_dir(prefix: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()))
}

#[test]
fn allows_thumb_and_original_variant_on_desk_media_bytes() {
    assert!(is_safe_bridge_media_relative_path(
        "/api/desk/v1/media/med_abc123/bytes"
    ));
    assert!(is_safe_bridge_media_relative_path(
        "/api/desk/v1/media/med_abc123/bytes?variant=thumb"
    ));
    assert!(is_safe_bridge_media_relative_path(
        "/api/desk/v1/media/med_abc123/bytes?variant=original"
    ));
    assert!(!is_safe_bridge_media_relative_path(
        "/api/desk/v1/media/med_abc123/bytes?variant=evil"
    ));
    assert!(!is_safe_bridge_media_relative_path(
        "/api/desk/v1/media/../etc/passwd/bytes?variant=thumb"
    ));
    assert!(!is_safe_bridge_media_relative_path(
        "/api/media/files/foo.png?variant=thumb"
    ));

    let target = resolve_image_fetch_target(
        "https://desk-lan.citilap.vn",
        "/api/desk/v1/media/med_abc123/bytes?variant=thumb",
    );
    assert!(matches!(
        target,
        Ok(DeskImageFetchTarget::BridgeRelative { full_url })
        if full_url == "https://desk-lan.citilap.vn/api/desk/v1/media/med_abc123/bytes?variant=thumb"
    ));

    let att = DeskAttachment {
        url: "/api/media/files/med_abc123".to_string(),
        desk_url: "/api/desk/v1/media/med_abc123/bytes".to_string(),
        thumb_url: "/api/desk/v1/media/med_abc123/bytes?variant=thumb".to_string(),
        ..Default::default()
    };
    assert_eq!(
        att.preferred_thumb_url(),
        "/api/desk/v1/media/med_abc123/bytes?variant=thumb"
    );
}

#[test]
fn sync_snapshot_round_trips_and_isolates_origin() {
    let dir = unique_temp_dir("citilap_snap_test");
    let store = DeskLocalCacheStore::new(dir.clone());
    let thread = DeskThread {
        id: "conv_1".to_string(),
        customer_name: "Khách Test".to_string(),
        channel_type: "FANPAGE".to_string(),
        ..Default::default()
    };
    assert!(store
        .save_sync_snapshot("https://desk-a.citilap.vn", 42, &[thread])
        .is_ok());

    let loaded = store.load_sync_snapshot("https://desk-a.citilap.vn");
    assert!(loaded.is_some());
    if let Some(snap) = loaded {
        assert_eq!(snap.last_cursor, 42);
        assert_eq!(snap.threads.len(), 1);
        assert_eq!(snap.threads[0].id, "conv_1");
    }

    assert!(store
        .load_sync_snapshot("https://desk-other.citilap.vn")
        .is_none());

    store.clear_sync_snapshot();
    assert!(store
        .load_sync_snapshot("https://desk-a.citilap.vn")
        .is_none());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn disk_media_cache_hits_and_evicts_over_limit() {
    let dir = unique_temp_dir("citilap_media_cache_test");
    let store = DeskLocalCacheStore::with_limits(dir.clone(), 2, 1024);

    store.put_media_blob(
        "https://desk-a.citilap.vn",
        "/api/desk/v1/media/m1/bytes?variant=thumb",
        b"blob1",
    );
    store.put_media_blob(
        "https://desk-a.citilap.vn",
        "/api/desk/v1/media/m2/bytes?variant=thumb",
        b"blob2",
    );
    store.put_media_blob(
        "https://desk-a.citilap.vn",
        "/api/desk/v1/media/m3/bytes?variant=thumb",
        b"blob3",
    );

    assert_eq!(
        store
            .get_media_blob(
                "https://desk-a.citilap.vn",
                "/api/desk/v1/media/m3/bytes?variant=thumb"
            )
            .as_deref(),
        Some(b"blob3".as_slice())
    );
    assert!(store
        .get_media_blob(
            "https://desk-other.citilap.vn",
            "/api/desk/v1/media/m3/bytes?variant=thumb"
        )
        .is_none());

    let count = std::fs::read_dir(dir.join("media_blobs"))
        .map(|it| it.flatten().count())
        .unwrap_or(999);
    assert!(count <= 2);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn deserializes_phase2_user_presence_assignment_and_typing_banner() {
    let raw = r#"{
        "ok": true,
        "current_user": {
            "user_id": "usr_minh",
            "username": "sale_minh",
            "display_name": "Sale Minh",
            "role": "SALE",
            "availability_status": "ONLINE"
        }
    }"#;
    let boot: DeskBootstrap = serde_json::from_str(raw).unwrap_or_default();
    assert!(boot.ok);
    assert_eq!(
        boot.current_user.as_ref().map(|u| u.display_name.as_str()),
        Some("Sale Minh")
    );

    let entries = vec![
        DeskPresenceEntry {
            user_id: "usr_minh".to_string(),
            display_name: "Sale Minh".to_string(),
            state: "typing".to_string(),
            updated_at: String::new(),
        },
        DeskPresenceEntry {
            user_id: "usr_lan".to_string(),
            display_name: "Sale Lan".to_string(),
            state: "typing".to_string(),
            updated_at: String::new(),
        },
    ];
    assert_eq!(
        format_colleague_typing_banner(&entries, "usr_minh").as_deref(),
        Some("Đồng nghiệp Sale Lan đang gõ...")
    );
    assert_eq!(
        format_colleague_typing_banner(&entries[..1], "usr_minh"),
        None
    );
}

#[test]
fn apply_sync_event_updates_presence_and_assignment_without_polluting_cursor() {
    use zalo_rust::citilap_bridge::{DeskSafetyState, DeskSyncEvent};

    let mut safety = DeskSafetyState::new();
    let mut threads = vec![DeskThread {
        id: "conv_p".to_string(),
        customer_name: "Khách P".to_string(),
        handoff_state: "WAITING_HUMAN".to_string(),
        handoff_version: Some(1),
        ..Default::default()
    }];
    safety.active_conv = Some(threads[0].clone());

    let pres_ev = DeskSyncEvent {
        cursor: 0,
        event_type: "presence.updated".to_string(),
        conversation_id: "conv_p".to_string(),
        data: serde_json::json!({
            "conversation_id": "conv_p",
            "active_presence": [
                {
                    "user_id": "usr_lan",
                    "display_name": "Sale Lan",
                    "state": "typing",
                    "updated_at": ""
                }
            ]
        }),
        ..Default::default()
    };
    let eff = safety.apply_sync_event(&pres_ev, &mut threads);
    assert!(eff.applied);
    assert!(!eff.refresh_threads);
    assert_eq!(safety.sync_cursor(), None);
    assert_eq!(threads[0].presence.len(), 1);
    assert_eq!(threads[0].presence[0].display_name, "Sale Lan");

    let asgn_ev = DeskSyncEvent {
        cursor: 12,
        event_type: "thread.updated".to_string(),
        conversation_id: "conv_p".to_string(),
        data: serde_json::json!({
            "handoff_state": "HUMAN_ACTIVE",
            "handoff_version": 2,
            "assigned_user_id": "usr_lan",
            "assigned_display_name": "Sale Lan",
            "assignment_reason": "manual_takeover",
            "is_night_shift_queued": false
        }),
        ..Default::default()
    };
    let eff2 = safety.apply_sync_event(&asgn_ev, &mut threads);
    assert!(eff2.applied);
    assert_eq!(safety.sync_cursor(), Some(12));
    assert_eq!(threads[0].handoff_state, "HUMAN_ACTIVE");
    assert_eq!(
        threads[0]
            .assignment
            .as_ref()
            .map(|a| a.assigned_display_name.as_str()),
        Some("Sale Lan")
    );
}

#[test]
fn colleague_composer_soft_lock_blocks_typing_and_other_sale_owner() {
    let sale_minh = DeskCurrentUser {
        user_id: "usr_minh".to_string(),
        username: "sale_minh".to_string(),
        display_name: "Sale Minh".to_string(),
        role: "SALE".to_string(),
        is_master_token: false,
        availability_status: "ONLINE".to_string(),
        ..Default::default()
    };
    let master = DeskCurrentUser {
        user_id: "usr_master_owner".to_string(),
        role: "OWNER".to_string(),
        is_master_token: true,
        ..Default::default()
    };

    let mut conv = DeskThread {
        id: "conv_lock".to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        presence: vec![DeskPresenceEntry {
            user_id: "usr_lan".to_string(),
            display_name: "Sale Lan".to_string(),
            state: "typing".to_string(),
            updated_at: String::new(),
        }],
        ..Default::default()
    };
    assert_eq!(
        check_colleague_composer_soft_lock(&conv, Some(&sale_minh)).as_deref(),
        Some("Đồng nghiệp Sale Lan đang gõ — bấm Tiếp quản để mở khóa gửi.")
    );
    assert_eq!(check_colleague_composer_soft_lock(&conv, Some(&master)), None);

    conv.presence.clear();
    conv.assignment = Some(DeskAssignmentInfo {
        assigned_user_id: "usr_lan".to_string(),
        assigned_display_name: "Sale Lan".to_string(),
        ..Default::default()
    });
    assert_eq!(
        check_colleague_composer_soft_lock(&conv, Some(&sale_minh)).as_deref(),
        Some("Hội thoại đang do Sale Lan phụ trách — bấm Tiếp quản để gửi.")
    );

    conv.assignment = Some(DeskAssignmentInfo {
        assigned_user_id: "usr_minh".to_string(),
        assigned_display_name: "Sale Minh".to_string(),
        ..Default::default()
    });
    assert_eq!(check_colleague_composer_soft_lock(&conv, Some(&sale_minh)), None);
}

#[test]
fn thread_messages_disk_cache_caps_tail_isolates_origin_and_clears_with_snapshot() {
    let dir = unique_temp_dir("citilap_thread_msgs_cache_test");
    let store = DeskLocalCacheStore::new(dir.clone());
    let conv = DeskThread {
        id: "conv_msg_cache".to_string(),
        customer_name: "Khách Cache".to_string(),
        ..Default::default()
    };
    let msgs: Vec<DeskMessage> = (0..(DESK_CACHED_THREAD_MAX_MESSAGES + 15))
        .map(|idx| DeskMessage {
            id: format!("m_{idx}"),
            content_text: format!("Tin {idx}"),
            ..Default::default()
        })
        .collect();

    assert!(store
        .save_thread_messages("https://desk-a.citilap.vn", &conv, &msgs)
        .is_ok());
    let loaded = store.load_thread_messages("https://desk-a.citilap.vn", "conv_msg_cache");
    assert!(loaded.is_some());
    if let Some(snap) = loaded {
        assert_eq!(snap.messages.len(), DESK_CACHED_THREAD_MAX_MESSAGES);
        assert_eq!(snap.messages[0].id, "m_15");
        assert_eq!(
            snap.messages.last().map(|m| m.id.as_str()),
            Some("m_94")
        );
    }

    assert!(store
        .load_thread_messages("https://desk-other.citilap.vn", "conv_msg_cache")
        .is_none());

    store.clear_sync_snapshot();
    assert!(store
        .load_thread_messages("https://desk-a.citilap.vn", "conv_msg_cache")
        .is_none());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn zalo_relay_helpers_enforce_remote_mode_payload_validation_and_uncertain_safety() {
    assert!(!should_use_zalo_relay_mode("http://127.0.0.1:8080"));
    assert!(!should_use_zalo_relay_mode("http://localhost:8080"));
    assert!(should_use_zalo_relay_mode("https://desk-lan.citilap.vn"));
    assert!(!should_use_zalo_relay_mode("javascript:alert(1)"));

    assert_eq!(
        classify_zalo_relay_send_outcome(Some("ZALO_SESSION_MISMATCH"), false, None, None),
        ("FAILED", String::new(), "ZALO_SESSION_MISMATCH".to_string())
    );
    assert_eq!(
        classify_zalo_relay_send_outcome(None, true, Some("zl_123456"), None),
        ("SUCCEEDED", "zl_123456".to_string(), String::new())
    );
    assert_eq!(
        classify_zalo_relay_send_outcome(None, true, None, Some("timeout")),
        ("UNCERTAIN", String::new(), "timeout".to_string())
    );
    assert_eq!(
        classify_zalo_relay_send_outcome(None, true, Some("   "), None),
        ("UNCERTAIN", String::new(), "ZALO_RELAY_UNCONFIRMED".to_string())
    );
    assert_eq!(
        classify_zalo_relay_send_outcome(Some("pre_err_ignored_after_net"), true, None, Some("socket_drop")),
        ("UNCERTAIN", String::new(), "socket_drop".to_string())
    );

    assert!(parse_zalo_relay_leased_json(&serde_json::json!({ "ok": true, "leased": null })).is_none());
    assert!(parse_zalo_relay_leased_json(&serde_json::json!({
        "leased": {
            "task_id": "tsk_bad",
            "raw_thread_id": "12345",
            "task_lease_generation": 0,
            "account_lock_generation": 1
        }
    }))
    .is_none());

    let parsed = parse_zalo_relay_leased_json(&serde_json::json!({
        "ok": true,
        "leased": {
            "task_id": "tsk_ok_1",
            "conversation_id": "conv_1",
            "uin": "777888999",
            "raw_thread_id": "987654321",
            "is_group": false,
            "text": "Chào anh!",
            "task_lease_generation": 2,
            "account_lock_generation": 3,
            "attachments": [
                {
                    "desk_url": "/api/desk/v1/media/med_1/bytes",
                    "file_name": "spec.png",
                    "mime_type": "image/png"
                }
            ]
        }
    }));
    assert!(parsed.is_some());
    if let Some((task, atts)) = parsed {
        assert_eq!(task.task_id, "tsk_ok_1");
        assert_eq!(task.raw_thread_id, "987654321");
        assert_eq!(task.task_lease_generation, 2);
        assert_eq!(task.account_lock_generation, 3);
        assert_eq!(atts.len(), 1);
        assert_eq!(atts[0].preferred_fetch_url(), "/api/desk/v1/media/med_1/bytes");
    }
}

#[test]
fn reaction_lease_preserves_wire_ids_and_never_falls_back_to_text() {
    use serde_json::json;
    let mut lease = json!({"leased": {
        "uin": "123", "account_id": "acc_zalo_123", "is_group": true, "raw_thread_id": "777",
        "task_id": "react", "task_lease_generation": 1, "account_lock_generation": 2,
        "text": "", "attachments": [],
        "reaction": {"message_id": "9007199254740993", "client_id": "443322", "icon": "👍"}
    }});
    for icon in ["👍", "❤️", "😆", "😮", "😢", "😠", "clear"] {
        lease["leased"]["reaction"]["icon"] = json!(icon);
        let (mut task, files) = parse_zalo_relay_leased_json(&lease).expect("valid reaction");
        assert!(!task.reaction_ready());
        task.reaction_lease_started = Some(std::time::Instant::now());
        assert!(task.reaction_ready());
        task.reaction_lease_started = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(31));
        assert!(!task.reaction_ready());
        let action = task.reaction.expect("typed operation");
        assert_eq!(action.message_id, "9007199254740993");
        assert_eq!(action.client_id, "443322");
        assert_eq!(action.icon, icon);
        assert!(task.text.is_empty() && files.is_empty() && task.is_group);
    }
    for (path, value) in [
        ("/leased/reaction/message_id", json!(123)),
        ("/leased/reaction/client_id", json!("0")),
        ("/leased/reaction/client_id", json!("9007199254740993")),
        ("/leased/reaction/icon", json!("unknown")),
        ("/leased/text", json!("do not send")),
        ("/leased/account_id", json!("acc_zalo_456")),
        ("/leased/attachments", json!([{}])),
        ("/leased/raw_thread_id", json!("wrong")),
        ("/leased/is_group", json!(null)),
    ] {
        let mut bad = lease.clone();
        *bad.pointer_mut(path).expect("fixture field") = value;
        assert!(parse_zalo_relay_leased_json(&bad).is_none());
    }
}

#[test]
fn reaction_success_needs_explicit_provider_ack() {
    use serde_json::json;
    use zalo_rust::citilap_bridge::RelayReaction;
    for value in [json!({}), json!(null), json!({"error_code": 1}),
                  json!({"error_code": 0, "data": {"error_code": 5}})] {
        assert!(!RelayReaction::acknowledged(&value));
    }
    assert!(RelayReaction::acknowledged(&json!({"error_code": 0})));
    assert!(RelayReaction::acknowledged(&json!({"error_code": "0"})));
}
