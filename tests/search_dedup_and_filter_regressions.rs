//! Regressions for issue #396:
//! 1. Merging RAM + SQLite/FTS5 sidebar search hits must deduplicate by `(thread_id, msg_id)`
//!    (falling back to `(thread_id, normalize_ts_ms(ts), text)` when `msg_id` is empty),
//!    never dropping identical-text messages in different threads or distinct `msg_id`s.
//! 2. In-chat search must share the structured query parser/matcher (`from:`, `has:`, `in:`,
//!    `is:`, `"phrases"`, `#hashtags`, Vietnamese diacritics) with sidebar search so opening
//!    a structured sidebar search hit shows matching messages instead of 0.

use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::gui::{
    merge_sidebar_search_hits, message_matches_raw_query, message_matches_search_query,
    SidebarSearchHit,
};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{parse_search_query, MessageStore, StoredMessage};

fn make_thread(id: &str, name: &str, is_group: bool, messages: Vec<ChatMessage>) -> Thread {
    Thread {
        id: id.into(),
        name: name.into(),
        is_group,
        messages,
        ..Default::default()
    }
}

fn make_chat_msg(id: &str, sender: &str, text: &str, ts: i64) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        sender: sender.into(),
        text: text.into(),
        time: "10:00".into(),
        ts,
        ..Default::default()
    }
}

fn make_stored_msg(
    msg_id: &str,
    thread_id: &str,
    sender_name: &str,
    text: &str,
    ts: i64,
) -> StoredMessage {
    StoredMessage {
        msg_id: msg_id.into(),
        thread_id: thread_id.into(),
        sender_id: format!("{sender_name}_id"),
        sender_name: sender_name.into(),
        text: text.into(),
        msg_type: "webchat".into(),
        ts,
        is_outgoing: false,
        raw_json: "{}".into(),
    }
}

fn make_ram_hit(
    thread_idx: usize,
    thread_id: &str,
    thread_name: &str,
    msg_id: &str,
    text: &str,
    ts: i64,
) -> SidebarSearchHit {
    SidebarSearchHit {
        thread_idx,
        thread_id: thread_id.into(),
        thread_name: thread_name.into(),
        msg_id: msg_id.into(),
        text: text.into(),
        time: "10:00".into(),
        ts,
        is_group: false,
    }
}

#[test]
fn identical_text_across_different_threads_is_preserved_when_merging_ram_and_sqlite() {
    let threads = vec![
        make_thread("thread_a", "Lan", false, vec![make_chat_msg("m1", "Lan", "Meeting", 1_700_000_000_000)]),
        make_thread("thread_b", "Minh", false, Vec::new()),
    ];
    let ram_hits = vec![make_ram_hit(0, "thread_a", "Lan", "m1", "Meeting", 1_700_000_000_000)];
    let db_hits = vec![make_stored_msg("m2", "thread_b", "Minh", "Meeting", 1_700_000_001_000)];

    let merged = merge_sidebar_search_hits(ram_hits, &db_hits, &threads, |_| false, 25);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].thread_id, "thread_a");
    assert_eq!(merged[0].msg_id, "m1");
    assert_eq!(merged[1].thread_id, "thread_b");
    assert_eq!(merged[1].msg_id, "m2");
}

#[test]
fn same_thread_id_and_msg_id_across_ram_and_sqlite_is_deduplicated_to_one() {
    let threads = vec![make_thread(
        "thread_a",
        "Lan",
        false,
        vec![make_chat_msg("m1", "Lan", "Meeting", 1_700_000_000_000)],
    )];
    let ram_hits = vec![make_ram_hit(0, "thread_a", "Lan", "m1", "Meeting", 1_700_000_000_000)];
    let db_hits = vec![make_stored_msg("m1", "thread_a", "Lan", "Meeting", 1_700_000_000_000)];

    let merged = merge_sidebar_search_hits(ram_hits, &db_hits, &threads, |_| false, 25);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].thread_id, "thread_a");
    assert_eq!(merged[0].msg_id, "m1");
}

#[test]
fn identical_text_with_distinct_msg_ids_in_same_thread_both_preserved() {
    let threads = vec![make_thread(
        "thread_a",
        "Lan",
        false,
        vec![make_chat_msg("m1", "Lan", "Meeting", 1_700_000_000_000)],
    )];
    let ram_hits = vec![make_ram_hit(0, "thread_a", "Lan", "m1", "Meeting", 1_700_000_000_000)];
    let db_hits = vec![make_stored_msg("m2", "thread_a", "Lan", "Meeting", 1_700_000_005_000)];

    let merged = merge_sidebar_search_hits(ram_hits, &db_hits, &threads, |_| false, 25);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].msg_id, "m1");
    assert_eq!(merged[1].msg_id, "m2");
}

