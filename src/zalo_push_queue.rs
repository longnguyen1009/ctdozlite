//! Durable, account+origin scoped incoming Zalo event push queue for CitiLap Desk.
//!
//! Guarantees P0 reliability for incoming Zalo messages pushed to Bridge (`/api/desk/v1/zalo/events`):
//! - Strict `(origin, account_uin)` scoping on disk and in memory (wrong account/origin never reads or flushes).
//! - Secure local persistence: prefers native SQLite DB references `(thread_id, msg_id, cli_msg_id)` over
//!   plaintext message content, seals the persisted envelope with [`crate::session_vault::seal_session_json`]
//!   (AES-256-GCM + OS-bound key wrapping), writes atomically with private permissions via
//!   [`crate::data_dir::write_private_atomic`], and rejects symlinks/legacy plaintext on load.
//! - Ack-only-on-success: in-flight items remain persisted until HTTP 2xx ack, and recover to pending on restart.
//! - Idempotent dedup across restarts and retries (bounded acked + queued key set).
//! - Bounded retries with exponential backoff; never retries outbound sends.
//! - Poison-pill / invalid event isolation via local pre-validation and binary-split bisection on 400/422.
//! - Sanitized diagnostics for HTTP and network errors (error code, status, count, correlation ID; zero PII/content).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::citilap_bridge::{
    clamp_zalo_push_message, extract_cli_msg_id_from_raw_json, normalized_bridge_origin,
    DeskZaloPushMessage,
};

pub const QUEUE_SCHEMA_VERSION: u32 = 1;
pub const MAX_DURABLE_ZALO_QUEUE_ITEMS: usize = 2000;
pub const MAX_DURABLE_ZALO_DEDUP_KEYS: usize = 8192;
pub const MAX_QUARANTINED_ZALO_ITEMS: usize = 256;
pub const MAX_ZALO_DIAGNOSTICS: usize = 64;
pub const DEFAULT_ZALO_PUSH_BATCH_SIZE: usize = 50;
pub const MAX_ZALO_PUSH_RETRY_ATTEMPTS: u8 = 5;
pub const MAX_ZALO_PUSH_BACKOFF_MS: i64 = 60_000;

static NEXT_CORRELATION_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn next_correlation_id() -> String {
    let seq = NEXT_CORRELATION_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("zp-{seq:08x}")
}

pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Bounded exponential backoff in seconds for retryable incoming Zalo push failures.
pub fn zalo_push_backoff_secs(attempt: u8) -> f64 {
    match attempt {
        0 => 5.0,
        1 => 10.0,
        2 => 20.0,
        3 => 40.0,
        _ => 60.0,
    }
}

/// Bounded exponential backoff with deterministic bounded jitter (`<= 60s`).
pub fn zalo_push_backoff_secs_with_jitter(attempt: u8, jitter_seed: u64) -> f64 {
    let base = zalo_push_backoff_secs(attempt);
    let mixed = jitter_seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let frac = ((mixed >> 33) as f64) / (u32::MAX as f64);
    let spread = (base * 0.15).min(6.0);
    let offset = (frac * 2.0 - 1.0) * spread;
    (base + offset).clamp(1.0, (MAX_ZALO_PUSH_BACKOFF_MS as f64) / 1000.0)
}

/// Strict `(origin, account_uin)` scope key for durable incoming Zalo push queues.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ZaloPushQueueScope {
    pub origin: String,
    pub account_uin: String,
}

impl ZaloPushQueueScope {
    pub fn from_validated(base_url: &str, uin: &str) -> Option<Self> {
        let origin = normalized_bridge_origin(base_url)?;
        let clean_uin = uin.trim();
        if clean_uin.is_empty() || clean_uin.len() > 64 {
            return None;
        }
        Some(Self {
            origin,
            account_uin: clean_uin.to_string(),
        })
    }

    /// Deterministic filename stem derived from `(origin, account_uin)`.
    pub fn scope_file_key(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.origin.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(self.account_uin.trim().as_bytes());
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    }
}

/// Sanitized, PII-free diagnostic record for HTTP/network push errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZaloPushDiagnostic {
    pub code: String,
    pub status_code: Option<u16>,
    pub retryable: bool,
    pub is_auth_error: bool,
    pub is_payload_invalid: bool,
    pub batch_size: usize,
    pub timestamp_ms: i64,
    pub correlation_id: String,
}

/// Classify an HTTP status code into a sanitized diagnostic without leaking response bodies or URLs.
pub fn sanitize_http_error_diagnostic(
    status: u16,
    batch_size: usize,
    correlation_id: &str,
) -> ZaloPushDiagnostic {
    let (code, retryable, is_auth_error, is_payload_invalid) = match status {
        400 => ("HTTP_400", false, false, true),
        401 => ("HTTP_401", true, true, false),
        403 => ("HTTP_403", true, true, false),
        404 => ("HTTP_404", true, false, false),
        408 => ("HTTP_408", true, false, false),
        409 => ("HTTP_409", true, false, false),
        422 => ("HTTP_422", false, false, true),
        429 => ("HTTP_429", true, false, false),
        500..=599 => ("HTTP_5XX", true, false, false),
        400..=499 => ("HTTP_4XX", false, false, true),
        _ => ("HTTP_OTHER", true, false, false),
    };
    ZaloPushDiagnostic {
        code: code.to_string(),
        status_code: Some(status),
        retryable,
        is_auth_error,
        is_payload_invalid,
        batch_size,
        timestamp_ms: now_epoch_ms(),
        correlation_id: sanitize_correlation_id(correlation_id),
    }
}

