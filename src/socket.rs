//! Control websocket (`zpw_ws`) — the real-time transport.
//!
//! [O] Decoded from Zalo PC 26.10.11 (`pc-dist_compact-app-pc.*.js`):
//!
//! * URL — `Q[i] + "?" + commonParams`, then the client appends `&t=<ms>`
//!   (`getSocketUrl`, `_connectSocket`). `Q` is the login-config `zpw_ws` list.
//! * Frame — 4-byte header + UTF-8 JSON: `u8 version`, `u16 LE cmd`, `u8 subCmd`
//!   (`_send`, `_getHeader`, `_processEventBlob`).
//! * The server speaks first: `cmd 1` (`AUTHEN`) with `{key, encrypt, data}`.
//!   `key` is base64 and becomes the AES-GCM key (`_cipherKey`).
//! * `encrypt`: 0 plain, 1 base64+zlib, 2 AES-GCM+zlib, 3 AES-GCM
//!   (`_decrypt`, `_decompress`). AES-GCM blob = `iv(16) | aad(16) | ciphertext||tag`.
//! * After auth the payload lists the queues to pull (`data.ctrl_qCmds`); each is pulled with
//!   `{cmd, subCmd, data:{first, reqId:"req_N", lastId, preIds}}` (`doGetOffline`).
//! * Ping — `{version:1, cmd:2, subCmd:1, data:{eventId}}`; `_onPong` matches `eventId`.
//!
//! HTTP long-polling only ever carries durable actions; live VoIP invites are socket-only,
//! which is why a polling-only callee sees `act:"answer" status:5` and never `act:"request"`.

use aes::{Aes128, Aes256};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::AesGcm;
use anyhow::{anyhow, bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{SinkExt, StreamExt};
use generic_array::typenum::U16;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{COOKIE, ORIGIN, USER_AGENT};
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::session::Session;

// -- command codes (`A={AUTHEN:1,PING:2,...,CTRL_*}` in the bundle) -------------

pub const CMD_AUTHEN: u16 = 1;
pub const CMD_PING: u16 = 2;
pub const CMD_PING_ACTIVE: u16 = 4;
pub const SUB_KEEP_CONNECTION: u8 = 1;
/// Active-presence status codes sent in `{ eventId, status }` on `CMD_PING` / `SUB_KEEP_ACTIVE` (`Zalo-26.11.12` `pingActiveViaKeepAlive`).
pub const ACTIVE_STATUS_BACKGROUND: u8 = 0;
pub const ACTIVE_STATUS_KEEP_FOREGROUND: u8 = 1;
pub const ACTIVE_STATUS_FIRST_FOREGROUND: u8 = 2;
pub const ACTIVE_STATUS_TO_BACKGROUND: u8 = 3;
pub const SUB_KEEP_ACTIVE: u8 = 2;

pub const CMD_CTRL_PUSH_CTRL: u16 = 601;
pub const CMD_CTRL_ACTION: u16 = 602;
pub const CMD_CTRL_PULL_CTRL: u16 = 603;
pub const CMD_CTRL_PULL_VOIP: u16 = 604;

pub const CMD_PUSH_MSG_1_1: u16 = 501;
pub const CMD_PUSH_STATUS_1_1: u16 = 502;
pub const CMD_CLEAR_UNREADS_1_1: u16 = 504;
pub const CMD_PUSH_MSG_GROUP: u16 = 521;
pub const CMD_PUSH_STATUS_GROUP: u16 = 522;
pub const CMD_CLEAR_UNREADS_GROUP: u16 = 524;
pub const CMD_PULL_MSG_1_1: u16 = 510;
pub const CMD_PULL_MSG_GROUP: u16 = 511;
pub const CMD_PULL_MSG_513: u16 = 513;
pub const CMD_PULL_MSG_514: u16 = 514;
pub const CMD_PULL_MSG_515: u16 = 515;
pub const CMD_PULL_MSG_517: u16 = 517;
pub const CMD_PULL_MSG_518: u16 = 518;
pub const CMD_HAS_MSG: u16 = 533;
pub const CMD_PUSH_MISS_MSG: u16 = 534;
pub const CMD_GET_MSG: u16 = 570;
pub const CMD_SYNC_REQUEST: u16 = 590;
pub const CMD_SYNC_ACK_DELETE: u16 = 591;
pub const CMD_SYNC_MOBILE_WAKE_UP: u16 = 592;

pub const WS_SYNC_REQUEST_TIMEOUT_MS: u64 = 10_000;
pub const WS_SYNC_ACK_DELETE_TIMEOUT_MS: u64 = 3_000;
pub const WS_SYNC_WAKEUP_TIMEOUT_MS: u64 = 3_000;

/// Typed acknowledgement returned by WS sync commands (`590` / `591` / `592`).
#[derive(Debug, Clone, PartialEq)]
pub struct WsSyncAck {
    pub cmd: u16,
    pub req_id: String,
    pub error_code: i64,
    pub error_message: String,
    pub data: Value,
}

impl WsSyncAck {
    /// True when the server acknowledged the command with `error_code == 0`.
    pub fn is_ok(&self) -> bool {
        self.error_code == 0
    }

    /// True when the server error code explicitly requests instant V1 fallback (`211` or `1034`).
    pub fn is_v1_fallback_error(&self) -> bool {
        self.error_code == 211 || self.error_code == 1034
    }
}

/// Error returned while waiting for a WS sync (`590` / `591` / `592`) server ACK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsSyncAckError {
    /// No active WebSocket sender is currently connected.
    NotConnected,
    /// The active WebSocket closed or was reset before the ACK arrived.
    SocketClosed,
    /// No ACK arrived within the command's bounded timeout.
    Timeout { cmd: u16, timeout_ms: u64 },
    /// The server rejected the command with a non-zero `error_code` (e.g. `211`, `1034`).
    ServerError {
        cmd: u16,
        error_code: i64,
        error_message: String,
    },
}

impl WsSyncAckError {
    /// True when the server error code explicitly requests instant V1 fallback (`211` or `1034`).
    pub fn is_v1_fallback_error(&self) -> bool {
        matches!(
            self,
            Self::ServerError {
                error_code: 211 | 1034,
                ..
            }
        )
    }
}

impl std::fmt::Display for WsSyncAckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConnected => write!(f, "WebSocket not connected"),
            Self::SocketClosed => write!(f, "WebSocket closed while awaiting sync ACK"),
            Self::Timeout { cmd, timeout_ms } => {
                write!(f, "WS cmd {cmd} ACK timed out after {timeout_ms}ms")
            }
            Self::ServerError {
                cmd,
                error_code,
                error_message,
            } => {
                if error_message.is_empty() {
                    write!(f, "WS cmd {cmd} rejected with error_code={error_code}")
                } else {
                    write!(
                        f,
                        "WS cmd {cmd} rejected with error_code={error_code}: {error_message}"
                    )
                }
            }
        }
    }
}

impl std::error::Error for WsSyncAckError {}

type SyncAckSender = oneshot::Sender<std::result::Result<WsSyncAck, WsSyncAckError>>;
type SyncAckWaiterMap = std::collections::HashMap<String, (u64, SyncAckSender)>;

const INITIAL_RECONNECT_BACKOFF_SECS: u64 = 1;
const MAX_RECONNECT_BACKOFF_SECS: u64 = 30;
const HEALTHY_CONN_RESET_SECS: u64 = 10;

struct ActiveOutbound {
    conn_id: u64,
    authed: bool,
    tx: mpsc::UnboundedSender<Vec<u8>>,
}

static WS_OUTBOUND_TX: std::sync::Mutex<Option<ActiveOutbound>> = std::sync::Mutex::new(None);
static WS_ACTIVE_AUTHED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static WS_ACTIVE_CONN_ID: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
static WS_CONN_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// Socket task allowed to install the active outbound sender (see [`reserve_active_owner`]).
static WS_ACTIVE_OWNER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static WS_OWNER_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static SYNC_REQ_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static SYNC_ACK_WAITERS: std::sync::OnceLock<std::sync::Mutex<SyncAckWaiterMap>> =
    std::sync::OnceLock::new();
static WS_CONNECTED_NOTIFY: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();

fn ws_connected_notify() -> &'static tokio::sync::Notify {
    WS_CONNECTED_NOTIFY.get_or_init(tokio::sync::Notify::new)
}

fn sync_ack_waiters() -> &'static std::sync::Mutex<SyncAckWaiterMap> {
    SYNC_ACK_WAITERS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Generate a collision-free WS sync `reqId` combining epoch milliseconds and an atomic sequence.
pub fn next_sync_req_id(cmd: u16) -> String {
    let seq = SYNC_REQ_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("req_{cmd}_{}_{seq}", now_ms())
}

/// Register a `reqId`-keyed `oneshot` waiter for an outbound WS sync command.
pub fn register_sync_ack_waiter(
    req_id: &str,
) -> oneshot::Receiver<std::result::Result<WsSyncAck, WsSyncAckError>> {
    let conn_id = WS_ACTIVE_CONN_ID.load(std::sync::atomic::Ordering::Acquire);
    let (tx, rx) = oneshot::channel();
    if let Ok(mut map) = sync_ack_waiters().lock() {
        map.insert(req_id.to_string(), (conn_id, tx));
    }
    rx
}