#[test]
fn empty_msg_id_falls_back_to_thread_ts_and_text_dedup() {
    let threads = vec![
        make_thread("thread_a", "Lan", false, Vec::new()),
        make_thread("thread_b", "Minh", false, Vec::new()),
    ];
    let ram_hits = vec![make_ram_hit(0, "thread_a", "Lan", "", "Meeting", 1_700_000_000)];
    let db_hits = vec![
        // Same thread, same normalized ts (ms vs sec), same text -> deduplicated.
        make_stored_msg("", "thread_a", "Lan", "Meeting", 1_700_000_000_000),
        // Same thread, different ts, same text -> preserved.
        make_stored_msg("", "thread_a", "Lan", "Meeting", 1_700_000_060_000),
        // Different thread, same ts, same text -> preserved.
        make_stored_msg("", "thread_b", "Minh", "Meeting", 1_700_000_000_000),
    ];

    let merged = merge_sidebar_search_hits(ram_hits, &db_hits, &threads, |_| false, 25);
    assert_eq!(merged.len(), 3);
    assert_eq!(merged[0].thread_id, "thread_a");
    assert_eq!(merged[1].thread_id, "thread_a");
    assert_eq!(merged[1].ts, 1_700_000_060_000);
    assert_eq!(merged[2].thread_id, "thread_b");
}

#[test]
fn merge_respects_hidden_threads_and_limit() {
    let threads = vec![
        make_thread("thread_a", "Lan", false, Vec::new()),
        make_thread("thread_hidden", "Secret", false, Vec::new()),
    ];
    let db_hits = vec![
        make_stored_msg("m1", "thread_hidden", "Secret", "Meeting", 1_700_000_001_000),
        make_stored_msg("m2", "thread_a", "Lan", "Meeting", 1_700_000_002_000),
        make_stored_msg("m3", "thread_a", "Lan", "Meeting", 1_700_000_003_000),
    ];

    let merged = merge_sidebar_search_hits(
        Vec::new(),
        &db_hits,
        &threads,
        |t| t.id == "thread_hidden",
        1,
    );
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].thread_id, "thread_a");
    assert_eq!(merged[0].msg_id, "m2");
}

#[test]
fn in_chat_filter_supports_structured_from_has_diacritics_and_plain_keywords() {
    let lan_meeting = make_chat_msg("1", "Lan", "Meeting lúc 3h chiều", 1_700_000_000_000);
    let lan_vn = make_chat_msg("2", "Lân Nguyễn", "Báo cáo đã gửi #duan", 1_700_000_010_000);
    let minh_meeting = make_chat_msg("3", "Minh", "Meeting phòng họp B", 1_700_000_020_000);

    let mut photo_msg = make_chat_msg("4", "Lan", "[Hình ảnh]", 1_700_000_030_000);
    photo_msg.kind = MessageKind::Photo;

    let mut link_msg = make_chat_msg("5", "Lan", "Xem https://example.com/spec", 1_700_000_040_000);
    link_msg.kind = MessageKind::Link;
    link_msg.link_url = Some("https://example.com/spec".into());

    let mut file_msg = make_chat_msg("6", "Minh", "[Tập tin] bao_cao.pdf", 1_700_000_050_000);
    file_msg.kind = MessageKind::File;
    file_msg.is_starred = true;

    let mut voice_msg = make_chat_msg("7", "Lan", "[Tin nhắn thoại] 0:12", 1_700_000_060_000);
    voice_msg.kind = MessageKind::Voice;
    voice_msg.is_pinned = true;

    // `from:Lan` matches Lan and Vietnamese diacritic variant Lân, excludes Minh.
    assert!(message_matches_raw_query(&lan_meeting, Some("t1"), "from:Lan"));
    assert!(message_matches_raw_query(&lan_vn, Some("t1"), "from:Lan"));
    assert!(!message_matches_raw_query(&minh_meeting, Some("t1"), "from:Lan"));

    // Vietnamese diacritic query `from:Lân` matches both `Lân Nguyễn` and `Lan`.
    assert!(message_matches_raw_query(&lan_vn, Some("t1"), "from:Lân"));
    assert!(message_matches_raw_query(&lan_meeting, Some("t1"), "from:Lân"));

    // `from:Lan Meeting` requires both sender match and text keyword match.
    assert!(message_matches_raw_query(&lan_meeting, Some("t1"), "from:Lan Meeting"));
    assert!(!message_matches_raw_query(&lan_vn, Some("t1"), "from:Lan Meeting"));
    assert!(!message_matches_raw_query(&minh_meeting, Some("t1"), "from:Lan Meeting"));

    // `has:` filters.
    assert!(message_matches_raw_query(&photo_msg, Some("t1"), "from:Lan has:image"));
    assert!(!message_matches_raw_query(&lan_meeting, Some("t1"), "from:Lan has:image"));
    assert!(message_matches_raw_query(&link_msg, Some("t1"), "has:link"));
    assert!(!message_matches_raw_query(&photo_msg, Some("t1"), "has:link"));
    assert!(message_matches_raw_query(&file_msg, Some("t1"), "has:file is:starred"));
    assert!(!message_matches_raw_query(&link_msg, Some("t1"), "has:file"));
    assert!(message_matches_raw_query(&voice_msg, Some("t1"), "has:voice is:pinned"));

    // Hashtags, phrases, `in:`, and plain keywords.
    assert!(message_matches_raw_query(&lan_vn, Some("t1"), "#duan"));
    assert!(message_matches_raw_query(&lan_meeting, Some("t1"), "\"lúc 3h\""));
    assert!(message_matches_raw_query(&lan_meeting, Some("t1"), "in:t1 Meeting"));
    assert!(!message_matches_raw_query(&lan_meeting, Some("t2"), "in:t1 Meeting"));
    assert!(message_matches_raw_query(&minh_meeting, Some("t1"), "Meeting"));
    assert!(!message_matches_raw_query(&lan_vn, Some("t1"), "Meeting"));
}

