//! Regression tests for #419 (sidebar group timestamp & sort key)
//! and #421 (auto-focus composer when opening a conversation).

use chrono::{Datelike, Local, TimeZone, Timelike};
use zalo_rust::chat::{ChatMessage, SidebarPresentation, Thread};
use zalo_rust::gui::format_sidebar_time;

fn make_thread(id: &str, last_message_ts: i64, stale_time: &str, messages: Vec<ChatMessage>) -> Thread {
    Thread {
        presentation: SidebarPresentation {
            last_message_ts,
            ..Default::default()
        },
        unread: Default::default(),
        id: id.to_string(),
        name: format!("Group {id}"),
        preview: String::new(),
        time: stale_time.to_string(),
        avatar: None,
        is_group: true,
        messages,
        vanish: None,
    }
}

fn local_unix_secs(year: i32, month: u32, day: u32, hour: u32, min: u32) -> i64 {
    Local
        .with_ymd_and_hms(year, month, day, hour, min, 0)
        .single()
        .expect("valid local datetime")
        .timestamp()
}

#[test]
fn issue419_unknown_timestamp_hides_stale_group_fetch_time() {
    let now_secs = local_unix_secs(2026, 6, 15, 14, 30);
    let thread_hhmm = make_thread("g1", 0, "14:22", Vec::new());
    let thread_hhmmss = make_thread("g2", 0, "14:22:09", Vec::new());

    assert_eq!(thread_hhmm.sidebar_activity_ts(), 0);
    assert_eq!(
        format_sidebar_time(thread_hhmm.sidebar_activity_ts(), now_secs, &thread_hhmm.time),
        "",
        "Stale HH:MM fetch time must not be displayed when last_message_ts is unknown"
    );
    assert_eq!(
        format_sidebar_time(thread_hhmmss.sidebar_activity_ts(), now_secs, &thread_hhmmss.time),
        "",
        "Stale HH:MM:SS fetch time must not be displayed when last_message_ts is unknown"
    );
}

#[test]
fn issue419_persisted_last_message_ts_formats_and_sorts_with_empty_ram_messages() {
    let now_secs = local_unix_secs(2026, 6, 15, 14, 30);
    let same_year_secs = local_unix_secs(2026, 3, 5, 9, 15);
    let older_year_secs = local_unix_secs(2024, 11, 20, 18, 45);

    let same_year_thread = make_thread("g_same_year", same_year_secs * 1000, "14:29", Vec::new());
    let older_year_thread = make_thread("g_older_year", older_year_secs * 1000, "14:30", Vec::new());
    let unknown_thread = make_thread("g_unknown", 0, "14:30", Vec::new());

    let same_year_ts = same_year_thread.sidebar_activity_ts();
    let older_year_ts = older_year_thread.sidebar_activity_ts();
    let unknown_ts = unknown_thread.sidebar_activity_ts();

    assert_eq!(same_year_ts, same_year_secs * 1000);
    assert_eq!(older_year_ts, older_year_secs * 1000);
    assert_eq!(unknown_ts, 0);

    assert_eq!(
        format_sidebar_time(same_year_ts, now_secs, &same_year_thread.time),
        "05/03",
        "Same-year last_message_ts with empty RAM messages must display dd/mm"
    );
    assert_eq!(
        format_sidebar_time(older_year_ts, now_secs, &older_year_thread.time),
        "20/11/24",
        "Previous-year last_message_ts with empty RAM messages must display dd/mm/yy"
    );

    let mut threads = [unknown_thread, older_year_thread, same_year_thread];
    threads.sort_by(|a, b| b.sidebar_activity_ts().cmp(&a.sidebar_activity_ts()));
    let order: Vec<&str> = threads.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["g_same_year", "g_older_year", "g_unknown"],
        "Sidebar sort key must order persisted last_message_ts chronologically even with empty RAM messages"
    );
}