/// Drain and fail all pending WS sync ACK waiters immediately with [`WsSyncAckError::SocketClosed`].
pub fn clear_pending_sync_ack_waiters() -> usize {
    let drained: Vec<SyncAckSender> = match sync_ack_waiters().lock() {
        Ok(mut map) => map.drain().map(|(_, (_, tx))| tx).collect(),
        Err(_) => Vec::new(),
    };
    let count = drained.len();
    for tx in drained {
        let _ = tx.send(Err(WsSyncAckError::SocketClosed));
    }
    count
}

fn clear_pending_sync_ack_waiters_for_conn(conn_id: u64) -> usize {
    let drained: Vec<SyncAckSender> = match sync_ack_waiters().lock() {
        Ok(mut map) => {
            let keys: Vec<String> = map
                .iter()
                .filter_map(|(k, (cid, _))| (*cid == conn_id).then_some(k.clone()))
                .collect();
            keys.into_iter()
                .filter_map(|k| map.remove(&k).map(|(_, tx)| tx))
                .collect()
        }
        Err(_) => Vec::new(),
    };
    let count = drained.len();
    for tx in drained {
        let _ = tx.send(Err(WsSyncAckError::SocketClosed));
    }
    count
}

fn json_str_or_num(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn json_i64(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// Parse an inbound WS `590` / `591` / `592` ACK payload and resolve any matching `reqId` waiter.
pub fn complete_sync_ack_from_payload(cmd: u16, payload: &Value) -> bool {
    let parsed_inner = payload
        .get("data")
        .and_then(Value::as_str)
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let data_node = parsed_inner
        .as_ref()
        .or_else(|| payload.get("data"))
        .unwrap_or(payload);

    let req_id = payload
        .get("reqId")
        .and_then(json_str_or_num)
        .or_else(|| data_node.get("reqId").and_then(json_str_or_num))
        .or_else(|| data_node.pointer("/data/reqId").and_then(json_str_or_num));
    let Some(req_id) = req_id else {
        return false;
    };

    let nested_error_code = [
        data_node.pointer("/data/error_code"),
        data_node.pointer("/data/errorCode"),
        data_node.pointer("/data/err"),
        data_node.get("error_code"),
        data_node.get("errorCode"),
        data_node.get("err"),
    ]
    .into_iter()
    .flatten()
    .filter_map(json_i64)
    .find(|&c| c != 0);

    let top_error_code = payload
        .get("error_code")
        .or_else(|| payload.get("errorCode"))
        .and_then(json_i64)
        .filter(|&c| c != 0);

    let error_code = top_error_code.or(nested_error_code).unwrap_or(0);

    let error_message = payload
        .get("error_message")
        .or_else(|| payload.get("errorMessage"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            data_node
                .pointer("/data/error_message")
                .or_else(|| data_node.pointer("/data/errorMessage"))
                .or_else(|| data_node.get("error_message"))
                .or_else(|| data_node.get("errorMessage"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default()
        .to_string();

    let waiter = match sync_ack_waiters().lock() {
        Ok(mut map) => map.remove(&req_id).map(|(_, tx)| tx),
        Err(_) => None,
    };
    let Some(tx) = waiter else {
        return false;
    };

    if error_code != 0 {
        let _ = tx.send(Err(WsSyncAckError::ServerError {
            cmd,
            error_code,
            error_message,
        }));
    } else {
        let _ = tx.send(Ok(WsSyncAck {
            cmd,
            req_id,
            error_code,
            error_message,
            data: data_node.clone(),
        }));
    }
    true
}

/// True while the active account's `zpw_ws` WebSocket is connected and authenticated.
pub fn is_connected() -> bool {
    WS_ACTIVE_AUTHED.load(std::sync::atomic::Ordering::Acquire)
}

/// Upper bound from the start of a connection attempt (TCP, TLS, upgrade) until the
/// server's `AUTHEN` frame. Frames received before `AUTHEN` do not extend it.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
/// Silence after authentication that marks a half-open link: three [`PING_SECS`] periods.
///
/// A starting threshold: the server answers the application ping (`_onPong` matches the
/// `eventId`), but idle reply timing has no capture in `docs/re-notes/` yet. Every stall is
/// logged with the receive age so the value can be checked against real sessions.
pub const STALL_TIMEOUT: Duration = Duration::from_secs(3 * PING_SECS);
/// Best-effort close handshake after a stall; the peer may never answer.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

/// Why one connection ended.
///
/// `Transport` carries a diagnostic that neither `Display` nor `Debug` prints, so logs keep
/// the T6 redaction guarantees.
#[derive(Clone, PartialEq, Eq)]
pub enum SocketExit {
    /// The peer or the owner closed the link (reason has no payload data).
    Closed(String),
    /// Connect, read or write failed, or `AUTHEN` was unusable or refused with a code that
    /// does not mean the session is gone.
    Transport(String),
    /// No `AUTHEN` within [`HANDSHAKE_TIMEOUT`] of starting the attempt.
    HandshakeTimeout,
    /// Authenticated, then nothing received for [`STALL_TIMEOUT`].
    Stalled { silent_ms: u64 },
    /// `AUTHEN` refused the session with an auth error code.
    AuthRejected { code: i64 },
    /// A newer socket task owns the active outbound slot.
    Superseded,
}

impl std::fmt::Debug for SocketExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(detail) => write!(f, "Transport({} bytes)", detail.len()),
            other => write!(f, "{other}"),
        }
    }
}

impl std::fmt::Display for SocketExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed(reason) => write!(f, "closed: {reason}"),
            Self::Transport(_) => write!(f, "transport error"),
            Self::HandshakeTimeout => write!(f, "handshake timed out"),
            Self::Stalled { silent_ms } => write!(f, "no frame for {silent_ms}ms"),
            Self::AuthRejected { code } => write!(f, "auth rejected (error_code {code})"),
            Self::Superseded => write!(f, "superseded by a newer socket"),
        }
    }
}

/// What the reconnect loop does after a connection ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopAction {
    Reconnect,
    Stop,
}

/// Only a refused session or a superseded owner stops the loop; everything else reconnects
/// (with endpoint rotation, which `3002 NOT_FOUND_WORKER` needs).
pub fn after_exit(exit: &SocketExit) -> LoopAction {
    match exit {
        SocketExit::AuthRejected { .. } | SocketExit::Superseded => LoopAction::Stop,
        _ => LoopAction::Reconnect,
    }
}

/// Classify a non-zero `AUTHEN` `error_code` with the same table HTTP uses
/// ([`crate::session::AUTH_ERROR_CODES`]). Any other code stays retryable.
pub fn classify_auth_rejection(code: i64) -> SocketExit {
    match crate::session::SessionStatus::from_error_code(code) {
        crate::session::SessionStatus::Expired => SocketExit::AuthRejected { code },
        _ => SocketExit::Transport(format!("auth refused with error_code {code}")),
    }
}

/// Link state published by [`spawn_with_status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkStatus {
    /// First attempt in progress.
    Connecting,
    /// Authenticated.
    Online,
    /// Waiting before reconnect attempt `attempt` (1-based, reset after a successful auth).
    Reconnecting { attempt: u32 },
    /// The server refused the session; the task has ended.
    AuthRejected { code: i64 },
}

/// The next deadline of a link and the exit it produces.
///
/// Before `AUTHEN` it is the fixed handshake deadline; afterwards, [`STALL_TIMEOUT`] after
/// the last received frame.
pub fn link_deadline(
    authed: bool,
    handshake_deadline: tokio::time::Instant,
    last_rx: tokio::time::Instant,
) -> (tokio::time::Instant, SocketExit) {
    if authed {
        (
            last_rx + STALL_TIMEOUT,
            SocketExit::Stalled { silent_ms: STALL_TIMEOUT.as_millis() as u64 },
        )
    } else {
        (handshake_deadline, SocketExit::HandshakeTimeout)
    }
}

/// First wait before a socket is reopened for credentials the server refused over `AUTHEN`.
pub const AUTH_REJECTION_COOLDOWN: Duration = Duration::from_secs(30);
/// Upper bound of the doubling [`AUTH_REJECTION_COOLDOWN`].
pub const MAX_AUTH_REJECTION_COOLDOWN: Duration = Duration::from_secs(300);

/// Credentials whose socket ended with [`LinkStatus::AuthRejected`].
///
/// The supervisor does not reopen a socket for the same account and cookie until the cooldown
/// has passed (doubling per consecutive refusal), so a refused session is not retried every few
/// seconds; new credentials (sign-in, account switch) start at once. Only a fingerprint of the
/// cookie is kept and `Debug` prints neither the account nor the cookie.
#[derive(Clone, PartialEq, Eq)]
pub struct RefusedCredentials {
    uin: String,
    sek_fingerprint: u64,
    until: tokio::time::Instant,
    strikes: u32,
}

impl std::fmt::Debug for RefusedCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefusedCredentials")
            .field("strikes", &self.strikes)
            .finish_non_exhaustive()
    }
}

fn sek_fingerprint(zpw_sek: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    zpw_sek.hash(&mut h);
    h.finish()
}

impl RefusedCredentials {
    /// Record a refusal of `uin` / `zpw_sek` at `now`; a refusal of the same credentials as
    /// `previous` counts as one more strike and doubles the wait.
    pub fn after_refusal(
        previous: Option<&Self>,
        uin: &str,
        zpw_sek: &str,
        now: tokio::time::Instant,
    ) -> Self {
        let fingerprint = sek_fingerprint(zpw_sek);
        let strikes = previous
            .filter(|p| p.uin == uin && p.sek_fingerprint == fingerprint)
            .map_or(1, |p| p.strikes.saturating_add(1));
        Self { uin: uin.to_string(), sek_fingerprint: fingerprint, until: now + auth_rejection_cooldown(strikes), strikes }
    }