/// Classify a network/transport error into a sanitized diagnostic without exposing raw URLs or tokens.
pub fn sanitize_network_error_diagnostic(
    err: &reqwest::Error,
    batch_size: usize,
    correlation_id: &str,
) -> ZaloPushDiagnostic {
    let code = if err.is_timeout() {
        "NET_TIMEOUT"
    } else if err.is_connect() {
        "NET_CONNECT"
    } else if err.is_body() || err.is_decode() {
        "NET_BODY"
    } else {
        "NET_REQUEST"
    };
    ZaloPushDiagnostic {
        code: code.to_string(),
        status_code: err.status().map(|s| s.as_u16()),
        retryable: true,
        is_auth_error: false,
        is_payload_invalid: false,
        batch_size,
        timestamp_ms: now_epoch_ms(),
        correlation_id: sanitize_correlation_id(correlation_id),
    }
}

/// Sanitize a generic diagnostic code (for non-HTTP local/bridge errors).
pub fn sanitize_error_code(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "PUSH_FAILED".to_string()
    } else {
        cleaned.to_ascii_uppercase()
    }
}

fn sanitize_correlation_id(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(32)
        .collect();
    if cleaned.is_empty() {
        next_correlation_id()
    } else {
        cleaned
    }
}

/// Local pre-validation for an incoming Zalo push message.
/// Returns `Ok(())` when structurally valid, or a sanitized static error code when invalid.
pub fn validate_zalo_push_message(msg: &DeskZaloPushMessage) -> Result<(), &'static str> {
    let tid = msg.thread_id.trim();
    if tid.is_empty() || tid == "0" || tid.len() > 64 {
        return Err("INVALID_THREAD_ID");
    }
    let mid = msg.msg_id.trim();
    if mid.is_empty() || mid.len() > 128 {
        return Err("INVALID_MSG_ID");
    }
    if mid.starts_with("backup:") {
        return Err("BACKUP_MSG_EXCLUDED");
    }
    let has_text = !msg.text.trim().is_empty();
    let has_media = msg.image_url.as_deref().is_some_and(|u| !u.trim().is_empty());
    let has_structured_type = {
        let t = msg.msg_type.trim();
        !t.is_empty() && t != "webchat"
    };
    if !has_text && !has_media && !has_structured_type {
        return Err("EMPTY_PAYLOAD");
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum QueueItemState {
    Pending,
    InFlight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedQueueItem {
    thread_id: String,
    msg_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cli_msg_id: Option<String>,
    enqueued_at_ms: i64,
    #[serde(default)]
    attempt_count: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_retry_at_ms: Option<i64>,
    state: QueueItemState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_error_code: Option<String>,
    /// True when `(thread_id, msg_id)` is confirmed present in the account's native SQLite DB.
    /// When true, `fallback_payload` is omitted on disk so zero message content is duplicated.
    #[serde(default)]
    native_db_ref: bool,
    /// Optional fallback payload (only kept inside the encrypted vault envelope when the message
    /// is not yet confirmed in native SQLite DB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fallback_payload: Option<DeskZaloPushMessage>,
}

/// Quarantined invalid item (metadata only — never stores plaintext customer content).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantinedZaloItem {
    pub thread_id: String,
    pub msg_id: String,
    pub reason_code: String,
    pub quarantined_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedQueueFile {
    schema_version: u32,
    origin: String,
    account_uin: String,
    items: Vec<PersistedQueueItem>,
    acked_keys: Vec<(String, String)>,
    #[serde(default)]
    quarantined: Vec<QuarantinedZaloItem>,
    #[serde(default)]
    consecutive_retry_attempts: u8,
    #[serde(default)]
    active_batch_limit: usize,
    #[serde(default)]
    diagnostics: Vec<ZaloPushDiagnostic>,
}

/// A batch taken from the durable queue and marked in-flight until acked.
#[derive(Debug, Clone)]
pub struct ZaloPushBatch {
    pub correlation_id: String,
    pub messages: Vec<DeskZaloPushMessage>,
    pub keys: Vec<(String, String)>,
}

/// Result of handling a failed batch delivery.
#[derive(Debug, Clone, PartialEq)]
pub enum ZaloPushFailureOutcome {
    /// Non-retryable 400/422 on a multi-item batch: split batch size in half to isolate the bad item.
    Bisecting { next_batch_limit: usize },
    /// Isolated and quarantined invalid item(s); remaining valid items can proceed immediately.
    QuarantinedInvalid { count: usize },
    /// Retryable HTTP/network failure: scheduled bounded exponential backoff.
    ScheduledRetry { delay_secs: f64, attempt: u8 },
    /// Retry budget exhausted for the current outage window; items remain durably preserved until reconnect.
    RetryBudgetExhausted,
    /// Auth error (401/403): items remain durably preserved and paused until auth is refreshed.
    PausedForAuth,
}

/// Outcome of applying a per-item or legacy HTTP 2xx acknowledgement.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZaloPushAckReport {
    pub acked: usize,
    pub quarantined: usize,
    pub requeued: usize,
    pub next_retry_delay_secs: Option<f64>,
    pub retry_budget_exhausted: bool,
}

/// Outcome of enqueueing messages into the durable queue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZaloEnqueueReport {
    pub enqueued: usize,
    pub deduplicated: usize,
    pub quarantined_invalid: usize,
}

/// Durable, account+origin scoped incoming Zalo event push queue.
pub struct DurableZaloPushQueue {
    scope: ZaloPushQueueScope,
    file_path: Option<PathBuf>,
    items: Vec<PersistedQueueItem>,
    /// In-memory cache of payloads for zero-I/O flushing while process stays alive.
    mem_payloads: HashMap<(String, String), DeskZaloPushMessage>,
    acked_order: VecDeque<(String, String)>,
    acked_set: HashSet<(String, String)>,
    quarantined: VecDeque<QuarantinedZaloItem>,
    quarantined_set: HashSet<(String, String)>,
    diagnostics: VecDeque<ZaloPushDiagnostic>,
    consecutive_retry_attempts: u8,
    active_batch_limit: usize,
    retry_exhausted: bool,
    paused_for_auth: bool,
    in_flight_correlation_id: Option<String>,
}

