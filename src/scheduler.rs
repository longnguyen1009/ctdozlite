//! Scheduled message delivery (`Hẹn giờ gửi tin nhắn` & `Nhắc hẹn`, #38, #24).
//!
//! Persists scheduled messages in SQLite (`zalo_history.db`, table `scheduled_messages`)
//! so pending deliveries survive application restarts. The background worker polls
//! [`claim_due_scheduled_messages`] and dispatches due items through `chat::send_message`.

use anyhow::Result;
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

pub const DEFAULT_DB_PATH: &str = "zalo_history.db";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulePreset {
    In15Minutes,
    In1Hour,
    Today18h,
    Tomorrow08h,
}

impl SchedulePreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::In15Minutes => "Sau 15 phút",
            Self::In1Hour => "Sau 1 giờ",
            Self::Today18h => "Chiều tối nay (18:00)",
            Self::Tomorrow08h => "Sáng mai (08:00)",
        }
    }

    pub fn resolve_unix_ts(self, now_ts: i64) -> i64 {
        compute_preset_timestamp(now_ts, self)
    }

    /// Dynamic short button label derived from the actual resolved timestamp for `now_ts`,
    /// so the UI button never advertises a different hour or day than what will be scheduled.
    pub fn short_label_at(self, now_ts: i64) -> &'static str {
        match self {
            Self::In15Minutes => "⚡ +15 phút",
            Self::In1Hour => "⏱ +1 giờ",
            Self::Today18h => {
                let target_ts = self.resolve_unix_ts(now_ts);
                if let (Some(now_dt), Some(target_dt)) = (
                    Local.timestamp_opt(now_ts, 0).single(),
                    Local.timestamp_opt(target_ts, 0).single(),
                ) {
                    if target_dt.date_naive() == now_dt.date_naive() {
                        if target_dt.hour() >= 21 {
                            return "🌙 Tối nay 21:00";
                        }
                        return "🌆 Tối nay 18:00";
                    }
                    return "🌅 Mai 18:00";
                }
                "🌆 Tối nay 18:00"
            }
            Self::Tomorrow08h => "🌅 Mai 08:00",
        }
    }

    /// Dynamic descriptive tooltip label matching the actual resolved timestamp for `now_ts`.
    pub fn label_at(self, now_ts: i64) -> String {
        let target_ts = self.resolve_unix_ts(now_ts);
        let formatted = format_schedule_time(target_ts);
        match self {
            Self::In15Minutes => format!("Sau 15 phút ({formatted})"),
            Self::In1Hour => format!("Sau 1 giờ ({formatted})"),
            Self::Today18h => {
                if let (Some(now_dt), Some(target_dt)) = (
                    Local.timestamp_opt(now_ts, 0).single(),
                    Local.timestamp_opt(target_ts, 0).single(),
                ) {
                    if target_dt.date_naive() == now_dt.date_naive() {
                        if target_dt.hour() >= 21 {
                            return format!("Tối nay 21:00 ({formatted})");
                        }
                        return format!("Chiều tối nay 18:00 ({formatted})");
                    }
                    return format!("Chiều tối mai 18:00 ({formatted})");
                }
                format!("Chiều tối nay 18:00 ({formatted})")
            }
            Self::Tomorrow08h => format!("Sáng mai 08:00 ({formatted})"),
        }
    }
}

/// Quick reminder presets `(label, target_unix_ts)` whose labels always match their resolved date/time.
pub fn reminder_quick_presets(now_ts: i64) -> Vec<(String, i64)> {
    let ts_21 = parse_custom_schedule_input("21:00", now_ts).unwrap_or(now_ts + 3 * 3600);
    let label_21 = match (
        Local.timestamp_opt(now_ts, 0).single(),
        Local.timestamp_opt(ts_21, 0).single(),
    ) {
        (Some(now_dt), Some(target_dt)) if target_dt.date_naive() != now_dt.date_naive() => {
            "Tối mai (21:00)"
        }
        _ => "Tối nay (21:00)",
    };
    let ts_tom_8 = compute_preset_timestamp(now_ts, SchedulePreset::Tomorrow08h);
    vec![
        ("+15 phút".to_string(), now_ts + 15 * 60),
        ("+1 giờ".to_string(), now_ts + 3600),
        (label_21.to_string(), ts_21),
        ("Mai 8h".to_string(), ts_tom_8),
    ]
}

