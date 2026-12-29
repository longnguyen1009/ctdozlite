use serde_json::json;
use zalo_rust::chat::{
    adjust_composer_mentions_for_text_edit, adjust_composer_mentions_for_text_edit_with_cursor,
    apply_outgoing_mentions_to_message,
    build_group_link_mention_info, build_group_text_payload, build_group_text_payload_with_effect,
    composer_mentions_from_outgoing, has_exact_mention_tag, outgoing_mentions_to_wire_json,
    resolve_outgoing_mentions, resolve_outgoing_mentions_for_raw_text,
    resolve_outgoing_mentions_for_raw_text_with_effect, ChatMessage, ComposerMention,
    OutgoingMention, SidebarMember, TextEffect, MENTION_ALL_UID,
};
use zalo_rust::gui::{
    extract_active_mention_query, is_active_mention_already_committed,
    parse_inline_md_runs_for_message, replace_active_mention_in_text, InlineMdRun,
};
use zalo_rust::store::MessageStore;
use zalo_rust::unread::{
    detect_message_mention, filter_alert_messages_for_thread, incoming_batch_mentions_account,
    should_alert_for_incoming_batch, MENTION_ALL_ID,
};

fn cm(uid: &str, name: &str) -> ComposerMention {
    ComposerMention {
        uid: uid.to_string(),
        display_name: name.to_string(),
        char_start: None,
    }
}

fn cm_at(uid: &str, name: &str, char_start: usize) -> ComposerMention {
    ComposerMention {
        uid: uid.to_string(),
        display_name: name.to_string(),
        char_start: Some(char_start),
    }
}

fn member(id: &str, name: &str) -> SidebarMember {
    SidebarMember {
        id: id.to_string(),
        name: name.to_string(),
        avatar: None,
        role: String::new(),
    }
}

#[test]
fn resolve_outgoing_mentions_uses_utf16_offsets_for_vietnamese_and_emoji() {
    let text = "😀 @Lan Anh kiểm tra giúp nhé";
    let selected = vec![cm("1000000001", "Lan Anh")];
    let mentions = resolve_outgoing_mentions(text, &selected, &[]);
    assert_eq!(
        mentions,
        vec![OutgoingMention {
            pos: 3,
            uid: "1000000001".into(),
            len: 8,
            mention_type: 0,
        }]
    );
}

#[test]
fn resolve_outgoing_mentions_handles_at_all_and_multiple_members_with_word_boundaries() {
    let members = vec![
        member("1001", "An"),
        member("1002", "Anh"),
        member("1003", "Minh Quân"),
    ];
    let text = "@All nhờ @Anh và @Minh Quân xem email test@An.com nhé";
    let mentions = resolve_outgoing_mentions(text, &[], &members);
    assert_eq!(mentions.len(), 3);
    assert_eq!(
        mentions[0],
        OutgoingMention {
            pos: 0,
            uid: MENTION_ALL_UID.into(),
            len: 4,
            mention_type: 1,
        }
    );
    assert_eq!(mentions[1].uid, "1002");
    assert_eq!(mentions[1].mention_type, 0);
    assert_eq!(mentions[1].len, 4);
    assert_eq!(mentions[2].uid, "1003");
    assert_eq!(mentions[2].mention_type, 0);
    assert_eq!(mentions[2].len, "@Minh Quân".encode_utf16().count());
    assert!(!mentions.iter().any(|m| m.uid == "1001"));
}

#[test]
fn resolve_outgoing_mentions_preserves_duplicate_names_and_drops_deleted_tags() {
    let selected = vec![
        cm("uid-first", "Chi"),
        cm("uid-deleted", "Deleted User"),
        cm("uid-second", "Chi"),
    ];
    let text = "Chào @Chi và @Chi!";
    let mentions = resolve_outgoing_mentions(text, &selected, &[]);
    assert_eq!(mentions.len(), 2);
    assert_eq!(mentions[0].uid, "uid-first");
    assert_eq!(mentions[1].uid, "uid-second");
    assert!(mentions[0].pos < mentions[1].pos);
}

