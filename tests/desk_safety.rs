//! Offline P0 safety regression tests for CitiLap Desk (`citilap_bridge`).

use serde_json::json;
use zalo_rust::citilap_bridge::{
    build_fetch_messages_query, build_handoff_body, build_mark_read_body, build_private_reply_body,
    build_send_message_body, build_spec_card_body, classify_transport_error,
    is_valid_client_request_id, parse_handoff_outcome, parse_post_delivery_outcome,
    parse_read_outcome, DeskBootstrap, DeskCapabilities, DeskDeliveryOutcome, DeskHandoffOutcome,
    DeskSafetyState, DeskSendBlockReason, DeskThread, DeskThreadDetailResponse,
    MessagesLoadedEffect, OutboundActionKind, SendResultEffect,
};

fn full_caps() -> DeskCapabilities {
    DeskCapabilities {
        send_text: true,
        send_media: true,
        send_image: true,
        send_file: true,
        approve_draft: true,
        private_reply: true,
        spec_card: true,
        quote: true,
        read_receipt: true,
        reaction: true,
        call: true,
    }
}

fn sample_thread(id: &str) -> DeskThread {
    DeskThread {
        id: id.to_string(),
        customer_name: format!("Khach {id}"),
        external_thread_id: format!("meta_cmt:conn1:post_{id}"),
        channel_type: "FANPAGE".to_string(),
        channel_short: "Fanpage".to_string(),
        account_id: "acc_1".to_string(),
        account_name: "CitiLap Page".to_string(),
        handoff_state: "AI_DRAFT".to_string(),
        handoff_version: Some(3),
        context_version: Some(7),
        unread_version: Some("uv_42".to_string()),
        last_message_id: Some("msg_99".to_string()),
        latest_comment_id: Some("cmt_777".to_string()),
        capabilities: full_caps(),
        is_unread: true,
        unread_count: 2,
        ai_draft_text: "Da ben em con ThinkPad T14 san hang a!".to_string(),
        ..Default::default()
    }
}

fn ready_state_with(conv: DeskThread) -> DeskSafetyState {
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: false,
        ..Default::default()
    });
    let seq = state.select_thread(conv.id.clone());
    let effect = state.apply_messages_loaded(
        seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv,
            ..Default::default()
        },
    );
    assert!(matches!(effect, MessagesLoadedEffect::Applied { .. }));
    state
}

#[test]
fn capabilities_and_existing_dtos_fail_closed_on_missing_or_null_fields() {
    let legacy_json = json!({
        "ok": true,
        "conversation": {
            "id": "conv_legacy",
            "customer_name": "Nguyen Van A",
            "channel_type": "TIKTOK",
            "handoff_state": "AI_DRAFT",
            "lead_outcome": null,
            "order_code": null,
            "unread_version": null,
            "last_message_id": null,
            "latest_comment_id": null
        },
        "tags": [],
        "notes": [],
        "messages": []
    });
    let parsed: DeskThreadDetailResponse =
        serde_json::from_value(legacy_json).expect("legacy detail deserializes");
    assert_eq!(parsed.conversation.id, "conv_legacy");
    assert_eq!(parsed.conversation.capabilities, DeskCapabilities::default());
    assert!(!parsed.conversation.capabilities.send_text);
    assert!(!parsed.conversation.capabilities.send_media);
    assert!(!parsed.conversation.capabilities.approve_draft);
    assert!(!parsed.conversation.capabilities.private_reply);
    assert!(!parsed.conversation.capabilities.spec_card);
    assert_eq!(parsed.conversation.unread_version, None);
    assert_eq!(parsed.conversation.last_message_id, None);
    assert_eq!(parsed.conversation.latest_comment_id, None);

    let null_caps_json = json!({
        "id": "conv_null_caps",
        "capabilities": null
    });
    let null_caps: DeskThread =
        serde_json::from_value(null_caps_json).expect("null capabilities deserializes");
    assert_eq!(null_caps.capabilities, DeskCapabilities::default());

    let partial_caps_json = json!({
        "id": "conv_partial",
        "capabilities": { "send_text": true, "send_media": null }
    });
    let partial: DeskThread =
        serde_json::from_value(partial_caps_json).expect("partial capabilities deserializes");
    assert!(partial.capabilities.send_text);
    assert!(!partial.capabilities.send_media);
    assert!(!partial.capabilities.approve_draft);
    assert!(!partial.capabilities.private_reply);
    assert!(!partial.capabilities.spec_card);
}

#[test]
fn all_send_actions_require_connected_bootstrap_not_stop_all_active_thread_and_capabilities() {
    let conv = sample_thread("c1");
    let mut state = ready_state_with(conv.clone());
    state.draft_mut("c1").text = "Chao anh".to_string();

    state.on_connected(false);
    assert_eq!(
        state.check_send_message("c1"),
        Err(DeskSendBlockReason::Disconnected)
    );
    assert_eq!(
        state.check_approve_draft("c1"),
        Err(DeskSendBlockReason::Disconnected)
    );
    assert_eq!(
        state.check_private_reply("c1"),
        Err(DeskSendBlockReason::Disconnected)
    );
    assert_eq!(
        state.check_send_spec_card("c1", "TP-T14"),
        Err(DeskSendBlockReason::Disconnected)
    );

    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: false,
        stop_all: false,
        ..Default::default()
    });
    assert_eq!(
        state.check_send_message("c1"),
        Err(DeskSendBlockReason::Disconnected)
    );

    state.on_connected(true);
    assert_eq!(
        state.check_send_message("c1"),
        Err(DeskSendBlockReason::BootstrapNotReady)
    );
    assert_eq!(
        state.check_approve_draft("c1"),
        Err(DeskSendBlockReason::BootstrapNotReady)
    );
    assert_eq!(
        state.check_private_reply("c1"),
        Err(DeskSendBlockReason::BootstrapNotReady)
    );
    assert_eq!(
        state.check_send_spec_card("c1", "TP-T14"),
        Err(DeskSendBlockReason::BootstrapNotReady)
    );

    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: true,
        ..Default::default()
    });
    assert_eq!(
        state.check_send_message("c1"),
        Err(DeskSendBlockReason::StopAllActive)
    );
    assert_eq!(
        state.check_approve_draft("c1"),
        Err(DeskSendBlockReason::StopAllActive)
    );
    assert_eq!(
        state.check_private_reply("c1"),
        Err(DeskSendBlockReason::StopAllActive)
    );
    assert_eq!(
        state.check_send_spec_card("c1", "TP-T14"),
        Err(DeskSendBlockReason::StopAllActive)
    );

    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: false,
        ..Default::default()
    });
    assert_eq!(
        state.check_send_message("other_conv"),
        Err(DeskSendBlockReason::ActiveThreadMismatch)
    );

    let mut no_caps = sample_thread("c_nocaps");
    no_caps.capabilities = DeskCapabilities::default();
    let mut blocked = ready_state_with(no_caps);
    blocked.draft_mut("c_nocaps").text = "Hi".to_string();
    assert_eq!(
        blocked.check_send_message("c_nocaps"),
        Err(DeskSendBlockReason::CapabilityDisabled("send_text"))
    );
    assert_eq!(
        blocked.check_approve_draft("c_nocaps"),
        Err(DeskSendBlockReason::CapabilityDisabled("approve_draft"))
    );
    assert_eq!(
        blocked.check_private_reply("c_nocaps"),
        Err(DeskSendBlockReason::CapabilityDisabled("private_reply"))
    );
    assert_eq!(
        blocked.check_send_spec_card("c_nocaps", "TP-T14"),
        Err(DeskSendBlockReason::CapabilityDisabled("spec_card"))
    );

    let mut text_only = sample_thread("c_text");
    text_only.capabilities = DeskCapabilities {
        send_text: true,
        send_media: false,
        ..Default::default()
    };
    let mut text_only_state = ready_state_with(text_only);
    text_only_state.draft_mut("c_text").text = "Hi".to_string();
    text_only_state
        .draft_mut("c_text")
        .media_asset_ids
        .push("ast_1".to_string());
    assert_eq!(
        text_only_state.check_send_message("c_text"),
        Err(DeskSendBlockReason::CapabilityDisabled("send_media"))
    );
    assert_eq!(
        text_only_state.check_attach_media("c_text"),
        Err(DeskSendBlockReason::CapabilityDisabled("send_media"))
    );
}

#[test]
fn human_active_blocks_ai_approval_but_allows_human_send_private_and_spec_card() {
    let mut conv = sample_thread("c_human");
    conv.handoff_state = "HUMAN_ACTIVE".to_string();
    let mut state = ready_state_with(conv);
    state.draft_mut("c_human").text = "Sale nhan tin truc tiep".to_string();
    state
        .draft_mut("c_human")
        .media_asset_ids
        .push("ast_1".to_string());

    assert_eq!(
        state.check_approve_draft("c_human"),
        Err(DeskSendBlockReason::HumanActiveBlocksAi)
    );
    assert_eq!(
        state.prepare_approve_draft("c_human", "Long"),
        Err(DeskSendBlockReason::HumanActiveBlocksAi)
    );

    assert!(state.check_send_message("c_human").is_ok());
    assert!(state.check_private_reply("c_human").is_ok());
    assert!(state.check_send_spec_card("c_human", "TP-T14").is_ok());

    // A colleague replied while this draft was open. Preserve the version the Sale saw.
    state.active_conv.as_mut().expect("active").context_version = Some(8);
    state.active_conv.as_mut().expect("active").handoff_version = Some(4);
    let req = state
        .prepare_send_message("c_human", "Long")
        .expect("human send allowed under HUMAN_ACTIVE");
    assert!(!req.approve_draft);
    assert_eq!(req.expected_handoff_version, Some(3));
    assert_eq!(req.expected_context_version, Some(7));
    assert!(is_valid_client_request_id(&req.client_request_id));
}

#[test]
fn per_thread_drafts_preserve_text_and_media_and_ignore_stale_responses() {
    let conv_a = sample_thread("conv_a");
    let conv_b = sample_thread("conv_b");
    let mut state = ready_state_with(conv_a.clone());

    state.draft_mut("conv_a").text = "Draft A".to_string();
    state.draft_mut("conv_a").media_asset_ids = vec!["img_a1".to_string(), "img_a2".to_string()];

    let seq_b = state.select_thread("conv_b".to_string());
    assert_eq!(
        state.check_send_message("conv_b"),
        Err(DeskSendBlockReason::ActiveThreadMismatch)
    );

    let stale_a = state.apply_messages_loaded(
        seq_b.saturating_sub(1),
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_a.clone(),
            ..Default::default()
        },
    );
    assert!(matches!(stale_a, MessagesLoadedEffect::IgnoredStale));
    assert!(state.active_conv.is_none());

    let applied_b = state.apply_messages_loaded(
        seq_b,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_b.clone(),
            ..Default::default()
        },
    );
    assert!(matches!(applied_b, MessagesLoadedEffect::Applied { .. }));

    state.draft_mut("conv_b").text = "Draft B".to_string();
    state.draft_mut("conv_b").media_asset_ids = vec!["img_b1".to_string()];

    let seq_a_again = state.select_thread("conv_a".to_string());
    let aba_stale = state.apply_messages_loaded(
        1,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_a.clone(),
            ..Default::default()
        },
    );
    assert!(matches!(aba_stale, MessagesLoadedEffect::IgnoredStale));

    let applied_a = state.apply_messages_loaded(
        seq_a_again,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_a,
            ..Default::default()
        },
    );
    assert!(matches!(applied_a, MessagesLoadedEffect::Applied { .. }));

    let draft_a = state.draft("conv_a");
    assert_eq!(draft_a.text, "Draft A");
    assert_eq!(draft_a.media_asset_ids, vec!["img_a1", "img_a2"]);
    let draft_b = state.draft("conv_b");
    assert_eq!(draft_b.text, "Draft B");
    assert_eq!(draft_b.media_asset_ids, vec!["img_b1"]);

    let list_seq_1 = state.begin_fetch_threads(true);
    let list_seq_2 = state.begin_fetch_threads(true);
    assert!(!state.accept_threads_response(list_seq_1));
    assert!(state.accept_threads_response(list_seq_2));
    assert!(!state.accept_threads_response(list_seq_1));
}