/// Summary of scheduled messages belonging to a single thread, separating `pending`, `sending`,
/// and `failed` rows so failed deliveries are never presented as upcoming ("Tiếp theo").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThreadScheduleSummary {
    pub next_pending: Option<ScheduledMessage>,
    pub pending_count: usize,
    pub sending_count: usize,
    pub failed: Vec<ScheduledMessage>,
}

impl ThreadScheduleSummary {
    pub fn is_empty(&self) -> bool {
        self.pending_count == 0 && self.sending_count == 0 && self.failed.is_empty()
    }
}

/// Partition scheduled messages for `thread_id` into upcoming `pending`, in-flight `sending`,
/// and `failed` items.
pub fn summarize_thread_scheduled(
    items: &[ScheduledMessage],
    thread_id: &str,
) -> ThreadScheduleSummary {
    let mut summary = ThreadScheduleSummary::default();
    for item in items.iter().filter(|s| s.thread_id == thread_id) {
        match item.status.as_str() {
            "pending" => {
                summary.pending_count += 1;
                let replace = match &summary.next_pending {
                    None => true,
                    Some(cur) => (item.deliver_at, item.id) < (cur.deliver_at, cur.id),
                };
                if replace {
                    summary.next_pending = Some(item.clone());
                }
            }
            "sending" => {
                summary.sending_count += 1;
            }
            "failed" => {
                summary.failed.push(item.clone());
            }
            _ => {}
        }
    }
    summary
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Format the chat-bar scheduled status banner for a thread.
/// Never displays a `failed` item as "Tiếp theo".
pub fn format_thread_schedule_banner(summary: &ThreadScheduleSummary) -> Option<String> {
    if let Some(ref next) = summary.next_pending {
        let mut line = format!(
            "🕒 Hẹn giờ gửi ({}) · Tiếp theo lúc {}: \"{}\"",
            summary.pending_count,
            format_schedule_time(next.deliver_at),
            truncate_preview(&next.text, 36)
        );
        if !summary.failed.is_empty() {
            line.push_str(&format!(" · ⚠ {} thất bại", summary.failed.len()));
        }
        if summary.sending_count > 0 {
            line.push_str(&format!(" · đang gửi {}", summary.sending_count));
        }
        return Some(line);
    }
    if let Some(first_failed) = summary.failed.first() {
        let err_part = if first_failed.error_msg.trim().is_empty() {
            String::new()
        } else {
            format!(" ({})", truncate_preview(first_failed.error_msg.trim(), 40))
        };
        return Some(format!(
            "⚠ {} tin hẹn giờ gửi thất bại: \"{}\"{err_part}",
            summary.failed.len(),
            truncate_preview(&first_failed.text, 36)
        ));
    }
    if summary.sending_count > 0 {
        return Some(format!("⏳ Đang gửi {} tin hẹn giờ…", summary.sending_count));
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduledMessage {
    pub id: i64,
    pub thread_id: String,
    pub thread_name: String,
    pub is_group: bool,
    pub text: String,
    /// Target delivery time in Unix epoch seconds.
    pub deliver_at: i64,
    /// Creation time in Unix epoch seconds.
    pub created_at: i64,
    /// `'pending'`, `'sending'`, `'sent'`, `'cancelled'`, `'failed'`.
    pub status: String,
    pub error_msg: String,
}

fn open_scheduler_db(db_path: &str) -> Result<Connection> {
    let conn = if db_path == ":memory:" {
        Connection::open_in_memory()?
    } else {
        Connection::open(db_path)?
    };
    init_scheduler_schema(&conn)?;
    Ok(conn)
}

pub fn init_scheduler_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS scheduled_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            thread_id TEXT NOT NULL,
            thread_name TEXT NOT NULL DEFAULT '',
            is_group INTEGER NOT NULL DEFAULT 0,
            text TEXT NOT NULL,
            deliver_at INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            error_msg TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_sched_status_deliver
            ON scheduled_messages(status, deliver_at);",
    )?;
    Ok(())
}

/// Compute a target Unix timestamp (seconds) from a quick preset relative to `now_ts`.
pub fn compute_preset_timestamp(now_ts: i64, preset: SchedulePreset) -> i64 {
    match preset {
        SchedulePreset::In15Minutes => now_ts + 15 * 60,
        SchedulePreset::In1Hour => now_ts + 60 * 60,
        SchedulePreset::Today18h => {
            if let Some(dt) = Local.timestamp_opt(now_ts, 0).single() {
                let date = dt.date_naive();
                if let Some(target_naive) = date.and_hms_opt(18, 0, 0) {
                    if let Some(target_dt) = Local.from_local_datetime(&target_naive).single() {
                        let ts = target_dt.timestamp();
                        if ts > now_ts + 60 {
                            return ts;
                        }
                    }
                }
                // If past 18:00 today, schedule for 21:00 today or 18:00 tomorrow
                if dt.hour() < 21 {
                    if let Some(t21) = date.and_hms_opt(21, 0, 0) {
                        if let Some(dt21) = Local.from_local_datetime(&t21).single() {
                            if dt21.timestamp() > now_ts + 60 {
                                return dt21.timestamp();
                            }
                        }
                    }
                }
                if let Some(next_day) = date.succ_opt() {
                    if let Some(t18) = next_day.and_hms_opt(18, 0, 0) {
                        if let Some(dt18) = Local.from_local_datetime(&t18).single() {
                            return dt18.timestamp();
                        }
                    }
                }
            }
            now_ts + 3 * 3600
        }
        SchedulePreset::Tomorrow08h => {
            if let Some(dt) = Local.timestamp_opt(now_ts, 0).single() {
                let date = dt.date_naive();
                if let Some(next_day) = date.succ_opt() {
                    if let Some(t08) = next_day.and_hms_opt(8, 0, 0) {
                        if let Some(dt08) = Local.from_local_datetime(&t08).single() {
                            return dt08.timestamp();
                        }
                    }
                }
            }
            now_ts + 12 * 3600
        }
    }
}

/// Parse user-entered schedule time (`+15m`, `+2h`, `HH:MM`, `DD/MM/YYYY HH:MM`, `YYYY-MM-DD HH:MM`).
pub fn parse_custom_schedule_input(input: &str, now_ts: i64) -> Result<i64, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(
            "Vui lòng nhập thời gian hẹn giờ (ví dụ: 08:00, +30m, 2026-12-31 09:30)".into(),
        );
    }
    if let Some(rest) = s.strip_prefix('+') {
        let rest = rest.trim();
        if let Some(mins) = rest.strip_suffix('m').or_else(|| rest.strip_suffix("ph")) {
            let n: i64 = mins
                .trim()
                .parse()
                .map_err(|_| "Số phút không hợp lệ (ví dụ: +15m)".to_string())?;
            if n <= 0 {
                return Err("Thời gian hẹn giờ phải lớn hơn thời điểm hiện tại".into());
            }
            return Ok(now_ts + n * 60);
        }
        if let Some(hours) = rest.strip_suffix('h').or_else(|| rest.strip_suffix('g')) {
            let n: i64 = hours
                .trim()
                .parse()
                .map_err(|_| "Số giờ không hợp lệ (ví dụ: +2h)".to_string())?;
            if n <= 0 {
                return Err("Thời gian hẹn giờ phải lớn hơn thời điểm hiện tại".into());
            }
            return Ok(now_ts + n * 3600);
        }
    }

    let now_local = Local
        .timestamp_opt(now_ts, 0)
        .single()
        .ok_or_else(|| "Không xác định được múi giờ hệ thống".to_string())?;

    // Try full datetime formats first (including `%H:%M · %d/%m/%Y` emitted by `format_schedule_time`)
    let rel_cand = s.strip_prefix('+').unwrap_or(s).trim();
    if let Some(secs) = rel_cand.strip_suffix('s') {
        if let Ok(n) = secs.trim().parse::<i64>() {
            if n <= 0 {
                return Err("Thời gian hẹn giờ phải lớn hơn thời điểm hiện tại".into());
            }
            return Ok(now_ts + n);
        }
    }
    if let Some(mins) = rel_cand
        .strip_suffix("ph")
        .or_else(|| rel_cand.strip_suffix('p'))
        .or_else(|| rel_cand.strip_suffix('m'))
    {
        if let Ok(n) = mins.trim().parse::<i64>() {
            if n <= 0 {
                return Err("Thời gian hẹn giờ phải lớn hơn thời điểm hiện tại".into());
            }
            return Ok(now_ts + n * 60);
        }
    }
    if let Some(hours) = rel_cand
        .strip_suffix('h')
        .or_else(|| rel_cand.strip_suffix('g'))
    {
        if let Ok(n) = hours.trim().parse::<i64>() {
            if n <= 0 {
                return Err("Thời gian hẹn giờ phải lớn hơn thời điểm hiện tại".into());
            }
            return Ok(now_ts + n * 3600);
        }
    }
    for fmt in [
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%d/%m/%Y %H:%M",
        "%d/%m/%Y %H:%M:%S",
        "%d-%m-%Y %H:%M",
        "%H:%M · %d/%m/%Y",
        "%H:%M %d/%m/%Y",
    ] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            if let Some(ldt) = Local.from_local_datetime(&ndt).single() {
                let ts = ldt.timestamp();
                if ts <= now_ts {
                    return Err("Thời điểm hẹn giờ phải nằm trong tương lai".into());
                }
                return Ok(ts);
            }
        }
    }

    // Try `DD/MM HH:MM` (current year)
    if let Some((dpart, tpart)) = s.split_once(' ') {
        if let Some((dd, mm)) = dpart.split_once('/') {
            if dd.split('/').count() == 1 && mm.split('/').count() == 1 {
                if let (Ok(d), Ok(m)) = (dd.trim().parse::<u32>(), mm.trim().parse::<u32>()) {
                    if let Ok(nt) = NaiveTime::parse_from_str(tpart.trim(), "%H:%M") {
                        if let Some(nd) = NaiveDate::from_ymd_opt(now_local.year(), m, d) {
                            let ndt = nd.and_time(nt);
                            if let Some(ldt) = Local.from_local_datetime(&ndt).single() {
                                let ts = ldt.timestamp();
                                if ts > now_ts {
                                    return Ok(ts);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Try `HH:MM` (today if in future, else tomorrow)
    for tfmt in ["%H:%M", "%H:%M:%S"] {
        if let Ok(nt) = NaiveTime::parse_from_str(s, tfmt) {
            let today = now_local.date_naive();
            let ndt = today.and_time(nt);
            if let Some(ldt) = Local.from_local_datetime(&ndt).single() {
                if ldt.timestamp() > now_ts {
                    return Ok(ldt.timestamp());
                }
            }
            if let Some(tomorrow) = today.succ_opt() {
                let ndt_tom = tomorrow.and_time(nt);
                if let Some(ldt_tom) = Local.from_local_datetime(&ndt_tom).single() {
                    return Ok(ldt_tom.timestamp());
                }
            }
        }
    }

    Err("Định dạng thời gian không hợp lệ. Hỗ trợ: HH:MM (vd 08:00), DD/MM/YYYY HH:MM, YYYY-MM-DD HH:MM, hoặc +30m / +2h".into())
}

/// Format a scheduled delivery timestamp in local civil time (`HH:MM · DD/MM/YYYY`).
pub fn format_schedule_time(deliver_at: i64) -> String {
    if let Some(dt) = Local.timestamp_opt(deliver_at, 0).single() {
        dt.format("%H:%M · %d/%m/%Y").to_string()
    } else {
        format!("{deliver_at}")
    }
}
/// Nhãn mốc nhắc tương đối ("15 phút nữa · HH:MM · DD/MM/YYYY") cho modal nhắc tin (WaveA1).
/// Quá khứ → "tới hạn". Không dep mới, chỉ dùng `chrono::Local`.
pub fn format_reminder_time(due_at: i64, now_ts: i64) -> String {
    let when = format_schedule_time(due_at);
    let delta = due_at.saturating_sub(now_ts);
    if delta <= 0 {
        return format!("tới hạn · {when}");
    }
    let rel = if delta < 3600 {
        format!("{} phút nữa", (delta + 59) / 60)
    } else if delta < 86_400 {
        let h = delta / 3600;
        let m = (delta % 3600) / 60;
        if m == 0 {
            format!("{h} giờ nữa")
        } else {
            format!("{h} giờ {m} phút nữa")
        }
    } else {
        format!("{} ngày nữa", delta / 86_400)
    };
    format!("{rel} · {when}")
}

/// Insert a new scheduled message into SQLite.
pub fn schedule_message(
    db_path: &str,
    thread_id: &str,
    thread_name: &str,
    is_group: bool,
    text: &str,
    deliver_at: i64,
    now_ts: i64,
) -> Result<ScheduledMessage> {
    validate_scheduled_message(thread_id, text, deliver_at, now_ts)?;
    let conn = open_scheduler_db(db_path)?;
    insert_scheduled_message(
        &conn,
        thread_id,
        thread_name,
        is_group,
        text,
        deliver_at,
        now_ts,
    )
}

pub(crate) fn validate_scheduled_message(
    thread_id: &str,
    text: &str,
    deliver_at: i64,
    now_ts: i64,
) -> Result<()> {
    if text.trim().is_empty() {
        anyhow::bail!("Nội dung tin nhắn hẹn giờ không được để trống");
    }
    if thread_id.trim().is_empty() {
        anyhow::bail!("Thiếu định danh hội thoại (thread_id)");
    }
    if deliver_at <= now_ts {
        anyhow::bail!("Thời điểm phát tin phải lớn hơn thời gian hiện tại");
    }
    Ok(())
}

pub(crate) fn insert_scheduled_message(
    conn: &Connection,
    thread_id: &str,
    thread_name: &str,
    is_group: bool,
    text: &str,
    deliver_at: i64,
    now_ts: i64,
) -> Result<ScheduledMessage> {
    let trimmed = text.trim();
    conn.execute(
        "INSERT INTO scheduled_messages (thread_id, thread_name, is_group, text, deliver_at, created_at, status, error_msg)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', '')",
        params![
            thread_id,
            thread_name,
            if is_group { 1 } else { 0 },
            trimmed,
            deliver_at,
            now_ts,
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(ScheduledMessage {
        id,
        thread_id: thread_id.to_string(),
        thread_name: thread_name.to_string(),
        is_group,
        text: trimmed.to_string(),
        deliver_at,
        created_at: now_ts,
        status: "pending".into(),
        error_msg: String::new(),
    })
}

/// List all pending (or failed) scheduled messages, optionally filtered by `thread_id`.
pub fn list_pending_scheduled(
    db_path: &str,
    thread_id: Option<&str>,
) -> Result<Vec<ScheduledMessage>> {
    let conn = Connection::open(db_path)?;
    list_pending_scheduled_on(&conn, thread_id)
}

pub(crate) fn list_pending_scheduled_on(
    conn: &Connection,
    thread_id: Option<&str>,
) -> Result<Vec<ScheduledMessage>> {
    let has_table: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'scheduled_messages')",
        [],
        |row| row.get(0),
    )?;
    if !has_table {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    if let Some(tid) = thread_id {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, thread_name, is_group, text, deliver_at, created_at, status, error_msg
             FROM scheduled_messages
             WHERE thread_id = ?1 AND status IN ('pending', 'sending', 'failed')
             ORDER BY deliver_at ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![tid], map_scheduled_row)?;
        for r in rows {
            out.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, thread_name, is_group, text, deliver_at, created_at, status, error_msg
             FROM scheduled_messages
             WHERE status IN ('pending', 'sending', 'failed')
             ORDER BY deliver_at ASC, id ASC",
        )?;
        let rows = stmt.query_map([], map_scheduled_row)?;
        for r in rows {
            out.push(r?);
        }
    }
    Ok(out)
}

fn map_scheduled_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduledMessage> {
    let is_group_i: i64 = row.get(3).unwrap_or(0);
    Ok(ScheduledMessage {
        id: row.get(0)?,
        thread_id: row.get(1)?,
        thread_name: row.get(2).unwrap_or_default(),
        is_group: is_group_i != 0,
        text: row.get(4)?,
        deliver_at: row.get(5)?,
        created_at: row.get(6).unwrap_or(0),
        status: row.get(7).unwrap_or_else(|_| "pending".into()),
        error_msg: row.get(8).unwrap_or_default(),
    })
}

/// Update text and/or delivery timestamp of a pending scheduled message (#38).
pub fn update_scheduled_message(
    db_path: &str,
    id: i64,
    new_text: &str,
    new_deliver_at: i64,
) -> Result<bool> {
    let trimmed = new_text.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Nội dung tin nhắn hẹn giờ không được để trống");
    }
    let conn = open_scheduler_db(db_path)?;
    let updated = conn.execute(
        "UPDATE scheduled_messages
         SET text = ?1, deliver_at = ?2, status = 'pending', error_msg = ''
         WHERE id = ?3 AND status IN ('pending', 'failed')",
        params![trimmed, new_deliver_at, id],
    )?;
    Ok(updated > 0)
}

/// Cancel and remove a scheduled message before it is sent (#38).
pub fn cancel_scheduled_message(db_path: &str, id: i64) -> Result<bool> {
    let conn = open_scheduler_db(db_path)?;
    cancel_scheduled_message_on(&conn, id)
}

/// Delete scheduled message `id` while it is still `pending` or `failed`. A `sending` row is
/// being delivered by the worker and a `sent` row is gone, so both answer `false`.
pub(crate) fn cancel_scheduled_message_on(conn: &Connection, id: i64) -> Result<bool> {
    let changed = conn.execute(
        "DELETE FROM scheduled_messages WHERE id = ?1 AND status IN ('pending', 'failed')",
        params![id],
    )?;
    Ok(changed > 0)
}

/// Toast text for the result of [`cancel_scheduled_message`].
pub fn cancel_result_message(result: &Result<bool>) -> String {
    match result {
        Ok(true) => "Đã hủy tin nhắn hẹn giờ".to_string(),
        Ok(false) => "Tin nhắn hẹn giờ đang được gửi hoặc đã gửi, không thể hủy".to_string(),
        Err(e) => format!("⚠️ Lỗi hủy tin nhắn hẹn giờ: {e}"),
    }
}

/// Atomically claim all scheduled messages whose `deliver_at <= now_ts` and `status = 'pending'`.
pub fn claim_due_scheduled_messages(db_path: &str, now_ts: i64) -> Result<Vec<ScheduledMessage>> {
    let conn = open_scheduler_db(db_path)?;
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let res = (|| -> Result<Vec<ScheduledMessage>> {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, thread_name, is_group, text, deliver_at, created_at, status, error_msg
             FROM scheduled_messages
             WHERE status = 'pending' AND deliver_at <= ?1
             ORDER BY deliver_at ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![now_ts], map_scheduled_row)?;
        let mut due = Vec::new();
        for r in rows {
            due.push(r?);
        }
        for item in &due {
            conn.execute(
                "UPDATE scheduled_messages SET status = 'sending' WHERE id = ?1",
                params![item.id],
            )?;
        }
        Ok(due)
    })();
    match res {
        Ok(due) => {
            conn.execute_batch("COMMIT")?;
            Ok(due)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Atomically claim a single `pending` or `failed` scheduled message for immediate delivery
/// by transitioning it to `status = 'sending'` without deleting the row.
/// Returns `Ok(Some(item))` if claimed, or `Ok(None)` if already `'sending'` or absent.
pub fn claim_scheduled_message_now(db_path: &str, id: i64) -> Result<Option<ScheduledMessage>> {
    let conn = open_scheduler_db(db_path)?;
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let res = (|| -> Result<Option<ScheduledMessage>> {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, thread_name, is_group, text, deliver_at, created_at, status, error_msg
             FROM scheduled_messages
             WHERE id = ?1 AND status IN ('pending', 'failed')",
        )?;
        let mut rows = stmt.query_map(params![id], map_scheduled_row)?;
        let Some(first) = rows.next() else {
            return Ok(None);
        };
        let mut item = first?;
        drop(rows);
        drop(stmt);
        let changed = conn.execute(
            "UPDATE scheduled_messages
             SET status = 'sending', error_msg = ''
             WHERE id = ?1 AND status IN ('pending', 'failed')",
            params![id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        item.status = "sending".into();
        item.error_msg.clear();
        Ok(Some(item))
    })();
    match res {
        Ok(claimed) => {
            conn.execute_batch("COMMIT")?;
            Ok(claimed)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Mark a claimed scheduled message as sent (removes it from active queue).
pub fn mark_scheduled_sent(db_path: &str, id: i64) -> Result<()> {
    let conn = open_scheduler_db(db_path)?;
    conn.execute("DELETE FROM scheduled_messages WHERE id = ?1", params![id])?;
    Ok(())
}

/// Record failure on a scheduled message so the user can see the error and retry or edit.
pub fn mark_scheduled_failed(db_path: &str, id: i64, err: &str) -> Result<()> {
    let conn = open_scheduler_db(db_path)?;
    conn.execute(
        "UPDATE scheduled_messages SET status = 'failed', error_msg = ?1 WHERE id = ?2",
        params![err, id],
    )?;
    Ok(())
}

/// Transition any stale `'sending'` rows left behind by an abrupt process exit to `'failed'`
/// so they become visible and editable/retryable instead of being silently re-sent.
pub fn recover_stale_sending_messages(db_path: &str) -> Result<usize> {
    let conn = open_scheduler_db(db_path)?;
    let updated = conn.execute(
        "UPDATE scheduled_messages SET status = 'failed', error_msg = ?1 WHERE status = 'sending'",
        params!["Ứng dụng đã đóng đột ngột khi đang gửi — vui lòng kiểm tra và thử lại"],
    )?;
    Ok(updated)
}