#[test]
fn resolve_outgoing_mentions_for_raw_text_aligns_after_markdown_rtf_stripping() {
    let raw = "**Gấp** @Lan Anh ơi";
    let selected = vec![cm("1000000001", "Lan Anh")];
    let mentions = resolve_outgoing_mentions_for_raw_text(raw, &selected, &[]);
    assert_eq!(
        mentions,
        vec![OutgoingMention {
            pos: "Gấp ".encode_utf16().count(),
            uid: "1000000001".into(),
            len: "@Lan Anh".encode_utf16().count(),
            mention_type: 0,
        }]
    );
}

#[test]
fn build_group_text_payload_routes_to_mention_endpoint_only_when_valid_mentions_exist() {
    let mention = OutgoingMention {
        pos: 0,
        uid: "1000000001".into(),
        len: 8,
        mention_type: 0,
    };
    let (ep_with, body_with) = build_group_text_payload(
        "group_8880001234",
        "@Lan Anh xem giúp nhé",
        1_798_000_000_000,
        "imei-test",
        std::slice::from_ref(&mention),
    );
    assert_eq!(ep_with, "/api/group/mention");
    assert_eq!(body_with["grid"], json!("8880001234"));
    assert_eq!(body_with["ttl"], json!(0));
    let mention_info_str = body_with["mentionInfo"]
        .as_str()
        .expect("mentionInfo must be serialized JSON string");
    let parsed: Vec<OutgoingMention> =
        serde_json::from_str(mention_info_str).expect("valid mentionInfo JSON");
    assert_eq!(parsed, vec![mention]);

    let (ep_plain, body_plain) = build_group_text_payload(
        "g8880001234",
        "Tin nhắn thường không tag",
        1_798_000_000_001,
        "imei-test",
        &[],
    );
    assert_eq!(ep_plain, "/api/group/sendmsg");
    assert!(body_plain.get("mentionInfo").is_none());

    let out_of_bounds = OutgoingMention {
        pos: 100,
        uid: "123".into(),
        len: 5,
        mention_type: 0,
    };
    assert!(outgoing_mentions_to_wire_json("ngắn", &[out_of_bounds]).is_none());
}

#[test]
fn apply_outgoing_mentions_populates_wire_mentions_for_immediate_highlight_and_profile() {
    let text = "😀 @Lan Anh kiểm tra giúp";
    let mentions = resolve_outgoing_mentions(text, &[cm("1000000001", "Lan Anh")], &[]);
    let mut msg = ChatMessage {
        id: "out_1".into(),
        sender: "Tôi".into(),
        text: text.into(),
        is_outgoing: true,
        ..Default::default()
    };
    apply_outgoing_mentions_to_message(&mut msg, text, &mentions);

    assert_eq!(
        msg.resolved_mention_uids.get("Lan Anh").map(String::as_str),
        Some("1000000001")
    );
    let runs = parse_inline_md_runs_for_message(&msg, text, false);
    assert_eq!(
        runs,
        vec![
            InlineMdRun::Plain("😀 ".into()),
            InlineMdRun::Mention("@Lan Anh".into()),
            InlineMdRun::Plain(" kiểm tra giúp".into()),
        ]
    );
}