#[test]
fn post_delivery_parsing_retains_draft_on_failure_and_uncertain_and_blocks_double_submit() {
    let conv = sample_thread("c_post");
    let mut state = ready_state_with(conv);
    state.draft_mut("c_post").text = "Bao gia T14".to_string();
    state.draft_mut("c_post").media_asset_ids = vec!["ast_t14".to_string()];

    let req1 = state
        .prepare_send_message("c_post", "Minh")
        .expect("first submit succeeds");
    assert!(is_valid_client_request_id(&req1.client_request_id));
    assert_eq!(
        state.prepare_send_message("c_post", "Minh"),
        Err(DeskSendBlockReason::SendInFlight)
    );
    assert_eq!(
        state.prepare_send_spec_card("c_post", "TP-T14", "Minh"),
        Err(DeskSendBlockReason::SendInFlight)
    );

    let failed_outcome = parse_post_delivery_outcome(
        200,
        &json!({
            "ok": true,
            "delivery_status": "failed",
            "dispatch_detail": "Connector timeout"
        })
        .to_string(),
    );
    assert_eq!(failed_outcome.outcome, DeskDeliveryOutcome::Failed);
    let eff_fail = state.apply_send_result(
        "c_post",
        OutboundActionKind::SendMessage,
        &req1.client_request_id,
        failed_outcome,
    );
    assert!(matches!(eff_fail, SendResultEffect::Failed { .. }));
    assert_eq!(state.draft("c_post").text, "Bao gia T14");
    assert_eq!(state.draft("c_post").media_asset_ids, vec!["ast_t14"]);

    let req2 = state
        .prepare_send_message("c_post", "Minh")
        .expect("manual retry allowed after failure");
    assert_eq!(
        req2.client_request_id, req1.client_request_id,
        "unchanged retry must reuse stable client_request_id"
    );

    let uncertain_outcome = parse_post_delivery_outcome(
        200,
        &json!({
            "ok": true,
            "delivery_status": "uncertain",
            "dispatch_detail": "Upstream response timed out"
        })
        .to_string(),
    );
    assert_eq!(uncertain_outcome.outcome, DeskDeliveryOutcome::Uncertain);
    let eff_unc = state.apply_send_result(
        "c_post",
        OutboundActionKind::SendMessage,
        &req2.client_request_id,
        uncertain_outcome,
    );
    assert!(matches!(eff_unc, SendResultEffect::Uncertain { .. }));
    assert_eq!(state.draft("c_post").text, "Bao gia T14");
    assert_eq!(state.draft("c_post").media_asset_ids, vec!["ast_t14"]);
    assert_eq!(
        state.prepare_send_message("c_post", "Minh"),
        Err(DeskSendBlockReason::UncertainPending)
    );
    assert_eq!(
        state.prepare_approve_draft("c_post", "Minh"),
        Err(DeskSendBlockReason::UncertainPending)
    );
    assert!(state.is_uncertain_blocked("c_post"));
    match eff_unc {
        SendResultEffect::Uncertain { error, .. } => {
            assert!(error.contains("UNCERTAIN"), "got {error}");
        }
        other => panic!("expected Uncertain, got {other:?}"),
    }

    assert!(state.acknowledge_local_uncertain("c_post"));
    state.draft_mut("c_post").text = "Bao gia T14 moi".to_string();
    let req3 = state
        .prepare_send_message("c_post", "Minh")
        .expect("edited draft allowed after explicit verification");
    assert_ne!(
        req3.client_request_id, req1.client_request_id,
        "edited draft must get a new client_request_id"
    );

    let sent_outcome = parse_post_delivery_outcome(
        200,
        &json!({
            "ok": true,
            "delivery_status": "sent",
            "message_id": "msg_ok_1"
        })
        .to_string(),
    );
    assert_eq!(sent_outcome.outcome, DeskDeliveryOutcome::Sent);
    let eff_ok = state.apply_send_result(
        "c_post",
        OutboundActionKind::SendMessage,
        &req3.client_request_id,
        sent_outcome,
    );
    assert!(matches!(eff_ok, SendResultEffect::Delivered { .. }));
    assert!(state.draft("c_post").is_empty());

    state.draft_mut("c_post").text = "Bao gia T14 moi".to_string();
    let req4 = state
        .prepare_send_message("c_post", "Minh")
        .expect("subsequent send gets fresh key");
    assert_ne!(req4.client_request_id, req3.client_request_id);

    let timeout_err = classify_transport_error(true, false, "timed out");
    assert_eq!(timeout_err.outcome, DeskDeliveryOutcome::Uncertain);
    let connect_err = classify_transport_error(false, true, "connection refused");
    assert_eq!(connect_err.outcome, DeskDeliveryOutcome::Failed);
    let malformed_200 = parse_post_delivery_outcome(200, "not-json");
    assert_eq!(malformed_200.outcome, DeskDeliveryOutcome::Uncertain);
    let stop_all_423 = parse_post_delivery_outcome(423, r#"{"detail":"STOP_ALL"}"#);
    assert_eq!(stop_all_423.outcome, DeskDeliveryOutcome::Blocked);
    assert!(stop_all_423.stop_all_triggered);
}

#[test]
fn server_unresolved_send_cannot_be_locally_unlocked() {
    let mut conv = sample_thread("c_server_unc");
    conv.has_unresolved_send = true;
    let mut state = ready_state_with(conv);
    state.draft_mut("c_server_unc").text = "Test".to_string();

    assert!(state.is_uncertain_blocked("c_server_unc"));
    assert_eq!(
        state.prepare_send_message("c_server_unc", "Sale"),
        Err(DeskSendBlockReason::UncertainPending)
    );
    assert!(!state.acknowledge_local_uncertain("c_server_unc"));
}

#[test]
fn versions_on_handoff_and_approval_and_private_comment_id_and_spec_card_payloads() {
    let conv = sample_thread("c_ver");
    let mut state = ready_state_with(conv);
    state.draft_mut("c_ver").text = "Inbox rieng anh nhe".to_string();

    let ho_req = state
        .prepare_set_handoff("c_ver", "HUMAN_ACTIVE")
        .expect("handoff requires version");
    assert_eq!(ho_req.expected_handoff_version, 3);
    let ho_body = build_handoff_body(&ho_req);
    assert_eq!(ho_body["state"], "HUMAN_ACTIVE");
    assert_eq!(ho_body["expected_handoff_version"], 3);
    assert_eq!(
        state.prepare_set_handoff("c_ver", "AI_AUTO"),
        Err(DeskSendBlockReason::HandoffInFlight)
    );

    let ho_conflict = parse_handoff_outcome("c_ver", 409, r#"{"detail":"conflict"}"#);
    assert!(ho_conflict.conflict);
    assert!(!ho_conflict.ok);
    state.apply_handoff_result(&ho_conflict);
    assert!(!state.is_handoff_in_flight("c_ver"));

    let approve_req = state
        .prepare_approve_draft("c_ver", "Lan")
        .expect("approval allowed in AI_DRAFT");
    let approve_body = build_send_message_body(&approve_req);
    assert_eq!(approve_body["approve_draft"], true);
    assert_eq!(approve_body["expected_handoff_version"], 3);
    assert_eq!(approve_body["expected_context_version"], 7);
    assert!(is_valid_client_request_id(
        approve_body["client_request_id"].as_str().unwrap_or("")
    ));
    let queued = parse_post_delivery_outcome(
        200,
        &json!({ "ok": true, "delivery_status": "queued" }).to_string(),
    );
    state.apply_send_result(
        "c_ver",
        OutboundActionKind::ApproveDraft,
        &approve_req.client_request_id,
        queued.clone(),
    );

    let priv_req = state
        .prepare_private_reply("c_ver", "Lan")
        .expect("private reply uses conversation.latest_comment_id");
    assert_eq!(priv_req.comment_id, "cmt_777");
    let priv_body = build_private_reply_body(&priv_req);
    assert_eq!(priv_body["comment_id"], "cmt_777");
    assert!(is_valid_client_request_id(
        priv_body["client_request_id"].as_str().unwrap_or("")
    ));
    state.apply_send_result(
        "c_ver",
        OutboundActionKind::PrivateReply,
        &priv_req.client_request_id,
        queued.clone(),
    );
    assert!(state.draft("c_ver").text.is_empty());

    let spec_req = state
        .prepare_send_spec_card("c_ver", "TP-T14-G3", "Lan")
        .expect("spec card allowed");
    let spec_body = build_spec_card_body(&spec_req);
    assert_eq!(spec_body["sku"], "TP-T14-G3");
    assert!(is_valid_client_request_id(
        spec_body["client_request_id"].as_str().unwrap_or("")
    ));
    state.apply_send_result(
        "c_ver",
        OutboundActionKind::SpecCard,
        &spec_req.client_request_id,
        queued,
    );

    let mut missing_ver = sample_thread("c_nover");
    missing_ver.handoff_version = None;
    missing_ver.latest_comment_id = None;
    let mut missing_state = ready_state_with(missing_ver);
    missing_state.draft_mut("c_nover").text = "Hi".to_string();
    assert_eq!(
        missing_state.check_set_handoff("c_nover", "HUMAN_ACTIVE"),
        Err(DeskSendBlockReason::MissingVersion)
    );
    assert_eq!(
        missing_state.check_approve_draft("c_nover"),
        Err(DeskSendBlockReason::MissingVersion)
    );
    assert_eq!(
        missing_state.check_private_reply("c_nover"),
        Err(DeskSendBlockReason::MissingCommentId)
    );

    let ho_ok = DeskHandoffOutcome {
        conv_id: "c_ver".to_string(),
        ok: true,
        conflict: false,
        handoff_state: Some("HUMAN_ACTIVE".to_string()),
        handoff_version: Some(4),
        detail: String::new(),
    };
    state.apply_handoff_result(&ho_ok);
    assert_eq!(
        state.active_conv.as_ref().and_then(|c| c.handoff_version),
        Some(4)
    );
}

#[test]
fn get_messages_omits_mark_read_and_post_read_uses_conversation_versions_and_handles_conflict() {
    let query = build_fetch_messages_query(120);
    assert_eq!(query, vec![("limit", "120".to_string())]);
    assert!(query.iter().all(|(k, _)| *k != "mark_read"));

    let mut conv = sample_thread("c_read");
    conv.context_version = Some(11);
    conv.unread_version = None;
    conv.last_message_id = Some("msg_last_11".to_string());
    conv.is_unread = true;
    conv.unread_count = 3;

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: false,
        ..Default::default()
    });
    let seq = state.select_thread("c_read".to_string());
    let effect = state.apply_messages_loaded(
        seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv.clone(),
            ..Default::default()
        },
    );
    let read_req = match effect {
        MessagesLoadedEffect::Applied { mark_read, .. } => {
            mark_read.expect("opening unread thread emits POST /read request")
        }
        MessagesLoadedEffect::IgnoredStale => panic!("expected applied"),
    };
    assert_eq!(read_req.expected_context_version, 11);
    assert_eq!(read_req.expected_unread_version, None);
    assert_eq!(read_req.last_seen_message_id.as_deref(), Some("msg_last_11"));

    let body = build_mark_read_body(&read_req);
    assert_eq!(body["expected_context_version"], 11);
    assert!(body["expected_unread_version"].is_null());
    assert_eq!(body["last_seen_message_id"], "msg_last_11");

    let conflict = parse_read_outcome("c_read", 409, r#"{"detail":"stale unread"}"#);
    assert!(conflict.conflict);
    assert!(!conflict.ok);
    state.apply_read_result(&conflict);
    assert!(state.active_conv.as_ref().expect("active conv").is_unread);

    let (_, refresh_seq) = state.begin_refresh_messages().expect("refresh active");
    let refresh_effect = state.apply_messages_loaded(
        refresh_seq,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv,
            ..Default::default()
        },
    );
    match refresh_effect {
        MessagesLoadedEffect::Applied { mark_read, .. } => {
            assert!(
                mark_read.is_none(),
                "passive refresh after conflict must not loop POST /read"
            );
        }
        MessagesLoadedEffect::IgnoredStale => panic!("expected applied"),
    }

    let ok_read = parse_read_outcome(
        "c_read",
        200,
        &json!({
            "ok": true,
            "is_unread": false,
            "unread_count": 0,
            "unread_version": "uv_99"
        })
        .to_string(),
    );
    assert!(ok_read.ok && !ok_read.conflict);
    state.apply_read_result(&ok_read);
    let active = state.active_conv.as_ref().expect("active conv");
    assert!(!active.is_unread);
    assert_eq!(active.unread_count, 0);
    assert_eq!(active.unread_version.as_deref(), Some("uv_99"));

    let mut conv_with_uv = sample_thread("c_read_uv");
    conv_with_uv.context_version = Some(12);
    conv_with_uv.unread_version = Some("uv_token_12".to_string());
    conv_with_uv.last_message_id = Some("msg_12".to_string());
    let seq_uv = state.select_thread("c_read_uv".to_string());
    let eff_uv = state.apply_messages_loaded(
        seq_uv,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_with_uv,
            ..Default::default()
        },
    );
    match eff_uv {
        MessagesLoadedEffect::Applied {
            mark_read: Some(req),
            ..
        } => {
            let body = build_mark_read_body(&req);
            assert_eq!(body["expected_context_version"], 12);
            assert_eq!(body["expected_unread_version"], "uv_token_12");
            assert_eq!(body["last_seen_message_id"], "msg_12");
        }
        _ => panic!("expected mark_read with string unread_version"),
    }

    let mut conv_no_ctx = sample_thread("c_no_ctx");
    conv_no_ctx.context_version = None;
    let seq_no_ctx = state.select_thread("c_no_ctx".to_string());
    let eff_no_ctx = state.apply_messages_loaded(
        seq_no_ctx,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_no_ctx,
            ..Default::default()
        },
    );
    assert!(matches!(
        eff_no_ctx,
        MessagesLoadedEffect::Applied {
            mark_read: None,
            ..
        }
    ));
}