impl DurableZaloPushQueue {
    /// Open or create a durable queue scoped to `(origin, account_uin)`.
    ///
    /// When `root_dir` is `Some`, loads any existing encrypted queue file for this exact scope,
    /// verifies `(origin, account_uin)` inside the decrypted envelope, and recovers any previously
    /// `InFlight` (unacked) items back to `Pending`.
    pub fn open_scoped(root_dir: Option<&Path>, scope: ZaloPushQueueScope) -> Self {
        let file_path = root_dir.map(|dir| {
            dir.join(format!("{}.vault.json", scope.scope_file_key()))
        });
        let mut queue = Self {
            scope: scope.clone(),
            file_path: file_path.clone(),
            items: Vec::new(),
            mem_payloads: HashMap::new(),
            acked_order: VecDeque::new(),
            acked_set: HashSet::new(),
            quarantined: VecDeque::new(),
            quarantined_set: HashSet::new(),
            diagnostics: VecDeque::new(),
            consecutive_retry_attempts: 0,
            active_batch_limit: DEFAULT_ZALO_PUSH_BATCH_SIZE,
            retry_exhausted: false,
            paused_for_auth: false,
            in_flight_correlation_id: None,
        };
        if let Some(path) = file_path.as_deref() {
            let _ = queue.load_from_disk(path);
        }
        queue
    }

    pub fn scope(&self) -> &ZaloPushQueueScope {
        &self.scope
    }

    pub fn file_path(&self) -> Option<&Path> {
        self.file_path.as_deref()
    }

    pub fn matches_scope(&self, base_url: &str, uin: &str) -> bool {
        ZaloPushQueueScope::from_validated(base_url, uin)
            .is_some_and(|other| other == self.scope)
    }