#[test]
fn muted_group_overrides_mute_when_incoming_message_mentions_account_or_all() {
    let my_uid = "9000000001";
    let plain_incoming = ChatMessage {
        id: "100".into(),
        sender: "Lan Anh".into(),
        text: "Báo cáo ngày".into(),
        is_outgoing: false,
        ..Default::default()
    };
    assert!(!should_alert_for_incoming_batch(
        true,
        std::slice::from_ref(&plain_incoming),
        my_uid,
    ));
    assert!(should_alert_for_incoming_batch(
        false,
        std::slice::from_ref(&plain_incoming),
        my_uid,
    ));

    let mut tagged_me = ChatMessage {
        id: "101".into(),
        sender: "Lan Anh".into(),
        text: "@Minh Quân xem giúp nhé".into(),
        is_outgoing: false,
        ..Default::default()
    };
    tagged_me.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"pos": 0, "len": 10, "uid": my_uid, "type": 0}]),
    );
    assert!(detect_message_mention(&tagged_me, my_uid));
    assert!(incoming_batch_mentions_account(
        std::slice::from_ref(&tagged_me),
        my_uid,
    ));
    assert!(should_alert_for_incoming_batch(
        true,
        &[plain_incoming.clone(), tagged_me],
        my_uid,
    ));

    let mut tagged_all = ChatMessage {
        id: "102".into(),
        sender: "Lan Anh".into(),
        text: "@All họp lúc 10h".into(),
        is_outgoing: false,
        ..Default::default()
    };
    tagged_all.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"pos": 0, "len": 4, "uid": MENTION_ALL_ID, "type": 1}]),
    );
    assert!(should_alert_for_incoming_batch(
        true,
        std::slice::from_ref(&tagged_all),
        my_uid,
    ));

    let mut outgoing_all = tagged_all;
    outgoing_all.is_outgoing = true;
    assert!(!should_alert_for_incoming_batch(
        true,
        &[outgoing_all],
        my_uid,
    ));
}

#[test]
fn mention_query_extracts_bare_at_and_vietnamese_full_names() {
    assert_eq!(extract_active_mention_query("@"), Some((0, "")));
    assert_eq!(extract_active_mention_query("chào @"), Some((6, "")));
    assert_eq!(
        extract_active_mention_query("nhờ @Trần Thị Minh Châu"),
        Some(("nhờ ".len(), "Trần Thị Minh Châu"))
    );
    assert_eq!(extract_active_mention_query("email@domain.com"), None);
    assert_eq!(extract_active_mention_query("@a b c d e f"), None);
}

#[test]
fn committed_mention_closes_picker_without_blocking_second_mention() {
    let committed = vec![cm("1000000001", "Lan Anh")];
    let (pos1, _) = extract_active_mention_query("@Lan Anh ").unwrap();
    assert!(is_active_mention_already_committed(
        "@Lan Anh ",
        pos1,
        &committed
    ));
    let (pos_cont, _) = extract_active_mention_query("@Lan Anh xem giúp").unwrap();
    assert!(is_active_mention_already_committed(
        "@Lan Anh xem giúp",
        pos_cont,
        &committed
    ));
    let (pos_edit, _) = extract_active_mention_query("@Lan Anh").unwrap();
    assert!(!is_active_mention_already_committed(
        "@Lan Anh",
        pos_edit,
        &committed
    ));
    let (pos_second, q_second) = extract_active_mention_query("@Lan Anh nhờ @").unwrap();
    assert_eq!(q_second, "");
    assert!(!is_active_mention_already_committed(
        "@Lan Anh nhờ @",
        pos_second,
        &committed
    ));

    let dup = vec![cm("1001", "An")];
    let (pos_dup, _) = extract_active_mention_query("@An và @An ").unwrap();
    assert!(!is_active_mention_already_committed(
        "@An và @An ",
        pos_dup,
        &dup
    ));
}

#[test]
fn replace_active_mention_inserts_name_and_space_cleanly() {
    let (text, cursor) = replace_active_mention_in_text("Nhờ @qu", None, "Minh Quân").unwrap();
    assert_eq!(text, "Nhờ @Minh Quân ");
    assert_eq!(cursor, text.chars().count());

    let (mid_text, mid_cursor) =
        replace_active_mention_in_text("Nhờ @qu kiểm tra", Some(7), "Minh Quân").unwrap();
    assert_eq!(mid_text, "Nhờ @Minh Quân kiểm tra");
    assert_eq!(mid_cursor, "Nhờ @Minh Quân ".chars().count());
}

