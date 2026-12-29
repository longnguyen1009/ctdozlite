use serde_json::json;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::message_model::{MessageKind, WireMessageRef};
use zalo_rust::poll::{
    add_poll_options_params, create_poll_params, extract_legacy_poll_question_from_text,
    list_group_board_polls_params, lock_poll_params, normalize_poll_question, parse_board_polls,
    parse_poll_detail, poll_ref, wire_content_for_poll_ref, CreatePollInput, PollRef,
};
use zalo_rust::store::{MessageStore, StoredMessage};

#[test]
fn group_poll_message_roundtrips_through_sqlite_preserving_poll_ref_and_system_kind() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let pr = PollRef {
        poll_id: "987654321".into(),
        action: "vote".into(),
        question: "Tối thứ 6 đi ăn ở đâu?".into(),
    };
    let mut wire_ref = WireMessageRef::default();
    wire_ref.original_type = Some(json!("group.poll"));
    wire_ref
        .fields
        .insert("content".into(), wire_content_for_poll_ref(&pr));

    let msg = ChatMessage {
        id: "8637903415926".into(),
        client_message_id: "1798187399236".into(),
        sender: "Minh Anh".into(),
        text: "Minh Anh tham gia cuộc bình chọn: Tối thứ 6 đi ăn ở đâu?".into(),
        ts: 1_798_187_399_236,
        kind: MessageKind::System,
        wire_ref,
        ..Default::default()
    };

    let mut stored = StoredMessage::from(&msg);
    stored.thread_id = "g999000123456".into();
    assert_eq!(stored.msg_type, "group.poll");
    assert!(stored.raw_json.contains("\"poll_ref\""));
    store.upsert_message(&stored).expect("upsert poll message");

    let mut hydrated = vec![Thread {
        id: "g999000123456".into(),
        name: "Nhóm Dự Án".into(),
        is_group: true,
        ..Default::default()
    }];
    store
        .hydrate_threads(&mut hydrated, 20)
        .expect("hydrate thread");
    assert_eq!(hydrated[0].messages.len(), 1);
    let loaded = &hydrated[0].messages[0];
    assert_eq!(loaded.kind, MessageKind::System);
    let parsed_ref = poll_ref(loaded).expect("poll_ref preserved after sqlite roundtrip");
    assert_eq!(parsed_ref.poll_id, "987654321");
    assert_eq!(parsed_ref.action, "vote");
    assert_eq!(parsed_ref.question, "Tối thứ 6 đi ăn ở đâu?");
}

#[test]
fn legacy_plain_text_poll_notice_hydrates_as_system_and_extracts_question() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let legacy = StoredMessage {
        msg_id: "8637841693737".into(),
        thread_id: "g999000123456".into(),
        sender_id: "12345".into(),
        sender_name: "Lan Phương".into(),
        text: "Lan Phương tham gia cuộc bình chọn: Tối thứ 6 đi ăn ở đâu?".into(),
        msg_type: "chat.text".into(),
        ts: 1_798_186_561_780,
        is_outgoing: false,
        raw_json: r#"{"cli_msg_id":"1798186561780"}"#.into(),
    };
    store.upsert_message(&legacy).expect("insert legacy row");

    let mut hydrated = vec![Thread {
        id: "g999000123456".into(),
        name: "Nhóm Dự Án".into(),
        is_group: true,
        ..Default::default()
    }];
    store
        .hydrate_threads(&mut hydrated, 20)
        .expect("hydrate legacy row");

    assert_eq!(hydrated[0].messages.len(), 1);
    assert_eq!(hydrated[0].messages[0].kind, MessageKind::System);
    let q = extract_legacy_poll_question_from_text(&hydrated[0].messages[0].text)
        .expect("question extracted");
    assert_eq!(q, "Tối thứ 6 đi ăn ở đâu?");
    assert_eq!(
        normalize_poll_question(&q),
        normalize_poll_question("  Tối thứ 6  đi ăn ở đâu? ")
    );
    assert_eq!(
        extract_legacy_poll_question_from_text("An thêm lựa chọn mới trong: Tối thứ 6 đi ăn ở đâu?")
            .as_deref(),
        Some("Tối thứ 6 đi ăn ở đâu?")
    );
}