    /// True while a socket for `uin` / `zpw_sek` must not be reopened.
    pub fn holds(&self, uin: &str, zpw_sek: &str, now: tokio::time::Instant) -> bool {
        now < self.until && self.uin == uin && self.sek_fingerprint == sek_fingerprint(zpw_sek)
    }

    /// [`Self::after_refusal`] at the current tokio time (the GUI worker must not read clocks).
    pub fn after_refusal_now(previous: Option<&Self>, uin: &str, zpw_sek: &str) -> Self {
        Self::after_refusal(previous, uin, zpw_sek, tokio::time::Instant::now())
    }

    /// [`Self::holds`] at the current tokio time.
    pub fn holds_now(&self, uin: &str, zpw_sek: &str) -> bool {
        self.holds(uin, zpw_sek, tokio::time::Instant::now())
    }

    /// Consecutive refusals of these credentials.
    pub fn strikes(&self) -> u32 {
        self.strikes
    }
}

/// Doubling cooldown for the `strikes`-th consecutive refusal (1-based), capped at
/// [`MAX_AUTH_REJECTION_COOLDOWN`].
pub fn auth_rejection_cooldown(strikes: u32) -> Duration {
    let shift = strikes.saturating_sub(1).min(16);
    AUTH_REJECTION_COOLDOWN
        .saturating_mul(1u32 << shift)
        .min(MAX_AUTH_REJECTION_COOLDOWN)
}

/// "Equal jitter": half of the backoff plus `unit` (in `[0, 1]`) of the other half, so
/// reconnecting clients spread out but never wait longer than the backoff itself.
/// Out-of-range or non-finite `unit` is clamped (`NaN` counts as `0`).
pub fn jittered_delay(base_secs: u64, unit: f64) -> Duration {
    let unit = if unit.is_finite() { unit.clamp(0.0, 1.0) } else { 0.0 };
    let base_ms = base_secs.saturating_mul(1000);
    let half = base_ms / 2;
    let spread = base_ms - half;
    let extra = ((spread as f64) * unit) as u64;
    Duration::from_millis(half + extra.min(spread))
}

/// Uniform value in `[0, 1)`; `0.5` if the OS generator fails.
fn random_unit() -> f64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        return 0.5;
    }
    (u64::from_le_bytes(b) >> 11) as f64 / (1u64 << 53) as f64
}

/// Run `fut` until `deadline`; a timeout becomes [`SocketExit::HandshakeTimeout`].
pub async fn with_handshake_deadline<F>(
    fut: F,
    deadline: tokio::time::Instant,
) -> std::result::Result<F::Output, SocketExit>
where
    F: std::future::Future,
{
    tokio::time::timeout_at(deadline, fut)
        .await
        .map_err(|_| SocketExit::HandshakeTimeout)
}

/// Compute `(sleep_delay_secs, next_backoff_secs)` after a WebSocket session ends.
///
/// Resets backoff to `INITIAL_RECONNECT_BACKOFF_SECS` whenever the session authenticated
/// and remained healthy for at least `HEALTHY_CONN_RESET_SECS`.
pub fn next_reconnect_backoff(
    current_backoff_secs: u64,
    authed_duration: Option<Duration>,
) -> (u64, u64) {
    if authed_duration.is_some_and(|d| d >= Duration::from_secs(HEALTHY_CONN_RESET_SECS)) {
        let delay = INITIAL_RECONNECT_BACKOFF_SECS;
        (delay, (delay * 2).min(MAX_RECONNECT_BACKOFF_SECS))
    } else {
        let delay =
            current_backoff_secs.clamp(INITIAL_RECONNECT_BACKOFF_SECS, MAX_RECONNECT_BACKOFF_SECS);
        (delay, (delay * 2).min(MAX_RECONNECT_BACKOFF_SECS))
    }
}

/// Wait up to `timeout` for the active `zpw_ws` connection to authenticate, returning
/// `false` early if `should_cancel()` becomes `true`.
pub async fn wait_until_connected<F>(timeout: Duration, mut should_cancel: F) -> bool
where
    F: FnMut() -> bool,
{
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        if should_cancel() {
            return false;
        }
        let notified = ws_connected_notify().notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if is_connected() {
            return true;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return false;
        }
        let step = (deadline - now).min(Duration::from_millis(250));
        let _ = tokio::time::timeout(step, notified).await;
    }
}

/// RAII handle owning one active outbound `zpw_ws` connection slot.
///
/// Dropping this handle clears global readiness if this connection is still active,
/// fails pending sync ACK waiters bound to its `conn_id`, and notifies active Sync V2
/// sessions bound to its `conn_id` via [`crate::sync_state::SyncSessionRegistry::fail_sessions_for_conn_on_socket_closed`].
pub struct ActiveWsConnectionHandle {
    conn_id: u64,
}

impl ActiveWsConnectionHandle {
    /// Returns this connection's monotonic identifier.
    #[must_use]
    pub fn conn_id(&self) -> u64 {
        self.conn_id
    }

    /// Marks this connection authenticated if it is still the active outbound socket,
    /// returning `false` if a newer connection has already replaced it.
    pub fn mark_authenticated(&self) -> bool {
        let marked = {
            let mut g = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(active) = g.as_mut().filter(|a| a.conn_id == self.conn_id) {
                active.authed = true;
                WS_ACTIVE_AUTHED.store(true, std::sync::atomic::Ordering::Release);
                true
            } else {
                false
            }
        };
        if marked {
            ws_connected_notify().notify_waiters();
        }
        marked
    }
}

impl Drop for ActiveWsConnectionHandle {
    fn drop(&mut self) {
        {
            let mut g = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(g.as_ref(), Some(active) if active.conn_id == self.conn_id) {
                WS_ACTIVE_AUTHED.store(false, std::sync::atomic::Ordering::Release);
                *g = None;
            }
        }
        clear_pending_sync_ack_waiters_for_conn(self.conn_id);
        crate::sync_state::SyncSessionRegistry::global()
            .fail_sessions_for_conn_on_socket_closed(self.conn_id);
    }
}

/// Register a newly connected (not yet authenticated) active `zpw_ws` outbound sender,
/// atomically clearing authenticated readiness until [`ActiveWsConnectionHandle::mark_authenticated`]
/// succeeds on this connection.
pub fn register_active_connection(
    out_tx: mpsc::UnboundedSender<Vec<u8>>,
) -> ActiveWsConnectionHandle {
    let mut g = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    install_active(&mut g, out_tx)
}

fn install_active(
    slot: &mut Option<ActiveOutbound>,
    out_tx: mpsc::UnboundedSender<Vec<u8>>,
) -> ActiveWsConnectionHandle {
    let conn_id = WS_CONN_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    WS_ACTIVE_CONN_ID.store(conn_id, std::sync::atomic::Ordering::Release);
    WS_ACTIVE_AUTHED.store(false, std::sync::atomic::Ordering::Release);
    *slot = Some(ActiveOutbound {
        conn_id,
        authed: false,
        tx: out_tx,
    });
    ActiveWsConnectionHandle { conn_id }
}

/// Claim the active outbound slot for a new socket task: the previous socket's sender and
/// readiness are revoked at once, and every older owner loses the right to register, even if
/// its handshake finishes later.
pub fn reserve_active_owner() -> u64 {
    let mut slot = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    let owner = WS_OWNER_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    WS_ACTIVE_OWNER.store(owner, std::sync::atomic::Ordering::Release);
    WS_ACTIVE_AUTHED.store(false, std::sync::atomic::Ordering::Release);
    *slot = None;
    owner_watch().send_replace(owner);
    owner
}

fn owner_watch() -> &'static watch::Sender<u64> {
    static OWNER: std::sync::OnceLock<watch::Sender<u64>> = std::sync::OnceLock::new();
    OWNER.get_or_init(|| watch::channel(0).0)
}

/// Resolves once `owner` is no longer the active owner; never for `None` (passive sockets,
/// or an active socket registered without an owner).
async fn superseded(owner: Option<u64>) {
    let Some(owner) = owner else {
        return std::future::pending().await;
    };
    let mut rx = owner_watch().subscribe();
    if rx.wait_for(|current| *current != owner).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Revoke the active outbound socket at once (the account or its credentials changed): its
/// task can no longer send, authenticate or register again.
pub fn revoke_active_owner() {
    reserve_active_owner();
}

/// [`register_active_connection`] for the task holding `owner`; `None` when a newer owner
/// was reserved, so a late handshake can never replace a newer account's socket.
pub fn register_active_connection_for(
    owner: u64,
    out_tx: mpsc::UnboundedSender<Vec<u8>>,
) -> Option<ActiveWsConnectionHandle> {
    let mut g = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    if WS_ACTIVE_OWNER.load(std::sync::atomic::Ordering::Acquire) != owner {
        return None;
    }
    Some(install_active(&mut g, out_tx))
}

/// True when `conn_id` is still the active, authenticated `zpw_ws` connection.
pub fn is_conn_active(conn_id: u64) -> bool {
    let g = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    matches!(g.as_ref(), Some(active) if active.conn_id == conn_id && active.authed)
}

/// Encode a `CMD_PING` / `SUB_KEEP_ACTIVE` presence frame (`{ eventId, status }`).
pub fn encode_active_ping_frame(event_id_ms: u64, status: u8) -> Vec<u8> {
    let body = json!({ "eventId": event_id_ms, "status": status });
    encode_frame(CMD_PING, SUB_KEEP_ACTIVE, 1, Some(&body))
}

/// Emit `CMD_PING` / `SUB_KEEP_ACTIVE` over the active authenticated `zpw_ws` connection.
pub fn send_active_ping(status: u8) -> bool {
    let body = json!({ "eventId": now_ms(), "status": status });
    send_ws_frame_authed(CMD_PING, SUB_KEEP_ACTIVE, 1, Some(&body))
}

/// Send a raw encoded frame over the active `zpw_ws` WebSocket if connected.
pub fn send_ws_frame(cmd: u16, sub_cmd: u8, version: u8, data: Option<&Value>) -> bool {
    let frame = encode_frame(cmd, sub_cmd, version, data);
    let guard = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref active) = *guard {
        return active.tx.send(frame).is_ok();
    }
    false
}

