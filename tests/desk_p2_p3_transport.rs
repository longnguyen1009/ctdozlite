//! Offline P2/P3 transport regression tests for image upload, SSRF-hardened image fetch,
//! quote send/fingerprint/per-thread guards, and SSE Last-Event-ID resync.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde_json::json;
use zalo_rust::citilap_bridge::{
    build_send_message_body, build_sse_headers, decode_bounded_color_image,
    detect_allowed_image_mime, is_public_ip, is_trusted_cdn_host, is_valid_client_request_id,
    parse_post_delivery_outcome, parse_sse_frames, read_and_validate_upload_image,
    resolve_image_fetch_target, DeskBootstrap, DeskCapabilities, DeskImageFetchTarget,
    DeskMediaAsset, DeskMessage, DeskSafetyState, DeskSendBlockReason, DeskSseAction, DeskThread,
    DeskThreadDetailResponse, MessagesLoadedEffect, OutboundActionKind, MAX_FETCH_IMAGE_BYTES,
    MAX_UPLOAD_IMAGE_BYTES,
};

fn valid_tiny_png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("encode tiny png");
    out.into_inner()
}

fn oversized_dimension_png_header() -> Vec<u8> {
    let mut bytes = valid_tiny_png_bytes();
    let bad_width: u32 = 8192;
    bytes[16..20].copy_from_slice(&bad_width.to_be_bytes());
    bytes
}