    /// Count of items waiting to be dispatched (excludes currently in-flight items).
    pub fn pending_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.state == QueueItemState::Pending)
            .count()
    }

    /// Count of items currently in-flight awaiting HTTP 2xx ack.
    pub fn in_flight_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.state == QueueItemState::InFlight)
            .count()
    }

    /// Total unacked items (pending + in-flight) durably tracked in this scope.
    pub fn total_unacked_count(&self) -> usize {
        self.items.len()
    }

    pub fn acked_count(&self) -> usize {
        self.acked_set.len()
    }

    pub fn quarantined_count(&self) -> usize {
        self.quarantined.len()
    }

    pub fn quarantined_items(&self) -> Vec<QuarantinedZaloItem> {
        self.quarantined.iter().cloned().collect()
    }

    pub fn diagnostics(&self) -> Vec<ZaloPushDiagnostic> {
        self.diagnostics.iter().cloned().collect()
    }

    pub fn consecutive_retry_attempts(&self) -> u8 {
        self.consecutive_retry_attempts
    }

    pub fn is_retry_exhausted(&self) -> bool {
        self.retry_exhausted
    }

    pub fn is_paused_for_auth(&self) -> bool {
        self.paused_for_auth
    }

    pub fn active_batch_limit(&self) -> usize {
        self.active_batch_limit.max(1)
    }

    /// Remaining delay in seconds before the next pending item is eligible for retry,
    /// bounded to `[0.0, 60.0]` so wall-clock jumps backward can never stall retries.
    /// Returns `None` when nothing is eligible to retry (empty, in-flight, auth-paused, or exhausted).
    pub fn next_retry_delay_secs(&self, now_ms: i64) -> Option<f64> {
        if self.paused_for_auth
            || self.retry_exhausted
            || self.in_flight_count() > 0
            || self.pending_count() == 0
        {
            return None;
        }
        let mut earliest_due: Option<i64> = None;
        for item in &self.items {
            if item.state != QueueItemState::Pending {
                continue;
            }
            match item.next_retry_at_ms {
                None => return Some(0.0),
                Some(due) if due <= now_ms => return Some(0.0),
                Some(due) => {
                    earliest_due = Some(match earliest_due {
                        Some(cur) => cur.min(due),
                        None => due,
                    });
                }
            }
        }
        let due = earliest_due?;
        let remaining_ms = due.saturating_sub(now_ms).clamp(0, MAX_ZALO_PUSH_BACKOFF_MS);
        Some(remaining_ms as f64 / 1000.0)
    }

    /// Reset retry budget and auth pause (called on reconnect, BootstrapLoaded, or ZaloAutoBound).
    pub fn reset_retry_budget(&mut self) {
        self.consecutive_retry_attempts = 0;
        self.retry_exhausted = false;
        self.paused_for_auth = false;
        for item in &mut self.items {
            if item.state == QueueItemState::Pending {
                item.next_retry_at_ms = None;
            }
        }
        let _ = self.persist_to_disk();
    }

    /// Enqueue incoming Zalo push messages with local validation, idempotent dedup,
    /// native DB reference preference, and atomic encrypted persistence.
    pub fn enqueue_messages(
        &mut self,
        messages: Vec<DeskZaloPushMessage>,
        native_db_path: Option<&Path>,
    ) -> ZaloEnqueueReport {
        let mut report = ZaloEnqueueReport::default();
        if messages.is_empty() {
            return report;
        }
        let now_ms = now_epoch_ms();
        let mut changed = false;

        for raw_msg in messages {
            let msg = clamp_zalo_push_message(&raw_msg);
            if let Err(reason) = validate_zalo_push_message(&msg) {
                let tid = msg.thread_id.trim().to_string();
                let mid = msg.msg_id.trim().to_string();
                self.record_quarantine(tid, mid, reason, now_ms);
                report.quarantined_invalid += 1;
                changed = true;
                continue;
            }

            let key = (msg.thread_id.clone(), msg.msg_id.clone());
            if self.acked_set.contains(&key)
                || self.quarantined_set.contains(&key)
                || self
                    .items
                    .iter()
                    .any(|i| i.thread_id == key.0 && i.msg_id == key.1)
            {
                report.deduplicated += 1;
                continue;
            }

            if self.items.len() >= MAX_DURABLE_ZALO_QUEUE_ITEMS {
                if let Some(evict_idx) = self
                    .items
                    .iter()
                    .position(|i| i.state == QueueItemState::Pending)
                {
                    let evicted = self.items.remove(evict_idx);
                    self.mem_payloads
                        .remove(&(evicted.thread_id.clone(), evicted.msg_id.clone()));
                    self.record_quarantine(
                        evicted.thread_id,
                        evicted.msg_id,
                        "QUEUE_CAPACITY_EVICTED",
                        now_ms,
                    );
                } else {
                    self.record_quarantine(
                        key.0,
                        key.1,
                        "QUEUE_CAPACITY_FULL",
                        now_ms,
                    );
                    report.quarantined_invalid += 1;
                    changed = true;
                    continue;
                }
            }

            let has_native_ref = native_db_path
                .is_some_and(|db| native_db_has_message(db, &key.0, &key.1));
            let cli_msg_id = msg.cli_msg_id.clone();
            let fallback_payload = if has_native_ref {
                None
            } else {
                Some(msg.clone())
            };
            self.mem_payloads.insert(key.clone(), msg);
            self.items.push(PersistedQueueItem {
                thread_id: key.0,
                msg_id: key.1,
                cli_msg_id,
                enqueued_at_ms: now_ms,
                attempt_count: 0,
                next_retry_at_ms: None,
                state: QueueItemState::Pending,
                last_error_code: None,
                native_db_ref: has_native_ref,
                fallback_payload,
            });
            report.enqueued += 1;
            changed = true;
        }

        if changed {
            let _ = self.persist_to_disk();
        }
        report
    }

    /// Take the next ready batch (at most one in-flight batch per scope at a time).
    ///
    /// Hydrates messages preferring the account's native SQLite DB (which includes `raw_json.cli_msg_id`),
    /// falling back to in-memory cache or encrypted fallback payload if not yet in native DB.
    pub fn take_next_batch(
        &mut self,
        now_ms: i64,
        max_batch: usize,
        native_db_path: Option<&Path>,
    ) -> Option<ZaloPushBatch> {
        if self.paused_for_auth || self.retry_exhausted {
            return None;
        }
        if self.in_flight_count() > 0 {
            return None;
        }
        let limit = max_batch
            .max(1)
            .min(self.active_batch_limit.max(1));

        let max_allowed_due = now_ms.saturating_add(MAX_ZALO_PUSH_BACKOFF_MS);
        for item in &mut self.items {
            if item.state == QueueItemState::Pending {
                if let Some(due) = item.next_retry_at_ms {
                    if due > max_allowed_due {
                        item.next_retry_at_ms = Some(max_allowed_due);
                    }
                }
            }
        }

        let mut selected_indices: Vec<usize> = Vec::new();
        let mut hydrated_messages: Vec<DeskZaloPushMessage> = Vec::new();
        let mut selected_keys: Vec<(String, String)> = Vec::new();
        let mut unresolvable_indices: Vec<usize> = Vec::new();

        for (idx, item) in self.items.iter().enumerate() {
            if item.state != QueueItemState::Pending {
                continue;
            }
            if let Some(due) = item.next_retry_at_ms {
                if now_ms < due {
                    continue;
                }
            }
            let key = (item.thread_id.clone(), item.msg_id.clone());
            let hydrated = self.hydrate_item(item, native_db_path);
            match hydrated {
                Some(mut msg) => {
                    if msg.cli_msg_id.is_none() {
                        msg.cli_msg_id = item.cli_msg_id.clone();
                    }
                    let msg = clamp_zalo_push_message(&msg);
                    if let Err(reason) = validate_zalo_push_message(&msg) {
                        unresolvable_indices.push(idx);
                        let _ = reason;
                        continue;
                    }
                    selected_indices.push(idx);
                    selected_keys.push(key);
                    hydrated_messages.push(msg);
                    if selected_indices.len() >= limit {
                        break;
                    }
                }
                None => {
                    unresolvable_indices.push(idx);
                }
            }
        }

        if !unresolvable_indices.is_empty() {
            let unresolvable_set: HashSet<usize> = unresolvable_indices.iter().copied().collect();
            for idx in unresolvable_indices.into_iter().rev() {
                let removed = self.items.remove(idx);
                self.mem_payloads
                    .remove(&(removed.thread_id.clone(), removed.msg_id.clone()));
                self.record_quarantine(
                    removed.thread_id,
                    removed.msg_id,
                    "NATIVE_REF_UNRESOLVABLE",
                    now_ms,
                );
            }
            let _ = unresolvable_set;
            let selected_key_set: HashSet<(String, String)> =
                selected_keys.iter().cloned().collect();
            for item in &mut self.items {
                if selected_key_set.contains(&(item.thread_id.clone(), item.msg_id.clone())) {
                    item.state = QueueItemState::InFlight;
                }
            }
        } else {
            for idx in selected_indices {
                self.items[idx].state = QueueItemState::InFlight;
            }
        }

        if hydrated_messages.is_empty() {
            let _ = self.persist_to_disk();
            return None;
        }

        let correlation_id = next_correlation_id();
        self.in_flight_correlation_id = Some(correlation_id.clone());
        let _ = self.persist_to_disk();
        Some(ZaloPushBatch {
            correlation_id,
            messages: hydrated_messages,
            keys: selected_keys,
        })
    }

    /// Roll back all currently in-flight items to `Pending` (e.g. if channel send failed before HTTP).
    pub fn rollback_in_flight_to_pending(&mut self) {
        let mut changed = false;
        for item in &mut self.items {
            if item.state == QueueItemState::InFlight {
                item.state = QueueItemState::Pending;
                changed = true;
            }
        }
        self.in_flight_correlation_id = None;
        if changed {
            let _ = self.persist_to_disk();
        }
    }

    /// Acknowledge the current in-flight batch on HTTP 2xx success.
    /// Removes acked items from durable storage and records them in the idempotent dedup set.
    pub fn ack_in_flight(&mut self, acked_count_hint: usize) -> usize {
        let mut acked = 0usize;
        let mut remaining = Vec::with_capacity(self.items.len());
        let max_to_ack = if acked_count_hint == 0 {
            usize::MAX
        } else {
            acked_count_hint
        };

        let drained = std::mem::take(&mut self.items);
        for item in drained {
            if item.state == QueueItemState::InFlight && acked < max_to_ack {
                let key = (item.thread_id, item.msg_id);
                self.mem_payloads.remove(&key);
                self.record_acked_key(key);
                acked += 1;
            } else {
                remaining.push(item);
            }
        }
        self.items = remaining;
        if self.in_flight_count() == 0 {
            self.in_flight_correlation_id = None;
        }
        self.consecutive_retry_attempts = 0;
        self.retry_exhausted = false;
        self.paused_for_auth = false;
        self.active_batch_limit = DEFAULT_ZALO_PUSH_BATCH_SIZE;
        let _ = self.persist_to_disk();
        acked
    }

    /// Acknowledge in-flight items using per-item `acked_msg_ids` and `rejected_items` when provided.
    /// Falls back to legacy chunk-level ack when `acked_msg_ids` is `None` and `rejected_items` is empty.
    pub fn ack_in_flight_partial(
        &mut self,
        acked_count_hint: usize,
        acked_msg_ids: Option<&[String]>,
        rejected_items: &[(String, String)],
        now_ms: i64,
    ) -> ZaloPushAckReport {
        if acked_msg_ids.is_none() && rejected_items.is_empty() {
            let acked = self.ack_in_flight(acked_count_hint);
            return ZaloPushAckReport {
                acked,
                quarantined: 0,
                requeued: 0,
                next_retry_delay_secs: None,
                retry_budget_exhausted: false,
            };
        }

        let ack_set: HashSet<&str> = acked_msg_ids
            .unwrap_or(&[])
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let mut rej_map: HashMap<&str, &str> = HashMap::new();
        for (mid, reason) in rejected_items {
            let clean_mid = mid.trim();
            if !clean_mid.is_empty() {
                rej_map.insert(clean_mid, reason.trim());
            }
        }

        let mut report = ZaloPushAckReport::default();
        let mut remaining = Vec::with_capacity(self.items.len());
        let mut requeued_indices: Vec<usize> = Vec::new();
        let drained = std::mem::take(&mut self.items);
        for mut item in drained {
            if item.state != QueueItemState::InFlight {
                remaining.push(item);
                continue;
            }
            if ack_set.contains(item.msg_id.as_str()) {
                let key = (item.thread_id, item.msg_id);
                self.mem_payloads.remove(&key);
                self.record_acked_key(key);
                report.acked += 1;
            } else if let Some(reason) = rej_map.get(item.msg_id.as_str()) {
                let key = (item.thread_id.clone(), item.msg_id.clone());
                self.mem_payloads.remove(&key);
                self.record_quarantine(item.thread_id, item.msg_id, reason, now_ms);
                report.quarantined += 1;
            } else {
                item.state = QueueItemState::Pending;
                item.attempt_count = item.attempt_count.saturating_add(1);
                item.last_error_code = Some("PARTIAL_ACK_UNCONFIRMED".to_string());
                requeued_indices.push(remaining.len());
                remaining.push(item);
                report.requeued += 1;
            }
        }
        self.items = remaining;
        if self.in_flight_count() == 0 {
            self.in_flight_correlation_id = None;
        }
        if report.requeued > 0 {
            if self.consecutive_retry_attempts < MAX_ZALO_PUSH_RETRY_ATTEMPTS {
                let attempt = self.consecutive_retry_attempts;
                self.consecutive_retry_attempts = self.consecutive_retry_attempts.saturating_add(1);
                let jitter_seed = (now_ms as u64)
                    ^ ((self.items.len() as u64) << 16)
                    ^ u64::from(attempt);
                let delay_secs = zalo_push_backoff_secs_with_jitter(attempt, jitter_seed);
                let next_due = now_ms.saturating_add((delay_secs * 1000.0) as i64);
                for idx in requeued_indices {
                    if let Some(it) = self.items.get_mut(idx) {
                        it.next_retry_at_ms = Some(next_due);
                    }
                }
                report.next_retry_delay_secs = Some(delay_secs);
            } else {
                for idx in requeued_indices {
                    if let Some(it) = self.items.get_mut(idx) {
                        it.next_retry_at_ms = None;
                    }
                }
                self.retry_exhausted = true;
                report.retry_budget_exhausted = true;
            }
        } else if report.acked > 0 || report.quarantined > 0 {
            self.consecutive_retry_attempts = 0;
            self.retry_exhausted = false;
            self.paused_for_auth = false;
            self.active_batch_limit = DEFAULT_ZALO_PUSH_BATCH_SIZE;
        }
        let _ = self.persist_to_disk();
        report
    }

    /// Handle a failed batch delivery with sanitized diagnostics, bounded backoff, or invalid-event isolation.
    pub fn handle_batch_failure(
        &mut self,
        now_ms: i64,
        retryable: bool,
        status_code: Option<u16>,
        error_code: &str,
        fallback_messages: &[DeskZaloPushMessage],
        native_db_path: Option<&Path>,
    ) -> ZaloPushFailureOutcome {
        let correlation_id = self
            .in_flight_correlation_id
            .take()
            .unwrap_or_else(next_correlation_id);
        let in_flight_count = self.in_flight_count();
        let failed_batch_size = in_flight_count.max(fallback_messages.len());

        let is_auth_error = matches!(status_code, Some(401 | 403));
        let is_payload_invalid = !retryable && !is_auth_error;
        let sanitized_code = sanitize_error_code(error_code);

        self.record_diagnostic(ZaloPushDiagnostic {
            code: sanitized_code.clone(),
            status_code,
            retryable,
            is_auth_error,
            is_payload_invalid,
            batch_size: failed_batch_size,
            timestamp_ms: now_ms,
            correlation_id,
        });

        if is_auth_error {
            self.return_in_flight_to_pending(Some(&sanitized_code), None);
            self.ensure_fallback_messages_pending(fallback_messages, now_ms, native_db_path);
            self.paused_for_auth = true;
            let _ = self.persist_to_disk();
            return ZaloPushFailureOutcome::PausedForAuth;
        }

        if is_payload_invalid {
            if in_flight_count > 1 {
                self.return_in_flight_to_pending(Some(&sanitized_code), None);
                self.active_batch_limit = (in_flight_count / 2).max(1);
                let _ = self.persist_to_disk();
                return ZaloPushFailureOutcome::Bisecting {
                    next_batch_limit: self.active_batch_limit,
                };
            }

            let mut quarantined_now = 0usize;
            if in_flight_count == 1 {
                let mut remaining = Vec::with_capacity(self.items.len());
                let drained = std::mem::take(&mut self.items);
                for item in drained {
                    if item.state == QueueItemState::InFlight {
                        self.mem_payloads
                            .remove(&(item.thread_id.clone(), item.msg_id.clone()));
                        self.record_quarantine(
                            item.thread_id,
                            item.msg_id,
                            &sanitized_code,
                            now_ms,
                        );
                        quarantined_now += 1;
                    } else {
                        remaining.push(item);
                    }
                }
                self.items = remaining;
            } else {
                for msg in fallback_messages {
                    let key = (msg.thread_id.trim().to_string(), msg.msg_id.trim().to_string());
                    self.items
                        .retain(|i| !(i.thread_id == key.0 && i.msg_id == key.1));
                    self.mem_payloads.remove(&key);
                    self.record_quarantine(key.0, key.1, &sanitized_code, now_ms);
                    quarantined_now += 1;
                }
            }
            self.active_batch_limit = DEFAULT_ZALO_PUSH_BATCH_SIZE;
            let _ = self.persist_to_disk();
            return ZaloPushFailureOutcome::QuarantinedInvalid {
                count: quarantined_now,
            };
        }

        if self.consecutive_retry_attempts < MAX_ZALO_PUSH_RETRY_ATTEMPTS {
            let attempt = self.consecutive_retry_attempts;
            self.consecutive_retry_attempts = self.consecutive_retry_attempts.saturating_add(1);
            let jitter_seed = (now_ms as u64)
                ^ ((self.items.len() as u64) << 16)
                ^ u64::from(attempt);
            let delay_secs = zalo_push_backoff_secs_with_jitter(attempt, jitter_seed);
            let next_due = now_ms.saturating_add((delay_secs * 1000.0) as i64);
            self.return_in_flight_to_pending(Some(&sanitized_code), Some(next_due));
            self.ensure_fallback_messages_pending(fallback_messages, now_ms, native_db_path);
            for item in &mut self.items {
                if item.state == QueueItemState::Pending {
                    item.next_retry_at_ms = Some(next_due);
                }
            }
            let _ = self.persist_to_disk();
            ZaloPushFailureOutcome::ScheduledRetry {
                delay_secs,
                attempt: self.consecutive_retry_attempts,
            }
        } else {
            self.return_in_flight_to_pending(Some(&sanitized_code), None);
            self.ensure_fallback_messages_pending(fallback_messages, now_ms, native_db_path);
            self.retry_exhausted = true;
            let _ = self.persist_to_disk();
            ZaloPushFailureOutcome::RetryBudgetExhausted
        }
    }

    fn return_in_flight_to_pending(
        &mut self,
        error_code: Option<&str>,
        next_retry_at_ms: Option<i64>,
    ) {
        for item in &mut self.items {
            if item.state == QueueItemState::InFlight {
                item.state = QueueItemState::Pending;
                item.attempt_count = item.attempt_count.saturating_add(1);
                item.next_retry_at_ms = next_retry_at_ms;
                if let Some(code) = error_code {
                    item.last_error_code = Some(code.to_string());
                }
            }
        }
    }

    fn ensure_fallback_messages_pending(
        &mut self,
        fallback_messages: &[DeskZaloPushMessage],
        now_ms: i64,
        native_db_path: Option<&Path>,
    ) {
        for raw_msg in fallback_messages {
            let msg = clamp_zalo_push_message(raw_msg);
            if validate_zalo_push_message(&msg).is_err() {
                continue;
            }
            let key = (msg.thread_id.clone(), msg.msg_id.clone());
            if self.acked_set.contains(&key)
                || self.quarantined_set.contains(&key)
                || self
                    .items
                    .iter()
                    .any(|i| i.thread_id == key.0 && i.msg_id == key.1)
            {
                continue;
            }
            if self.items.len() >= MAX_DURABLE_ZALO_QUEUE_ITEMS {
                break;
            }
            let has_native_ref = native_db_path
                .is_some_and(|db| native_db_has_message(db, &key.0, &key.1));
            let cli_msg_id = msg.cli_msg_id.clone();
            let fallback_payload = if has_native_ref {
                None
            } else {
                Some(msg.clone())
            };
            self.mem_payloads.insert(key.clone(), msg);
            self.items.push(PersistedQueueItem {
                thread_id: key.0,
                msg_id: key.1,
                cli_msg_id,
                enqueued_at_ms: now_ms,
                attempt_count: 1,
                next_retry_at_ms: None,
                state: QueueItemState::Pending,
                last_error_code: None,
                native_db_ref: has_native_ref,
                fallback_payload,
            });
        }
    }

    fn hydrate_item(
        &self,
        item: &PersistedQueueItem,
        native_db_path: Option<&Path>,
    ) -> Option<DeskZaloPushMessage> {
        if let Some(db_path) = native_db_path {
            if let Some(mut msg) = hydrate_zalo_push_message_from_native_db(
                db_path,
                &self.scope.account_uin,
                &item.thread_id,
                &item.msg_id,
            ) {
                if msg.cli_msg_id.is_none() {
                    msg.cli_msg_id = item.cli_msg_id.clone();
                }
                return Some(msg);
            }
        }
        if let Some(msg) = self
            .mem_payloads
            .get(&(item.thread_id.clone(), item.msg_id.clone()))
        {
            return Some(msg.clone());
        }
        item.fallback_payload.clone()
    }

    fn record_acked_key(&mut self, key: (String, String)) {
        if self.acked_set.insert(key.clone()) {
            self.acked_order.push_back(key);
            while self.acked_order.len() > MAX_DURABLE_ZALO_DEDUP_KEYS {
                if let Some(evicted) = self.acked_order.pop_front() {
                    self.acked_set.remove(&evicted);
                }
            }
        }
    }

    fn record_quarantine(
        &mut self,
        thread_id: String,
        msg_id: String,
        reason_code: &str,
        now_ms: i64,
    ) {
        let key = (thread_id.clone(), msg_id.clone());
        if !thread_id.is_empty() && !msg_id.is_empty() {
            self.quarantined_set.insert(key);
        }
        self.quarantined.push_back(QuarantinedZaloItem {
            thread_id,
            msg_id,
            reason_code: sanitize_error_code(reason_code),
            quarantined_at_ms: now_ms,
        });
        while self.quarantined.len() > MAX_QUARANTINED_ZALO_ITEMS {
            if let Some(old) = self.quarantined.pop_front() {
                self.quarantined_set.remove(&(old.thread_id, old.msg_id));
            }
        }
    }

    fn record_diagnostic(&mut self, diag: ZaloPushDiagnostic) {
        self.diagnostics.push_back(diag);
        while self.diagnostics.len() > MAX_ZALO_DIAGNOSTICS {
            self.diagnostics.pop_front();
        }
    }

    fn persist_to_disk(&self) -> Result<(), &'static str> {
        let Some(path) = self.file_path.as_deref() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| "QUEUE_MKDIR_ERROR")?;
        }
        let persisted = PersistedQueueFile {
            schema_version: QUEUE_SCHEMA_VERSION,
            origin: self.scope.origin.clone(),
            account_uin: self.scope.account_uin.clone(),
            items: self.items.clone(),
            acked_keys: self.acked_order.iter().cloned().collect(),
            quarantined: self.quarantined.iter().cloned().collect(),
            consecutive_retry_attempts: self.consecutive_retry_attempts,
            active_batch_limit: self.active_batch_limit.max(1),
            diagnostics: self.diagnostics.iter().cloned().collect(),
        };
        let plaintext =
            zeroize::Zeroizing::new(serde_json::to_vec(&persisted).map_err(|_| "QUEUE_SER_ERROR")?);
        let sealed = crate::session_vault::seal_session_json(&plaintext)
            .map_err(|_| "QUEUE_VAULT_SEAL_ERROR")?;
        crate::data_dir::write_private_atomic(path, &sealed).map_err(|_| "QUEUE_WRITE_ERROR")
    }

    fn load_from_disk(&mut self, path: &Path) -> Result<(), &'static str> {
        let meta = match path.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err("QUEUE_STAT_ERROR"),
        };
        if meta.file_type().is_symlink() {
            return Err("QUEUE_SYMLINK_REJECTED");
        }
        let raw = std::fs::read_to_string(path).map_err(|_| "QUEUE_READ_ERROR")?;
        let opened =
            crate::session_vault::open_session_json(&raw).map_err(|_| "QUEUE_VAULT_OPEN_ERROR")?;
        if opened.was_legacy_plaintext {
            return Err("QUEUE_PLAINTEXT_REJECTED");
        }
        let parsed: PersistedQueueFile =
            serde_json::from_str(opened.plaintext.as_str()).map_err(|_| "QUEUE_PARSE_ERROR")?;
        if parsed.schema_version != QUEUE_SCHEMA_VERSION {
            return Err("QUEUE_SCHEMA_MISMATCH");
        }
        if parsed.origin != self.scope.origin || parsed.account_uin != self.scope.account_uin {
            return Err("QUEUE_SCOPE_MISMATCH");
        }

        let mut recovered_items = Vec::with_capacity(parsed.items.len());
        for mut item in parsed.items {
            if item.state == QueueItemState::InFlight {
                item.state = QueueItemState::Pending;
                item.next_retry_at_ms = None;
            }
            recovered_items.push(item);
        }
        self.items = recovered_items;

        self.acked_order.clear();
        self.acked_set.clear();
        for key in parsed.acked_keys {
            self.record_acked_key(key);
        }

        self.quarantined.clear();
        self.quarantined_set.clear();
        for q in parsed.quarantined {
            if !q.thread_id.is_empty() && !q.msg_id.is_empty() {
                self.quarantined_set
                    .insert((q.thread_id.clone(), q.msg_id.clone()));
            }
            self.quarantined.push_back(q);
            while self.quarantined.len() > MAX_QUARANTINED_ZALO_ITEMS {
                if let Some(old) = self.quarantined.pop_front() {
                    self.quarantined_set.remove(&(old.thread_id, old.msg_id));
                }
            }
        }

        self.diagnostics = parsed.diagnostics.into_iter().collect();
        while self.diagnostics.len() > MAX_ZALO_DIAGNOSTICS {
            self.diagnostics.pop_front();
        }
        self.consecutive_retry_attempts = parsed
            .consecutive_retry_attempts
            .min(MAX_ZALO_PUSH_RETRY_ATTEMPTS);
        self.active_batch_limit = if parsed.active_batch_limit == 0 {
            DEFAULT_ZALO_PUSH_BATCH_SIZE
        } else {
            parsed.active_batch_limit.min(DEFAULT_ZALO_PUSH_BATCH_SIZE)
        };
        Ok(())
    }
}