#[test]
fn apply_outgoing_mentions_aligns_offsets_with_raw_markdown_display_text() {
    let raw = "**Gấp** @Lan Anh ơi";
    let mentions = resolve_outgoing_mentions_for_raw_text(raw, &[cm("1000000001", "Lan Anh")], &[]);
    let mut msg = ChatMessage {
        id: "out_md".into(),
        sender: "Tôi".into(),
        text: raw.into(),
        is_outgoing: true,
        ..Default::default()
    };
    apply_outgoing_mentions_to_message(&mut msg, raw, &mentions);

    assert_eq!(
        msg.resolved_mention_uids.get("Lan Anh").map(String::as_str),
        Some("1000000001")
    );
    let runs = parse_inline_md_runs_for_message(&msg, raw, false);
    assert_eq!(
        runs,
        vec![
            InlineMdRun::Bold("Gấp".into()),
            InlineMdRun::Plain(" ".into()),
            InlineMdRun::Mention("@Lan Anh".into()),
            InlineMdRun::Plain(" ơi".into()),
        ]
    );
}

#[test]
fn styled_send_with_text_effect_preserves_mentions_when_backticks_change_length() {
    let raw = "`hi` @Lan Anh";
    let effect = TextEffect {
        bold: true,
        ..Default::default()
    };
    let selected = vec![cm("1000000001", "Lan Anh")];

    let styled_mentions = resolve_outgoing_mentions_for_raw_text_with_effect(
        raw,
        Some(&effect),
        &selected,
        &[],
    );
    let (ep, body) = build_group_text_payload_with_effect(
        "group_8880001234",
        raw,
        1_798_000_000_002,
        "imei-test",
        &styled_mentions,
        Some(&effect),
    );
    assert_eq!(ep, "/api/group/mention");
    assert_eq!(body["message"], json!("hi @Lan Anh"));
    let parsed: Vec<OutgoingMention> =
        serde_json::from_str(body["mentionInfo"].as_str().expect("mentionInfo")).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].pos, "hi ".encode_utf16().count());
    assert_eq!(parsed[0].len, "@Lan Anh".encode_utf16().count());

    let plain_mentions = resolve_outgoing_mentions_for_raw_text(raw, &selected, &[]);
    let (ep_realigned, body_realigned) = build_group_text_payload_with_effect(
        "group_8880001234",
        raw,
        1_798_000_000_003,
        "imei-test",
        &plain_mentions,
        Some(&effect),
    );
    assert_eq!(ep_realigned, "/api/group/mention");
    let parsed_realigned: Vec<OutgoingMention> =
        serde_json::from_str(body_realigned["mentionInfo"].as_str().expect("mentionInfo"))
            .unwrap();
    assert_eq!(parsed_realigned, parsed);
}

#[test]
fn build_group_link_mention_info_aligns_with_unstripped_link_caption() {
    let raw = "**Hi** @Lan Anh https://example.com";
    let mentions = resolve_outgoing_mentions_for_raw_text(raw, &[cm("1000000001", "Lan Anh")], &[]);
    let info_json = build_group_link_mention_info(raw, &mentions);
    let parsed: Vec<OutgoingMention> = serde_json::from_str(&info_json).expect("valid json");
    assert_eq!(
        parsed,
        vec![OutgoingMention {
            pos: "**Hi** ".encode_utf16().count(),
            uid: "1000000001".into(),
            len: "@Lan Anh".encode_utf16().count(),
            mention_type: 0,
        }]
    );
}

#[test]
fn has_exact_mention_tag_and_prefix_names_resolve_without_stealing_spans() {
    assert!(!has_exact_mention_tag("Nhờ @Anh kiểm tra", "An"));
    assert!(has_exact_mention_tag("Nhờ @An Bình kiểm tra", "An Bình"));
    assert!(has_exact_mention_tag("Nhờ @An, @An Bình kiểm tra", "An"));
    assert!(!has_exact_mention_tag("email@An.com", "An"));

    let selected = vec![cm("uid-short", "An"), cm("uid-long", "An Bình")];
    let text = "Nhờ @An Bình và @An kiểm tra";
    let resolved = resolve_outgoing_mentions(text, &selected, &[]);
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].uid, "uid-long");
    assert_eq!(resolved[0].len, "@An Bình".encode_utf16().count());
    assert_eq!(resolved[1].uid, "uid-short");
    assert_eq!(resolved[1].len, "@An".encode_utf16().count());
}

