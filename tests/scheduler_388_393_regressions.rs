//! Regression tests for #388 (failed scheduled messages separated from "Tiếp theo",
//! atomic "Gửi ngay" claim preserving row on failure/offline) and #393 ("Mai 8h"
//! scheduling tomorrow 08:00 at/after 08:00, persistent `remind_picker` validation
//! error, and dynamic `Today18h` label matching its actual target time).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{Local, NaiveDate, TimeZone};
use zalo_rust::scheduler::{
    claim_due_scheduled_messages, claim_scheduled_message_now, format_thread_schedule_banner,
    list_pending_scheduled, mark_scheduled_failed, mark_scheduled_sent, reminder_quick_presets,
    schedule_message, summarize_thread_scheduled, SchedulePreset, ScheduledMessage,
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ctdz-sched-388-393-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn local_ts(year: i32, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> i64 {
    let naive = NaiveDate::from_ymd_opt(year, month, day)
        .expect("valid date")
        .and_hms_opt(hour, min, sec)
        .expect("valid time");
    Local
        .from_local_datetime(&naive)
        .single()
        .expect("unambiguous local datetime")
        .timestamp()
}

fn make_item(
    id: i64,
    thread_id: &str,
    text: &str,
    deliver_at: i64,
    status: &str,
    error_msg: &str,
) -> ScheduledMessage {
    ScheduledMessage {
        id,
        thread_id: thread_id.to_string(),
        thread_name: "Alice".to_string(),
        is_group: false,
        text: text.to_string(),
        deliver_at,
        created_at: deliver_at - 60,
        status: status.to_string(),
        error_msg: error_msg.to_string(),
    }
}

#[test]
fn issue388_failed_message_is_never_shown_as_next_pending() {
    let items = vec![
        make_item(1, "alice", "A meeting", 1_700_000_030, "failed", "offline"),
        make_item(2, "alice", "Another meeting", 1_700_003_000, "pending", ""),
        make_item(3, "bob", "Bob pending", 1_700_000_010, "pending", ""),
    ];

    let summary = summarize_thread_scheduled(&items, "alice");
    assert_eq!(summary.pending_count, 1);
    assert_eq!(summary.sending_count, 0);
    assert_eq!(summary.failed.len(), 1);
    assert_eq!(summary.failed[0].id, 1);
    let next = summary
        .next_pending
        .as_ref()
        .expect("pending message must be chosen as next");
    assert_eq!(next.id, 2);
    assert_eq!(next.text, "Another meeting");

    let banner = format_thread_schedule_banner(&summary).expect("banner must render");
    assert!(banner.contains("Hẹn giờ gửi (1)"));
    assert!(banner.contains("Tiếp theo lúc"));
    assert!(banner.contains("Another meeting"));
    assert!(banner.contains("1 thất bại"));
    assert!(
        !banner.contains("A meeting"),
        "failed item must never be displayed as Tiếp theo: {banner}"
    );
}

#[test]
fn issue388_only_failed_messages_show_failure_banner_without_tiep_theo() {
    let items = vec![make_item(
        1,
        "alice",
        "A meeting",
        1_700_000_030,
        "failed",
        "offline",
    )];

    let summary = summarize_thread_scheduled(&items, "alice");
    assert!(summary.next_pending.is_none());
    assert_eq!(summary.pending_count, 0);
    assert_eq!(summary.failed.len(), 1);

    let banner = format_thread_schedule_banner(&summary).expect("failed banner must render");
    assert!(
        !banner.contains("Tiếp theo"),
        "failed-only banner must not claim Tiếp theo: {banner}"
    );
    assert!(banner.contains("thất bại"));
    assert!(banner.contains("A meeting"));
    assert!(banner.contains("offline"));
}

#[test]
fn issue388_sending_only_banner_does_not_claim_tiep_theo() {
    let items = vec![make_item(1, "alice", "Sending now", 1_700_000_030, "sending", "")];
    let summary = summarize_thread_scheduled(&items, "alice");
    assert!(summary.next_pending.is_none());
    assert_eq!(summary.sending_count, 1);

    let banner = format_thread_schedule_banner(&summary).expect("sending banner must render");
    assert!(!banner.contains("Tiếp theo"));
    assert!(banner.contains("Đang gửi 1"));
}

#[test]
fn issue388_claim_scheduled_message_now_preserves_row_on_failure_and_allows_retry() {
    let dir = TempDirGuard::new("send-now");
    let db_path = dir.path().join("sched.db");
    let db = db_path.to_str().expect("utf8 db path");

    let msg = schedule_message(db, "alice", "Alice", false, "Hello Alice", 2_000, 1_000)
        .expect("schedule message");

    let claimed = claim_scheduled_message_now(db, msg.id)
        .expect("claim now")
        .expect("pending row must be claimable");
    assert_eq!(claimed.id, msg.id);
    assert_eq!(claimed.status, "sending");

    let rows_sending = list_pending_scheduled(db, Some("alice")).expect("list while sending");
    assert_eq!(rows_sending.len(), 1, "row must not be deleted before delivery");
    assert_eq!(rows_sending[0].status, "sending");

    assert!(
        claim_scheduled_message_now(db, msg.id)
            .expect("second claim")
            .is_none(),
        "already-sending row must not be claimed twice"
    );
    assert!(
        claim_due_scheduled_messages(db, 3_000)
            .expect("due claim")
            .is_empty(),
        "due sweep must not double-claim a sending row"
    );

    mark_scheduled_failed(db, msg.id, "offline").expect("mark failed");
    let rows_failed = list_pending_scheduled(db, Some("alice")).expect("list after failure");
    assert_eq!(rows_failed.len(), 1, "failed row must remain available for retry");
    assert_eq!(rows_failed[0].status, "failed");
    assert_eq!(rows_failed[0].error_msg, "offline");
    assert_eq!(rows_failed[0].text, "Hello Alice");

    let retried = claim_scheduled_message_now(db, msg.id)
        .expect("retry claim")
        .expect("failed row must be claimable for retry");
    assert_eq!(retried.status, "sending");
    assert!(retried.error_msg.is_empty());

    mark_scheduled_sent(db, msg.id).expect("mark sent");
    let rows_after_sent = list_pending_scheduled(db, Some("alice")).expect("list after sent");
    assert!(rows_after_sent.is_empty());
    assert!(claim_scheduled_message_now(db, msg.id)
        .expect("claim after sent")
        .is_none());
}

#[test]
fn issue388_send_now_path_never_deletes_before_delivery() {
    let modals_src = include_str!("../src/gui/modals.rs");
    let start = modals_src
        .find("if let Some(item) = action_send_now")
        .expect("action_send_now handler must exist");
    let snippet = &modals_src[start..(start + 400).min(modals_src.len())];
    assert!(
        snippet.contains("self.trigger_send_scheduled_now(item.id)"),
        "action_send_now must delegate to trigger_send_scheduled_now"
    );
    assert!(
        !snippet.contains("cancel_scheduled_message"),
        "action_send_now must never delete the scheduled row before delivery"
    );

    let gui_src = include_str!("../src/gui.rs");
    let fn_start = gui_src
        .find("pub(super) fn trigger_send_scheduled_now(")
        .expect("trigger_send_scheduled_now must exist");
    let fn_body = &gui_src[fn_start..(fn_start + 1800).min(gui_src.len())];
    assert!(fn_body.contains("claim_scheduled_message_now"));
    assert!(fn_body.contains("WorkerCmd::SendScheduledNow"));
    assert!(fn_body.contains("mark_scheduled_failed"));
}

#[test]
fn issue393_mai_8h_always_targets_tomorrow_08_00_at_all_hours() {
    let expected_tomorrow_8h = local_ts(2027, 1, 16, 8, 0, 0);

    for (h, m) in [(7, 59), (8, 0), (10, 30), (22, 0)] {
        let now = local_ts(2027, 1, 15, h, m, 0);
        let presets = reminder_quick_presets(now);
        let (_, ts_mai_8h) = presets
            .iter()
            .find(|(lbl, _)| lbl == "Mai 8h")
            .expect("Mai 8h preset must exist");
        assert_eq!(
            *ts_mai_8h, expected_tomorrow_8h,
            "At {h:02}:{m:02} on 15/01/2027, Mai 8h must resolve to 16/01/2027 08:00, not 17/01"
        );
    }
}

#[test]
fn issue393_reminder_21h_label_matches_actual_day() {
    let morning = local_ts(2027, 1, 15, 10, 30, 0);
    let presets_morning = reminder_quick_presets(morning);
    let (lbl_morning, ts_morning) = &presets_morning[2];
    assert_eq!(lbl_morning, "Tối nay (21:00)");
    assert_eq!(*ts_morning, local_ts(2027, 1, 15, 21, 0, 0));

    let late_night = local_ts(2027, 1, 15, 22, 0, 0);
    let presets_late = reminder_quick_presets(late_night);
    let (lbl_late, ts_late) = &presets_late[2];
    assert_eq!(lbl_late, "Tối mai (21:00)");
    assert_eq!(*ts_late, local_ts(2027, 1, 16, 21, 0, 0));
}

#[test]
fn issue393_today18h_preset_label_matches_resolved_timestamp() {
    let t_1758 = local_ts(2027, 1, 15, 17, 58, 0);
    assert_eq!(
        SchedulePreset::Today18h.resolve_unix_ts(t_1758),
        local_ts(2027, 1, 15, 18, 0, 0)
    );
    assert_eq!(
        SchedulePreset::Today18h.short_label_at(t_1758),
        "🌆 Tối nay 18:00"
    );
    assert!(SchedulePreset::Today18h
        .label_at(t_1758)
        .contains("18:00 · 15/01/2027"));

    for (h, m) in [(17, 59), (19, 0)] {
        let now = local_ts(2027, 1, 15, h, m, 0);
        assert_eq!(
            SchedulePreset::Today18h.resolve_unix_ts(now),
            local_ts(2027, 1, 15, 21, 0, 0)
        );
        assert_eq!(
            SchedulePreset::Today18h.short_label_at(now),
            "🌙 Tối nay 21:00"
        );
        assert!(SchedulePreset::Today18h
            .label_at(now)
            .contains("21:00 · 15/01/2027"));
    }

    let t_2200 = local_ts(2027, 1, 15, 22, 0, 0);
    assert_eq!(
        SchedulePreset::Today18h.resolve_unix_ts(t_2200),
        local_ts(2027, 1, 16, 18, 0, 0)
    );
    assert_eq!(
        SchedulePreset::Today18h.short_label_at(t_2200),
        "🌅 Mai 18:00"
    );
    assert!(SchedulePreset::Today18h
        .label_at(t_2200)
        .contains("18:00 · 16/01/2027"));
}

#[test]
fn issue393_remind_picker_persists_validation_error_and_uses_safe_presets() {
    let ws_src = include_str!("../src/gui/workspace.rs");
    let start = ws_src
        .find("egui::Id::new(\"remind_picker\")")
        .expect("remind_picker window must exist");
    let end = ws_src[start..]
        .find("egui::Id::new(\"reminder_list_modal\")")
        .map(|off| start + off)
        .expect("reminder_list_modal must follow remind_picker");
    let body = &ws_src[start..end];

    assert!(
        body.contains("crate::scheduler::reminder_quick_presets(now_sec)"),
        "remind_picker must use reminder_quick_presets"
    );
    assert!(
        !body.contains("now_sec + 86_400"),
        "remind_picker must not add 86_400 before parsing 08:00"
    );
    assert!(
        body.contains("self.remind_custom_error = Some(e)"),
        "remind_picker must persist validation errors in self.remind_custom_error"
    );
    assert!(
        body.contains("if resp.changed()"),
        "remind_picker must clear persisted error when user edits the input"
    );
    assert!(
        !body.contains("let mut save_err: Option<String> = None;"),
        "remind_picker must not use a frame-local save_err that vanishes after 1 frame"
    );
}