/// Check (read-only) whether `(thread_id, msg_id)` exists in the account's native SQLite DB.
pub fn native_db_has_message(db_path: &Path, thread_id: &str, msg_id: &str) -> bool {
    let Ok(conn) = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return false;
    };
    conn.query_row(
        "SELECT 1 FROM messages WHERE msg_id = ?1 AND thread_id = ?2 LIMIT 1",
        rusqlite::params![msg_id, thread_id],
        |_| Ok(()),
    )
    .is_ok()
}

/// Hydrate a [`DeskZaloPushMessage`] read-only from the account's native SQLite DB,
/// extracting `cli_msg_id` (and `reply_to_id` / `image_url`) from `raw_json`.
pub fn hydrate_zalo_push_message_from_native_db(
    db_path: &Path,
    account_uin: &str,
    thread_id: &str,
    msg_id: &str,
) -> Option<DeskZaloPushMessage> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let row = conn
        .query_row(
            "SELECT m.msg_id, m.thread_id, COALESCE(m.sender_id, ''), COALESCE(m.sender_name, ''),
                    COALESCE(m.text, ''), COALESCE(m.msg_type, 'webchat'), COALESCE(m.ts, 0),
                    COALESCE(m.is_outgoing, 0), COALESCE(m.raw_json, ''),
                    COALESCE(t.name, ''), COALESCE(t.is_group, 0)
             FROM messages m
             LEFT JOIN threads t ON t.thread_id = m.thread_id
             WHERE m.msg_id = ?1 AND m.thread_id = ?2
             LIMIT 1",
            rusqlite::params![msg_id, thread_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)? != 0,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, i64>(10)? != 0,
                ))
            },
        )
        .ok()?;

    let (
        mid,
        tid,
        sender_id_raw,
        sender_name_raw,
        text,
        msg_type_raw,
        ts,
        is_self,
        raw_json,
        thread_name_raw,
        is_group,
    ) = row;

    let cli_msg_id = extract_cli_msg_id_from_raw_json(&raw_json);
    let reply_to_id = extract_reply_to_id_from_raw_json(&raw_json);
    let (reply_to_sender, reply_to_text) = if reply_to_id.is_some() {
        extract_reply_preview_from_raw_json(&raw_json)
    } else {
        (None, None)
    };
    let image_url = extract_image_url_from_raw_json(&raw_json);

    let sender_id = if !sender_id_raw.trim().is_empty() {
        Some(sender_id_raw.trim().to_string())
    } else if is_self && !account_uin.trim().is_empty() {
        Some(account_uin.trim().to_string())
    } else if !is_group && !tid.trim().is_empty() {
        Some(tid.trim().to_string())
    } else {
        None
    };

    let stored = serde_json::from_str::<serde_json::Value>(&raw_json).ok();
    let layout = stored.as_ref().and_then(|raw| raw.get("media_group"))
        .and_then(|value| serde_json::from_value(value.clone()).ok());
    let msg = DeskZaloPushMessage {
        media_metadata: crate::citilap_bridge::DeskMediaMetadata::from_album(layout.as_ref()),
        mentions: stored.as_ref().map(|raw| crate::citilap_bridge::push_mentions(
                raw.get("mentions").or_else(|| raw.pointer("/meta/mentionsList"))
            )).unwrap_or_default(),
        thread_id: tid,
        thread_name: (!thread_name_raw.trim().is_empty()).then_some(thread_name_raw),
        sender_avatar: None,
        group_avatar: None,
        thread_type: if is_group { 1 } else { 0 },
        msg_id: mid,
        cli_msg_id,
        is_self,
        ts: (ts > 0).then_some(ts),
        sender_id,
        sender_name: (!sender_name_raw.trim().is_empty()).then_some(sender_name_raw),
        msg_type: if msg_type_raw.trim().is_empty() {
            "webchat".to_string()
        } else {
            msg_type_raw
        },
        image_url,
        reply_to_id,
        reply_to_sender,
        reply_to_text,
        text,
    };
    Some(clamp_zalo_push_message(&msg))
}