#[test]
fn composer_mentions_from_outgoing_restores_duplicate_names_after_send_failure() {
    let raw = "Chào @Chi và @Chi nhé";
    let selected = vec![cm_at("uid-first", "Chi", 5), cm_at("uid-second", "Chi", 13)];
    let outgoing = resolve_outgoing_mentions_for_raw_text(raw, &selected, &[]);
    let restored = composer_mentions_from_outgoing(raw, None, &outgoing);
    assert_eq!(restored, selected);
}

#[test]
fn filter_alert_messages_for_thread_excludes_ordinary_messages_when_muted() {
    let my_uid = "9000000001";
    let ordinary = ChatMessage {
        id: "200".into(),
        sender: "Lan Anh".into(),
        text: "Tin thường".into(),
        is_outgoing: false,
        ..Default::default()
    };
    let mut mention = ChatMessage {
        id: "201".into(),
        sender: "Lan Anh".into(),
        text: "@Minh Quân ơi".into(),
        is_outgoing: false,
        ..Default::default()
    };
    mention.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"pos": 0, "len": 10, "uid": my_uid, "type": 0}]),
    );
    let batch = vec![ordinary.clone(), mention.clone()];

    let muted_filtered = filter_alert_messages_for_thread(true, &batch, my_uid);
    assert_eq!(muted_filtered.len(), 1);
    assert_eq!(muted_filtered[0].id, "201");

    let unmuted_filtered = filter_alert_messages_for_thread(false, &batch, my_uid);
    assert_eq!(unmuted_filtered.len(), 2);
}

#[test]
fn adjust_composer_mentions_drops_deleted_first_duplicate_and_shifts_second_uid() {
    let prev = "@Chi và @Chi xem nhé";
    let mut mentions = vec![cm_at("uid-first", "Chi", 0), cm_at("uid-second", "Chi", 8)];
    let next = "và @Chi xem nhé";
    adjust_composer_mentions_for_text_edit(&mut mentions, prev, next);
    assert_eq!(mentions, vec![cm_at("uid-second", "Chi", 3)]);

    let resolved = resolve_outgoing_mentions(next, &mentions, &[]);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].uid, "uid-second");
    assert_eq!(resolved[0].pos, "và ".encode_utf16().count());

    let adj_prev = "@Chi @Chi hi";
    let mut adj_mentions = vec![cm_at("uid-first", "Chi", 0), cm_at("uid-second", "Chi", 5)];
    let adj_next = "@Chi hi";
    adjust_composer_mentions_for_text_edit_with_cursor(
        &mut adj_mentions,
        adj_prev,
        adj_next,
        Some(0),
    );
    assert_eq!(adj_mentions, vec![cm_at("uid-second", "Chi", 0)]);
}

#[test]
fn anchored_composer_mention_targets_exact_duplicate_occurrence() {
    let text = "@Chi và @Chi";
    let members = vec![member("uid-first", "Chi"), member("uid-second", "Chi")];
    let selected = vec![cm_at("uid-second", "Chi", 8)];
    let resolved = resolve_outgoing_mentions(text, &selected, &members);
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].uid, "uid-first");
    assert_eq!(resolved[0].pos, 0);
    assert_eq!(resolved[1].uid, "uid-second");
    assert_eq!(resolved[1].pos, "@Chi và ".encode_utf16().count());
}

#[test]
fn sqlite_draft_roundtrip_preserves_and_clears_selected_mentions() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let mentions = vec![cm_at("uid-second", "Chi", 5)];
    let mentions_json = serde_json::to_string(&mentions).expect("serialize mentions");
    store
        .set_draft_with_mentions("group_8880001234", "Chào @Chi ", "", &mentions_json, 100)
        .expect("save draft with mentions");

    let loaded = store.get_draft("group_8880001234").expect("draft exists");
    assert_eq!(loaded.text, "Chào @Chi ");
    let parsed: Vec<ComposerMention> =
        serde_json::from_str(&loaded.mentions_json).expect("deserialize mentions");
    assert_eq!(parsed, mentions);

    store
        .set_draft_with_mentions("group_8880001234", "", "", &mentions_json, 101)
        .expect("clear empty draft");
    assert!(store.get_draft("group_8880001234").is_none());
}