#[test]
fn cross_thread_inflight_send_and_private_spec_client_request_id_stability() {
    let conv_a = sample_thread("conv_x_a");
    let conv_b = sample_thread("conv_x_b");
    let mut state = ready_state_with(conv_a.clone());
    state.draft_mut("conv_x_a").text = "Tin cho A".to_string();
    state.draft_mut("conv_x_a").media_asset_ids = vec!["img_a".to_string()];

    let req_a = state
        .prepare_send_message("conv_x_a", "Sale")
        .expect("start send on A");

    let seq_b = state.select_thread("conv_x_b".to_string());
    let _ = state.apply_messages_loaded(
        seq_b,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_b,
            ..Default::default()
        },
    );
    state.draft_mut("conv_x_b").text = "Tin cho B".to_string();
    state.draft_mut("conv_x_b").media_asset_ids = vec!["img_b".to_string()];

    let sent_a = parse_post_delivery_outcome(
        200,
        &json!({ "ok": true, "delivery_status": "sent" }).to_string(),
    );
    state.apply_send_result(
        "conv_x_a",
        OutboundActionKind::SendMessage,
        &req_a.client_request_id,
        sent_a,
    );
    assert!(state.draft("conv_x_a").is_empty());
    assert_eq!(state.draft("conv_x_b").text, "Tin cho B");
    assert_eq!(state.draft("conv_x_b").media_asset_ids, vec!["img_b"]);

    let priv1 = state
        .prepare_private_reply("conv_x_b", "Sale")
        .expect("private reply 1");
    let fail = parse_post_delivery_outcome(502, r#"{"detail":"upstream error"}"#);
    state.apply_send_result(
        "conv_x_b",
        OutboundActionKind::PrivateReply,
        &priv1.client_request_id,
        fail.clone(),
    );
    assert_eq!(state.draft("conv_x_b").text, "Tin cho B");
    let priv2 = state
        .prepare_private_reply("conv_x_b", "Sale")
        .expect("private reply retry");
    assert_eq!(priv2.client_request_id, priv1.client_request_id);
    assert!(is_valid_client_request_id(&priv2.client_request_id));
    let sent_priv = parse_post_delivery_outcome(
        200,
        &json!({ "ok": true, "delivery_status": "sent" }).to_string(),
    );
    state.apply_send_result(
        "conv_x_b",
        OutboundActionKind::PrivateReply,
        &priv2.client_request_id,
        sent_priv,
    );
    assert!(state.draft("conv_x_b").text.is_empty());
    assert_eq!(state.draft("conv_x_b").media_asset_ids, vec!["img_b"]);

    let spec1 = state
        .prepare_send_spec_card("conv_x_b", "TP-X1", "Sale")
        .expect("spec 1");
    state.apply_send_result(
        "conv_x_b",
        OutboundActionKind::SpecCard,
        &spec1.client_request_id,
        fail,
    );
    let spec2 = state
        .prepare_send_spec_card("conv_x_b", "TP-X1", "Sale")
        .expect("spec retry");
    assert_eq!(spec2.client_request_id, spec1.client_request_id);
    assert!(is_valid_client_request_id(&spec2.client_request_id));
}

#[test]
fn fanpage_local_uncertain_reconciles_only_on_exact_fresh_terminal_receipt_and_fails_closed() {
    use zalo_rust::citilap_bridge::{
        build_fetch_messages_query_with_receipt, DeskMessagesFetchMode, DeskRequestReceipt,
        UncertainReconcileEffect,
    };

    let conv = sample_thread("conv_fp_unc");
    let mut state = ready_state_with(conv.clone());
    state.draft_mut("conv_fp_unc").text = "Bao gia ThinkPad".to_string();

    let req = state
        .prepare_send_message("conv_fp_unc", "Sale")
        .expect("prepare send");
    let timeout_out = classify_transport_error(true, false, "read timeout");
    let eff = state.apply_send_result(
        "conv_fp_unc",
        OutboundActionKind::SendMessage,
        &req.client_request_id,
        timeout_out,
    );
    assert!(matches!(eff, SendResultEffect::Uncertain { .. }));
    assert!(state.is_uncertain_blocked("conv_fp_unc"));
    assert_eq!(
        state.pending_uncertain_request_id("conv_fp_unc").as_deref(),
        Some(req.client_request_id.as_str())
    );

    let q = build_fetch_messages_query_with_receipt(
        120,
        &DeskMessagesFetchMode::Initial,
        state.pending_uncertain_request_id("conv_fp_unc").as_deref(),
    );
    assert!(q.contains(&("client_request_id", req.client_request_id.clone())));

    let (_, seq_mismatch, mode_mismatch) = state.begin_delta_refresh_messages(10).unwrap();
    let eff_mismatch = state.apply_messages_loaded_with_mode(
        seq_mismatch,
        &mode_mismatch,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv.clone(),
            request_receipt: Some(DeskRequestReceipt {
                client_request_id: "other_req_id".into(),
                created_task_id: Some("t1".into()),
                message_id: Some("m1".into()),
                delivery_status: "sent".into(),
                delivery_error: String::new(),
            }),
            ..Default::default()
        },
    );
    assert!(matches!(
        eff_mismatch,
        MessagesLoadedEffect::Applied {
            reconciled: None,
            ..
        }
    ));
    assert!(state.is_uncertain_blocked("conv_fp_unc"));

    let (_, seq_nonterm, mode_nonterm) = state.begin_delta_refresh_messages(10).unwrap();
    let eff_nonterm = state.apply_messages_loaded_with_mode(
        seq_nonterm,
        &mode_nonterm,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv.clone(),
            request_receipt: Some(DeskRequestReceipt {
                client_request_id: req.client_request_id.clone(),
                created_task_id: Some("t1".into()),
                message_id: Some("m1".into()),
                delivery_status: "uncertain".into(),
                delivery_error: String::new(),
            }),
            ..Default::default()
        },
    );
    assert!(matches!(
        eff_nonterm,
        MessagesLoadedEffect::Applied {
            reconciled: None,
            ..
        }
    ));
    assert!(state.is_uncertain_blocked("conv_fp_unc"));

    let mut server_unc = conv.clone();
    server_unc.previous_send_uncertain = true;
    server_unc.has_unresolved_send = true;
    let (_, seq_srv, mode_srv) = state.begin_delta_refresh_messages(10).unwrap();
    state.apply_messages_loaded_with_mode(
        seq_srv,
        &mode_srv,
        DeskThreadDetailResponse {
            ok: true,
            conversation: server_unc,
            ..Default::default()
        },
    );
    assert!(!state.acknowledge_local_uncertain("conv_fp_unc"));

    let (_, seq_24h, mode_24h) = state.begin_delta_refresh_messages(10).unwrap();
    let eff_24h = state.apply_messages_loaded_with_mode(
        seq_24h,
        &mode_24h,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv.clone(),
            request_receipt: Some(DeskRequestReceipt {
                client_request_id: req.client_request_id.clone(),
                created_task_id: Some("t_24h".into()),
                message_id: Some("m_24h".into()),
                delivery_status: "failed".into(),
                delivery_error: "Đã quá 24 giờ kể từ tin cuối khách nhắn cho Page".into(),
            }),
            ..Default::default()
        },
    );
    match eff_24h {
        MessagesLoadedEffect::Applied {
            reconciled: Some(UncertainReconcileEffect::ReconciledTerminalError { error }),
            ..
        } => {
            assert!(error.contains("24 giờ"), "got {error}");
        }
        other => panic!("expected terminal error reconciliation, got {other:?}"),
    }
    assert!(!state.is_uncertain_blocked("conv_fp_unc"));
    assert_eq!(state.draft("conv_fp_unc").text, "Bao gia ThinkPad");

    let req2 = state
        .prepare_send_message("conv_fp_unc", "Sale")
        .expect("new send after failed receipt");
    assert_ne!(req2.client_request_id, req.client_request_id);
    state.apply_send_result(
        "conv_fp_unc",
        OutboundActionKind::SendMessage,
        &req2.client_request_id,
        classify_transport_error(true, false, "timeout 2"),
    );
    let (_, seq_sent, mode_sent) = state.begin_delta_refresh_messages(10).unwrap();
    let eff_sent = state.apply_messages_loaded_with_mode(
        seq_sent,
        &mode_sent,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv,
            request_receipt: Some(DeskRequestReceipt {
                client_request_id: req2.client_request_id.clone(),
                created_task_id: Some("t_sent".into()),
                message_id: Some("m_sent".into()),
                delivery_status: "sent".into(),
                delivery_error: String::new(),
            }),
            ..Default::default()
        },
    );
    assert!(matches!(
        eff_sent,
        MessagesLoadedEffect::Applied {
            reconciled: Some(UncertainReconcileEffect::ReconciledSent { .. }),
            ..
        }
    ));
    assert!(!state.is_uncertain_blocked("conv_fp_unc"));
    assert!(state.draft("conv_fp_unc").is_empty());
}