#[test]
fn end_to_end_sqlite_fts5_repro_for_issue_396() {
    let mut store = MessageStore::open(":memory:").unwrap();
    assert!(store.has_fts_index());

    // Thread A is loaded in RAM and stored in SQLite; Thread B is only in SQLite.
    store
        .upsert_message(&make_stored_msg(
            "m_a1",
            "thread_a",
            "Lan",
            "Meeting",
            1_700_000_000_000,
        ))
        .unwrap();
    store
        .upsert_message(&make_stored_msg(
            "m_b1",
            "thread_b",
            "Minh",
            "Meeting",
            1_700_000_005_000,
        ))
        .unwrap();
    store
        .upsert_message(&make_stored_msg(
            "m_a2",
            "thread_a",
            "Minh",
            "Other topic",
            1_700_000_010_000,
        ))
        .unwrap();

    let thread_a_ram_msgs = vec![
        make_chat_msg("m_a1", "Lan", "Meeting", 1_700_000_000_000),
        make_chat_msg("m_a2", "Minh", "Other topic", 1_700_000_010_000),
    ];
    let threads = vec![
        make_thread("thread_a", "Group A", true, thread_a_ram_msgs.clone()),
        make_thread("thread_b", "Group B", true, Vec::new()),
    ];

    // Part 1: Searching "Meeting" across RAM + SQLite FTS5 returns both threads' hits.
    let q_meeting = parse_search_query("Meeting");
    let ram_hits: Vec<SidebarSearchHit> = threads
        .iter()
        .enumerate()
        .flat_map(|(t_idx, t)| {
            t.messages
                .iter()
                .rev()
                .filter(|m| message_matches_search_query(m, Some(&t.id), &q_meeting))
                .map(move |m| SidebarSearchHit {
                    thread_idx: t_idx,
                    thread_id: t.id.clone(),
                    thread_name: t.name.clone(),
                    msg_id: m.id.clone(),
                    text: m.text.clone(),
                    time: m.time.clone(),
                    ts: m.ts,
                    is_group: t.is_group,
                })
        })
        .collect();
    assert_eq!(ram_hits.len(), 1);
    assert_eq!(ram_hits[0].thread_id, "thread_a");

    let db_hits = store.search_messages_advanced(&q_meeting, 25).unwrap();
    assert_eq!(db_hits.len(), 2);

    let merged = merge_sidebar_search_hits(ram_hits, &db_hits, &threads, |_| false, 25);
    assert_eq!(merged.len(), 2, "identical text in thread_a and thread_b must both survive merge");
    assert_eq!(merged[0].thread_id, "thread_a");
    assert_eq!(merged[0].msg_id, "m_a1");
    assert_eq!(merged[1].thread_id, "thread_b");
    assert_eq!(merged[1].msg_id, "m_b1");

    // Part 2: Searching `from:Lan` in SQLite, then opening thread_a with `in_chat_search_query = "from:Lan"`.
    let q_from_lan = parse_search_query("from:Lan");
    let db_lan_hits = store.search_messages_advanced(&q_from_lan, 25).unwrap();
    assert_eq!(db_lan_hits.len(), 1);
    assert_eq!(db_lan_hits[0].thread_id, "thread_a");

    let in_chat_matches: Vec<&ChatMessage> = thread_a_ram_msgs
        .iter()
        .filter(|m| message_matches_raw_query(m, Some("thread_a"), "from:Lan"))
        .collect();
    assert_eq!(in_chat_matches.len(), 1, "opening from:Lan sidebar hit must match Lan's message in-chat");
    assert_eq!(in_chat_matches[0].id, "m_a1");
    assert_eq!(in_chat_matches[0].sender, "Lan");
}