fn quote_ready_state() -> DeskSafetyState {
    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        stop_all: false,
        ..Default::default()
    });
    let conv = DeskThread {
        id: "conv_q1".to_string(),
        customer_name: "Khach Zalo".to_string(),
        external_thread_id: "zalo:conn1:peer1".to_string(),
        channel_type: "ZALO".to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        handoff_version: Some(2),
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
    };
    let seq = state.select_thread("conv_q1".to_string());
    let detail = DeskThreadDetailResponse {
        ok: true,
        conversation: conv,
        messages: vec![
            DeskMessage {
                id: "msg_quotable".to_string(),
                external_msg_id: "9876543210".to_string(),
                can_quote: true,
                content_kind: "TEXT".to_string(),
                content_text: "Gia bao nhieu?".to_string(),
                ..Default::default()
            },
            DeskMessage {
                id: "msg_noquote".to_string(),
                external_msg_id: "img_non_decimal".to_string(),
                can_quote: false,
                content_kind: "IMAGE".to_string(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert!(matches!(
        state.apply_messages_loaded(seq, detail),
        MessagesLoadedEffect::Applied { .. }
    ));
    state
}

#[test]
fn upload_image_validates_magic_bytes_and_20mb_cap() {
    let png = valid_tiny_png_bytes();
    assert_eq!(detect_allowed_image_mime(&png), Some("image/png"));
    assert_eq!(
        detect_allowed_image_mime(&[0xff, 0xd8, 0xff, 0xe0]),
        Some("image/jpeg")
    );
    assert_eq!(
        detect_allowed_image_mime(b"RIFF\x24\x00\x00\x00WEBP"),
        Some("image/webp")
    );
    assert_eq!(detect_allowed_image_mime(b"GIF89a......"), None);
    assert_eq!(detect_allowed_image_mime(b"<svg></svg>"), None);

    let dir = tempfile::tempdir().expect("tempdir");

    let ok_path = dir.path().join("ok.png");
    std::fs::write(&ok_path, &png).expect("write png");
    let (bytes, mime) = read_and_validate_upload_image(&ok_path).expect("valid png passes");
    assert_eq!(mime, "image/png");
    assert_eq!(bytes, png);

    let bad_path = dir.path().join("bad.txt");
    std::fs::write(&bad_path, b"not an image").expect("write txt");
    assert!(read_and_validate_upload_image(&bad_path).is_err());

    let empty_path = dir.path().join("empty.png");
    std::fs::write(&empty_path, b"").expect("write empty");
    assert!(read_and_validate_upload_image(&empty_path).is_err());

    let big_path = dir.path().join("too_big.png");
    let mut big = std::fs::File::create(&big_path).expect("create big");
    big.write_all(&png).expect("write header");
    big.set_len((MAX_UPLOAD_IMAGE_BYTES as u64) + 1)
        .expect("set len > 20MB");
    assert!(read_and_validate_upload_image(&big_path).is_err());

    let asset: DeskMediaAsset = serde_json::from_value(json!({
        "id": "ast_upload_1",
        "title": "Anh dinh kem",
        "url": "/api/media/files/ast_upload_1"
    }))
    .expect("deserialize uploaded asset");
    assert_eq!(asset.id, "ast_upload_1");
    assert_eq!(asset.url, "/api/media/files/ast_upload_1");
}

#[test]
fn fetch_image_ssrf_allowlist_relative_paths_public_ip_and_bounded_decode() {
    let base = "http://127.0.0.1:8080";

    assert_eq!(
        resolve_image_fetch_target(base, "/api/media/files/ast_123.png"),
        Ok(DeskImageFetchTarget::BridgeRelative {
            full_url: "http://127.0.0.1:8080/api/media/files/ast_123.png".to_string()
        })
    );
    assert_eq!(
        resolve_image_fetch_target(base, "/api/media/inbound/img_abc-1.webp"),
        Ok(DeskImageFetchTarget::BridgeRelative {
            full_url: "http://127.0.0.1:8080/api/media/inbound/img_abc-1.webp".to_string()
        })
    );

    for bad_rel in [
        "/api/media/files/../secret",
        "/api/media/files/a/b",
        "/api/media/files/a?token=1",
        "/api/media/files/a%2fb",
        "/api/media/files/",
        "/api/desk/v1/bootstrap",
        "//evil.com/x.png",
    ] {
        assert!(
            resolve_image_fetch_target(base, bad_rel).is_err(),
            "relative path must fail closed: {bad_rel}"
        );
    }

    for ok_cdn in [
        "https://f10-zpg-r.zdn.vn/1234/photo.jpg",
        "https://zdn.vn/photo.png",
        "https://scontent.fsgn5-2.fna.fbcdn.net/v/t1.jpg?oh=123",
        "https://content.pancake.vn/1/a.webp",
        "https://p16-sign-va.tiktokcdn.com/img.jpeg",
    ] {
        assert!(
            matches!(
                resolve_image_fetch_target(base, ok_cdn),
                Ok(DeskImageFetchTarget::TrustedCdnHttps { .. })
            ),
            "trusted CDN should pass: {ok_cdn}"
        );
    }

    for bad_ext in [
        "http://f10.zdn.vn/photo.jpg",
        "https://evilzdn.vn/photo.jpg",
        "https://zdn.vn.evil.com/photo.jpg",
        "https://user:pass@f10.zdn.vn/photo.jpg",
        "https://f10.zdn.vn:8443/photo.jpg",
        "https://127.0.0.1/photo.jpg",
        "https://169.254.169.254/latest/meta-data",
        "https://[::1]/photo.jpg",
        "https://localhost/photo.jpg",
        "https://internal.local/photo.jpg",
        "https://example.com/photo.jpg",
        "file:///C:/Windows/win.ini",
        "data:image/png;base64,AAAA",
    ] {
        assert!(
            resolve_image_fetch_target(base, bad_ext).is_err(),
            "unsafe URL must be rejected: {bad_ext}"
        );
    }

    assert!(is_trusted_cdn_host("cdn.fbcdn.net"));
    assert!(!is_trusted_cdn_host("notfbcdn.net"));
    assert!(!is_trusted_cdn_host("fbcdn.net.attacker.test"));

    for priv_ip in [
        IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
        IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)),
        IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1)),
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)),
        IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
        IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)),
        IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)),
        IpAddr::V4(Ipv4Addr::new(224, 0, 0, 1)),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::UNSPECIFIED),
        IpAddr::V6("fc00::1".parse().expect("ula")),
        IpAddr::V6("fe80::1".parse().expect("link-local")),
        IpAddr::V6("::ffff:127.0.0.1".parse().expect("v4-mapped loopback")),
        IpAddr::V6("::ffff:10.0.0.5".parse().expect("v4-mapped private")),
    ] {
        assert!(!is_public_ip(priv_ip), "private/non-global IP must be rejected: {priv_ip}");
    }
    assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
    assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    assert!(is_public_ip(IpAddr::V6(
        "2606:4700:4700::1111".parse().expect("public v6")
    )));

    let png = valid_tiny_png_bytes();
    let decoded = decode_bounded_color_image(&png).expect("valid png decodes");
    assert_eq!(decoded.resolution(), [4, 3]);
    assert!(decode_bounded_color_image(b"").is_none());
    assert!(decode_bounded_color_image(b"corrupt").is_none());
    assert!(decode_bounded_color_image(&oversized_dimension_png_header()).is_none());
    let too_many_bytes = vec![0u8; MAX_FETCH_IMAGE_BYTES + 1];
    assert!(decode_bounded_color_image(&too_many_bytes).is_none());
}