#[test]
fn native_zalo_ingests_with_exact_identity_no_name_merge_no_hidden_or_logout_leak_and_readonly() {
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        build_native_zalo_thread_and_messages, build_unified_threads,
        count_unmatched_native_zalo_unread, is_native_zalo_conv_id, make_native_zalo_conv_id,
        DeskAccount, DeskConnectionInfo, NativeZaloSnapshot, ThreadQuery,
        NATIVE_ZALO_READONLY_REASON, NATIVE_ZALO_READY_HANDOFF_LABEL, NATIVE_ZALO_SYNCING_REASON,
    };

    let make_msg = |id: &str, ts: i64, text: &str, out: bool| ChatMessage {
        id: id.into(),
        ts,
        text: text.into(),
        is_outgoing: out,
        ..Default::default()
    };

    let mut snap = NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo 1".into(),
        threads: vec![
            Thread {
                id: "1001".into(),
                name: "Nguyen Van A".into(),
                is_group: false,
                messages: vec![
                    make_msg("m1", 1_735_689_600_000, "Chao shop", false),
                    make_msg("m2", 1_735_689_660_000, "Da em ho tro anh a", true),
                ],
                ..Default::default()
            },
            Thread {
                id: "1002".into(),
                name: "Chat An Bi Mat".into(),
                is_group: false,
                messages: vec![make_msg("m_hid", 1_735_689_700_000, "PIN 1234", false)],
                ..Default::default()
            },
            Thread {
                id: "1003".into(),
                name: "Khach Khop Bridge".into(),
                is_group: false,
                messages: vec![make_msg("m_br", 1_735_689_500_000, "Hoi ThinkPad", false)],
                ..Default::default()
            },
        ],
        pinned_ids: vec!["1001".into()],
        hidden_ids: HashSet::from(["1002".to_string()]),
        unread_counts: HashMap::from([
            ("1001".to_string(), 3),
            ("1002".to_string(), 9),
            ("1003".to_string(), 2),
        ]),
    };

    // Bridge has:
    // - A PAUSED old Zalo account with SAME customer name "Nguyen Van A" & text (must NOT merge!)
    // - An exact Bridge match for thread "1003" on connection conn_z1 (external_id=888001)
    let bridge_threads = vec![
        DeskThread {
            id: "conv_old_paused".into(),
            customer_name: "Nguyen Van A".into(),
            external_thread_id: "zalo:conn_old:9999".into(),
            channel_type: "ZALO".into(),
            channel_short: "Zalo".into(),
            account_id: "acc_old_paused".into(),
            last_message_text: "Da em ho tro anh a".into(),
            last_message_ts_ms: 1_735_689_400_000,
            ..Default::default()
        },
        DeskThread {
            id: "conv_bridge_exact".into(),
            customer_name: "Khach Khop Bridge".into(),
            external_thread_id: "zalo:conn_z1:1003".into(),
            channel_type: "ZALO".into(),
            channel_short: "Zalo".into(),
            account_id: "acc_z1".into(),
            last_message_ts_ms: 1_735_689_500_000,
            ..Default::default()
        },
    ];
    let conns = vec![DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 1".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some("888001".into()),
        perm_level: "safe".into(),
        enabled: true,
        status: "CONNECTED".into(),
    }];
    let accounts = vec![DeskAccount {
        id: "acc_z1".into(),
        name: "Sale Zalo 1".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    }];

    // All & Zalo filters both include native "1001", prefer Bridge ID for "1003", never merge by name, never leak hidden "1002"
    for channel in ["", "ZALO"] {
        let q = ThreadQuery {
            channel: channel.into(),
            ..Default::default()
        };
        let list = build_unified_threads(&bridge_threads, &snap, &conns, &accounts, false, &q);
        let ids: Vec<&str> = list.iter().map(|t| t.id.as_str()).collect();
        let expected_native = make_native_zalo_conv_id("888001", "1001");
        assert_eq!(ids[0], expected_native, "pinned native thread must sort first");
        assert!(ids.contains(&"conv_old_paused"), "must not merge by name/text");
        assert!(ids.contains(&"conv_bridge_exact"), "must prefer exact Bridge ID");
        assert!(!ids.iter().any(|id| id.contains("1003") && is_native_zalo_conv_id(id)));
        assert!(!ids.iter().any(|id| id.contains("1002")), "hidden chat must never leak");
        assert_eq!(list[0].unread_count, 3);
        assert!(list[0].is_pinned);
        assert_eq!(list[0].capabilities, DeskCapabilities::default());
        assert_eq!(list[0].handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
        assert_eq!(list[0].send_block_reason, NATIVE_ZALO_SYNCING_REASON);
    }

    // Without matching connection, native thread falls back to genuine read-only reason
    let unconnected = build_unified_threads(&[], &snap, &[], &[], false, &ThreadQuery::default());
    assert_eq!(unconnected[0].send_block_reason, NATIVE_ZALO_READONLY_REASON);

    // Search matches native history text
    let search_q = ThreadQuery {
        channel: "ZALO".into(),
        q: "ho tro anh".into(),
        ..Default::default()
    };
    let searched = build_unified_threads(&[], &snap, &[], &[], false, &search_q);
    assert_eq!(searched.len(), 1);
    assert_eq!(searched[0].native_zalo_thread_id, "1001");

    // Reading native history works for visible thread, fails closed for hidden thread
    let (conv_1001, msgs_1001) =
        build_native_zalo_thread_and_messages(&snap, "1001", &conns, &accounts, false)
            .expect("visible native thread");
    assert_eq!(conv_1001.capabilities, DeskCapabilities::default());
    assert_eq!(conv_1001.handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
    assert_eq!(msgs_1001.len(), 2);
    assert_eq!(msgs_1001[0].sender_origin, "CUSTOMER");
    assert_eq!(msgs_1001[1].sender_origin, "HUMAN_CHATWOOT");
    assert!(build_native_zalo_thread_and_messages(&snap, "1002", &conns, &accounts, false).is_none());

    // Unread count excludes hidden & Bridge-matched threads
    assert_eq!(count_unmatched_native_zalo_unread(&bridge_threads, &snap, &conns), 3);

    // Logout clears all native Zalo visibility
    snap.logged_in = false;
    assert!(build_unified_threads(&[], &snap, &[], &[], false, &ThreadQuery::default()).is_empty());
    assert!(build_native_zalo_thread_and_messages(&snap, "1001", &conns, &accounts, false).is_none());
    assert_eq!(count_unmatched_native_zalo_unread(&bridge_threads, &snap, &conns), 0);
}

#[test]
fn live_zalo_push_filters_settings_hidden_presentation_hidden_and_prior_hidden_while_syncing_visible()
{
    use std::collections::HashSet;
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        collect_live_zalo_push_messages_filtered, DeskZaloDedupCache,
    };

    let msg = |id: &str, text: &str| ChatMessage {
        id: id.into(),
        ts: 1_735_689_900_000,
        text: text.into(),
        ..Default::default()
    };

    let mut prev_hidden_existing = Thread {
        id: "t_prev_hid".into(),
        name: "An tu truoc".into(),
        messages: vec![msg("m_old", "tin cu")],
        ..Default::default()
    };
    prev_hidden_existing.presentation.hidden = true;

    let existing = vec![prev_hidden_existing];

    let mut pres_hidden_update = Thread {
        id: "t_pres_hid".into(),
        name: "An presentation".into(),
        messages: vec![msg("m_pres", "tin an presentation")],
        ..Default::default()
    };
    pres_hidden_update.presentation.hidden = true;

    let updates = vec![
        Thread {
            id: "t_visible".into(),
            name: "Khach Hien".into(),
            messages: vec![msg("m_vis", "Chao shop hoi ThinkPad")],
            ..Default::default()
        },
        Thread {
            id: "t_settings_hid".into(),
            name: "An theo settings PIN".into(),
            messages: vec![msg("m_set", "tin an pin")],
            ..Default::default()
        },
        pres_hidden_update,
        // Incoming live update lacks presentation.hidden flag, but existing thread was hidden!
        Thread {
            id: "t_prev_hid".into(),
            name: "An tu truoc".into(),
            messages: vec![msg("m_prev_new", "tin moi trong chat an")],
            ..Default::default()
        },
    ];

    let hidden_ids = HashSet::from(["t_settings_hid".to_string()]);
    let mut dedup = DeskZaloDedupCache::new();

    // Logged out (empty UIN) must push nothing
    assert!(collect_live_zalo_push_messages_filtered(
        &mut dedup,
        "",
        &updates,
        &existing,
        &hidden_ids,
    )
    .is_empty());

    let pushed = collect_live_zalo_push_messages_filtered(
        &mut dedup,
        "888001",
        &updates,
        &existing,
        &hidden_ids,
    );
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].thread_id, "t_visible");
    assert_eq!(pushed[0].msg_id, "m_vis");
    assert_eq!(pushed[0].text, "Chao shop hoi ThinkPad");
}