fn send_ws_frame_authed(cmd: u16, sub_cmd: u8, version: u8, data: Option<&Value>) -> bool {
    let frame = encode_frame(cmd, sub_cmd, version, data);
    let guard = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref active) = *guard {
        if active.authed {
            return active.tx.send(frame).is_ok();
        }
    }
    false
}

fn send_ws_frame_with_waiter(
    cmd: u16,
    sub_cmd: u8,
    version: u8,
    data: Option<&Value>,
    req_id: &str,
    require_authed: bool,
) -> Option<(
    u64,
    oneshot::Receiver<std::result::Result<WsSyncAck, WsSyncAckError>>,
)> {
    let frame = encode_frame(cmd, sub_cmd, version, data);
    let guard = WS_OUTBOUND_TX.lock().unwrap_or_else(|e| e.into_inner());
    let active = guard.as_ref()?;
    if require_authed && !active.authed {
        return None;
    }
    let conn_id = active.conn_id;
    let (waiter_tx, rx) = oneshot::channel();
    if let Ok(mut map) = sync_ack_waiters().lock() {
        map.insert(req_id.to_string(), (conn_id, waiter_tx));
    }
    if active.tx.send(frame).is_ok() {
        Some((conn_id, rx))
    } else {
        if let Ok(mut map) = sync_ack_waiters().lock() {
            map.remove(req_id);
        }
        None
    }
}

/// Build the flat JSON body for WS `cmd 592` (`{ syncId, toDevice: 0, reqId }`).
pub fn build_mobile_wakeup_body(sync_id: &str, req_id: &str) -> Value {
    json!({
        "reqId": req_id,
        "syncId": sync_id,
        "toDevice": 0
    })
}

/// Build the nested `{ data, reqId }` JSON body for WS `cmd 590`.
pub fn build_sync_request_body(payload: &Value, req_id: &str) -> Value {
    json!({
        "reqId": req_id,
        "data": payload
    })
}

/// Build the nested `{ data: { syncId, toDevice: 0, reason }, reqId }` JSON body for WS `cmd 591`.
pub fn build_sync_ack_delete_body(sync_id: &str, reason: u8, req_id: &str) -> Value {
    json!({
        "reqId": req_id,
        "data": {
            "syncId": sync_id,
            "toDevice": 0,
            "reason": reason,
        }
    })
}

struct AckWaiterGuard(Option<String>);
impl Drop for AckWaiterGuard {
    fn drop(&mut self) {
        if let Some(req_id) = self.0.take() {
            if let Ok(mut map) = sync_ack_waiters().lock() {
                map.remove(&req_id);
            }
        }
    }
}

async fn send_sync_cmd_and_wait_with_conn(
    cmd: u16,
    req_id: String,
    body: &Value,
    timeout_ms: u64,
    require_authed: bool,
) -> std::result::Result<(u64, WsSyncAck), WsSyncAckError> {
    let Some((conn_id, rx)) =
        send_ws_frame_with_waiter(cmd, 0, 1, Some(body), &req_id, require_authed)
    else {
        return Err(WsSyncAckError::NotConnected);
    };
    let mut guard = AckWaiterGuard(Some(req_id));
    match tokio::time::timeout(Duration::from_millis(timeout_ms), rx).await {
        Ok(Ok(res)) => {
            guard.0 = None;
            res.map(|ack| (conn_id, ack))
        }
        Ok(Err(_)) => {
            guard.0 = None;
            Err(WsSyncAckError::SocketClosed)
        }
        Err(_) => Err(WsSyncAckError::Timeout { cmd, timeout_ms }),
    }
}

/// Emit `SYNC_MESSAGE.REQUEST_MOBILE_WAKE_UP` (`cmd 592`, `subCmd 0`) over the live WebSocket
/// to wake up the user's phone Zalo client for cross-device message sync.
pub fn send_mobile_wakeup(sync_id: &str) -> bool {
    let req_id = next_sync_req_id(CMD_SYNC_MOBILE_WAKE_UP);
    let body = build_mobile_wakeup_body(sync_id, &req_id);
    send_ws_frame(CMD_SYNC_MOBILE_WAKE_UP, 0, 1, Some(&body))
}

/// Emit `SYNC_MESSAGE.REQUEST_MOBILE_WAKE_UP` (`cmd 592`) and await its correlated WS ACK
/// within [`WS_SYNC_WAKEUP_TIMEOUT_MS`] (`3_000 ms`).
pub async fn send_mobile_wakeup_and_wait(
    sync_id: &str,
) -> std::result::Result<WsSyncAck, WsSyncAckError> {
    let req_id = next_sync_req_id(CMD_SYNC_MOBILE_WAKE_UP);
    let body = build_mobile_wakeup_body(sync_id, &req_id);
    send_sync_cmd_and_wait_with_conn(
        CMD_SYNC_MOBILE_WAKE_UP,
        req_id,
        &body,
        WS_SYNC_WAKEUP_TIMEOUT_MS,
        false,
    )
    .await
    .map(|(_, ack)| ack)
}

/// Emit `SYNC_MESSAGE.REQUEST` (`cmd 590`, `subCmd 0`) over the live authenticated WebSocket.
pub fn send_sync_message_ws_request(payload: &Value) -> bool {
    let req_id = next_sync_req_id(CMD_SYNC_REQUEST);
    let body = build_sync_request_body(payload, &req_id);
    send_ws_frame_authed(CMD_SYNC_REQUEST, 0, 1, Some(&body))
}

/// Emit `SYNC_MESSAGE.REQUEST` (`cmd 590`) over an authenticated active `zpw_ws`
/// connection and await its correlated WS ACK within [`WS_SYNC_REQUEST_TIMEOUT_MS`]
/// (`10_000 ms`), returning `(conn_id, ack)` on success.
pub async fn send_sync_message_ws_request_and_wait_with_conn(
    payload: &Value,
) -> std::result::Result<(u64, WsSyncAck), WsSyncAckError> {
    let req_id = next_sync_req_id(CMD_SYNC_REQUEST);
    let body = build_sync_request_body(payload, &req_id);
    send_sync_cmd_and_wait_with_conn(
        CMD_SYNC_REQUEST,
        req_id,
        &body,
        WS_SYNC_REQUEST_TIMEOUT_MS,
        true,
    )
    .await
}

/// Emit `SYNC_MESSAGE.REQUEST` (`cmd 590`) and await its correlated WS ACK within
/// [`WS_SYNC_REQUEST_TIMEOUT_MS`] (`10_000 ms`), surfacing server error codes (`211`, `1034`) immediately.
pub async fn send_sync_message_ws_request_and_wait(
    payload: &Value,
) -> std::result::Result<WsSyncAck, WsSyncAckError> {
    send_sync_message_ws_request_and_wait_with_conn(payload)
        .await
        .map(|(_, ack)| ack)
}

/// Mã lý do giải phóng phiên Sync V2 (`cmd 591`, `app.asar` `DisposeReason` enum).
pub const SYNC_DISPOSE_USER_CANCEL: u8 = 0;
pub const SYNC_DISPOSE_SUCCESS: u8 = 1;
pub const SYNC_DISPOSE_ERROR: u8 = 2;
pub const SYNC_DISPOSE_OUTDATED: u8 = 3;

/// Emit `SYNC_MESSAGE.ACK_DELETE_SYNC_SESSION` (`cmd 591`, `subCmd 0`).
/// Zalo PC gửi khi release session (xong/huỷ/lỗi) — server/phone dọn session.
/// Lưu ý: `reason` trên wire BẮT BUỘC là số nguyên `0..=3` (`UserCancel=0`, `SyncSuccess=1`,
/// `Error=2`, `OutDated=3`), gửi chuỗi sẽ bị server từ chối khiến Zalo Mobile treo "Đang đồng bộ tin nhắn...".
pub fn send_sync_ack_delete(sync_id: &str, reason: u8) -> bool {
    let req_id = next_sync_req_id(CMD_SYNC_ACK_DELETE);
    let body = build_sync_ack_delete_body(sync_id, reason, &req_id);
    let ok = send_ws_frame(CMD_SYNC_ACK_DELETE, 0, 1, Some(&body));
    crate::logger::log_sync(&format!(
        "591 gửi: sync={} reason={} ws_591={ok}",
        sync_id, reason
    ));
    ok
}