#[test]
fn issue419_today_message_displays_hh_mm() {
    let now_secs = local_unix_secs(2026, 6, 15, 14, 30);
    let today_msg_secs = local_unix_secs(2026, 6, 15, 8, 5);
    let msg = ChatMessage {
        id: "m1".to_string(),
        ts: today_msg_secs * 1000,
        ..Default::default()
    };
    let thread = make_thread("g_today", 0, "14:29", vec![msg]);
    let ts = thread.sidebar_activity_ts();
    let expected = {
        let dt = chrono::DateTime::from_timestamp(today_msg_secs, 0)
            .expect("valid timestamp")
            .with_timezone(&Local);
        assert_eq!(dt.date_naive(), Local.timestamp_opt(now_secs, 0).single().expect("valid now").date_naive());
        assert_eq!(dt.year(), 2026);
        format!("{:02}:{:02}", dt.hour(), dt.minute())
    };
    assert_eq!(
        format_sidebar_time(ts, now_secs, &thread.time),
        expected,
        "Today's message must format as HH:MM"
    );
}

#[test]
fn issue419_source_wiring_get_groups_and_workspace_use_sidebar_activity_ts() {
    let chat_src = include_str!("../src/chat.rs");
    let get_groups_start = chat_src
        .find("pub async fn get_groups(")
        .expect("get_groups must exist in src/chat.rs");
    let get_groups_body = &chat_src[get_groups_start..(get_groups_start + 1800).min(chat_src.len())];
    assert!(
        get_groups_body.contains("time: String::new(),"),
        "get_groups must initialize newly fetched groups with empty time"
    );
    assert!(
        !get_groups_body.contains("time: crate::ui::clock()"),
        "get_groups must not stamp newly fetched groups with crate::ui::clock()"
    );

    let workspace_src = include_str!("../src/gui/workspace.rs");
    assert!(
        workspace_src.contains("let latest_ts = t.sidebar_activity_ts();"),
        "Sidebar sort key must use t.sidebar_activity_ts()"
    );
    assert!(
        workspace_src.contains("let row_time = format_sidebar_time(\n                                    t.sidebar_activity_ts(),")
            || workspace_src.contains("let row_time = format_sidebar_time(\r\n                                    t.sidebar_activity_ts(),"),
        "Sidebar row timestamp display must pass t.sidebar_activity_ts() to format_sidebar_time"
    );
}

#[test]
fn issue421_sidebar_click_and_notification_focus_composer_without_stealing_in_switch_thread() {
    let workspace_src = include_str!("../src/gui/workspace.rs");
    let gui_src = include_str!("../src/gui.rs");

    let click_start = workspace_src
        .find("let switched_thread = self.selected_thread_index != resolved_idx;")
        .expect("sidebar thread click handler must exist in src/gui/workspace.rs");
    let click_slice = &workspace_src[click_start..(click_start + 400).min(workspace_src.len())];
    let if_end = click_slice
        .find('}')
        .expect("if switched_thread block must close");
    let after_if = &click_slice[if_end..];
    assert!(
        after_if.contains("self.composer_focus_pending = true;"),
        "Sidebar thread click must set composer_focus_pending = true outside if switched_thread so clicking the active thread also focuses composer"
    );

    let restricted_end = workspace_src
        .find("let restricted_w = (central_rect.width() - 28.0).max(0.0);")
        .expect("posting_restricted composer banner must exist in src/gui/workspace.rs");
    let restricted_slice =
        &workspace_src[restricted_end.saturating_sub(140)..restricted_end];
    assert!(
        restricted_slice.contains("if composer_locked {")
            && restricted_slice.contains("self.composer_focus_pending = false;"),
        "Posting-restricted groups must safely clear composer_focus_pending"
    );

    let toast_start = gui_src
        .find("ToastAction::OpenThread { thread_id } =>")
        .expect("ToastAction::OpenThread handler must exist in src/gui.rs");
    let toast_slice = &gui_src[toast_start..(toast_start + 750).min(gui_src.len())];
    assert!(
        toast_slice.contains("self.composer_focus_pending = true;"),
        "Opening a thread from an OS notification must set composer_focus_pending = true"
    );

    let switch_start = gui_src
        .find("pub(super) fn switch_thread_with_draft(&mut self, new_index: usize) -> bool {")
        .expect("switch_thread_with_draft must exist in src/gui.rs");
    let switch_end = gui_src[switch_start..]
        .find("pub(crate) fn compact_session_memory")
        .map(|off| switch_start + off)
        .expect("compact_session_memory follows switch_thread_with_draft");
    let switch_body = &gui_src[switch_start..switch_end];
    assert!(
        !switch_body.contains("composer_focus_pending = true"),
        "switch_thread_with_draft must not blindly set composer_focus_pending = true (would steal focus from in-chat search and Schedule modal)"
    );
}