#[test]
fn quote_recalled_or_ambiguous_after_selection_preserves_draft_without_sending() {
    for recalled in [true, false] {
        let mut state = quote_ready_state();
        state.set_draft_reply_to("conv_q1", "msg_quotable").unwrap();
        state.draft_mut("conv_q1").text = "Test".into();
        let msg = state.active_messages.iter_mut().find(|m| m.id == "msg_quotable").unwrap();
        if recalled {
            msg.is_recalled = true;
        } else {
            let duplicate = msg.clone();
            state.active_messages.push(duplicate);
        }
        assert!(state.quote_target("msg_quotable").is_none());
        assert!(matches!(state.prepare_send_message("conv_q1", "Lan"), Err(DeskSendBlockReason::InvalidQuoteTarget)));
        assert_eq!(state.draft("conv_q1").reply_to_id, "msg_quotable");
        assert_eq!(state.draft("conv_q1").text, "Test");
        assert!(!state.is_sending("conv_q1"));
    }
}

#[test]
fn quote_dto_per_thread_guard_send_payload_and_fingerprint_stability() {
    let raw_msg: DeskMessage = serde_json::from_value(json!({
        "id": "m_1",
        "external_msg_id": "1234567890",
        "can_quote": true,
        "content_text": "hello"
    }))
    .expect("deserialize quote message");
    assert_eq!(raw_msg.external_msg_id, "1234567890");
    assert!(raw_msg.can_quote);

    let mut state = quote_ready_state();

    assert_eq!(
        state.set_draft_reply_to("conv_q1", "msg_noquote"),
        Err(DeskSendBlockReason::InvalidQuoteTarget)
    );
    assert_eq!(
        state.set_draft_reply_to("conv_q1", "msg_from_other_thread"),
        Err(DeskSendBlockReason::InvalidQuoteTarget)
    );
    assert!(state.set_draft_reply_to("conv_q1", "msg_quotable").is_ok());
    assert!(!state.draft("conv_q1").is_empty());

    assert_eq!(
        state.check_send_message("conv_q1"),
        Err(DeskSendBlockReason::EmptyPayload)
    );

    state.draft_mut("conv_q1").text = "Da gia 14.5tr a".to_string();
    let req1 = state
        .prepare_send_message("conv_q1", "Lan")
        .expect("quoted send allowed");
    assert_eq!(req1.reply_to_id.as_deref(), Some("msg_quotable"));
    assert!(is_valid_client_request_id(&req1.client_request_id));
    let body = build_send_message_body(&req1);
    assert_eq!(body["reply_to_id"], "msg_quotable");

    let fail = parse_post_delivery_outcome(503, r#"{"detail":"unavailable"}"#);
    state.apply_send_result(
        "conv_q1",
        OutboundActionKind::SendMessage,
        &req1.client_request_id,
        fail,
    );
    assert_eq!(state.draft("conv_q1").reply_to_id, "msg_quotable");

    let req_retry = state
        .prepare_send_message("conv_q1", "Lan")
        .expect("retry keeps same fingerprint");
    assert_eq!(req_retry.client_request_id, req1.client_request_id);

    let sent = parse_post_delivery_outcome(200, r#"{"ok":true,"delivery_status":"sent"}"#);
    state.apply_send_result(
        "conv_q1",
        OutboundActionKind::SendMessage,
        &req_retry.client_request_id,
        sent.clone(),
    );
    assert!(state.draft("conv_q1").is_empty());
    assert!(state.draft("conv_q1").reply_to_id.is_empty());

    state.draft_mut("conv_q1").text = "Same text".to_string();
    state.draft_mut("conv_q1").reply_to_id = "msg_quotable".to_string();
    let req_with_quote = state
        .prepare_send_message("conv_q1", "Lan")
        .expect("with quote");
    let fail2 = parse_post_delivery_outcome(500, r#"{"detail":"err"}"#);
    state.apply_send_result(
        "conv_q1",
        OutboundActionKind::SendMessage,
        &req_with_quote.client_request_id,
        fail2,
    );
    state.clear_draft_reply_to("conv_q1");
    let req_without_quote = state
        .prepare_send_message("conv_q1", "Lan")
        .expect("without quote");
    assert_ne!(
        req_with_quote.client_request_id, req_without_quote.client_request_id,
        "changing reply_to_id must change payload fingerprint and client_request_id"
    );
    state.apply_send_result(
        "conv_q1",
        OutboundActionKind::SendMessage,
        &req_without_quote.client_request_id,
        sent,
    );

    if let Some(conv) = state.active_conv.as_mut() {
        conv.capabilities.quote = false;
    }
    state.draft_mut("conv_q1").text = "Trying quote".to_string();
    state.draft_mut("conv_q1").reply_to_id = "msg_quotable".to_string();
    assert_eq!(
        state.check_send_message("conv_q1"),
        Err(DeskSendBlockReason::CapabilityDisabled("quote"))
    );
}

#[test]
fn sse_last_event_id_header_and_resync_frame_handling() {
    let h_none = build_sse_headers("secret-tok", None);
    assert_eq!(
        h_none
            .get(reqwest::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok()),
        Some("Bearer secret-tok")
    );
    assert!(h_none.get("last-event-id").is_none());

    let h_neg = build_sse_headers("secret-tok", Some(-1));
    assert!(h_neg.get("last-event-id").is_none());

    let h_seq = build_sse_headers("secret-tok", Some(42));
    assert_eq!(
        h_seq.get("last-event-id").and_then(|v| v.to_str().ok()),
        Some("42")
    );

    let mut buf = String::from(
        "id: 45\ndata: {\"type\":\"resync\",\"seq\":45,\"conv_id\":\"\"}\n\nid: 46\ndata: {\"seq\":46,\"conv_id\":\"c1\"}\n\n",
    );
    let frames = parse_sse_frames(&mut buf);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].id, Some(45));
    assert_eq!(frames[0].event_type, "resync");
    assert_eq!(frames[0].seq, Some(45));
    assert_eq!(frames[1].id, Some(46));
    assert_eq!(frames[1].conv_id, "c1");

    let mut state = DeskSafetyState::new();
    state.on_connected(true);
    state.on_bootstrap_loaded(&DeskBootstrap {
        ok: true,
        latest_seq: 45,
        ..Default::default()
    });
    assert_eq!(state.on_sse_frame(&frames[0]), DeskSseAction::ResyncAll);
    assert_eq!(state.last_seen_seq(), Some(45));
    assert_eq!(
        state.on_sse_frame(&frames[1]),
        DeskSseAction::RefreshTarget {
            conv_id: "c1".to_string()
        }
    );
    assert_eq!(state.last_seen_seq(), Some(46));
}