/// Emit `SYNC_MESSAGE.ACK_DELETE_SYNC_SESSION` (`cmd 591`) and await its correlated WS ACK
/// within [`WS_SYNC_ACK_DELETE_TIMEOUT_MS`] (`3_000 ms`).
pub async fn send_sync_ack_delete_and_wait(
    sync_id: &str,
    reason: u8,
) -> std::result::Result<WsSyncAck, WsSyncAckError> {
    let req_id = next_sync_req_id(CMD_SYNC_ACK_DELETE);
    let body = build_sync_ack_delete_body(sync_id, reason, &req_id);
    let res = send_sync_cmd_and_wait_with_conn(
        CMD_SYNC_ACK_DELETE,
        req_id,
        &body,
        WS_SYNC_ACK_DELETE_TIMEOUT_MS,
        false,
    )
    .await
    .map(|(_, ack)| ack);
    crate::logger::log_sync(&format!(
        "591 ack: sync={} reason={} ok={}",
        sync_id,
        reason,
        res.is_ok()
    ));
    res
}
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) ZaloPC/26.10.11 Chrome/122.0.0.0 Electron/29.0.0 Safari/537.36";

const PING_SECS: u64 = 15;

// -- wire level ----------------------------------------------------------------

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn trace_on() -> bool {
    std::env::var("ZCALL_WS_TRACE").ok().as_deref() == Some("1")
}

fn trace(msg: impl std::fmt::Display) {
    if trace_on() {
        eprintln!("[ws] {msg}");
    }
}

/// Shape-only description of a decoded frame envelope for traces and errors.
///
/// Carries `cmd`, `sub_cmd`, `encrypt`, `error_code` (only when numeric) and the
/// serialized length; never the value of any other field.
pub fn redacted_envelope_summary(envelope: &Value) -> String {
    let num = |key: &str| {
        envelope
            .get(key)
            .and_then(|v| v.as_i64())
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".to_string())
    };
    let sub = envelope
        .get("sub_cmd")
        .or_else(|| envelope.get("subCmd"))
        .and_then(|v| v.as_i64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "-".to_string());
    format!(
        "cmd={} sub_cmd={sub} encrypt={} error_code={} ({} bytes)",
        num("cmd"),
        num("encrypt"),
        num("error_code"),
        envelope.to_string().len()
    )
}

/// Header names only, comma separated; header values are never included.
pub fn redacted_header_names(names: impl Iterator<Item = String>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

/// Error text for a rejected socket authentication: the numeric `error_code` when the
/// body parses, plus the body length. The body itself is never included.
pub fn redacted_auth_rejection(body: &str) -> String {
    let code = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("error_code").and_then(|c| c.as_i64()))
        .map(|c| c.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    format!("auth rejected: error_code={code} ({} bytes)", body.len())
}

/// Encode one frame: `u8 version | u16 LE cmd | u8 subCmd | JSON body`.
pub fn encode_frame(cmd: u16, sub_cmd: u8, version: u8, data: Option<&Value>) -> Vec<u8> {
    let body = data.map(|d| d.to_string()).unwrap_or_default();
    let mut out = Vec::with_capacity(4 + body.len());
    out.push(version);
    out.extend_from_slice(&cmd.to_le_bytes());
    out.push(sub_cmd);
    out.extend_from_slice(body.as_bytes());
    out
}

/// Decode one frame into `(version, cmd, subCmd, JSON)`.
pub fn decode_frame(buf: &[u8]) -> Option<(u8, u16, u8, Value)> {
    if buf.len() < 4 {
        return None;
    }
    let version = buf[0];
    let cmd = u16::from_le_bytes([buf[1], buf[2]]);
    let sub_cmd = buf[3];
    let body = &buf[4..];
    if body.is_empty() {
        return Some((version, cmd, sub_cmd, Value::Null));
    }
    let value = serde_json::from_slice(body).ok()?;
    Some((version, cmd, sub_cmd, value))
}

/// `decodeURIComponent` for the AES branch, tolerating raw `+`/`/`/`=` base64.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Inflate a decrypted payload.
///
/// [O] The server sends **gzip** (`1f 8b 08 …`) for `encrypt` 2/3; the JS side calls a generic
/// `inflate` helper that sniffs the container. Older captures decoded zlib, so try gzip first
/// (by magic), then zlib, then raw deflate.
fn inflate(buf: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;
    if trace_on() {
        let head: String = buf.iter().take(12).map(|b| format!("{b:02x}")).collect();
        trace(format!("inflate input {} bytes head={head}", buf.len()));
    }
    let attempts: [(&str, fn(&[u8]) -> Box<dyn Read + '_>); 2] = [
        ("gzip", |b| Box::new(flate2::read::GzDecoder::new(b))),
        ("zlib", |b| Box::new(flate2::read::ZlibDecoder::new(b))),
    ];
    let order: [usize; 2] = if buf.starts_with(&[0x1f, 0x8b]) {
        [0, 1]
    } else {
        [1, 0]
    };
    let mut last_err: Option<anyhow::Error> = None;
    for idx in order {
        let (name, make) = attempts[idx];
        let mut out = Vec::new();
        match make(buf).read_to_end(&mut out) {
            Ok(_) if !out.is_empty() => {
                trace(format!("inflate ok via {name}: {} -> {} bytes", buf.len(), out.len()));
                return Ok(out);
            }
            Ok(_) => last_err = Some(anyhow!("{name}: empty output")),
            Err(e) => last_err = Some(anyhow!("{name}: {e}")),
        }
    }
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(buf).read_to_end(&mut out)?;
    if out.is_empty() {
        return Err(last_err.unwrap_or_else(|| anyhow!("empty inflate output")));
    }
    Ok(out)
}

/// AES-GCM with a 16-byte nonce: `iv(16) | aad(16) | ciphertext||tag(16)`.
fn gcm_decrypt(key: &[u8], blob: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 48 {
        bail!("aes-gcm blob too short ({})", blob.len());
    }
    let nonce = aes_gcm::Nonce::<U16>::from_slice(&blob[..16]);
    let payload = Payload {
        msg: &blob[32..],
        aad: &blob[16..32],
    };
    let plain = match key.len() {
        32 => AesGcm::<Aes256, U16>::new_from_slice(key)
            .map_err(|e| anyhow!("aes key: {e}"))?
            .decrypt(nonce, payload)
            .map_err(|e| anyhow!("aes-gcm: {e}"))?,
        16 => AesGcm::<Aes128, U16>::new_from_slice(key)
            .map_err(|e| anyhow!("aes key: {e}"))?
            .decrypt(nonce, payload)
            .map_err(|e| anyhow!("aes-gcm: {e}"))?,
        n => bail!("unsupported AES key length {n}"),
    };
    Ok(plain)
}

/// Apply the envelope's `encrypt` scheme to its `data` field.
pub fn decrypt_payload(cipher_key: Option<&[u8]>, encrypt: u8, data: &str) -> Result<Vec<u8>> {
    match encrypt {
        0 => Ok(data.as_bytes().to_vec()),
        1 => inflate(&B64.decode(data)?),
        2 => {
            let key = cipher_key.ok_or_else(|| anyhow!("no cipher key"))?;
            let raw = B64.decode(percent_decode(data))?;
            inflate(&gcm_decrypt(key, &raw)?)
        }
        3 => {
            let key = cipher_key.ok_or_else(|| anyhow!("no cipher key"))?;
            let raw = B64.decode(percent_decode(data))?;
            gcm_decrypt(key, &raw)
        }
        other => bail!("unsupported encrypt type {other}"),
    }
}

// -- client --------------------------------------------------------------------

/// One decrypted socket event.
#[derive(Debug, Clone)]
pub struct WsEvent {
    pub cmd: u16,
    pub sub_cmd: u8,
    pub version: u8,
    /// Decrypted body when possible, otherwise the raw envelope.
    pub payload: Value,
}

impl WsEvent {
    /// `true` for anything that may carry a VoIP invite (`601` push, `604` pull page).
    pub fn is_voip_ish(&self) -> bool {
        matches!(
            self.cmd,
            CMD_CTRL_PUSH_CTRL | CMD_CTRL_ACTION | CMD_CTRL_PULL_CTRL | CMD_CTRL_PULL_VOIP
        )
    }

    /// `true` for real-time or offline chat message frames (`501`, `521`, `510`, `511`, `515`, `570`, …).
    pub fn is_chat_ish(&self) -> bool {
        matches!(
            self.cmd,
            CMD_PUSH_MSG_1_1
                | CMD_PUSH_MSG_GROUP
                | CMD_PULL_MSG_1_1
                | CMD_PULL_MSG_GROUP
                | CMD_PULL_MSG_513
                | CMD_PULL_MSG_514
                | CMD_PULL_MSG_515
                | CMD_PULL_MSG_517
                | CMD_PULL_MSG_518
                | CMD_PUSH_MISS_MSG
                | CMD_GET_MSG
        )
    }
}

fn build_url(sess: &Session, endpoint_idx: usize) -> String {
    let endpoints = &sess.domains.ws;
    let base = std::env::var("ZCALL_WS")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if endpoints.is_empty() {
                None
            } else {
                Some(endpoints[endpoint_idx % endpoints.len()].clone())
            }
        })
        .unwrap_or_else(|| "wss://ws1-msg.chat.zalo.me".to_string());
    // The server's `zlpws` front end answers `501 Not Implemented` to a request line with an
    // empty path (`GET ?zpw_ver=...`), so always send an explicit `/`.
    let (host, query) = match base.split_once('?') {
        Some((h, q)) => (h, Some(q)),
        None => (base.as_str(), None),
    };
    // Authority-only URLs (`wss://host`) need an explicit `/` before the query string.
    let after_scheme = host.split_once("://").map(|(_, rest)| rest).unwrap_or(host);
    let has_path = after_scheme.contains('/');
    let mut url = format!("{host}{}", if has_path { "" } else { "/" });
    let extra = format!("{}&t={}", sess.common_params(), now_ms());
    url.push('?');
    if let Some(q) = query {
        url.push_str(q);
        url.push('&');
    }
    url.push_str(&extra);
    url
}