#[test]
fn native_zalo_uin_switch_clears_selection_and_paused_old_account_keeps_readonly_history_and_blocks_crm()
{
    use eframe::egui;
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        can_mutate_crm, make_native_zalo_conv_id, NativeZaloSnapshot,
    };
    use zalo_rust::gui::DeskNativeZaloTestHarness;

    let make_msg = |id: &str, ts: i64, text: &str, out: bool| ChatMessage {
        id: id.into(),
        ts,
        text: text.into(),
        is_outgoing: out,
        ..Default::default()
    };

    // Bridge has NO ExternalConnection for Zalo and only an old PAUSED Zalo account thread
    let paused_bridge_thread = DeskThread {
        id: "conv_old_zalo_paused".into(),
        customer_name: "Khach Cu".into(),
        external_thread_id: "zalo:old_conn:555".into(),
        channel_type: "ZALO".into(),
        channel_short: "Zalo".into(),
        account_id: "acc_old_paused".into(),
        account_name: "Zalo Cu (PAUSED)".into(),
        send_block_reason: "Tài khoản đang tạm dừng hoặc đã khóa gửi.".into(),
        ..Default::default()
    };

    let mut hidden_by_pres = Thread {
        id: "t_hid_pres".into(),
        name: "Bi an presentation".into(),
        messages: vec![make_msg("mh1", 1_735_689_700_000, "secret", false)],
        ..Default::default()
    };
    hidden_by_pres.presentation.hidden = true;

    let mut harness = DeskNativeZaloTestHarness::new(vec![paused_bridge_thread], vec![]);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Zalo Active".into(),
        threads: vec![
            Thread {
                id: "2001".into(),
                name: "Khach Native Moi".into(),
                messages: vec![
                    make_msg("m1", 1_735_689_600_000, "Shop con X1 Carbon khong?", false),
                    make_msg("m2", 1_735_689_650_000, "Da con san anh a", true),
                ],
                ..Default::default()
            },
            hidden_by_pres,
        ],
        pinned_ids: vec!["2001".into()],
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::from([("2001".to_string(), 2)]),
    });

    let native_id = make_native_zalo_conv_id("888001", "2001");
    for filter in ["", "ZALO"] {
        harness.set_channel_filter(filter);
        let ids: Vec<&str> = harness.threads().iter().map(|t| t.id.as_str()).collect();
        assert!(ids.contains(&native_id.as_str()));
        assert!(ids.contains(&"conv_old_zalo_paused"));
        assert!(!ids.iter().any(|id| id.contains("t_hid_pres")));
    }

    // Select native thread, read full history, verify send & CRM writes are blocked
    harness.select_thread(&native_id);
    assert_eq!(harness.selected_conv_id(), Some(native_id.as_str()));
    assert_eq!(harness.active_messages().len(), 2);
    assert_eq!(
        harness.active_messages()[0].content_text,
        "Shop con X1 Carbon khong?"
    );
    harness.set_draft_text(&native_id, "Thu gui tat");
    assert_eq!(
        harness.check_send_message(&native_id),
        Err(DeskSendBlockReason::CapabilityDisabled("send_text"))
    );
    assert!(!can_mutate_crm(&native_id));
    assert!(!harness.can_mutate_active_crm());

    // Render CRM panel for read-only native Zalo thread: no write controls rendered
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(360., 640.),
            )),
            ..Default::default()
        },
        |ui| harness.render_crm(ui),
    );
    out.textures_delta.clear();
    let crm_labels: Vec<&str> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(crm_labels
        .iter()
        .any(|l| l.contains("CRM đang chờ đồng bộ Bridge")));
    assert!(!crm_labels.contains(&"Chốt WON"));
    assert!(!crm_labels.contains(&"Lưu"));

    // Switching UIN must clear previous selection, active conversation, and active messages
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888002".into(),
        user_name: "Zalo Account 2".into(),
        threads: vec![Thread {
            id: "3001".into(),
            name: "Khach Tai Khoan 2".into(),
            messages: vec![make_msg("m3", 1_735_689_800_000, "Hello 2", false)],
            ..Default::default()
        }],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    });
    assert_eq!(harness.selected_conv_id(), None);
    assert!(harness.active_conv().is_none());
    assert!(harness.active_messages().is_empty());
    let ids_after_switch: Vec<&str> = harness.threads().iter().map(|t| t.id.as_str()).collect();
    assert!(!ids_after_switch.contains(&native_id.as_str()));
    assert!(ids_after_switch.contains(&make_native_zalo_conv_id("888002", "3001").as_str()));
}

#[test]
fn zalo_outgoing_call_target_resolution_enforces_exact_identity_and_safety_guards() {
    use std::collections::HashSet;
    use zalo_rust::chat::Thread;
    use zalo_rust::citilap_bridge::{
        make_native_zalo_conv_id, resolve_zalo_call_target, DeskAccount, DeskConnectionInfo,
        DeskZaloCallBlockReason, DeskZaloCallContext, DeskZaloCallTarget, NativeZaloSnapshot,
    };

    let mut hidden_pres_thread = Thread {
        id: "2002".into(),
        name: "Hidden Pres".into(),
        is_group: false,
        ..Default::default()
    };
    hidden_pres_thread.presentation.hidden = true;

    let snap = NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Zalo Sale".into(),
        threads: vec![
            Thread {
                id: "2001".into(),
                name: "Khach Chuan".into(),
                is_group: false,
                ..Default::default()
            },
            hidden_pres_thread,
            Thread {
                id: "2003".into(),
                name: "Nhom Zalo".into(),
                is_group: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let active_acc = DeskAccount {
        id: "acc_z1".into(),
        name: "Zalo 1".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    };
    let paused_acc = DeskAccount {
        id: "acc_z_paused".into(),
        name: "Zalo Paused".into(),
        status: "PAUSED".into(),
        stop_flag: false,
    };
    let stopped_acc = DeskAccount {
        id: "acc_z_stopped".into(),
        name: "Zalo Stopped".into(),
        status: "ACTIVE".into(),
        stop_flag: true,
    };
    let conn_ok = DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 1".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some("888001".into()),
        perm_level: "safe".into(),
        enabled: true,
        status: "CONNECTED".into(),
    };
    let accounts = vec![active_acc, paused_acc, stopped_acc];
    let conns = vec![conn_ok];
    let empty_hidden = HashSet::new();

    let call_check = |logged_in: bool,
                      uin: &str,
                      switching: bool,
                      active_call: bool,
                      stop_all: bool,
                      sel: Option<&str>,
                      conv: Option<&DeskThread>,
                      conns_ref: &[DeskConnectionInfo],
                      hidden: &HashSet<String>| {
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: true,
            bootstrap_loaded: true,
            logged_in,
            current_uin: uin,
            account_switch_in_flight: switching,
            has_active_call: active_call,
            stop_all,
            selected_conv_id: sel,
            active_conv: conv,
            accounts: &accounts,
            connections: conns_ref,
            native_zalo: &snap,
            hidden_ids: hidden,
        })
    };

    // 1) Exact native Zalo 1-1 contact succeeds
    let native_id = make_native_zalo_conv_id("888001", "2001");
    let native_conv = DeskThread {
        id: native_id.clone(),
        customer_name: "Khach Chuan".into(),
        channel_type: "ZALO".into(),
        peer_kind: "PERSON".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Ok(DeskZaloCallTarget {
            partner_id: "2001".into(),
            partner_name: "Khach Chuan".into(),
            is_group: false,
        })
    );

    // 2) Exact Bridge-backed Zalo 1-1 contact matching current UIN & ACTIVE account succeeds
    let bridge_conv = DeskThread {
        id: "conv_br_z1".into(),
        customer_name: "Khach Bridge".into(),
        external_thread_id: "zalo:conn_z1:2001".into(),
        channel_type: "ZALO".into(),
        peer_kind: "PERSON".into(),
        account_id: "acc_z1".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some("conv_br_z1"), Some(&bridge_conv), &conns, &empty_hidden),
        Ok(DeskZaloCallTarget {
            partner_id: "2001".into(),
            partner_name: "Khach Bridge".into(),
            is_group: false,
        })
    );

    // 3) Safety rejections: STOP_ALL, logout, UIN switch/mismatch, active call, no selection, stale selection mismatch
    assert_eq!(
        call_check(true, "888001", false, false, true, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::StopAllActive)
    );
    assert_eq!(
        call_check(false, "888001", false, false, false, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::NotLoggedIn)
    );
    assert_eq!(
        call_check(true, "888002", false, false, false, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::UinOrConnectionMismatch)
    );
    assert_eq!(
        call_check(true, "888001", true, false, false, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::AccountSwitchInFlight)
    );
    assert_eq!(
        call_check(true, "888001", false, true, false, Some(&native_id), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::CallAlreadyActive)
    );
    assert_eq!(
        call_check(true, "888001", false, false, false, None, Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::NoSelectedConversation)
    );
    assert_eq!(
        call_check(true, "888001", false, false, false, Some("other_id"), Some(&native_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::NoSelectedConversation)
    );

    // 4) Non-Zalo, Group, Hidden (settings & presentation), PAUSED/stopped account, and name-only/missing connection all fail closed
    let fp_conv = DeskThread {
        id: "conv_fp".into(),
        customer_name: "Khach Chuan".into(),
        channel_type: "FANPAGE".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some("conv_fp"), Some(&fp_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::NotZaloConversation)
    );

    let grp_id = make_native_zalo_conv_id("888001", "2003");
    let grp_conv = DeskThread {
        id: grp_id.clone(),
        customer_name: "Nhom Zalo".into(),
        channel_type: "ZALO".into(),
        peer_kind: "GROUP".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some(&grp_id), Some(&grp_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::GroupCallUnsupported)
    );

    let mut ctx = DeskZaloCallContext {
        bridge_connected: true, bootstrap_loaded: true, logged_in: true,
        current_uin: "888001", account_switch_in_flight: false, has_active_call: false,
        stop_all: false, selected_conv_id: Some(&grp_id), active_conv: Some(&grp_conv),
        accounts: &accounts, connections: &conns, native_zalo: &snap, hidden_ids: &empty_hidden,
    };
    let resolve = zalo_rust::citilap_bridge::resolve_zalo_peer;
    let peer = resolve(&ctx, true).unwrap();
    assert!(peer.is_group);
    assert_eq!(peer.partner_id, "2003");
    ctx.stop_all = true;
    assert_eq!(resolve(&ctx, true), Err(DeskZaloCallBlockReason::StopAllActive));
    ctx.stop_all = false;
    ctx.current_uin = "999";
    assert!(resolve(&ctx, true).is_err());

    let hid_set = HashSet::from(["2001".to_string()]);
    assert_eq!(
        call_check(true, "888001", false, false, false, Some(&native_id), Some(&native_conv), &conns, &hid_set),
        Err(DeskZaloCallBlockReason::HiddenOrPinProtected)
    );
    let hid_pres_id = make_native_zalo_conv_id("888001", "2002");
    let hid_pres_conv = DeskThread {
        id: hid_pres_id.clone(),
        customer_name: "Hidden Pres".into(),
        channel_type: "ZALO".into(),
        peer_kind: "PERSON".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some(&hid_pres_id), Some(&hid_pres_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::HiddenOrPinProtected)
    );

    let paused_conv = DeskThread {
        id: "conv_paused".into(),
        customer_name: "Khach Chuan".into(),
        external_thread_id: "zalo:conn_z1:2001".into(),
        channel_type: "ZALO".into(),
        peer_kind: "PERSON".into(),
        account_id: "acc_z_paused".into(),
        ..Default::default()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some("conv_paused"), Some(&paused_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::AccountInactiveOrStopped)
    );

    let stopped_conv = DeskThread {
        account_id: "acc_z_stopped".into(),
        ..paused_conv.clone()
    };
    assert_eq!(
        call_check(true, "888001", false, false, false, Some("conv_paused"), Some(&stopped_conv), &conns, &empty_hidden),
        Err(DeskZaloCallBlockReason::AccountInactiveOrStopped)
    );

    assert_eq!(
        call_check(true, "888001", false, false, false, Some("conv_br_z1"), Some(&bridge_conv), &[], &empty_hidden),
        Err(DeskZaloCallBlockReason::UinOrConnectionMismatch)
    );

    // 5) Fail-closed when Bridge is disconnected or bootstrap not loaded (even if stop_all=false)
    assert_eq!(
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: false,
            bootstrap_loaded: true,
            logged_in: true,
            current_uin: "888001",
            account_switch_in_flight: false,
            has_active_call: false,
            stop_all: false,
            selected_conv_id: Some(&native_id),
            active_conv: Some(&native_conv),
            accounts: &accounts,
            connections: &conns,
            native_zalo: &snap,
            hidden_ids: &empty_hidden,
        }),
        Err(DeskZaloCallBlockReason::BridgeNotReady)
    );
    assert_eq!(
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: true,
            bootstrap_loaded: false,
            logged_in: true,
            current_uin: "888001",
            account_switch_in_flight: false,
            has_active_call: false,
            stop_all: false,
            selected_conv_id: Some(&native_id),
            active_conv: Some(&native_conv),
            accounts: &accounts,
            connections: &conns,
            native_zalo: &snap,
            hidden_ids: &empty_hidden,
        }),
        Err(DeskZaloCallBlockReason::BridgeNotReady)
    );

    // 6) native_zalo target is rejected when its UIN matches a PAUSED or stop_flag Bridge account
    let paused_uin_accounts = vec![DeskAccount {
        id: "acc_zalo_888001".into(),
        name: "Zalo 888001".into(),
        status: "PAUSED".into(),
        stop_flag: false,
    }];
    assert_eq!(
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: true,
            bootstrap_loaded: true,
            logged_in: true,
            current_uin: "888001",
            account_switch_in_flight: false,
            has_active_call: false,
            stop_all: false,
            selected_conv_id: Some(&native_id),
            active_conv: Some(&native_conv),
            accounts: &paused_uin_accounts,
            connections: &[],
            native_zalo: &snap,
            hidden_ids: &empty_hidden,
        }),
        Err(DeskZaloCallBlockReason::AccountInactiveOrStopped)
    );

    let stopped_via_conn_accounts = vec![DeskAccount {
        id: "acc_custom_z".into(),
        name: "Custom Zalo".into(),
        status: "ACTIVE".into(),
        stop_flag: true,
    }];
    let stopped_via_conn = vec![DeskConnectionInfo {
        id: "conn_custom_z".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Custom Zalo".into(),
        account_id: Some("acc_custom_z".into()),
        external_id: Some("888001".into()),
        perm_level: "safe".into(),
        enabled: false,
        status: "DISCONNECTED".into(),
    }];
    assert_eq!(
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: true,
            bootstrap_loaded: true,
            logged_in: true,
            current_uin: "888001",
            account_switch_in_flight: false,
            has_active_call: false,
            stop_all: false,
            selected_conv_id: Some(&native_id),
            active_conv: Some(&native_conv),
            accounts: &stopped_via_conn_accounts,
            connections: &stopped_via_conn,
            native_zalo: &snap,
            hidden_ids: &empty_hidden,
        }),
        Err(DeskZaloCallBlockReason::AccountInactiveOrStopped)
    );

    // Unrelated PAUSED account for a DIFFERENT UIN does NOT block calling on active UIN 888001
    let other_uin_paused = vec![DeskAccount {
        id: "acc_zalo_777000".into(),
        name: "Old Zalo".into(),
        status: "PAUSED".into(),
        stop_flag: true,
    }];
    assert_eq!(
        resolve_zalo_call_target(&DeskZaloCallContext {
            bridge_connected: true,
            bootstrap_loaded: true,
            logged_in: true,
            current_uin: "888001",
            account_switch_in_flight: false,
            has_active_call: false,
            stop_all: false,
            selected_conv_id: Some(&native_id),
            active_conv: Some(&native_conv),
            accounts: &other_uin_paused,
            connections: &[],
            native_zalo: &snap,
            hidden_ids: &empty_hidden,
        }),
        Ok(DeskZaloCallTarget {
            partner_id: "2001".into(),
            partner_name: "Khach Chuan".into(),
            is_group: false,
        })
    );
}