fn extract_reply_preview_from_raw_json(raw_json: &str) -> (Option<String>, Option<String>) {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return (None, None);
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return (None, None);
    };
    let mut sender = ["replyToSender", "reply_to_sender"]
        .iter()
        .find_map(|k| val.get(*k).and_then(|v| v.as_str()).map(str::trim))
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let mut text = ["replyToText", "reply_to_text"]
        .iter()
        .find_map(|k| val.get(*k).and_then(|v| v.as_str()).map(str::trim))
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    if let Some(q) = val.get("quote").and_then(|v| v.as_object()) {
        if sender.is_none() {
            sender = ["fromD", "fromDisplayName", "sender_name", "senderName", "dName"]
                .iter()
                .find_map(|k| q.get(*k).and_then(|v| v.as_str()).map(str::trim))
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
        }
        if text.is_none() {
            text = ["msg", "text", "content_text"]
                .iter()
                .find_map(|k| q.get(*k).and_then(|v| v.as_str()).map(str::trim))
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
        }
    }
    (sender, text)
}

fn extract_reply_to_id_from_raw_json(raw_json: &str) -> Option<String> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    for key in ["replyToId", "reply_to_id"] {
        if let Some(s) = json_non_zero_id(val.get(key)) {
            return Some(s);
        }
    }
    if let Some(q) = val.get("quote").and_then(|v| v.as_object()) {
        for key in ["globalMsgId", "msgId", "cliMsgId", "cli_msg_id"] {
            if let Some(s) = json_non_zero_id(q.get(key)) {
                return Some(s);
            }
        }
    }
    None
}

fn extract_image_url_from_raw_json(raw_json: &str) -> Option<String> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    for key in [
        "photo_original_url",
        "imageUrl",
        "image_url",
        "hd",
        "href",
        "thumb",
    ] {
        if let Some(s) = val.get(key).and_then(|v| v.as_str()).map(str::trim) {
            if s.starts_with("https://") || s.starts_with("http://") {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn json_non_zero_id(v: Option<&serde_json::Value>) -> Option<String> {
    match v? {
        serde_json::Value::String(s) => {
            let t = s.trim();
            (!t.is_empty() && t != "0").then(|| t.to_string())
        }
        serde_json::Value::Number(n) => n
            .as_u64()
            .filter(|id| *id > 0)
            .map(|id| id.to_string()),
        _ => None,
    }
}