/// Queues the server told us to pull.
///
/// The auth payload lists the exact shard-local queue names (`603_1`, `610_1`, …); pulling a
/// queue the worker does not own (e.g. `604_0`) closes the socket with `3002 NOT_FOUND_WORKER`,
/// so only server-listed queues are used unless `ZCALL_WS_FORCE_VOIP=1` asks for `604_0`.
fn queues_from_auth(auth: &Value) -> Vec<(u16, u8)> {
    let mut out: Vec<(u16, u8)> = Vec::new();
    for key in ["ctrl_qCmds", "qCmds"] {
        if let Some(arr) = auth.pointer(&format!("/data/{key}")).and_then(|v| v.as_array()) {
            for q in arr {
                let cmd = q.get("cmd").and_then(|v| v.as_u64());
                let sub = q.get("subCmd").and_then(|v| v.as_u64()).unwrap_or(0);
                if let Some(cmd) = cmd {
                    let pair = (cmd as u16, sub as u8);
                    if !out.contains(&pair) {
                        out.push(pair);
                    }
                }
            }
        }
    }
    if std::env::var("ZCALL_WS_FORCE_VOIP").ok().as_deref() == Some("1")
        && !out.iter().any(|(c, _)| *c == CMD_CTRL_PULL_VOIP)
    {
        out.push((CMD_CTRL_PULL_VOIP, 0));
    }
    out
}

/// Extract the latest queue cursor (`lastActionId`, `queueStatus.<q>.lastId`, or max `controls[].actionId`)
/// from a decrypted WebSocket pull/push payload so reconnects do not replay old events from `lastId: 1`.
pub fn extract_queue_cursor(cmd: u16, sub_cmd: u8, payload: &Value) -> Option<Value> {
    let qkey = format!("{cmd}_{sub_cmd}");
    if let Some(v) = payload
        .pointer("/data/lastActionId")
        .or_else(|| payload.pointer(&format!("/data/queueStatus/{qkey}/lastId")))
    {
        let valid = match v {
            Value::Number(n) => n.as_i64().unwrap_or(0) > 1,
            Value::String(s) => !s.is_empty() && s != "0" && s != "1",
            _ => false,
        };
        if valid {
            return Some(v.clone());
        }
    }
    let controls = payload.pointer("/data/controls").and_then(Value::as_array)?;
    let mut best: Option<(u64, String)> = None;
    for item in controls {
        let Some(raw) = item.get("actionId") else {
            continue;
        };
        let (num, text) = match raw {
            Value::String(s) => (s.parse::<u64>().ok()?, s.clone()),
            Value::Number(n) => {
                let u = n.as_u64()?;
                (u, u.to_string())
            }
            _ => continue,
        };
        if best.as_ref().is_none_or(|(b, _)| num > *b) {
            best = Some((num, text));
        }
    }
    best.map(|(_, s)| Value::String(s))
}

/// Build an initial or resumed WebSocket queue pull frame.
///
/// Uses `first: true, lastId: 1` when no cursor has been observed yet, and resumes from
/// `cursor` (`first: false`) on subsequent reconnects so stale control events are not replayed.
pub fn pull_frame_with_cursor(
    cmd: u16,
    sub_cmd: u8,
    req_id: &str,
    cursor: Option<&Value>,
) -> Vec<u8> {
    let data = match cursor {
        Some(last_id) => json!({
            "first": false,
            "reqId": req_id,
            "lastId": last_id,
            "preIds": [],
        }),
        None => json!({
            "first": true,
            "reqId": req_id,
            "lastId": 1,
            "preIds": [],
        }),
    };
    encode_frame(cmd, sub_cmd, 1, Some(&data))
}

fn pull_next_frame(
    cmd: u16,
    sub_cmd: u8,
    req_id: &str,
    last_id: Value,
    pre_ids: Value,
) -> Vec<u8> {
    let data = json!({
        "first": false,
        "reqId": req_id,
        "lastId": last_id,
        "preIds": pre_ids,
    });
    encode_frame(cmd, sub_cmd, 1, Some(&data))
}

/// Connect, authenticate, pull the control/voip queues, then stream events.
///
/// Reconnects with capped, jittered backoff until the receiver is dropped. A session the
/// server refuses (`AUTHEN` code in [`crate::session::AUTH_ERROR_CODES`]) ends the task; use
/// [`spawn_with_status`] to tell that apart from a dropped receiver.
pub fn spawn(sess: Session) -> mpsc::UnboundedReceiver<WsEvent> {
    spawn_with_role(sess, SocketRole::Active).0
}

/// Like [`spawn`], plus the link status. The last status stays readable after the event
/// channel closes: [`LinkStatus::AuthRejected`] is published before the channel is dropped.
pub fn spawn_with_status(
    sess: Session,
) -> (mpsc::UnboundedReceiver<WsEvent>, watch::Receiver<LinkStatus>) {
    spawn_with_role(sess, SocketRole::Active)
}

/// Like [`spawn`], for an account that is signed in but not shown in the UI.
///
/// The socket only receives: it never becomes the target of [`send_ws_frame`], so
/// outbound frames of the active account cannot leak onto another account's connection.
pub fn spawn_passive(sess: Session) -> mpsc::UnboundedReceiver<WsEvent> {
    spawn_with_role(sess, SocketRole::Passive).0
}

/// [`spawn_with_status`] for a caller that already reserved `owner` with
/// [`reserve_active_owner`], e.g. under the lock that publishes the session it belongs to.
pub fn spawn_reserved(
    sess: Session,
    owner: u64,
) -> (mpsc::UnboundedReceiver<WsEvent>, watch::Receiver<LinkStatus>) {
    spawn_task(sess, SocketRole::Active, Some(owner))
}

/// [`spawn_passive`] plus the link status (see [`spawn_with_status`]).
pub fn spawn_passive_with_status(
    sess: Session,
) -> (mpsc::UnboundedReceiver<WsEvent>, watch::Receiver<LinkStatus>) {
    spawn_with_role(sess, SocketRole::Passive)
}

/// Whether a socket carries the UI's outbound frames or only listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketRole {
    Active,
    Passive,
}

/// The active owner is reserved before the task starts, so a later spawn supersedes this one
/// even if this task's handshake finishes last.
fn spawn_with_role(
    sess: Session,
    role: SocketRole,
) -> (mpsc::UnboundedReceiver<WsEvent>, watch::Receiver<LinkStatus>) {
    let owner = match role {
        SocketRole::Active => Some(reserve_active_owner()),
        SocketRole::Passive => None,
    };
    spawn_task(sess, role, owner)
}

fn spawn_task(
    sess: Session,
    role: SocketRole,
    owner: Option<u64>,
) -> (mpsc::UnboundedReceiver<WsEvent>, watch::Receiver<LinkStatus>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let (status_tx, status_rx) = watch::channel(LinkStatus::Connecting);
    let sess = std::sync::Arc::new(sess);
    tokio::spawn(async move {
        let connect = |endpoint_idx: usize, deadline: tokio::time::Instant| {
            let sess = sess.clone();
            async move { connect_ws(&sess, endpoint_idx, deadline).await }
        };
        run_link_loop(connect, &tx, role, owner, &status_tx).await;
    });
    (rx, status_rx)
}

/// Failure of the proxied path: the tunnel itself or the WebSocket upgrade through it.
enum ProxyDialError {
    Tunnel(crate::proxy_tunnel::ProxyError),
    Ws(tokio_tungstenite::tungstenite::Error),
}

/// Open the TCP/TLS connection and finish the WebSocket upgrade before `deadline`. With an
/// account proxy the connection always goes through it (HTTP `CONNECT` or SOCKS5); a proxy
/// that fails is a transport error retried through the proxy, never a direct connection.
async fn connect_ws(
    sess: &Session,
    endpoint_idx: usize,
    deadline: tokio::time::Instant,
) -> std::result::Result<
    WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    SocketExit,