#[test]
fn poll_api_payload_builders_match_zalo_wire_schema() {
    let input = CreatePollInput {
        question: "  Tối thứ 6 đi ăn ở đâu?  ".into(),
        options: vec!["Lẩu".into(), "  ".into(), "Nướng".into()],
        expired_time: 1_800_000_000_000,
        pin_act: true,
        allow_multi_choices: true,
        allow_add_new_option: true,
        is_hide_vote_preview: false,
        is_anonymous: false,
    };
    let created = create_poll_params("999000123456", &input, "imei-1");
    assert_eq!(created["group_id"], "999000123456");
    assert_eq!(created["question"], "Tối thứ 6 đi ăn ở đâu?");
    assert_eq!(created["options"], json!(["Lẩu", "Nướng"]));
    assert_eq!(created["pinAct"], true);
    assert_eq!(created["allow_multi_choices"], true);
    assert_eq!(created["allow_add_new_option"], true);
    assert_eq!(created["poll_type"], 0);
    assert_eq!(created["src"], 1);

    let add = add_poll_options_params("42001", &[("Hải sản", true)], &[101, 102], "imei-1");
    assert_eq!(add["poll_id"], 42001);
    assert_eq!(add["voted_option_ids"], json!([101, 102]));
    let parsed_new: serde_json::Value =
        serde_json::from_str(add["new_options"].as_str().expect("stringified json"))
            .expect("valid json");
    assert_eq!(
        parsed_new,
        json!([{"content": "Hải sản", "voted": true}])
    );

    let lock = lock_poll_params("42001", "imei-1");
    assert_eq!(lock, json!({"poll_id": 42001, "imei": "imei-1"}));

    let board = list_group_board_polls_params("999000123456", 20, "imei-1");
    assert_eq!(board["group_id"], "999000123456");
    assert_eq!(board["board_type"], 0);
    assert_eq!(board["count"], 20);
}

#[test]
fn parse_board_polls_and_detail_preserve_allow_add_new_option() {
    let resp = json!({
        "error_code": 0,
        "data": {
            "items": [
                {
                    "boardType": 2,
                    "data": { "id": "pin-1", "params": "{}" }
                },
                {
                    "boardType": 3,
                    "data": {
                        "poll_id": 55501,
                        "creator": "1001",
                        "group_id": "999000123456",
                        "question": "Tối thứ 6 đi ăn ở đâu?",
                        "options": [
                            { "option_id": 1, "content": "Lẩu", "votes": 2, "voted": true, "voters": ["1001", "1002"] },
                            { "option_id": 2, "content": "Nướng", "votes": 0, "voted": false, "voters": [] }
                        ],
                        "joined": true,
                        "closed": false,
                        "allow_multi_choices": true,
                        "allow_add_new_option": true,
                        "is_anonymous": false,
                        "is_hide_vote_preview": false,
                        "created_time": 1_798_159_961_000_i64,
                        "expired_time": 0,
                        "num_vote": 2
                    }
                }
            ]
        }
    });

    let polls = parse_board_polls(&resp).expect("parse board polls");
    assert_eq!(polls.len(), 1);
    assert_eq!(polls[0].poll_id, "55501");
    assert!(polls[0].allow_add_new_option);
    assert_eq!(polls[0].options.len(), 2);
    assert_eq!(polls[0].voter_count(), 2);

    let single_resp = json!({
        "error_code": 0,
        "data": resp["data"]["items"][1]["data"].clone()
    });
    let detail = parse_poll_detail(&single_resp).expect("parse poll detail");
    assert_eq!(detail, polls[0]);
}