#[test]
fn unresolved_fanpage_task_info_safe_bridge_link_and_refresh_flow_never_unlock_or_resend() {
    use zalo_rust::citilap_bridge::{
        build_bridge_reconcile_action, build_bridge_system_tasks_url,
        format_unresolved_task_summary, DeskMessagesFetchMode, DeskUnresolvedSendTask,
    };

    // 1. Safe Bridge URL builder: allowlists loopback HTTP and HTTPS only, fixed static path, never leaks token
    assert_eq!(
        build_bridge_system_tasks_url("http://127.0.0.1:8080", "UNCERTAIN"),
        Ok("http://127.0.0.1:8080/system?task_status=UNCERTAIN".to_string())
    );
    assert_eq!(
        build_bridge_system_tasks_url("http://localhost:8080/", "PENDING"),
        Ok("http://localhost:8080/system?task_status=PENDING".to_string())
    );
    assert_eq!(
        build_bridge_system_tasks_url("https://bridge.citilap.vn", "UNCERTAIN"),
        Ok("https://bridge.citilap.vn/system?task_status=UNCERTAIN".to_string())
    );

    // Reject unsafe schemes, non-loopback HTTP, userinfo, query/fragment injection, path traversal, bad status
    assert!(build_bridge_system_tasks_url("http://evil.example.com", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("javascript:alert(1)", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("file:///etc/passwd", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("http://admin:secret@127.0.0.1:8080", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("http://127.0.0.1:8080?token=leak", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("http://127.0.0.1:8080#frag", "UNCERTAIN").is_err());
    assert!(build_bridge_system_tasks_url("http://127.0.0.1:8080", "RESOLVE").is_err());

    // 2. Action labels and real paths for UNCERTAIN vs PENDING
    let uncertain_task = DeskUnresolvedSendTask {
        task_id: "tsk_hum_old_crash_01".into(),
        status: "UNCERTAIN".into(),
        origin: "HUMAN".into(),
        created_at: "2026-12-22T02:00:00Z".into(),
        created_at_vn: "09:00 22/12".into(),
        error_message: "META_TEXT_SEND_UNCERTAIN:ReadTimeout".into(),
        has_provider_receipt: false,
        lease_generation: None,
    };
    assert_eq!(
        build_bridge_reconcile_action("http://127.0.0.1:8080", Some(&uncertain_task)),
        Ok((
            "Mở đối soát trên Bridge",
            "http://127.0.0.1:8080/system?task_status=UNCERTAIN".to_string()
        ))
    );

    let pending_task = DeskUnresolvedSendTask {
        task_id: "tsk_hum_pending_02".into(),
        status: "PENDING".into(),
        origin: "HUMAN".into(),
        created_at: "2026-12-22T02:05:00Z".into(),
        created_at_vn: "09:05 22/12".into(),
        error_message: String::new(),
        has_provider_receipt: false,
        lease_generation: None,
    };
    assert_eq!(
        build_bridge_reconcile_action("http://127.0.0.1:8080", Some(&pending_task)),
        Ok((
            "Xem tin đang chờ trên Bridge",
            "http://127.0.0.1:8080/system?task_status=PENDING".to_string()
        ))
    );

    let leased_task = DeskUnresolvedSendTask {
        task_id: "tsk_hum_leased_03".into(),
        status: "LEASED".into(),
        origin: "HUMAN".into(),
        created_at: "2026-12-22T02:06:00Z".into(),
        created_at_vn: "09:06 22/12".into(),
        error_message: String::new(),
        has_provider_receipt: false,
        lease_generation: None,
    };
    assert_eq!(
        build_bridge_reconcile_action("http://127.0.0.1:8080", Some(&leased_task)),
        Ok((
            "Mở Hệ thống Bridge",
            "http://127.0.0.1:8080/system?task_status=ALL".to_string()
        ))
    );

    let sending_task = DeskUnresolvedSendTask {
        task_id: "tsk_hum_sending_04".into(),
        status: "SENDING".into(),
        origin: "HUMAN".into(),
        created_at: "2026-12-22T02:07:00Z".into(),
        created_at_vn: "09:07 22/12".into(),
        error_message: String::new(),
        has_provider_receipt: false,
        lease_generation: None,
    };
    assert_eq!(
        build_bridge_reconcile_action("http://127.0.0.1:8080", Some(&sending_task)),
        Ok((
            "Mở Hệ thống Bridge",
            "http://127.0.0.1:8080/system?task_status=ALL".to_string()
        ))
    );

    // 3. Summary displays real task_id, time, safe reason, and redacts any accidental secret token
    let summary = format_unresolved_task_summary(&uncertain_task);
    assert!(summary.contains("tsk_hum_old_crash_01"));
    assert!(summary.contains("09:00 22/12"));
    assert!(summary.contains("META_TEXT_SEND_UNCERTAIN:ReadTimeout"));

    let leaky_task = DeskUnresolvedSendTask {
        task_id: "tsk_hum_secret_03".into(),
        status: "UNCERTAIN".into(),
        error_message: "failed with access_token=EAAB_SECRET_999".into(),
        ..Default::default()
    };
    let redacted = format_unresolved_task_summary(&leaky_task);
    assert!(redacted.contains("tsk_hum_secret_03"));
    assert!(!redacted.contains("EAAB_SECRET_999"));
    assert!(!redacted.contains("access_token"));

    // 4. Server unresolved task stays strictly fail-closed: cannot unlock locally, cannot resend
    let mut conv_blocked = sample_thread("conv_fp_old_crash");
    conv_blocked.has_unresolved_send = true;
    conv_blocked.previous_send_uncertain = true;
    conv_blocked.unresolved_send_task = Some(uncertain_task.clone());
    conv_blocked.unresolved_send_count = 1;
    conv_blocked.capabilities.send_text = false;

    let mut state = ready_state_with(conv_blocked.clone());
    state.draft_mut("conv_fp_old_crash").text = "Tin nhắn mới từ Sale".to_string();

    assert!(state.is_uncertain_blocked("conv_fp_old_crash"));
    assert_eq!(
        state.prepare_send_message("conv_fp_old_crash", "Sale"),
        Err(DeskSendBlockReason::UncertainPending)
    );
    assert!(
        !state.acknowledge_local_uncertain("conv_fp_old_crash"),
        "server UNCERTAIN task without evidence must never be unlocked locally"
    );

    // 5. After operator reconciles on Bridge, refresh (GET) verifies cleared state and allows a new send
    let (cid, seq, mode) = state
        .begin_delta_refresh_messages(10)
        .expect("refresh is allowed while blocked");
    assert_eq!(cid, "conv_fp_old_crash");
    assert!(matches!(mode, DeskMessagesFetchMode::Initial | DeskMessagesFetchMode::Delta { .. }));

    let mut conv_resolved = sample_thread("conv_fp_old_crash");
    conv_resolved.has_unresolved_send = false;
    conv_resolved.previous_send_uncertain = false;
    conv_resolved.unresolved_send_task = None;
    conv_resolved.unresolved_send_count = 0;
    conv_resolved.capabilities.send_text = true;

    let eff = state.apply_messages_loaded_with_mode(
        seq,
        &mode,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_resolved,
            ..Default::default()
        },
    );
    assert!(matches!(eff, MessagesLoadedEffect::Applied { .. }));
    assert!(!state.is_uncertain_blocked("conv_fp_old_crash"));

    let new_req = state
        .prepare_send_message("conv_fp_old_crash", "Sale")
        .expect("new HUMAN send allowed after verified server reconciliation");
    assert_eq!(new_req.text, "Tin nhắn mới từ Sale");
    assert!(is_valid_client_request_id(&new_req.client_request_id));
}

#[test]
fn acknowledge_local_uncertain_fails_closed_when_inactive_or_server_unresolved() {
    use zalo_rust::citilap_bridge::DeskThreadsResponse;

    let conv_a = sample_thread("conv_ack_a");
    let conv_b = sample_thread("conv_ack_b");
    let mut state = ready_state_with(conv_a.clone());

    state.draft_mut("conv_ack_a").text = "Bao gia".to_string();
    let req_a = state
        .prepare_send_message("conv_ack_a", "Sale")
        .expect("send A");
    state.apply_send_result(
        "conv_ack_a",
        OutboundActionKind::SendMessage,
        &req_a.client_request_id,
        classify_transport_error(true, false, "timeout"),
    );
    assert!(state.is_uncertain_blocked("conv_ack_a"));

    let _seq_b = state.select_thread("conv_ack_b".to_string());
    assert!(
        !state.acknowledge_local_uncertain("conv_ack_a"),
        "must fail closed when active_conv != Some(conv_id)"
    );
    assert!(state.is_uncertain_blocked("conv_ack_a"));

    let mut conv_a_srv = conv_a.clone();
    conv_a_srv.has_unresolved_send = true;
    let threads_seq = state.begin_fetch_threads(false);
    assert!(state.apply_threads_loaded(
        threads_seq,
        false,
        &DeskThreadsResponse {
            ok: true,
            threads: vec![conv_a_srv, conv_b],
            ..Default::default()
        },
    ));
    let seq_a_stale = state.select_thread("conv_ack_a".to_string());
    state.active_conv = Some(conv_a.clone());
    assert!(
        !state.acknowledge_local_uncertain("conv_ack_a"),
        "must fail closed when known server thread state is unresolved even if active_conv is stale"
    );
    assert!(state.is_uncertain_blocked("conv_ack_a"));

    state.apply_messages_loaded(
        seq_a_stale,
        DeskThreadDetailResponse {
            ok: true,
            conversation: conv_a,
            ..Default::default()
        },
    );
    assert!(state.acknowledge_local_uncertain("conv_ack_a"));
    assert!(!state.is_uncertain_blocked("conv_ack_a"));
}

#[test]
fn native_zalo_routing_states_report_accurate_block_reasons() {
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        build_native_zalo_thread_and_messages, DeskAccount, DeskConnectionInfo,
        NativeZaloSnapshot, NATIVE_ZALO_CONN_READONLY_REASON, NATIVE_ZALO_PAUSED_REASON,
        NATIVE_ZALO_READONLY_REASON, NATIVE_ZALO_READY_HANDOFF_LABEL, NATIVE_ZALO_STOP_ALL_REASON,
        NATIVE_ZALO_SYNCING_REASON,
    };

    let snap = NativeZaloSnapshot {
        logged_in: true,
        user_uin: "900100".into(),
        user_name: "Sale 900".into(),
        threads: vec![Thread {
            id: "7001".into(),
            name: "Khách Test".into(),
            messages: vec![ChatMessage {
                id: "m1".into(),
                ts: 1_735_689_600_000,
                text: "Xin chào".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    };
    let make_conn = |perm: &str, enabled: bool| {
        vec![DeskConnectionInfo {
            id: "conn_900".into(),
            connector_type: "zalo_ctdozlite".into(),
            label: "Zalo 900".into(),
            account_id: Some("acc_900".into()),
            external_id: Some("900100".into()),
            perm_level: perm.into(),
            enabled,
            status: "CONNECTED".into(),
        }]
    };
    let make_acc = |status: &str, stop_flag: bool| {
        vec![DeskAccount {
            id: "acc_900".into(),
            name: "Sale 900".into(),
            status: status.into(),
            stop_flag,
        }]
    };

    let (ready_safe, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("safe", true), &make_acc("ACTIVE", false), false)
            .expect("ready safe");
    assert_eq!(ready_safe.handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
    assert_eq!(ready_safe.send_block_reason, NATIVE_ZALO_SYNCING_REASON);
    assert!(!ready_safe.capabilities.send_text);

    let (ready_full, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("full", true), &make_acc("ACTIVE", false), false)
            .expect("ready full");
    assert_eq!(ready_full.handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
    assert_eq!(ready_full.send_block_reason, NATIVE_ZALO_SYNCING_REASON);

    let (paused, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("safe", true), &make_acc("PAUSED", false), false)
            .expect("paused");
    assert_eq!(paused.handoff_label, "Zalo · Tạm dừng");
    assert_eq!(paused.send_block_reason, NATIVE_ZALO_PAUSED_REASON);

    let (stopped_flag, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("full", true), &make_acc("ACTIVE", true), false)
            .expect("stop_flag");
    assert_eq!(stopped_flag.send_block_reason, NATIVE_ZALO_PAUSED_REASON);

    let (ro_conn, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("readonly", true), &make_acc("ACTIVE", false), false)
            .expect("readonly conn");
    assert_eq!(ro_conn.handoff_label, NATIVE_ZALO_READY_HANDOFF_LABEL);
    assert_eq!(ro_conn.send_block_reason, NATIVE_ZALO_CONN_READONLY_REASON);

    let (stop_all_conv, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("full", true), &make_acc("ACTIVE", false), true)
            .expect("stop all");
    assert_eq!(stop_all_conv.send_block_reason, NATIVE_ZALO_STOP_ALL_REASON);

    let (disabled_conn, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &make_conn("full", false), &make_acc("ACTIVE", false), false)
            .expect("disabled conn");
    assert_eq!(disabled_conn.send_block_reason, NATIVE_ZALO_READONLY_REASON);

    let (no_conn, _) =
        build_native_zalo_thread_and_messages(&snap, "7001", &[], &make_acc("ACTIVE", false), false)
            .expect("no conn");
    assert_eq!(no_conn.send_block_reason, NATIVE_ZALO_READONLY_REASON);
}

#[test]
fn zalo_thread_ensured_upserts_migrates_draft_and_switches_selection_and_failure_preserves_draft() {
    use eframe::egui;
    use serde_json::json;
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        build_ensure_zalo_thread_body, collect_recent_zalo_ensure_messages,
        make_native_zalo_conv_id, parse_ensure_zalo_thread_response, DeskAccount,
        DeskConnectionInfo, DeskEvent, DeskMessage, DeskNote, DeskTag, NativeZaloSnapshot,
    };
    use zalo_rust::gui::DeskNativeZaloTestHarness;

    let mut msgs = Vec::new();
    for i in 0..60 {
        msgs.push(ChatMessage {
            id: format!("m_{i:02}"),
            ts: 1_735_689_000_000 + i,
            text: format!("Tin số {i}"),
            history_source: if i == 55 {
                Some(json!({"source": "archive"}))
            } else {
                None
            },
            ..Default::default()
        });
    }
    msgs.push(ChatMessage {
        id: "backup:ignored".into(),
        ts: 1_735_689_999_999,
        text: "Bỏ qua backup".into(),
        backup_local_id: Some("loc_1".into()),
        ..Default::default()
    });
    let raw_thread = Thread {
        id: "2001".into(),
        name: "Khách Đồng Bộ".into(),
        is_group: false,
        messages: msgs,
        ..Default::default()
    };
    let ensure_msgs = collect_recent_zalo_ensure_messages("888001", &raw_thread, 50);
    assert_eq!(ensure_msgs.len(), 50);
    assert_eq!(ensure_msgs[0].msg_id, "m_10");
    assert_eq!(ensure_msgs[49].msg_id, "m_59");
    assert!(ensure_msgs.iter().any(|m| m.msg_id == "m_55"));
    assert!(!ensure_msgs.iter().any(|m| m.msg_id.starts_with("backup:")));

    let body = build_ensure_zalo_thread_body("888001", "2001", "Khách Đồng Bộ", false, &ensure_msgs);
    assert_eq!(body["uin"], "888001");
    assert_eq!(body["thread_id"], "2001");
    assert_eq!(body["messages"].as_array().map(|a| a.len()), Some(50));

    let parsed_conv = parse_ensure_zalo_thread_response(
        200,
        &json!({
            "ok": true,
            "conversation": { "id": "conv_br_2001", "channel_type": "ZALO" },
            "messages": [],
            "tags": [],
            "notes": []
        })
        .to_string(),
    )
    .expect("parse conversation key");
    assert_eq!(parsed_conv.conversation.id, "conv_br_2001");

    let parsed_alias = parse_ensure_zalo_thread_response(
        200,
        &json!({
            "ok": true,
            "thread": { "id": "conv_br_alias", "channel_type": "ZALO" },
            "messages": [],
            "tags": [],
            "notes": []
        })
        .to_string(),
    )
    .expect("parse thread alias");
    assert_eq!(parsed_alias.conversation.id, "conv_br_alias");

    assert!(parse_ensure_zalo_thread_response(404, r#"{"detail":"Không tìm thấy kết nối"}"#)
        .is_err_and(|e| e.contains("Không tìm thấy")));

    let conns = vec![DeskConnectionInfo {
        id: "conn_z1".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo 1".into(),
        account_id: Some("acc_z1".into()),
        external_id: Some("888001".into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    }];
    let accounts = vec![DeskAccount {
        id: "acc_z1".into(),
        name: "Sale Zalo 1".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    }];
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), conns);
    harness.set_accounts_and_stop_all(accounts, false);
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888001".into(),
        user_name: "Sale Zalo 1".into(),
        threads: vec![raw_thread],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    });

    let native_id = make_native_zalo_conv_id("888001", "2001");
    harness.select_thread(&native_id);
    harness.set_draft_text(&native_id, "Em báo giá X1 Carbon ạ");
    harness.set_draft_media_ids(&native_id, vec!["asset_1".into()]);

    let ctx = egui::Context::default();
    let gen_cur = harness.current_ensure_zalo_generation();
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsureFailed {
            native_conv_id: native_id.clone(),
            generation: gen_cur,
            error: "Lỗi tạm thời khi đồng bộ".into(),
        },
    );
    assert_eq!(harness.status_banner(), ("Lỗi tạm thời khi đồng bộ", true));
    assert_eq!(harness.selected_conv_id(), Some(native_id.as_str()));
    assert_eq!(harness.draft_text(&native_id), "Em báo giá X1 Carbon ạ");
    assert_eq!(harness.draft_media_ids(&native_id), vec!["asset_1"]);
    assert_eq!(harness.active_messages().len(), 61);

    let ensured = DeskThread {
        id: "conv_br_2001".into(),
        customer_name: "Khách Đồng Bộ".into(),
        external_thread_id: "zalo:conn_z1:2001".into(),
        channel_type: "ZALO".into(),
        channel_short: "Zalo".into(),
        account_id: "acc_z1".into(),
        handoff_state: "HUMAN_ACTIVE".into(),
        handoff_version: Some(2),
        context_version: Some(3),
        capabilities: DeskCapabilities {
            send_text: true,
            send_media: true,
            ..Default::default()
        },
        ..Default::default()
    };
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsured {
            native_conv_id: native_id.clone(),
            generation: gen_cur,
            thread: Box::new(ensured),
            messages: vec![DeskMessage {
                id: "m_br_1".into(),
                sender_origin: "CUSTOMER".into(),
                content_text: "Tin số 59".into(),
                ..Default::default()
            }],
            tags: vec![DeskTag {
                key: "hot".into(),
                label: "Khách nét".into(),
                color: "#22c55e".into(),
            }],
            notes: vec![DeskNote {
                id: "n1".into(),
                author: "Sale".into(),
                note_text: "Ưu tiên gửi video".into(),
                created_at_vn: "12:00 22/12".into(),
            }],
            has_more: false,
            next_cursor: None,
            latest_cursor: None,
            delivery_updates: HashMap::new(),
        },
    );

    assert_eq!(harness.selected_conv_id(), Some("conv_br_2001"));
    assert!(harness.threads().iter().any(|t| t.id == "conv_br_2001"));
    assert!(!harness.threads().iter().any(|t| t.id == native_id));
    assert_eq!(harness.draft_text(&native_id), "");
    assert_eq!(harness.draft_text("conv_br_2001"), "Em báo giá X1 Carbon ạ");
    assert_eq!(harness.draft_media_ids("conv_br_2001"), vec!["asset_1"]);
    assert_eq!(harness.active_messages().len(), 1);
    assert_eq!(harness.active_messages()[0].id, "m_br_1");
    assert_eq!(harness.tags().len(), 1);
    assert_eq!(harness.notes().len(), 1);
    assert!(harness.check_send_message("conv_br_2001").is_ok());
}

#[test]
fn ensure_zalo_generation_fencing_disconnect_cleanup_and_background_upsert() {
    use eframe::egui;
    use std::collections::{HashMap, HashSet};
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        make_native_zalo_conv_id, DeskAccount, DeskBootstrap, DeskCmd, DeskConnectionInfo,
        DeskEvent, NativeZaloSnapshot,
    };
    use zalo_rust::gui::DeskNativeZaloTestHarness;

    let conns = vec![DeskConnectionInfo {
        id: "conn_z_fence".into(),
        connector_type: "zalo_ctdozlite".into(),
        label: "Zalo Fence".into(),
        account_id: Some("acc_z_fence".into()),
        external_id: Some("888777".into()),
        perm_level: "full".into(),
        enabled: true,
        status: "CONNECTED".into(),
    }];
    let accounts = vec![DeskAccount {
        id: "acc_z_fence".into(),
        name: "Sale Fence".into(),
        status: "ACTIVE".into(),
        stop_flag: false,
    }];
    let mut harness = DeskNativeZaloTestHarness::new(Vec::new(), conns.clone());
    harness.set_accounts_and_stop_all(accounts.clone(), false);
    let cmd_rx = harness.attach_mock_cmd_channel();
    harness.sync_native(NativeZaloSnapshot {
        logged_in: true,
        user_uin: "888777".into(),
        user_name: "Sale Fence".into(),
        threads: vec![Thread {
            id: "4001".into(),
            name: "Khách Fencing".into(),
            messages: vec![ChatMessage {
                id: "mf1".into(),
                ts: 1_735_689_600_000,
                text: "Xin chào".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        pinned_ids: Vec::new(),
        hidden_ids: HashSet::new(),
        unread_counts: HashMap::new(),
    });

    let native_id = make_native_zalo_conv_id("888777", "4001");
    harness.select_thread(&native_id);
    harness.set_draft_text(&native_id, "Bản nháp fencing");
    assert!(harness.is_ensuring_native_zalo(&native_id));
    let gen_1 = match cmd_rx.try_recv().expect("first EnsureZaloThread cmd") {
        DeskCmd::EnsureZaloThread {
            native_conv_id,
            generation,
            ..
        } => {
            assert_eq!(native_conv_id, native_id);
            generation
        }
        _ => panic!("expected EnsureZaloThread"),
    };

    let ctx = egui::Context::default();
    harness.apply_event_for_test(&ctx, DeskEvent::Connected(false));
    assert!(!harness.is_ensuring_native_zalo(&native_id));
    assert_ne!(harness.current_ensure_zalo_generation(), gen_1);

    let stale_thread = DeskThread {
        id: "conv_stale".into(),
        customer_name: "Stale".into(),
        external_thread_id: "zalo:conn_z_fence:4001".into(),
        channel_type: "ZALO".into(),
        channel_short: "Zalo".into(),
        account_id: "acc_z_fence".into(),
        ..Default::default()
    };
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsured {
            native_conv_id: native_id.clone(),
            generation: gen_1,
            thread: Box::new(stale_thread.clone()),
            messages: Vec::new(),
            tags: Vec::new(),
            notes: Vec::new(),
            has_more: false,
            next_cursor: None,
            latest_cursor: None,
            delivery_updates: HashMap::new(),
        },
    );
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsureFailed {
            native_conv_id: native_id.clone(),
            generation: gen_1,
            error: "stale error must be ignored".into(),
        },
    );
    assert!(harness.bridge_thread_ids().is_empty());
    assert_eq!(harness.status_banner(), ("", false));
    assert_eq!(harness.selected_conv_id(), Some(native_id.as_str()));
    assert_eq!(harness.draft_text(&native_id), "Bản nháp fencing");

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    assert!(harness.is_ensuring_native_zalo(&native_id));
    let gen_2 = match cmd_rx.try_recv().expect("re-dispatched EnsureZaloThread after reconnect") {
        DeskCmd::EnsureZaloThread { generation, .. } => generation,
        _ => panic!("expected EnsureZaloThread"),
    };
    assert_ne!(gen_2, gen_1);

    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: false,
            ..Default::default()
        }),
    );
    assert!(!harness.is_ensuring_native_zalo(&native_id));
    assert_ne!(harness.current_ensure_zalo_generation(), gen_2);
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsured {
            native_conv_id: native_id.clone(),
            generation: gen_2,
            thread: Box::new(stale_thread),
            messages: Vec::new(),
            tags: Vec::new(),
            notes: Vec::new(),
            has_more: false,
            next_cursor: None,
            latest_cursor: None,
            delivery_updates: HashMap::new(),
        },
    );
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsureFailed {
            native_conv_id: native_id.clone(),
            generation: gen_2,
            error: "stale bootstrap error".into(),
        },
    );
    assert!(harness.bridge_thread_ids().is_empty());
    assert_eq!(harness.status_banner(), ("", false));

    harness.apply_event_for_test(&ctx, DeskEvent::Connected(true));
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            accounts,
            connections: conns,
            ..Default::default()
        }),
    );
    let gen_3 = match cmd_rx.try_recv().expect("EnsureZaloThread after healthy bootstrap") {
        DeskCmd::EnsureZaloThread { generation, .. } => generation,
        _ => panic!("expected EnsureZaloThread"),
    };
    assert_ne!(gen_3, gen_2);

    harness.select_thread("conv_other");
    assert_eq!(harness.selected_conv_id(), Some("conv_other"));

    let bg_thread = DeskThread {
        id: "conv_br_4001".into(),
        customer_name: "Khách Fencing".into(),
        external_thread_id: "zalo:conn_z_fence:4001".into(),
        channel_type: "ZALO".into(),
        channel_short: "Zalo".into(),
        account_id: "acc_z_fence".into(),
        ..Default::default()
    };
    harness.apply_event_for_test(
        &ctx,
        DeskEvent::ZaloThreadEnsured {
            native_conv_id: native_id.clone(),
            generation: gen_3,
            thread: Box::new(bg_thread),
            messages: Vec::new(),
            tags: Vec::new(),
            notes: Vec::new(),
            has_more: false,
            next_cursor: None,
            latest_cursor: None,
            delivery_updates: HashMap::new(),
        },
    );
    assert!(!harness.is_ensuring_native_zalo(&native_id));
    assert_eq!(harness.bridge_thread_ids(), vec!["conv_br_4001".to_string()]);
    assert_eq!(harness.draft_text(&native_id), "");
    assert_eq!(harness.draft_text("conv_br_4001"), "Bản nháp fencing");
    assert_eq!(harness.selected_conv_id(), Some("conv_other"));
}