> {
    let url = build_url(sess, endpoint_idx);
    trace(format!("connect {}", crate::session::url_host_and_path(&url)));
    let req = build_ws_request(sess, &url)
        .map_err(|e| SocketExit::Transport(format!("request: {e}")))?;
    let route = crate::proxy_tunnel::route_for(sess.proxy_url.as_deref()).map_err(|e| {
        crate::logger::log_sync(&format!("WS proxy unusable: {}", e.code()));
        SocketExit::Transport(format!("proxy: {}", e.code()))
    })?;
    let handshake = match route {
        crate::proxy_tunnel::Route::Direct => {
            with_handshake_deadline(connect_async(req), deadline).await?
        }
        crate::proxy_tunnel::Route::Proxy(proxy) => {
            let (host, port) = crate::proxy_tunnel::ws_target(&url)
                .ok_or_else(|| SocketExit::Transport("invalid websocket url".into()))?;
            let via_proxy = async {
                let (hop_host, hop_port) = crate::proxy_tunnel::first_hop(
                    &crate::proxy_tunnel::Route::Proxy(proxy.clone()),
                    &host,
                    port,
                );
                let mut tcp = tokio::net::TcpStream::connect((hop_host.as_str(), hop_port))
                    .await
                    .map_err(|e| ProxyDialError::Tunnel(crate::proxy_tunnel::ProxyError::Io(e.kind().to_string())))?;
                crate::proxy_tunnel::open_tunnel(&mut tcp, &proxy, &host, port)
                    .await
                    .map_err(ProxyDialError::Tunnel)?;
                tokio_tungstenite::client_async_tls_with_config(req, tcp, None, None)
                    .await
                    .map_err(ProxyDialError::Ws)
            };
            match with_handshake_deadline(via_proxy, deadline).await? {
                Ok(ok) => Ok(ok),
                Err(ProxyDialError::Ws(e)) => Err(e),
                Err(ProxyDialError::Tunnel(e)) => {
                    crate::logger::log_sync(&format!("WS proxy tunnel failed: {}", e.code()));
                    return Err(SocketExit::Transport(format!("proxy: {}", e.code())));
                }
            }
        }
    };
    match handshake {
        Ok((ws, resp)) => {
            trace(format!("handshake {}", resp.status()));
            Ok(ws)
        }
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => Err(SocketExit::Transport(format!(
            "handshake status {} (headers: {})",
            resp.status(),
            redacted_header_names(resp.headers().keys().map(|k| k.as_str().to_string()))
        ))),
        Err(tokio_tungstenite::tungstenite::Error::Url(_)) => {
            Err(SocketExit::Transport("invalid websocket url".into()))
        }
        Err(e) => Err(SocketExit::Transport(format!("{e}"))),
    }
}

fn build_ws_request(
    sess: &Session,
    url: &str,
) -> Result<tokio_tungstenite::tungstenite::handshake::client::Request> {
    let mut req = url.into_client_request()?;
    {
        let h = req.headers_mut();
        if let Some(sek) = sess.zpw_sek.as_deref().filter(|s| !s.is_empty()) {
            h.insert(
                COOKIE,
                HeaderValue::from_str(&format!("zpw_sek={sek}; _zlang=vi"))?,
            );
            h.insert("zpw_sek", HeaderValue::from_str(sek)?);
        }
        h.insert(ORIGIN, HeaderValue::from_static("https://chat.zalo.me"));
        h.insert(USER_AGENT, HeaderValue::from_static(UA));
    }
    Ok(req)
}

/// The reconnect loop, with the connector injected so it can run over in-memory streams.
///
/// `connect(endpoint_idx, deadline)` must finish the WebSocket upgrade before `deadline`;
/// the same deadline then bounds the wait for `AUTHEN`. Returns the exit that ended the
/// loop: the receiver was dropped, the socket was superseded, or the session was refused
/// (published as [`LinkStatus::AuthRejected`] before returning).
pub async fn run_link_loop<S, C, Fut>(
    mut connect: C,
    tx: &mpsc::UnboundedSender<WsEvent>,
    role: SocketRole,
    owner: Option<u64>,
    status: &watch::Sender<LinkStatus>,
) -> SocketExit
where
    S: AsyncRead + AsyncWrite + Unpin,
    C: FnMut(usize, tokio::time::Instant) -> Fut,
    Fut: std::future::Future<Output = std::result::Result<WebSocketStream<S>, SocketExit>>,
{
    let mut backoff = INITIAL_RECONNECT_BACKOFF_SECS;
    let mut endpoint_idx = 0usize;
    let mut attempt: u32 = 0;
    // Task-owned cursor table (single-writer, no lock) preserved across reconnects.
    let mut queue_cursors: std::collections::HashMap<(u16, u8), Value> =
        std::collections::HashMap::new();
    let ctx = DriveCtx { tx, role, owner, status };
    loop {
        let deadline = tokio::time::Instant::now() + HANDSHAKE_TIMEOUT;
        let mut authed_at: Option<tokio::time::Instant> = None;
        let exit = tokio::select! {
            biased;
            _ = tx.closed() => SocketExit::Closed(RECEIVER_DROPPED.into()),
            _ = superseded(owner) => SocketExit::Superseded,
            r = connect(endpoint_idx, deadline) => match r {
                Ok(ws) => drive(ws, &ctx, &mut queue_cursors, &mut authed_at, deadline).await,
                Err(exit) => exit,
            },
        };
        trace(format!("exit: {exit}"));
        if tx.is_closed() {
            return SocketExit::Closed(RECEIVER_DROPPED.into());
        }
        if after_exit(&exit) == LoopAction::Stop {
            if let SocketExit::AuthRejected { code } = exit {
                status.send_replace(LinkStatus::AuthRejected { code });
            }
            if role == SocketRole::Active {
                crate::logger::log_sync(&format!("WS active stopped ({exit})"));
            }
            return exit;
        }
        if authed_at.is_some() {
            attempt = 0;
        }
        let authed_dur = authed_at.map(|t| t.elapsed());
        let (delay_secs, next_backoff) = next_reconnect_backoff(backoff, authed_dur);
        backoff = next_backoff;
        let delay = jittered_delay(delay_secs, random_unit());
        attempt = attempt.saturating_add(1);
        status.send_replace(LinkStatus::Reconnecting { attempt });
        if role == SocketRole::Active {
            crate::logger::log_sync(&format!(
                "WS active disconnected ({exit}), reconnecting in {}ms",
                delay.as_millis()
            ));
        }
        // `3002 NOT_FOUND_WORKER` means this shard does not host the session; rotate.
        endpoint_idx = endpoint_idx.wrapping_add(1);
        tokio::select! {
            biased;
            _ = tx.closed() => return SocketExit::Closed(RECEIVER_DROPPED.into()),
            _ = superseded(owner) => return SocketExit::Superseded,
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

const RECEIVER_DROPPED: &str = "receiver dropped";

struct DriveCtx<'a> {
    tx: &'a mpsc::UnboundedSender<WsEvent>,
    role: SocketRole,
    owner: Option<u64>,
    status: &'a watch::Sender<LinkStatus>,
}

/// Authenticate and stream one established connection until it ends.
///
/// `handshake_deadline` bounds the wait for `AUTHEN` (frames before it do not extend it);
/// after authentication, [`STALL_TIMEOUT`] without any received frame ends the link with
/// [`SocketExit::Stalled`]. Every write is bounded by the same deadlines, so a peer that
/// stops reading cannot wedge the loop. An `Active` socket registers unconditionally here;
/// [`spawn_with_status`] registers through its reserved owner instead.
pub async fn drive_connection<S>(
    ws: WebSocketStream<S>,
    tx: &mpsc::UnboundedSender<WsEvent>,
    role: SocketRole,
    queue_cursors: &mut std::collections::HashMap<(u16, u8), Value>,
    authed_at: &mut Option<tokio::time::Instant>,
    handshake_deadline: tokio::time::Instant,
    status: &watch::Sender<LinkStatus>,
) -> SocketExit
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let ctx = DriveCtx { tx, role, owner: None, status };
    drive(ws, &ctx, queue_cursors, authed_at, handshake_deadline).await
}

/// Write one frame, giving up when `deadline` passes, the receiver is dropped or the socket
/// is superseded.
async fn send_bounded<S>(
    ws: &mut WebSocketStream<S>,
    msg: Message,
    ctx: &DriveCtx<'_>,
    deadline: tokio::time::Instant,
    on_timeout: SocketExit,
) -> std::result::Result<(), SocketExit>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    tokio::select! {
        biased;
        _ = ctx.tx.closed() => Err(SocketExit::Closed(RECEIVER_DROPPED.into())),
        _ = superseded(ctx.owner) => Err(SocketExit::Superseded),
        r = tokio::time::timeout_at(deadline, ws.send(msg)) => match r {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(SocketExit::Transport(format!("send: {e}"))),
            Err(_) => Err(on_timeout),
        },
    }
}

async fn drive<S>(
    mut ws: WebSocketStream<S>,
    ctx: &DriveCtx<'_>,
    queue_cursors: &mut std::collections::HashMap<(u16, u8), Value>,
    authed_at: &mut Option<tokio::time::Instant>,
    handshake_deadline: tokio::time::Instant,
) -> SocketExit
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    *authed_at = None;
    let tx = ctx.tx;
    const MAX_PENDING_OUTBOUND: usize = 32;
    let mut cipher_key: Option<Vec<u8>> = None;
    let mut authed = false;
    let mut last_rx = tokio::time::Instant::now();
    let mut pending_outbound: Vec<Vec<u8>> = Vec::new();
    let mut req_id = 0u64;
    let mut ping = tokio::time::interval(Duration::from_secs(PING_SECS));
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ping.tick().await; // consume the immediate first tick

    // A passive socket keeps its sender private: `_passive_tx` stays alive so `out_rx`
    // simply never yields, and the global outbound slot keeps pointing at the active socket.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (mut active_handle, _passive_tx) = match (ctx.role, ctx.owner) {
        (SocketRole::Active, Some(owner)) => match register_active_connection_for(owner, out_tx) {
            Some(handle) => (Some(handle), None),
            None => return SocketExit::Superseded,
        },
        (SocketRole::Active, None) => (Some(register_active_connection(out_tx)), None),
        (SocketRole::Passive, _) => (None, Some(out_tx)),
    };

    macro_rules! expire_link {
        ($exit:expr) => {{
            if authed {
                crate::logger::log_sync(&format!(
                    "WS no frame for {}ms, closing ({:?})",
                    last_rx.elapsed().as_millis(),
                    ctx.role
                ));
            }
            drop(active_handle.take());
            let _ = tokio::time::timeout(CLOSE_TIMEOUT, ws.close(None)).await;
            return $exit;
        }};
    }
    macro_rules! send {
        ($msg:expr) => {{
            let (at, on_timeout) = link_deadline(authed, handshake_deadline, last_rx);
            match send_bounded(&mut ws, $msg, ctx, at, on_timeout).await {
                Ok(()) => {}
                Err(exit @ (SocketExit::Stalled { .. } | SocketExit::HandshakeTimeout)) => {
                    expire_link!(exit)
                }
                Err(exit) => return exit,
            }
        }};
    }

    loop {
        let (deadline_at, deadline_exit) = link_deadline(authed, handshake_deadline, last_rx);
        tokio::select! {
            biased;
            // The owner dropped the receiver (account switched or removed): close the
            // connection instead of keeping a second session alive for that account.
            _ = tx.closed() => {
                return SocketExit::Closed(RECEIVER_DROPPED.into());
            }
            _ = superseded(ctx.owner) => return SocketExit::Superseded,
            _ = tokio::time::sleep_until(deadline_at) => expire_link!(deadline_exit),
            _ = ping.tick() => {
                if authed {
                    let body = json!({ "eventId": now_ms() });
                    let f = encode_frame(CMD_PING, SUB_KEEP_CONNECTION, 1, Some(&body));
                    send!(Message::Binary(f.into()));
                    trace("-> ping");
                }
            }
            Some(frame) = out_rx.recv() => {
                if authed {
                    send!(Message::Binary(frame.into()));
                    trace("-> outbound ws frame");
                } else if pending_outbound.len() < MAX_PENDING_OUTBOUND {
                    pending_outbound.push(frame);
                    trace("queued outbound ws frame until auth");
                } else {
                    trace("dropped outbound ws frame (pre-auth queue full)");
                }
            }
            incoming = ws.next() => {
                let Some(incoming) = incoming else {
                    return SocketExit::Closed("eof".into());
                };
                let incoming = match incoming {
                    Ok(m) => m,
                    Err(e) => return SocketExit::Transport(format!("receive: {e}")),
                };
                last_rx = tokio::time::Instant::now();
                let buf = match incoming {
                    Message::Binary(b) => b,
                    Message::Text(t) => {
                        trace(format!("<- text {} bytes", t.as_str().len()));
                        continue;
                    }
                    Message::Ping(p) => {
                        send!(Message::Pong(p));
                        continue;
                    }
                    Message::Close(c) => {
                        return SocketExit::Closed(match c {
                            Some(frame) => format!(
                                "close code {} (reason {} bytes)",
                                u16::from(frame.code),
                                frame.reason.len()
                            ),
                            None => "close without frame".to_string(),
                        });
                    }
                    _ => continue,
                };

                let Some((version, cmd, sub_cmd, envelope)) = decode_frame(&buf) else {
                    trace(format!("<- undecodable {} bytes", buf.len()));
                    continue;
                };

                let encrypt = envelope.get("encrypt").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let err = envelope.get("error_code").and_then(|v| v.as_i64());
                trace(format!(
                    "<- v{version} cmd={cmd} sub={sub_cmd} enc={encrypt} err={err:?} {}",
                    redacted_envelope_summary(&envelope)
                ));

                if cmd == CMD_AUTHEN {
                    if let Some(key) = envelope.get("key").and_then(|v| v.as_str()) {
                        if !key.is_empty() {
                            match B64.decode(key) {
                                Ok(k) => cipher_key = Some(k),
                                Err(_) => {
                                    return SocketExit::Transport("auth key not base64".into())
                                }
                            }
                            trace(format!(
                                "cipher key {} bytes",
                                cipher_key.as_ref().map(|k| k.len()).unwrap_or(0)
                            ));
                        }
                    }
                    let raw = envelope.get("data").and_then(|v| v.as_str()).unwrap_or_default();
                    let plain = match decrypt_payload(cipher_key.as_deref(), encrypt, raw) {
                        Ok(p) => p,
                        Err(e) => return SocketExit::Transport(format!("auth body: {e}")),
                    };
                    let text = String::from_utf8_lossy(&plain).into_owned();
                    trace(format!("auth body {} bytes", text.len()));
                    let auth: Value = match serde_json::from_str(&text) {
                        Ok(v) => v,
                        Err(_) => return SocketExit::Transport("auth body not json".into()),
                    };
                    match auth.get("error_code").and_then(|v| v.as_i64()) {
                        Some(0) => {}
                        Some(code) => {
                            trace(redacted_auth_rejection(&text));
                            return classify_auth_rejection(code);
                        }
                        None => {
                            trace(redacted_auth_rejection(&text));
                            return SocketExit::Transport("auth body without error_code".into());
                        }
                    }
                    if active_handle.as_ref().is_some_and(|h| !h.mark_authenticated()) {
                        return SocketExit::Superseded;
                    }
                    authed = true;
                    last_rx = tokio::time::Instant::now();
                    *authed_at = Some(last_rx);
                    ctx.status.send_replace(LinkStatus::Online);
                    let _ = tx.send(WsEvent { cmd, sub_cmd, version, payload: auth.clone() });

                    for (qcmd, qsub) in queues_from_auth(&auth) {
                        let id = format!("req_{req_id}");
                        req_id += 1;
                        let frame = pull_frame_with_cursor(qcmd, qsub, &id, queue_cursors.get(&(qcmd, qsub)));
                        send!(Message::Binary(frame.into()));
                        trace(format!("-> pull {qcmd}_{qsub} {id}"));
                    }
                    for queued in std::mem::take(&mut pending_outbound) {
                        send!(Message::Binary(queued.into()));
                        trace("-> flushed queued outbound ws frame");
                    }
                    if active_handle.is_some() {
                        let active_frame =
                            encode_active_ping_frame(now_ms(), ACTIVE_STATUS_BACKGROUND);
                        send!(Message::Binary(active_frame.into()));
                        trace("-> ping active (background)");
                    }
                    continue;
                }

                let payload = if encrypt == 0 {
                    envelope.clone()
                } else {
                    match envelope.get("data").and_then(|v| v.as_str()) {
                        Some(d) => decrypt_payload(cipher_key.as_deref(), encrypt, d)
                            .ok()
                            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                            .unwrap_or_else(|| envelope.clone()),
                        None => envelope.clone(),
                    }
                };
                if let Some(cursor) = extract_queue_cursor(cmd, sub_cmd, &payload) {
                    queue_cursors.insert((cmd, sub_cmd), cursor);
                }
                let mut follow_ups: Vec<(Vec<u8>, String)> = Vec::new();
                if cmd == CMD_HAS_MSG {
                    if let (Some(qid), Some(ids)) = (
                        payload.pointer("/data/queueId").cloned(),
                        payload.pointer("/data/ids").cloned(),
                    ) {
                        let id = format!("req_{req_id}");
                        req_id += 1;
                        let get_req = json!({
                            "queueId": qid,
                            "ids": ids,
                            "lastId": "1",
                            "reqId": id,
                        });
                        follow_ups.push((
                            encode_frame(CMD_GET_MSG, 0, 1, Some(&get_req)),
                            format!("-> get_msg 570_0 {id}"),
                        ));
                    }
                }
                if payload.pointer("/data/more").and_then(|v| v.as_i64()) == Some(1) {
                    let qkey = format!("{cmd}_{sub_cmd}");
                    let last_id = payload
                        .pointer("/data/lastActionId")
                        .or_else(|| payload.pointer(&format!("/data/queueStatus/{qkey}/lastId")))
                        .cloned()
                        .unwrap_or(json!(1));
                    let pre_ids = payload
                        .pointer(&format!("/data/queueStatus/{qkey}/ids"))
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let id = format!("req_{req_id}");
                    req_id += 1;
                    follow_ups.push((
                        pull_next_frame(cmd, sub_cmd, &id, last_id, pre_ids),
                        format!("-> pull next {qkey} {id}"),
                    ));
                }
                if cmd == CMD_SYNC_REQUEST
                    || cmd == CMD_SYNC_ACK_DELETE
                    || cmd == CMD_SYNC_MOBILE_WAKE_UP
                {
                    complete_sync_ack_from_payload(cmd, &payload);
                    crate::logger::log_sync(&format!("WS về cmd={cmd}: {}", redacted_envelope_summary(&payload)));
                }
                if tx.send(WsEvent { cmd, sub_cmd, version, payload }).is_err() {
                    return SocketExit::Closed(RECEIVER_DROPPED.into());
                }
                for (frame, note) in follow_ups {
                    send!(Message::Binary(frame.into()));
                    trace(note);
                }
            }
        }
    }
}

#[cfg(test)]
mod active_ping_tests {
    use super::*;

    #[test]
    fn active_ping_frame_matches_zalo_pc_keep_active_wire_format() {
        let frame = encode_active_ping_frame(1_798_034_500_000, ACTIVE_STATUS_FIRST_FOREGROUND);
        let (ver, cmd, sub, body) = decode_frame(&frame).expect("valid active ping frame");
        assert_eq!(ver, 1);
        assert_eq!(cmd, CMD_PING);
        assert_eq!(sub, SUB_KEEP_ACTIVE);
        assert_eq!(body["eventId"], 1_798_034_500_000u64);
        assert_eq!(body["status"], 2);
    }
}