#[test]
fn zalo_ensure_and_push_strings_clamp_on_utf8_boundaries() {
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        build_ensure_zalo_thread_body, clamp_utf8_str, collect_recent_zalo_ensure_messages,
        MAX_ZALO_ENSURE_THREAD_NAME_BYTES, MAX_ZALO_MSG_IMAGE_URL_BYTES,
        MAX_ZALO_MSG_SENDER_NAME_BYTES, MAX_ZALO_MSG_TEXT_BYTES, MAX_ZALO_MSG_THREAD_NAME_BYTES,
    };

    let long_name = "Khách hàng Việt Nam ăâđêôơư ".repeat(20);
    let long_sender = "Người gửi Tiếng Việt ệồữ ".repeat(20);
    let long_text = "Nội dung bảo hành ThinkPad — đắt giá nhất! ".repeat(600);
    let long_url = format!("https://photo-stal-zpg.zdn.vn/{}", "a".repeat(2500));

    let clamped_name = clamp_utf8_str(&long_name, MAX_ZALO_ENSURE_THREAD_NAME_BYTES);
    assert!(clamped_name.len() <= MAX_ZALO_ENSURE_THREAD_NAME_BYTES);
    assert!(std::str::from_utf8(clamped_name.as_bytes()).is_ok());

    let raw_thread = Thread {
        id: "5001".into(),
        name: long_name.clone(),
        is_group: false,
        messages: vec![ChatMessage {
            id: "mlong1".into(),
            ts: 1_735_689_600_000,
            sender: long_sender,
            text: long_text,
            photo_original_url: Some(long_url),
            ..Default::default()
        }],
        ..Default::default()
    };

    let msgs = collect_recent_zalo_ensure_messages("888001", &raw_thread, 50);
    assert_eq!(msgs.len(), 1);
    assert!(msgs[0].thread_name.as_deref().is_some_and(|s| s.len() <= MAX_ZALO_MSG_THREAD_NAME_BYTES));
    assert!(msgs[0].sender_name.as_deref().is_some_and(|s| s.len() <= MAX_ZALO_MSG_SENDER_NAME_BYTES));
    assert!(msgs[0].text.len() <= MAX_ZALO_MSG_TEXT_BYTES);
    assert!(msgs[0].image_url.as_deref().is_some_and(|s| s.len() <= MAX_ZALO_MSG_IMAGE_URL_BYTES));

    let body = build_ensure_zalo_thread_body("888001", "5001", &long_name, false, &msgs);
    let body_name = body["thread_name"].as_str().expect("thread_name str");
    assert!(body_name.len() <= MAX_ZALO_ENSURE_THREAD_NAME_BYTES);
    let body_msg = &body["messages"][0];
    assert!(body_msg["threadName"].as_str().is_some_and(|s| s.len() <= MAX_ZALO_MSG_THREAD_NAME_BYTES));
    assert!(body_msg["senderName"].as_str().is_some_and(|s| s.len() <= MAX_ZALO_MSG_SENDER_NAME_BYTES));
    assert!(body_msg["text"].as_str().is_some_and(|s| s.len() <= MAX_ZALO_MSG_TEXT_BYTES));
    assert!(body_msg["imageUrl"].as_str().is_some_and(|s| s.len() <= MAX_ZALO_MSG_IMAGE_URL_BYTES));
}
