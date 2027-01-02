//! CitiLap Bridge Omnichannel Client (`/api/desk/v1/*`) for the ctdozlite Desktop Fork.
//!
//! Keeps all CitiLap omnichannel networking and P0 outbound safety logic isolated
//! in a single module so future upstream rebases stay conflict-free.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use crate::chat::{ChatMessage, Thread};
use crate::media_resources::RequestGeneration;
use crate::message_model::MessageKind;

const MAX_MEDIA_ATTACHMENTS: usize = 4;
const MAX_CLIENT_REQUEST_ID_LEN: usize = 64;
const MAX_ZALO_DEDUP_ENTRIES: usize = 8192;
const ZALO_PUSH_BATCH_SIZE: usize = 50;
pub const DEFAULT_DELTA_OVERLAP: usize = 10;
pub const MAX_UPLOAD_IMAGE_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_UPLOAD_FILE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_FETCH_IMAGE_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_IMAGE_CACHE_ENTRIES: usize = 48;
pub const MAX_IMAGE_CACHE_RAW_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_AVATAR_CACHE_ENTRIES: usize = 128;
pub const DESK_RUNTIME_AVATAR_CACHE_ENTRIES: usize = 1024;
pub const MAX_AVATAR_CACHE_RAW_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_BRIDGE_THREAD_CACHE_ENTRIES: usize = 256;
pub const MAX_DELTA_CATCHUP_STEPS: u8 = 5;
pub const MAX_FETCH_DOCUMENT_BYTES: usize = crate::media_resources::PREVIEW_LIMIT;
pub const MAX_DECODE_IMAGE_DIM: u32 = 4096;
pub const MAX_DECODE_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_DECODE_ALLOC_BYTES: u64 = 64 * 1024 * 1024;
const IMAGE_FETCH_CONNECT_TIMEOUT_SECS: u64 = 5;
const IMAGE_FETCH_TIMEOUT_SECS: u64 = 10;
const DOCUMENT_FETCH_TIMEOUT_SECS: u64 = 20;
const IMAGE_UPLOAD_TIMEOUT_SECS: u64 = 25;
const MAX_CONCURRENT_IMAGE_FETCHES: usize = 4;
const SSE_CONNECT_TIMEOUT_SECS: u64 = 10;
const SSE_IDLE_TIMEOUT_SECS: u64 = 35;
const MAX_SSE_BUFFER_BYTES: usize = 256 * 1024;

pub const DESK_QUICK_EMOJIS: &[(&str, &str)] = &[
    ("😊", "Mỉm cười"),
    ("😄", "Vui vẻ"),
    ("😁", "Tươi cười"),
    ("🙏", "Cảm ơn"),
    ("👋", "Chào khách"),
    ("🤝", "Hợp tác"),
    ("👍", "Đồng ý"),
    ("👌", "OK"),
    ("❤️", "Yêu thích"),
    ("🔥", "Hot"),
    ("✨", "Nổi bật"),
    ("🎉", "Chúc mừng"),
    ("💯", "Chuẩn 100%"),
    ("⭐", "Đánh giá tốt"),
    ("🏆", "Chất lượng"),
    ("💎", "Cao cấp"),
    ("💻", "Laptop"),
    ("🖥️", "Màn hình"),
    ("🔋", "Pin tốt"),
    ("⚡", "Nhanh"),
    ("📦", "Đóng gói"),
    ("🚚", "Giao hàng"),
    ("🎁", "Quà tặng"),
    ("💰", "Giá tốt"),
    ("✅", "Xác nhận"),
    ("📌", "Lưu ý"),
    ("📞", "Liên hệ"),
    ("📍", "Địa chỉ"),
    ("⏰", "Thời gian"),
    ("🛡️", "Bảo hành"),
    ("😅", "Xin lỗi"),
    ("🙇", "Rất xin lỗi"),
];

const TRUSTED_CDN_DOMAIN_SUFFIXES: &[&str] = &[
    "zdn.vn",
    "zadn.vn",
    "zaloapp.com",
    "zalo.me",
    "zl.chat",
    "zapps.vn",
    "fbcdn.net",
    "fbsbx.com",
    "cdninstagram.com",
    "pancake.vn",
    "tiktokcdn.com",
    "tiktokcdn-us.com",
    "tiktokcdn-eu.com",
];

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

const DEFAULT_BRIDGE_URL: &str = "http://127.0.0.1:8080";
pub const CLIENT_BRIDGE_URL_HINT: &str = "https://desk.shop.local";

/// Explicit runtime role separating Sale workstations (`Client`) from Mini PC Zalo relays (`Host`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeskRuntimeMode {
    Client,
    Host,
}

impl DeskRuntimeMode {
    pub fn window_title(self) -> &'static str {
        match self {
            Self::Client => "CitiLap Desk Sale",
            Self::Host => "CitiLap Desk Host",
        }
    }

    pub fn is_client(self) -> bool {
        self == Self::Client
    }

    pub fn is_host(self) -> bool {
        self == Self::Host
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Host => "host",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "client" => Some(Self::Client),
            "host" => Some(Self::Host),
            _ => None,
        }
    }
}

/// Pure, deterministic resolver for Desk runtime mode.
///
/// Priority:
/// 1. Explicit CLI (`--mode client|host`, `--client`, `--host`). Combining `--client` with any
///    Host-only flag or `CTDOZLITE_MANAGED_UIN` fails closed.
/// 2. Traditional Host-only flags/env when `--client` is not specified.
/// 3. Explicit `CITILAP_DESK_MODE=client|host` (unknown values fail closed).
/// 4. Persisted `desk_mode` from `citilap_desk_config.json`.
/// 5. Binary default: `citilap-desk` defaults to `Client`, `ctdozlite` defaults to `Host`.
pub fn resolve_desk_runtime_mode(
    args: &[String],
    env_mode: Option<&str>,
    managed_uin_present: bool,
    persisted_mode: Option<DeskRuntimeMode>,
    binary_name: Option<&str>,
) -> Result<DeskRuntimeMode, String> {
    let mut cli_client = false;
    let mut cli_host = false;
    let mut idx = 0usize;
    while idx < args.len() {
        let arg = args[idx].as_str();
        if arg == "--client" {
            cli_client = true;
        } else if arg == "--host" {
            cli_host = true;
        } else if arg == "--mode" {
            let Some(val) = args.get(idx + 1) else {
                return Err("Thiếu giá trị cho --mode (chỉ chấp nhận 'client' hoặc 'host').".to_string());
            };
            match DeskRuntimeMode::parse_str(val) {
                Some(DeskRuntimeMode::Client) => cli_client = true,
                Some(DeskRuntimeMode::Host) => cli_host = true,
                None => {
                    return Err(format!(
                        "Giá trị --mode '{val}' không hợp lệ (chỉ chấp nhận 'client' hoặc 'host')."
                    ));
                }
            }
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--mode=") {
            match DeskRuntimeMode::parse_str(val) {
                Some(DeskRuntimeMode::Client) => cli_client = true,
                Some(DeskRuntimeMode::Host) => cli_host = true,
                None => {
                    return Err(format!(
                        "Giá trị --mode='{val}' không hợp lệ (chỉ chấp nhận 'client' hoặc 'host')."
                    ));
                }
            }
        }
        idx += 1;
    }

    if cli_client && cli_host {
        return Err("Không thể truyền đồng thời chế độ Client và Host.".to_string());
    }

    let has_host_only_cli = args.iter().any(|a| {
        a == "--api-port"
            || a.starts_with("--api-port=")
            || a == "--api-only"
            || a == "--qr"
            || a == "--tui"
            || a == "--mcp"
            || a == "--agent"
            || a == "--tg-bridge"
            || a == "--phone"
            || a.starts_with("--phone=")
            || a == "--logout"
    });
    let has_host_only_source = has_host_only_cli || managed_uin_present;

    if cli_client {
        if has_host_only_source {
            return Err(
                "Chế độ Client không cho phép cờ hoặc biến môi trường dành riêng cho Host (--api-port, --api-only, --qr, --tui, --mcp, --agent, --tg-bridge, --phone, --logout, CTDOZLITE_MANAGED_UIN)."
                    .to_string(),
            );
        }
        return Ok(DeskRuntimeMode::Client);
    }
    if cli_host {
        return Ok(DeskRuntimeMode::Host);
    }
    if has_host_only_source {
        return Ok(DeskRuntimeMode::Host);
    }
    if let Some(raw_env) = env_mode {
        let trimmed = raw_env.trim();
        if !trimmed.is_empty() {
            return DeskRuntimeMode::parse_str(trimmed).ok_or_else(|| {
                format!(
                    "Giá trị CITILAP_DESK_MODE='{trimmed}' không hợp lệ (chỉ chấp nhận 'client' hoặc 'host')."
                )
            });
        }
    }
    if let Some(mode) = persisted_mode {
        return Ok(mode);
    }
    let is_client_binary = binary_name
        .and_then(|raw| std::path::Path::new(raw).file_stem())
        .and_then(|s| s.to_str())
        .map(|stem| {
            let lower = stem.to_ascii_lowercase();
            lower.contains("citilap-desk") || lower.contains("citilap_desk")
        })
        .unwrap_or(false);
    if is_client_binary {
        Ok(DeskRuntimeMode::Client)
    } else {
        Ok(DeskRuntimeMode::Host)
    }
}

/// Read persisted `desk_mode` from `citilap_desk_config.json` without touching Zalo session files.
pub fn load_persisted_desk_mode() -> Option<DeskRuntimeMode> {
    let path = desk_config_file_path()?;
    let bytes = std::fs::read(path).ok()?;
    let saved: DeskPersistedSettings =
        serde_json::from_slice(&zeroize::Zeroizing::new(bytes)).ok()?;
    saved.desk_mode
}

pub fn default_bridge_url_hint(mode: DeskRuntimeMode) -> &'static str {
    match mode {
        DeskRuntimeMode::Client => CLIENT_BRIDGE_URL_HINT,
        DeskRuntimeMode::Host => DEFAULT_BRIDGE_URL,
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeskPersistedSettings {
    pub base_url: String,
    /// Legacy input only.
    #[serde(skip_serializing)]
    pub api_token: String,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "protected_field")]
    pub api_token_protected: Option<String>,
    pub sender_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk_mode: Option<DeskRuntimeMode>,
}

fn protected_field<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

fn desk_config_file_path() -> Option<PathBuf> {
    const FILE: &str = "citilap_desk_config.json";
    let explicit = std::env::args().any(|a| a == "--data-dir" || a.starts_with("--data-dir="));
    if explicit {
        Some(std::env::current_dir().ok()?.join(FILE))
    } else {
        Some(std::env::current_exe().ok()?.with_file_name(FILE))
    }
}

fn protect_desk_api_token(token: &str, origin: &str) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let payload = zeroize::Zeroizing::new(serde_json::to_vec(&(origin, token)).ok()?);
    String::from_utf8(crate::session_vault::seal_session_json(&payload).ok()?).ok()
}

fn unprotect_desk_api_token(raw: &str, origin: &str) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let opened = crate::session_vault::open_session_json(raw).ok()?;
    if opened.was_legacy_plaintext {
        return None;
    }
    let (bound_origin, token): (String, String) =
        serde_json::from_str(opened.plaintext.as_str()).ok()?;
    (bound_origin == origin && !token.trim().is_empty()).then_some(token)
}

pub struct LoadedDeskSettings {
    pub path: Option<PathBuf>,
    pub cfg: BridgeConfig,
    pub sender_name: String,
    pub token_from_ambient: bool,
    pub preserve_file: bool,
    pub error: Option<&'static str>,
    pub desk_mode: Option<DeskRuntimeMode>,
    pub has_explicit_base_url: bool,
}

pub fn load_persisted_desk_settings_from_path(
    target: &Path,
    env_url: &str,
    env_token: &str,
) -> LoadedDeskSettings {
    let mut error = None;
    let saved = match std::fs::read(target) {
        Ok(bytes) => serde_json::from_slice(&zeroize::Zeroizing::new(bytes)).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(DeskPersistedSettings::default()),
        Err(_) => None,
    }
    .unwrap_or_else(|| {
        error = Some("Không đọc được cấu hình Desk. Hãy kiểm tra tệp trước khi lưu.");
        DeskPersistedSettings::default()
    });
    let had_token = saved.api_token_protected.is_some() || !saved.api_token.trim().is_empty();
    let env_url = env_url.trim();
    let has_explicit_base_url = !env_url.is_empty() || !saved.base_url.trim().is_empty();
    let base_url = [env_url, saved.base_url.trim()]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or(DEFAULT_BRIDGE_URL)
        .trim_end_matches('/')
        .to_string();
    let mut cfg = BridgeConfig {
        base_url,
        api_token: String::new(),
    };
    let mut token_from_ambient = false;
    if let Some(origin) = normalized_bridge_origin(&cfg.base_url) {
        if !env_token.trim().is_empty() && (!env_url.is_empty() || origin == DEFAULT_BRIDGE_URL) {
            cfg.api_token = env_token.trim().to_string();
            token_from_ambient = true;
        } else if normalized_bridge_origin(&saved.base_url).as_deref() == Some(origin.as_str()) {
            cfg.api_token = match saved.api_token_protected {
                Some(raw) => unprotect_desk_api_token(&raw, &origin).unwrap_or_else(|| {
                    error = Some("Không mở được token đã lưu. Hãy nhập lại token hoặc dùng đúng tài khoản Windows.");
                    String::new()
                }),
                None => saved.api_token.trim().to_string(),
            };
        }
    } else {
        error = Some(unsafe_bridge_url_vietnamese_error());
    }
    LoadedDeskSettings {
        path: Some(target.to_owned()),
        preserve_file: error.is_some()
            || (had_token && (!cfg!(windows) || token_from_ambient || cfg.api_token.is_empty())),
        cfg,
        sender_name: normalize_sender_name(&saved.sender_name),
        token_from_ambient,
        error,
        desk_mode: saved.desk_mode,
        has_explicit_base_url,
    }
}

pub fn load_persisted_desk_settings_with_source() -> LoadedDeskSettings {
    let Some(path) = desk_config_file_path() else {
        return LoadedDeskSettings {
            preserve_file: true,
            error: Some("Không xác định được nơi lưu cấu hình Desk."),
            ..Default::default()
        };
    };
    load_persisted_desk_settings_from_path(
        &path,
        &std::env::var("CITILAP_BRIDGE_URL").unwrap_or_default(),
        &zeroize::Zeroizing::new(std::env::var("CITILAP_BRIDGE_TOKEN").unwrap_or_default()),
    )
}

pub fn load_persisted_desk_settings() -> (BridgeConfig, String) {
    let loaded = load_persisted_desk_settings_with_source();
    (loaded.cfg, loaded.sender_name)
}

pub fn save_persisted_desk_settings_to_path(
    target: &Path,
    cfg: &BridgeConfig,
    sender_name: &str,
    persist_api_token: bool,
) -> Result<(), &'static str> {
    const SAVE_ERROR: &str = "Không lưu được cấu hình Desk. Cấu hình cũ vẫn được giữ nguyên.";
    let base_url = validate_bridge_base_url(&cfg.base_url)
        .map_err(|_| unsafe_bridge_url_vietnamese_error())?;
    let token = cfg.api_token.trim();
    let api_token_protected = if persist_api_token && !token.is_empty() {
        let origin = normalized_bridge_origin(&base_url)
            .ok_or_else(unsafe_bridge_url_vietnamese_error)?;
        Some(protect_desk_api_token(token, &origin).ok_or(
            "Không thể bảo vệ token. Bỏ chọn ghi nhớ để chỉ dùng token trong phiên này.",
        )?)
    } else {
        None
    };
    let existing_desk_mode = std::fs::read(target)
        .ok()
        .and_then(|b| serde_json::from_slice::<DeskPersistedSettings>(&zeroize::Zeroizing::new(b)).ok())
        .and_then(|s| s.desk_mode);
    let payload = DeskPersistedSettings {
        base_url,
        api_token_protected,
        sender_name: normalize_sender_name(sender_name),
        desk_mode: existing_desk_mode,
        ..Default::default()
    };
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|_| SAVE_ERROR)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|_| SAVE_ERROR)?;
    }
    crate::data_dir::write_private_atomic(target, &bytes).map_err(|_| SAVE_ERROR)
}

#[derive(Clone)]
pub struct BridgeConfig {
    pub base_url: String,
    pub api_token: String,
}

impl std::fmt::Debug for BridgeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BridgeConfig").finish_non_exhaustive()
    }
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BRIDGE_URL.to_string(),
            api_token: String::new(),
        }
    }
}

impl Default for LoadedDeskSettings {
    fn default() -> Self {
        Self {
            path: None,
            cfg: BridgeConfig::default(),
            sender_name: "Sale".to_string(),
            token_from_ambient: false,
            preserve_file: false,
            error: None,
            desk_mode: None,
            has_explicit_base_url: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskTag {
    pub key: String,
    pub label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub color: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskQuickReply {
    pub id: String,
    pub shortcut: String,
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub category: String,
    pub body_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskAccount {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stop_flag: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskConnectionInfo {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connector_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub label: String,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub perm_level: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub enabled: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSseMetrics {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub active_subscribers: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub active_realtime_subscribers: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reconnect_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub resync_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub overflow_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskQueueMetrics {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub depth: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pending_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub leased_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sending_count: usize,
    #[serde(default)]
    pub oldest_queue_age_seconds: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub uncertain_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quarantined_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unattributed_queue_depth: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unattributed_uncertain_count: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskDeliveryReceipts {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub window_hours: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub queued: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sending: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sent: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub failed: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub uncertain: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sent_with_receipt: usize,
    #[serde(default)]
    pub receipt_rate: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskProviderHealth {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections_total: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections_enabled: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections_ok: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections_writable: usize,
    #[serde(default)]
    pub max_sync_lag_seconds: Option<i64>,
    #[serde(default)]
    pub p50_ms: Option<i64>,
    #[serde(default)]
    pub p95_ms: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub queue_depth: usize,
    #[serde(default)]
    pub oldest_queue_age_seconds: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub uncertain_count: usize,
    #[serde(default)]
    pub receipt_rate: Option<f64>,
    #[serde(default)]
    pub dedup_rate: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskConnectionHealth {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub perm_level: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub effective_writable: bool,
    #[serde(default)]
    pub last_success_at: Option<String>,
    #[serde(default)]
    pub sync_lag_seconds: Option<i64>,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub last_error_code: Option<String>,
    #[serde(default)]
    pub p50_ms: Option<i64>,
    #[serde(default)]
    pub p95_ms: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub queue_depth: usize,
    #[serde(default)]
    pub oldest_queue_age_seconds: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub uncertain_count: usize,
    #[serde(default)]
    pub receipt_rate: Option<f64>,
    #[serde(default)]
    pub dedup_rate: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskHealthResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub generated_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stop_all: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub latest_seq: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sse: DeskSseMetrics,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub queue: DeskQueueMetrics,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_receipts: DeskDeliveryReceipts,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub providers: Vec<DeskProviderHealth>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections: Vec<DeskConnectionHealth>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskMediaEndpoints {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub upload_image: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub upload_file: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub asset_bytes: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub inbound_bytes: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub legacy_file: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskCurrentUser {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub user_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub username: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub role: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_master_token: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub availability_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub allowed_account_ids: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_scope_mode: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub permissions: HashMap<String, bool>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub policy_version: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub grants_fingerprint: String,
}

impl DeskCurrentUser {
    pub fn permits_host_call(&self, conv: &DeskThread) -> bool {
        if self.is_master_token {
            return true;
        }
        // A managed user's right to send a message never grants access
        // to the Host's native call device by itself.
        !is_native_zalo_conv_id(&conv.id)
            && conv.capabilities.call
            && !conv.account_id.trim().is_empty()
            && self.permissions.get("view") == Some(&true)
            && self.permissions.get("send") == Some(&true)
            && match self.account_scope_mode.as_str() {
                "EXPLICIT" => self.allowed_account_ids.contains(&conv.account_id),
                "LEGACY_UNRESTRICTED" => true,
                _ => false,
            }
    }

    pub fn permits_ai_visibility_for_account(&self, account_id: &str) -> bool {
        let aid = account_id.trim();
        if aid.is_empty() {
            return false;
        }
        if self.is_master_token {
            return true;
        }
        let has_view = self.permissions.get("view") == Some(&true);
        let has_ai_or_admin = self.permissions.get("ai") == Some(&true)
            || self.permissions.get("admin") == Some(&true);
        if !has_view || !has_ai_or_admin {
            return false;
        }
        self.account_scope_mode == "EXPLICIT" && self.allowed_account_ids.iter().any(|x| x == aid)
    }

    pub fn has_permission(&self, perm: &str) -> bool {
        if self.is_master_token {
            return true;
        }
        if self.permissions.is_empty() {
            return !matches!(perm, "admin" | "export");
        }
        self.permissions.get(perm).copied().unwrap_or(false)
    }

    pub fn effective_grants_fingerprint(&self) -> String {
        let provided = self.grants_fingerprint.trim();
        if !provided.is_empty() {
            return provided.to_string();
        }
        let mut sorted_accounts: Vec<&str> = self
            .allowed_account_ids
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        sorted_accounts.sort_unstable();
        sorted_accounts.dedup();
        let mut sorted_perms: Vec<(&str, bool)> = self
            .permissions
            .iter()
            .map(|(k, v)| (k.as_str(), *v))
            .collect();
        sorted_perms.sort_by_key(|(k, _)| *k);
        let mut hasher = Sha256::new();
        hasher.update(self.user_id.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(self.role.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(self.account_scope_mode.trim().as_bytes());
        hasher.update(b"\n");
        for acc in sorted_accounts {
            hasher.update(acc.as_bytes());
            hasher.update(b",");
        }
        hasher.update(b"\n");
        for (k, v) in sorted_perms {
            hasher.update(k.as_bytes());
            hasher.update(if v { b"=1;" } else { b"=0;" });
        }
        hasher.update(b"\n");
        hasher.update(self.policy_version.to_string().as_bytes());
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(32);
        for b in digest.iter().take(16) {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskCacheScope {
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub grants_fingerprint: String,
}

impl DeskCacheScope {
    pub fn from_bootstrap(base_url: &str, boot: &DeskBootstrap) -> Option<Self> {
        let user = boot.current_user.as_ref()?;
        let mut scope = Self::from_validated(base_url, user)?;
        if !boot.cache_session.is_empty() {
            scope.grants_fingerprint = format!("{}:{}", scope.grants_fingerprint, boot.cache_session);
        }
        Some(scope)
    }

    pub fn from_validated(base_url: &str, user: &DeskCurrentUser) -> Option<Self> {
        let origin = normalized_bridge_origin(base_url)?;
        let uid = user.user_id.trim();
        if uid.is_empty() {
            return None;
        }
        let fp = user.effective_grants_fingerprint();
        if fp.trim().is_empty() {
            return None;
        }
        Some(Self {
            origin,
            user_id: uid.to_string(),
            grants_fingerprint: fp,
        })
    }

    pub fn scope_dir_key(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.origin.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(self.user_id.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(self.grants_fingerprint.trim().as_bytes());
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskPresenceEntry {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub user_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskAssignmentInfo {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned_user_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned_display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assignment_reason: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_reason: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_night_shift_queued: bool,
}

pub fn format_colleague_typing_banner(
    entries: &[DeskPresenceEntry],
    self_user_id: &str,
) -> Option<String> {
    let names: Vec<&str> = entries
        .iter()
        .filter(|e| e.state == "typing" && (self_user_id.is_empty() || e.user_id != self_user_id))
        .map(|e| e.display_name.trim())
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(format!("Đồng nghiệp {} đang gõ...", names.join(", ")))
    }
}

pub fn check_colleague_composer_soft_lock(
    conv: &DeskThread,
    self_user: Option<&DeskCurrentUser>,
) -> Option<String> {
    let user = self_user?;
    let self_uid = user.user_id.trim();
    if self_uid.is_empty() || user.is_master_token {
        return None;
    }
    let typing_names: Vec<&str> = conv
        .presence
        .iter()
        .filter(|e| e.state == "typing" && e.user_id.trim() != self_uid)
        .map(|e| e.display_name.trim())
        .filter(|n| !n.is_empty())
        .collect();
    if !typing_names.is_empty() {
        return Some(format!(
            "Đồng nghiệp {} đang gõ — bấm Tiếp quản để mở khóa gửi.",
            typing_names.join(", ")
        ));
    }
    if user.role == "SALE" && conv.handoff_state == "HUMAN_ACTIVE" {
        if let Some(asgn) = conv.assignment.as_ref() {
            let owner_uid = asgn.assigned_user_id.trim();
            if !owner_uid.is_empty() && owner_uid != self_uid {
                let owner_name = if asgn.assigned_display_name.trim().is_empty() {
                    owner_uid
                } else {
                    asgn.assigned_display_name.trim()
                };
                return Some(format!(
                    "Hội thoại đang do {} phụ trách — bấm Tiếp quản để gửi.",
                    owner_name
                ));
            }
        }
    }
    None
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskBootstrap {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub cache_session: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default)]
    pub current_user: Option<DeskCurrentUser>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub host_authorized: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub server_role: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stop_all: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub latest_seq: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub latest_cursor: i64,
    #[serde(default)]
    pub min_available_cursor: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pruned_through_cursor: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sync_retention_limit: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub media_endpoints: DeskMediaEndpoints,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub accounts: Vec<DeskAccount>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections: Vec<DeskConnectionInfo>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub preset_tags: Vec<DeskTag>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quick_replies: Vec<DeskQuickReply>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assignable_users: Vec<DeskAssignableUser>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub saved_views: Vec<DeskSavedView>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskFilterCounts {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub all: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mine: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unassigned: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unread: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub waiting_sale: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub overdue: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ai: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub failed: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub needs_reconciliation: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskAssignableUser {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub username: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub role: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub availability_status: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskSavedViewFilters {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub bucket: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub who: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub outcome: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tag: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unread_only: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub q: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskSavedView {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub user_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub server_origin: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default)]
    pub filters: DeskSavedViewFilters,
}

#[derive(Debug, Clone, Default)]
pub struct DeskSavedViewsCache {
    scope: Option<DeskCacheScope>,
    views: Vec<DeskSavedView>,
}

impl DeskSavedViewsCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn scope(&self) -> Option<&DeskCacheScope> {
        self.scope.as_ref()
    }

    pub fn views(&self) -> &[DeskSavedView] {
        &self.views
    }

    /// Update saved views only for the active validated `(server_origin, user_id, grants)` scope.
    /// Clears any previously cached views if the scope changed.
    pub fn set_for_scope(&mut self, scope: DeskCacheScope, views: Vec<DeskSavedView>) {
        if self.scope.as_ref() != Some(&scope) {
            self.views.clear();
        }
        self.scope = Some(scope);
        self.views = views;
    }

    /// Clear cached saved views immediately if the user/origin changed.
    pub fn reconcile_scope(&mut self, next_scope: Option<&DeskCacheScope>) -> bool {
        if self.scope.as_ref() != next_scope {
            self.views.clear();
            self.scope = next_scope.cloned();
            return true;
        }
        false
    }

    /// Clear all saved views immediately on revoke, logout, or origin change.
    pub fn clear(&mut self) {
        self.scope = None;
        self.views.clear();
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskBulkAssignItem {
    pub conversation_id: String,
    pub expected_handoff_version: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskBulkAssignConflict {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reason: String,
    #[serde(default)]
    pub expected_version: Option<i64>,
    #[serde(default)]
    pub current_version: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub current_assignee: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskBulkAssignAssigned {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_version: i64,
    #[serde(default)]
    pub assignment: Option<DeskAssignmentInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskBulkAssignResult {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub partial: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conflict_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned: Vec<DeskBulkAssignAssigned>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conflicts: Vec<DeskBulkAssignConflict>,
    #[serde(default)]
    pub sync_cursor: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskWhoCounts {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub you: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ai: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub owner: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub log: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub all: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unread: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskCapabilities {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub send_text: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub send_media: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub send_image: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub send_file: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub approve_draft: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub private_reply: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub spec_card: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quote: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub read_receipt: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reaction: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub call: bool,
}

impl DeskCapabilities {
    pub fn supports_image(&self) -> bool {
        self.send_image || self.send_media
    }

    pub fn supports_file(&self) -> bool {
        self.send_file
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskUnresolvedSendTask {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub task_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub origin: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at_vn: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub error_message: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_provider_receipt: bool,
    #[serde(default)]
    pub lease_generation: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct DeskSourceRefs {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider: String,
    #[serde(default)]
    pub connection_id: Option<String>,
    #[serde(default)]
    pub connection_label: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub external_thread_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub native_thread_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub thread_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_label: String,
    #[serde(default)]
    pub verified_uin: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub verified: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub badge_text: String,
}

/// Format a clear verified source badge for display near the Desk composer send button.
/// Returns `(vietnamese_badge_text, is_verified)`. Never fabricates an unverified UIN.
pub fn format_verified_source_badge(conv: &DeskThread) -> (String, bool) {
    let refs = &conv.source_refs;
    let verified = refs.verified && conv.send_block_reason.trim().is_empty();
    let ch = if !refs.channel_label.trim().is_empty() {
        refs.channel_label.trim()
    } else if !conv.channel_short.trim().is_empty() {
        conv.channel_short.trim()
    } else {
        conv.channel_type.trim()
    };
    let nick = refs
        .connection_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let a = refs.account_name.trim();
            if a.is_empty() {
                None
            } else {
                Some(a)
            }
        })
        .or_else(|| {
            let a = conv.account_name.trim();
            if a.is_empty() {
                None
            } else {
                Some(a)
            }
        })
        .unwrap_or(conv.account_id.trim());
    let uin = if verified {
        refs.verified_uin
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let label = if !refs.badge_text.trim().is_empty() && verified {
        refs.badge_text.trim().to_string()
    } else if let Some(u) = uin {
        format!("{ch} · {nick} · UIN {u}")
    } else if !ch.is_empty() && !nick.is_empty() {
        format!("{ch} · {nick}")
    } else if !nick.is_empty() {
        nick.to_string()
    } else {
        "Nguồn chưa xác định".to_string()
    };
    if verified {
        (format!("Gửi bằng: {label}"), true)
    } else {
        (format!("Nguồn chưa xác minh: {label}"), false)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DeskThread {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub crm_alias: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub external_thread_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_short: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_pancake: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_kind: String,
    #[serde(default)]
    pub member_count: Option<u64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_label: String,
    #[serde(default)]
    pub handoff_version: Option<i64>,
    #[serde(default)]
    pub context_version: Option<i64>,
    #[serde(default)]
    pub unread_version: Option<String>,
    #[serde(default)]
    pub last_message_id: Option<String>,
    #[serde(default)]
    pub latest_comment_id: Option<String>,
    #[serde(default)]
    pub stop_all: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_unresolved_send: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub previous_send_uncertain: bool,
    #[serde(default)]
    pub unresolved_send_task: Option<DeskUnresolvedSendTask>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unresolved_send_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub send_block_reason: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_refs: DeskSourceRefs,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub capabilities: DeskCapabilities,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub lead_outcome: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub order_code: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_message_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_sender_origin: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_sender_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_message_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_message_ts_ms: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_pinned: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_unread: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub marked_unread_manually: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unread_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ai_draft_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub who: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tags: Vec<DeskTag>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub avatar_url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub presence: Vec<DeskPresenceEntry>,
    #[serde(default)]
    pub assignment: Option<DeskAssignmentInfo>,
    #[serde(skip)]
    pub native_zalo_uin: String,
    #[serde(skip)]
    pub native_zalo_thread_id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskEnsureZaloThreadResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, alias = "thread")]
    pub conversation: DeskThread,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub sync_cursor: Option<i64>,
    #[serde(default)]
    pub latest_cursor: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_updates: HashMap<String, DeskDeliveryUpdate>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub messages: Vec<DeskMessage>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tags: Vec<DeskTag>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub notes: Vec<DeskNote>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskThreadsResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub sync_cursor: Option<i64>,
    #[serde(default)]
    pub stop_all: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub who_counts: DeskWhoCounts,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub filter_counts: DeskFilterCounts,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_counts: HashMap<String, usize>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_counts: HashMap<String, usize>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub threads: Vec<DeskThread>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskDeliveryUpdate {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskAttachment {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub desk_url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub thumb_url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub asset_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub remote_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mime_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub size_bytes: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sha256: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub width: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub height: u32,
    #[serde(default)]
    pub album_index: Option<i32>,
}

impl DeskAttachment {
    pub fn preferred_fetch_url(&self) -> &str {
        let desk = self.desk_url.trim();
        if !desk.is_empty() {
            desk
        } else {
            self.url.trim()
        }
    }

    pub fn preferred_thumb_url(&self) -> &str {
        let thumb = self.thumb_url.trim();
        if !thumb.is_empty() {
            thumb
        } else {
            self.preferred_fetch_url()
        }
    }

    pub fn merge_key(&self) -> Option<String> {
        for (prefix, raw) in [
            ("asset_id", self.asset_id.as_str()),
            ("id", self.id.as_str()),
            ("remote_id", self.remote_id.as_str()),
            ("desk_url", self.desk_url.as_str()),
            ("url", self.url.as_str()),
        ] {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return Some(format!("{prefix}:{trimmed}"));
            }
        }
        None
    }

    pub fn is_image(&self) -> bool {
        let kind_u = self.kind.trim().to_ascii_uppercase();
        if matches!(kind_u.as_str(), "IMAGE" | "PHOTO" | "IMAGE_LIST" | "STICKER") {
            return true;
        }
        if matches!(kind_u.as_str(), "FILE" | "AUDIO" | "VIDEO" | "CALL") {
            return false;
        }
        self.mime_type
            .trim()
            .to_ascii_lowercase()
            .starts_with("image/")
    }

    pub fn is_file(&self) -> bool {
        let kind_u = self.kind.trim().to_ascii_uppercase();
        if kind_u == "FILE" {
            return true;
        }
        if !kind_u.is_empty() {
            return false;
        }
        let mime_l = self.mime_type.trim().to_ascii_lowercase();
        !mime_l.is_empty()
            && !mime_l.starts_with("image/")
            && !mime_l.starts_with("audio/")
            && !mime_l.starts_with("video/")
    }

    fn matches_url(&self, raw_url: &str) -> bool {
        let needle = raw_url.trim();
        !needle.is_empty()
            && (self.desk_url.trim() == needle || self.url.trim() == needle)
    }

    pub fn display_name(&self) -> &str {
        let fname = self.file_name.trim();
        if !fname.is_empty() {
            return fname;
        }
        self.title.trim()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskCallMetadata {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default)]
    pub duration_seconds: Option<u64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub direction: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub call_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub call_id: String,
    #[serde(default)]
    pub started_at_ms: Option<i64>,
    #[serde(default)]
    pub ended_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskMessageReaction {
    #[serde(
        default,
        alias = "emoji",
        alias = "reaction",
        deserialize_with = "deserialize_null_default"
    )]
    pub icon: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskMediaMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_layout: Option<crate::chat::MediaGroupLayout>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub thumbnail_url: String,
    #[serde(default)]
    pub duration_seconds: Option<u64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub album_count: Option<usize>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mime_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sticker_id: String,
}

impl DeskMediaMetadata {
    pub fn from_album(layout: Option<&crate::chat::MediaGroupLayout>) -> Option<Self> {
        let group = layout?;
        if group.id.is_empty() || group.id == "0" || group.id.len() > 128
            || !group.id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || !(2..=1000).contains(&group.total) || group.index >= group.total {
            return None;
        }
        Some(Self { album_layout: Some(group.clone()), ..Default::default() })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskMessageMention {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pos: usize,
    #[serde(default, alias = "length", deserialize_with = "deserialize_null_default")]
    pub len: usize,
    #[serde(
        default,
        alias = "uid",
        alias = "id",
        deserialize_with = "deserialize_null_default"
    )]
    pub user_id: String,
    #[serde(
        default,
        alias = "display_name",
        alias = "text",
        deserialize_with = "deserialize_null_default"
    )]
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskQuotePreview {
    pub target_idx: Option<usize>,
    pub target_msg_id: Option<String>,
    pub target_ref: Option<serde_json::Value>,
    pub sender_name: String,
    pub snippet: String,
    pub content_kind: String,
    pub thumbnail_url: Option<String>,
    pub preview_only: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DeskMessage {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_avatar_url: String,
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub external_msg_id: String,
    #[serde(
        default,
        alias = "client_msg_id",
        deserialize_with = "deserialize_null_default"
    )]
    pub cli_msg_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub client_request_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub can_quote: bool,
    #[serde(default)]
    pub can_forward_text: bool,
    #[serde(default)]
    pub can_react: bool,
    #[serde(default)]
    pub reaction_action: Option<ReactionReceipt>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_origin: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sender_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub content_kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub content_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub caption_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub media_urls: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub attachments: Vec<DeskAttachment>,
    #[serde(default)]
    pub call_metadata: Option<DeskCallMetadata>,
    #[serde(default)]
    pub media_metadata: Option<DeskMediaMetadata>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at_vn: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at_ms: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_error: String,
    #[serde(default)]
    pub reply_to: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reactions: Vec<DeskMessageReaction>,
    #[serde(
        default,
        alias = "recalled",
        deserialize_with = "deserialize_null_default"
    )]
    pub is_recalled: bool,
    #[serde(
        default,
        alias = "edited",
        deserialize_with = "deserialize_null_default"
    )]
    pub is_edited: bool,
    #[serde(
        default,
        alias = "pinned",
        deserialize_with = "deserialize_null_default"
    )]
    pub is_pinned: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mentions: Vec<DeskMessageMention>,
}

impl DeskMessage {
    pub fn resolved_media_urls(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut represented: HashSet<String> = HashSet::new();
        for att in &self.attachments {
            let pref = att.preferred_fetch_url();
            if !pref.is_empty() && !out.iter().any(|u: &String| u == pref) {
                out.push(pref.to_string());
            }
            if !att.url.trim().is_empty() {
                represented.insert(att.url.trim().to_string());
            }
            if !att.desk_url.trim().is_empty() {
                represented.insert(att.desk_url.trim().to_string());
            }
        }
        for raw in &self.media_urls {
            let clean = raw.trim();
            if !clean.is_empty()
                && !represented.contains(clean)
                && !out.iter().any(|u| u == clean)
            {
                out.push(clean.to_string());
            }
        }
        out
    }

    pub fn resolved_image_urls(&self) -> Vec<String> {
        if self.attachments.is_empty() {
            return self.media_urls.clone();
        }
        let kind_is_img = matches!(
            self.content_kind.trim().to_ascii_uppercase().as_str(),
            "IMAGE" | "IMAGE_LIST" | "PHOTO" | "STICKER"
        );
        let mut out = Vec::new();
        for att in &self.attachments {
            let is_img = att.is_image()
                || (kind_is_img && att.kind.trim().is_empty() && att.mime_type.trim().is_empty());
            if !is_img {
                continue;
            }
            let pref = att.preferred_fetch_url();
            if !pref.is_empty() && !out.iter().any(|u: &String| u == pref) {
                out.push(pref.to_string());
            }
        }
        out
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskNote {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub author: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub note_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at_vn: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskRequestReceipt {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub client_request_id: String,
    #[serde(default)]
    pub created_task_id: Option<String>,
    #[serde(default)]
    pub message_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_error: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCustomer360Budget {
    #[serde(default)]
    pub target_vnd: Option<i64>,
    #[serde(default)]
    pub ceiling_vnd: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub display: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCustomer360Owner {
    #[serde(default)]
    pub assigned_user_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned_display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assignment_reason: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCustomer360LinkedConv {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_short: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_badge: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub external_thread_id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCustomer360LinkedOrder {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub updated_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub channel_short: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub order_code: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stage_key: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskIdentityLink {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub target_conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_customer_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_channel_short: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_channel_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub peer_account_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub method: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCustomer360 {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_combined: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub verified_link_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub proposed_link_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub rejected_link_count: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub phone_masked: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub phones: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub current_needs: Vec<String>,
    #[serde(default)]
    pub budget: Option<DeskCustomer360Budget>,
    #[serde(default)]
    pub owner: Option<DeskCustomer360Owner>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub linked_conversations: Vec<DeskCustomer360LinkedConv>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub linked_orders: Vec<DeskCustomer360LinkedOrder>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub links: Vec<DeskIdentityLink>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub projection_fingerprint: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskThreadDetailResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delta: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub latest_cursor: Option<String>,
    #[serde(default)]
    pub sync_cursor: Option<i64>,
    #[serde(default)]
    pub request_receipt: Option<DeskRequestReceipt>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_updates: HashMap<String, DeskDeliveryUpdate>,
    #[serde(default)]
    pub conversation: DeskThread,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tags: Vec<DeskTag>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub notes: Vec<DeskNote>,
    #[serde(default)]
    pub customer_360: Option<DeskCustomer360>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub messages: Vec<DeskMessage>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCatalogItem {
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub model_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub price_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub price_display: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub specs_summary: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub warranty_note: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub battery_test: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub image_urls: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub item_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub snapshot_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub spec_card_url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesCompareItem {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub model_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub price_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub specs_summary: String,
    #[serde(default)]
    pub battery_test: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub item_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub image_urls: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesCompareResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default)]
    pub item_a: DeskSalesCompareItem,
    #[serde(default)]
    pub item_b: DeskSalesCompareItem,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub price_diff_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub cheaper_sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub copy_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub snapshot_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesInstallmentPlan {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub months: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub monthly_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_payable_vnd: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesInstallmentResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub model_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub price_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub down_payment_pct: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub down_payment_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub principal_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub monthly_fee_rate: f64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub plans: Vec<DeskSalesInstallmentPlan>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub copy_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub item_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub snapshot_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskOrderInstallmentSummary {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub down_payment_pct: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub down_payment_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub principal_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub months: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub monthly_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_payable_vnd: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesOrderDraft {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub customer_phone: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub model_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub specs_summary: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quoted_price_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quoted_price_display: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub catalog_snapshot_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub catalog_item_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quantity: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_display: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub deposit_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub remaining_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub payment_method: String,
    #[serde(default)]
    pub installment_down_payment_pct: Option<i64>,
    #[serde(default)]
    pub installment_months: Option<i64>,
    #[serde(default)]
    pub installment_plan: Option<DeskOrderInstallmentSummary>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_mode: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_address: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub note: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub remote_sync_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub remote_confirmed: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub live_quote_status: String,
    #[serde(default)]
    pub live_price_vnd: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub requires_reconfirmation: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub confirmed_by_display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub confirmed_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskVerifiedWarrantyRecord {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub record_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub order_code: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub deal_value_vnd: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub purchased_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub warranty_policy_summary: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub return_policy_summary: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub verified: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskPostPurchaseCareItem {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub order_code: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub milestone_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub due_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesAppointment {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub location: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub scheduled_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub purpose: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub purpose_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub note: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub internal_only: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: i64,
}

impl DeskSalesAppointment {
    pub fn parse_input(raw: &str) -> Option<String> {
        let raw = raw.trim();
        if chrono::DateTime::parse_from_rfc3339(raw).is_ok() {
            return Some(raw.to_owned());
        }
        let local = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
            .or_else(|_| chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S"))
            .ok()?;
        Some(format!("{}+07:00", local.format("%Y-%m-%dT%H:%M:%S")))
    }

    pub fn local_reminder(&self, now: i64) -> Option<String> {
        if !self.internal_only || self.status != "SCHEDULED" {
            return None;
        }
        let due = chrono::DateTime::parse_from_rfc3339(&self.scheduled_at).ok()?.timestamp();
        match due.saturating_sub(now) {
            1..=1800 => Some(format!("Còn {} phút", (due - now + 59) / 60)),
            -59..=0 => Some("Đến giờ hẹn".into()),
            -86400..=-60 => Some(format!("Quá hẹn {} phút", (now - due) / 60)),
            _ => None,
        }
    }

    pub fn vietnam_time(&self) -> String {
        chrono::DateTime::parse_from_rfc3339(&self.scheduled_at)
            .map(|t| t.with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).unwrap())
                .format("%d/%m/%Y %H:%M (VN)").to_string())
            .unwrap_or_else(|_| "Giờ hẹn không hợp lệ".into())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskAiBlockedReason {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub code: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskAiAutonomyVisibility {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub visible: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub read_only: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub approval_route_exposed: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub effective_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub effective_status_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub autonomy_level: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_messenger_mode: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_stop_flag: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub handoff_version: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stop_all: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_identity_verified: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_writable: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider_config_status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider_operational_verified: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub provider_available: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pending_decisions_count: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pending_conversation_decisions_count: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub blocked_reasons: Vec<DeskAiBlockedReason>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unsupported_note: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskSalesContextResponse {
    #[serde(default)]
    pub can_manage_appointments: Option<bool>,
    #[serde(default)]
    pub ai_autonomy: Option<DeskAiAutonomyVisibility>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assignment_version: i64,
    #[serde(default)]
    pub assigned_user_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assigned_display_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stop_all: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub catalog_stale: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub catalog_snapshot_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub remote_order_connector: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub order_drafts: Vec<DeskSalesOrderDraft>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_verified_warranty_records: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub warranty_records: Vec<DeskVerifiedWarrantyRecord>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub post_purchase_care: Vec<DeskPostPurchaseCareItem>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub appointments: Vec<DeskSalesAppointment>,
}

#[derive(Debug, Clone, Default)]
pub struct DeskSalesErrorDetail {
    pub http_status: u16,
    pub code: String,
    pub message: String,
    pub requires_reconfirmation: bool,
    pub old_price_vnd: Option<i64>,
    pub current_price_vnd: Option<i64>,
    pub current_item_version: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DeskOrderDraftCreateRequest {
    pub idempotency_key: String,
    pub sku: String,
    pub quantity: i64,
    pub deposit_vnd: i64,
    pub payment_method: String,
    pub installment_down_payment_pct: Option<i64>,
    pub installment_months: Option<i64>,
    pub delivery_mode: String,
    pub delivery_address: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub note: String,
    pub expected_price_vnd: Option<i64>,
    pub expected_item_version: Option<String>,
    pub expected_account_id: Option<String>,
    pub expected_assignment_version: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct DeskOrderDraftUpdateRequest {
    pub expected_version: i64,
    pub sku: Option<String>,
    pub quantity: Option<i64>,
    pub deposit_vnd: Option<i64>,
    pub payment_method: Option<String>,
    pub installment_down_payment_pct: Option<i64>,
    pub installment_months: Option<i64>,
    pub delivery_mode: Option<String>,
    pub delivery_address: Option<String>,
    pub note: Option<String>,
    pub accept_updated_quote: bool,
    pub expected_price_vnd: Option<i64>,
    pub expected_account_id: Option<String>,
    pub expected_assignment_version: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct DeskOrderDraftConfirmRequest {
    pub confirm_explicit: bool,
    pub idempotency_key: String,
    pub expected_version: i64,
    pub expected_price_vnd: i64,
    pub expected_item_version: Option<String>,
    pub expected_account_id: Option<String>,
    pub expected_assignment_version: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct DeskAppointmentCreateRequest {
    pub scheduled_at: String,
    pub location: String,
    pub purpose: String,
    pub sku: Option<String>,
    pub note: String,
    pub expected_account_id: Option<String>,
    pub expected_assignment_version: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct DeskOrderDraftMutationWire {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    idempotent_replay: bool,
    #[serde(default)]
    draft: Option<DeskSalesOrderDraft>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct DeskAppointmentMutationWire {
    #[serde(default)]
    appointment: Option<DeskSalesAppointment>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskMediaFolder {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub slug: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskMediaAsset {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub folder_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sku: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub desk_url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub thumb_url: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mime_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub size_bytes: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sha256: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub width: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub height: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub deduplicated: bool,
}

impl DeskMediaAsset {
    pub fn preferred_fetch_url(&self) -> String {
        let desk = self.desk_url.trim();
        if !desk.is_empty() {
            return desk.to_string();
        }
        let u = self.url.trim();
        if !u.is_empty() {
            return u.to_string();
        }
        format!("/api/media/files/{}", self.id.trim())
    }

    pub fn is_file_asset(&self) -> bool {
        let kind_u = self.kind.trim().to_ascii_uppercase();
        if matches!(kind_u.as_str(), "FILE" | "AUDIO" | "VIDEO") {
            return true;
        }
        if kind_u == "IMAGE" {
            return false;
        }
        let mime_l = self.mime_type.trim().to_ascii_lowercase();
        !mime_l.is_empty() && !mime_l.starts_with("image/")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskMediaFoldersResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub folders: Vec<DeskMediaFolder>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskMediaAssetsResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub assets: Vec<DeskMediaAsset>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeskCatalogResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub catalog_stale: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub snapshot_version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub items: Vec<DeskCatalogItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeskZaloPushMessage {
    #[serde(rename = "mediaMetadata", alias = "media_metadata", default, skip_serializing_if = "Option::is_none")]
    pub media_metadata: Option<DeskMediaMetadata>,
    #[serde(rename = "senderAvatar", default, skip_serializing_if = "Option::is_none")]
    pub sender_avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<serde_json::Value>,
    #[serde(rename = "threadId")]
    pub thread_id: String,
    #[serde(rename = "threadName", default, skip_serializing_if = "Option::is_none")]
    pub thread_name: Option<String>,
    #[serde(rename = "groupAvatar", default, skip_serializing_if = "Option::is_none")]
    pub group_avatar: Option<String>,
    #[serde(rename = "threadType", default)]
    pub thread_type: i32,
    #[serde(rename = "msgId")]
    pub msg_id: String,
    #[serde(
        rename = "cliMsgId",
        alias = "cli_msg_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cli_msg_id: Option<String>,
    #[serde(rename = "isSelf", default)]
    pub is_self: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<i64>,
    #[serde(rename = "senderId", default, skip_serializing_if = "Option::is_none")]
    pub sender_id: Option<String>,
    #[serde(rename = "senderName", default, skip_serializing_if = "Option::is_none")]
    pub sender_name: Option<String>,
    #[serde(rename = "msgType", default)]
    pub msg_type: String,
    #[serde(rename = "imageUrl", default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(rename = "replyToId", default, skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
    #[serde(
        rename = "replyToSender",
        alias = "reply_to_sender",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub reply_to_sender: Option<String>,
    #[serde(
        rename = "replyToText",
        alias = "reply_to_text",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub reply_to_text: Option<String>,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadQuery {
    pub refresh_window: usize,
    pub channel: String,
    pub peer: String,
    pub account_id: String,
    pub who: String,
    pub bucket: String,
    pub handoff: String,
    pub outcome: String,
    pub q: String,
    pub unread_only: bool,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskMessagesFetchMode {
    Initial,
    Older { before: String },
    Delta { after: String, overlap: usize },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskSyncEvent {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub cursor: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub event_type: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub conversation_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub account_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub entity_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at_ms: i64,
    #[serde(default)]
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DeskSyncResponse {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ok: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub after_cursor: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub next_cursor: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub latest_cursor: i64,
    #[serde(default)]
    pub min_available_cursor: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pruned_through_cursor: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub retention_limit: usize,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub filtered: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_more: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub resync_required: bool,
    #[serde(default)]
    pub resync_reason: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub events: Vec<DeskSyncEvent>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskSyncQuery {
    pub after_cursor: i64,
    pub limit: usize,
    pub conversation_id: String,
    pub account_id: String,
    pub event_types: Vec<String>,
}

pub fn build_sync_query_params(query: &DeskSyncQuery) -> Vec<(&'static str, String)> {
    let limit = if query.limit == 0 {
        200
    } else {
        query.limit.clamp(1, 500)
    };
    let mut params = vec![
        ("after_cursor", query.after_cursor.max(0).to_string()),
        ("limit", limit.to_string()),
    ];
    if !query.conversation_id.trim().is_empty() {
        params.push(("conversation_id", query.conversation_id.trim().to_string()));
    }
    if !query.account_id.trim().is_empty() {
        params.push(("account_id", query.account_id.trim().to_string()));
    }
    let clean_types: Vec<&str> = query
        .event_types
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !clean_types.is_empty() {
        params.push(("event_types", clean_types.join(",")));
    }
    params
}

pub fn build_sse_stream_url(safe_base: &str, after_cursor: Option<i64>) -> String {
    match after_cursor.filter(|&c| c >= 0) {
        Some(c) => format!("{safe_base}/api/desk/v1/stream?after_cursor={c}"),
        None => format!("{safe_base}/api/desk/v1/stream"),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskSseFrame {
    pub id: Option<i64>,
    pub event_type: String,
    pub seq: Option<i64>,
    pub conv_id: String,
    pub cursor: Option<i64>,
    pub latest_cursor: Option<i64>,
    pub next_cursor: Option<i64>,
    pub resync_required: bool,
    pub resync_reason: Option<String>,
    pub replay_count: usize,
    pub has_more: bool,
    pub sync_event: Option<DeskSyncEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskImageFetchTarget {
    BridgeRelative { full_url: String },
    TrustedCdnHttps { url: String, host: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskSseAction {
    IgnoreDuplicate,
    ResyncAll,
    RefreshTarget { conv_id: String },
}

pub const MAX_PENDING_DESK_CMDS: usize = 256;
pub const MAX_PENDING_ZALO_PUSH_MESSAGES: usize = 200;

#[derive(Debug, Clone, Default)]
pub struct DeskEnsuredThreadPage {
    pub messages: Vec<DeskMessage>,
    pub has_more: bool,
    pub next_cursor: Option<String>,
    pub latest_cursor: Option<String>,
    pub delivery_updates: HashMap<String, DeskDeliveryUpdate>,
}

pub fn next_fallback_poll_secs(connected: bool, fail_streak: u32) -> f64 {
    if connected {
        return 6.0;
    }
    match fail_streak {
        0 => 5.0,
        1 => 10.0,
        2 => 20.0,
        _ => 30.0,
    }
}

pub fn is_zalo_push_retryable_status(status: u16) -> bool {
    matches!(status, 404 | 408 | 409 | 429) || (500..=599).contains(&status)
}

/// Build the ordered DeskEvent pair emitted when a Zalo push batch fails with
/// an HTTP 401/403 authentication error.
/// `ZaloEventsPushFailed` MUST precede `AuthDenied` because `AuthDenied`
/// cancels `config_gen` on HTTP 401, which would otherwise drop a subsequent
/// `ZaloEventsPushFailed` carrying the same request generation.
pub fn build_zalo_push_auth_error_events(
    uin: String,
    failed: Vec<DeskZaloPushMessage>,
    status: u16,
    error_code: String,
) -> [DeskEvent; 2] {
    let detail = format!(
        "Phiên Bridge cần xác thực lại khi đẩy tin Zalo ({}).",
        error_code
    );
    [
        DeskEvent::ZaloEventsPushFailed {
            uin,
            messages: failed,
            retryable: true,
            status_code: Some(status),
            error_code: Some(error_code),
        },
        DeskEvent::AuthDenied {
            status,
            detail,
            revoked: status == 401,
        },
    ]
}

#[derive(Debug, Clone, Default)]
pub struct DeskZaloDedupCache {
    seen: HashSet<(String, String, String)>,
    order: VecDeque<(String, String, String)>,
}

impl DeskZaloDedupCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, account_uin: &str, thread_id: &str, msg_id: &str) -> bool {
        let key = (
            account_uin.trim().to_string(),
            thread_id.trim().to_string(),
            msg_id.trim().to_string(),
        );
        if key.0.is_empty() || key.1.is_empty() || key.2.is_empty() {
            return false;
        }
        if !self.seen.insert(key.clone()) {
            return false;
        }
        self.order.push_back(key);
        while self.order.len() > MAX_ZALO_DEDUP_ENTRIES {
            if let Some(evicted) = self.order.pop_front() {
                self.seen.remove(&evicted);
            }
        }
        true
    }

    pub fn contains(&self, account_uin: &str, thread_id: &str, msg_id: &str) -> bool {
        self.seen.contains(&(
            account_uin.trim().to_string(),
            thread_id.trim().to_string(),
            msg_id.trim().to_string(),
        ))
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// Bounded access-order LRU cache keyed by `String`.
#[derive(Debug, Clone)]
pub struct DeskBoundedLru<V> {
    cap: usize,
    entries: HashMap<String, V>,
    order: VecDeque<String>,
}

impl<V> DeskBoundedLru<V> {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.entries.get(key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.values()
    }

    pub fn touch(&mut self, key: &str) {
        if self.entries.contains_key(key) {
            self.order.retain(|k| k != key);
            self.order.push_back(key.to_owned());
        }
    }

    pub fn get_touch(&mut self, key: &str) -> Option<&V> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_owned());
        self.entries.get(key)
    }

    pub fn insert(&mut self, key: String, value: V) -> Vec<String> {
        self.insert_preferring_evict(key, value, |_| true)
    }

    pub fn insert_preferring_evict<F>(
        &mut self,
        key: String,
        value: V,
        is_evictable: F,
    ) -> Vec<String>
    where
        F: Fn(&V) -> bool,
    {
        self.order.retain(|k| k != &key);
        self.entries.insert(key.clone(), value);
        self.order.push_back(key.clone());
        let mut evicted = Vec::new();
        while self.entries.len() > self.cap {
            let victim_idx = self
                .order
                .iter()
                .position(|k| k != &key && self.entries.get(k).is_some_and(&is_evictable))
                .or_else(|| self.order.iter().position(|k| k != &key));
            let Some(idx) = victim_idx else {
                break;
            };
            if let Some(victim) = self.order.remove(idx) {
                self.entries.remove(&victim);
                evicted.push(victim);
            } else {
                break;
            }
        }
        evicted
    }

    pub fn total_bytes<S>(&self, entry_bytes: S) -> usize
    where
        S: Fn(&V) -> usize,
    {
        self.entries
            .values()
            .fold(0usize, |acc, v| acc.saturating_add(entry_bytes(v)))
    }

    pub fn insert_with_limits<F, S>(
        &mut self,
        key: String,
        value: V,
        max_total_bytes: usize,
        is_evictable: F,
        entry_bytes: S,
    ) -> Vec<String>
    where
        F: Fn(&V) -> bool,
        S: Fn(&V) -> usize,
    {
        let mut evicted = self.insert_preferring_evict(key.clone(), value, &is_evictable);
        let mut used = self.total_bytes(&entry_bytes);
        while used > max_total_bytes {
            let victim_idx = self
                .order
                .iter()
                .position(|k| {
                    k != &key
                        && self
                            .entries
                            .get(k)
                            .is_some_and(|v| is_evictable(v) && entry_bytes(v) > 0)
                })
                .or_else(|| {
                    self.order.iter().position(|k| {
                        k != &key && self.entries.get(k).is_some_and(|v| entry_bytes(v) > 0)
                    })
                });
            let Some(idx) = victim_idx else {
                break;
            };
            if let Some(victim) = self.order.remove(idx) {
                if let Some(removed) = self.entries.remove(&victim) {
                    used = used.saturating_sub(entry_bytes(&removed));
                }
                evicted.push(victim);
            } else {
                break;
            }
        }
        evicted
    }

    pub fn retain<F>(&mut self, mut keep: F)
    where
        F: FnMut(&str, &V) -> bool,
    {
        self.entries.retain(|k, v| keep(k.as_str(), v));
        let entries = &self.entries;
        self.order.retain(|k| entries.contains_key(k));
    }

    pub fn remove(&mut self, key: &str) -> Option<V> {
        self.order.retain(|k| k != key);
        self.entries.remove(key)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub fn keys_lru_order(&self) -> Vec<String> {
        self.order.iter().cloned().collect()
    }
}

/// Interactive state for the upgraded Omnichat Desk image viewer.
#[derive(Debug, Clone)]
pub struct DeskImageViewerState {
    pub urls: Vec<String>,
    pub index: usize,
    pub zoom: f32,
    pub fit_mode: bool,
    pub pan: egui::Vec2,
    pub wheel_accum: f32,
    pub sender_name: String,
    pub timestamp: String,
}

impl DeskImageViewerState {
    pub fn open(
        urls: Vec<String>,
        index: usize,
        sender_name: String,
        timestamp: String,
    ) -> Option<Self> {
        let cleaned: Vec<String> = urls
            .into_iter()
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .collect();
        if cleaned.is_empty() {
            return None;
        }
        let clamped_idx = index.min(cleaned.len().saturating_sub(1));
        Some(Self {
            urls: cleaned,
            index: clamped_idx,
            zoom: 1.0,
            fit_mode: true,
            pan: egui::Vec2::ZERO,
            wheel_accum: 0.0,
            sender_name,
            timestamp,
        })
    }

    pub fn current_url(&self) -> Option<&str> {
        self.urls.get(self.index).map(String::as_str)
    }

    pub fn step_prev(&mut self) -> bool {
        if self.index > 0 {
            self.index -= 1;
            self.reset_view();
            true
        } else {
            false
        }
    }

    pub fn step_next(&mut self) -> bool {
        if self.index.saturating_add(1) < self.urls.len() {
            self.index += 1;
            self.reset_view();
            true
        } else {
            false
        }
    }

    pub fn jump_to(&mut self, idx: usize) -> bool {
        if idx < self.urls.len() && idx != self.index {
            self.index = idx;
            self.reset_view();
            true
        } else {
            false
        }
    }

    pub fn zoom_in(&mut self) {
        self.fit_mode = false;
        self.zoom = (self.zoom + 0.25).clamp(0.25, 8.0);
        self.wheel_accum = 0.0;
    }

    pub fn zoom_out(&mut self) {
        self.fit_mode = false;
        self.zoom = (self.zoom - 0.25).clamp(0.25, 8.0);
        self.wheel_accum = 0.0;
        if self.zoom <= 1.0 {
            self.pan = egui::Vec2::ZERO;
        }
    }

    pub fn set_actual_size(&mut self) {
        self.fit_mode = false;
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.wheel_accum = 0.0;
    }

    pub fn set_fit_screen(&mut self) {
        self.fit_mode = true;
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.wheel_accum = 0.0;
    }

    pub fn reset_view(&mut self) {
        self.set_fit_screen();
    }
}

/// Parsed in-Desk document preview result produced off the UI thread.
#[derive(Clone)]
pub struct DeskParsedDocument {
    pub filename: String,
    pub ext: String,
    pub text: String,
    pub sheets: Vec<crate::doc_preview::SheetPreview>,
    pub visual_pages: Vec<egui::ColorImage>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskDraft {
    pub reply_versions: Option<(Option<i64>, Option<i64>)>,
    pub text: String,
    pub media_asset_ids: Vec<String>,
    pub reply_to_id: String,
}

impl DeskDraft {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
            && self.media_asset_ids.is_empty()
            && self.reply_to_id.trim().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutboundActionKind {
    SendMessage,
    ApproveDraft,
    PrivateReply,
    SpecCard,
}

impl OutboundActionKind {
    fn key_prefix(self) -> &'static str {
        match self {
            Self::SendMessage => "desk_send",
            Self::ApproveDraft => "desk_aprv",
            Self::PrivateReply => "desk_priv",
            Self::SpecCard => "desk_spec",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskDeliveryOutcome {
    Sent,
    Queued,
    Uncertain,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskPostOutcome {
    pub outcome: DeskDeliveryOutcome,
    pub action: String,
    pub client_request_id: Option<String>,
    pub delivery_status: String,
    pub detail: String,
    pub http_status: u16,
    pub stop_all_triggered: bool,
    pub version_conflict: bool,
    pub message_id: Option<String>,
    pub created_task_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskReadOutcome {
    pub conv_id: String,
    pub ok: bool,
    pub conflict: bool,
    pub is_unread: Option<bool>,
    pub unread_count: Option<usize>,
    pub marked_unread_manually: Option<bool>,
    pub unread_version: Option<String>,
    pub sync_cursor: Option<i64>,
    pub provider_read_synced: Option<bool>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskHandoffOutcome {
    pub conv_id: String,
    pub ok: bool,
    pub conflict: bool,
    pub handoff_state: Option<String>,
    pub handoff_version: Option<i64>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskSendMessageRequest {
    pub conv_id: String,
    pub text: String,
    pub sender_name: String,
    pub approve_draft: bool,
    pub media_asset_ids: Vec<String>,
    pub reply_to_id: Option<String>,
    pub client_request_id: String,
    pub expected_handoff_version: Option<i64>,
    pub expected_context_version: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskPrivateReplyRequest {
    pub conv_id: String,
    pub text: String,
    pub comment_id: String,
    pub sender_name: String,
    pub client_request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskSpecCardRequest {
    pub conv_id: String,
    pub sku: String,
    pub sender_name: String,
    pub client_request_id: String,
    pub expected_price_vnd: Option<i64>,
    pub expected_item_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskHandoffRequest {
    pub conv_id: String,
    pub state: String,
    pub expected_handoff_version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskReadRequest {
    pub conv_id: String,
    pub expected_context_version: i64,
    pub expected_unread_version: Option<String>,
    pub last_seen_message_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskSendBlockReason {
    Disconnected,
    BootstrapNotReady,
    StopAllActive,
    ActiveThreadMismatch,
    SendInFlight,
    HandoffInFlight,
    UncertainPending,
    HumanActiveBlocksAi,
    CapabilityDisabled(&'static str),
    EmptyPayload,
    TooManyMedia,
    MissingVersion,
    MissingCommentId,
    InvalidHandoffState,
    InvalidQuoteTarget,
    QuoteWithMediaUnsupported,
}

impl DeskSendBlockReason {
    pub fn vietnamese_message(&self) -> &'static str {
        match self {
            Self::Disconnected => "Bridge chưa kết nối — tạm khóa gửi tin.",
            Self::BootstrapNotReady => "Chưa tải xong trạng thái Bridge — tạm khóa gửi tin.",
            Self::StopAllActive => "STOP_ALL đang bật — mọi lệnh gửi tin tạm khóa.",
            Self::ActiveThreadMismatch => "Hội thoại đang tải hoặc không khớp luồng đang chọn.",
            Self::SendInFlight => "Đang gửi tin cho hội thoại này, vui lòng chờ.",
            Self::HandoffInFlight => "Đang cập nhật quyền xử lý, vui lòng chờ.",
            Self::UncertainPending => {
                "Có lệnh gửi chưa rõ kết quả (UNCERTAIN) — cần đối soát trước khi gửi lại."
            }
            Self::HumanActiveBlocksAi => {
                "Sale đang trực (HUMAN_ACTIVE) — không duyệt gửi bản nháp AI."
            }
            Self::CapabilityDisabled("send_text") => {
                "Kênh hoặc tài khoản này chưa cho phép gửi tin nhắn văn bản."
            }
            Self::CapabilityDisabled("send_media") => {
                "Kênh hoặc tài khoản này chưa hỗ trợ gửi ảnh đính kèm."
            }
            Self::CapabilityDisabled("send_file") => {
                "Kênh hoặc tài khoản này chưa hỗ trợ gửi tệp đính kèm."
            }
            Self::CapabilityDisabled("approve_draft") => {
                "Hội thoại này hiện không cho phép duyệt gửi bản nháp AI."
            }
            Self::CapabilityDisabled("private_reply") => {
                "Hội thoại này hiện không hỗ trợ nhắn riêng từ bình luận."
            }
            Self::CapabilityDisabled("spec_card") => {
                "Hội thoại này hiện không hỗ trợ gửi Spec-Card."
            }
            Self::CapabilityDisabled("quote") => {
                "Kênh hoặc tài khoản này chưa hỗ trợ trích dẫn tin nhắn."
            }
            Self::CapabilityDisabled(_) => "Kênh hiện tại không hỗ trợ thao tác gửi này.",
            Self::EmptyPayload => "Nội dung gửi đang trống.",
            Self::TooManyMedia => "Chỉ đính kèm tối đa 4 ảnh mỗi tin nhắn.",
            Self::MissingVersion => "Thiếu phiên bản hội thoại để xác thực thao tác.",
            Self::MissingCommentId => "Thiếu mã bình luận mới nhất để nhắn riêng.",
            Self::InvalidHandoffState => "Trạng thái bàn giao không hợp lệ.",
            Self::InvalidQuoteTarget => {
                "Tin được trích dẫn không thuộc hội thoại này hoặc không hỗ trợ trích dẫn."
            }
            Self::QuoteWithMediaUnsupported => {
                "Trích dẫn chỉ hỗ trợ tin nhắn văn bản (không kèm ảnh)."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncertainSendRecord {
    pub action_kind: OutboundActionKind,
    pub client_request_id: String,
    pub detail: String,
    pub submitted_text: String,
    pub submitted_media_ids: Vec<String>,
    pub submitted_reply_to_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UncertainReconcileEffect {
    ReconciledSent { notice: String },
    ReconciledTerminalError { error: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InFlightSend {
    action_kind: OutboundActionKind,
    client_request_id: String,
    submitted_text: String,
    submitted_media_ids: Vec<String>,
    submitted_reply_to_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingClientRequestId {
    fingerprint: String,
    client_request_id: String,
}

#[derive(Debug, Clone)]
pub enum MessagesLoadedEffect {
    IgnoredStale,
    Applied {
        detail: Box<DeskThreadDetailResponse>,
        mark_read: Option<DeskReadRequest>,
        reconciled: Option<UncertainReconcileEffect>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendResultEffect {
    Delivered {
        notice: String,
        refresh_conv: bool,
    },
    Uncertain {
        error: String,
        refresh_conv: bool,
    },
    Failed {
        error: String,
        refresh_conv: bool,
        refresh_bootstrap: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskSyncEventEffect {
    pub applied: bool,
    pub duplicate_cursor: bool,
    pub refresh_threads: bool,
    pub refresh_active_messages: bool,
    pub refresh_bootstrap: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskSyncBatchEffect {
    pub applied_count: usize,
    pub resync_required: bool,
    pub resync_reason: Option<String>,
    pub refresh_threads: bool,
    pub refresh_active_messages: bool,
    pub refresh_bootstrap: bool,
}

pub fn delivery_status_rank(status: &str) -> u8 {
    match status.trim().to_ascii_lowercase().as_str() {
        "" => 0,
        "queued" | "pending" | "accepted" => 10,
        "sending" => 20,
        "uncertain" => 30,
        "failed" | "error" | "blocked" | "stopped" | "cancelled" | "expired" | "rejected" => 40,
        "sent" => 50,
        "delivered" => 60,
        "read" | "seen" => 70,
        _ => 0,
    }
}

fn call_status_rank(status: &str) -> u8 {
    match status.trim().to_ascii_lowercase().as_str() {
        "ringing" => 10,
        "answered" | "ongoing" | "connected" => 20,
        "completed" | "ended" | "missed" | "rejected" | "declined" | "failed" | "cancelled"
        | "canceled" | "busy" | "no_answer" => 30,
        _ => 0,
    }
}

fn content_kind_rank(kind: &str) -> u8 {
    match kind.trim().to_ascii_uppercase().as_str() {
        "UNKNOWN" | "" => 0,
        "TEXT" => 10,
        "LINK" => 15,
        "LOCATION" | "STICKER" => 20,
        "IMAGE" | "PHOTO" => 30,
        "IMAGE_LIST" | "AUDIO" | "VIDEO" | "FILE" => 35,
        "CALL" | "VOICE_CALL" | "AUDIO_CALL" | "VIDEO_CALL" | "CALL_VOICE" | "CALL_VIDEO"
        | "CALL_LOG" | "MISSED_CALL" => 40,
        "MIXED" => 50,
        _ => 5,
    }
}

pub fn merge_call_metadata(
    existing: Option<&DeskCallMetadata>,
    incoming: Option<&DeskCallMetadata>,
) -> Option<DeskCallMetadata> {
    let Some(inc) = incoming else {
        return existing.cloned();
    };
    let mut base = existing.cloned().unwrap_or_default();
    let inc_status = inc.status.trim().to_ascii_lowercase();
    let cur_status = base.status.trim().to_ascii_lowercase();
    if !inc_status.is_empty() && call_status_rank(&inc_status) >= call_status_rank(&cur_status) {
        if call_status_rank(&inc_status) > call_status_rank(&cur_status) || cur_status.is_empty() {
            base.status = inc_status;
        }
    }
    match (base.duration_seconds, inc.duration_seconds) {
        (Some(a), Some(b)) => base.duration_seconds = Some(a.max(b)),
        (None, Some(b)) => base.duration_seconds = Some(b),
        _ => {}
    }
    if base.direction.trim().is_empty() && !inc.direction.trim().is_empty() {
        base.direction = inc.direction.trim().to_string();
    }
    if base.call_type.trim().is_empty() && !inc.call_type.trim().is_empty() {
        base.call_type = inc.call_type.trim().to_string();
    }
    if base.call_id.trim().is_empty() && !inc.call_id.trim().is_empty() {
        base.call_id = inc.call_id.trim().to_string();
    }
    match (base.started_at_ms, inc.started_at_ms) {
        (Some(a), Some(b)) if b > 0 => base.started_at_ms = Some(a.max(b)),
        (None, Some(b)) if b > 0 => base.started_at_ms = Some(b),
        _ => {}
    }
    match (base.ended_at_ms, inc.ended_at_ms) {
        (Some(a), Some(b)) if b > 0 => base.ended_at_ms = Some(a.max(b)),
        (None, Some(b)) if b > 0 => base.ended_at_ms = Some(b),
        _ => {}
    }
    Some(base)
}

fn fill_str_if_empty(target: &mut String, incoming: &str) {
    if target.trim().is_empty() && !incoming.trim().is_empty() {
        *target = incoming.trim().to_string();
    }
}

pub fn merge_desk_attachments(
    existing: &mut Vec<DeskAttachment>,
    incoming: &[DeskAttachment],
) {
    for inc in incoming {
        let inc_key = inc.merge_key();
        let found_idx = existing.iter().position(|cur| {
            if let (Some(ck), Some(ik)) = (cur.merge_key(), inc_key.as_ref()) {
                if ck == *ik {
                    return true;
                }
            }
            (!inc.url.trim().is_empty() && cur.matches_url(&inc.url))
                || (!inc.desk_url.trim().is_empty() && cur.matches_url(&inc.desk_url))
        });
        if let Some(idx) = found_idx {
            let slot = &mut existing[idx];
            fill_str_if_empty(&mut slot.url, &inc.url);
            fill_str_if_empty(&mut slot.desk_url, &inc.desk_url);
            fill_str_if_empty(&mut slot.asset_id, &inc.asset_id);
            fill_str_if_empty(&mut slot.id, &inc.id);
            fill_str_if_empty(&mut slot.remote_id, &inc.remote_id);
            fill_str_if_empty(&mut slot.kind, &inc.kind);
            fill_str_if_empty(&mut slot.mime_type, &inc.mime_type);
            fill_str_if_empty(&mut slot.file_name, &inc.file_name);
            fill_str_if_empty(&mut slot.title, &inc.title);
            fill_str_if_empty(&mut slot.sha256, &inc.sha256);
            if slot.size_bytes == 0 && inc.size_bytes > 0 {
                slot.size_bytes = inc.size_bytes;
            }
            if slot.width == 0 && inc.width > 0 {
                slot.width = inc.width;
            }
            if slot.height == 0 && inc.height > 0 {
                slot.height = inc.height;
            }
            if slot.album_index.is_none() && inc.album_index.is_some() {
                slot.album_index = inc.album_index;
            }
        } else if existing.len() < 20 {
            let has_content = !inc.url.trim().is_empty()
                || !inc.desk_url.trim().is_empty()
                || !inc.asset_id.trim().is_empty()
                || !inc.remote_id.trim().is_empty()
                || !inc.id.trim().is_empty();
            if has_content {
                existing.push(inc.clone());
            }
        }
    }
    if existing.iter().any(|a| a.album_index.is_some()) {
        existing.sort_by_key(|a| match a.album_index {
            Some(idx) => (0u8, idx),
            None => (1u8, i32::MAX),
        });
    }
}

pub fn is_generic_sender_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    matches!(
        lower.as_str(),
        "khách"
            | "khach"
            | "khách hàng"
            | "khach hang"
            | "customer"
            | "unknown"
            | "thành viên"
            | "thành viên nhóm"
            | "chưa xác định người gửi"
            | "chua xac dinh nguoi gui"
            | "citilap"
            | "sale"
    )
}

pub fn same_desk_message_sender_identity(
    prev: &DeskMessage,
    curr: &DeskMessage,
    is_group: bool,
) -> bool {
    if prev.sender_origin != curr.sender_origin {
        return false;
    }
    if is_group {
        let prev_id = prev.sender_id.trim();
        let curr_id = curr.sender_id.trim();
        // In group chats, only merge consecutive bubbles when both messages carry the same verified sender_id.
        if matches!(prev_id, "" | "0" | "-1") || prev_id.eq_ignore_ascii_case("unknown")
            || prev_id.eq_ignore_ascii_case("null") || prev.sender_origin.is_empty() {
            return false;
        }
        return prev_id == curr_id;
    }
    if !prev.sender_id.trim().is_empty()
        && !curr.sender_id.trim().is_empty()
        && prev.sender_id.trim() != curr.sender_id.trim()
    {
        return false;
    }
    prev.sender_name == curr.sender_name
}

pub fn is_realtime_message_incomplete(
    msg: &DeskMessage,
    is_group: bool,
    active_messages: &[DeskMessage],
) -> bool {
    let has_body = !msg.content_text.trim().is_empty()
        || !msg.caption_text.trim().is_empty()
        || !msg.media_urls.is_empty()
        || !msg.attachments.is_empty()
        || msg.call_metadata.is_some();
    if !has_body && !msg.is_recalled {
        return true;
    }
    if is_group
        && msg.sender_origin == "CUSTOMER"
        && msg.sender_id.trim().is_empty()
        && is_generic_sender_name(&msg.sender_name)
    {
        return true;
    }
    let kind_u = msg.content_kind.trim().to_ascii_uppercase();
    if matches!(
        kind_u.as_str(),
        "IMAGE" | "IMAGE_LIST" | "PHOTO" | "FILE" | "VIDEO" | "AUDIO" | "VOICE" | "VOICE_NOTE" | "STICKER"
    ) && msg.attachments.is_empty()
        && msg.media_urls.is_empty()
    {
        return true;
    }
    if matches!(
        kind_u.as_str(),
        "CALL" | "VOICE_CALL" | "AUDIO_CALL" | "VIDEO_CALL" | "CALL_VOICE" | "CALL_VIDEO" | "CALL_LOG" | "MISSED_CALL"
    ) && msg.call_metadata.is_none()
        && msg.content_text.trim().is_empty()
    {
        return true;
    }
    if let Some(reply_to) = msg.reply_to.as_ref() {
        let local_found = resolve_desk_quote_target_index(active_messages, reply_to).is_some();
        if !local_found {
            match reply_to {
                serde_json::Value::String(_) | serde_json::Value::Number(_) => return true,
                serde_json::Value::Object(map) => {
                    let is_preview_only = map
                        .get("preview_only")
                        .and_then(|v| v.as_bool())
                        == Some(true);
                    let has_text = map
                        .get("content_text")
                        .or_else(|| map.get("text"))
                        .or_else(|| map.get("snippet"))
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.trim().is_empty());
                    let has_kind = map
                        .get("content_kind")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.trim().is_empty());
                    let has_sender = map
                        .get("sender_name")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.trim().is_empty());
                    if is_preview_only && has_text {
                        return false;
                    }
                    if !has_sender || (!has_text && !has_kind) {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

fn strip_markdown_links_for_preview(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open_b) = rest.find('[') {
        out.push_str(&rest[..open_b]);
        let after_open = &rest[open_b + 1..];
        let Some(close_b) = after_open.find("](") else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let label = after_open[..close_b].trim();
        let after_paren = &after_open[close_b + 2..];
        let Some(close_p) = after_paren.find(')') else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let url = after_paren[..close_p].trim();
        let looks_like_url = url.starts_with("http://")
            || url.starts_with("https://")
            || url.starts_with("/api/");
        if looks_like_url {
            if let Some(img_name) = label.strip_prefix("Ảnh đính kèm:") {
                let clean = img_name.trim();
                if clean.is_empty() {
                    out.push_str("📷 Ảnh đính kèm");
                } else {
                    out.push_str("📷 ");
                    out.push_str(clean);
                }
            } else if label.starts_with("Video đính kèm") {
                out.push_str("🎬 Video đính kèm");
            } else if label.starts_with("Âm thanh đính kèm") {
                out.push_str("🎵 Tin nhắn thoại");
            } else if let Some(fname) = label.strip_prefix("Tệp đính kèm:") {
                let clean = fname.trim();
                if clean.is_empty() {
                    out.push_str("📎 Tệp đính kèm");
                } else {
                    out.push_str("📎 ");
                    out.push_str(clean);
                }
            } else if label.starts_with("Tệp đính kèm") {
                out.push_str("📎 Tệp đính kèm");
            } else if let Some(lname) = label.strip_prefix("Liên kết:") {
                let clean = lname.trim();
                if clean.is_empty() {
                    out.push_str("🔗 Liên kết");
                } else {
                    out.push_str("🔗 ");
                    out.push_str(clean);
                }
            } else if label.starts_with("Liên kết") {
                out.push_str("🔗 Liên kết");
            } else if label.to_ascii_lowercase().starts_with("sticker") {
                out.push_str("😊 Sticker");
            } else {
                out.push_str(label);
            }
            rest = &after_paren[close_p + 1..];
        } else {
            out.push('[');
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

fn strip_inline_markdown_wrappers(input: &str) -> String {
    let mut s = input.to_string();
    for marker in ["**", "__", "`"] {
        while let Some(start) = s.find(marker) {
            let rest_start = start + marker.len();
            let Some(rel_end) = s[rest_start..].find(marker) else {
                break;
            };
            let end = rest_start + rel_end;
            if end == rest_start {
                break;
            }
            let inner = s[rest_start..end].to_string();
            s.replace_range(start..end + marker.len(), &inner);
        }
    }
    s
}

pub fn sanitize_desk_preview_text(raw: &str, content_kind: &str, is_recalled: bool) -> String {
    if is_recalled {
        return "[Tin nhắn đã thu hồi]".to_string();
    }
    let trimmed = raw.trim();
    let mut cleaned = if (trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(serde_json::Value::Object(_)) | Ok(serde_json::Value::Array(_)) => String::new(),
            _ => trimmed.to_string(),
        }
    } else {
        trimmed.to_string()
    };
    if !cleaned.is_empty() {
        cleaned = strip_markdown_links_for_preview(&cleaned);
        cleaned = strip_inline_markdown_wrappers(&cleaned);
        cleaned = cleaned
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
    }
    if cleaned.is_empty() {
        let kind_u = content_kind.trim().to_ascii_uppercase();
        return match kind_u.as_str() {
            "IMAGE" | "IMAGE_LIST" | "PHOTO" => "📷 Ảnh đính kèm".to_string(),
            "VIDEO" => "🎬 Video đính kèm".to_string(),
            "AUDIO" | "VOICE" => "🎵 Tin nhắn thoại".to_string(),
            "FILE" => "📎 Tệp đính kèm".to_string(),
            "STICKER" => "😊 Sticker".to_string(),
            "LINK" => "🔗 Liên kết".to_string(),
            "CALL" => "📞 Cuộc gọi".to_string(),
            "LOCATION" => "📍 Vị trí".to_string(),
            _ => String::new(),
        };
    }
    cleaned
}

pub fn format_desk_thread_preview(thread: &DeskThread) -> String {
    let sanitized = sanitize_desk_preview_text(&thread.last_message_text, "", false);
    let single_line = if sanitized.is_empty() {
        "(Chưa có nội dung)".to_string()
    } else {
        sanitized
    };
    let sender = thread.last_sender_name.trim();
    match thread.last_sender_origin.as_str() {
        "AI" => format!("AI · {single_line}"),
        "CUSTOMER" | "" => {
            if thread.peer_kind == "GROUP" && !sender.is_empty() && !is_generic_sender_name(sender)
            {
                format!("{sender}: {single_line}")
            } else {
                single_line
            }
        }
        _ => {
            if thread.peer_kind == "GROUP" && !sender.is_empty() && !is_generic_sender_name(sender)
            {
                format!("{sender} · {single_line}")
            } else {
                format!("Sale · {single_line}")
            }
        }
    }
}

fn find_matching_message_index(messages: &[DeskMessage], incoming: &DeskMessage) -> Option<usize> {
    let inc_id = incoming.id.trim();
    if !inc_id.is_empty() {
        if let Some(idx) = messages.iter().position(|m| m.id.trim() == inc_id) {
            return Some(idx);
        }
    }
    let inc_ext = incoming.external_msg_id.trim();
    if !inc_ext.is_empty() {
        if let Some(idx) = messages
            .iter()
            .position(|m| !m.external_msg_id.trim().is_empty() && m.external_msg_id.trim() == inc_ext)
        {
            return Some(idx);
        }
    }
    let inc_cli = incoming.cli_msg_id.trim();
    if !inc_cli.is_empty() {
        if let Some(idx) = messages.iter().position(|m| {
            (!m.cli_msg_id.trim().is_empty() && m.cli_msg_id.trim() == inc_cli)
                || (!m.client_request_id.trim().is_empty() && m.client_request_id.trim() == inc_cli)
        }) {
            return Some(idx);
        }
    }
    let inc_req = incoming.client_request_id.trim();
    if !inc_req.is_empty() {
        if let Some(idx) = messages.iter().position(|m| {
            (!m.client_request_id.trim().is_empty() && m.client_request_id.trim() == inc_req)
                || (!m.cli_msg_id.trim().is_empty() && m.cli_msg_id.trim() == inc_req)
        }) {
            return Some(idx);
        }
    }
    None
}

fn apply_delivery_transition_monotonic(
    slot: &mut DeskMessage,
    new_status: &str,
    new_error: &str,
) {
    let clean_status = new_status.trim().to_ascii_lowercase();
    if clean_status.is_empty() {
        return;
    }
    let cur_rank = delivery_status_rank(&slot.delivery_status);
    let new_rank = delivery_status_rank(&clean_status);
    if new_rank > cur_rank {
        slot.delivery_status = clean_status.clone();
        if matches!(clean_status.as_str(), "sent" | "delivered" | "read" | "seen") {
            slot.delivery_error.clear();
        } else if !new_error.trim().is_empty() {
            slot.delivery_error = new_error.trim().to_string();
        }
    } else if new_rank == cur_rank
        && slot.delivery_status.trim().eq_ignore_ascii_case(&clean_status)
        && !matches!(clean_status.as_str(), "sent" | "delivered" | "read" | "seen")
        && slot.delivery_error.trim().is_empty()
        && !new_error.trim().is_empty()
    {
        slot.delivery_error = new_error.trim().to_string();
    }
}

pub fn upsert_desk_message_monotonic(messages: &mut Vec<DeskMessage>, incoming: DeskMessage) {
    upsert_desk_message_inner(messages, incoming, false);
}

fn upsert_desk_message_inner(
    messages: &mut Vec<DeskMessage>,
    incoming: DeskMessage,
    authoritative_state: bool,
) {
    if incoming.id.trim().is_empty()
        && incoming.external_msg_id.trim().is_empty()
        && incoming.cli_msg_id.trim().is_empty()
        && incoming.client_request_id.trim().is_empty()
    {
        return;
    }
    if let Some(idx) = find_matching_message_index(messages, &incoming) {
        let slot = &mut messages[idx];
        fill_str_if_empty(&mut slot.id, &incoming.id);
        fill_str_if_empty(&mut slot.external_msg_id, &incoming.external_msg_id);
        fill_str_if_empty(&mut slot.cli_msg_id, &incoming.cli_msg_id);
        fill_str_if_empty(&mut slot.client_request_id, &incoming.client_request_id);
        slot.can_quote |= incoming.can_quote;
        slot.can_forward_text = incoming.can_forward_text;
        slot.can_react = incoming.can_react;
        slot.reaction_action = incoming.reaction_action.clone();
        fill_str_if_empty(&mut slot.sender_origin, &incoming.sender_origin);
        fill_str_if_empty(&mut slot.sender_id, &incoming.sender_id);
        if !incoming.sender_id.is_empty() && slot.sender_id == incoming.sender_id
            && !incoming.sender_avatar_url.is_empty()
        {
            slot.sender_avatar_url = incoming.sender_avatar_url.clone();
        }
        if slot.sender_name.trim().is_empty()
            || (is_generic_sender_name(&slot.sender_name)
                && !is_generic_sender_name(&incoming.sender_name))
        {
            if !incoming.sender_name.trim().is_empty() {
                slot.sender_name = incoming.sender_name.clone();
            }
        }
        if content_kind_rank(&incoming.content_kind) > content_kind_rank(&slot.content_kind) {
            slot.content_kind = incoming.content_kind.clone();
        }
        if (incoming.is_edited || (authoritative_state && (!slot.is_edited || incoming.is_edited)))
            && !incoming.content_text.trim().is_empty()
        {
            slot.content_text = incoming.content_text.clone();
        } else if !slot.is_edited {
            fill_str_if_empty(&mut slot.content_text, &incoming.content_text);
        }
        fill_str_if_empty(&mut slot.caption_text, &incoming.caption_text);
        for url in incoming.media_urls {
            let clean = url.trim();
            if !clean.is_empty() && !slot.media_urls.iter().any(|u| u.trim() == clean) {
                slot.media_urls.push(clean.to_string());
            }
        }
        merge_desk_attachments(&mut slot.attachments, &incoming.attachments);
        slot.call_metadata =
            merge_call_metadata(slot.call_metadata.as_ref(), incoming.call_metadata.as_ref());
        if let Some(inc_mm) = incoming.media_metadata {
            match slot.media_metadata.as_mut() {
                Some(cur_mm) => {
                    fill_str_if_empty(&mut cur_mm.thumbnail_url, &inc_mm.thumbnail_url);
                    if cur_mm.duration_seconds.is_none() {
                        cur_mm.duration_seconds = inc_mm.duration_seconds;
                    }
                    if cur_mm.width.is_none() {
                        cur_mm.width = inc_mm.width;
                    }
                    if cur_mm.height.is_none() {
                        cur_mm.height = inc_mm.height;
                    }
                    if cur_mm.size_bytes.is_none() {
                        cur_mm.size_bytes = inc_mm.size_bytes;
                    }
                    if cur_mm.album_layout.is_none() {
                        cur_mm.album_layout = inc_mm.album_layout;
                    }
                    if cur_mm.album_count.is_none() {
                        cur_mm.album_count = inc_mm.album_count;
                    }
                    fill_str_if_empty(&mut cur_mm.file_name, &inc_mm.file_name);
                    fill_str_if_empty(&mut cur_mm.mime_type, &inc_mm.mime_type);
                    fill_str_if_empty(&mut cur_mm.sticker_id, &inc_mm.sticker_id);
                }
                None => slot.media_metadata = Some(inc_mm),
            }
        }
        fill_str_if_empty(&mut slot.created_at_vn, &incoming.created_at_vn);
        if slot.created_at_ms <= 0 && incoming.created_at_ms > 0 {
            slot.created_at_ms = incoming.created_at_ms;
        }
        match (&slot.reply_to, &incoming.reply_to) {
            (None, Some(_)) => {
                slot.reply_to = incoming.reply_to;
            }
            (Some(cur), Some(inc)) if !cur.is_object() && inc.is_object() => {
                slot.reply_to = incoming.reply_to;
            }
            (Some(serde_json::Value::Object(cur_map)), Some(serde_json::Value::Object(inc_map))) => {
                let cur_preview = cur_map
                    .get("preview_only")
                    .and_then(|v| v.as_bool())
                    == Some(true);
                let inc_preview = inc_map
                    .get("preview_only")
                    .and_then(|v| v.as_bool())
                    == Some(true);
                if cur_preview && !inc_preview {
                    slot.reply_to = incoming.reply_to;
                } else if !cur_preview && inc_preview {
                    let _ = inc_preview;
                } else if authoritative_state || inc_map.len() > cur_map.len() {
                    slot.reply_to = incoming.reply_to;
                }
            }
            _ => {}
        }
        if authoritative_state {
            slot.reactions = incoming.reactions;
            slot.is_pinned = incoming.is_pinned;
        } else {
            if !incoming.reactions.is_empty() {
                slot.reactions = incoming.reactions;
            }
            slot.is_pinned |= incoming.is_pinned;
        }
        slot.is_recalled |= incoming.is_recalled;
        if slot.is_recalled {
            slot.content_text.clear();
            slot.caption_text.clear();
            slot.media_urls.clear();
            slot.attachments.clear();
            slot.call_metadata = None;
            slot.media_metadata = None;
            slot.sender_avatar_url.clear();
            slot.mentions.clear();
            slot.reactions.clear();
            slot.reply_to = None;
        }
        slot.is_edited |= incoming.is_edited;
        if !slot.is_recalled && !incoming.mentions.is_empty() {
            slot.mentions = incoming.mentions;
        }
        apply_delivery_transition_monotonic(
            slot,
            &incoming.delivery_status,
            &incoming.delivery_error,
        );
        return;
    }

    if incoming.created_at_ms > 0 {
        let pos = messages.iter().position(|cur| {
            cur.created_at_ms > 0
                && (cur.created_at_ms > incoming.created_at_ms
                    || (cur.created_at_ms == incoming.created_at_ms && cur.id > incoming.id))
        });
        if let Some(idx) = pos {
            messages.insert(idx, incoming);
            return;
        }
    }
    messages.push(incoming);
}

fn split_prefix_and_numeric_suffix(raw: &str) -> Option<(&str, u64)> {
    let clean = raw.trim();
    if clean.is_empty() {
        return None;
    }
    if let Ok(n) = clean.parse::<u64>() {
        return Some(("", n));
    }
    let (prefix, suffix) = clean.rsplit_once('_')?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((prefix, suffix.parse::<u64>().ok()?))
}

pub fn is_unread_version_acceptable(current: Option<&str>, incoming: Option<&str>) -> bool {
    let cur = current.map(str::trim).filter(|s| !s.is_empty());
    let inc = incoming.map(str::trim).filter(|s| !s.is_empty());
    match (cur, inc) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(c), Some(i)) => {
            if c == i {
                return true;
            }
            if let (Ok(cdt), Ok(idt)) = (
                chrono::DateTime::parse_from_rfc3339(c),
                chrono::DateTime::parse_from_rfc3339(i),
            ) {
                return idt >= cdt;
            }
            if let (Some((cp, cn)), Some((ip, inum))) = (
                split_prefix_and_numeric_suffix(c),
                split_prefix_and_numeric_suffix(i),
            ) {
                if cp == ip {
                    return inum >= cn;
                }
            }
            i >= c
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DeskSafetyState {
    pub connected: bool,
    pub bootstrap_loaded: bool,
    pub stop_all: bool,
    pub selected_conv_id: Option<String>,
    pub active_conv: Option<DeskThread>,
    pub active_messages: Vec<DeskMessage>,
    pending_out_of_order_updates: HashMap<String, Vec<DeskMessage>>,
    pub active_customer_360: Option<DeskCustomer360>,
    pub active_sales_context: Option<DeskSalesContextResponse>,
    pub sales_context_req_seq: u64,
    pub sales_tool_req_seq: u64,
    sales_mutation_in_flight: HashSet<String>,
    draft_confirm_keys: HashMap<String, String>,
    pub messages_has_more_older: bool,
    pub messages_older_cursor: Option<String>,
    pub messages_latest_cursor: Option<String>,
    pub loading_older_messages: bool,
    pub threads_has_more: bool,
    pub threads_next_cursor: Option<String>,
    pub threads_loading: bool,
    pub threads_loading_more: bool,
    threads_loading_more_seq: Option<u64>,
    loading_older_seq: Option<u64>,
    last_seen_seq: Option<i64>,
    sync_cursor: Option<i64>,
    pruned_through_cursor: i64,
    min_available_cursor: Option<i64>,
    sync_resync_pending: bool,
    sse_disconnected_since_resync: bool,
    drafts: HashMap<String, DeskDraft>,
    file_asset_ids: HashSet<String>,
    in_flight_sends: HashMap<String, InFlightSend>,
    in_flight_handoffs: HashSet<String>,
    uncertain_sends: HashMap<String, UncertainSendRecord>,
    pending_client_request_ids: HashMap<(String, OutboundActionKind), PendingClientRequestId>,
    selection_seq: u64,
    selection_min_msg_seq: u64,
    messages_req_seq: u64,
    last_applied_messages_seq: u64,
    pending_mark_read: Option<(String, u64)>,
    threads_req_seq: u64,
    threads_filter_seq: u64,
    last_applied_threads_seq: u64,
    server_unresolved_convs: HashSet<String>,
    next_request_nonce: u64,
}

impl DeskSafetyState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_reconfigure(&mut self) {
        self.connected = false;
        self.bootstrap_loaded = false;
        self.active_conv = None;
        self.active_messages.clear();
        self.pending_out_of_order_updates.clear();
        self.active_customer_360 = None;
        self.active_sales_context = None;
        self.sales_mutation_in_flight.clear();
        self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
        self.sales_tool_req_seq = self.sales_tool_req_seq.saturating_add(1);
        self.messages_has_more_older = false;
        self.messages_older_cursor = None;
        self.messages_latest_cursor = None;
        self.loading_older_messages = false;
        self.threads_has_more = false;
        self.threads_next_cursor = None;
        self.threads_loading = false;
        self.threads_loading_more = false;
        self.threads_loading_more_seq = None;
        self.loading_older_seq = None;
        self.last_seen_seq = None;
        self.sync_cursor = None;
        self.pruned_through_cursor = 0;
        self.min_available_cursor = None;
        self.sync_resync_pending = false;
        self.sse_disconnected_since_resync = false;
        self.selected_conv_id = None;
        self.in_flight_sends.clear();
        self.in_flight_handoffs.clear();
        self.pending_mark_read = None;
        self.selection_seq = self.selection_seq.saturating_add(1);
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        self.selection_min_msg_seq = self.messages_req_seq;
        self.threads_req_seq = self.threads_req_seq.saturating_add(1);
        self.threads_filter_seq = self.threads_req_seq;
    }

    pub fn on_reconfigure_for_origin(&mut self, prev_base_url: &str, next_base_url: &str) {
        self.on_reconfigure();
        if !same_bridge_origin(prev_base_url, next_base_url) {
            self.clear_session_drafts_and_state();
        }
    }

    pub fn clear_session_drafts_and_state(&mut self) {
        self.drafts.clear();
        self.file_asset_ids.clear();
        self.uncertain_sends.clear();
        self.pending_client_request_ids.clear();
        self.server_unresolved_convs.clear();
        self.active_conv = None;
        self.active_messages.clear();
        self.pending_out_of_order_updates.clear();
        self.active_customer_360 = None;
        self.active_sales_context = None;
        self.sales_mutation_in_flight.clear();
        self.draft_confirm_keys.clear();
        self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
        self.sales_tool_req_seq = self.sales_tool_req_seq.saturating_add(1);
        self.selected_conv_id = None;
        self.sync_cursor = None;
        self.sync_resync_pending = false;
        self.bootstrap_loaded = false;
    }

    /// Clear cached sales context (including read-only AI visibility) and bump request
    /// sequence so any late in-flight `SalesContextLoaded` response is rejected.
    pub fn invalidate_sales_context(&mut self) {
        self.active_sales_context = None;
        self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
    }

    pub fn on_connected(&mut self, ok: bool) {
        if !ok {
            if self.connected || self.bootstrap_loaded || self.last_seen_seq.is_some() {
                self.sse_disconnected_since_resync = true;
            }
            self.invalidate_sales_context();
        }
        self.connected = ok;
    }

    pub fn on_bootstrap_loaded(&mut self, bootstrap: &DeskBootstrap) {
        if bootstrap.ok {
            self.bootstrap_loaded = true;
            self.stop_all = bootstrap.stop_all;
            self.pruned_through_cursor = bootstrap.pruned_through_cursor;
            self.min_available_cursor = bootstrap.min_available_cursor;
            let has_durable_meta = bootstrap.latest_cursor > 0
                || bootstrap.min_available_cursor.is_some()
                || bootstrap.pruned_through_cursor > 0
                || !bootstrap.media_endpoints.upload_file.is_empty();
            if has_durable_meta && (self.sync_cursor.is_none() || self.sync_resync_pending) {
                self.sync_cursor = Some(bootstrap.latest_cursor.max(0));
                self.sync_resync_pending = false;
            }
            if bootstrap.latest_seq > 0 {
                match self.last_seen_seq {
                    Some(prev) if prev >= bootstrap.latest_seq => {}
                    _ => self.last_seen_seq = Some(bootstrap.latest_seq),
                }
            }
        } else {
            self.connected = false;
            self.bootstrap_loaded = false;
        }
    }

    pub fn last_seen_seq(&self) -> Option<i64> {
        self.last_seen_seq
    }

    pub fn sync_cursor(&self) -> Option<i64> {
        self.sync_cursor
    }

    pub(crate) fn resume_cached_cursor(&mut self, cursor: i64) {
        self.sync_cursor = Some(cursor.max(0));
    }

    pub fn set_sync_cursor_monotonic(&mut self, cursor: i64) {
        if cursor < 0 {
            return;
        }
        match self.sync_cursor {
            Some(prev) if prev >= cursor => {}
            _ => self.sync_cursor = Some(cursor),
        }
    }

    pub fn mark_resync_required(&mut self, server_latest_cursor: i64) {
        self.sync_resync_pending = true;
        self.sync_cursor = Some(server_latest_cursor.max(0));
    }

    pub fn is_resync_pending(&self) -> bool {
        self.sync_resync_pending
    }

    pub fn mark_file_asset(&mut self, asset_id: &str) {
        let clean = asset_id.trim();
        if !clean.is_empty() {
            self.file_asset_ids.insert(clean.to_string());
        }
    }

    pub fn is_file_asset(&self, asset_id: &str) -> bool {
        self.file_asset_ids.contains(asset_id.trim())
    }

    pub fn apply_sync_event(
        &mut self,
        ev: &DeskSyncEvent,
        threads: &mut Vec<DeskThread>,
    ) -> DeskSyncEventEffect {
        let mut effect = DeskSyncEventEffect::default();
        if ev.cursor > 0 && self.sync_cursor.is_some_and(|cur| ev.cursor <= cur) {
            effect.duplicate_cursor = true;
            return effect;
        }
        if ev.cursor > 0 {
            self.set_sync_cursor_monotonic(ev.cursor);
        }
        effect.applied = true;
        let conv_id = if !ev.conversation_id.trim().is_empty() {
            ev.conversation_id.trim()
        } else {
            ev.data
                .get("conversation_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("")
        };
        let active_matches = !conv_id.is_empty()
            && self
                .active_conv
                .as_ref()
                .is_some_and(|c| c.id == conv_id);
        let selected_matches =
            !conv_id.is_empty() && self.selected_conv_id.as_deref() == Some(conv_id);
        let account = ev.account_id.trim();
        if !account.is_empty() && !conv_id.is_empty()
            && self.active_conv.iter().chain(threads.iter()).any(|row| {
                row.id == conv_id && !row.account_id.is_empty() && row.account_id != account
            })
        {
            effect.refresh_threads = true;
            effect.refresh_active_messages = selected_matches;
            return effect;
        }
        let is_group_conv = self
            .active_conv
            .as_ref()
            .is_some_and(|c| c.id == conv_id && c.peer_kind == "GROUP")
            || threads
                .iter()
                .any(|t| t.id == conv_id && t.peer_kind == "GROUP");
        match ev.event_type.as_str() {
            "message.created" => {
                effect.refresh_threads = true;
                if let Some(msg) = desk_message_from_sync_payload(ev) {
                    let has_body = !msg.content_text.trim().is_empty()
                        || !msg.caption_text.trim().is_empty()
                        || !msg.media_urls.is_empty()
                        || !msg.attachments.is_empty()
                        || msg.call_metadata.is_some();
                    let incomplete = is_realtime_message_incomplete(
                        &msg,
                        is_group_conv,
                        &self.active_messages,
                    );
                    if active_matches && (has_body || msg.is_recalled) {
                        upsert_desk_message_monotonic(&mut self.active_messages, msg.clone());
                        if let Some(pending_list) =
                            self.pending_out_of_order_updates.get_mut(conv_id)
                        {
                            let mut drained: Vec<DeskMessage> = Vec::new();
                            pending_list.retain(|p| {
                                let matches_created = (!p.id.trim().is_empty()
                                    && !msg.id.trim().is_empty()
                                    && p.id.trim() == msg.id.trim())
                                    || (!p.external_msg_id.trim().is_empty()
                                        && !msg.external_msg_id.trim().is_empty()
                                        && p.external_msg_id.trim()
                                            == msg.external_msg_id.trim());
                                if matches_created {
                                    drained.push(p.clone());
                                    false
                                } else {
                                    true
                                }
                            });
                            for p in drained {
                                upsert_desk_message_monotonic(&mut self.active_messages, p);
                            }
                            if pending_list.is_empty() {
                                self.pending_out_of_order_updates.remove(conv_id);
                            }
                        }
                        if incomplete {
                            effect.refresh_active_messages = true;
                        }
                        if let Some(conv) = self.active_conv.as_mut().filter(|c| c.id == conv_id) {
                            if msg.created_at_ms >= conv.last_message_ts_ms {
                                conv.last_message_ts_ms = msg.created_at_ms;
                                if !msg.id.trim().is_empty() {
                                    conv.last_message_id = Some(msg.id.clone());
                                }
                                if !msg.sender_name.trim().is_empty() {
                                    conv.last_sender_name = msg.sender_name.clone();
                                }
                                if !msg.sender_origin.trim().is_empty() {
                                    conv.last_sender_origin = msg.sender_origin.clone();
                                }
                            }
                        }
                    } else if selected_matches {
                        effect.refresh_active_messages = true;
                    }
                    if let Some(row) = threads.iter_mut().find(|t| t.id == conv_id) {
                        if msg.created_at_ms >= row.last_message_ts_ms && (has_body || msg.is_recalled) {
                            row.last_message_ts_ms = msg.created_at_ms;
                            if msg.is_recalled {
                                row.last_message_text = "[Tin nhắn đã thu hồi]".to_string();
                            } else if !msg.content_text.trim().is_empty() {
                                row.last_message_text = msg.content_text.clone();
                            }
                            if !msg.sender_origin.trim().is_empty() {
                                row.last_sender_origin = msg.sender_origin.clone();
                            }
                            if !msg.sender_name.trim().is_empty() {
                                row.last_sender_name = msg.sender_name.clone();
                            }
                            if !msg.id.trim().is_empty() {
                                row.last_message_id = Some(msg.id.clone());
                            }
                        }
                    } else {
                        effect.refresh_threads = true;
                    }
                } else {
                    effect.refresh_threads = true;
                    if selected_matches {
                        effect.refresh_active_messages = true;
                    }
                }
            }
            "message.updated" => {
                if let Some(msg) = desk_message_from_sync_payload(ev) {
                    if active_matches {
                        if let Some(idx) =
                            find_matching_message_index(&self.active_messages, &msg)
                        {
                            upsert_desk_message_monotonic(&mut self.active_messages, msg.clone());
                            if let Some(slot) = self.active_messages.get_mut(idx) {
                                if !slot.is_recalled {
                                    if let Some(raw_reactions) = ev.data.get("reactions") {
                                        if let Ok(parsed) = serde_json::from_value::<
                                            Vec<DeskMessageReaction>,
                                        >(raw_reactions.clone())
                                        {
                                            slot.reactions = parsed;
                                        }
                                    }
                                }
                                if let Some(pinned) = ev
                                    .data
                                    .get("is_pinned")
                                    .or_else(|| ev.data.get("pinned"))
                                    .and_then(|v| v.as_bool())
                                {
                                    slot.is_pinned = pinned;
                                }
                            }
                            if is_realtime_message_incomplete(
                                &msg,
                                is_group_conv,
                                &self.active_messages,
                            ) {
                                effect.refresh_active_messages = true;
                            }
                        } else if selected_matches {
                            // Do not inject unloaded history rows into active_messages; stage the
                            // out-of-order update so a subsequent message.created merges by ID
                            // without reviving recalled content or overwriting newer edits.
                            let bucket = self
                                .pending_out_of_order_updates
                                .entry(conv_id.to_string())
                                .or_default();
                            if bucket.len() < 64 {
                                upsert_desk_message_monotonic(bucket, msg.clone());
                            }
                            effect.refresh_active_messages = true;
                        }
                    } else if selected_matches {
                        effect.refresh_active_messages = true;
                    }
                    if msg.is_recalled && !msg.id.trim().is_empty() {
                        if let Some(row) = threads.iter_mut().find(|t| {
                            t.id == conv_id
                                && t.last_message_id.as_deref() == Some(msg.id.trim())
                        }) {
                            row.last_message_text = "[Tin nhắn đã thu hồi]".to_string();
                        }
                    }
                } else if selected_matches {
                    effect.refresh_active_messages = true;
                }
            }
            "delivery.updated" => {
                let d_status = ev
                    .data
                    .get("delivery_status")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let d_err = ev
                    .data
                    .get("delivery_error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let msg_id = ev
                    .data
                    .get("message_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("");
                let ext_id = ev
                    .data
                    .get("external_msg_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("");
                let req_id = ev
                    .data
                    .get("client_request_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("");
                if active_matches && !d_status.is_empty() {
                    if let Some(slot) = self.active_messages.iter_mut().find(|m| {
                        (!msg_id.is_empty() && m.id.trim() == msg_id)
                            || (!ext_id.is_empty()
                                && !m.external_msg_id.trim().is_empty()
                                && m.external_msg_id.trim() == ext_id)
                            || (!req_id.is_empty()
                                && !m.client_request_id.trim().is_empty()
                                && m.client_request_id.trim() == req_id)
                    }) {
                        fill_str_if_empty(&mut slot.external_msg_id, ext_id);
                        fill_str_if_empty(&mut slot.client_request_id, req_id);
                        apply_delivery_transition_monotonic(slot, &d_status, d_err);
                    }
                }
                if d_status == "uncertain" && !conv_id.is_empty() {
                    self.server_unresolved_convs.insert(conv_id.to_string());
                    if let Some(conv) = self.active_conv.as_mut().filter(|c| c.id == conv_id) {
                        conv.has_unresolved_send = true;
                        conv.previous_send_uncertain = true;
                    }
                    if let Some(row) = threads.iter_mut().find(|t| t.id == conv_id) {
                        row.has_unresolved_send = true;
                        row.previous_send_uncertain = true;
                    }
                } else if matches!(
                    d_status.as_str(),
                    "sent" | "delivered" | "failed" | "cancelled" | "blocked"
                ) && !conv_id.is_empty()
                {
                    let matches_local = self.uncertain_sends.get(conv_id).is_some_and(|rec| {
                        !req_id.is_empty() && rec.client_request_id == req_id
                    });
                    if matches_local {
                        if let Some(removed) = self.uncertain_sends.remove(conv_id) {
                            self.pending_client_request_ids
                                .remove(&(conv_id.to_string(), removed.action_kind));
                        }
                    }
                }
            }
            "read_watermark.updated" => {
                effect.refresh_threads = true;
                let inc_uv = ev
                    .data
                    .get("unread_version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let is_unread = ev.data.get("is_unread").and_then(|v| v.as_bool());
                let marked_unread_manually = ev
                    .data
                    .get("marked_unread_manually")
                    .and_then(|v| v.as_bool());
                let unread_count = ev
                    .data
                    .get("unread_count")
                    .and_then(|v| v.as_u64())
                    .and_then(|n| usize::try_from(n).ok());
                if let Some(conv) = self.active_conv.as_mut().filter(|c| c.id == conv_id) {
                    if is_unread_version_acceptable(conv.unread_version.as_deref(), inc_uv) {
                        if let Some(u) = is_unread {
                            conv.is_unread = u;
                        }
                        if let Some(m) = marked_unread_manually {
                            conv.marked_unread_manually = m;
                        }
                        if let Some(n) = unread_count {
                            conv.unread_count = n;
                        }
                        if let Some(uv) = inc_uv {
                            conv.unread_version = Some(uv.to_string());
                        }
                    }
                }
                if let Some(row) = threads.iter_mut().find(|t| t.id == conv_id) {
                    if is_unread_version_acceptable(row.unread_version.as_deref(), inc_uv) {
                        if let Some(u) = is_unread {
                            row.is_unread = u;
                        }
                        if let Some(m) = marked_unread_manually {
                            row.marked_unread_manually = m;
                        }
                        if let Some(n) = unread_count {
                            row.unread_count = n;
                        }
                        if let Some(uv) = inc_uv {
                            row.unread_version = Some(uv.to_string());
                        }
                    }
                } else if !conv_id.is_empty() {
                    effect.refresh_threads = true;
                }
            }
            "presence.updated" => {
                if !conv_id.is_empty() {
                    let entries: Vec<DeskPresenceEntry> = ev
                        .data
                        .get("active_presence")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    if let Some(conv) = self.active_conv.as_mut().filter(|c| c.id == conv_id) {
                        conv.presence = entries.clone();
                    }
                    if let Some(row) = threads.iter_mut().find(|t| t.id == conv_id) {
                        row.presence = entries;
                    }
                    if selected_matches {
                        self.invalidate_sales_context();
                    }
                }
            }
            "thread.updated" | "conversation.updated" => {
                let handoff_state = ev.data.get("handoff_state").and_then(|v| v.as_str());
                let handoff_ver = ev.data.get("handoff_version").and_then(|v| v.as_i64());
                let lead_outcome = ev.data.get("lead_outcome").and_then(|v| v.as_str());
                let order_code = ev.data.get("order_code").and_then(|v| v.as_str());
                let tags_opt: Option<Vec<DeskTag>> = ev
                    .data
                    .get("tags")
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let has_assignment_update = ev.data.get("assigned_user_id").is_some()
                    || ev.data.get("assignment_reason").is_some()
                    || ev.data.get("is_night_shift_queued").is_some();
                let mut touched_known = false;
                if let Some(conv) = self.active_conv.as_mut().filter(|c| c.id == conv_id) {
                    touched_known = true;
                    let allow_ver = match (conv.handoff_version, handoff_ver) {
                        (Some(cur), Some(inc)) => inc >= cur,
                        _ => true,
                    };
                    if allow_ver {
                        if let Some(st) = handoff_state {
                            conv.handoff_state = st.to_string();
                        }
                        if let Some(ver) = handoff_ver {
                            conv.handoff_version = Some(ver);
                        }
                    }
                    if let Some(out) = lead_outcome {
                        conv.lead_outcome = out.to_string();
                    }
                    if let Some(oc) = order_code {
                        conv.order_code = oc.to_string();
                    }
                    if let Some(ref ts) = tags_opt {
                        conv.tags = ts.clone();
                    }
                    if has_assignment_update {
                        let asgn = conv.assignment.get_or_insert_with(DeskAssignmentInfo::default);
                        if let Some(v) = ev.data.get("assigned_user_id").and_then(|x| x.as_str()) {
                            asgn.assigned_user_id = v.to_string();
                        }
                        if let Some(v) = ev.data.get("assigned_display_name").and_then(|x| x.as_str()) {
                            asgn.assigned_display_name = v.to_string();
                        }
                        if let Some(v) = ev.data.get("assignment_reason").and_then(|x| x.as_str()) {
                            asgn.assignment_reason = v.to_string();
                        }
                        if let Some(v) = ev.data.get("handoff_reason").and_then(|x| x.as_str()) {
                            asgn.handoff_reason = v.to_string();
                        }
                        if let Some(v) = ev.data.get("is_night_shift_queued").and_then(|x| x.as_bool()) {
                            asgn.is_night_shift_queued = v;
                        }
                    }
                }
                if let Some(row) = threads.iter_mut().find(|t| t.id == conv_id) {
                    touched_known = true;
                    let allow_ver = match (row.handoff_version, handoff_ver) {
                        (Some(cur), Some(inc)) => inc >= cur,
                        _ => true,
                    };
                    if allow_ver {
                        if let Some(st) = handoff_state {
                            row.handoff_state = st.to_string();
                        }
                        if let Some(ver) = handoff_ver {
                            row.handoff_version = Some(ver);
                        }
                    }
                    if let Some(out) = lead_outcome {
                        row.lead_outcome = out.to_string();
                    }
                    if let Some(oc) = order_code {
                        row.order_code = oc.to_string();
                    }
                    if let Some(ref ts) = tags_opt {
                        row.tags = ts.clone();
                    }
                    if has_assignment_update {
                        let asgn = row.assignment.get_or_insert_with(DeskAssignmentInfo::default);
                        if let Some(v) = ev.data.get("assigned_user_id").and_then(|x| x.as_str()) {
                            asgn.assigned_user_id = v.to_string();
                        }
                        if let Some(v) = ev.data.get("assigned_display_name").and_then(|x| x.as_str()) {
                            asgn.assigned_display_name = v.to_string();
                        }
                        if let Some(v) = ev.data.get("assignment_reason").and_then(|x| x.as_str()) {
                            asgn.assignment_reason = v.to_string();
                        }
                        if let Some(v) = ev.data.get("handoff_reason").and_then(|x| x.as_str()) {
                            asgn.handoff_reason = v.to_string();
                        }
                        if let Some(v) = ev.data.get("is_night_shift_queued").and_then(|x| x.as_bool()) {
                            asgn.is_night_shift_queued = v;
                        }
                    }
                }
                let is_identity_link_ev = ev.data.get("link_id").is_some()
                    || matches!(
                        ev.data.get("kind").and_then(|v| v.as_str()),
                        Some("identity_link_updated") | Some("identity_link_proposed")
                    );
                if selected_matches && is_identity_link_ev {
                    self.active_customer_360 = None;
                    self.invalidate_sales_context();
                } else if selected_matches {
                    self.invalidate_sales_context();
                }
                if !touched_known
                    || ev.data.get("note_id").is_some()
                    || ev.data.get("link_id").is_some()
                    || ev.data.get("kind").is_some()
                {
                    effect.refresh_threads = true;
                    if selected_matches {
                        effect.refresh_active_messages = true;
                    }
                }
            }
            "sales_draft_updated" | "sales_appointment_updated" => {
                if selected_matches {
                    self.invalidate_sales_context();
                    effect.refresh_active_messages = true;
                }
            }
            "system.updated" => {
                self.invalidate_sales_context();
                effect.refresh_bootstrap = true;
                effect.refresh_threads = true;
            }
            _ => {
                effect.refresh_threads = true;
            }
        }
        effect
    }

    pub fn apply_sync_response(
        &mut self,
        resp: &DeskSyncResponse,
        threads: &mut Vec<DeskThread>,
    ) -> DeskSyncBatchEffect {
        let mut batch = DeskSyncBatchEffect::default();
        if !resp.ok {
            return batch;
        }
        self.pruned_through_cursor = resp.pruned_through_cursor;
        self.min_available_cursor = resp.min_available_cursor;
        if resp.resync_required {
            self.mark_resync_required(resp.latest_cursor);
            batch.resync_required = true;
            batch.resync_reason = resp.resync_reason.clone();
            batch.refresh_bootstrap = true;
            batch.refresh_threads = true;
            if self.selected_conv_id.is_some() {
                batch.refresh_active_messages = true;
            }
            return batch;
        }
        let saved_cursor = self.sync_cursor;
        for ev in &resp.events {
            let eff = self.apply_sync_event(ev, threads);
            if eff.applied {
                batch.applied_count = batch.applied_count.saturating_add(1);
            }
            batch.refresh_threads |= eff.refresh_threads;
            batch.refresh_active_messages |= eff.refresh_active_messages;
            batch.refresh_bootstrap |= eff.refresh_bootstrap;
        }
        if resp.filtered {
            self.sync_cursor = saved_cursor;
        } else if resp.next_cursor >= 0 {
            self.set_sync_cursor_monotonic(resp.next_cursor);
        }
        batch
    }

    pub fn on_sse_frame(&mut self, frame: &DeskSseFrame) -> DeskSseAction {
        let seq = frame.seq.or(frame.id);
        if frame.event_type == "resync" {
            self.sse_disconnected_since_resync = false;
            if let Some(s) = seq {
                self.last_seen_seq = Some(s);
            }
            return DeskSseAction::ResyncAll;
        }
        if frame.event_type == "connected" {
            return self.on_sse_event(true, seq, &frame.conv_id);
        }
        self.on_sse_event(false, seq, &frame.conv_id)
    }

    pub fn on_sse_event(
        &mut self,
        is_connected_init: bool,
        seq: Option<i64>,
        conv_id: &str,
    ) -> DeskSseAction {
        if is_connected_init {
            let reconnected = self.sse_disconnected_since_resync;
            self.sse_disconnected_since_resync = false;
            if let Some(s) = seq {
                let changed = match self.last_seen_seq {
                    Some(prev) => s != prev,
                    None => false,
                };
                self.last_seen_seq = Some(s);
                if !self.bootstrap_loaded || reconnected || changed {
                    return DeskSseAction::ResyncAll;
                }
                return DeskSseAction::IgnoreDuplicate;
            }
            if !self.bootstrap_loaded || reconnected {
                return DeskSseAction::ResyncAll;
            }
            return DeskSseAction::IgnoreDuplicate;
        }

        if !self.bootstrap_loaded {
            if let Some(s) = seq {
                self.last_seen_seq = Some(s);
            }
            return DeskSseAction::ResyncAll;
        }

        if let Some(s) = seq {
            if let Some(prev) = self.last_seen_seq {
                if s == prev {
                    return DeskSseAction::IgnoreDuplicate;
                }
                if s < prev || s > prev.saturating_add(1) {
                    self.last_seen_seq = Some(s);
                    return DeskSseAction::ResyncAll;
                }
            }
            self.last_seen_seq = Some(s);
        }
        DeskSseAction::RefreshTarget {
            conv_id: conv_id.to_string(),
        }
    }

    pub fn begin_fetch_threads(&mut self, filters_changed: bool) -> u64 {
        self.threads_req_seq = self.threads_req_seq.saturating_add(1);
        if filters_changed {
            self.threads_filter_seq = self.threads_req_seq;
            self.threads_has_more = false;
            self.threads_next_cursor = None;
            self.threads_loading = true;
            self.threads_loading_more = false;
            self.threads_loading_more_seq = None;
        }
        self.threads_req_seq
    }

    pub fn begin_load_more_threads(&mut self) -> Option<(u64, String)> {
        if !self.threads_has_more || self.threads_loading_more {
            return None;
        }
        let cursor = self
            .threads_next_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();
        self.threads_loading_more = true;
        self.threads_req_seq = self.threads_req_seq.saturating_add(1);
        self.threads_loading_more_seq = Some(self.threads_req_seq);
        Some((self.threads_req_seq, cursor))
    }

    pub fn accept_threads_response(&mut self, request_seq: u64) -> bool {
        if request_seq < self.threads_filter_seq || request_seq < self.last_applied_threads_seq {
            return false;
        }
        self.last_applied_threads_seq = request_seq;
        true
    }

    pub fn apply_threads_loaded(
        &mut self,
        request_seq: u64,
        append: bool,
        response: &DeskThreadsResponse,
    ) -> bool {
        if !response.ok {
            if append && self.threads_loading_more_seq == Some(request_seq) {
                self.threads_loading_more = false;
                self.threads_loading_more_seq = None;
            }
            return false;
        }
        if !self.accept_threads_response(request_seq) {
            return false;
        }
        self.threads_loading = false;
        self.threads_loading_more = false;
        self.threads_loading_more_seq = None;
        self.threads_has_more = response.has_more;
        self.threads_next_cursor = response
            .next_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        if let Some(stopped) = response.stop_all {
            self.stop_all = stopped;
        }
        if !append {
            if let Some(snap_cur) = response.sync_cursor.filter(|&c| c >= 0) {
                if self.sync_cursor.is_none() || self.sync_resync_pending {
                    self.sync_cursor = Some(snap_cur);
                    self.sync_resync_pending = false;
                }
            }
        }
        for thread in &response.threads {
            if thread_has_server_unresolved(thread) {
                self.server_unresolved_convs.insert(thread.id.clone());
            }
        }
        true
    }

    pub fn on_threads_fetch_failed(&mut self, request_seq: u64, append: bool) {
        if !append && request_seq >= self.threads_filter_seq {
            self.threads_loading = false;
        }
        if append && self.threads_loading_more_seq == Some(request_seq) {
            self.threads_loading_more = false;
            self.threads_loading_more_seq = None;
        }
    }

    pub fn clear_pending_mark_read(&mut self) {
        self.pending_mark_read = None;
    }

    pub fn clear_selection(&mut self) {
        self.selected_conv_id = None;
        self.active_conv = None;
        self.active_messages.clear();
        self.pending_out_of_order_updates.clear();
        self.active_customer_360 = None;
        self.active_sales_context = None;
        self.sales_mutation_in_flight.clear();
        self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
        self.sales_tool_req_seq = self.sales_tool_req_seq.saturating_add(1);
        self.messages_has_more_older = false;
        self.messages_older_cursor = None;
        self.messages_latest_cursor = None;
        self.loading_older_messages = false;
        self.loading_older_seq = None;
        self.pending_mark_read = None;
        self.selection_seq = self.selection_seq.saturating_add(1);
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        self.selection_min_msg_seq = self.messages_req_seq;
    }

    pub fn select_thread(&mut self, conv_id: String) -> u64 {
        let switched = self.selected_conv_id.as_deref() != Some(conv_id.as_str());
        if switched {
            self.active_conv = None;
            self.active_messages.clear();
            self.active_customer_360 = None;
            self.active_sales_context = None;
            self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
            self.messages_has_more_older = false;
            self.messages_older_cursor = None;
            self.messages_latest_cursor = None;
            self.loading_older_messages = false;
            self.loading_older_seq = None;
        }
        self.selected_conv_id = Some(conv_id.clone());
        self.selection_seq = self.selection_seq.saturating_add(1);
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        self.selection_min_msg_seq = self.messages_req_seq;
        self.pending_mark_read = Some((conv_id, self.selection_seq));
        self.messages_req_seq
    }

    pub fn begin_refresh_messages(&mut self) -> Option<(String, u64)> {
        let conv_id = self.selected_conv_id.clone()?;
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        Some((conv_id, self.messages_req_seq))
    }

    pub fn begin_delta_refresh_messages(
        &mut self,
        overlap: usize,
    ) -> Option<(String, u64, DeskMessagesFetchMode)> {
        let conv_id = self.selected_conv_id.clone()?;
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        let mode = match self
            .messages_latest_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(after)
                if self
                    .active_conv
                    .as_ref()
                    .is_some_and(|c| c.id == conv_id) =>
            {
                DeskMessagesFetchMode::Delta {
                    after: after.to_string(),
                    overlap,
                }
            }
            _ => DeskMessagesFetchMode::Initial,
        };
        Some((conv_id, self.messages_req_seq, mode))
    }

    pub fn begin_load_older_messages(&mut self) -> Option<(String, u64, DeskMessagesFetchMode)> {
        if !self.messages_has_more_older || self.loading_older_messages {
            return None;
        }
        let conv_id = self.selected_conv_id.clone()?;
        if !self
            .active_conv
            .as_ref()
            .is_some_and(|c| c.id == conv_id)
        {
            return None;
        }
        let before = self
            .messages_older_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();
        self.loading_older_messages = true;
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        self.loading_older_seq = Some(self.messages_req_seq);
        Some((
            conv_id,
            self.messages_req_seq,
            DeskMessagesFetchMode::Older { before },
        ))
    }

    pub fn on_messages_fetch_failed(
        &mut self,
        conv_id: &str,
        request_seq: u64,
        mode: &DeskMessagesFetchMode,
    ) {
        if matches!(mode, DeskMessagesFetchMode::Older { .. })
            && self.selected_conv_id.as_deref() == Some(conv_id)
            && self.loading_older_seq == Some(request_seq)
        {
            self.loading_older_messages = false;
            self.loading_older_seq = None;
        }
    }

    pub fn apply_messages_loaded(
        &mut self,
        request_seq: u64,
        detail: DeskThreadDetailResponse,
    ) -> MessagesLoadedEffect {
        self.apply_messages_loaded_with_mode(request_seq, &DeskMessagesFetchMode::Initial, detail)
    }

    pub fn apply_messages_loaded_with_mode(
        &mut self,
        request_seq: u64,
        mode: &DeskMessagesFetchMode,
        mut detail: DeskThreadDetailResponse,
    ) -> MessagesLoadedEffect {
        if !detail.ok {
            self.on_messages_fetch_failed(&detail.conversation.id, request_seq, mode);
            return MessagesLoadedEffect::IgnoredStale;
        }
        if self.selected_conv_id.as_deref() != Some(detail.conversation.id.as_str()) {
            return MessagesLoadedEffect::IgnoredStale;
        }
        if request_seq < self.selection_min_msg_seq {
            return MessagesLoadedEffect::IgnoredStale;
        }
        let is_older = matches!(mode, DeskMessagesFetchMode::Older { .. });
        let is_delta = matches!(mode, DeskMessagesFetchMode::Delta { .. }) || detail.delta;
        if !is_older && request_seq < self.last_applied_messages_seq {
            return MessagesLoadedEffect::IgnoredStale;
        }
        if is_older
            && !self
                .active_conv
                .as_ref()
                .is_some_and(|c| c.id == detail.conversation.id)
        {
            if self.loading_older_seq == Some(request_seq) {
                self.loading_older_messages = false;
                self.loading_older_seq = None;
            }
            return MessagesLoadedEffect::IgnoredStale;
        }

        if let Some(stopped) = detail.conversation.stop_all {
            self.stop_all = stopped;
        }
        if let Some(cur) = detail.sync_cursor.filter(|&c| c >= 0) {
            if self.sync_cursor.is_none() || self.sync_resync_pending {
                self.sync_cursor = Some(cur);
            }
        }

        let prev_last_message_id = self
            .active_conv
            .as_ref()
            .filter(|c| c.id == detail.conversation.id)
            .and_then(|c| c.last_message_id.clone());
        if detail.conversation.last_message_id.is_none() && (is_older || is_delta) {
            detail.conversation.last_message_id = prev_last_message_id;
        }

        if is_older {
            if self.loading_older_seq == Some(request_seq) {
                self.loading_older_messages = false;
                self.loading_older_seq = None;
            }
            self.messages_has_more_older = detail.has_more;
            self.messages_older_cursor = detail
                .next_cursor
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let older_is_fresher_than_conv = request_seq >= self.last_applied_messages_seq;
            merge_desk_messages_inner(
                &mut self.active_messages,
                detail.messages.clone(),
                true,
                !older_is_fresher_than_conv,
                &detail.delivery_updates,
            );
            if older_is_fresher_than_conv {
                self.record_server_unresolved(&detail.conversation);
                self.active_conv = Some(detail.conversation.clone());
            } else if let Some(cur_conv) = self.active_conv.clone() {
                detail.conversation = cur_conv;
            }
            return MessagesLoadedEffect::Applied {
                detail: Box::new(detail),
                mark_read: None,
                reconciled: None,
            };
        }

        let reconciled = self.reconcile_local_uncertain_from_receipt(
            &detail.conversation,
            detail.request_receipt.as_ref(),
        );

        self.last_applied_messages_seq = request_seq;
        if is_delta {
            merge_desk_messages(
                &mut self.active_messages,
                detail.messages.clone(),
                false,
                &detail.delivery_updates,
            );
            if let Some(cur) = detail
                .latest_cursor
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                self.messages_latest_cursor = Some(cur.to_string());
            }
            self.record_server_unresolved(&detail.conversation);
            self.active_conv = Some(detail.conversation.clone());
            self.active_customer_360 = detail.customer_360.clone();
            return MessagesLoadedEffect::Applied {
                detail: Box::new(detail),
                mark_read: None,
                reconciled,
            };
        }

        self.loading_older_messages = false;
        self.loading_older_seq = None;
        self.active_messages.clear();
        merge_desk_messages(
            &mut self.active_messages,
            detail.messages.clone(),
            false,
            &detail.delivery_updates,
        );
        self.messages_has_more_older = detail.has_more;
        self.messages_older_cursor = detail
            .next_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.messages_latest_cursor = detail
            .latest_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let mark_read = if self.pending_mark_read.as_ref()
            == Some(&(detail.conversation.id.clone(), self.selection_seq))
        {
            self.pending_mark_read = None;
            if self.connected
                && !detail.conversation.marked_unread_manually
                && (detail.conversation.last_message_id.is_some() || detail.messages.is_empty())
            {
                build_read_request_for_conversation(&detail.conversation)
            } else {
                None
            }
        } else {
            None
        };
        self.record_server_unresolved(&detail.conversation);
        self.active_conv = Some(detail.conversation.clone());
        self.active_customer_360 = detail.customer_360.clone();
        MessagesLoadedEffect::Applied {
            detail: Box::new(detail),
            mark_read,
            reconciled,
        }
    }

    fn reconcile_local_uncertain_from_receipt(
        &mut self,
        conv: &DeskThread,
        receipt: Option<&DeskRequestReceipt>,
    ) -> Option<UncertainReconcileEffect> {
        let rec = self.uncertain_sends.get(&conv.id)?;
        let r = receipt?;
        let r_req_id = r.client_request_id.trim();
        if r_req_id.is_empty() || r_req_id != rec.client_request_id {
            return None;
        }
        let status = r.delivery_status.trim().to_ascii_lowercase();
        match status.as_str() {
            "sent" => {
                if !r
                    .created_task_id
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    return None;
                }
                let removed = self.uncertain_sends.remove(&conv.id)?;
                self.pending_client_request_ids
                    .remove(&(conv.id.clone(), removed.action_kind));
                match removed.action_kind {
                    OutboundActionKind::SendMessage => {
                        if let Some(d) = self.drafts.get_mut(&conv.id) {
                            if d.text.trim() == removed.submitted_text
                                && d.media_asset_ids == removed.submitted_media_ids
                                && d.reply_to_id.trim() == removed.submitted_reply_to_id
                            {
                                d.text.clear();
                                d.media_asset_ids.clear();
                                d.reply_to_id.clear();
                            }
                        }
                        self.prune_empty_draft(&conv.id);
                    }
                    OutboundActionKind::PrivateReply => {
                        if let Some(d) = self.drafts.get_mut(&conv.id) {
                            if d.text.trim() == removed.submitted_text {
                                d.text.clear();
                            }
                        }
                        self.prune_empty_draft(&conv.id);
                    }
                    OutboundActionKind::ApproveDraft | OutboundActionKind::SpecCard => {}
                }
                Some(UncertainReconcileEffect::ReconciledSent {
                    notice: "Đã đối soát biên nhận: tin nhắn trước đã gửi thành công.".to_string(),
                })
            }
            "failed" | "blocked" => {
                let removed = self.uncertain_sends.remove(&conv.id)?;
                self.pending_client_request_ids
                    .remove(&(conv.id.clone(), removed.action_kind));
                let err_detail = r.delivery_error.trim();
                let error = if !err_detail.is_empty() {
                    format!("Đã đối soát biên nhận ({status}): {err_detail}")
                } else if status == "blocked" {
                    "Đã đối soát biên nhận: lệnh gửi trước đã bị chặn (giữ nguyên bản nháp)."
                        .to_string()
                } else {
                    "Đã đối soát biên nhận: lệnh gửi trước thất bại (giữ nguyên bản nháp)."
                        .to_string()
                };
                Some(UncertainReconcileEffect::ReconciledTerminalError { error })
            }
            _ => None,
        }
    }

    pub fn pending_uncertain_request_id(&self, conv_id: &str) -> Option<String> {
        self.uncertain_sends
            .get(conv_id)
            .map(|r| r.client_request_id.clone())
            .filter(|s| !s.trim().is_empty())
    }

    pub fn draft(&self, conv_id: &str) -> DeskDraft {
        self.drafts.get(conv_id).cloned().unwrap_or_default()
    }

    pub fn draft_mut(&mut self, conv_id: &str) -> &mut DeskDraft {
        let draft = self.drafts.entry(conv_id.to_string()).or_default();
        if draft.is_empty() {
            draft.reply_versions = self.active_conv.as_ref().filter(|c| c.id == conv_id)
                .map(|c| (c.context_version, c.handoff_version));
        }
        draft
    }

    pub fn prune_empty_draft(&mut self, conv_id: &str) {
        if let Some(d) = self.drafts.get(conv_id) {
            if d.is_empty() {
                self.drafts.remove(conv_id);
            }
        }
    }

    pub fn insert_draft_emoji(&mut self, conv_id: &str, emoji: &str) -> bool {
        if emoji.is_empty() || self.is_sending(conv_id) {
            return false;
        }
        self.draft_mut(conv_id).text.push_str(emoji);
        true
    }

    pub fn is_sending(&self, conv_id: &str) -> bool {
        self.in_flight_sends.contains_key(conv_id)
    }

    pub fn is_handoff_in_flight(&self, conv_id: &str) -> bool {
        self.in_flight_handoffs.contains(conv_id)
    }

    pub fn uncertain_record(&self, conv_id: &str) -> Option<&UncertainSendRecord> {
        self.uncertain_sends.get(conv_id)
    }

    pub fn is_uncertain_blocked(&self, conv_id: &str) -> bool {
        if self.uncertain_sends.contains_key(conv_id) {
            return true;
        }
        self.active_conv
            .as_ref()
            .filter(|c| c.id == conv_id)
            .is_some_and(|c| {
                c.has_unresolved_send
                    || c.previous_send_uncertain
                    || c.unresolved_send_task.as_ref().is_some_and(|t| {
                        matches!(
                            t.status.as_str(),
                            "UNCERTAIN" | "QUARANTINED_RESTORE" | "SENDING"
                        )
                    })
            })
    }

    fn record_server_unresolved(&mut self, thread: &DeskThread) {
        if thread_has_server_unresolved(thread) {
            self.server_unresolved_convs.insert(thread.id.clone());
        } else {
            self.server_unresolved_convs.remove(&thread.id);
        }
    }

    pub fn acknowledge_local_uncertain(&mut self, conv_id: &str) -> bool {
        let server_unresolved = self.server_unresolved_convs.contains(conv_id)
            || match self.active_conv.as_ref().filter(|c| c.id == conv_id) {
                Some(c) => thread_has_server_unresolved(c),
                None => true,
            };
        if server_unresolved {
            return false;
        }
        self.uncertain_sends.remove(conv_id).is_some()
    }

    fn require_active_send_context(&self, conv_id: &str) -> Result<&DeskThread, DeskSendBlockReason> {
        if !self.connected {
            return Err(DeskSendBlockReason::Disconnected);
        }
        if !self.bootstrap_loaded {
            return Err(DeskSendBlockReason::BootstrapNotReady);
        }
        if self.stop_all {
            return Err(DeskSendBlockReason::StopAllActive);
        }
        if self.selected_conv_id.as_deref() != Some(conv_id) {
            return Err(DeskSendBlockReason::ActiveThreadMismatch);
        }
        let conv = self
            .active_conv
            .as_ref()
            .filter(|c| c.id == conv_id)
            .ok_or(DeskSendBlockReason::ActiveThreadMismatch)?;
        if self.in_flight_sends.contains_key(conv_id) {
            return Err(DeskSendBlockReason::SendInFlight);
        }
        if self.is_uncertain_blocked(conv_id) {
            return Err(DeskSendBlockReason::UncertainPending);
        }
        Ok(conv)
    }

    pub fn quote_target(&self, id: &str) -> Option<&DeskMessage> {
        let mut rows = self.active_messages.iter().filter(|m| m.id == id);
        let msg = rows.next()?;
        (rows.next().is_none() && msg.can_quote && !msg.is_recalled && !id.trim().is_empty())
            .then_some(msg)
    }

    pub fn set_draft_reply_to(
        &mut self,
        conv_id: &str,
        msg_id: &str,
    ) -> Result<(), DeskSendBlockReason> {
        let clean = msg_id.trim();
        if clean.is_empty() {
            return Err(DeskSendBlockReason::InvalidQuoteTarget);
        }
        let conv = self.require_active_send_context(conv_id)?;
        if !conv.capabilities.quote {
            return Err(DeskSendBlockReason::CapabilityDisabled("quote"));
        }
        if self.quote_target(clean).is_none() {
            return Err(DeskSendBlockReason::InvalidQuoteTarget);
        }
        self.draft_mut(conv_id).reply_to_id = clean.to_string();
        Ok(())
    }

    pub fn clear_draft_reply_to(&mut self, conv_id: &str) {
        if let Some(d) = self.drafts.get_mut(conv_id) {
            d.reply_to_id.clear();
        }
        self.prune_empty_draft(conv_id);
    }

    pub fn check_send_message(&self, conv_id: &str) -> Result<DeskDraft, DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        let draft = self.draft(conv_id);
        let has_text = !draft.text.trim().is_empty();
        let has_media = !draft.media_asset_ids.is_empty();
        let reply_id = draft.reply_to_id.trim();
        let has_quote = !reply_id.is_empty();
        if !has_text && !has_media {
            return Err(DeskSendBlockReason::EmptyPayload);
        }
        if draft.media_asset_ids.len() > MAX_MEDIA_ATTACHMENTS {
            return Err(DeskSendBlockReason::TooManyMedia);
        }
        if has_text && !conv.capabilities.send_text {
            return Err(DeskSendBlockReason::CapabilityDisabled("send_text"));
        }
        if has_media {
            let has_file = draft
                .media_asset_ids
                .iter()
                .any(|id| self.is_file_asset(id));
            let has_image = draft
                .media_asset_ids
                .iter()
                .any(|id| !self.is_file_asset(id));
            if has_file && !conv.capabilities.supports_file() {
                return Err(DeskSendBlockReason::CapabilityDisabled("send_file"));
            }
            if has_image && !conv.capabilities.supports_image() {
                return Err(DeskSendBlockReason::CapabilityDisabled("send_media"));
            }
        }
        if has_quote {
            if has_media {
                return Err(DeskSendBlockReason::QuoteWithMediaUnsupported);
            }
            if !conv.capabilities.quote {
                return Err(DeskSendBlockReason::CapabilityDisabled("quote"));
            }
            if !has_text {
                return Err(DeskSendBlockReason::EmptyPayload);
            }
            if self.quote_target(reply_id).is_none() {
                return Err(DeskSendBlockReason::InvalidQuoteTarget);
            }
        }
        Ok(draft)
    }

    pub fn check_attach_media(&self, conv_id: &str) -> Result<(), DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        if !conv.capabilities.supports_image() {
            return Err(DeskSendBlockReason::CapabilityDisabled("send_media"));
        }
        Ok(())
    }

    pub fn check_attach_file(&self, conv_id: &str) -> Result<(), DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        if !conv.capabilities.supports_file() {
            return Err(DeskSendBlockReason::CapabilityDisabled("send_file"));
        }
        Ok(())
    }

    pub fn check_approve_draft(&self, conv_id: &str) -> Result<(String, i64, i64), DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        if conv.handoff_state == "HUMAN_ACTIVE" {
            return Err(DeskSendBlockReason::HumanActiveBlocksAi);
        }
        if !conv.capabilities.approve_draft {
            return Err(DeskSendBlockReason::CapabilityDisabled("approve_draft"));
        }
        let text = conv.ai_draft_text.trim().to_string();
        if text.is_empty() {
            return Err(DeskSendBlockReason::EmptyPayload);
        }
        let hv = conv.handoff_version.ok_or(DeskSendBlockReason::MissingVersion)?;
        let cv = conv.context_version.ok_or(DeskSendBlockReason::MissingVersion)?;
        Ok((text, hv, cv))
    }

    pub fn check_private_reply(&self, conv_id: &str) -> Result<(String, String), DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        if !conv.capabilities.private_reply {
            return Err(DeskSendBlockReason::CapabilityDisabled("private_reply"));
        }
        let draft = self.draft(conv_id);
        let text = draft.text.trim().to_string();
        if text.is_empty() {
            return Err(DeskSendBlockReason::EmptyPayload);
        }
        let comment_id = conv
            .latest_comment_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(DeskSendBlockReason::MissingCommentId)?
            .to_string();
        Ok((text, comment_id))
    }

    pub fn check_send_spec_card(&self, conv_id: &str, sku: &str) -> Result<String, DeskSendBlockReason> {
        let conv = self.require_active_send_context(conv_id)?;
        if !conv.capabilities.spec_card {
            return Err(DeskSendBlockReason::CapabilityDisabled("spec_card"));
        }
        let clean_sku = sku.trim().to_string();
        if clean_sku.is_empty() {
            return Err(DeskSendBlockReason::EmptyPayload);
        }
        Ok(clean_sku)
    }

    pub fn check_set_handoff(&self, conv_id: &str, target_state: &str) -> Result<i64, DeskSendBlockReason> {
        if !self.connected {
            return Err(DeskSendBlockReason::Disconnected);
        }
        if !self.bootstrap_loaded {
            return Err(DeskSendBlockReason::BootstrapNotReady);
        }
        if self.selected_conv_id.as_deref() != Some(conv_id) {
            return Err(DeskSendBlockReason::ActiveThreadMismatch);
        }
        let conv = self
            .active_conv
            .as_ref()
            .filter(|c| c.id == conv_id)
            .ok_or(DeskSendBlockReason::ActiveThreadMismatch)?;
        if self.in_flight_handoffs.contains(conv_id) {
            return Err(DeskSendBlockReason::HandoffInFlight);
        }
        if !matches!(
            target_state,
            "AI_AUTO" | "AI_DRAFT" | "HUMAN_ACTIVE" | "WAITING_HUMAN"
        ) {
            return Err(DeskSendBlockReason::InvalidHandoffState);
        }
        conv.handoff_version.ok_or(DeskSendBlockReason::MissingVersion)
    }

    fn stable_client_request_id(
        &mut self,
        conv_id: &str,
        kind: OutboundActionKind,
        fingerprint: String,
    ) -> String {
        let key = (conv_id.to_string(), kind);
        if let Some(existing) = self.pending_client_request_ids.get(&key) {
            if existing.fingerprint == fingerprint
                && is_valid_client_request_id(&existing.client_request_id)
            {
                return existing.client_request_id.clone();
            }
        }
        self.next_request_nonce = self.next_request_nonce.saturating_add(1);
        let id = generate_client_request_id(kind, conv_id, &fingerprint, self.next_request_nonce);
        self.pending_client_request_ids.insert(
            key,
            PendingClientRequestId {
                fingerprint,
                client_request_id: id.clone(),
            },
        );
        id
    }

    pub fn prepare_send_message(
        &mut self,
        conv_id: &str,
        sender_name: &str,
    ) -> Result<DeskSendMessageRequest, DeskSendBlockReason> {
        let draft = self.check_send_message(conv_id)?;
        let text = draft.text.trim().to_string();
        let media_asset_ids = draft.media_asset_ids;
        let reply_clean = draft.reply_to_id.trim().to_string();
        let reply_to_id = if reply_clean.is_empty() {
            None
        } else {
            Some(reply_clean.clone())
        };
        let fingerprint = compute_payload_fingerprint(&[
            "send",
            conv_id,
            &text,
            &media_asset_ids.join(","),
            &reply_clean,
        ]);
        let client_request_id =
            self.stable_client_request_id(conv_id, OutboundActionKind::SendMessage, fingerprint);
        self.in_flight_sends.insert(
            conv_id.to_string(),
            InFlightSend {
                action_kind: OutboundActionKind::SendMessage,
                client_request_id: client_request_id.clone(),
                submitted_text: text.clone(),
                submitted_media_ids: media_asset_ids.clone(),
                submitted_reply_to_id: reply_clean,
            },
        );
        let (expected_context_version, expected_handoff_version) = draft.reply_versions.or_else(|| {
            self.active_conv.as_ref().filter(|c| c.id == conv_id)
                .map(|c| (c.context_version, c.handoff_version))
        }).unwrap_or_default();
        Ok(DeskSendMessageRequest {
            conv_id: conv_id.to_string(),
            text,
            sender_name: normalize_sender_name(sender_name),
            approve_draft: false,
            media_asset_ids,
            reply_to_id,
            client_request_id,
            expected_handoff_version,
            expected_context_version,
        })
    }

    pub fn prepare_approve_draft(
        &mut self,
        conv_id: &str,
        sender_name: &str,
    ) -> Result<DeskSendMessageRequest, DeskSendBlockReason> {
        let (text, hv, cv) = self.check_approve_draft(conv_id)?;
        let hv_s = hv.to_string();
        let cv_s = cv.to_string();
        let fingerprint = compute_payload_fingerprint(&["approve", conv_id, &text, &hv_s, &cv_s]);
        let client_request_id =
            self.stable_client_request_id(conv_id, OutboundActionKind::ApproveDraft, fingerprint);
        self.in_flight_sends.insert(
            conv_id.to_string(),
            InFlightSend {
                action_kind: OutboundActionKind::ApproveDraft,
                client_request_id: client_request_id.clone(),
                submitted_text: text.clone(),
                submitted_media_ids: Vec::new(),
                submitted_reply_to_id: String::new(),
            },
        );
        Ok(DeskSendMessageRequest {
            conv_id: conv_id.to_string(),
            text,
            sender_name: normalize_sender_name(sender_name),
            approve_draft: true,
            media_asset_ids: Vec::new(),
            reply_to_id: None,
            client_request_id,
            expected_handoff_version: Some(hv),
            expected_context_version: Some(cv),
        })
    }

    pub fn prepare_private_reply(
        &mut self,
        conv_id: &str,
        sender_name: &str,
    ) -> Result<DeskPrivateReplyRequest, DeskSendBlockReason> {
        let (text, comment_id) = self.check_private_reply(conv_id)?;
        let fingerprint =
            compute_payload_fingerprint(&["private", conv_id, &comment_id, &text]);
        let client_request_id =
            self.stable_client_request_id(conv_id, OutboundActionKind::PrivateReply, fingerprint);
        self.in_flight_sends.insert(
            conv_id.to_string(),
            InFlightSend {
                action_kind: OutboundActionKind::PrivateReply,
                client_request_id: client_request_id.clone(),
                submitted_text: text.clone(),
                submitted_media_ids: Vec::new(),
                submitted_reply_to_id: String::new(),
            },
        );
        Ok(DeskPrivateReplyRequest {
            conv_id: conv_id.to_string(),
            text,
            comment_id,
            sender_name: normalize_sender_name(sender_name),
            client_request_id,
        })
    }

    pub fn prepare_send_spec_card(
        &mut self,
        conv_id: &str,
        sku: &str,
        sender_name: &str,
    ) -> Result<DeskSpecCardRequest, DeskSendBlockReason> {
        self.prepare_send_spec_card_verified(conv_id, sku, sender_name, None, None)
    }

    pub fn prepare_send_spec_card_verified(
        &mut self,
        conv_id: &str,
        sku: &str,
        sender_name: &str,
        expected_price_vnd: Option<i64>,
        expected_item_version: Option<String>,
    ) -> Result<DeskSpecCardRequest, DeskSendBlockReason> {
        let clean_sku = self.check_send_spec_card(conv_id, sku)?;
        let price_tag = expected_price_vnd.map(|p| p.to_string()).unwrap_or_default();
        let ver_tag = expected_item_version.as_deref().unwrap_or("");
        let fingerprint =
            compute_payload_fingerprint(&["spec", conv_id, &clean_sku, &price_tag, ver_tag]);
        let client_request_id =
            self.stable_client_request_id(conv_id, OutboundActionKind::SpecCard, fingerprint);
        self.in_flight_sends.insert(
            conv_id.to_string(),
            InFlightSend {
                action_kind: OutboundActionKind::SpecCard,
                client_request_id: client_request_id.clone(),
                submitted_text: clean_sku.clone(),
                submitted_media_ids: Vec::new(),
                submitted_reply_to_id: String::new(),
            },
        );
        Ok(DeskSpecCardRequest {
            conv_id: conv_id.to_string(),
            sku: clean_sku,
            sender_name: normalize_sender_name(sender_name),
            client_request_id,
            expected_price_vnd,
            expected_item_version,
        })
    }

    /// Allocate a monotonic sequence number for loading in-context sales data.
    pub fn begin_fetch_sales_context(&mut self) -> u64 {
        self.sales_context_req_seq = self.sales_context_req_seq.saturating_add(1);
        self.sales_context_req_seq
    }

    /// Allocate a monotonic sequence number for compare/installment requests.
    pub fn next_sales_tool_seq(&mut self) -> u64 {
        self.sales_tool_req_seq = self.sales_tool_req_seq.saturating_add(1);
        self.sales_tool_req_seq
    }

    /// Apply a fetched sales context only if thread, request sequence, principal, and source account match.
    pub fn apply_sales_context_loaded(
        &mut self,
        conv_id: &str,
        request_seq: u64,
        current_principal_id: &str,
        event_principal_id: &str,
        ctx: DeskSalesContextResponse,
    ) -> bool {
        if request_seq != self.sales_context_req_seq {
            return false;
        }
        if self.selected_conv_id.as_deref() != Some(conv_id) {
            return false;
        }
        if current_principal_id != event_principal_id {
            return false;
        }
        if ctx.conversation_id != conv_id {
            return false;
        }
        if let Some(active) = &self.active_conv {
            if active.id == conv_id
                && !active.account_id.is_empty()
                && !ctx.account_id.is_empty()
                && active.account_id != ctx.account_id
            {
                return false;
            }
        }
        self.stop_all = ctx.stop_all;
        self.active_sales_context = Some(ctx);
        true
    }

    /// Return a stable idempotency key for confirming a specific draft version and price.
    /// Reuses the same key across retries/failures and rotates when version or quoted price changes.
    pub fn stable_draft_confirm_key(
        &mut self,
        conv_id: &str,
        draft_id: &str,
        version: i64,
        price_vnd: i64,
    ) -> String {
        let bucket = format!("{conv_id}:{draft_id}:v{version}:p{price_vnd}");
        if let Some(existing) = self.draft_confirm_keys.get(&bucket) {
            return existing.clone();
        }
        self.next_request_nonce = self.next_request_nonce.saturating_add(1);
        let key = format!("desk_ord_{}_{}_{}", draft_id, version, self.next_request_nonce);
        self.draft_confirm_keys.insert(bucket, key.clone());
        key
    }

    /// Prevent duplicate in-flight mutations on the same sales entity key.
    pub fn begin_sales_mutation(&mut self, key: &str) -> bool {
        self.sales_mutation_in_flight.insert(key.to_string())
    }

    pub fn finish_sales_mutation(&mut self, key: &str) {
        self.sales_mutation_in_flight.remove(key);
    }

    pub fn is_sales_mutation_in_flight(&self, key: &str) -> bool {
        self.sales_mutation_in_flight.contains(key)
    }

    pub fn prepare_set_handoff(
        &mut self,
        conv_id: &str,
        target_state: &str,
    ) -> Result<DeskHandoffRequest, DeskSendBlockReason> {
        let expected_handoff_version = self.check_set_handoff(conv_id, target_state)?;
        self.in_flight_handoffs.insert(conv_id.to_string());
        Ok(DeskHandoffRequest {
            conv_id: conv_id.to_string(),
            state: target_state.to_string(),
            expected_handoff_version,
        })
    }

    pub fn apply_send_result(
        &mut self,
        conv_id: &str,
        action_kind: OutboundActionKind,
        client_request_id: &str,
        outcome: DeskPostOutcome,
    ) -> SendResultEffect {
        let inflight = match self.in_flight_sends.get(conv_id) {
            Some(entry) if entry.client_request_id == client_request_id => {
                self.in_flight_sends.remove(conv_id)
            }
            _ => None,
        };
        if outcome.stop_all_triggered {
            self.stop_all = true;
        }
        match outcome.outcome {
            DeskDeliveryOutcome::Sent | DeskDeliveryOutcome::Queued => {
                self.pending_client_request_ids
                    .remove(&(conv_id.to_string(), action_kind));
                match action_kind {
                    OutboundActionKind::SendMessage => {
                        if let Some(in_f) = inflight {
                            if let Some(d) = self.drafts.get_mut(conv_id) {
                                if d.text.trim() == in_f.submitted_text
                                    && d.media_asset_ids == in_f.submitted_media_ids
                                    && d.reply_to_id.trim() == in_f.submitted_reply_to_id
                                {
                                    d.text.clear();
                                    d.media_asset_ids.clear();
                                    d.reply_to_id.clear();
                                }
                            }
                            self.prune_empty_draft(conv_id);
                        }
                    }
                    OutboundActionKind::PrivateReply => {
                        if let Some(in_f) = inflight {
                            if let Some(d) = self.drafts.get_mut(conv_id) {
                                if d.text.trim() == in_f.submitted_text {
                                    d.text.clear();
                                }
                            }
                            self.prune_empty_draft(conv_id);
                        }
                    }
                    OutboundActionKind::ApproveDraft => {
                        if let Some(conv) = self.active_conv.as_mut() {
                            if conv.id == conv_id {
                                conv.ai_draft_text.clear();
                            }
                        }
                    }
                    OutboundActionKind::SpecCard => {}
                }
                let notice = match (action_kind, outcome.outcome) {
                    (OutboundActionKind::PrivateReply, DeskDeliveryOutcome::Sent) => {
                        "Đã nhắn riêng Messenger từ bình luận.".to_string()
                    }
                    (OutboundActionKind::PrivateReply, _) => {
                        "Đã xếp hàng nhắn riêng Messenger từ bình luận.".to_string()
                    }
                    (OutboundActionKind::SpecCard, DeskDeliveryOutcome::Sent) => {
                        "Đã gửi Spec-Card thành công.".to_string()
                    }
                    (OutboundActionKind::SpecCard, _) => {
                        "Đã xếp hàng gửi Spec-Card.".to_string()
                    }
                    (OutboundActionKind::ApproveDraft, DeskDeliveryOutcome::Sent) => {
                        "Đã duyệt và gửi bản nháp AI.".to_string()
                    }
                    (OutboundActionKind::ApproveDraft, _) => {
                        "Đã duyệt bản nháp AI và đưa vào hàng đợi gửi.".to_string()
                    }
                    (OutboundActionKind::SendMessage, DeskDeliveryOutcome::Sent) => {
                        "Đã gửi tin nhắn.".to_string()
                    }
                    (OutboundActionKind::SendMessage, _) => {
                        "Đã xếp hàng gửi tin nhắn.".to_string()
                    }
                };
                SendResultEffect::Delivered {
                    notice,
                    refresh_conv: true,
                }
            }
            DeskDeliveryOutcome::Uncertain => {
                let (submitted_text, submitted_media_ids, submitted_reply_to_id) = match inflight {
                    Some(in_f) => (
                        in_f.submitted_text,
                        in_f.submitted_media_ids,
                        in_f.submitted_reply_to_id,
                    ),
                    None => (String::new(), Vec::new(), String::new()),
                };
                let detail = if outcome.detail.trim().is_empty() {
                    "Trạng thái gửi chưa rõ kết quả (UNCERTAIN) — không tự gửi lại, hãy bấm Làm mới để đối soát biên nhận."
                        .to_string()
                } else {
                    format!(
                        "Gửi chưa rõ kết quả (UNCERTAIN): {}. Giữ nguyên bản nháp, không tự gửi lại.",
                        outcome.detail.trim()
                    )
                };
                self.uncertain_sends.insert(
                    conv_id.to_string(),
                    UncertainSendRecord {
                        action_kind,
                        client_request_id: client_request_id.to_string(),
                        detail: detail.clone(),
                        submitted_text,
                        submitted_media_ids,
                        submitted_reply_to_id,
                    },
                );
                SendResultEffect::Uncertain {
                    error: detail,
                    refresh_conv: true,
                }
            }
            DeskDeliveryOutcome::Failed | DeskDeliveryOutcome::Blocked => {
                if outcome.version_conflict && inflight.is_some() {
                    if let Some(draft) = self.drafts.get_mut(conv_id) {
                        draft.reply_versions = None;
                    }
                }
                let error = if !outcome.detail.trim().is_empty() {
                    format!("Gửi thất bại: {}", outcome.detail.trim())
                } else if outcome.version_conflict {
                    "Hội thoại đã thay đổi phiên bản (HTTP 409) — giữ nguyên bản nháp và tải lại."
                        .to_string()
                } else if outcome.stop_all_triggered {
                    "STOP_ALL đang bật — lệnh gửi bị chặn, đã giữ lại bản nháp.".to_string()
                } else if outcome.http_status > 0 {
                    format!(
                        "Gửi thất bại (HTTP {}) — đã giữ lại bản nháp.",
                        outcome.http_status
                    )
                } else {
                    "Gửi thất bại — đã giữ lại bản nháp.".to_string()
                };
                SendResultEffect::Failed {
                    error,
                    refresh_conv: outcome.version_conflict || outcome.stop_all_triggered,
                    refresh_bootstrap: outcome.stop_all_triggered,
                }
            }
        }
    }

    pub fn apply_handoff_result(&mut self, res: &DeskHandoffOutcome) {
        self.in_flight_handoffs.remove(&res.conv_id);
        if res.ok {
            if let Some(conv) = self.active_conv.as_mut() {
                if conv.id == res.conv_id {
                    if let Some(st) = &res.handoff_state {
                        conv.handoff_state = st.clone();
                    }
                    if let Some(ver) = res.handoff_version {
                        conv.handoff_version = Some(ver);
                    }
                }
            }
        }
    }

    pub fn apply_read_result(&mut self, res: &DeskReadOutcome) {
        if res.ok && !res.conflict {
            if let Some(conv) = self.active_conv.as_mut() {
                if conv.id == res.conv_id {
                    conv.is_unread = res.is_unread.unwrap_or(false);
                    conv.unread_count = res.unread_count.unwrap_or(0);
                    conv.marked_unread_manually = res.marked_unread_manually.unwrap_or(false);
                    if res.unread_version.is_some() {
                        conv.unread_version = res.unread_version.clone();
                    }
                }
            }
        }
    }

    pub fn migrate_draft(&mut self, from_conv_id: &str, to_conv_id: &str) {
        if from_conv_id == to_conv_id || to_conv_id.trim().is_empty() {
            return;
        }
        let Some(old) = self.drafts.remove(from_conv_id) else {
            return;
        };
        if old.is_empty() {
            return;
        }
        let target = self.drafts.entry(to_conv_id.to_string()).or_default();
        if target.text.trim().is_empty() && !old.text.is_empty() {
            target.text = old.text;
        }
        for mid in old.media_asset_ids {
            if target.media_asset_ids.len() < MAX_MEDIA_ATTACHMENTS
                && !target.media_asset_ids.contains(&mid)
            {
                target.media_asset_ids.push(mid);
            }
        }
        self.prune_empty_draft(to_conv_id);
    }

    pub fn apply_ensured_zalo_thread(
        &mut self,
        native_conv_id: &str,
        thread: DeskThread,
        messages: Vec<DeskMessage>,
    ) -> bool {
        self.apply_ensured_zalo_thread_with_pagination(
            native_conv_id,
            thread,
            DeskEnsuredThreadPage {
                messages,
                ..Default::default()
            },
        )
    }

    pub fn apply_ensured_zalo_thread_with_pagination(
        &mut self,
        native_conv_id: &str,
        thread: DeskThread,
        page: DeskEnsuredThreadPage,
    ) -> bool {
        self.migrate_draft(native_conv_id, &thread.id);
        self.record_server_unresolved(&thread);
        if self.selected_conv_id.as_deref() != Some(native_conv_id) {
            return false;
        }
        self.selected_conv_id = Some(thread.id.clone());
        self.selection_seq = self.selection_seq.saturating_add(1);
        self.messages_req_seq = self.messages_req_seq.saturating_add(1);
        self.selection_min_msg_seq = self.messages_req_seq;
        self.last_applied_messages_seq = self.messages_req_seq;
        self.messages_has_more_older = page.has_more;
        self.messages_older_cursor = page
            .next_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.messages_latest_cursor = page
            .latest_cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.loading_older_messages = false;
        self.loading_older_seq = None;
        self.pending_mark_read = None;
        if let Some(stopped) = thread.stop_all {
            self.stop_all = stopped;
        }
        self.active_messages.clear();
        merge_desk_messages(
            &mut self.active_messages,
            page.messages,
            false,
            &page.delivery_updates,
        );
        self.active_conv = Some(thread);
        true
    }
}

pub fn normalize_sender_name(sender_name: &str) -> String {
    let trimmed = sender_name.trim();
    if trimmed.is_empty() {
        "Sale".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

pub fn is_valid_client_request_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_CLIENT_REQUEST_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn compute_payload_fingerprint(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hex_encode(&hasher.finalize())
}

fn generate_client_request_id(
    kind: OutboundActionKind,
    conv_id: &str,
    fingerprint: &str,
    nonce: u64,
) -> String {
    let mut rand_bytes = [0u8; 8];
    if getrandom::fill(&mut rand_bytes).is_err() {
        let mut fallback = Sha256::new();
        fallback.update(conv_id.as_bytes());
        fallback.update(nonce.to_le_bytes());
        let digest = fallback.finalize();
        rand_bytes.copy_from_slice(&digest[..8]);
    }
    let rand_hex = hex_encode(&rand_bytes);
    let fp_prefix: String = fingerprint.chars().take(16).collect();
    let candidate = format!("{}_{}_{}", kind.key_prefix(), rand_hex, fp_prefix);
    candidate.chars().take(MAX_CLIENT_REQUEST_ID_LEN).collect()
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn build_read_request_for_conversation(conv: &DeskThread) -> Option<DeskReadRequest> {
    if !conv.is_unread && conv.unread_count == 0 {
        return None;
    }
    let expected_context_version = conv.context_version?;
    let last_seen_message_id = conv
        .last_message_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    Some(DeskReadRequest {
        conv_id: conv.id.clone(),
        expected_context_version,
        expected_unread_version: conv.unread_version.clone(),
        last_seen_message_id,
    })
}

/// Build an automatic read-acknowledgement request ONLY when:
/// - the Desk window is focused,
/// - the chat stream is at the bottom (user is viewing the latest loaded messages),
/// - the thread is not manually marked unread (`marked_unread_manually == false`),
/// - the thread is a Bridge thread with unread state, and
/// - at least one rendered message is present in `active_messages` (acknowledging up to the
///   last rendered message ID rather than an unloaded `conv.last_message_id`).
pub fn build_visible_read_request(
    conv: &DeskThread,
    active_messages: &[DeskMessage],
    window_focused: bool,
    at_bottom: bool,
) -> Option<DeskReadRequest> {
    if !window_focused
        || !at_bottom
        || conv.marked_unread_manually
        || is_native_zalo_conv_id(&conv.id)
        || (!conv.is_unread && conv.unread_count == 0)
    {
        return None;
    }
    let expected_context_version = conv.context_version?;
    let last_rendered_id = active_messages.iter().rev().find_map(|m| {
        let id = m.id.trim();
        (!id.is_empty()).then(|| id.to_string())
    })?;
    Some(DeskReadRequest {
        conv_id: conv.id.clone(),
        expected_context_version,
        expected_unread_version: conv.unread_version.clone(),
        last_seen_message_id: Some(last_rendered_id),
    })
}

pub fn build_threads_query_params(
    query: &ThreadQuery,
    limit: usize,
) -> Vec<(&'static str, String)> {
    let limit = if query.cursor.is_none() {
        limit.max(query.refresh_window).min(200)
    } else {
        limit
    };
    let mut params: Vec<(&'static str, String)> = vec![("limit", limit.to_string())];
    if !query.channel.trim().is_empty() {
        params.push(("channel", query.channel.trim().to_string()));
    }
    if !query.peer.trim().is_empty() {
        params.push(("peer", query.peer.trim().to_string()));
    }
    if !query.account_id.trim().is_empty() {
        params.push(("account_id", query.account_id.trim().to_string()));
    }
    if !query.who.trim().is_empty() {
        params.push(("who", query.who.trim().to_string()));
    }
    if !query.bucket.trim().is_empty() {
        params.push(("bucket", query.bucket.trim().to_string()));
    }
    if !query.handoff.trim().is_empty() {
        params.push(("handoff", query.handoff.trim().to_string()));
    }
    if !query.outcome.trim().is_empty() {
        params.push(("outcome", query.outcome.trim().to_string()));
    }
    if !query.q.trim().is_empty() {
        params.push(("q", query.q.trim().to_string()));
    }
    if query.unread_only {
        params.push(("unread_only", "true".into()));
    }
    if let Some(cur) = query
        .cursor
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        params.push(("cursor", cur.to_string()));
    }
    params
}

pub fn build_fetch_messages_query(limit: usize) -> Vec<(&'static str, String)> {
    build_fetch_messages_query_with_mode(limit, &DeskMessagesFetchMode::Initial)
}

pub fn build_fetch_messages_query_with_mode(
    limit: usize,
    mode: &DeskMessagesFetchMode,
) -> Vec<(&'static str, String)> {
    build_fetch_messages_query_with_receipt(limit, mode, None)
}

pub fn build_fetch_messages_query_with_receipt(
    limit: usize,
    mode: &DeskMessagesFetchMode,
    client_request_id: Option<&str>,
) -> Vec<(&'static str, String)> {
    let mut params = vec![("limit", limit.to_string())];
    match mode {
        DeskMessagesFetchMode::Initial => {}
        DeskMessagesFetchMode::Older { before } => {
            if !before.trim().is_empty() {
                params.push(("before", before.trim().to_string()));
            }
        }
        DeskMessagesFetchMode::Delta { after, overlap } => {
            if !after.trim().is_empty() {
                params.push(("after", after.trim().to_string()));
            }
            if *overlap > 0 {
                params.push(("overlap", overlap.to_string()));
            }
        }
    }
    if let Some(req_id) = client_request_id
        .map(str::trim)
        .filter(|s| is_valid_client_request_id(s))
    {
        params.push(("client_request_id", req_id.to_string()));
    }
    params
}

pub fn merge_desk_threads(
    existing: &mut Vec<DeskThread>,
    incoming: Vec<DeskThread>,
    append: bool,
) {
    if !append {
        let mut seen = HashSet::new();
        let mut deduped = Vec::with_capacity(incoming.len());
        for t in incoming {
            if !t.id.is_empty() && seen.insert(t.id.clone()) {
                deduped.push(t);
            }
        }
        *existing = deduped;
        return;
    }
    for t in incoming {
        if t.id.is_empty() {
            continue;
        }
        if let Some(slot) = existing.iter_mut().find(|e| e.id == t.id) {
            *slot = t;
        } else {
            existing.push(t);
        }
    }
}

pub fn merge_desk_messages(
    existing: &mut Vec<DeskMessage>,
    incoming: Vec<DeskMessage>,
    prepend_older: bool,
    delivery_updates: &HashMap<String, DeskDeliveryUpdate>,
) {
    merge_desk_messages_inner(existing, incoming, prepend_older, false, delivery_updates);
}

fn merge_desk_messages_inner(
    existing: &mut Vec<DeskMessage>,
    incoming: Vec<DeskMessage>,
    prepend_older: bool,
    preserve_existing_on_conflict: bool,
    delivery_updates: &HashMap<String, DeskDeliveryUpdate>,
) {
    if prepend_older {
        let mut seen_batch = HashSet::new();
        let mut prefix = Vec::with_capacity(incoming.len());
        for mut msg in incoming {
            if msg.id.is_empty() || !seen_batch.insert(msg.id.clone()) {
                continue;
            }
            if let Some(slot) = existing.iter_mut().find(|m| m.id == msg.id) {
                if !preserve_existing_on_conflict {
                    if let Some(upd) = delivery_updates.get(&msg.id) {
                        msg.delivery_status = upd.delivery_status.clone();
                        msg.delivery_error = upd.delivery_error.clone();
                    }
                    *slot = msg;
                }
            } else {
                if let Some(upd) = delivery_updates.get(&msg.id) {
                    msg.delivery_status = upd.delivery_status.clone();
                    msg.delivery_error = upd.delivery_error.clone();
                }
                prefix.push(msg);
            }
        }
        if !prefix.is_empty() {
            let tail = std::mem::take(existing);
            prefix.extend(tail);
            *existing = prefix;
        }
        return;
    }

    for msg in incoming {
        upsert_desk_message_inner(existing, msg, true);
    }

    for msg in existing.iter_mut() {
        if let Some(upd) = delivery_updates.get(&msg.id) {
            apply_delivery_transition_monotonic(msg, &upd.delivery_status, &upd.delivery_error);
        }
    }
}

fn desk_message_from_sync_payload(ev: &DeskSyncEvent) -> Option<DeskMessage> {
    let data = ev.data.as_object()?;
    if data.get("refresh_required").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    let id = data
        .get("message_id")
        .or_else(|| data.get("id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(ev.entity_id.trim())
        .to_string();
    let external_msg_id = data
        .get("external_msg_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let cli_msg_id = data
        .get("cli_msg_id")
        .or_else(|| data.get("client_msg_id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let client_request_id = data
        .get("client_request_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if id.is_empty()
        && external_msg_id.is_empty()
        && cli_msg_id.is_empty()
        && client_request_id.is_empty()
    {
        return None;
    }
    let media_urls: Vec<String> = data
        .get("media_urls")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let attachments: Vec<DeskAttachment> = data
        .get("attachments")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let call_metadata: Option<DeskCallMetadata> = data
        .get("call_metadata")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let media_metadata: Option<DeskMediaMetadata> = data
        .get("media_metadata")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let reactions: Vec<DeskMessageReaction> = data
        .get("reactions")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let mentions: Vec<DeskMessageMention> = data
        .get("mentions")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let created_at_ms = data
        .get("created_at_ms")
        .and_then(|v| v.as_i64())
        .filter(|&v| v > 0)
        .unwrap_or(ev.created_at_ms);
    let created_at_vn = data
        .get("created_at_vn")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format_vn_timestamp_ms(created_at_ms));
    let reply_to = data
        .get("reply_to")
        .or_else(|| data.get("reply_to_id"))
        .filter(|v| !v.is_null())
        .cloned();
    Some(DeskMessage {
        id,
        external_msg_id,
        cli_msg_id,
        client_request_id,
        can_forward_text: data.get("can_forward_text").and_then(|v| v.as_bool()).unwrap_or(false),
        can_react: data.get("can_react").and_then(|v| v.as_bool()).unwrap_or(false),
        reaction_action: data.get("reaction_action").and_then(|v| serde_json::from_value(v.clone()).ok()),
        can_quote: data
            .get("can_quote")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        sender_origin: data
            .get("sender_origin")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        sender_avatar_url: data.get("sender_avatar_url").and_then(|v| v.as_str()).unwrap_or_default().into(),
        sender_id: data
            .get("sender_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string(),
        sender_name: data
            .get("sender_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        content_kind: data
            .get("content_kind")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        content_text: data
            .get("content_text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        caption_text: data
            .get("caption_text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        media_urls,
        attachments,
        call_metadata,
        media_metadata,
        created_at_vn,
        created_at_ms,
        delivery_status: data
            .get("delivery_status")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        delivery_error: data
            .get("delivery_error")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        reply_to,
        reactions,
        is_recalled: data
            .get("is_recalled")
            .or_else(|| data.get("recalled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        is_edited: data
            .get("is_edited")
            .or_else(|| data.get("edited"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        is_pinned: data
            .get("is_pinned")
            .or_else(|| data.get("pinned"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        mentions,
    })
}

pub fn next_sse_backoff_secs(attempt: u32) -> u64 {
    match attempt {
        0 => 2,
        1 => 4,
        2 => 8,
        3 => 15,
        _ => 30,
    }
}

pub fn sse_retry_delay(attempt: u32, sample: u8) -> Duration {
    let cap_ms = next_sse_backoff_secs(attempt) * 1000;
    Duration::from_millis(cap_ms * (765 + u64::from(sample)) / 1020)
}

fn next_sse_retry_delay(attempt: u32) -> Duration {
    let mut byte = [0_u8];
    let _ = getrandom::fill(&mut byte);
    sse_retry_delay(attempt, byte[0])
}

fn find_sse_delimiter(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\n' && bytes[i + 1] == b'\n' {
            return Some((i, 2));
        }
        if i + 3 < bytes.len()
            && bytes[i] == b'\r'
            && bytes[i + 1] == b'\n'
            && bytes[i + 2] == b'\r'
            && bytes[i + 3] == b'\n'
        {
            return Some((i, 4));
        }
        i += 1;
    }
    None
}

pub fn parse_sse_frames_bytes(buf: &mut Vec<u8>) -> Vec<DeskSseFrame> {
    let mut frames = Vec::new();
    while let Some((pos, delim_len)) = find_sse_delimiter(buf) {
        let raw_bytes: Vec<u8> = buf.drain(..pos + delim_len).collect();
        let frame_slice = &raw_bytes[..pos];
        let mut frame_text = String::from_utf8_lossy(frame_slice).into_owned();
        frame_text.push_str("\n\n");
        frames.extend(parse_sse_frames(&mut frame_text));
    }
    frames
}

pub fn parse_sse_frames(buf: &mut String) -> Vec<DeskSseFrame> {
    let mut frames = Vec::new();
    loop {
        let split = match (buf.find("\r\n\r\n"), buf.find("\n\n")) {
            (Some(a), Some(b)) if a <= b => Some((a, 4)),
            (Some(_), Some(b)) => Some((b, 2)),
            (Some(a), None) => Some((a, 4)),
            (None, Some(b)) => Some((b, 2)),
            (None, None) => None,
        };
        let Some((pos, delim_len)) = split else {
            break;
        };
        let raw_frame = buf[..pos].to_string();
        buf.drain(..pos + delim_len);
        let mut frame_id: Option<i64> = None;
        let mut frame_event: Option<String> = None;
        let mut data_lines = Vec::new();
        for line in raw_frame.lines() {
            let trimmed = line.trim_end_matches('\r');
            if let Some(rest) = trimmed.strip_prefix("id:") {
                if let Ok(parsed_id) = rest.trim().parse::<i64>() {
                    if parsed_id >= 0 {
                        frame_id = Some(parsed_id);
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("event:") {
                let ev = rest.trim();
                if !ev.is_empty() {
                    frame_event = Some(ev.to_string());
                }
            } else if let Some(rest) = trimmed.strip_prefix("data:") {
                data_lines.push(rest.trim_start());
            }
        }
        if data_lines.is_empty() {
            continue;
        }
        let payload = data_lines.join("\n");
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(payload.trim()) {
            let raw_type = val
                .get("type")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(ToOwned::to_owned)
                .or(frame_event)
                .unwrap_or_default();
            let cursor = val.get("cursor").and_then(|v| v.as_i64()).filter(|&c| c >= 0);
            let latest_cursor = val
                .get("latest_cursor")
                .and_then(|v| v.as_i64())
                .filter(|&c| c >= 0);
            let next_cursor = val
                .get("next_cursor")
                .and_then(|v| v.as_i64())
                .filter(|&c| c >= 0);
            let seq = val
                .get("seq")
                .and_then(|v| v.as_i64())
                .or(cursor)
                .or(frame_id);
            let conv_id = val
                .get("conv_id")
                .or_else(|| val.get("conversation_id"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let resync_required = val
                .get("resync_required")
                .and_then(|v| v.as_bool())
                .unwrap_or(raw_type == "resync");
            let resync_reason = val
                .get("resync_reason")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let replay_count = val
                .get("replay_count")
                .and_then(|v| v.as_u64())
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0);
            let has_more = val
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let sync_event = if raw_type == "sync_event" {
                let evt_name = val
                    .get("event_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if !evt_name.is_empty() {
                    Some(DeskSyncEvent {
                        cursor: cursor.or(frame_id).unwrap_or(0),
                        event_type: evt_name.to_string(),
                        conversation_id: conv_id.clone(),
                        account_id: val
                            .get("account_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        entity_id: val
                            .get("entity_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        source: val
                            .get("source")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        created_at: val
                            .get("created_at")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        created_at_ms: val
                            .get("created_at_ms")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0),
                        data: val
                            .get("data")
                            .cloned()
                            .unwrap_or_else(|| serde_json::json!({})),
                    })
                } else {
                    None
                }
            } else if let Some(inner) = val.get("event") {
                serde_json::from_value::<DeskSyncEvent>(inner.clone())
                    .ok()
                    .filter(|e| !e.event_type.trim().is_empty())
            } else {
                None
            };
            frames.push(DeskSseFrame {
                id: frame_id,
                event_type: raw_type,
                seq,
                conv_id,
                cursor,
                latest_cursor,
                next_cursor,
                resync_required,
                resync_reason,
                replay_count,
                has_more,
                sync_event,
            });
        }
    }
    frames
}

pub fn detect_allowed_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.len() >= 3 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

const BLOCKED_UPLOAD_SUFFIXES: &[&str] = &[
    ".html", ".htm", ".xhtml", ".svg", ".svgz", ".xml", ".js", ".mjs", ".cjs", ".exe", ".dll",
    ".bat", ".cmd", ".ps1", ".psm1", ".sh", ".msi", ".vbs", ".scr", ".com", ".jar", ".db",
    ".db-wal", ".db-shm", ".db-journal", ".sqlite", ".sqlite3", ".pem", ".key", ".pfx", ".p12",
    ".env", ".log",
];

fn validate_upload_filename(path: &Path) -> Result<String, String> {
    let raw = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let clean = raw.trim();
    if clean.is_empty() {
        return Ok("attachment".to_string());
    }
    if clean.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
        || clean.contains("..")
    {
        return Err("Tên tệp chứa ký tự không hợp lệ.".to_string());
    }
    let low = clean.to_ascii_lowercase();
    if low.starts_with("session.json")
        || low.starts_with("app_settings")
        || matches!(low.as_str(), ".env" | ".secret_key")
        || low.contains("cookie")
        || low.contains("session_vault")
        || BLOCKED_UPLOAD_SUFFIXES.iter().any(|sfx| low.ends_with(sfx))
    {
        return Err("Định dạng hoặc tên tệp không được phép tải lên.".to_string());
    }
    Ok(clean.chars().take(200).collect())
}

pub fn detect_allowed_file_mime(bytes: &[u8], filename: &str) -> Option<&'static str> {
    if let Some(img_mime) = detect_allowed_image_mime(bytes) {
        return Some(img_mime);
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return Some("image/gif");
    }
    if bytes.starts_with(b"%PDF-") {
        return Some("application/pdf");
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if bytes.len() >= 4 && (bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")) {
        return match ext.as_str() {
            "zip" | "" => Some("application/zip"),
            "docx" => Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
            "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
            "pptx" => {
                Some("application/vnd.openxmlformats-officedocument.presentationml.presentation")
            }
            _ => None,
        };
    }
    if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xff && matches!(bytes[1], 0xfb | 0xf3 | 0xf2))
    {
        return Some("audio/mpeg");
    }
    if bytes.starts_with(b"OggS") {
        return Some("audio/ogg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return Some("audio/wav");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        if ext == "m4a" || &bytes[8..12] == b"M4A " || &bytes[8..12] == b"M4B " {
            return Some("audio/mp4");
        }
        return Some("video/mp4");
    }
    if bytes.starts_with(b"\x1a\x45\xdf\xa3") {
        return Some("video/webm");
    }
    if matches!(ext.as_str(), "txt" | "csv") && !bytes.contains(&0) {
        if std::str::from_utf8(bytes).is_ok() {
            let head_str = String::from_utf8_lossy(&bytes[..bytes.len().min(64)])
                .trim_start()
                .to_ascii_lowercase();
            if ["<html", "<!doctype", "<script", "<svg", "<?xml"]
                .iter()
                .any(|p| head_str.starts_with(p))
            {
                return None;
            }
            return if ext == "csv" {
                Some("text/csv; charset=utf-8")
            } else {
                Some("text/plain; charset=utf-8")
            };
        }
    }
    None
}

pub fn read_and_validate_upload_file(path: &Path) -> Result<(Vec<u8>, &'static str, String), String> {
    let filename = validate_upload_filename(path)?;
    let file = std::fs::File::open(path).map_err(|_| "Không mở được tệp đính kèm.".to_string())?;
    if let Ok(meta) = file.metadata() {
        if meta.len() > MAX_UPLOAD_FILE_BYTES as u64 {
            return Err("Tệp vượt quá giới hạn 25 MB.".to_string());
        }
    }
    let mut buf = Vec::new();
    file.take((MAX_UPLOAD_FILE_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "Không đọc được dữ liệu tệp đính kèm.".to_string())?;
    if buf.is_empty() {
        return Err("Tệp đính kèm trống.".to_string());
    }
    if buf.len() > MAX_UPLOAD_FILE_BYTES {
        return Err("Tệp vượt quá giới hạn 25 MB.".to_string());
    }
    let mime = detect_allowed_file_mime(&buf, &filename)
        .ok_or_else(|| "Định dạng tệp không được hỗ trợ hoặc không khớp chữ ký dữ liệu.".to_string())?;
    Ok((buf, mime, filename))
}

fn percent_encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

fn ascii_header_value(raw: &str) -> Option<reqwest::header::HeaderValue> {
    let clean = raw.trim();
    if clean.is_empty() || !clean.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return None;
    }
    reqwest::header::HeaderValue::from_str(clean).ok()
}

pub fn read_and_validate_upload_image(path: &Path) -> Result<(Vec<u8>, &'static str), String> {
    let file = std::fs::File::open(path).map_err(|_| "Không mở được tệp ảnh.".to_string())?;
    if let Ok(meta) = file.metadata() {
        if meta.len() > MAX_UPLOAD_IMAGE_BYTES as u64 {
            return Err("Ảnh vượt quá giới hạn 20 MB.".to_string());
        }
    }
    let mut buf = Vec::new();
    file.take((MAX_UPLOAD_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "Không đọc được dữ liệu ảnh.".to_string())?;
    if buf.is_empty() {
        return Err("Tệp ảnh trống.".to_string());
    }
    if buf.len() > MAX_UPLOAD_IMAGE_BYTES {
        return Err("Ảnh vượt quá giới hạn 20 MB.".to_string());
    }
    let mime = detect_allowed_image_mime(&buf)
        .ok_or_else(|| "Ảnh không hợp lệ. Chỉ hỗ trợ PNG, JPEG hoặc WebP.".to_string())?;
    Ok((buf, mime))
}

pub fn is_trusted_cdn_host(host: &str) -> bool {
    let clean = host.trim().to_ascii_lowercase();
    let clean = clean.strip_suffix('.').unwrap_or(&clean);
    if clean.is_empty() || clean.contains("..") {
        return false;
    }
    TRUSTED_CDN_DOMAIN_SUFFIXES.iter().any(|&suffix| {
        clean == suffix
            || (clean.len() > suffix.len()
                && clean.ends_with(suffix)
                && clean.as_bytes()[clean.len() - suffix.len() - 1] == b'.')
    })
}

pub fn sort_public_addrs_ipv4_first(addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let (mut v4, v6): (Vec<SocketAddr>, Vec<SocketAddr>) =
        addrs.into_iter().partition(|a| a.is_ipv4());
    v4.extend(v6);
    v4
}

pub fn is_video_thumbnail_url(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let before_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let path_part = before_frag
        .split('?')
        .next()
        .unwrap_or(before_frag)
        .to_ascii_lowercase();
    if [".mp4", ".mov", ".webm", ".mkv", ".avi", ".m4v", ".3gp", ".m3u8"]
        .iter()
        .any(|ext| path_part.ends_with(ext))
    {
        return false;
    }
    if [".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp"]
        .iter()
        .any(|ext| path_part.ends_with(ext))
    {
        return true;
    }
    if trimmed.starts_with("/api/media/files/")
        || trimmed.starts_with("/api/media/inbound/")
        || trimmed.starts_with("/api/desk/v1/media/inbound/")
    {
        return true;
    }
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host_raw) = parsed.host_str() else {
        return false;
    };
    let host = host_raw
        .trim()
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    let is_zalo_cdn = host == "zdn.vn"
        || host.ends_with(".zdn.vn")
        || host == "zadn.vn"
        || host.ends_with(".zadn.vn");
    is_zalo_cdn
        && !path_part.contains("/video/")
        && (path_part.contains("thumb")
            || path_part.contains("/jpg/")
            || path_part.contains("/png/")
            || path_part.contains("/webp/")
            || host.contains("photo")
            || host.contains("thumb")
            || host.contains("zpg"))
}

pub const MAX_ZALO_ENSURE_THREAD_NAME_BYTES: usize = 200;
pub const MAX_ZALO_MSG_THREAD_NAME_BYTES: usize = 256;
pub const MAX_ZALO_MSG_SENDER_NAME_BYTES: usize = 256;
pub const MAX_ZALO_MSG_TEXT_BYTES: usize = 16_000;
pub const MAX_ZALO_MSG_IMAGE_URL_BYTES: usize = 2048;

pub fn clamp_utf8_str(raw: &str, max_bytes: usize) -> String {
    let s = raw.trim();
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn clamp_utf8_opt(raw: Option<&str>, max_bytes: usize) -> Option<String> {
    let s = clamp_utf8_str(raw?, max_bytes);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

pub fn clamp_zalo_push_message(msg: &DeskZaloPushMessage) -> DeskZaloPushMessage {
    DeskZaloPushMessage {
        mentions: bounded_push_mentions(&msg.mentions),
        thread_id: clamp_utf8_str(&msg.thread_id, 64),
        thread_name: clamp_utf8_opt(msg.thread_name.as_deref(), MAX_ZALO_MSG_THREAD_NAME_BYTES),
        sender_avatar: member_avatar_for_push(msg.thread_type == 1 && !msg.is_self, msg.sender_id.as_deref(), msg.sender_avatar.as_deref()),
        group_avatar: group_avatar_for_push(msg.thread_type == 1, msg.group_avatar.as_deref()),
        thread_type: msg.thread_type,
        msg_id: clamp_utf8_str(&msg.msg_id, 128),
        cli_msg_id: clamp_utf8_opt(msg.cli_msg_id.as_deref(), 128),
        is_self: msg.is_self,
        ts: msg.ts,
        media_metadata: DeskMediaMetadata::from_album(msg.media_metadata.as_ref().and_then(|m| m.album_layout.as_ref())),
        sender_id: clamp_utf8_opt(msg.sender_id.as_deref(), 128),
        sender_name: clamp_utf8_opt(msg.sender_name.as_deref(), MAX_ZALO_MSG_SENDER_NAME_BYTES),
        msg_type: clamp_utf8_str(&msg.msg_type, 64),
        image_url: clamp_utf8_opt(msg.image_url.as_deref(), MAX_ZALO_MSG_IMAGE_URL_BYTES),
        reply_to_id: clamp_utf8_opt(msg.reply_to_id.as_deref(), 128),
        reply_to_sender: clamp_utf8_opt(
            msg.reply_to_sender.as_deref(),
            MAX_ZALO_MSG_SENDER_NAME_BYTES,
        ),
        reply_to_text: clamp_utf8_opt(msg.reply_to_text.as_deref(), 512),
        text: clamp_utf8_str(&msg.text, MAX_ZALO_MSG_TEXT_BYTES),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeskZaloPushAckResult {
    pub ok: bool,
    pub acked_msg_ids: Option<Vec<String>>,
    pub rejected_items: Vec<(String, String)>,
}

/// Parse HTTP 2xx JSON body from `/api/desk/v1/zalo/events` for per-item ACK confirmation.
/// Fails closed (`ok: false`) on empty body, invalid JSON, non-object JSON, or missing `"ok": true`.
pub fn parse_zalo_push_ack_response(body: &str) -> DeskZaloPushAckResult {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return DeskZaloPushAckResult {
            ok: false,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        };
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return DeskZaloPushAckResult {
            ok: false,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        };
    };
    let Some(map) = val.as_object() else {
        return DeskZaloPushAckResult {
            ok: false,
            acked_msg_ids: None,
            rejected_items: Vec::new(),
        };
    };
    let ok = map.get("ok").and_then(|v| v.as_bool()) == Some(true);
    let acked_msg_ids = map
        .get("acked_msg_ids")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
                .map(ToOwned::to_owned)
                .collect()
        });
    let rejected_items = map
        .get("rejected_items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    let obj = entry.as_object()?;
                    let mid = obj
                        .get("msg_id")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())?;
                    let reason = obj
                        .get("reason")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("REJECTED");
                    Some((mid.to_string(), reason.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    DeskZaloPushAckResult {
        ok,
        acked_msg_ids,
        rejected_items,
    }
}

fn normalize_https_media_url(raw: Option<&str>) -> Option<String> {
    let url = extract_http_url(raw)?;
    if let Some(rest) = url.strip_prefix("http://") {
        if rest.trim().is_empty() {
            None
        } else {
            Some(format!("https://{rest}"))
        }
    } else {
        Some(url)
    }
}

pub fn normalize_native_zalo_avatar_url(raw: Option<&str>) -> String {
    let Some(s) = raw.map(str::trim) else {
        return String::new();
    };
    if s.is_empty() || s.starts_with("multi:") || s.ends_with("/default") {
        return String::new();
    }
    if s.starts_with("https://") {
        return s.to_string();
    }
    if let Some(rest) = s.strip_prefix("http://") {
        if rest.trim().is_empty() {
            String::new()
        } else {
            format!("https://{rest}")
        }
    } else {
        String::new()
    }
}

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
                || v4.is_unspecified()
                || o[0] == 0
                || (o[0] == 100 && (o[1] & 0xc0) == 64)
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (o[1] & 0xfe) == 18)
                || o[0] >= 240)
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            let seg = v6.segments();
            if v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80
                || (seg[0] & 0xffc0) == 0xfec0
                || (seg[0] == 0x2001 && seg[1] == 0x0db8)
            {
                return false;
            }
            (seg[0] & 0xe000) == 0x2000
        }
    }
}

fn is_safe_relative_media_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment.len() <= 160
        && !segment.starts_with('.')
        && !segment.ends_with('.')
        && !segment.contains("..")
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

pub fn is_safe_bridge_asset_id(asset_id: &str) -> bool {
    !asset_id.is_empty()
        && asset_id.len() <= 64
        && asset_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub fn is_safe_bridge_media_relative_path(path: &str) -> bool {
    let (base_path, query) = match path.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path, None),
    };
    if let Some(q) = query {
        let allowed_variant = matches!(q, "variant=thumb" | "variant=original");
        if !allowed_variant {
            return false;
        }
        if let Some(rest) = base_path.strip_prefix("/api/desk/v1/media/") {
            if let Some(asset_id) = rest.strip_suffix("/bytes") {
                return is_safe_bridge_asset_id(asset_id);
            }
        }
        return false;
    }
    if let Some(rest) = base_path.strip_prefix("/api/desk/v1/media/inbound/") {
        return is_safe_relative_media_segment(rest);
    }
    if let Some(rest) = base_path.strip_prefix("/api/desk/v1/media/") {
        if let Some(asset_id) = rest.strip_suffix("/bytes") {
            return is_safe_bridge_asset_id(asset_id);
        }
        return false;
    }
    if let Some(rest) = base_path
        .strip_prefix("/api/media/files/")
        .or_else(|| base_path.strip_prefix("/api/media/inbound/"))
    {
        return is_safe_relative_media_segment(rest);
    }
    false
}

fn is_allowed_media_query(query: Option<&str>) -> bool {
    matches!(query, None | Some("variant=thumb") | Some("variant=original"))
}

pub const DESK_SYNC_SNAPSHOT_MAX_THREADS: usize = 200;
pub const DESK_CACHED_THREADS_MESSAGES_MAX_CONVS: usize = 40;
pub const DESK_CACHED_THREAD_MAX_MESSAGES: usize = 80;
pub const DESK_DISK_MEDIA_CACHE_MAX_FILES: usize = 256;
pub const DESK_DISK_MEDIA_CACHE_MAX_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DeskPersistedThreadMessages {
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub scope: Option<DeskCacheScope>,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub conversation: DeskThread,
    #[serde(default)]
    pub messages: Vec<DeskMessage>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DeskPersistedSyncSnapshot {
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub scope: Option<DeskCacheScope>,
    #[serde(default)]
    pub last_cursor: i64,
    #[serde(default)]
    pub threads: Vec<DeskThread>,
}

#[derive(Debug, Clone)]
pub struct DeskLocalCacheStore {
    root_dir: PathBuf,
    max_files: usize,
    max_bytes: u64,
}

const CACHE_VERSION: u8 = 2;
const CACHE_MAX_AGE_SECS: u64 = 7 * 24 * 3600;
const CACHE_ENTRY_MAX: usize = 12 * 1024 * 1024;
static CACHE_MEDIA_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cache_binding(scope: &DeskCacheScope, path: &std::path::Path) -> Option<String> {
    Some(format!("{}:{}", scope.scope_dir_key(), path.file_name()?.to_str()?))
}

fn seal_cache_entry(scope: &DeskCacheScope, path: &std::path::Path, bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    use base64::Engine as _;
    if bytes.is_empty() || bytes.len() > CACHE_ENTRY_MAX {
        return Err("CACHE_SIZE");
    }
    let binding = cache_binding(scope, path).ok_or("CACHE_PATH")?;
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "CACHE_CLOCK")?.as_secs();
    let encoded = zeroize::Zeroizing::new(base64::engine::general_purpose::STANDARD.encode(bytes));
    let payload = zeroize::Zeroizing::new(
        serde_json::to_vec(&(CACHE_VERSION, binding, timestamp, encoded.as_str()))
            .map_err(|_| "CACHE_SERIALIZE")?,
    );
    crate::session_vault::seal_session_json(&payload).map_err(|_| "CACHE_VAULT")
}

fn open_cache_entry(scope: &DeskCacheScope, path: &std::path::Path) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let load = || {
        if meta.len() > (CACHE_ENTRY_MAX * 2) as u64
            || meta.modified().ok()?.elapsed().ok()?.as_secs() >= CACHE_MAX_AGE_SECS {
            return None;
        }
        let raw = std::fs::read_to_string(path).ok()?;
        let opened = crate::session_vault::open_session_json(&raw).ok()?;
        if opened.was_legacy_plaintext {
            return None;
        }
        let (version, binding, stamp, data): (u8, &str, u64, &str) =
            serde_json::from_str(opened.plaintext.as_str()).ok()?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        if version != CACHE_VERSION || binding != cache_binding(scope, path)?
            || now.checked_sub(stamp)? >= CACHE_MAX_AGE_SECS {
            return None;
        }
        base64::engine::general_purpose::STANDARD.decode(data).ok()
    };
    let result = load();
    if result.is_none() {
        let _ = std::fs::remove_file(path);
    }
    result
}

impl DeskLocalCacheStore {
    pub fn new(root_dir: PathBuf) -> Self {
        Self {
            root_dir,
            max_files: DESK_DISK_MEDIA_CACHE_MAX_FILES,
            max_bytes: DESK_DISK_MEDIA_CACHE_MAX_BYTES,
        }
    }

    pub fn with_limits(root_dir: PathBuf, max_files: usize, max_bytes: u64) -> Self {
        Self {
            root_dir,
            max_files: max_files.max(1),
            max_bytes: max_bytes.max(1),
        }
    }

    pub fn default_store() -> Option<Self> {
        let base = desk_config_file_path()?.parent()?.join("desk_local_cache");
        Some(Self::new(base))
    }

    fn snapshot_path(&self) -> PathBuf {
        self.root_dir.join("sync_snapshot.json")
    }

    fn media_dir(&self) -> PathBuf {
        self.root_dir.join("media_blobs")
    }

    fn thread_messages_dir(&self) -> PathBuf {
        self.root_dir.join("thread_messages")
    }

    fn media_key_hex(origin: &str, url_or_path: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(origin.trim().as_bytes());
        hasher.update(b"\n");
        hasher.update(url_or_path.trim().as_bytes());
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    }

    pub fn load_sync_snapshot(&self, expected_origin: &str) -> Option<DeskPersistedSyncSnapshot> {
        let bytes = std::fs::read(self.snapshot_path()).ok()?;
        let snap: DeskPersistedSyncSnapshot = serde_json::from_slice(&bytes).ok()?;
        if !same_bridge_origin(&snap.origin, expected_origin) {
            return None;
        }
        Some(snap)
    }

    pub fn save_sync_snapshot(
        &self,
        origin: &str,
        last_cursor: i64,
        threads: &[DeskThread],
    ) -> Result<(), &'static str> {
        let norm_origin = normalized_bridge_origin(origin).ok_or("INVALID_ORIGIN")?;
        let capped = threads
            .iter()
            .take(DESK_SYNC_SNAPSHOT_MAX_THREADS)
            .cloned()
            .collect();
        let snap = DeskPersistedSyncSnapshot {
            origin: norm_origin,
            scope: None,
            last_cursor: last_cursor.max(0),
            threads: capped,
        };
        let bytes = serde_json::to_vec(&snap).map_err(|_| "SERIALIZE_ERROR")?;
        std::fs::create_dir_all(&self.root_dir).map_err(|_| "MKDIR_ERROR")?;
        crate::data_dir::write_private_atomic(&self.snapshot_path(), &bytes)
            .map_err(|_| "WRITE_ERROR")
    }

    fn scope_root_dir(&self, scope: &DeskCacheScope) -> PathBuf {
        self.root_dir.join("scopes").join(scope.scope_dir_key())
    }

    pub fn load_sync_snapshot_scoped(
        &self,
        expected_scope: &DeskCacheScope,
    ) -> Option<DeskPersistedSyncSnapshot> {
        let path = self.scope_root_dir(expected_scope).join("sync_snapshot.json");
        if path.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
        let bytes = open_cache_entry(expected_scope, &path)?;
        let snap: DeskPersistedSyncSnapshot = serde_json::from_slice(&bytes).ok()?;
        if snap.scope.as_ref() != Some(expected_scope)
            || !same_bridge_origin(&snap.origin, &expected_scope.origin)
        {
            return None;
        }
        Some(snap)
    }

    pub fn save_sync_snapshot_scoped(
        &self,
        scope: &DeskCacheScope,
        last_cursor: i64,
        threads: &[DeskThread],
    ) -> Result<(), &'static str> {
        let norm_origin = normalized_bridge_origin(&scope.origin).ok_or("INVALID_ORIGIN")?;
        let capped = threads
            .iter()
            .take(DESK_SYNC_SNAPSHOT_MAX_THREADS)
            .cloned()
            .collect();
        let snap = DeskPersistedSyncSnapshot {
            origin: norm_origin,
            scope: Some(scope.clone()),
            last_cursor: last_cursor.max(0),
            threads: capped,
        };
        let bytes = serde_json::to_vec(&snap).map_err(|_| "SERIALIZE_ERROR")?;
        let dir = self.scope_root_dir(scope);
        std::fs::create_dir_all(&dir).map_err(|_| "MKDIR_ERROR")?;
        let path = dir.join("sync_snapshot.json");
        let sealed = seal_cache_entry(scope, &path, &bytes)?;
        crate::data_dir::write_private_atomic(&path, &sealed)
            .map_err(|_| "WRITE_ERROR")
    }

    pub fn save_thread_messages_scoped(
        &self,
        scope: &DeskCacheScope,
        conv: &DeskThread,
        messages: &[DeskMessage],
    ) -> Result<(), &'static str> {
        let norm_origin = normalized_bridge_origin(&scope.origin).ok_or("INVALID_ORIGIN")?;
        let cid = conv.id.trim();
        if cid.is_empty() {
            return Err("INVALID_CONV_ID");
        }
        let start = messages.len().saturating_sub(DESK_CACHED_THREAD_MAX_MESSAGES);
        let snap = DeskPersistedThreadMessages {
            origin: norm_origin.clone(),
            scope: Some(scope.clone()),
            conversation_id: cid.to_string(),
            conversation: conv.clone(),
            messages: messages[start..].to_vec(),
        };
        let bytes = serde_json::to_vec(&snap).map_err(|_| "SERIALIZE_ERROR")?;
        let dir = self.scope_root_dir(scope).join("thread_messages");
        std::fs::create_dir_all(&dir).map_err(|_| "MKDIR_ERROR")?;
        let key = Self::media_key_hex(&norm_origin, cid);
        let path = dir.join(format!("{key}.json"));
        let sealed = seal_cache_entry(scope, &path, &bytes)?;
        crate::data_dir::write_private_atomic(&path, &sealed)
            .map_err(|_| "WRITE_ERROR")?;
        self.evict_thread_messages_in_dir(&dir);
        Ok(())
    }

    pub fn load_thread_messages_scoped(
        &self,
        expected_scope: &DeskCacheScope,
        conv_id: &str,
    ) -> Option<DeskPersistedThreadMessages> {
        let norm_origin = normalized_bridge_origin(&expected_scope.origin)?;
        let cid = conv_id.trim();
        if cid.is_empty() {
            return None;
        }
        let key = Self::media_key_hex(&norm_origin, cid);
        let path = self
            .scope_root_dir(expected_scope)
            .join("thread_messages")
            .join(format!("{key}.json"));
        if path.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
        let bytes = open_cache_entry(expected_scope, &path)?;
        let snap: DeskPersistedThreadMessages = serde_json::from_slice(&bytes).ok()?;
        if snap.scope.as_ref() != Some(expected_scope)
            || !same_bridge_origin(&snap.origin, &expected_scope.origin)
            || snap.conversation_id != cid
        {
            return None;
        }
        Some(snap)
    }

    pub fn get_media_blob_scoped(
        &self,
        scope: &DeskCacheScope,
        url_or_path: &str,
    ) -> Option<Vec<u8>> {
        let norm_origin = normalized_bridge_origin(&scope.origin)?;
        let key = Self::media_key_hex(&norm_origin, url_or_path);
        let path = self
            .scope_root_dir(scope)
            .join("media_blobs")
            .join(format!("{key}.bin"));
        if path.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
        open_cache_entry(scope, &path).filter(|b| !b.is_empty())
    }

    pub fn put_media_blob_scoped(
        &self,
        scope: &DeskCacheScope,
        url_or_path: &str,
        bytes: &[u8],
    ) {
        if bytes.is_empty() || bytes.len() as u64 > self.max_bytes {
            return;
        }
        let Some(norm_origin) = normalized_bridge_origin(&scope.origin) else {
            return;
        };
        let dir = self.scope_root_dir(scope).join("media_blobs");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let key = Self::media_key_hex(&norm_origin, url_or_path);
        let dest = dir.join(format!("{key}.bin"));
        let Ok(sealed) = seal_cache_entry(scope, &dest, bytes) else { return };
        if sealed.len() as u64 <= self.max_bytes
            && crate::data_dir::write_private_atomic(&dest, &sealed).is_ok()
        {
            self.evict_media_blobs_in_dir(&dir);
        }
    }

    pub fn clear_scope(&self, scope: &DeskCacheScope) {
        let _guard = CACHE_MEDIA_WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let dir = self.scope_root_dir(scope);
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    pub fn clear_sync_snapshot(&self) {
        let _ = std::fs::remove_file(self.snapshot_path());
        self.clear_thread_messages_cache();
    }

    fn evict_thread_messages_in_dir(&self, dir: &Path) {
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            entries.push((path, modified));
        }
        if entries.len() <= DESK_CACHED_THREADS_MESSAGES_MAX_CONVS {
            return;
        }
        entries.sort_by_key(|(_, m)| *m);
        let mut remaining = entries.len();
        for (path, _) in entries {
            if remaining <= DESK_CACHED_THREADS_MESSAGES_MAX_CONVS {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                remaining = remaining.saturating_sub(1);
            }
        }
    }

    fn evict_media_blobs_in_dir(&self, dir: &Path) {
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
        let mut total_bytes: u64 = 0;
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("bin") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let sz = meta.len();
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            total_bytes = total_bytes.saturating_add(sz);
            entries.push((path, sz, modified));
        }
        if entries.len() <= self.max_files && total_bytes <= self.max_bytes {
            return;
        }
        entries.sort_by_key(|(_, _, m)| *m);
        let mut remaining_files = entries.len();
        for (path, sz, _) in entries {
            if remaining_files <= self.max_files && total_bytes <= self.max_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                remaining_files = remaining_files.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(sz);
            }
        }
    }

    pub fn save_thread_messages(
        &self,
        origin: &str,
        conv: &DeskThread,
        messages: &[DeskMessage],
    ) -> Result<(), &'static str> {
        let norm_origin = normalized_bridge_origin(origin).ok_or("INVALID_ORIGIN")?;
        let cid = conv.id.trim();
        if cid.is_empty() {
            return Err("INVALID_CONV_ID");
        }
        let start = messages.len().saturating_sub(DESK_CACHED_THREAD_MAX_MESSAGES);
        let snap = DeskPersistedThreadMessages {
            origin: norm_origin.clone(),
            scope: None,
            conversation_id: cid.to_string(),
            conversation: conv.clone(),
            messages: messages[start..].to_vec(),
        };
        let bytes = serde_json::to_vec(&snap).map_err(|_| "SERIALIZE_ERROR")?;
        let dir = self.thread_messages_dir();
        std::fs::create_dir_all(&dir).map_err(|_| "MKDIR_ERROR")?;
        let key = Self::media_key_hex(&norm_origin, cid);
        crate::data_dir::write_private_atomic(&dir.join(format!("{key}.json")), &bytes)
            .map_err(|_| "WRITE_ERROR")?;
        self.evict_thread_messages_if_needed();
        Ok(())
    }

    pub fn load_thread_messages(
        &self,
        expected_origin: &str,
        conv_id: &str,
    ) -> Option<DeskPersistedThreadMessages> {
        let norm_origin = normalized_bridge_origin(expected_origin)?;
        let cid = conv_id.trim();
        if cid.is_empty() {
            return None;
        }
        let key = Self::media_key_hex(&norm_origin, cid);
        let path = self.thread_messages_dir().join(format!("{key}.json"));
        if path.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let snap: DeskPersistedThreadMessages = serde_json::from_slice(&bytes).ok()?;
        if !same_bridge_origin(&snap.origin, expected_origin) || snap.conversation_id != cid {
            return None;
        }
        Some(snap)
    }

    pub fn clear_thread_messages_cache(&self) {
        let dir = self.thread_messages_dir();
        let Ok(read_dir) = std::fs::read_dir(&dir) else {
            return;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    fn evict_thread_messages_if_needed(&self) {
        let dir = self.thread_messages_dir();
        let Ok(read_dir) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut entries: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            entries.push((path, modified));
        }
        if entries.len() <= DESK_CACHED_THREADS_MESSAGES_MAX_CONVS {
            return;
        }
        entries.sort_by_key(|(_, m)| *m);
        let mut remaining = entries.len();
        for (path, _) in entries {
            if remaining <= DESK_CACHED_THREADS_MESSAGES_MAX_CONVS {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                remaining = remaining.saturating_sub(1);
            }
        }
    }

    pub fn get_media_blob(&self, origin: &str, url_or_path: &str) -> Option<Vec<u8>> {
        let norm_origin = normalized_bridge_origin(origin)?;
        let key = Self::media_key_hex(&norm_origin, url_or_path);
        let path = self.media_dir().join(format!("{key}.bin"));
        if path.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
        std::fs::read(path).ok().filter(|b| !b.is_empty())
    }

    pub fn put_media_blob(&self, origin: &str, url_or_path: &str, bytes: &[u8]) {
        if bytes.is_empty() || bytes.len() as u64 > self.max_bytes {
            return;
        }
        let Some(norm_origin) = normalized_bridge_origin(origin) else {
            return;
        };
        let dir = self.media_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let key = Self::media_key_hex(&norm_origin, url_or_path);
        let dest = dir.join(format!("{key}.bin"));
        let _ = crate::data_dir::write_private_atomic(&dest, bytes);
        self.evict_media_blobs_if_needed();
    }

    fn evict_media_blobs_if_needed(&self) {
        let dir = self.media_dir();
        let Ok(read_dir) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
        let mut total_bytes: u64 = 0;
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("bin") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let sz = meta.len();
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            total_bytes = total_bytes.saturating_add(sz);
            entries.push((path, sz, modified));
        }
        if entries.len() <= self.max_files && total_bytes <= self.max_bytes {
            return;
        }
        entries.sort_by_key(|(_, _, m)| *m);
        let mut remaining_files = entries.len();
        for (path, sz, _) in entries {
            if remaining_files <= self.max_files && total_bytes <= self.max_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                remaining_files = remaining_files.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(sz);
            }
        }
    }
}

pub fn is_loopback_http_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\'))
    {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return false;
    };
    if parsed.scheme() != "http" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host_raw) = parsed.host_str() else {
        return false;
    };
    let host_norm = host_raw
        .trim()
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    matches!(host_norm.as_str(), "localhost" | "127.0.0.1" | "::1")
}

fn parse_safe_bridge_base_url(base_url: &str) -> Result<reqwest::Url, &'static str> {
    let raw = base_url.trim();
    if raw.is_empty()
        || raw.len() > 512
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\'))
    {
        return Err("INVALID_BASE_URL");
    }
    let parsed = reqwest::Url::parse(raw).map_err(|_| "INVALID_BASE_URL")?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("USERINFO_NOT_ALLOWED");
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("QUERY_OR_FRAGMENT_NOT_ALLOWED");
    }
    let host_raw = parsed.host_str().ok_or("MISSING_HOST")?;
    let host_norm = host_raw
        .trim()
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    let is_loopback = matches!(host_norm.as_str(), "localhost" | "127.0.0.1" | "::1");
    match parsed.scheme() {
        "https" => {}
        "http" if is_loopback => {}
        _ => return Err("HTTPS_OR_LOOPBACK_REQUIRED"),
    }
    if parsed.path().trim_end_matches('/').split('/').any(|seg| seg == "..") {
        return Err("UNSAFE_PATH");
    }
    Ok(parsed)
}

pub fn build_bridge_web_root_url(base_url: &str) -> Result<String, &'static str> {
    let mut target = parse_safe_bridge_base_url(base_url)?;
    let path_prefix = target.path().trim_end_matches('/').to_string();
    target.set_path(if path_prefix.is_empty() {
        "/"
    } else {
        &path_prefix
    });
    target.set_query(None);
    target.set_fragment(None);
    Ok(target.to_string().trim_end_matches('/').to_string())
}

pub fn validate_bridge_base_url(base_url: &str) -> Result<String, &'static str> {
    build_bridge_web_root_url(base_url)
}

pub fn normalized_bridge_origin(base_url: &str) -> Option<String> {
    parse_safe_bridge_base_url(base_url)
        .ok()
        .map(|u| u.origin().ascii_serialization())
}

pub(crate) fn same_bridge_origin(a: &str, b: &str) -> bool {
    matches!((normalized_bridge_origin(a), normalized_bridge_origin(b)), (Some(a), Some(b)) if a == b)
}

pub fn unsafe_bridge_url_vietnamese_error() -> &'static str {
    "URL Bridge không an toàn — chỉ cho phép HTTPS hoặc HTTP nội bộ (localhost/127.0.0.1/::1), không chứa thông tin đăng nhập hay tham số."
}

pub fn build_bridge_system_tasks_url(
    base_url: &str,
    task_status: &str,
) -> Result<String, &'static str> {
    if !matches!(task_status, "UNCERTAIN" | "PENDING" | "ALL") {
        return Err("INVALID_TASK_STATUS");
    }
    let mut target = parse_safe_bridge_base_url(base_url)?;
    let path_prefix = target.path().trim_end_matches('/').to_string();
    target.set_path(&format!("{path_prefix}/system"));
    target.set_query(Some(&format!("task_status={task_status}")));
    target.set_fragment(None);
    Ok(target.to_string())
}

fn thread_has_server_unresolved(thread: &DeskThread) -> bool {
    thread.has_unresolved_send
        || thread.previous_send_uncertain
        || thread.unresolved_send_task.is_some()
}

pub fn build_bridge_reconcile_action(
    base_url: &str,
    task: Option<&DeskUnresolvedSendTask>,
) -> Result<(&'static str, String), &'static str> {
    let (label, status) = match task.map(|t| t.status.as_str()) {
        Some("PENDING") => ("Xem tin đang chờ trên Bridge", "PENDING"),
        Some("LEASED") | Some("SENDING") => ("Mở Hệ thống Bridge", "ALL"),
        _ => ("Mở đối soát trên Bridge", "UNCERTAIN"),
    };
    let url = build_bridge_system_tasks_url(base_url, status)?;
    Ok((label, url))
}

const REDACTED_DESK_ERROR: &str = "Lỗi kỹ thuật đã được ẩn thông tin nhạy cảm";

pub fn sanitize_desk_error_text(raw: &str, max_chars: usize) -> String {
    let compact: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = compact.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    const SENSITIVE_MARKERS: &[&str] = &[
        "access_token",
        "bearer ",
        "api_token",
        "page_token",
        "authorization:",
        "zpw_sek",
        "zpw_enk",
        "cookie:",
        "token=",
        "password=",
        "secret=",
        "client_secret",
        "eaab",
        "eaag",
        "sk-",
    ];
    if SENSITIVE_MARKERS.iter().any(|m| lower.contains(m)) {
        return REDACTED_DESK_ERROR.to_string();
    }
    trimmed.chars().take(max_chars).collect()
}

pub fn sanitize_desk_error_with_token(raw: &str, api_token: &str, max_chars: usize) -> String {
    let tok = api_token.trim();
    if !tok.is_empty() && raw.contains(tok) {
        return REDACTED_DESK_ERROR.to_string();
    }
    sanitize_desk_error_text(raw, max_chars)
}

pub fn sanitize_unresolved_reason(raw: &str) -> String {
    sanitize_desk_error_text(raw, 140)
}

pub fn format_unresolved_task_summary(task: &DeskUnresolvedSendTask) -> String {
    let tid = task.task_id.trim();
    let mut parts: Vec<String> = Vec::new();
    if !tid.is_empty() {
        parts.push(format!("Mã tác vụ: {tid}"));
    }
    let ts = if !task.created_at_vn.trim().is_empty() {
        task.created_at_vn.trim()
    } else {
        task.created_at.trim()
    };
    if !ts.is_empty() {
        parts.push(format!("Thời gian: {ts}"));
    }
    let reason = sanitize_unresolved_reason(&task.error_message);
    if !reason.is_empty() {
        parts.push(format!("Lý do: {reason}"));
    } else if !task.has_provider_receipt && task.status == "UNCERTAIN" {
        parts.push("Chưa có mã biên nhận từ kênh gốc — cần đối soát thủ công trên Bridge".to_string());
    }
    parts.join(" · ")
}

pub fn resolve_image_fetch_target(
    base_url: &str,
    raw_url: &str,
) -> Result<DeskImageFetchTarget, &'static str> {
    let raw = raw_url.trim();
    if raw.is_empty()
        || raw.len() > 2048
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\'))
    {
        return Err("INVALID_URL");
    }

    if raw.starts_with('/') {
        if !is_safe_bridge_media_relative_path(raw) {
            return Err("UNSAFE_RELATIVE_PATH");
        }
        let base_parsed = parse_safe_bridge_base_url(base_url)?;
        let base = build_bridge_web_root_url(base_url)?;
        let full_url = format!("{base}{raw}");
        let joined = reqwest::Url::parse(&full_url).map_err(|_| "INVALID_URL")?;
        if joined.origin() != base_parsed.origin()
            || !is_allowed_media_query(joined.query())
            || joined.fragment().is_some()
        {
            return Err("CROSS_ORIGIN_MEDIA_PATH");
        }
        return Ok(DeskImageFetchTarget::BridgeRelative { full_url });
    }

    let parsed = reqwest::Url::parse(raw).map_err(|_| "INVALID_URL")?;
    if let Ok(base_parsed) = parse_safe_bridge_base_url(base_url) {
        if parsed.origin() == base_parsed.origin()
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && is_allowed_media_query(parsed.query())
            && parsed.fragment().is_none()
        {
            let prefix = base_parsed.path().trim_end_matches('/');
            let base_rel = if !prefix.is_empty() && parsed.path().starts_with(prefix) {
                &parsed.path()[prefix.len()..]
            } else {
                parsed.path()
            };
            let rel_with_query = match parsed.query() {
                Some(q) => format!("{base_rel}?{q}"),
                None => base_rel.to_string(),
            };
            if is_safe_bridge_media_relative_path(&rel_with_query) {
                return Ok(DeskImageFetchTarget::BridgeRelative {
                    full_url: parsed.to_string(),
                });
            }
            return Err("DISALLOWED_RELATIVE_PATH");
        }
    }
    if parsed.scheme() != "https" {
        return Err("HTTPS_REQUIRED");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("USERINFO_NOT_ALLOWED");
    }
    if parsed.port().is_some_and(|p| p != 443) {
        return Err("DISALLOWED_PORT");
    }
    let host_raw = parsed.host_str().ok_or("MISSING_HOST")?;
    let host = host_raw
        .trim()
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host).to_string();
    if host.is_empty() || host.parse::<IpAddr>().is_ok() {
        return Err("IP_LITERAL_NOT_ALLOWED");
    }
    if matches!(
        host.as_str(),
        "localhost" | "localhost.localdomain" | "ip6-localhost" | "ip6-loopback"
    ) || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".lan")
        || host.ends_with(".home.arpa")
    {
        return Err("LOCAL_HOST_NOT_ALLOWED");
    }
    if !is_trusted_cdn_host(&host) {
        return Err("UNTRUSTED_CDN_HOST");
    }
    Ok(DeskImageFetchTarget::TrustedCdnHttps {
        url: parsed.to_string(),
        host,
    })
}

pub fn decode_bounded_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    if bytes.is_empty() || bytes.len() > MAX_FETCH_IMAGE_BYTES {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DECODE_IMAGE_DIM);
    limits.max_image_height = Some(MAX_DECODE_IMAGE_DIM);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);

    let mut dim_reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    dim_reader.limits(limits.clone());
    let (w, h) = dim_reader.into_dimensions().ok()?;
    if w == 0
        || h == 0
        || w > MAX_DECODE_IMAGE_DIM
        || h > MAX_DECODE_IMAGE_DIM
        || (w as u64).saturating_mul(h as u64) > MAX_DECODE_IMAGE_PIXELS
    {
        return None;
    }

    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    reader.limits(limits);
    let dyn_img = reader.decode().ok()?;
    let rgba = dyn_img.into_rgba8();
    let (rw, rh) = rgba.dimensions();
    if rw == 0
        || rh == 0
        || rw > MAX_DECODE_IMAGE_DIM
        || rh > MAX_DECODE_IMAGE_DIM
        || (rw as u64).saturating_mul(rh as u64) > MAX_DECODE_IMAGE_PIXELS
    {
        return None;
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rw as usize, rh as usize],
        rgba.as_raw(),
    ))
}

pub fn decode_bounded_image_with_generation(
    bytes: &[u8],
    generation: &RequestGeneration,
    ticket: u64,
) -> Option<(egui::ColorImage, Arc<Vec<u8>>)> {
    if !generation.is_current(ticket) {
        return None;
    }
    let img = decode_bounded_color_image(bytes)?;
    if !generation.is_current(ticket) {
        return None;
    }
    Some((img, Arc::new(bytes.to_vec())))
}

pub fn resolve_document_fetch_target(
    base_url: &str,
    raw_url: &str,
) -> Result<DeskImageFetchTarget, &'static str> {
    resolve_image_fetch_target(base_url, raw_url)
}

pub fn is_safe_https_external_url(raw_url: &str) -> bool {
    let raw = raw_url.trim();
    if raw.is_empty()
        || raw.len() > 2048
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\'))
    {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host_raw) = parsed.host_str() else {
        return false;
    };
    let host = host_raw
        .trim()
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    if host.is_empty()
        || matches!(
            host,
            "localhost" | "localhost.localdomain" | "ip6-localhost" | "ip6-loopback"
        )
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".lan")
        || host.ends_with(".home.arpa")
    {
        return false;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return is_public_ip(ip);
    }
    true
}

fn url_path_leaf(raw_url: &str) -> &str {
    let before_frag = raw_url.split('#').next().unwrap_or(raw_url);
    let before_query = before_frag.split('?').next().unwrap_or(before_frag);
    before_query
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
}

fn strip_file_display_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    for prefix in ["[Tập tin]", "[Tệp đính kèm]", "[File]"] {
        if trimmed == prefix {
            return "";
        }
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    trimmed
}

pub fn resolve_desk_file_name(msg: &DeskMessage, url: &str) -> (String, String) {
    let att_name = msg
        .attachments
        .iter()
        .find(|a| a.matches_url(url))
        .map(DeskAttachment::display_name)
        .filter(|s| !s.is_empty());
    let caption = strip_file_display_prefix(&msg.caption_text);
    let content = strip_file_display_prefix(&msg.content_text);
    let leaf = url_path_leaf(url);
    let candidate = if let Some(name) = att_name {
        name
    } else if !caption.is_empty() && !crate::chat::attachment_file_extension(caption).is_empty() {
        caption
    } else if !content.is_empty() && !crate::chat::attachment_file_extension(content).is_empty() {
        content
    } else if !leaf.is_empty() && !crate::chat::attachment_file_extension(leaf).is_empty() {
        leaf
    } else if !caption.is_empty() {
        caption
    } else if !content.is_empty() {
        content
    } else if !leaf.is_empty() {
        leaf
    } else {
        "Tệp đính kèm"
    };
    let clean_display: String = candidate
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let display = if clean_display.trim().is_empty() {
        "Tệp đính kèm".to_string()
    } else {
        clean_display.trim().to_string()
    };
    let mut ext = crate::chat::attachment_file_extension(&display);
    if ext.is_empty() {
        ext = crate::chat::attachment_file_extension(leaf);
    }
    (display, ext.trim().trim_start_matches('.').to_ascii_lowercase())
}

pub fn is_desk_document_previewable(filename: &str, url: &str) -> bool {
    let mut ext = crate::chat::attachment_file_extension(filename);
    if ext.is_empty() {
        ext = crate::chat::attachment_file_extension(url_path_leaf(url));
    }
    let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    !clean.is_empty() && crate::doc_preview::is_previewable_ext(&clean)
}

pub fn parse_desk_document_preview(bytes: &[u8], filename: &str) -> DeskParsedDocument {
    let ext = crate::chat::attachment_file_extension(filename)
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if bytes.is_empty() {
        return DeskParsedDocument {
            filename: filename.to_string(),
            ext,
            text: String::new(),
            sheets: Vec::new(),
            visual_pages: Vec::new(),
            error: Some("Tệp tài liệu trống.".to_string()),
        };
    }
    if bytes.len() > MAX_FETCH_DOCUMENT_BYTES {
        return DeskParsedDocument {
            filename: filename.to_string(),
            ext,
            text: String::new(),
            sheets: Vec::new(),
            visual_pages: Vec::new(),
            error: Some("Tệp vượt quá giới hạn xem trước 16 MB.".to_string()),
        };
    }
    if ext.is_empty() || !crate::doc_preview::is_previewable_ext(&ext) {
        let msg = if ext.is_empty() {
            "Định dạng tệp chưa hỗ trợ xem trước trực tiếp — hãy dùng 'Mở bản gốc'.".to_string()
        } else {
            format!("Định dạng .{ext} chưa hỗ trợ xem trước trực tiếp — hãy dùng 'Mở bản gốc'.")
        };
        return DeskParsedDocument {
            filename: filename.to_string(),
            ext,
            text: String::new(),
            sheets: Vec::new(),
            visual_pages: Vec::new(),
            error: Some(msg),
        };
    }

    let text_res = crate::doc_preview::extract_text(bytes, &ext);
    let (text, text_err) = match text_res {
        Ok(t) => (t, None),
        Err(e) => (String::new(), Some(e)),
    };
    let sheets = if crate::doc_preview::is_spreadsheet_ext(&ext) && !text.is_empty() {
        crate::doc_preview::parse_sheets_from_text(&text, &ext)
    } else {
        Vec::new()
    };
    let rendered_pngs = crate::doc_preview::render_visual_pages(
        bytes,
        &ext,
        crate::doc_preview::MAX_PREVIEW_PAGES,
    );
    let visual_pages: Vec<egui::ColorImage> = rendered_pngs
        .iter()
        .filter_map(|png| decode_bounded_color_image(png))
        .collect();
    let error = if visual_pages.is_empty() && sheets.is_empty() && text.trim().is_empty() {
        Some(text_err.unwrap_or_else(|| {
            "Không thể đọc nội dung tài liệu (tệp bị lỗi hoặc không được hỗ trợ).".to_string()
        }))
    } else {
        None
    };

    DeskParsedDocument {
        filename: filename.to_string(),
        ext,
        text,
        sheets,
        visual_pages,
        error,
    }
}

pub fn parse_desk_document_preview_if_current(
    bytes: &[u8],
    filename: &str,
    generation: &RequestGeneration,
    ticket: u64,
) -> Option<DeskParsedDocument> {
    if !generation.is_current(ticket) {
        return None;
    }
    let parsed = parse_desk_document_preview(bytes, filename);
    if !generation.is_current(ticket) {
        return None;
    }
    Some(parsed)
}

fn detect_safe_image_ext_from_bytes(bytes: &[u8]) -> Option<&'static str> {
    match detect_allowed_image_mime(bytes) {
        Some("image/png") => return Some("png"),
        Some("image/jpeg") => return Some("jpg"),
        Some("image/webp") => return Some("webp"),
        _ => {}
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        Some("gif")
    } else if bytes.len() >= 2 && bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    let head = stem.split('.').next().unwrap_or("").trim();
    let upper = head.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn sanitize_desk_image_filename(raw_hint: &str, raw_bytes: Option<&[u8]>) -> String {
    let no_ctrl: String = raw_hint
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .collect();
    let leaf = url_path_leaf(&no_ctrl);
    let no_ads = leaf.split(':').next().unwrap_or("");
    let no_dots = no_ads.replace("..", "");
    let replaced: String = no_dots
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = replaced
        .trim_matches(|c: char| matches!(c, '.' | '-' | '_' | ' ') || c.is_whitespace());
    let (raw_stem, raw_ext) = match cleaned.rsplit_once('.') {
        Some((s, e)) if !s.trim().is_empty() => (s.trim(), e.trim().to_ascii_lowercase()),
        _ => (cleaned, String::new()),
    };
    let safe_ext = raw_bytes
        .and_then(detect_safe_image_ext_from_bytes)
        .or_else(|| match raw_ext.as_str() {
            "png" => Some("png"),
            "jpg" => Some("jpg"),
            "jpeg" => Some("jpeg"),
            "webp" => Some("webp"),
            "gif" => Some("gif"),
            "bmp" => Some("bmp"),
            _ => None,
        })
        .unwrap_or("png");
    let stem_clean = raw_stem
        .trim_matches(|c: char| matches!(c, '.' | '-' | ' ') || c.is_whitespace());
    let mut stem: String = if stem_clean.is_empty() || is_windows_reserved_stem(stem_clean) {
        "citilap_image".to_string()
    } else {
        stem_clean.chars().take(80).collect()
    };
    stem = stem
        .trim_matches(|c: char| matches!(c, '.' | '-' | ' ') || c.is_whitespace())
        .to_string();
    if stem.is_empty() || is_windows_reserved_stem(&stem) {
        stem = "citilap_image".to_string();
    }
    format!("{stem}.{safe_ext}")
}

fn push_quote_key(out: &mut Vec<String>, val: &serde_json::Value) {
    match val {
        serde_json::Value::String(s) => {
            let clean = s.trim();
            if !clean.is_empty() {
                out.push(clean.to_string());
            }
        }
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push(i.to_string());
            } else if let Some(u) = n.as_u64() {
                out.push(u.to_string());
            }
        }
        _ => {}
    }
}

pub fn resolve_desk_quote_target_index(
    messages: &[DeskMessage],
    reply_to: &serde_json::Value,
) -> Option<usize> {
    let mut keys = Vec::new();
    match reply_to {
        serde_json::Value::String(_) | serde_json::Value::Number(_) => {
            push_quote_key(&mut keys, reply_to);
        }
        serde_json::Value::Object(map) => {
            if map.get("preview_only").and_then(|v| v.as_bool()) == Some(true) {
                return None;
            }
            for field in [
                "id",
                "message_id",
                "msg_id",
                "external_msg_id",
                "global_msg_id",
                "cli_msg_id",
                "client_msg_id",
                "client_request_id",
                "quote_msg_id",
                "reply_to_id",
            ] {
                if let Some(v) = map.get(field) {
                    push_quote_key(&mut keys, v);
                }
            }
        }
        _ => return None,
    }
    if keys.is_empty() {
        return None;
    }
    for key in &keys {
        if let Some(idx) = messages.iter().position(|m| m.id == *key) {
            return Some(idx);
        }
    }
    for key in &keys {
        if let Some(idx) = messages
            .iter()
            .position(|m| !m.external_msg_id.is_empty() && m.external_msg_id == *key)
        {
            return Some(idx);
        }
    }
    for key in &keys {
        if let Some(idx) = messages.iter().position(|m| {
            (!m.cli_msg_id.is_empty() && m.cli_msg_id == *key)
                || (!m.client_request_id.is_empty() && m.client_request_id == *key)
        }) {
            return Some(idx);
        }
    }
    None
}

fn quote_fallback_snippet_for_kind(content_kind: &str) -> &'static str {
    match content_kind.trim().to_ascii_uppercase().as_str() {
        "IMAGE" | "PHOTO" | "IMAGE_LIST" => "[Hình ảnh]",
        "FILE" => "[Tệp đính kèm]",
        "VIDEO" => "[Video]",
        "AUDIO" | "VOICE" | "VOICE_NOTE" => "[Tin nhắn thoại]",
        "STICKER" => "[Sticker]",
        "CALL" | "VOICE_CALL" | "AUDIO_CALL" | "VIDEO_CALL" | "CALL_LOG" | "MISSED_CALL" => {
            "[Cuộc gọi]"
        }
        "LOCATION" => "[Vị trí]",
        _ => "Tin trước đó",
    }
}

pub fn resolve_desk_quote_preview(
    messages: &[DeskMessage],
    reply_to: &serde_json::Value,
) -> DeskQuotePreview {
    let preview_only = reply_to
        .as_object()
        .and_then(|map| map.get("preview_only"))
        .and_then(|v| v.as_bool())
        == Some(true);
    let target_idx = resolve_desk_quote_target_index(messages, reply_to);
    let target_msg = target_idx.and_then(|idx| messages.get(idx));
    let mut sender_name = String::new();
    let mut content_text = String::new();
    let mut content_kind = String::new();
    let mut thumbnail_url: Option<String> = None;
    let mut recalled = target_msg.is_some_and(|tm| tm.is_recalled);
    if let Some(map) = reply_to.as_object() {
        if map
            .get("is_recalled")
            .or_else(|| map.get("recalled"))
            .and_then(|v| v.as_bool())
            == Some(true)
        {
            recalled = true;
        }
        if let Some(s) = map
            .get("sender_name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            sender_name = s.to_string();
        }
        if !recalled {
            if let Some(s) = map
                .get("content_text")
                .or_else(|| map.get("text"))
                .or_else(|| map.get("snippet"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                content_text = s.to_string();
            }
            if let Some(t) = map
                .get("thumbnail_url")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| {
                    !s.is_empty()
                        && (s.starts_with("https://")
                            || s.starts_with("/api/desk/v1/media/")
                            || s.starts_with("/api/media/"))
                })
            {
                thumbnail_url = Some(t.to_string());
            }
        }
        if let Some(s) = map
            .get("content_kind")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            content_kind = s.to_string();
        }
    }
    if let Some(tm) = target_msg {
        let tm_sender = tm.sender_name.trim();
        if !is_generic_sender_name(tm_sender) {
            sender_name = tm_sender.to_string();
        }
        if content_kind.is_empty() && !tm.content_kind.trim().is_empty() {
            content_kind = tm.content_kind.trim().to_string();
        }
        if !recalled {
            if content_text.is_empty() || tm.is_edited {
                if !tm.content_text.trim().is_empty() {
                    content_text = tm.content_text.trim().to_string();
                } else if !tm.caption_text.trim().is_empty() {
                    content_text = tm.caption_text.trim().to_string();
                }
            }
            if thumbnail_url.is_none() {
                if let Some(mm) = tm.media_metadata.as_ref() {
                    let t = mm.thumbnail_url.trim();
                    if !t.is_empty() {
                        thumbnail_url = Some(t.to_string());
                    }
                }
            }
            if thumbnail_url.is_none() {
                thumbnail_url = tm.resolved_image_urls().into_iter().next();
            }
        }
    }
    if recalled {
        thumbnail_url = None;
    }
    let snippet = if recalled {
        "[Tin nhắn đã thu hồi]".to_string()
    } else if !content_text.is_empty() {
        let sanitized = sanitize_desk_preview_text(&content_text, &content_kind, false);
        if sanitized.is_empty() {
            quote_fallback_snippet_for_kind(&content_kind).to_string()
        } else {
            sanitized
        }
    } else {
        quote_fallback_snippet_for_kind(&content_kind).to_string()
    };
    let has_jumpable_ref = !preview_only
        && (target_msg.is_some()
            || match reply_to {
                serde_json::Value::String(s) => !s.trim().is_empty(),
                serde_json::Value::Number(_) => true,
                serde_json::Value::Object(map) => ["id", "external_msg_id", "cli_msg_id", "msg_id"]
                    .iter()
                    .any(|k| extract_wire_string(map.get(*k)).is_some()),
                _ => false,
            });
    DeskQuotePreview {
        target_idx,
        target_msg_id: target_msg.map(|m| m.id.clone()),
        target_ref: if has_jumpable_ref {
            Some(reply_to.clone())
        } else {
            None
        },
        sender_name,
        snippet,
        content_kind,
        thumbnail_url,
        preview_only,
    }
}

fn extract_http_url(candidate: Option<&str>) -> Option<String> {
    let s = candidate?.trim();
    if s.starts_with("https://") || s.starts_with("http://") {
        Some(s.to_string())
    } else {
        None
    }
}

fn extract_wire_string(val: Option<&serde_json::Value>) -> Option<String> {
    match val? {
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn bounded_push_mentions(items: &[serde_json::Value]) -> Vec<serde_json::Value> {
    items.iter().take(32).filter_map(|item| {
        let field = |keys: &[&str]| keys.iter().find_map(|k| extract_wire_string(item.get(*k)));
        let number = |keys: &[&str]| field(keys).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let uid = field(&["uid", "user_id", "userId", "id"]).unwrap_or_default();
        let name = field(&["display_name", "displayName", "name", "dName"]).unwrap_or_default();
        let len = number(&["len", "length"]);
        if uid.is_empty() && name.is_empty() && len == 0 {
            return None;
        }
        let mut entry = serde_json::json!({
            "uid": clamp_utf8_str(&uid, 128), "pos": number(&["pos"]), "len": len,
        });
        if !name.is_empty() {
            entry["display_name"] = clamp_utf8_str(&name, MAX_ZALO_MSG_SENDER_NAME_BYTES).into();
        }
        Some(entry)
    }).collect()
}

pub(crate) fn push_mentions(raw: Option<&serde_json::Value>) -> Vec<serde_json::Value> {
    match raw {
        Some(serde_json::Value::Array(items)) => bounded_push_mentions(items),
        Some(serde_json::Value::String(s)) if s.len() <= 65536 => {
            serde_json::from_str::<Vec<serde_json::Value>>(s)
                .map(|items| bounded_push_mentions(&items)).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

fn resolve_zalo_image_url(msg: &ChatMessage) -> Option<String> {
    if let Some(u) = extract_http_url(msg.photo_original_url.as_deref()) {
        return Some(u);
    }
    if let Some(u) = extract_http_url(msg.link_thumb.as_deref()) {
        return Some(u);
    }
    if matches!(
        msg.kind,
        MessageKind::Photo | MessageKind::Gif | MessageKind::Video | MessageKind::Sticker
    ) {
        if let Some(u) = extract_http_url(msg.link_url.as_deref()) {
            return Some(u);
        }
    }
    for key in ["imageUrl", "image_url", "hd", "href", "thumb", "url"] {
        if let Some(v) = msg.wire_ref.fields.get(key) {
            if let Some(u) = extract_http_url(v.as_str()) {
                return Some(u);
            }
        }
    }
    None
}

fn resolve_zalo_msg_type(msg: &ChatMessage, image_url: Option<&str>) -> String {
    if let Some(raw) = extract_wire_string(msg.wire_ref.original_type.as_ref()) {
        return raw;
    }
    match msg.kind {
        MessageKind::Photo => "chat.photo".to_string(),
        MessageKind::Video => "chat.video.msg".to_string(),
        MessageKind::Voice => "chat.voice".to_string(),
        MessageKind::Sticker => "chat.sticker".to_string(),
        MessageKind::File => "share.file".to_string(),
        MessageKind::Link => "chat.recommended".to_string(),
        MessageKind::Location => "chat.location.new".to_string(),
        MessageKind::Contact => "chat.contact".to_string(),
        MessageKind::Gif => "chat.gif".to_string(),
        MessageKind::Recall => "chat.undo".to_string(),
        MessageKind::System => "chat.system".to_string(),
        MessageKind::Action => "chat.list.action".to_string(),
        MessageKind::WebContent => "chat.webcontent".to_string(),
        MessageKind::Delete => "chat.delete".to_string(),
        MessageKind::Text | MessageKind::Unknown => {
            if image_url.is_some() {
                "chat.photo".to_string()
            } else if msg.sticker_id.is_some() {
                "chat.sticker".to_string()
            } else if msg.location.is_some() {
                "chat.location.new".to_string()
            } else if msg.link_url.is_some() {
                "chat.recommended".to_string()
            } else {
                "webchat".to_string()
            }
        }
    }
}

/// Extract a non-empty, non-zero `cliMsgId` / `cli_msg_id` string from a stored Zalo `raw_json` blob.
pub fn extract_cli_msg_id_from_raw_json(raw_json: &str) -> Option<String> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return None;
    }
    let val = serde_json::from_str::<serde_json::Value>(trimmed).ok()?;
    for key in ["cli_msg_id", "cliMsgId", "clientId", "client_message_id"] {
        if let Some(s) = extract_wire_string(val.get(key)).filter(|id| id != "0") {
            return Some(clamp_utf8_str(&s, 128));
        }
    }
    None
}

fn resolve_zalo_cli_msg_id(msg: &ChatMessage) -> Option<String> {
    if let Some(s) = extract_wire_string(msg.wire_ref.client_id.as_ref()).filter(|id| id != "0") {
        return Some(clamp_utf8_str(&s, 128));
    }
    let cmid = msg.client_message_id.trim();
    if !cmid.is_empty() && cmid != "0" {
        return Some(clamp_utf8_str(cmid, 128));
    }
    for key in ["cliMsgId", "cli_msg_id", "clientId", "client_message_id"] {
        if let Some(s) = extract_wire_string(msg.wire_ref.fields.get(key)).filter(|id| id != "0") {
            return Some(clamp_utf8_str(&s, 128));
        }
    }
    if let Some(hist) = msg.history_source.as_ref() {
        for key in ["cliMsgId", "cli_msg_id", "clientId", "client_message_id"] {
            if let Some(s) = extract_wire_string(hist.get(key)).filter(|id| id != "0") {
                return Some(clamp_utf8_str(&s, 128));
            }
        }
    }
    None
}

pub(crate) fn group_avatar_for_push(group: bool, raw: Option<&str>) -> Option<String> {
    if !group {
        return None;
    }
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    let url = raw.strip_prefix("http://").map_or_else(|| raw.to_owned(), |v| format!("https://{v}"));
    let path = url.strip_prefix("https://")?;
    let (host, image) = path.split_once('/')?;
    let (prefix, suffix) = host.strip_suffix(".zadn.vn")?.split_once("-ava-")?;
    (url.len() <= 512
        && !prefix.is_empty() && !suffix.is_empty() && !host.contains("..")
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        && !image.is_empty()
        && !image.contains("..")
        && image.bytes().all(|b| b.is_ascii_alphanumeric() || b"._/-".contains(&b)))
        .then_some(url)
}

pub(crate) fn member_avatar_for_push(group: bool, id: Option<&str>, raw: Option<&str>) -> Option<String> {
    let id = id?.trim();
    if id.is_empty() || id == "0" || id.len() > 128 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    group_avatar_for_push(group, raw).filter(|url| !url.ends_with("/default"))
}

fn native_member_avatar(thread: &Thread, sender: Option<&str>) -> Option<String> {
    let id = sender?;
    let member = thread.presentation.members.iter().find(|m| m.id == id)?;
    member_avatar_for_push(thread.is_group, Some(id), member.avatar.as_deref())
}

pub fn build_zalo_push_message(
    uin: &str,
    thread: &Thread,
    msg: &ChatMessage,
) -> Option<DeskZaloPushMessage> {
    build_zalo_push_message_inner(uin, thread, msg, false)
}

fn build_zalo_push_message_inner(
    uin: &str,
    thread: &Thread,
    msg: &ChatMessage,
    allow_history: bool,
) -> Option<DeskZaloPushMessage> {
    let tid = thread.id.trim();
    let mid = msg.id.trim();
    if tid.is_empty() || tid == "0" || mid.is_empty() {
        return None;
    }
    if msg.backup_local_id.is_some()
        || mid.starts_with("backup:")
        || (!allow_history && msg.history_source.is_some())
    {
        return None;
    }
    let text = msg.text.trim();
    let image_url = resolve_zalo_image_url(msg);
    let has_media_or_structured = image_url.is_some()
        || msg.sticker_id.is_some()
        || msg.link_url.is_some()
        || msg.location.is_some()
        || !matches!(msg.kind, MessageKind::Text | MessageKind::Unknown);
    if text.is_empty() && !has_media_or_structured {
        return None;
    }

    let sender_id = extract_wire_string(msg.wire_ref.sender.as_ref())
        .or_else(|| crate::chat::sidebar_sender_id(msg)).or_else(|| {
        if msg.is_outgoing {
            let own = uin.trim();
            if own.is_empty() {
                None
            } else {
                Some(own.to_string())
            }
        } else if !thread.is_group {
            Some(tid.to_string())
        } else {
            None
        }
    });
    let msg_type = resolve_zalo_msg_type(msg, image_url.as_deref());
    let cli_msg_id = resolve_zalo_cli_msg_id(msg);
    let reply_to_id = msg
        .reply_to_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let (reply_to_sender, reply_to_text) = if reply_to_id.is_some() {
        let quote_obj = msg
            .wire_ref
            .fields
            .get("quote")
            .and_then(|v| v.as_object());
        let sender = msg
            .reply_to_sender
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| {
                quote_obj.and_then(|q| {
                    ["fromD", "fromDisplayName", "sender_name", "senderName", "dName"]
                        .iter()
                        .find_map(|k| q.get(*k).and_then(|v| v.as_str()).map(str::trim))
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                })
            });
        let qtext = msg
            .reply_to_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| {
                quote_obj.and_then(|q| {
                    ["msg", "text", "content_text"]
                        .iter()
                        .find_map(|k| q.get(*k).and_then(|v| v.as_str()).map(str::trim))
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                })
            });
        (
            clamp_utf8_opt(sender.as_deref(), MAX_ZALO_MSG_SENDER_NAME_BYTES),
            clamp_utf8_opt(qtext.as_deref(), 512),
        )
    } else {
        (None, None)
    };

    Some(DeskZaloPushMessage {
        media_metadata: DeskMediaMetadata::from_album(msg.media_group.as_ref()),
        mentions: push_mentions(msg.wire_ref.fields.get("mentions").or_else(|| {
            msg.history_source.as_ref().and_then(|s| s.pointer("/meta/mentionsList"))
        })),
        thread_id: clamp_utf8_str(tid, 64),
        thread_name: clamp_utf8_opt(Some(&thread.name), MAX_ZALO_MSG_THREAD_NAME_BYTES),
        sender_avatar: if msg.is_outgoing { None } else { native_member_avatar(thread, sender_id.as_deref()) },
        group_avatar: group_avatar_for_push(thread.is_group, thread.avatar.as_deref()),
        thread_type: if thread.is_group { 1 } else { 0 },
        msg_id: clamp_utf8_str(mid, 128),
        cli_msg_id: clamp_utf8_opt(cli_msg_id.as_deref(), 128),
        is_self: msg.is_outgoing,
        ts: if msg.ts > 0 { Some(msg.ts) } else { None },
        sender_id: clamp_utf8_opt(sender_id.as_deref(), 128),
        sender_name: clamp_utf8_opt(Some(&msg.sender), MAX_ZALO_MSG_SENDER_NAME_BYTES),
        msg_type: clamp_utf8_str(&msg_type, 64),
        image_url: clamp_utf8_opt(image_url.as_deref(), MAX_ZALO_MSG_IMAGE_URL_BYTES),
        reply_to_id: clamp_utf8_opt(reply_to_id.as_deref(), 128),
        reply_to_sender,
        reply_to_text,
        text: clamp_utf8_str(text, MAX_ZALO_MSG_TEXT_BYTES),
    })
}

pub fn collect_recent_zalo_ensure_messages(
    uin: &str,
    thread: &Thread,
    max_count: usize,
) -> Vec<DeskZaloPushMessage> {
    if max_count == 0 {
        return Vec::new();
    }
    let mut ordered: Vec<&ChatMessage> = thread.messages.iter().collect();
    ordered.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.id.cmp(&b.id)));
    let mut all: Vec<DeskZaloPushMessage> = ordered
        .into_iter()
        .filter_map(|m| build_zalo_push_message_inner(uin, thread, m, true))
        .collect();
    if all.len() > max_count {
        let drop_n = all.len() - max_count;
        all.drain(..drop_n);
    }
    all
}

pub fn mark_known_zalo_messages(dedup: &mut DeskZaloDedupCache, uin: &str, threads: &[Thread]) {
    let clean_uin = uin.trim();
    if clean_uin.is_empty() {
        return;
    }
    for t in threads {
        let tid = t.id.trim();
        if tid.is_empty() || tid == "0" {
            continue;
        }
        for m in &t.messages {
            let mid = m.id.trim();
            if !mid.is_empty() {
                dedup.insert(clean_uin, tid, mid);
            }
        }
    }
}

pub fn collect_live_zalo_push_messages(
    dedup: &mut DeskZaloDedupCache,
    uin: &str,
    updates: &[Thread],
    existing_threads: &[Thread],
) -> Vec<DeskZaloPushMessage> {
    collect_live_zalo_push_messages_filtered(dedup, uin, updates, existing_threads, &HashSet::new())
}

pub fn collect_live_zalo_push_messages_filtered(
    dedup: &mut DeskZaloDedupCache,
    uin: &str,
    updates: &[Thread],
    existing_threads: &[Thread],
    hidden_ids: &HashSet<String>,
) -> Vec<DeskZaloPushMessage> {
    let clean_uin = uin.trim();
    if clean_uin.is_empty() {
        return Vec::new();
    }
    mark_known_zalo_messages(dedup, clean_uin, existing_threads);
    let mut effective_hidden: HashSet<&str> = hidden_ids.iter().map(String::as_str).collect();
    for t in existing_threads {
        if t.presentation.hidden {
            let tid = t.id.trim();
            if !tid.is_empty() {
                effective_hidden.insert(tid);
            }
        }
    }
    for t in updates {
        if t.presentation.hidden {
            let tid = t.id.trim();
            if !tid.is_empty() {
                effective_hidden.insert(tid);
            }
        }
    }
    let mut out = Vec::new();
    for t in updates {
        let tid = t.id.trim();
        if tid.is_empty() || tid == "0" || t.presentation.hidden || effective_hidden.contains(tid) {
            continue;
        }
        for m in &t.messages {
            let mid = m.id.trim();
            if mid.is_empty() || !dedup.insert(clean_uin, tid, mid) {
                continue;
            }
            if let Some(payload) = build_zalo_push_message(clean_uin, t, m) {
                out.push(payload);
            }
        }
    }
    out
}

pub const NATIVE_ZALO_ID_PREFIX: &str = "native_zalo:";
pub const NATIVE_ZALO_READONLY_REASON: &str =
    "Đang tự động liên kết phiên Zalo với CitiLap Bridge để đồng bộ hội thoại...";
pub const NATIVE_ZALO_READY_HANDOFF_LABEL: &str = "Zalo · Nhấn để đồng bộ chat";
pub const NATIVE_ZALO_SYNCING_REASON: &str = "Đang đồng bộ hội thoại Zalo với Bridge...";
pub const NATIVE_ZALO_PAUSED_REASON: &str =
    "Tài khoản Zalo đang tạm dừng trên Bridge — bật Đang hoạt động trong mục Tài khoản.";
pub const NATIVE_ZALO_CONN_READONLY_REASON: &str = NATIVE_ZALO_SYNCING_REASON;
pub const NATIVE_ZALO_STOP_ALL_REASON: &str = "STOP_ALL đang bật — tạm khóa gửi tin nhắn.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeZaloRoutingState {
    NoConnection,
    StopAll,
    AccountPaused,
    ConnectionReadonly,
    ReadyToSync,
}

pub fn has_enabled_zalo_ctdozlite_connection(
    uin: &str,
    connections: &[DeskConnectionInfo],
) -> bool {
    let clean_uin = uin.trim();
    if clean_uin.is_empty() {
        return false;
    }
    connections.iter().any(|c| {
        c.enabled
            && c.connector_type == "zalo_ctdozlite"
            && c.external_id.as_deref().map(str::trim) == Some(clean_uin)
    })
}

pub fn native_zalo_routing_state(
    uin: &str,
    connections: &[DeskConnectionInfo],
    accounts: &[DeskAccount],
    stop_all: bool,
) -> NativeZaloRoutingState {
    let clean_uin = uin.trim();
    if clean_uin.is_empty() {
        return NativeZaloRoutingState::NoConnection;
    }
    let Some(conn) = connections.iter().find(|c| {
        c.enabled
            && c.connector_type == "zalo_ctdozlite"
            && c.external_id.as_deref().map(str::trim) == Some(clean_uin)
    }) else {
        return NativeZaloRoutingState::NoConnection;
    };
    if stop_all {
        return NativeZaloRoutingState::StopAll;
    }
    let account_active = conn.account_id.as_deref().is_some_and(|aid| {
        accounts.iter().any(|a| {
            a.id == aid && !a.stop_flag && a.status.eq_ignore_ascii_case("ACTIVE")
        })
    });
    if !account_active {
        return NativeZaloRoutingState::AccountPaused;
    }
    NativeZaloRoutingState::ReadyToSync
}

#[derive(Debug, Clone, Default)]
pub struct NativeZaloSnapshot {
    pub logged_in: bool,
    pub user_uin: String,
    pub user_name: String,
    pub threads: Vec<Thread>,
    pub pinned_ids: Vec<String>,
    pub hidden_ids: HashSet<String>,
    pub unread_counts: HashMap<String, usize>,
}

/// Independent Bridge connection summary for Host operator UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostBridgeStatusSummary {
    pub connected: bool,
    pub label: String,
    pub detail: String,
}

/// Independent per-nick Zalo status row for Host operator UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostNickStatusRow {
    pub uin: String,
    pub label: String,
    pub status: String,
    pub is_active_native: bool,
}

/// Independent Zalo incoming push queue summary for Host operator UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPushQueueStatusSummary {
    pub pending: usize,
    pub in_flight: usize,
    pub quarantined: usize,
    pub auth_paused: bool,
    pub retry_label: String,
}

/// Combined three-part Host status overview: Bridge connection, per-nick Zalo status, and push queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostStatusOverview {
    pub bridge: HostBridgeStatusSummary,
    pub nicks: Vec<HostNickStatusRow>,
    pub push_queue: HostPushQueueStatusSummary,
}

/// Input snapshot used to compute the three-part Host status overview.
pub struct HostStatusInput<'a> {
    pub base_url: &'a str,
    pub has_token: bool,
    pub connected: bool,
    pub bootstrap_loaded: bool,
    pub stop_all: bool,
    pub native_zalo: &'a NativeZaloSnapshot,
    pub connections: &'a [DeskConnectionInfo],
    pub auto_bind_conflict_errors: &'a HashMap<String, String>,
    pub queue_pending: usize,
    pub queue_in_flight: usize,
    pub queue_quarantined: usize,
    pub queue_auth_paused: bool,
    pub queue_last_error: &'a str,
    pub queue_retry_scheduled: bool,
}

/// Build the three independent Host status sections from current runtime state.
pub fn build_host_status_overview(input: &HostStatusInput<'_>) -> HostStatusOverview {
    let base_url = input.base_url;
    let has_token = input.has_token;
    let connected = input.connected;
    let bootstrap_loaded = input.bootstrap_loaded;
    let stop_all = input.stop_all;
    let native_zalo = input.native_zalo;
    let connections = input.connections;
    let auto_bind_conflict_errors = input.auto_bind_conflict_errors;
    let queue_pending = input.queue_pending;
    let queue_in_flight = input.queue_in_flight;
    let queue_quarantined = input.queue_quarantined;
    let queue_auth_paused = input.queue_auth_paused;
    let queue_last_error = input.queue_last_error;
    let queue_retry_scheduled = input.queue_retry_scheduled;
    let bridge = if validate_bridge_base_url(base_url).is_err() {
        HostBridgeStatusSummary {
            connected: false,
            label: "URL không an toàn".to_string(),
            detail: unsafe_bridge_url_vietnamese_error().to_string(),
        }
    } else if !has_token {
        HostBridgeStatusSummary {
            connected: false,
            label: "Thiếu API Token".to_string(),
            detail: "Chưa cấu hình token kết nối Bridge.".to_string(),
        }
    } else if !connected {
        HostBridgeStatusSummary {
            connected: false,
            label: "Chưa kết nối".to_string(),
            detail: format!("Không kết nối được tới {base_url}."),
        }
    } else if !bootstrap_loaded {
        HostBridgeStatusSummary {
            connected: true,
            label: "Đang đồng bộ".to_string(),
            detail: "Đang tải cấu hình khởi động từ Bridge.".to_string(),
        }
    } else if stop_all {
        HostBridgeStatusSummary {
            connected: true,
            label: "STOP_ALL ĐANG BẬT".to_string(),
            detail: "Toàn bộ tác vụ gửi ra ngoài đang tạm dừng.".to_string(),
        }
    } else {
        HostBridgeStatusSummary {
            connected: true,
            label: "Đã kết nối".to_string(),
            detail: format!("Sẵn sàng đồng bộ với {base_url}."),
        }
    };

    let mut nicks = Vec::new();
    let active_uin = native_zalo.user_uin.trim();
    let zalo_conns: Vec<&DeskConnectionInfo> = connections
        .iter()
        .filter(|c| c.connector_type == "zalo_ctdozlite" || c.connector_type == "zalo_personal")
        .collect();
    if native_zalo.logged_in && !active_uin.is_empty() {
        let name = if native_zalo.user_name.trim().is_empty() {
            active_uin.to_string()
        } else {
            native_zalo.user_name.trim().to_string()
        };
        let matching_conn = zalo_conns
            .iter()
            .find(|c| c.external_id.as_deref().unwrap_or("").trim() == active_uin);
        let status = if let Some(err) = auto_bind_conflict_errors.get(active_uin) {
            format!("WRONG_UIN ({err})")
        } else if let Some(c) = matching_conn {
            if c.enabled {
                "CONNECTED".to_string()
            } else {
                "OFFLINE (Đã tắt trên Bridge)".to_string()
            }
        } else if !zalo_conns.is_empty() {
            "WRONG_UIN (Lệch kết nối Bridge)".to_string()
        } else {
            "CONNECTED (Chưa liên kết Bridge)".to_string()
        };
        nicks.push(HostNickStatusRow {
            uin: active_uin.to_string(),
            label: name,
            status,
            is_active_native: true,
        });
    } else {
        let has_connected_bridge_zalo = zalo_conns.iter().any(|c| {
            c.enabled
                && (c.status.eq_ignore_ascii_case("CONNECTED")
                    || c.status.eq_ignore_ascii_case("OK")
                    || c.status.eq_ignore_ascii_case("ACTIVE"))
        });
        nicks.push(HostNickStatusRow {
            uin: String::new(),
            label: "Phiên Zalo cục bộ".to_string(),
            status: if has_connected_bridge_zalo {
                "STANDBY (Các nick đang kết nối qua Bridge)".to_string()
            } else {
                "NEEDS_QR".to_string()
            },
            is_active_native: true,
        });
    }
    for conn in zalo_conns {
        let uin = conn.external_id.as_deref().unwrap_or("").trim();
        if !active_uin.is_empty() && uin == active_uin {
            continue;
        }
        let status = if !conn.enabled {
            "OFFLINE".to_string()
        } else if conn.status.eq_ignore_ascii_case("CONNECTED")
            || conn.status.eq_ignore_ascii_case("OK")
            || conn.status.eq_ignore_ascii_case("ACTIVE")
        {
            "CONNECTED".to_string()
        } else if conn.status.trim().is_empty() {
            "OFFLINE".to_string()
        } else {
            conn.status.trim().to_string()
        };
        nicks.push(HostNickStatusRow {
            uin: uin.to_string(),
            label: conn.label.trim().to_string(),
            status,
            is_active_native: false,
        });
    }

    let retry_label = if queue_auth_paused {
        "Tạm dừng do 401/403 — cần cập nhật token".to_string()
    } else if queue_quarantined > 0 {
        format!("Có {queue_quarantined} tin đã cách ly")
    } else if queue_retry_scheduled {
        "Đang chờ thử lại tự động".to_string()
    } else if !queue_last_error.trim().is_empty() {
        format!("Lỗi gần nhất: {}", queue_last_error.trim())
    } else if queue_pending > 0 || queue_in_flight > 0 {
        "Đang đẩy lên Bridge".to_string()
    } else {
        "Ổn định (hàng đợi trống)".to_string()
    };

    HostStatusOverview {
        bridge,
        nicks,
        push_queue: HostPushQueueStatusSummary {
            pending: queue_pending,
            in_flight: queue_in_flight,
            quarantined: queue_quarantined,
            auth_paused: queue_auth_paused,
            retry_label,
        },
    }
}

pub fn make_native_zalo_conv_id(uin: &str, thread_id: &str) -> String {
    format!("{NATIVE_ZALO_ID_PREFIX}{}:{}", uin.trim(), thread_id.trim())
}

pub fn is_native_zalo_conv_id(conv_id: &str) -> bool {
    parse_native_zalo_conv_id(conv_id).is_some()
}

pub fn can_mutate_crm(conv_id: &str) -> bool {
    !is_native_zalo_conv_id(conv_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskZaloCallTarget {
    pub partner_id: String,
    pub partner_name: String,
    pub is_group: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskZaloCallBlockReason {
    CallPermissionDenied,
    BridgeNotReady,
    NotLoggedIn,
    AccountSwitchInFlight,
    CallAlreadyActive,
    StopAllActive,
    NoSelectedConversation,
    NotZaloConversation,
    GroupCallUnsupported,
    HiddenOrPinProtected,
    AccountInactiveOrStopped,
    UinOrConnectionMismatch,
    InvalidPartnerId,
}

impl DeskZaloCallBlockReason {
    pub fn vietnamese_message(&self) -> &'static str {
        match self {
            Self::CallPermissionDenied => "Chưa có quyền gọi trên tài khoản Zalo đang chọn.",
            Self::BridgeNotReady => {
                "Bridge chưa kết nối hoặc chưa đồng bộ trạng thái an toàn (STOP_ALL) — tạm khóa gọi Zalo."
            }
            Self::NotLoggedIn => "Chưa đăng nhập phiên Zalo trên máy này.",
            Self::AccountSwitchInFlight => "Đang chuyển tài khoản Zalo — tạm khóa gọi.",
            Self::CallAlreadyActive => "Đang có cuộc gọi Zalo hoạt động.",
            Self::StopAllActive => "STOP_ALL đang bật — tạm khóa gọi Zalo.",
            Self::NoSelectedConversation => {
                "Chọn một liên hệ Zalo 1-1 trong danh sách hội thoại chung để gọi."
            }
            Self::NotZaloConversation => "Hội thoại đang chọn không thuộc kênh Zalo.",
            Self::GroupCallUnsupported => {
                "Chỉ hỗ trợ gọi thoại/video 1-1 cho liên hệ Zalo cá nhân (không gọi nhóm tại đây)."
            }
            Self::HiddenOrPinProtected => {
                "Hội thoại Zalo đang ẩn hoặc bảo vệ bằng PIN — không cho phép gọi từ tiện ích."
            }
            Self::AccountInactiveOrStopped => {
                "Tài khoản Zalo trên Bridge đang tạm dừng hoặc không hoạt động — tạm khóa gọi."
            }
            Self::UinOrConnectionMismatch => {
                "Không khớp chính xác phiên Zalo đang đăng nhập hoặc kết nối không xác định — tạm khóa gọi."
            }
            Self::InvalidPartnerId => "Mã người nhận Zalo không hợp lệ — không thể gọi.",
        }
    }
}

pub struct DeskZaloCallContext<'a> {
    pub bridge_connected: bool,
    pub bootstrap_loaded: bool,
    pub logged_in: bool,
    pub current_uin: &'a str,
    pub account_switch_in_flight: bool,
    pub has_active_call: bool,
    pub stop_all: bool,
    pub selected_conv_id: Option<&'a str>,
    pub active_conv: Option<&'a DeskThread>,
    pub accounts: &'a [DeskAccount],
    pub connections: &'a [DeskConnectionInfo],
    pub native_zalo: &'a NativeZaloSnapshot,
    pub hidden_ids: &'a HashSet<String>,
}

pub fn resolve_zalo_call_target(
    ctx: &DeskZaloCallContext<'_>,
) -> Result<DeskZaloCallTarget, DeskZaloCallBlockReason> {
    resolve_zalo_peer(ctx, false)
}

pub fn resolve_zalo_peer(
    ctx: &DeskZaloCallContext<'_>,
    allow_group: bool,
) -> Result<DeskZaloCallTarget, DeskZaloCallBlockReason> {
    let DeskZaloCallContext {
        bridge_connected,
        bootstrap_loaded,
        logged_in,
        current_uin,
        account_switch_in_flight,
        has_active_call,
        stop_all,
        selected_conv_id,
        active_conv,
        accounts,
        connections,
        native_zalo,
        hidden_ids,
    } = *ctx;
    if !bridge_connected || !bootstrap_loaded {
        return Err(DeskZaloCallBlockReason::BridgeNotReady);
    }
    let clean_uin = current_uin.trim();
    if !logged_in || clean_uin.is_empty() {
        return Err(DeskZaloCallBlockReason::NotLoggedIn);
    }
    if account_switch_in_flight {
        return Err(DeskZaloCallBlockReason::AccountSwitchInFlight);
    }
    if has_active_call {
        return Err(DeskZaloCallBlockReason::CallAlreadyActive);
    }
    if stop_all {
        return Err(DeskZaloCallBlockReason::StopAllActive);
    }
    let Some(sel_id) = selected_conv_id else {
        return Err(DeskZaloCallBlockReason::NoSelectedConversation);
    };
    let Some(conv) = active_conv.filter(|c| c.id == sel_id) else {
        return Err(DeskZaloCallBlockReason::NoSelectedConversation);
    };
    if conv.channel_type != "ZALO" {
        return Err(DeskZaloCallBlockReason::NotZaloConversation);
    }
    let group = conv.peer_kind.eq_ignore_ascii_case("GROUP");
    if group && !allow_group {
        return Err(DeskZaloCallBlockReason::GroupCallUnsupported);
    }

    if let Some((conv_uin, raw_tid)) = parse_native_zalo_conv_id(&conv.id) {
        if !native_zalo.logged_in
            || native_zalo.user_uin.trim() != clean_uin
            || conv_uin != clean_uin
        {
            return Err(DeskZaloCallBlockReason::UinOrConnectionMismatch);
        }
        let uin_blocked_by_conn_account = connections.iter().any(|c| {
            matches!(c.connector_type.as_str(), "zalo_ctdozlite" | "zalo_personal")
                && c.external_id.as_deref().map(str::trim) == Some(clean_uin)
                && c.account_id.as_deref().is_some_and(|aid| {
                    accounts.iter().any(|a| {
                        a.id == aid && (a.stop_flag || !a.status.eq_ignore_ascii_case("ACTIVE"))
                    })
                })
        });
        let uin_blocked_by_direct_account = accounts.iter().any(|a| {
            (a.id == format!("acc_zalo_{clean_uin}")
                || a.id == format!("zalo_native:{clean_uin}")
                || a.id == clean_uin)
                && (a.stop_flag || !a.status.eq_ignore_ascii_case("ACTIVE"))
        });
        if uin_blocked_by_conn_account || uin_blocked_by_direct_account {
            return Err(DeskZaloCallBlockReason::AccountInactiveOrStopped);
        }
        if hidden_ids.contains(raw_tid) || native_zalo.hidden_ids.contains(raw_tid) {
            return Err(DeskZaloCallBlockReason::HiddenOrPinProtected);
        }
        let Some(raw_thread) = native_zalo.threads.iter().find(|t| t.id.trim() == raw_tid) else {
            return Err(DeskZaloCallBlockReason::UinOrConnectionMismatch);
        };
        if raw_thread.presentation.hidden {
            return Err(DeskZaloCallBlockReason::HiddenOrPinProtected);
        }
        if raw_thread.is_group != group {
            return Err(DeskZaloCallBlockReason::GroupCallUnsupported);
        }
        if raw_tid.is_empty() || raw_tid == "0" || !raw_tid.bytes().all(|b| b.is_ascii_digit()) {
            return Err(DeskZaloCallBlockReason::InvalidPartnerId);
        }
        let partner_name = if !conv.customer_name.trim().is_empty() {
            conv.customer_name.trim().to_string()
        } else if !raw_thread.name.trim().is_empty() {
            raw_thread.name.trim().to_string()
        } else {
            raw_tid.to_string()
        };
        return Ok(DeskZaloCallTarget {
            partner_id: raw_tid.to_string(),
            partner_name,
            is_group: group,
        });
    }

    let Some(rest) = conv.external_thread_id.strip_prefix("zalo:") else {
        return Err(DeskZaloCallBlockReason::UinOrConnectionMismatch);
    };
    let Some((conn_id, raw_tid)) = rest.split_once(':') else {
        return Err(DeskZaloCallBlockReason::UinOrConnectionMismatch);
    };
    let conn_id = conn_id.trim();
    let raw_tid = raw_tid.trim();
    if conn_id.is_empty() || raw_tid.is_empty() || raw_tid == "0" {
        return Err(DeskZaloCallBlockReason::InvalidPartnerId);
    }
    if hidden_ids.contains(raw_tid)
        || native_zalo.hidden_ids.contains(raw_tid)
        || native_zalo
            .threads
            .iter()
            .any(|t| t.id.trim() == raw_tid && t.presentation.hidden)
    {
        return Err(DeskZaloCallBlockReason::HiddenOrPinProtected);
    }
    if native_zalo
        .threads
        .iter()
        .any(|t| t.id.trim() == raw_tid && t.is_group != group)
    {
        return Err(DeskZaloCallBlockReason::GroupCallUnsupported);
    }
    let account_ok = accounts.iter().any(|a| {
        a.id == conv.account_id && !a.stop_flag && a.status.eq_ignore_ascii_case("ACTIVE")
    });
    if !account_ok {
        return Err(DeskZaloCallBlockReason::AccountInactiveOrStopped);
    }
    let matching_conns = connections
        .iter()
        .filter(|c| {
            c.id == conn_id
                && matches!(c.connector_type.as_str(), "zalo_ctdozlite" | "zalo_personal")
                && c.enabled
                && c.status.eq_ignore_ascii_case("CONNECTED")
                && c.external_id.as_deref().map(str::trim) == Some(clean_uin)
                && c.account_id.as_deref() == Some(conv.account_id.as_str())
        })
        .count();
    if matching_conns != 1 {
        return Err(DeskZaloCallBlockReason::UinOrConnectionMismatch);
    }
    if !raw_tid.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DeskZaloCallBlockReason::InvalidPartnerId);
    }
    let partner_name = if !conv.customer_name.trim().is_empty() {
        conv.customer_name.trim().to_string()
    } else {
        raw_tid.to_string()
    };
    Ok(DeskZaloCallTarget {
        partner_id: raw_tid.to_string(),
        partner_name,
        is_group: group,
    })
}

pub fn parse_native_zalo_conv_id(conv_id: &str) -> Option<(&str, &str)> {
    let rest = conv_id.strip_prefix(NATIVE_ZALO_ID_PREFIX)?;
    let (uin, tid) = rest.split_once(':')?;
    let uin = uin.trim();
    let tid = tid.trim();
    if uin.is_empty() || tid.is_empty() || tid == "0" {
        return None;
    }
    Some((uin, tid))
}

fn format_vn_timestamp_ms(ts_ms: i64) -> String {
    if ts_ms <= 0 {
        return String::new();
    }
    let Some(dt) = chrono::DateTime::from_timestamp_millis(ts_ms)
        .and_then(|d| d.checked_add_signed(chrono::Duration::hours(7)))
    else {
        return String::new();
    };
    dt.format("%H:%M %d/%m").to_string()
}

fn native_zalo_content_kind(msg: &ChatMessage, image_url: Option<&str>) -> String {
    if msg.sticker_id.is_some() || matches!(msg.kind, MessageKind::Sticker) {
        return "STICKER".to_string();
    }
    match msg.kind {
        MessageKind::Photo | MessageKind::Gif => "IMAGE".to_string(),
        MessageKind::Video => "VIDEO".to_string(),
        MessageKind::Voice => "AUDIO".to_string(),
        MessageKind::File => "FILE".to_string(),
        MessageKind::Link => "LINK".to_string(),
        MessageKind::Location => "LOCATION".to_string(),
        _ if image_url.is_some() => "IMAGE".to_string(),
        _ => "TEXT".to_string(),
    }
}

pub fn exact_bridge_zalo_match(
    bridge_thread: &DeskThread,
    uin: &str,
    thread_id: &str,
    connections: &[DeskConnectionInfo],
) -> bool {
    let clean_uin = uin.trim();
    let clean_tid = thread_id.trim();
    if clean_uin.is_empty() || clean_tid.is_empty() || clean_tid == "0" {
        return false;
    }
    if bridge_thread.channel_type != "ZALO" {
        return false;
    }
    let Some(rest) = bridge_thread.external_thread_id.strip_prefix("zalo:") else {
        return false;
    };
    let Some((conn_id, raw_tid)) = rest.split_once(':') else {
        return false;
    };
    if conn_id.trim().is_empty() || raw_tid.trim() != clean_tid {
        return false;
    }
    connections.iter().any(|c| {
        c.id == conn_id
            && matches!(c.connector_type.as_str(), "zalo_ctdozlite" | "zalo_personal")
            && c.external_id.as_deref().map(str::trim) == Some(clean_uin)
            && c.account_id.as_deref() == Some(bridge_thread.account_id.as_str())
    })
}

fn build_native_zalo_desk_thread(
    snapshot: &NativeZaloSnapshot,
    thread: &Thread,
    connections: &[DeskConnectionInfo],
    accounts: &[DeskAccount],
    stop_all: bool,
) -> Option<DeskThread> {
    if !snapshot.logged_in {
        return None;
    }
    let clean_uin = snapshot.user_uin.trim();
    let tid = thread.id.trim();
    if clean_uin.is_empty()
        || tid.is_empty()
        || tid == "0"
        || thread.presentation.hidden
        || snapshot.hidden_ids.contains(tid)
    {
        return None;
    }
    let latest_msg = thread
        .messages
        .iter()
        .max_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.id.cmp(&b.id)));
    let last_ts_ms = latest_msg.map(|m| m.ts).unwrap_or(0);
    let last_text = latest_msg
        .map(|m| {
            let trimmed = m.text.trim();
            if !trimmed.is_empty() {
                trimmed.to_string()
            } else if m.sticker_id.is_some() || matches!(m.kind, MessageKind::Sticker) {
                "[Nhãn dán]".to_string()
            } else if matches!(m.kind, MessageKind::Video) {
                "[Video]".to_string()
            } else if resolve_zalo_image_url(m).is_some() || matches!(m.kind, MessageKind::Photo) {
                "[Hình ảnh]".to_string()
            } else if matches!(m.kind, MessageKind::Voice) {
                "[Tin nhắn thoại]".to_string()
            } else if matches!(m.kind, MessageKind::File) {
                "[Tệp đính kèm]".to_string()
            } else {
                String::new()
            }
        })
        .unwrap_or_default();
    let last_origin = latest_msg
        .map(|m| {
            if m.is_outgoing {
                "HUMAN_CHATWOOT".to_string()
            } else {
                "CUSTOMER".to_string()
            }
        })
        .unwrap_or_default();
    let unread_count = snapshot.unread_counts.get(tid).copied().unwrap_or(0);
    let is_pinned = snapshot.pinned_ids.iter().any(|p| p == tid);
    let account_name = if snapshot.user_name.trim().is_empty() {
        format!("Zalo ({clean_uin})")
    } else {
        format!("Zalo · {}", snapshot.user_name.trim())
    };
    let customer_name = if thread.name.trim().is_empty() {
        tid.to_string()
    } else {
        thread.name.trim().to_string()
    };
    let (handoff_label, send_block_reason) =
        match native_zalo_routing_state(clean_uin, connections, accounts, stop_all) {
            NativeZaloRoutingState::ReadyToSync | NativeZaloRoutingState::ConnectionReadonly => {
                (NATIVE_ZALO_READY_HANDOFF_LABEL, NATIVE_ZALO_SYNCING_REASON)
            }
            NativeZaloRoutingState::AccountPaused => {
                ("Zalo · Tạm dừng", NATIVE_ZALO_PAUSED_REASON)
            }
            NativeZaloRoutingState::StopAll => {
                ("Zalo · STOP_ALL", NATIVE_ZALO_STOP_ALL_REASON)
            }
            NativeZaloRoutingState::NoConnection => {
                ("Zalo · Chờ đồng bộ", NATIVE_ZALO_READONLY_REASON)
            }
        };

    Some(DeskThread {
        id: make_native_zalo_conv_id(clean_uin, tid),
        customer_name,
        crm_alias: String::new(),
        external_thread_id: format!("zalo_native:{clean_uin}:{tid}"),
        channel_type: "ZALO".to_string(),
        channel_short: "Zalo".to_string(),
        is_pancake: false,
        member_count: thread.presentation.member_count.filter(|n| thread.is_group && *n > 0),
        peer_kind: if thread.is_group {
            "GROUP".to_string()
        } else {
            "PERSON".to_string()
        },
        account_id: format!("zalo_native:{clean_uin}"),
        account_name,
        handoff_state: "READ_ONLY".to_string(),
        handoff_label: handoff_label.to_string(),
        handoff_version: None,
        context_version: None,
        unread_version: None,
        last_message_id: latest_msg.map(|m| m.id.clone()),
        latest_comment_id: None,
        stop_all: None,
        has_unresolved_send: false,
        previous_send_uncertain: false,
        unresolved_send_task: None,
        unresolved_send_count: 0,
        send_block_reason: send_block_reason.to_string(),
        source_refs: DeskSourceRefs::default(),
        capabilities: DeskCapabilities::default(),
        lead_outcome: String::new(),
        order_code: String::new(),
        last_message_text: last_text,
        last_sender_origin: last_origin,
        last_sender_name: latest_msg
            .map(|m| m.sender.trim().to_string())
            .unwrap_or_default(),
        last_message_at: format_vn_timestamp_ms(last_ts_ms),
        last_message_ts_ms: last_ts_ms,
        is_pinned,
        is_unread: unread_count > 0,
        marked_unread_manually: false,
        unread_count,
        ai_draft_text: String::new(),
        who: if unread_count > 0 {
            "you".to_string()
        } else {
            "log".to_string()
        },
        tags: Vec::new(),
        avatar_url: normalize_native_zalo_avatar_url(thread.avatar.as_deref()),
        presence: Vec::new(),
        assignment: None,
        native_zalo_uin: clean_uin.to_string(),
        native_zalo_thread_id: tid.to_string(),
    })
}

pub fn build_native_zalo_thread_and_messages(
    snapshot: &NativeZaloSnapshot,
    thread_id: &str,
    connections: &[DeskConnectionInfo],
    accounts: &[DeskAccount],
    stop_all: bool,
) -> Option<(DeskThread, Vec<DeskMessage>)> {
    if !snapshot.logged_in {
        return None;
    }
    let clean_uin = snapshot.user_uin.trim();
    let tid = thread_id.trim();
    if clean_uin.is_empty() || tid.is_empty() || tid == "0" || snapshot.hidden_ids.contains(tid) {
        return None;
    }
    let thread = snapshot.threads.iter().find(|t| t.id.trim() == tid)?;
    if thread.presentation.hidden {
        return None;
    }
    let desk_thread =
        build_native_zalo_desk_thread(snapshot, thread, connections, accounts, stop_all)?;

    let mut ordered: Vec<&ChatMessage> = thread.messages.iter().collect();
    ordered.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.id.cmp(&b.id)));
    let messages = ordered
        .into_iter()
        .map(|m| {
            let image_url = resolve_zalo_image_url(m);
            let content_kind = native_zalo_content_kind(m, image_url.as_deref());
            let media_urls: Vec<String> = if matches!(m.kind, MessageKind::Video) {
                let mut urls = Vec::new();
                if let Some(thumb) = normalize_https_media_url(m.link_thumb.as_deref())
                    .or_else(|| normalize_https_media_url(m.photo_original_url.as_deref()))
                {
                    urls.push(thumb);
                }
                if let Some(link) = extract_http_url(m.link_url.as_deref()) {
                    if !urls.contains(&link) {
                        urls.push(link);
                    }
                }
                if urls.is_empty() {
                    if let Some(u) = normalize_https_media_url(image_url.as_deref()) {
                        urls.push(u);
                    }
                }
                urls
            } else {
                image_url.into_iter().collect()
            };
            let sender_id = crate::chat::sidebar_sender_id(m);
            let sender_name = if !m.sender.trim().is_empty() {
                m.sender.trim().to_string()
            } else if m.is_outgoing {
                if snapshot.user_name.trim().is_empty() {
                    "Bạn (Zalo)".to_string()
                } else {
                    snapshot.user_name.trim().to_string()
                }
            } else if thread.is_group {
                String::new()
            } else {
                desk_thread.customer_name.clone()
            };
            let reply_to = m
                .reply_to_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|id| serde_json::json!(id));
            DeskMessage {
                id: format!("nz:{clean_uin}:{tid}:{}", m.id.trim()),
                external_msg_id: m.id.trim().to_string(),
                cli_msg_id: String::new(),
                client_request_id: String::new(),
                can_quote: false,
                can_forward_text: false,
                can_react: false,
                reaction_action: None,
                sender_origin: if m.is_outgoing {
                    "HUMAN_CHATWOOT".to_string()
                } else {
                    "CUSTOMER".to_string()
                },
                sender_avatar_url: native_member_avatar(thread, sender_id.as_deref()).unwrap_or_default(),
                sender_id: sender_id.unwrap_or_default(),
                sender_name,
                content_kind,
                content_text: m.text.clone(),
                caption_text: if media_urls.is_empty() {
                    String::new()
                } else {
                    m.text.clone()
                },
                media_urls,
                attachments: Vec::new(),
                call_metadata: None,
                media_metadata: DeskMediaMetadata::from_album(m.media_group.as_ref()),
                created_at_vn: format_vn_timestamp_ms(m.ts),
                created_at_ms: m.ts,
                delivery_status: String::new(),
                delivery_error: String::new(),
                reply_to,
                reactions: Vec::new(),
                is_recalled: false,
                is_edited: false,
                is_pinned: false,
                mentions: push_mentions(m.wire_ref.fields.get("mentions").or_else(|| {
                    m.history_source.as_ref().and_then(|s| s.pointer("/meta/mentionsList"))
                })).into_iter().filter_map(|m| serde_json::from_value(m).ok()).collect(),
            }
        })
        .collect();
    Some((desk_thread, messages))
}

fn native_zalo_matches_query(
    desk_thread: &DeskThread,
    raw_thread: &Thread,
    query: &ThreadQuery,
) -> bool {
    let ch = query.channel.trim();
    if !ch.is_empty() && !ch.eq_ignore_ascii_case("ZALO") {
        return false;
    }
    let peer = query.peer.trim();
    if !peer.is_empty() && !peer.eq_ignore_ascii_case(&desk_thread.peer_kind) {
        return false;
    }
    let acc = query.account_id.trim();
    if !acc.is_empty() && acc != desk_thread.account_id {
        return false;
    }
    let who = query.who.trim();
    if !who.is_empty() {
        if who.eq_ignore_ascii_case("you") {
            if !desk_thread.is_unread {
                return false;
            }
        } else {
            return false;
        }
    }
    if !query.handoff.trim().is_empty() || !query.outcome.trim().is_empty() {
        return false;
    }
    if query.unread_only && !desk_thread.is_unread {
        return false;
    }
    let q = query.q.trim().to_lowercase();
    if !q.is_empty() {
        let hit_header = desk_thread.customer_name.to_lowercase().contains(&q)
            || desk_thread.native_zalo_thread_id.to_lowercase().contains(&q)
            || desk_thread.last_message_text.to_lowercase().contains(&q);
        let hit_history = raw_thread
            .messages
            .iter()
            .any(|m| m.text.to_lowercase().contains(&q) || m.sender.to_lowercase().contains(&q));
        if !hit_header && !hit_history {
            return false;
        }
    }
    true
}

pub fn bridge_thread_matches_query(bt: &DeskThread, query: &ThreadQuery) -> bool {
    let ch = query.channel.trim();
    if !ch.is_empty() {
        if ch.eq_ignore_ascii_case("PANCAKE") {
            if !bt.is_pancake {
                return false;
            }
        } else if !bt.channel_type.eq_ignore_ascii_case(ch) {
            return false;
        }
    }
    let peer = query.peer.trim();
    if !peer.is_empty() {
        if peer.eq_ignore_ascii_case("COMMENT") {
            if !bt.peer_kind.eq_ignore_ascii_case("COMMENT")
                && !bt.external_thread_id.starts_with("meta_cmt:")
            {
                return false;
            }
        } else if !bt.peer_kind.eq_ignore_ascii_case(peer) {
            return false;
        }
    }
    let acc = query.account_id.trim();
    if !acc.is_empty() && bt.account_id != acc {
        return false;
    }
    let who = query.who.trim();
    if !who.is_empty() && !bt.who.eq_ignore_ascii_case(who) {
        return false;
    }
    let handoff = query.handoff.trim();
    if !handoff.is_empty() && !bt.handoff_state.eq_ignore_ascii_case(handoff) {
        return false;
    }
    let outcome = query.outcome.trim();
    if !outcome.is_empty() && !bt.lead_outcome.eq_ignore_ascii_case(outcome) {
        return false;
    }
    if query.unread_only && !bt.is_unread {
        return false;
    }
    let q = query.q.trim().to_lowercase();
    if !q.is_empty() {
        let hit = bt.customer_name.to_lowercase().contains(&q)
            || bt.external_thread_id.to_lowercase().contains(&q)
            || bt.last_message_text.to_lowercase().contains(&q)
            || bt.order_code.to_lowercase().contains(&q);
        if !hit {
            return false;
        }
    }
    true
}

pub fn build_unified_threads(
    bridge_threads: &[DeskThread],
    native_zalo: &NativeZaloSnapshot,
    connections: &[DeskConnectionInfo],
    accounts: &[DeskAccount],
    stop_all: bool,
    query: &ThreadQuery,
) -> Vec<DeskThread> {
    build_unified_threads_with_server_filter(
        bridge_threads,
        native_zalo,
        connections,
        accounts,
        stop_all,
        query,
        false,
    )
}

pub fn build_unified_threads_with_server_filter(
    bridge_threads: &[DeskThread],
    native_zalo: &NativeZaloSnapshot,
    connections: &[DeskConnectionInfo],
    accounts: &[DeskAccount],
    stop_all: bool,
    query: &ThreadQuery,
    bridge_already_filtered: bool,
) -> Vec<DeskThread> {
    let mut rows: Vec<(DeskThread, Option<usize>, usize)> = bridge_threads
        .iter()
        .filter(|t| bridge_already_filtered || bridge_thread_matches_query(t, query))
        .cloned()
        .enumerate()
        .map(|(idx, t)| (t, None, idx))
        .collect();

    if bridge_already_filtered {
        if native_zalo.logged_in && !native_zalo.user_uin.trim().is_empty() {
            let uin = native_zalo.user_uin.trim();
            let by_id: HashMap<_, _> = native_zalo.threads.iter()
                .filter(|raw| !raw.presentation.hidden && !native_zalo.hidden_ids.contains(raw.id.trim()))
                .map(|raw| (raw.id.trim(), raw))
                .collect();
            for (thread, _, _) in &mut rows {
                if !thread.avatar_url.trim().is_empty() || thread.channel_type != "ZALO" {
                    continue;
                }
                let Some(tid) = thread.external_thread_id.splitn(3, ':').nth(2) else {
                    continue;
                };
                if let Some(raw) = by_id.get(tid.trim()).filter(|_| exact_bridge_zalo_match(thread, uin, tid, connections)) {
                    thread.avatar_url = normalize_native_zalo_avatar_url(raw.avatar.as_deref());
                }
            }
        }
        return rows.into_iter().map(|(t, _, _)| t).collect();
    }

    if native_zalo.logged_in && !native_zalo.user_uin.trim().is_empty() {
        let clean_uin = native_zalo.user_uin.trim();
        let mut next_idx = rows.len();
        for raw in &native_zalo.threads {
            let tid = raw.id.trim();
            if tid.is_empty()
                || tid == "0"
                || raw.presentation.hidden
                || native_zalo.hidden_ids.contains(tid)
            {
                continue;
            }
            let pin_rank = native_zalo.pinned_ids.iter().position(|p| p == tid);
            if let Some(matched) = rows
                .iter_mut()
                .find(|(bt, _, _)| exact_bridge_zalo_match(bt, clean_uin, tid, connections))
            {
                if pin_rank.is_some() {
                    matched.0.is_pinned = true;
                    matched.1 = pin_rank;
                }
                if matched.0.avatar_url.trim().is_empty() {
                    let av = normalize_native_zalo_avatar_url(raw.avatar.as_deref());
                    if !av.is_empty() {
                        matched.0.avatar_url = av;
                    }
                }
                continue;
            }
            if let Some(desk_thread) =
                build_native_zalo_desk_thread(native_zalo, raw, connections, accounts, stop_all)
            {
                if native_zalo_matches_query(&desk_thread, raw, query) {
                    rows.push((desk_thread, pin_rank, next_idx));
                    next_idx += 1;
                }
            }
        }
    }

    rows.sort_by(|(a, a_pin, a_idx), (b, b_pin, b_idx)| {
        b.is_pinned
            .cmp(&a.is_pinned)
            .then_with(|| match (a_pin, b_pin) {
                (Some(pa), Some(pb)) => pa.cmp(pb),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| b.last_message_ts_ms.cmp(&a.last_message_ts_ms))
            .then_with(|| a_idx.cmp(b_idx))
    });
    rows.into_iter().map(|(t, _, _)| t).collect()
}

pub fn count_unmatched_native_zalo_unread(
    bridge_threads: &[DeskThread],
    native_zalo: &NativeZaloSnapshot,
    connections: &[DeskConnectionInfo],
) -> usize {
    if !native_zalo.logged_in || native_zalo.user_uin.trim().is_empty() {
        return 0;
    }
    let clean_uin = native_zalo.user_uin.trim();
    native_zalo
        .threads
        .iter()
        .filter_map(|raw| {
            let tid = raw.id.trim();
            if tid.is_empty()
                || tid == "0"
                || raw.presentation.hidden
                || native_zalo.hidden_ids.contains(tid)
            {
                return None;
            }
            if bridge_threads
                .iter()
                .any(|bt| exact_bridge_zalo_match(bt, clean_uin, tid, connections))
            {
                return None;
            }
            native_zalo.unread_counts.get(tid).copied()
        })
        .sum()
}

pub fn build_mark_read_body(req: &DeskReadRequest) -> serde_json::Value {
    serde_json::json!({
        "expected_context_version": req.expected_context_version,
        "expected_unread_version": req.expected_unread_version,
        "last_seen_message_id": req.last_seen_message_id,
    })
}

pub fn build_send_message_body(req: &DeskSendMessageRequest) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert("text".into(), serde_json::json!(req.text));
    map.insert("sender_name".into(), serde_json::json!(req.sender_name));
    map.insert("approve_draft".into(), serde_json::json!(req.approve_draft));
    map.insert(
        "media_asset_ids".into(),
        serde_json::json!(req.media_asset_ids),
    );
    if let Some(reply_id) = req
        .reply_to_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        map.insert("reply_to_id".into(), serde_json::json!(reply_id));
    }
    map.insert(
        "client_request_id".into(),
        serde_json::json!(req.client_request_id),
    );
    if let Some(hv) = req.expected_handoff_version {
        map.insert("expected_handoff_version".into(), serde_json::json!(hv));
    }
    if let Some(cv) = req.expected_context_version {
        map.insert("expected_context_version".into(), serde_json::json!(cv));
    }
    serde_json::Value::Object(map)
}

pub fn build_private_reply_body(req: &DeskPrivateReplyRequest) -> serde_json::Value {
    serde_json::json!({
        "text": req.text,
        "comment_id": req.comment_id,
        "sender_name": req.sender_name,
        "client_request_id": req.client_request_id,
    })
}

pub fn build_spec_card_body(req: &DeskSpecCardRequest) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "sku": req.sku,
        "sender_name": req.sender_name,
        "client_request_id": req.client_request_id,
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(price) = req.expected_price_vnd {
            map.insert("expected_price_vnd".to_string(), serde_json::json!(price));
        }
        if let Some(ver) = req.expected_item_version.as_deref().filter(|s| !s.is_empty()) {
            map.insert("expected_item_version".to_string(), serde_json::json!(ver));
        }
    }
    obj
}

pub fn build_sales_compare_body(
    sku_a: &str,
    sku_b: &str,
    expected_price_a_vnd: Option<i64>,
    expected_price_b_vnd: Option<i64>,
) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "sku_a": sku_a.trim(),
        "sku_b": sku_b.trim(),
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(p) = expected_price_a_vnd {
            map.insert("expected_price_a_vnd".to_string(), serde_json::json!(p));
        }
        if let Some(p) = expected_price_b_vnd {
            map.insert("expected_price_b_vnd".to_string(), serde_json::json!(p));
        }
    }
    obj
}

pub fn build_sales_installment_body(
    sku: &str,
    down_payment_pct: i64,
    terms: &[i64],
    expected_price_vnd: Option<i64>,
    expected_item_version: Option<&str>,
) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "sku": sku.trim(),
        "down_payment_pct": down_payment_pct,
        "terms": terms,
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(p) = expected_price_vnd {
            map.insert("expected_price_vnd".to_string(), serde_json::json!(p));
        }
        if let Some(v) = expected_item_version.filter(|s| !s.trim().is_empty()) {
            map.insert("expected_item_version".to_string(), serde_json::json!(v.trim()));
        }
    }
    obj
}

pub fn checked_draft_deposit(raw: &str, price: i64, quantity: i64) -> Option<i64> {
    let raw = raw.trim();
    if price <= 0 || !(1..=20).contains(&quantity) {
        return None;
    }
    if raw.is_empty() {
        return Some(0);
    }
    if let Some(separator) = raw.chars().find(|c| !c.is_ascii_digit()) {
        if !matches!(separator, '.' | ',' | ' ') {
            return None;
        }
        for (i, part) in raw.split(separator).enumerate() {
            if !part.bytes().all(|b| b.is_ascii_digit())
                || (i == 0 && !(1..=3).contains(&part.len()))
                || (i > 0 && part.len() != 3)
            {
                return None;
            }
        }
    }
    let value = raw.replace(['.', ',', ' '], "").parse::<i64>().ok()?;
    (value <= price.checked_mul(quantity)?).then_some(value)
}

pub fn build_create_order_draft_body(req: &DeskOrderDraftCreateRequest) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "sku": req.sku.trim(),
        "quantity": req.quantity,
        "deposit_vnd": req.deposit_vnd,
        "payment_method": req.payment_method.trim(),
        "delivery_mode": req.delivery_mode.trim(),
        "delivery_address": req.delivery_address.trim(),
        "customer_name": req.customer_name.trim(),
        "customer_phone": req.customer_phone.trim(),
        "note": req.note.trim(),
    });
    if let Some(map) = obj.as_object_mut() {
        if !req.idempotency_key.is_empty() {
            map.insert("idempotency_key".into(), serde_json::json!(req.idempotency_key));
        }
        if let Some(v) = req.installment_down_payment_pct {
            map.insert("installment_down_payment_pct".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.installment_months {
            map.insert("installment_months".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.expected_price_vnd {
            map.insert("expected_price_vnd".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.expected_item_version.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_item_version".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_account_id.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_account_id".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_assignment_version {
            map.insert("expected_assignment_version".to_string(), serde_json::json!(v));
        }
    }
    obj
}

pub fn build_update_order_draft_body(req: &DeskOrderDraftUpdateRequest) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "expected_version": req.expected_version,
        "accept_updated_quote": req.accept_updated_quote,
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(v) = req.sku.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("sku".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.quantity {
            map.insert("quantity".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.deposit_vnd {
            map.insert("deposit_vnd".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.payment_method.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("payment_method".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.installment_down_payment_pct {
            map.insert("installment_down_payment_pct".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.installment_months {
            map.insert("installment_months".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.delivery_mode.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("delivery_mode".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.delivery_address.as_deref() {
            map.insert("delivery_address".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.note.as_deref() {
            map.insert("note".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_price_vnd {
            map.insert("expected_price_vnd".to_string(), serde_json::json!(v));
        }
        if let Some(v) = req.expected_account_id.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_account_id".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_assignment_version {
            map.insert("expected_assignment_version".to_string(), serde_json::json!(v));
        }
    }
    obj
}

pub fn build_confirm_order_draft_body(req: &DeskOrderDraftConfirmRequest) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "confirm_explicit": req.confirm_explicit,
        "idempotency_key": req.idempotency_key.trim(),
        "expected_version": req.expected_version,
        "expected_price_vnd": req.expected_price_vnd,
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(v) = req.expected_item_version.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_item_version".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_account_id.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_account_id".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_assignment_version {
            map.insert("expected_assignment_version".to_string(), serde_json::json!(v));
        }
    }
    obj
}

pub fn build_create_appointment_body(req: &DeskAppointmentCreateRequest) -> serde_json::Value {
    let mut obj = serde_json::json!({
        "scheduled_at": req.scheduled_at.trim(),
        "location": req.location.trim(),
        "purpose": req.purpose.trim(),
        "note": req.note.trim(),
    });
    if let Some(map) = obj.as_object_mut() {
        if let Some(v) = req.sku.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("sku".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_account_id.as_deref().filter(|s| !s.trim().is_empty()) {
            map.insert("expected_account_id".to_string(), serde_json::json!(v.trim()));
        }
        if let Some(v) = req.expected_assignment_version {
            map.insert("expected_assignment_version".to_string(), serde_json::json!(v));
        }
    }
    obj
}

pub fn parse_sales_error_detail(status: u16, body: &str, api_token: &str) -> DeskSalesErrorDetail {
    let mut out = DeskSalesErrorDetail {
        http_status: status,
        code: String::new(),
        message: String::new(),
        requires_reconfirmation: false,
        old_price_vnd: None,
        current_price_vnd: None,
        current_item_version: None,
    };
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(det) = val.get("detail") {
            if let Some(obj) = det.as_object() {
                if let Some(c) = obj.get("code").and_then(|v| v.as_str()) {
                    out.code = c.to_string();
                }
                if let Some(m) = obj.get("message").and_then(|v| v.as_str()) {
                    out.message = sanitize_desk_error_with_token(m, api_token, 260);
                }
                out.requires_reconfirmation = obj
                    .get("requires_reconfirmation")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                out.old_price_vnd = obj.get("old_price_vnd").and_then(|v| v.as_i64());
                out.current_price_vnd = obj.get("current_price_vnd").and_then(|v| v.as_i64());
                out.current_item_version = obj
                    .get("current_item_version")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
            } else if let Some(s) = det.as_str() {
                out.message = sanitize_desk_error_with_token(s, api_token, 260);
            }
        }
    }
    if out.message.trim().is_empty() {
        out.message = match status {
            401 => "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string(),
            403 => "Tài khoản không có quyền thực hiện thao tác bán hàng này (HTTP 403).".to_string(),
            409 => "Dữ liệu đơn/giá kho đã thay đổi hoặc xung đột (HTTP 409). Vui lòng tải lại.".to_string(),
            422 => "Thông tin nhập chưa hợp lệ (HTTP 422).".to_string(),
            423 => "Hệ thống đang tạm khóa (STOP_ALL hoặc cách ly khôi phục).".to_string(),
            503 => "Kho máy đang cũ (CATALOG_STALE). Không thể báo giá hoặc xác nhận.".to_string(),
            _ => format!("Thao tác bán hàng thất bại (HTTP {status})."),
        };
    }
    out
}

pub fn build_handoff_body(req: &DeskHandoffRequest) -> serde_json::Value {
    serde_json::json!({
        "state": req.state,
        "expected_handoff_version": req.expected_handoff_version,
    })
}

pub fn build_ensure_zalo_thread_body(
    uin: &str,
    thread_id: &str,
    thread_name: &str,
    is_group: bool,
    messages: &[DeskZaloPushMessage],
) -> serde_json::Value {
    let clamped_messages: Vec<DeskZaloPushMessage> =
        messages.iter().map(clamp_zalo_push_message).collect();
    serde_json::json!({
        "uin": clamp_utf8_str(uin, 32),
        "thread_id": clamp_utf8_str(thread_id, 64),
        "thread_name": clamp_utf8_str(thread_name, MAX_ZALO_ENSURE_THREAD_NAME_BYTES),
        "is_group": is_group,
        "messages": clamped_messages,
    })
}

pub fn build_resolve_uncertain_body(
    task_id: &str,
    expected_status: &str,
    resolution: &str,
    actor_name: &str,
    expected_generation: Option<i64>,
) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert("task_id".into(), serde_json::json!(task_id.trim()));
    map.insert(
        "expected_status".into(),
        serde_json::json!(expected_status.trim()),
    );
    map.insert("resolution".into(), serde_json::json!(resolution.trim()));
    map.insert("actor_name".into(), serde_json::json!(actor_name.trim()));
    if let Some(gen) = expected_generation {
        map.insert("expected_generation".into(), serde_json::json!(gen));
    }
    serde_json::Value::Object(map)
}

pub fn parse_ensure_zalo_thread_response(
    status_code: u16,
    body: &str,
) -> Result<DeskEnsureZaloThreadResponse, String> {
    let parsed_json = serde_json::from_str::<serde_json::Value>(body).ok();
    if (200..300).contains(&status_code) {
        match serde_json::from_str::<DeskEnsureZaloThreadResponse>(body) {
            Ok(data) if data.ok && !data.conversation.id.trim().is_empty() => Ok(data),
            Ok(_) | Err(_) => {
                let detail = parsed_json
                    .as_ref()
                    .map(extract_json_detail)
                    .map(|s| sanitize_desk_error_text(&s, 240))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        "Bridge không trả về hội thoại Zalo hợp lệ khi đồng bộ.".to_string()
                    });
                Err(detail)
            }
        }
    } else {
        let detail = parsed_json
            .as_ref()
            .map(extract_json_detail)
            .map(|s| sanitize_desk_error_text(&s, 240))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                format!("Không đồng bộ được hội thoại Zalo với Bridge (HTTP {status_code}).")
            });
        Err(detail)
    }
}

fn extract_json_detail(val: &serde_json::Value) -> String {
    for key in ["dispatch_detail", "detail", "error", "message"] {
        if let Some(s) = val.get(key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    String::new()
}

pub fn parse_post_delivery_outcome(status_code: u16, body: &str) -> DeskPostOutcome {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let ok_flag = parsed
        .as_ref()
        .and_then(|v| v.get("ok"))
        .and_then(|v| v.as_bool());
    let delivery_status = parsed
        .as_ref()
        .and_then(|v| v.get("delivery_status"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let detail_raw = parsed
        .as_ref()
        .map(extract_json_detail)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| body.trim().to_string());
    let detail = sanitize_desk_error_text(&detail_raw, 240);
    let message_id = parsed
        .as_ref()
        .and_then(|v| v.get("message_id"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let created_task_id = parsed
        .as_ref()
        .and_then(|v| v.get("created_task_id"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let stop_all_triggered = status_code == 423
        || parsed
            .as_ref()
            .and_then(|v| v.get("blocked_by_stop_all"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    let version_conflict = status_code == 409;

    let outcome = if delivery_status == "uncertain" {
        DeskDeliveryOutcome::Uncertain
    } else if stop_all_triggered || matches!(delivery_status.as_str(), "blocked" | "stopped") {
        DeskDeliveryOutcome::Blocked
    } else if version_conflict {
        DeskDeliveryOutcome::Failed
    } else if (200..300).contains(&status_code) {
        if parsed.is_none() {
            DeskDeliveryOutcome::Uncertain
        } else if ok_flag == Some(false) {
            DeskDeliveryOutcome::Failed
        } else {
            match delivery_status.as_str() {
                "sent" | "delivered" => DeskDeliveryOutcome::Sent,
                "queued" | "sending" | "pending" | "accepted" => DeskDeliveryOutcome::Queued,
                "failed" | "error" | "expired" | "rejected" | "recorded_only" => {
                    DeskDeliveryOutcome::Failed
                }
                _ => DeskDeliveryOutcome::Uncertain,
            }
        }
    } else if status_code == 504 {
        DeskDeliveryOutcome::Uncertain
    } else if status_code == 403 {
        DeskDeliveryOutcome::Blocked
    } else {
        DeskDeliveryOutcome::Failed
    };

    let action = parsed
        .as_ref()
        .and_then(|v| v.get("action"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let client_request_id = parsed
        .as_ref()
        .and_then(|v| v.get("client_request_id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    DeskPostOutcome {
        outcome,
        action,
        client_request_id,
        delivery_status,
        detail,
        http_status: status_code,
        stop_all_triggered,
        version_conflict,
        message_id,
        created_task_id,
    }
}

pub fn classify_transport_error(
    is_timeout: bool,
    is_connect: bool,
    error_message: &str,
) -> DeskPostOutcome {
    let outcome = if is_timeout || !is_connect {
        DeskDeliveryOutcome::Uncertain
    } else {
        DeskDeliveryOutcome::Failed
    };
    DeskPostOutcome {
        outcome,
        action: String::new(),
        client_request_id: None,
        delivery_status: if outcome == DeskDeliveryOutcome::Uncertain {
            "uncertain".to_string()
        } else {
            "failed".to_string()
        },
        detail: sanitize_desk_error_text(error_message, 240),
        http_status: 0,
        stop_all_triggered: false,
        version_conflict: false,
        message_id: None,
        created_task_id: None,
    }
}

pub fn parse_read_outcome(conv_id: &str, status_code: u16, body: &str) -> DeskReadOutcome {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let detail = parsed
        .as_ref()
        .map(extract_json_detail)
        .map(|s| sanitize_desk_error_text(&s, 240))
        .unwrap_or_default();
    let conflict = status_code == 409
        || parsed
            .as_ref()
            .and_then(|v| v.get("conflict"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        || parsed
            .as_ref()
            .and_then(|v| v.get("stale"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    let ok = (200..300).contains(&status_code)
        && !conflict
        && parsed
            .as_ref()
            .and_then(|v| v.get("ok"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    let is_unread = parsed
        .as_ref()
        .and_then(|v| v.get("is_unread"))
        .and_then(|v| v.as_bool());
    let unread_count = parsed
        .as_ref()
        .and_then(|v| v.get("unread_count"))
        .and_then(|v| v.as_u64())
        .and_then(|n| usize::try_from(n).ok());
    let marked_unread_manually = parsed
        .as_ref()
        .and_then(|v| v.get("marked_unread_manually"))
        .and_then(|v| v.as_bool());
    let unread_version = parsed
        .as_ref()
        .and_then(|v| v.get("unread_version"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let sync_cursor = parsed
        .as_ref()
        .and_then(|v| v.get("sync_cursor"))
        .and_then(|v| v.as_i64())
        .filter(|&c| c >= 0);
    let provider_read_synced = parsed
        .as_ref()
        .and_then(|v| v.get("provider_read_synced"))
        .and_then(|v| v.as_bool());
    DeskReadOutcome {
        conv_id: conv_id.to_string(),
        ok,
        conflict,
        is_unread,
        unread_count,
        marked_unread_manually,
        unread_version,
        sync_cursor,
        provider_read_synced,
        detail,
    }
}

pub fn parse_handoff_outcome(conv_id: &str, status_code: u16, body: &str) -> DeskHandoffOutcome {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let detail_raw = parsed
        .as_ref()
        .map(extract_json_detail)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| body.trim().to_string());
    let detail = sanitize_desk_error_text(&detail_raw, 240);
    let conflict = status_code == 409;
    let ok = (200..300).contains(&status_code)
        && !conflict
        && parsed
            .as_ref()
            .and_then(|v| v.get("ok"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    let handoff_state = parsed
        .as_ref()
        .and_then(|v| v.get("handoff_state"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let handoff_version = parsed
        .as_ref()
        .and_then(|v| v.get("handoff_version"))
        .and_then(|v| v.as_i64());
    DeskHandoffOutcome {
        conv_id: conv_id.to_string(),
        ok,
        conflict,
        handoff_state,
        handoff_version,
        detail,
    }
}

/// A reaction is a separate operation and must never fall back to a text send.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RelayReaction {
    pub message_id: String,
    pub client_id: String,
    pub icon: String,
}

impl RelayReaction {
    pub fn valid(&self) -> bool {
        let numeric = |id: &str| {
            !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit())
                && id.parse::<u64>().is_ok_and(|n| n > 0)
        };
        numeric(&self.message_id) && numeric(&self.client_id) && self.message_id != self.client_id
            && matches!(self.icon.as_str(), "👍" | "❤️" | "😆" | "😮" | "😢" | "😠" | "clear")
    }

    pub fn acknowledged(response: &serde_json::Value) -> bool {
        matches!(response.get("error_code"), Some(v) if v.as_i64() == Some(0) || v.as_str() == Some("0"))
            && response.get("data").and_then(|data| data.get("error_code"))
                .is_none_or(|v| v.as_i64() == Some(0) || v.as_str() == Some("0"))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeskZaloRelayedTask {
    #[serde(default)]
    pub reaction: Option<RelayReaction>,
    #[serde(skip)]
    pub reaction_lease_started: Option<std::time::Instant>,
    #[serde(default)]
    pub task_id: String,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub uin: String,
    #[serde(default)]
    pub raw_thread_id: String,
    #[serde(default)]
    pub is_group: bool,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub task_lease_generation: i64,
    #[serde(default)]
    pub account_lock_generation: i64,
    #[serde(default)]
    pub staged_file_paths: Vec<PathBuf>,
}

impl DeskZaloRelayedTask {
    pub fn reaction_ready(&self) -> bool {
        const MAX_REACTION_LEASE_AGE_SECS: u64 = 30;
        self.reaction_lease_started.is_some_and(|at| at.elapsed().as_secs() < MAX_REACTION_LEASE_AGE_SECS)
            && self.reaction.as_ref().is_some_and(RelayReaction::valid)
            && self.text.is_empty() && self.staged_file_paths.is_empty()
            && !self.raw_thread_id.is_empty()
    }
}

pub fn should_use_zalo_relay_mode(base_url: &str) -> bool {
    validate_bridge_base_url(base_url).is_ok() && !is_loopback_http_url(base_url)
}

pub fn classify_zalo_relay_send_outcome(
    pre_send_error: Option<&str>,
    network_attempted: bool,
    confirmed_msg_id: Option<&str>,
    send_error: Option<&str>,
) -> (&'static str, String, String) {
    if let Some(pre) = pre_send_error {
        if !network_attempted {
            return (
                "FAILED",
                String::new(),
                pre.trim().chars().take(200).collect(),
            );
        }
    }
    if send_error.is_none() {
        if let Some(mid) = confirmed_msg_id.map(str::trim).filter(|m| !m.is_empty()) {
            return ("SUCCEEDED", mid.to_string(), String::new());
        }
    }
    let err = send_error
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("ZALO_RELAY_UNCONFIRMED");
    (
        "UNCERTAIN",
        String::new(),
        err.chars().take(200).collect(),
    )
}

pub fn parse_zalo_relay_leased_json(
    val: &serde_json::Value,
) -> Option<(DeskZaloRelayedTask, Vec<DeskAttachment>)> {
    let obj = val.get("leased")?.as_object()?;
    let task_id = obj.get("task_id")?.as_str()?.trim().to_string();
    let raw_thread_id = obj.get("raw_thread_id")?.as_str()?.trim().to_string();
    let task_lease_generation = obj.get("task_lease_generation")?.as_i64()?;
    let account_lock_generation = obj.get("account_lock_generation")?.as_i64()?;
    if task_id.is_empty()
        || raw_thread_id.is_empty()
        || task_lease_generation < 1
        || account_lock_generation < 1
    {
        return None;
    }
    let conversation_id = obj
        .get("conversation_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let uin = obj
        .get("uin")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let is_group = obj
        .get("is_group")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let text = obj
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let attachments: Vec<DeskAttachment> = obj
        .get("attachments")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let reaction = if let Some(value) = obj.get("reaction") {
        let action: RelayReaction = serde_json::from_value(value.clone()).ok()?;
        if !action.valid() || !text.is_empty() || !obj.get("attachments")?.as_array()?.is_empty()
            || obj.get("is_group")?.as_bool().is_none() || uin.is_empty()
            || obj.get("account_id")?.as_str()? != format!("acc_zalo_{uin}")
            || !raw_thread_id.bytes().all(|b| b.is_ascii_digit()) || raw_thread_id.starts_with('0')
        {
            return None;
        }
        Some(action)
    } else {
        None
    };
    Some((
        DeskZaloRelayedTask {
            reaction,
            reaction_lease_started: None,
            task_id,
            conversation_id,
            uin,
            raw_thread_id,
            is_group,
            text,
            task_lease_generation,
            account_lock_generation,
            staged_file_paths: Vec::new(),
        },
        attachments,
    ))
}

#[derive(Clone)]
pub enum PhoneAction {
    Accounts,
    Lookup { account_id: String, phone: String },
    Open { account_id: String, lookup_id: String },
}

impl std::fmt::Debug for PhoneAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PhoneAction(redacted)")
    }
}

#[derive(Clone, Debug)]
pub enum PhoneReply {
    Accounts(Vec<(String, String)>),
    Found(String, String),
    Opened(String),
    Notice(&'static str),
}

async fn phone_request(cfg: &BridgeConfig, action: PhoneAction) -> Result<PhoneReply, &'static str> {
    const ERROR: &str = "Không thể kết nối Bridge. Kiểm tra tài khoản và thử lại.";
    let base = validate_bridge_base_url(&cfg.base_url).map_err(|_| ERROR)?;
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(18)).build().map_err(|_| ERROR)?;
    let root = format!("{base}/api/inbox/v2");
    let request = match &action {
        PhoneAction::Accounts => client.get(format!("{root}/bootstrap")),
        PhoneAction::Lookup { account_id, phone } => {
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).map_err(|_| ERROR)?;
            client.post(format!("{root}/zalo/phone-lookups")).json(&serde_json::json!({
                "account_id": account_id, "phone": phone, "request_id": hex_encode(&nonce)
            }))
        }
        PhoneAction::Open { account_id, lookup_id } => client.post(format!("{root}/zalo/open-conversation"))
            .json(&serde_json::json!({"account_id": account_id, "lookup_id": lookup_id})),
    };
    let response = request.headers(auth_headers(&cfg.api_token)).send().await.map_err(|_| ERROR)?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => return Err("Cần phiên nhân viên có quyền tra SĐT trên nick này."),
        410 => return Err("Kết quả đã hết hạn. Hãy tra lại."),
        422 => return Err("Kiểm tra lại số điện thoại Việt Nam."),
        429 => return Err("Đã đạt giới hạn tra cứu. Hãy thử lại sau."),
        503 => return Err("Nick Zalo đang bận hoặc mất kết nối."),
        _ => return Err(ERROR),
    }
    let data = response.json::<serde_json::Value>().await.map_err(|_| ERROR)?;
    let field = |key: &str| data[key].as_str().filter(|v| !v.is_empty()).map(str::to_owned).ok_or(ERROR);
    match action {
        PhoneAction::Accounts => {
            let accounts = data["accounts"].as_array().ok_or(ERROR)?;
            let ready: Vec<_> = accounts.iter().filter(|a| a["lookup_available"] == true)
                .filter_map(|a| Some((a["id"].as_str()?.into(), a["name"].as_str()?.into()))).collect();
            if ready.is_empty() {
                if data["permissions"]["lookup_phone"] == false {
                    return Err("Cần quyền xem SĐT và tra Zalo. Hãy liên hệ quản trị viên.");
                }
                if accounts.iter().any(|a| a["lookup_reason"] == "REBOOT_RECOVERY_NOT_ENABLED") {
                    return Err("Host Zalo đã dừng sau khi khởi động lại máy. Nhờ quản trị viên kiểm tra Kết nối → Zalo và bật lại giám sát nền.");
                }
                if accounts.iter().any(|a| a["lookup_reason"] == "NEEDS_QR") {
                    return Err("Host Zalo cần đăng nhập lại bằng QR trên máy chủ.");
                }
                if accounts.iter().any(|a| a["channel_type"] == "ZALO") {
                    return Err("Bạn có quyền tra SĐT. Chưa có Host Zalo được Bridge xác minh trực tuyến.");
                }
            }
            Ok(PhoneReply::Accounts(ready))
        }
        PhoneAction::Lookup { account_id, .. } if data["account_id"] == account_id => {
            match data["status"].as_str() {
                Some("FOUND") => Ok(PhoneReply::Found(field("lookup_id")?, field("display_name").unwrap_or_else(|_| "Người dùng Zalo".into()))),
                Some("NOT_FOUND") => Err("Không tìm thấy tài khoản Zalo."),
                _ => Err(ERROR),
            }
        }
        PhoneAction::Open { account_id, .. } if data["account_id"] == account_id =>
            Ok(PhoneReply::Opened(field("conversation_id")?)),
        _ => Err(ERROR),
    }
}

mod message_actions;
pub use message_actions::{message_copy_allowed, ChatAction, ChatReply, ForwardPreview, ReactionReceipt};

#[derive(Debug, Clone)]
pub enum DeskCmd {
    ChatAction(u64, u64, ChatAction),
    Phone(u64, PhoneAction),
    Configure {
        cfg: BridgeConfig,
        config_gen: u64,
    },
    Bootstrap,
    SeedSyncCursor {
        cursor: i64,
    },
    FetchSync {
        query: DeskSyncQuery,
    },
    FetchHealth,
    FetchThreads {
        request_seq: u64,
        query: ThreadQuery,
        append: bool,
    },
    FetchMessages {
        conv_id: String,
        request_seq: u64,
        mode: DeskMessagesFetchMode,
        client_request_id: Option<String>,
    },
    MarkRead(DeskReadRequest),
    MarkUnread {
        conv_id: String,
    },
    SendMessage(DeskSendMessageRequest),
    SendPrivateReply(DeskPrivateReplyRequest),
    SetOutcome {
        conv_id: String,
        outcome: String,
        order_code: String,
    },
    FetchMedia {
        folder_id: String,
        q: String,
    },
    SetHandoff(DeskHandoffRequest),
    ToggleTag {
        conv_id: String,
        action: String,
        tag_key: String,
        tag_label: String,
        tag_color: String,
    },
    AddNote {
        conv_id: String,
        note_text: String,
        author: String,
    },
    ProposeIdentityLinks {
        conv_id: String,
        target_conv_id: String,
        evidence_note: String,
        verified: bool,
    },
    UpdateIdentityLinkStatus {
        link_id: String,
        status: String,
        expected_status: Option<String>,
        expected_updated_at: Option<String>,
        conv_id: String,
    },
    SearchCatalog {
        q: String,
    },
    SendSpecCard(DeskSpecCardRequest),
    UploadImage {
        conv_id: String,
        path: PathBuf,
        config_gen: u64,
    },
    UploadFile {
        conv_id: String,
        path: PathBuf,
        config_gen: u64,
    },
    FetchImage {
        url: String,
        generation: u64,
    },
    FetchAvatar {
        url: String,
        generation: u64,
    },
    FetchDocument {
        url: String,
        filename: String,
        generation: u64,
    },
    EnsureZaloThread {
        native_conv_id: String,
        generation: u64,
        uin: String,
        thread_id: String,
        thread_name: String,
        is_group: bool,
        messages: Vec<DeskZaloPushMessage>,
    },
    AutoBindZalo {
        uin: String,
        display_name: String,
        api_port: u16,
        version: String,
        relay_mode: bool,
    },
    PollZaloOutboundRelay {
        uin: String,
    },
    CompleteZaloOutboundRelay {
        reaction_ack: bool,
        uin: String,
        task_id: String,
        task_lease_generation: i64,
        account_lock_generation: i64,
        outcome: String,
        external_msg_id: String,
        error_message: String,
        staged_file_paths: Vec<PathBuf>,
    },
    ResolveUncertainTask {
        conv_id: String,
        task_id: String,
        expected_status: String,
        expected_generation: Option<i64>,
        resolution: String,
        actor_name: String,
    },
    TriggerSyncNow,
    PostPresence {
        conv_id: String,
        state: String,
    },
    SaveView {
        name: String,
        filters: DeskSavedViewFilters,
    },
    DeleteSavedView {
        view_id: String,
    },
    BulkAssign {
        items: Vec<DeskBulkAssignItem>,
        target_user_id: String,
        confirmed: bool,
    },
    SetAvailability {
        status: String,
    },
    ClaimThread {
        conv_id: String,
        expected_handoff_version: Option<i64>,
    },
    PushZaloEvents {
        uin: String,
        messages: Vec<DeskZaloPushMessage>,
    },
    CompareCatalog {
        request_seq: u64,
        sku_a: String,
        sku_b: String,
        expected_price_a_vnd: Option<i64>,
        expected_price_b_vnd: Option<i64>,
    },
    CalculateInstallment {
        request_seq: u64,
        sku: String,
        down_payment_pct: i64,
        terms: Vec<i64>,
        expected_price_vnd: Option<i64>,
        expected_item_version: Option<String>,
    },
    FetchSalesContext {
        conv_id: String,
        request_seq: u64,
        principal_user_id: String,
    },
    CreateOrderDraft {
        conv_id: String,
        request_seq: u64,
        principal_user_id: String,
        req: Box<DeskOrderDraftCreateRequest>,
    },
    UpdateOrderDraft {
        conv_id: String,
        draft_id: String,
        request_seq: u64,
        principal_user_id: String,
        req: Box<DeskOrderDraftUpdateRequest>,
    },
    ConfirmOrderDraft {
        conv_id: String,
        draft_id: String,
        request_seq: u64,
        principal_user_id: String,
        req: Box<DeskOrderDraftConfirmRequest>,
    },
    CancelOrderDraft {
        conv_id: String,
        draft_id: String,
        request_seq: u64,
        principal_user_id: String,
        expected_version: i64,
        expected_account_id: Option<String>,
    },
    CreateAppointment {
        conv_id: String,
        request_seq: u64,
        principal_user_id: String,
        req: Box<DeskAppointmentCreateRequest>,
    },
    UpdateAppointment {
        conv_id: String,
        appointment_id: String,
        request_seq: u64,
        principal_user_id: String,
        expected_version: i64,
        status: String,
        expected_account_id: Option<String>,
    },
}

#[derive(Clone)]
pub struct DeskEventEnvelope {
    pub config_gen: u64,
    pub event: DeskEvent,
}

#[derive(Clone)]
pub enum DeskEvent {
    ChatReply(u64, ChatReply),
    Phone(u64, PhoneReply),
    Connected(bool),
    SseConnected {
        seq: Option<i64>,
        resync: bool,
    },
    SseSyncConnected {
        latest_cursor: i64,
        next_cursor: Option<i64>,
        replay_count: usize,
        has_more: bool,
        resync_required: bool,
        resync_reason: Option<String>,
    },
    SseSyncEvent(DeskSyncEvent),
    SseDisconnected,
    SyncDeltaLoaded(DeskSyncResponse),
    SyncDeltaFailed(String),
    BootstrapLoaded(DeskBootstrap),
    HealthLoaded(Box<DeskHealthResponse>),
    HealthFetchFailed(String),
    ThreadsLoaded {
        request_seq: u64,
        append: bool,
        response: DeskThreadsResponse,
    },
    ThreadsFetchFailed {
        request_seq: u64,
        append: bool,
    },
    MessagesLoaded {
        request_seq: u64,
        mode: DeskMessagesFetchMode,
        detail: Box<DeskThreadDetailResponse>,
    },
    MessagesFetchFailed {
        conv_id: String,
        request_seq: u64,
        mode: DeskMessagesFetchMode,
    },
    ReadFinished(DeskReadOutcome),
    UnreadFinished(DeskReadOutcome),
    SendFinished {
        conv_id: String,
        action_kind: OutboundActionKind,
        client_request_id: String,
        outcome: DeskPostOutcome,
    },
    HandoffFinished(DeskHandoffOutcome),
    CatalogLoaded(Vec<DeskCatalogItem>),
    MediaLoaded {
        folders: Vec<DeskMediaFolder>,
        assets: Vec<DeskMediaAsset>,
    },
    ImageUploaded {
        conv_id: String,
        config_gen: u64,
        asset: DeskMediaAsset,
    },
    ImageUploadFailed {
        conv_id: String,
        config_gen: u64,
        detail: String,
    },
    FileUploaded {
        conv_id: String,
        config_gen: u64,
        asset: DeskMediaAsset,
    },
    FileUploadFailed {
        conv_id: String,
        config_gen: u64,
        detail: String,
    },
    ImageLoaded {
        url: String,
        generation: u64,
        image: Option<egui::ColorImage>,
        raw_bytes: Option<Arc<Vec<u8>>>,
    },
    AvatarLoaded {
        url: String,
        generation: u64,
        image: Option<egui::ColorImage>,
    },
    AvatarFetchCancelled {
        url: String,
        generation: u64,
    },
    ImageFetchCancelled {
        url: String,
        generation: u64,
    },
    DocumentLoaded {
        url: String,
        filename: String,
        generation: u64,
        bytes: Option<Vec<u8>>,
        error: Option<String>,
    },
    ZaloThreadEnsured {
        native_conv_id: String,
        generation: u64,
        thread: Box<DeskThread>,
        messages: Vec<DeskMessage>,
        tags: Vec<DeskTag>,
        notes: Vec<DeskNote>,
        has_more: bool,
        next_cursor: Option<String>,
        latest_cursor: Option<String>,
        delivery_updates: HashMap<String, DeskDeliveryUpdate>,
    },
    ZaloThreadEnsureFailed {
        native_conv_id: String,
        generation: u64,
        error: String,
    },
    ZaloAutoBound {
        uin: String,
    },
    ZaloAutoBindFailed {
        uin: String,
        conflict: bool,
        error: String,
    },
    ZaloOutboundRelayLeased(DeskZaloRelayedTask),
    ZaloOutboundRelayPollDone {
        had_task: bool,
    },
    ZaloEventsPushed {
        uin: String,
        count: usize,
        acked_msg_ids: Option<Vec<String>>,
        rejected_items: Vec<(String, String)>,
    },
    ZaloEventsPushFailed {
        uin: String,
        messages: Vec<DeskZaloPushMessage>,
        retryable: bool,
        status_code: Option<u16>,
        error_code: Option<String>,
    },
    UncertainTaskResolved {
        conv_id: String,
        task_id: String,
    },
    UncertainTaskResolveFailed {
        conv_id: String,
        task_id: String,
        conflict: bool,
        error: String,
    },
    NoteAddFailed {
        conv_id: String,
        note_text: String,
        error: String,
    },
    ActionNotice(String),
    Error(String),
    AuthDenied {
        status: u16,
        detail: String,
        revoked: bool,
    },
    RealtimeBump {
        conv_id: String,
        seq: Option<i64>,
        from_sse: bool,
    },
    ThreadClaimed {
        conv_id: String,
        ok: bool,
        conflict: bool,
        handoff_state: String,
        handoff_version: Option<i64>,
        assignment: Option<DeskAssignmentInfo>,
        detail: String,
    },
    SavedViewsLoaded {
        views: Vec<DeskSavedView>,
    },
    BulkAssignDone {
        result: DeskBulkAssignResult,
    },
    BulkAssignFailed {
        error: String,
    },
    CatalogStaleStatus(bool),
    SalesCompareLoaded {
        request_seq: u64,
        result: Result<DeskSalesCompareResponse, DeskSalesErrorDetail>,
    },
    SalesInstallmentLoaded {
        request_seq: u64,
        result: Result<DeskSalesInstallmentResponse, DeskSalesErrorDetail>,
    },
    SalesContextLoaded {
        conv_id: String,
        request_seq: u64,
        principal_user_id: String,
        result: Result<Box<DeskSalesContextResponse>, DeskSalesErrorDetail>,
    },
    OrderDraftMutated {
        conv_id: String,
        draft_id: String,
        request_seq: u64,
        principal_user_id: String,
        action: String,
        idempotent_replay: bool,
        result: Result<Box<DeskSalesOrderDraft>, DeskSalesErrorDetail>,
    },
    AppointmentMutated {
        conv_id: String,
        appointment_id: String,
        request_seq: u64,
        principal_user_id: String,
        action: String,
        result: Result<Box<DeskSalesAppointment>, DeskSalesErrorDetail>,
    },
}

fn coalesce_segment(segment: Vec<DeskCmd>, out: &mut VecDeque<DeskCmd>) {
    let mut last_bootstrap: Option<usize> = None;
    let mut last_health: Option<usize> = None;
    let mut last_sync_now: Option<usize> = None;
    let mut last_catalog: Option<usize> = None;
    let mut last_media: Option<usize> = None;
    let mut last_threads_replace: Option<usize> = None;
    let mut last_msg_refresh: HashMap<String, usize> = HashMap::new();
    let mut last_zalo_push: HashMap<String, usize> = HashMap::new();
    let mut kept: Vec<Option<DeskCmd>> = Vec::with_capacity(segment.len());

    for cmd in segment {
        match cmd {
            DeskCmd::Bootstrap => {
                if let Some(prev) = last_bootstrap.take() {
                    kept[prev] = None;
                }
                last_bootstrap = Some(kept.len());
                kept.push(Some(DeskCmd::Bootstrap));
            }
            DeskCmd::FetchHealth => {
                if let Some(prev) = last_health.take() {
                    kept[prev] = None;
                }
                last_health = Some(kept.len());
                kept.push(Some(DeskCmd::FetchHealth));
            }
            DeskCmd::TriggerSyncNow => {
                if let Some(prev) = last_sync_now.take() {
                    kept[prev] = None;
                }
                last_sync_now = Some(kept.len());
                kept.push(Some(DeskCmd::TriggerSyncNow));
            }
            DeskCmd::SearchCatalog { q } => {
                if let Some(prev) = last_catalog.take() {
                    kept[prev] = None;
                }
                last_catalog = Some(kept.len());
                kept.push(Some(DeskCmd::SearchCatalog { q }));
            }
            DeskCmd::FetchMedia { folder_id, q } => {
                if let Some(prev) = last_media.take() {
                    kept[prev] = None;
                }
                last_media = Some(kept.len());
                kept.push(Some(DeskCmd::FetchMedia { folder_id, q }));
            }
            DeskCmd::PushZaloEvents { uin, messages } => {
                let key = uin.trim().to_string();
                let mut merged = Vec::new();
                let mut seen: HashSet<(String, String)> = HashSet::new();
                if let Some(prev) = last_zalo_push.remove(&key) {
                    if let Some(Some(DeskCmd::PushZaloEvents {
                        messages: prev_msgs,
                        ..
                    })) = kept.get_mut(prev)
                    {
                        for m in prev_msgs.drain(..) {
                            if seen.insert((m.thread_id.clone(), m.msg_id.clone())) {
                                merged.push(m);
                            }
                        }
                    }
                    kept[prev] = None;
                }
                for m in messages {
                    if seen.insert((m.thread_id.clone(), m.msg_id.clone())) {
                        merged.push(m);
                    }
                }
                if merged.len() > crate::zalo_push_queue::MAX_DURABLE_ZALO_QUEUE_ITEMS {
                    let drop_n = merged.len() - crate::zalo_push_queue::MAX_DURABLE_ZALO_QUEUE_ITEMS;
                    merged.drain(..drop_n);
                }
                if !merged.is_empty() {
                    last_zalo_push.insert(key.clone(), kept.len());
                    kept.push(Some(DeskCmd::PushZaloEvents {
                        uin: key,
                        messages: merged,
                    }));
                }
            }
            DeskCmd::FetchThreads {
                request_seq,
                query,
                append: false,
            } => {
                if let Some(prev) = last_threads_replace.take() {
                    kept[prev] = None;
                }
                last_threads_replace = Some(kept.len());
                kept.push(Some(DeskCmd::FetchThreads {
                    request_seq,
                    query,
                    append: false,
                }));
            }
            DeskCmd::FetchMessages {
                conv_id,
                request_seq,
                mut mode,
                mut client_request_id,
            } if !matches!(mode, DeskMessagesFetchMode::Older { .. }) => {
                if let Some(prev_idx) = last_msg_refresh.remove(&conv_id) {
                    if let Some(Some(DeskCmd::FetchMessages {
                        mode: prev_mode,
                        client_request_id: prev_req_id,
                        ..
                    })) = kept.get_mut(prev_idx)
                    {
                        if matches!(prev_mode, DeskMessagesFetchMode::Initial) {
                            mode = DeskMessagesFetchMode::Initial;
                        }
                        if client_request_id.is_none() {
                            client_request_id = prev_req_id.take();
                        }
                    }
                    kept[prev_idx] = None;
                }
                last_msg_refresh.insert(conv_id.clone(), kept.len());
                kept.push(Some(DeskCmd::FetchMessages {
                    conv_id,
                    request_seq,
                    mode,
                    client_request_id,
                }));
            }
            other => kept.push(Some(other)),
        }
    }

    for item in kept.into_iter().flatten() {
        out.push_back(item);
    }
}

fn is_droppable_prefetch_cmd(cmd: &DeskCmd) -> bool {
    matches!(
        cmd,
        DeskCmd::FetchAvatar { .. }
            | DeskCmd::FetchImage { .. }
            | DeskCmd::FetchDocument { .. }
            | DeskCmd::SearchCatalog { .. }
            | DeskCmd::FetchMedia { .. }
    )
}

fn is_droppable_read_cmd(cmd: &DeskCmd) -> bool {
    is_droppable_prefetch_cmd(cmd)
        || matches!(
            cmd,
            DeskCmd::FetchHealth
                | DeskCmd::FetchSync { .. }
                | DeskCmd::TriggerSyncNow
                | DeskCmd::FetchThreads { .. }
                | DeskCmd::FetchMessages { .. }
        )
}

pub fn coalesce_pending_desk_cmds(queue: &mut VecDeque<DeskCmd>) {
    let _ = coalesce_pending_desk_cmds_with_dropped(queue);
}

pub fn coalesce_pending_desk_cmds_with_dropped(queue: &mut VecDeque<DeskCmd>) -> Vec<DeskCmd> {
    let mut dropped = Vec::new();
    if queue.len() > 1 {
        let drained: Vec<DeskCmd> = queue.drain(..).collect();
        let mut segment = Vec::new();
        for cmd in drained {
            if matches!(cmd, DeskCmd::Configure { .. }) {
                if !segment.is_empty() {
                    coalesce_segment(std::mem::take(&mut segment), queue);
                }
                queue.push_back(cmd);
            } else {
                segment.push(cmd);
            }
        }
        if !segment.is_empty() {
            coalesce_segment(segment, queue);
        }
    }
    if queue.len() > MAX_PENDING_DESK_CMDS {
        let mut excess = queue.len() - MAX_PENDING_DESK_CMDS;
        let drained: Vec<DeskCmd> = queue.drain(..).collect();
        for cmd in drained {
            if excess > 0 && is_droppable_prefetch_cmd(&cmd) {
                excess -= 1;
                dropped.push(cmd);
            } else {
                queue.push_back(cmd);
            }
        }
    }
    if queue.len() > MAX_PENDING_DESK_CMDS {
        let mut excess = queue.len() - MAX_PENDING_DESK_CMDS;
        let drained: Vec<DeskCmd> = queue.drain(..).collect();
        for cmd in drained {
            if excess > 0 && is_droppable_read_cmd(&cmd) {
                excess -= 1;
                dropped.push(cmd);
            } else {
                queue.push_back(cmd);
            }
        }
    }
    dropped
}

pub struct DeskBridgeHandle {
    pub cmd_tx: Sender<DeskCmd>,
    pub evt_rx: Receiver<DeskEventEnvelope>,
}

impl DeskBridgeHandle {
    pub fn spawn(initial_cfg: BridgeConfig, egui_ctx: egui::Context) -> Self {
        Self::spawn_with_generation(initial_cfg, egui_ctx, RequestGeneration::default())
    }

    pub fn spawn_with_generation(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
        media_gen: RequestGeneration,
    ) -> Self {
        Self::spawn_with_generations(
            initial_cfg,
            egui_ctx,
            media_gen,
            RequestGeneration::default(),
        )
    }

    pub fn spawn_with_generations(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
        media_gen: RequestGeneration,
        avatar_gen: RequestGeneration,
    ) -> Self {
        Self::spawn_with_config_generation(
            initial_cfg,
            egui_ctx,
            media_gen,
            avatar_gen,
            RequestGeneration::default(),
        )
    }

    pub fn spawn_with_config_generation(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
        media_gen: RequestGeneration,
        avatar_gen: RequestGeneration,
        config_gen: RequestGeneration,
    ) -> Self {
        let (handle, _) =
            Self::spawn_inner(initial_cfg, egui_ctx, media_gen, avatar_gen, config_gen);
        handle
    }

    #[doc(hidden)]
    pub fn spawn_with_join_handle(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
    ) -> (Self, Option<std::thread::JoinHandle<()>>) {
        Self::spawn_inner(
            initial_cfg,
            egui_ctx,
            RequestGeneration::default(),
            RequestGeneration::default(),
            RequestGeneration::default(),
        )
    }

    #[doc(hidden)]
    pub fn spawn_with_join_handle_and_config_gen(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
        config_gen: RequestGeneration,
    ) -> (Self, Option<std::thread::JoinHandle<()>>) {
        Self::spawn_inner(
            initial_cfg,
            egui_ctx,
            RequestGeneration::default(),
            RequestGeneration::default(),
            config_gen,
        )
    }

    fn spawn_inner(
        initial_cfg: BridgeConfig,
        egui_ctx: egui::Context,
        media_gen: RequestGeneration,
        avatar_gen: RequestGeneration,
        config_gen: RequestGeneration,
    ) -> (Self, Option<std::thread::JoinHandle<()>>) {
        let (cmd_tx, cmd_rx) = mpsc::channel::<DeskCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<DeskEventEnvelope>();
        let initial_config_gen = config_gen.capture();

        let join = std::thread::Builder::new()
            .name("citilap-desk-bridge".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(_) => return,
                };
                rt.block_on(bridge_worker_loop(
                    initial_cfg,
                    cmd_rx,
                    evt_tx,
                    egui_ctx,
                    BridgeWorkerGenerations {
                        media_gen,
                        avatar_gen,
                        config_gen,
                        active_config_gen: initial_config_gen,
                    },
                ));
                rt.shutdown_timeout(Duration::from_millis(250));
            })
            .ok();

        (Self { cmd_tx, evt_rx }, join)
    }
}

fn emit_gen(
    tx: &Sender<DeskEventEnvelope>,
    ctx: &egui::Context,
    guard: &RequestGeneration,
    gen_id: u64,
    ev: DeskEvent,
) {
    if !guard.is_current(gen_id) {
        return;
    }
    let _ = tx.send(DeskEventEnvelope {
        config_gen: gen_id,
        event: ev,
    });
    ctx.request_repaint();
}

fn emit_dropped_cmds(
    dropped: Vec<DeskCmd>,
    tx: &Sender<DeskEventEnvelope>,
    ctx: &egui::Context,
    guard: &RequestGeneration,
    gen_id: u64,
) {
    if dropped.is_empty() {
        return;
    }
    for cmd in dropped {
        match cmd {
            DeskCmd::FetchAvatar { url, generation } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::AvatarFetchCancelled { url, generation },
                );
            }
            DeskCmd::FetchImage { url, generation } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::ImageFetchCancelled { url, generation },
                );
            }
            DeskCmd::FetchDocument {
                url,
                filename,
                generation,
            } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::DocumentLoaded {
                        url,
                        filename,
                        generation,
                        bytes: None,
                        error: Some(
                            "Hàng đợi đồng bộ quá tải — hãy mở lại tài liệu.".to_string(),
                        ),
                    },
                );
            }
            DeskCmd::FetchHealth => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::HealthFetchFailed(
                        "Hàng đợi đồng bộ quá tải — chưa tải được trạng thái kênh.".to_string(),
                    ),
                );
            }
            DeskCmd::FetchSync { .. } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::SyncDeltaFailed(
                        "Hàng đợi đồng bộ quá tải — chưa tải được cập nhật mới.".to_string(),
                    ),
                );
            }
            DeskCmd::FetchThreads {
                request_seq,
                append,
                ..
            } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::ThreadsFetchFailed {
                        request_seq,
                        append,
                    },
                );
            }
            DeskCmd::FetchMessages {
                conv_id,
                request_seq,
                mode,
                ..
            } => {
                emit_gen(
                    tx,
                    ctx,
                    guard,
                    gen_id,
                    DeskEvent::MessagesFetchFailed {
                        conv_id,
                        request_seq,
                        mode,
                    },
                );
            }
            _ => {}
        }
    }
    emit_gen(
        tx,
        ctx,
        guard,
        gen_id,
        DeskEvent::Error(
            "Hàng đợi đồng bộ Bridge tạm thời quá tải — một số yêu cầu đọc đã được hủy để tránh treo, hãy bấm Làm mới để tải lại."
                .to_string(),
        ),
    );
}

fn auth_headers(token: &str) -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    if !token.trim().is_empty() {
        if let Ok(val) =
            reqwest::header::HeaderValue::from_str(&format!("Bearer {}", token.trim()))
        {
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
    }
    headers
}

pub fn build_sse_headers(token: &str, last_event_id: Option<i64>) -> reqwest::header::HeaderMap {
    let mut headers = auth_headers(token);
    if let Some(seq) = last_event_id.filter(|&s| s >= 0) {
        if let Ok(val) = reqwest::header::HeaderValue::from_str(&seq.to_string()) {
            headers.insert(
                reqwest::header::HeaderName::from_static("last-event-id"),
                val,
            );
        }
    }
    headers
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskBoundedReadError {
    Cancelled,
    TooLarge,
    EmptyOrIo,
}

pub async fn read_bounded_stream_cancellable<S, T, E>(
    content_length: Option<u64>,
    max_bytes: usize,
    media_gen: &RequestGeneration,
    ticket: u64,
    mut stream: S,
) -> Result<Vec<u8>, DeskBoundedReadError>
where
    S: futures_util::Stream<Item = Result<T, E>> + Unpin,
    T: AsRef<[u8]>,
{
    use futures_util::StreamExt;

    if !media_gen.is_current(ticket) {
        return Err(DeskBoundedReadError::Cancelled);
    }
    if content_length.is_some_and(|n| n > max_bytes as u64) {
        return Err(DeskBoundedReadError::TooLarge);
    }
    let mut out = Vec::new();
    while let Some(item) = stream.next().await {
        if !media_gen.is_current(ticket) {
            return Err(DeskBoundedReadError::Cancelled);
        }
        let chunk = match item {
            Ok(c) => c,
            Err(_) => return Err(DeskBoundedReadError::EmptyOrIo),
        };
        let slice = chunk.as_ref();
        if slice.len() > max_bytes.saturating_sub(out.len()) {
            return Err(DeskBoundedReadError::TooLarge);
        }
        out.extend_from_slice(slice);
    }
    if !media_gen.is_current(ticket) {
        return Err(DeskBoundedReadError::Cancelled);
    }
    if out.is_empty() {
        Err(DeskBoundedReadError::EmptyOrIo)
    } else {
        Ok(out)
    }
}

async fn read_bounded_bytes_cancellable(
    resp: reqwest::Response,
    max_bytes: usize,
    media_gen: &RequestGeneration,
    ticket: u64,
) -> Result<Vec<u8>, DeskBoundedReadError> {
    let content_len = resp.content_length();
    let stream = std::pin::pin!(futures_util::stream::unfold(resp, |mut r| async move {
        match r.chunk().await {
            Ok(Some(c)) => Some((Ok(c), r)),
            Ok(None) => None,
            Err(e) => Some((Err(e), r)),
        }
    }));
    read_bounded_stream_cancellable(content_len, max_bytes, media_gen, ticket, stream).await
}

// Resume one interrupted authenticated GET in memory. Never combine different representations.
async fn read_bridge_response(
    mut response: reqwest::Response,
    retry: reqwest::RequestBuilder,
    max_bytes: usize,
    media_gen: &RequestGeneration,
    ticket: u64,
) -> Result<Vec<u8>, Result<&'static str, ()>> {
    use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, RANGE};
    let invalid = Ok("Không thể xác nhận dữ liệu tệp từ Bridge.");
    if response.status() != reqwest::StatusCode::OK {
        return Err(Ok("Máy chủ trả lỗi khi tải tệp."));
    }
    let total = response.content_length();
    if total.is_some_and(|n| n > max_bytes as u64) {
        return Err(Ok("Tệp vượt quá giới hạn dung lượng cho phép."));
    }
    let tag = response.headers().get(ETAG).cloned().filter(|v| {
        let bytes = v.as_bytes();
        bytes.len() > 2 && bytes.starts_with(b"\"") && bytes.ends_with(b"\"")
    });
    let mut data = Vec::new();
    let mut pending = Some(retry);
    loop {
        if !media_gen.is_current(ticket) { return Err(Err(())); }
        let chunk = response.chunk().await;
        if !media_gen.is_current(ticket) { return Err(Err(())); }
        match chunk {
            Ok(Some(bytes)) => {
                if bytes.len() > max_bytes.saturating_sub(data.len()) {
                    return Err(Ok("Tệp vượt quá giới hạn dung lượng cho phép."));
                }
                data.extend_from_slice(&bytes);
            }
            Ok(None) if !data.is_empty() && total.is_none_or(|n| n == data.len() as u64) => {
                return Ok(data);
            }
            _ => {
                let (Some(request), Some(total), Some(tag)) = (pending.take(), total, tag.as_ref()) else {
                    return Err(invalid);
                };
                let offset = data.len() as u64;
                if offset == 0 || offset >= total { return Err(invalid); }
                let resumed = request.header(RANGE, format!("bytes={offset}-"))
                    .header(IF_RANGE, tag.clone()).send().await;
                if !media_gen.is_current(ticket) { return Err(Err(())); }
                response = resumed.map_err(|_| invalid)?;
                let expected = format!("bytes {offset}-{}/{total}", total - 1);
                if response.status() != reqwest::StatusCode::PARTIAL_CONTENT
                    || response.headers().get(ETAG) != Some(tag)
                    || response.headers().get(CONTENT_RANGE).and_then(|v| v.to_str().ok()) != Some(expected.as_str())
                    || response.content_length() != Some(total - offset)
                {
                    return Err(invalid);
                }
            }
        }
    }
}

async fn fetch_target_bytes_cancellable(
    cfg: &BridgeConfig,
    target: DeskImageFetchTarget,
    bridge_http: &reqwest::Client,
    max_bytes: usize,
    timeout_secs: u64,
    media_gen: &RequestGeneration,
    ticket: u64,
) -> Result<Vec<u8>, Result<&'static str, ()>> {
    if !media_gen.is_current(ticket) {
        return Err(Err(()));
    }
    let resp = match target {
        DeskImageFetchTarget::BridgeRelative { full_url } => {
            if cfg.api_token.trim().is_empty() {
                return Err(Ok("Thiếu API Token Bridge để tải tệp."));
            }
            let request = || bridge_http.get(&full_url)
                .timeout(Duration::from_secs(timeout_secs))
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .headers(auth_headers(&cfg.api_token));
            let sent = request().send().await;
            if !media_gen.is_current(ticket) { return Err(Err(())); }
            let response = sent.map_err(|_| Ok("Không tải được tệp từ Bridge."))?;
            return read_bridge_response(response, request(), max_bytes, media_gen, ticket).await;
        }
        DeskImageFetchTarget::TrustedCdnHttps { url, host } => {
            let addrs: Vec<SocketAddr> = tokio::time::timeout(
                Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS),
                tokio::net::lookup_host((host.as_str(), 443)),
            )
            .await
            .map_err(|_| Ok("Hết thời gian phân giải tên miền tệp."))?
            .map_err(|_| Ok("Không phân giải được máy chủ chứa tệp."))?
            .collect();
            if addrs.is_empty() || addrs.iter().any(|a| !is_public_ip(a.ip())) {
                return Err(Ok("Địa chỉ máy chủ tệp không an toàn."));
            }
            let addrs = sort_public_addrs_ipv4_first(addrs);
            if !media_gen.is_current(ticket) {
                return Err(Err(()));
            }
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS))
                .timeout(Duration::from_secs(timeout_secs))
                .resolve_to_addrs(&host, &addrs)
                .build()
                .map_err(|_| Ok("Không khởi tạo được kết nối tải tệp."))?;
            client
                .get(&url)
                .send()
                .await
                .map_err(|_| Ok("Không tải được tệp từ máy chủ CDN."))?
        }
    };
    if !resp.status().is_success() {
        return Err(Ok("Máy chủ trả lỗi khi tải tệp."));
    }
    tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        read_bounded_bytes_cancellable(resp, max_bytes, media_gen, ticket),
    )
    .await
    .map_err(|_| Ok("Hết thời gian chờ khi tải dữ liệu tệp."))?
    .map_err(|err| match err {
        DeskBoundedReadError::Cancelled => Err(()),
        DeskBoundedReadError::TooLarge => Ok("Tệp vượt quá giới hạn dung lượng cho phép."),
        DeskBoundedReadError::EmptyOrIo => Ok("Tệp tải về bị trống hoặc lỗi đọc dữ liệu."),
    })
}

async fn fetch_and_decode_image(
    cfg: BridgeConfig,
    raw_url: String,
    bridge_http: reqwest::Client,
    media_gen: RequestGeneration,
    ticket: u64,
    cache_scope: Option<DeskCacheScope>,
) -> Result<Option<(egui::ColorImage, Arc<Vec<u8>>)>, ()> {
    if !media_gen.is_current(ticket) {
        return Err(());
    }
    let Ok(target) = resolve_image_fetch_target(&cfg.base_url, &raw_url) else {
        return Ok(None);
    };
    let is_bridge_rel = matches!(target, DeskImageFetchTarget::BridgeRelative { .. });
    let disk_cache = if is_bridge_rel && cache_scope.is_some() {
        DeskLocalCacheStore::default_store()
    } else {
        None
    };
    let mut persist = false;
    let bytes = if let (Some(cache), Some(scope)) = (disk_cache.as_ref(), cache_scope.as_ref()) {
        if let Some(cached) = cache.get_media_blob_scoped(scope, &raw_url) {
            cached
        } else {
            let fetched = match fetch_target_bytes_cancellable(
                &cfg,
                target,
                &bridge_http,
                MAX_FETCH_IMAGE_BYTES,
                IMAGE_FETCH_TIMEOUT_SECS,
                &media_gen,
                ticket,
            )
            .await
            {
                Ok(b) => b,
                Err(Err(())) => return Err(()),
                Err(Ok(_)) => return Ok(None),
            };
            persist = true;
            fetched
        }
    } else {
        match fetch_target_bytes_cancellable(
            &cfg,
            target,
            &bridge_http,
            MAX_FETCH_IMAGE_BYTES,
            IMAGE_FETCH_TIMEOUT_SECS,
            &media_gen,
            ticket,
        )
        .await
        {
            Ok(b) => b,
            Err(Err(())) => return Err(()),
            Err(Ok(_)) => return Ok(None),
        }
    };
    if !media_gen.is_current(ticket) {
        return Err(());
    }
    let gen_bg = media_gen.clone();
    let decoded = tokio::task::spawn_blocking(move || {
        let result = decode_bounded_image_with_generation(&bytes, &gen_bg, ticket);
        if persist && result.is_some() {
            if let (Some(cache), Some(scope)) = (disk_cache, cache_scope) {
                let _guard = CACHE_MEDIA_WRITE.lock().unwrap_or_else(|p| p.into_inner());
                if gen_bg.is_current(ticket) {
                    cache.put_media_blob_scoped(&scope, &raw_url, &bytes);
                }
            }
        }
        result
    })
    .await
    .ok()
    .flatten();
    if !media_gen.is_current(ticket) {
        return Err(());
    }
    Ok(decoded)
}

pub async fn fetch_bridge_media_bytes(
    cfg: &BridgeConfig,
    raw_url: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let target = resolve_document_fetch_target(&cfg.base_url, raw_url)
        .map_err(|_| "Đường dẫn tệp không nằm trong danh sách an toàn.".to_string())?;
    let bridge_http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(DOCUMENT_FETCH_TIMEOUT_SECS))
        .build()
        .map_err(|_| "Không khởi tạo được kết nối tải tệp.".to_string())?;
    let media_gen = RequestGeneration::default();
    let ticket = media_gen.capture();
    fetch_target_bytes_cancellable(
        cfg,
        target,
        &bridge_http,
        max_bytes,
        DOCUMENT_FETCH_TIMEOUT_SECS,
        &media_gen,
        ticket,
    )
    .await
    .map_err(|err| match err {
        Err(()) => "Đã hủy tải tệp.".to_string(),
        Ok(msg) => msg.to_string(),
    })
}

async fn fetch_document_bytes(
    cfg: BridgeConfig,
    raw_url: String,
    bridge_http: reqwest::Client,
    media_gen: RequestGeneration,
    ticket: u64,
) -> Result<Vec<u8>, Result<String, ()>> {
    if !media_gen.is_current(ticket) {
        return Err(Err(()));
    }
    let target = resolve_document_fetch_target(&cfg.base_url, &raw_url)
        .map_err(|_| Ok("Đường dẫn tài liệu không nằm trong danh sách an toàn.".to_string()))?;
    fetch_target_bytes_cancellable(
        &cfg,
        target,
        &bridge_http,
        MAX_FETCH_DOCUMENT_BYTES,
        DOCUMENT_FETCH_TIMEOUT_SECS,
        &media_gen,
        ticket,
    )
    .await
    .map_err(|err| match err {
        Err(()) => Err(()),
        Ok(msg) => Ok(msg.to_string()),
    })
}

struct BridgeWorkerGenerations {
    media_gen: RequestGeneration,
    avatar_gen: RequestGeneration,
    config_gen: RequestGeneration,
    active_config_gen: u64,
}

async fn bridge_worker_loop(
    mut cfg: BridgeConfig,
    cmd_rx: Receiver<DeskCmd>,
    evt_tx: Sender<DeskEventEnvelope>,
    ctx: egui::Context,
    gens: BridgeWorkerGenerations,
) {
    let BridgeWorkerGenerations {
        media_gen,
        avatar_gen,
        config_gen,
        mut active_config_gen,
    } = gens;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let image_http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(IMAGE_FETCH_TIMEOUT_SECS))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let doc_http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(DOCUMENT_FETCH_TIMEOUT_SECS))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let upload_http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(IMAGE_FETCH_CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(IMAGE_UPLOAD_TIMEOUT_SECS))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let image_fetch_sem = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_IMAGE_FETCHES));
    let avatar_fetch_sem = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_IMAGE_FETCHES));

    let sse_cfg = Arc::new(tokio::sync::RwLock::new((cfg.clone(), active_config_gen)));
    let active_cache_scope: Arc<tokio::sync::RwLock<Option<DeskCacheScope>>> =
        Arc::new(tokio::sync::RwLock::new(None));
    let sse_last_cursor = Arc::new(AtomicI64::new(-1));
    let (cfg_gen_tx, cfg_gen_rx) = tokio::sync::watch::channel(0u64);
    let sse_handle = {
        let sse_cfg = sse_cfg.clone();
        let sse_last_cursor = sse_last_cursor.clone();
        let config_gen = config_gen.clone();
        let evt_tx = evt_tx.clone();
        let ctx = ctx.clone();
        tokio::spawn(async move {
            sse_watch_loop(
                sse_cfg,
                sse_last_cursor,
                config_gen,
                cfg_gen_rx,
                evt_tx,
                ctx,
            )
            .await;
        })
    };

    let (async_cmd_tx, mut async_cmd_rx) = tokio::sync::mpsc::unbounded_channel::<DeskCmd>();
    let forwarder = tokio::task::spawn_blocking(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            if async_cmd_tx.send(cmd).is_err() {
                break;
            }
        }
    });
    let mut pending_cmds: VecDeque<DeskCmd> = VecDeque::new();

    loop {
        if pending_cmds.is_empty() {
            let Some(first) = async_cmd_rx.recv().await else {
                break;
            };
            pending_cmds.push_back(first);
        }
        while let Ok(more) = async_cmd_rx.try_recv() {
            pending_cmds.push_back(more);
        }
        let dropped = coalesce_pending_desk_cmds_with_dropped(&mut pending_cmds);
        emit_dropped_cmds(dropped, &evt_tx, &ctx, &config_gen, active_config_gen);
        let Some(cmd) = pending_cmds.pop_front() else {
            continue;
        };

        if let DeskCmd::Configure {
            cfg: new_cfg,
            config_gen: new_gen,
        } = cmd
        {
            if !config_gen.is_current(new_gen) {
                continue;
            }
            media_gen.cancel();
            avatar_gen.cancel();
            active_config_gen = new_gen;
            cfg = BridgeConfig {
                base_url: new_cfg.base_url.trim().trim_end_matches('/').to_string(),
                api_token: new_cfg.api_token.trim().to_string(),
            };
            *sse_cfg.write().await = (cfg.clone(), active_config_gen);
            *active_cache_scope.write().await = None;
            sse_last_cursor.store(-1, Ordering::Relaxed);
            let next_gen = cfg_gen_tx.borrow().wrapping_add(1);
            let _ = cfg_gen_tx.send(next_gen);
            if validate_bridge_base_url(&cfg.base_url).is_err() {
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    active_config_gen,
                    DeskEvent::Connected(false),
                );
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    active_config_gen,
                    DeskEvent::SseDisconnected,
                );
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    active_config_gen,
                    DeskEvent::Error(unsafe_bridge_url_vietnamese_error().to_string()),
                );
            } else {
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    active_config_gen,
                    DeskEvent::ActionNotice("Đã cập nhật cấu hình CitiLap Bridge.".into()),
                );
            }
            continue;
        }

        if !config_gen.is_current(active_config_gen) {
            continue;
        }
        let req_gen = active_config_gen;
        let emit_ev = |ev: DeskEvent| {
            emit_gen(&evt_tx, &ctx, &config_gen, req_gen, ev);
        };

        match cmd {
            DeskCmd::Configure { .. } => {}
            DeskCmd::ChatAction(generation, seq, action) => {
                if generation == req_gen {
                    let reply = action.execute(&cfg).await.unwrap_or_else(ChatReply::Notice);
                    if let ChatReply::Denied(status) = reply {
                        if status == 401 {
                            *active_cache_scope.write().await = None;
                            emit_ev(DeskEvent::Connected(false));
                        }
                        emit_ev(DeskEvent::AuthDenied {status, revoked:status == 401, detail:String::new()});
                    } else {
                        emit_ev(DeskEvent::ChatReply(seq, reply));
                    }
                }
            }
            DeskCmd::Phone(seq, action) => {
                let reply = phone_request(&cfg, action).await.unwrap_or_else(PhoneReply::Notice);
                emit_ev(DeskEvent::Phone(seq, reply));
            }
            DeskCmd::Bootstrap => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Connected(false));
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/bootstrap");
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskBootstrap>().await {
                            Ok(data) if data.ok => {
                                let has_durable = data.latest_cursor > 0
                                    || data.min_available_cursor.is_some()
                                    || data.pruned_through_cursor > 0
                                    || !data.media_endpoints.upload_file.is_empty();
                                if has_durable {
                                    let _ = sse_last_cursor.compare_exchange(
                                        -1,
                                        data.latest_cursor.max(0),
                                        Ordering::Relaxed,
                                        Ordering::Relaxed,
                                    );
                                }
                                let next_scope = DeskCacheScope::from_bootstrap(&cfg.base_url, &data);
                                *active_cache_scope.write().await = next_scope;
                                emit_ev(DeskEvent::Connected(true));
                                emit_ev(DeskEvent::BootstrapLoaded(data));
                            }
                            Ok(data) => {
                                emit_ev(DeskEvent::Connected(false));
                                emit_ev(DeskEvent::BootstrapLoaded(data));
                                emit_ev(DeskEvent::Error(
                                    "Bridge bootstrap trả về ok=false.".into(),
                                ));
                            }
                            Err(e) => {
                                emit_ev(DeskEvent::Connected(false));
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::Error(format!(
                                    "Lỗi đọc bootstrap Bridge: {detail}"
                                )));
                            }
                        }
                    }
                    Ok(resp) => {
                        let code = resp.status().as_u16();
                        emit_ev(DeskEvent::Connected(false));
                        if code == 401 {
                            *active_cache_scope.write().await = None;
                            emit_ev(DeskEvent::AuthDenied {
                                status: 401,
                                detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401). Vui lòng nhập token mới.".to_string(),
                                revoked: true,
                            });
                        } else if code == 403 {
                            emit_ev(DeskEvent::AuthDenied {
                                status: 403,
                                detail: "Tài khoản không có quyền truy cập CitiLap Desk (HTTP 403).".to_string(),
                                revoked: false,
                            });
                        } else {
                            emit_ev(DeskEvent::Error(format!(
                                "Bridge trả về HTTP {code}"
                            )));
                        }
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Không kết nối được Bridge: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::SeedSyncCursor { cursor } => {
                if cursor >= 0 {
                    sse_last_cursor.store(cursor, Ordering::Relaxed);
                }
            }
            DeskCmd::FetchSync { query } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SyncDeltaFailed(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/sync");
                let params = build_sync_query_params(&query);
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .query(&params)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskSyncResponse>().await {
                            Ok(data) if data.ok => {
                                emit_ev(DeskEvent::SyncDeltaLoaded(data));
                            }
                            Ok(_) => {
                                emit_ev(DeskEvent::SyncDeltaFailed(
                                    "Bridge trả về trạng thái sync ok=false.".to_string(),
                                ));
                            }
                            Err(e) => {
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::SyncDeltaFailed(format!(
                                    "Lỗi đọc dữ liệu đồng bộ: {detail}"
                                )));
                            }
                        }
                    }
                    Ok(resp) => {
                        let code = resp.status().as_u16();
                        if matches!(code, 401 | 403 | 502 | 503) {
                            emit_ev(DeskEvent::Connected(false));
                        }
                        if code == 401 {
                            *active_cache_scope.write().await = None;
                            emit_ev(DeskEvent::AuthDenied {
                                status: 401,
                                detail: "Phiên đăng nhập đã bị thu hồi hoặc hết hạn (HTTP 401).".to_string(),
                                revoked: true,
                            });
                        } else if code == 403 {
                            emit_ev(DeskEvent::AuthDenied {
                                status: 403,
                                detail: "Tài khoản không có quyền đồng bộ dữ liệu này (HTTP 403).".to_string(),
                                revoked: false,
                            });
                        }
                        emit_ev(DeskEvent::SyncDeltaFailed(format!(
                            "Không đồng bộ được cập nhật mới (HTTP {code})."
                        )));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::SyncDeltaFailed(format!(
                            "Lỗi mạng khi đồng bộ cập nhật: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::FetchHealth => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::HealthFetchFailed(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/health");
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskHealthResponse>().await {
                            Ok(data) if data.ok => {
                                emit_ev(DeskEvent::HealthLoaded(Box::new(data)));
                            }
                            Ok(_) => {
                                emit_ev(DeskEvent::HealthFetchFailed(
                                    "Bridge trả về trạng thái ok=false.".to_string(),
                                ));
                            }
                            Err(e) => {
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::HealthFetchFailed(format!(
                                    "Lỗi đọc dữ liệu trạng thái kênh: {detail}"
                                )));
                            }
                        }
                    }
                    Ok(resp) => {
                        emit_ev(DeskEvent::HealthFetchFailed(format!(
                            "Không tải được trạng thái kênh (HTTP {}).",
                            resp.status().as_u16()
                        )));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::HealthFetchFailed(format!(
                            "Không kết nối được Bridge để đọc trạng thái: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::FetchThreads {
                request_seq,
                query,
                append,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Connected(false));
                    emit_ev(DeskEvent::ThreadsFetchFailed {
                        request_seq,
                        append,
                    });
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads");
                let params = build_threads_query_params(&query, 60);
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .query(&params)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskThreadsResponse>().await {
                            Ok(data) => {
                                emit_ev(DeskEvent::Connected(true));
                                emit_ev(DeskEvent::ThreadsLoaded {
                                    request_seq,
                                    append,
                                    response: data,
                                });
                            }
                            Err(e) => {
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::ThreadsFetchFailed {
                                    request_seq,
                                    append,
                                });
                                emit_ev(DeskEvent::Error(format!(
                                    "Lỗi đọc danh sách hội thoại: {detail}"
                                )));
                            }
                        }
                    }
                    Ok(resp) => {
                        let code = resp.status().as_u16();
                        if matches!(code, 401 | 403 | 502 | 503) {
                            emit_ev(DeskEvent::Connected(false));
                        }
                        emit_ev(DeskEvent::ThreadsFetchFailed {
                            request_seq,
                            append,
                        });
                        if code == 401 {
                            *active_cache_scope.write().await = None;
                            emit_ev(DeskEvent::AuthDenied {
                                status: 401,
                                detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401). Vui lòng nhập token mới.".to_string(),
                                revoked: true,
                            });
                        } else if code == 403 {
                            emit_ev(DeskEvent::AuthDenied {
                                status: 403,
                                detail: "Tài khoản không có quyền xem danh sách hội thoại này (HTTP 403).".to_string(),
                                revoked: false,
                            });
                        } else {
                            emit_ev(DeskEvent::Error(format!("Lỗi tải hội thoại (HTTP {code})")));
                        }
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::ThreadsFetchFailed {
                            request_seq,
                            append,
                        });
                        emit_ev(DeskEvent::Error(format!("Lỗi mạng: {detail}")));
                    }
                }
            }
            DeskCmd::FetchMessages {
                conv_id,
                request_seq,
                mode,
                client_request_id,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Connected(false));
                    emit_ev(DeskEvent::MessagesFetchFailed {
                        conv_id,
                        request_seq,
                        mode,
                    });
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/messages");
                let query = build_fetch_messages_query_with_receipt(
                    120,
                    &mode,
                    client_request_id.as_deref(),
                );
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .query(&query)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskThreadDetailResponse>().await {
                            Ok(data) => {
                                emit_ev(DeskEvent::MessagesLoaded {
                                    request_seq,
                                    mode,
                                    detail: Box::new(data),
                                });
                            }
                            Err(e) => {
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::MessagesFetchFailed {
                                    conv_id,
                                    request_seq,
                                    mode,
                                });
                                emit_ev(DeskEvent::Error(format!("Lỗi đọc tin nhắn: {detail}")));
                            }
                        }
                    }
                    Ok(resp) => {
                        let code = resp.status().as_u16();
                        if matches!(code, 401 | 403 | 502 | 503) {
                            emit_ev(DeskEvent::Connected(false));
                        }
                        emit_ev(DeskEvent::MessagesFetchFailed {
                            conv_id,
                            request_seq,
                            mode,
                        });
                        if code == 401 {
                            *active_cache_scope.write().await = None;
                            emit_ev(DeskEvent::AuthDenied {
                                status: 401,
                                detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401). Vui lòng nhập token mới.".to_string(),
                                revoked: true,
                            });
                        } else if code == 403 {
                            emit_ev(DeskEvent::AuthDenied {
                                status: 403,
                                detail: "Tài khoản không có quyền xem hội thoại này (HTTP 403).".to_string(),
                                revoked: false,
                            });
                        } else {
                            emit_ev(DeskEvent::Error(format!("Lỗi tải tin nhắn (HTTP {code})")));
                        }
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::MessagesFetchFailed {
                            conv_id,
                            request_seq,
                            mode,
                        });
                        emit_ev(DeskEvent::Error(format!("Lỗi mạng: {detail}")));
                    }
                }
            }
            DeskCmd::MarkRead(req) => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::ReadFinished(DeskReadOutcome {
                        conv_id: req.conv_id,
                        ok: false,
                        conflict: false,
                        is_unread: None,
                        unread_count: None,
                        marked_unread_manually: None,
                        unread_version: None,
                        sync_cursor: None,
                        provider_read_synced: None,
                        detail: unsafe_bridge_url_vietnamese_error().to_string(),
                    }));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{}/read", req.conv_id);
                let body = build_mark_read_body(&req);
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_read_outcome(&req.conv_id, status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => DeskReadOutcome {
                        conv_id: req.conv_id.clone(),
                        ok: false,
                        conflict: false,
                        is_unread: None,
                        unread_count: None,
                        marked_unread_manually: None,
                        unread_version: None,
                        sync_cursor: None,
                        provider_read_synced: None,
                        detail: sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        ),
                    },
                };
                emit_ev(DeskEvent::ReadFinished(outcome));
            }
            DeskCmd::MarkUnread { conv_id } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::UnreadFinished(DeskReadOutcome {
                        conv_id,
                        ok: false,
                        conflict: false,
                        is_unread: None,
                        unread_count: None,
                        marked_unread_manually: None,
                        unread_version: None,
                        sync_cursor: None,
                        provider_read_synced: None,
                        detail: unsafe_bridge_url_vietnamese_error().to_string(),
                    }));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/unread");
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&serde_json::json!({}))
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_read_outcome(&conv_id, status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => DeskReadOutcome {
                        conv_id: conv_id.clone(),
                        ok: false,
                        conflict: false,
                        is_unread: None,
                        unread_count: None,
                        marked_unread_manually: None,
                        unread_version: None,
                        sync_cursor: None,
                        provider_read_synced: None,
                        detail: sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        ),
                    },
                };
                emit_ev(DeskEvent::UnreadFinished(outcome));
            }
            DeskCmd::SendMessage(req) => {
                let action_kind = if req.approve_draft {
                    OutboundActionKind::ApproveDraft
                } else {
                    OutboundActionKind::SendMessage
                };
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SendFinished {
                        conv_id: req.conv_id,
                        action_kind,
                        client_request_id: req.client_request_id.clone(),
                        outcome: DeskPostOutcome {
                            outcome: DeskDeliveryOutcome::Blocked,
                            action: String::new(),
                            client_request_id: Some(req.client_request_id),
                            delivery_status: "blocked".to_string(),
                            detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            http_status: 0,
                            stop_all_triggered: false,
                            version_conflict: false,
                            message_id: None,
                            created_task_id: None,
                        },
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{}/send", req.conv_id);
                let body = build_send_message_body(&req);
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_post_delivery_outcome(status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let is_timeout = e.is_timeout();
                        let is_connect = e.is_connect();
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            240,
                        );
                        classify_transport_error(is_timeout, is_connect, &detail)
                    }
                };
                emit_ev(DeskEvent::SendFinished {
                    conv_id: req.conv_id,
                    action_kind,
                    client_request_id: req.client_request_id,
                    outcome,
                });
            }
            DeskCmd::SendPrivateReply(req) => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SendFinished {
                        conv_id: req.conv_id,
                        action_kind: OutboundActionKind::PrivateReply,
                        client_request_id: req.client_request_id.clone(),
                        outcome: DeskPostOutcome {
                            outcome: DeskDeliveryOutcome::Blocked,
                            action: String::new(),
                            client_request_id: Some(req.client_request_id),
                            delivery_status: "blocked".to_string(),
                            detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            http_status: 0,
                            stop_all_triggered: false,
                            version_conflict: false,
                            message_id: None,
                            created_task_id: None,
                        },
                    });
                    continue;
                };
                let url = format!(
                    "{safe_base}/api/desk/v1/threads/{}/private-reply",
                    req.conv_id
                );
                let body = build_private_reply_body(&req);
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_post_delivery_outcome(status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let is_timeout = e.is_timeout();
                        let is_connect = e.is_connect();
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            240,
                        );
                        classify_transport_error(is_timeout, is_connect, &detail)
                    }
                };
                emit_ev(DeskEvent::SendFinished {
                    conv_id: req.conv_id,
                    action_kind: OutboundActionKind::PrivateReply,
                    client_request_id: req.client_request_id,
                    outcome,
                });
            }
            DeskCmd::SetOutcome {
                conv_id,
                outcome,
                order_code,
            } => {
                if !can_mutate_crm(&conv_id) {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/outcome");
                let body = serde_json::json!({ "outcome": outcome, "order_code": order_code });
                match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        emit_ev(DeskEvent::ActionNotice(format!(
                            "Đã cập nhật trạng thái đơn: {outcome}"
                        )));
                        emit_ev(DeskEvent::RealtimeBump {
                            conv_id,
                            seq: None,
                            from_sse: false,
                        });
                    }
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let detail = serde_json::from_str::<serde_json::Value>(&txt)
                            .ok()
                            .map(|v| extract_json_detail(&v))
                            .map(|s| sanitize_desk_error_with_token(&s, &cfg.api_token, 200))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                format!("Không cập nhật được trạng thái đơn (HTTP {status}).")
                            });
                        emit_ev(DeskEvent::Error(detail));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Lỗi mạng khi cập nhật trạng thái đơn: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::FetchMedia { folder_id, q } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let f_url = format!("{safe_base}/api/desk/v1/media/folders");
                let a_url = format!("{safe_base}/api/desk/v1/media/assets");
                let folders_res = match http
                    .get(&f_url)
                    .headers(auth_headers(&cfg.api_token))
                    .send()
                    .await
                {
                    Ok(r) if r.status().is_success() => r
                        .json::<DeskMediaFoldersResponse>()
                        .await
                        .map(|d| d.folders)
                        .map_err(|e| {
                            format!(
                                "Lỗi đọc thư mục ảnh: {}",
                                sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200
                                )
                            )
                        }),
                    Ok(r) => Err(format!(
                        "Không tải được thư mục ảnh (HTTP {}).",
                        r.status().as_u16()
                    )),
                    Err(e) => Err(format!(
                        "Lỗi mạng khi tải thư mục ảnh: {}",
                        sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200
                        )
                    )),
                };
                let assets_res = match http
                    .get(&a_url)
                    .headers(auth_headers(&cfg.api_token))
                    .query(&[
                        ("folder_id", folder_id.as_str()),
                        ("q", q.as_str()),
                        ("limit", "24"),
                    ])
                    .send()
                    .await
                {
                    Ok(r) if r.status().is_success() => r
                        .json::<DeskMediaAssetsResponse>()
                        .await
                        .map(|d| d.assets)
                        .map_err(|e| {
                            format!(
                                "Lỗi đọc danh sách ảnh mẫu: {}",
                                sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200
                                )
                            )
                        }),
                    Ok(r) => Err(format!(
                        "Không tải được danh sách ảnh mẫu (HTTP {}).",
                        r.status().as_u16()
                    )),
                    Err(e) => Err(format!(
                        "Lỗi mạng khi tải ảnh mẫu: {}",
                        sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200
                        )
                    )),
                };
                match (folders_res, assets_res) {
                    (Ok(folders), Ok(assets)) => {
                        emit_ev(DeskEvent::MediaLoaded { folders, assets });
                    }
                    (Err(err), _) | (_, Err(err)) => {
                        emit_ev(DeskEvent::Error(err));
                    }
                }
            }
            DeskCmd::SetHandoff(req) => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::HandoffFinished(DeskHandoffOutcome {
                        conv_id: req.conv_id,
                        ok: false,
                        conflict: false,
                        handoff_state: None,
                        handoff_version: None,
                        detail: unsafe_bridge_url_vietnamese_error().to_string(),
                    }));
                    continue;
                };
                let url = format!(
                    "{safe_base}/api/desk/v1/threads/{}/handoff",
                    req.conv_id
                );
                let body = build_handoff_body(&req);
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_handoff_outcome(&req.conv_id, status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        DeskHandoffOutcome {
                            conv_id: req.conv_id.clone(),
                            ok: false,
                            conflict: false,
                            handoff_state: None,
                            handoff_version: None,
                            detail: sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg.api_token,
                                200,
                            ),
                        }
                    }
                };
                emit_ev(DeskEvent::HandoffFinished(outcome));
            }
            DeskCmd::ToggleTag {
                conv_id,
                action,
                tag_key,
                tag_label,
                tag_color,
            } => {
                if !can_mutate_crm(&conv_id) {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/tags");
                let body = serde_json::json!({
                    "action": action,
                    "tag_key": tag_key,
                    "tag_label": tag_label,
                    "tag_color": tag_color,
                });
                match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        emit_ev(DeskEvent::RealtimeBump {
                            conv_id,
                            seq: None,
                            from_sse: false,
                        });
                    }
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let detail = serde_json::from_str::<serde_json::Value>(&txt)
                            .ok()
                            .map(|v| extract_json_detail(&v))
                            .map(|s| sanitize_desk_error_with_token(&s, &cfg.api_token, 200))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                format!("Không cập nhật được nhãn CRM (HTTP {status}).")
                            });
                        emit_ev(DeskEvent::Error(detail));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Lỗi mạng khi cập nhật nhãn CRM: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::AddNote {
                conv_id,
                note_text,
                author,
            } => {
                if !can_mutate_crm(&conv_id) {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::NoteAddFailed {
                        conv_id,
                        note_text,
                        error: unsafe_bridge_url_vietnamese_error().to_string(),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/notes");
                let body = serde_json::json!({
                    "note_text": note_text,
                    "author": normalize_sender_name(&author),
                });
                match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        emit_ev(DeskEvent::RealtimeBump {
                            conv_id,
                            seq: None,
                            from_sse: false,
                        });
                    }
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let error = serde_json::from_str::<serde_json::Value>(&txt)
                            .ok()
                            .map(|v| extract_json_detail(&v))
                            .map(|s| sanitize_desk_error_with_token(&s, &cfg.api_token, 200))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                format!("Không lưu được ghi chú nội bộ (HTTP {status}).")
                            });
                        emit_ev(DeskEvent::NoteAddFailed {
                            conv_id,
                            note_text,
                            error,
                        });
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::NoteAddFailed {
                            conv_id,
                            note_text,
                            error: format!("Lỗi mạng khi lưu ghi chú nội bộ: {detail}"),
                        });
                    }
                }
            }
            DeskCmd::ProposeIdentityLinks {
                conv_id,
                target_conv_id,
                evidence_note,
                verified,
            } => {
                if !can_mutate_crm(&conv_id) {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/identity-links/propose");
                let body = serde_json::json!({
                    "target_conversation_id": target_conv_id,
                    "evidence_note": evidence_note,
                    "verified": verified,
                });
                match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        emit_ev(DeskEvent::RealtimeBump {
                            conv_id,
                            seq: None,
                            from_sse: false,
                        });
                    }
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let error = serde_json::from_str::<serde_json::Value>(&txt)
                            .ok()
                            .map(|v| extract_json_detail(&v))
                            .map(|s| sanitize_desk_error_with_token(&s, &cfg.api_token, 200))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                format!("Không thể đề xuất liên kết hồ sơ (HTTP {status}).")
                            });
                        emit_ev(DeskEvent::Error(error));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Lỗi mạng khi quét liên kết hồ sơ: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::UpdateIdentityLinkStatus {
                link_id,
                status,
                expected_status,
                expected_updated_at,
                conv_id,
            } => {
                if !can_mutate_crm(&conv_id) {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/identity-links/{link_id}/status");
                let body = serde_json::json!({
                    "status": status,
                    "expected_status": expected_status,
                    "expected_updated_at": expected_updated_at,
                });
                match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        emit_ev(DeskEvent::RealtimeBump {
                            conv_id,
                            seq: None,
                            from_sse: false,
                        });
                    }
                    Ok(resp) => {
                        let status_code = resp.status().as_u16();
                        if status_code == 409 {
                            emit_ev(DeskEvent::RealtimeBump {
                                conv_id,
                                seq: None,
                                from_sse: false,
                            });
                            emit_ev(DeskEvent::Error(
                                "Liên kết đã thay đổi từ phiên khác — đang tải lại trạng thái mới nhất."
                                    .to_string(),
                            ));
                        } else {
                            let txt = resp.text().await.unwrap_or_default();
                            let error = serde_json::from_str::<serde_json::Value>(&txt)
                                .ok()
                                .map(|v| extract_json_detail(&v))
                                .map(|s| sanitize_desk_error_with_token(&s, &cfg.api_token, 200))
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    format!("Không thể cập nhật liên kết hồ sơ (HTTP {status_code}).")
                                });
                            emit_ev(DeskEvent::Error(error));
                        }
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Lỗi mạng khi cập nhật liên kết hồ sơ: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::SearchCatalog { q } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/catalog/search");
                match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .query(&[("q", q.as_str()), ("limit", "15"), ("only_in_stock", "true")])
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        match resp.json::<DeskCatalogResponse>().await {
                            Ok(data) => {
                                emit_ev(DeskEvent::CatalogStaleStatus(data.catalog_stale));
                                emit_ev(DeskEvent::CatalogLoaded(data.items));
                            }
                            Err(e) => {
                                let detail = sanitize_desk_error_with_token(
                                    &e.without_url().to_string(),
                                    &cfg.api_token,
                                    200,
                                );
                                emit_ev(DeskEvent::Error(format!("Lỗi đọc kho máy: {detail}")));
                            }
                        }
                    }
                    Ok(resp) => {
                        emit_ev(DeskEvent::Error(format!(
                            "Không tra cứu được kho máy (HTTP {}).",
                            resp.status().as_u16()
                        )));
                    }
                    Err(e) => {
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            200,
                        );
                        emit_ev(DeskEvent::Error(format!(
                            "Lỗi mạng khi tra cứu kho máy: {detail}"
                        )));
                    }
                }
            }
            DeskCmd::SendSpecCard(req) => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SendFinished {
                        conv_id: req.conv_id,
                        action_kind: OutboundActionKind::SpecCard,
                        client_request_id: req.client_request_id.clone(),
                        outcome: DeskPostOutcome {
                            outcome: DeskDeliveryOutcome::Blocked,
                            action: String::new(),
                            client_request_id: Some(req.client_request_id),
                            delivery_status: "blocked".to_string(),
                            detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            http_status: 0,
                            stop_all_triggered: false,
                            version_conflict: false,
                            message_id: None,
                            created_task_id: None,
                        },
                    });
                    continue;
                };
                let url = format!(
                    "{safe_base}/api/desk/v1/threads/{}/send-spec-card",
                    req.conv_id
                );
                let body = build_spec_card_body(&req);
                let outcome = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        let mut parsed = parse_post_delivery_outcome(status, &txt);
                        parsed.detail = sanitize_desk_error_with_token(
                            &parsed.detail,
                            &cfg.api_token,
                            240,
                        );
                        parsed
                    }
                    Err(e) => {
                        emit_ev(DeskEvent::Connected(false));
                        let is_timeout = e.is_timeout();
                        let is_connect = e.is_connect();
                        let detail = sanitize_desk_error_with_token(
                            &e.without_url().to_string(),
                            &cfg.api_token,
                            240,
                        );
                        classify_transport_error(is_timeout, is_connect, &detail)
                    }
                };
                emit_ev(DeskEvent::SendFinished {
                    conv_id: req.conv_id,
                    action_kind: OutboundActionKind::SpecCard,
                    client_request_id: req.client_request_id,
                    outcome,
                });
            }
            DeskCmd::UploadImage {
                conv_id,
                path,
                config_gen: upload_gen,
            } => {
                let cfg_snap = cfg.clone();
                let upload_http = upload_http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(upload_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            upload_gen,
                            DeskEvent::ImageUploadFailed {
                                conv_id,
                                config_gen: upload_gen,
                                detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    if cfg_snap.api_token.trim().is_empty() {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            upload_gen,
                            DeskEvent::ImageUploadFailed {
                                conv_id,
                                config_gen: upload_gen,
                                detail: "Thiếu API Token Bridge để tải ảnh lên.".to_string(),
                            },
                        );
                        return;
                    }
                    let read_res =
                        tokio::task::spawn_blocking(move || read_and_validate_upload_image(&path))
                            .await;
                    let (bytes, mime) = match read_res {
                        Ok(Ok(pair)) => pair,
                        Ok(Err(detail)) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::ImageUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail,
                                },
                            );
                            return;
                        }
                        Err(_) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::ImageUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: "Lỗi đọc tệp ảnh cục bộ.".to_string(),
                                },
                            );
                            return;
                        }
                    };
                    let url = format!("{safe_base}/api/desk/v1/media/upload");
                    let mut headers = auth_headers(&cfg_snap.api_token);
                    if let Ok(ct) = reqwest::header::HeaderValue::from_str(mime) {
                        headers.insert(reqwest::header::CONTENT_TYPE, ct);
                    }
                    match upload_http.post(&url).headers(headers).body(bytes).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            match resp.json::<DeskMediaAsset>().await {
                                Ok(asset) if !asset.id.trim().is_empty() => {
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        upload_gen,
                                        DeskEvent::ImageUploaded {
                                            conv_id,
                                            config_gen: upload_gen,
                                            asset,
                                        },
                                    );
                                }
                                _ => {
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        upload_gen,
                                        DeskEvent::ImageUploadFailed {
                                            conv_id,
                                            config_gen: upload_gen,
                                            detail: "Phản hồi tải ảnh từ Bridge không hợp lệ."
                                                .to_string(),
                                        },
                                    );
                                }
                            }
                        }
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let body = resp.text().await.unwrap_or_default();
                            let parsed_detail = serde_json::from_str::<serde_json::Value>(&body)
                                .ok()
                                .map(|v| extract_json_detail(&v))
                                .map(|s| {
                                    sanitize_desk_error_with_token(&s, &cfg_snap.api_token, 200)
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| format!("Tải ảnh thất bại (HTTP {status})."));
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::ImageUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: parsed_detail,
                                },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::ImageUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: format!("Lỗi kết nối khi tải ảnh: {detail}"),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::UploadFile {
                conv_id,
                path,
                config_gen: upload_gen,
            } => {
                let cfg_snap = cfg.clone();
                let upload_http = upload_http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(upload_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            upload_gen,
                            DeskEvent::FileUploadFailed {
                                conv_id,
                                config_gen: upload_gen,
                                detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    if cfg_snap.api_token.trim().is_empty() {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            upload_gen,
                            DeskEvent::FileUploadFailed {
                                conv_id,
                                config_gen: upload_gen,
                                detail: "Thiếu API Token Bridge để tải tệp lên.".to_string(),
                            },
                        );
                        return;
                    }
                    let read_res =
                        tokio::task::spawn_blocking(move || read_and_validate_upload_file(&path))
                            .await;
                    let (bytes, mime, filename) = match read_res {
                        Ok(Ok(triple)) => triple,
                        Ok(Err(detail)) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::FileUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail,
                                },
                            );
                            return;
                        }
                        Err(_) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::FileUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: "Lỗi đọc tệp đính kèm cục bộ.".to_string(),
                                },
                            );
                            return;
                        }
                    };
                    let enc_name = percent_encode_query_component(&filename);
                    let url = format!(
                        "{safe_base}/api/desk/v1/media/upload-file?filename={enc_name}&title={enc_name}"
                    );
                    let mut headers = auth_headers(&cfg_snap.api_token);
                    if let Ok(ct) = reqwest::header::HeaderValue::from_str(mime) {
                        headers.insert(reqwest::header::CONTENT_TYPE, ct);
                    }
                    if let Some(hv) = ascii_header_value(&filename) {
                        headers.insert(reqwest::header::HeaderName::from_static("x-file-name"), hv.clone());
                        headers.insert(reqwest::header::HeaderName::from_static("x-file-title"), hv);
                    }
                    match upload_http.post(&url).headers(headers).body(bytes).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            match resp.json::<DeskMediaAsset>().await {
                                Ok(asset) if !asset.id.trim().is_empty() => {
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        upload_gen,
                                        DeskEvent::FileUploaded {
                                            conv_id,
                                            config_gen: upload_gen,
                                            asset,
                                        },
                                    );
                                }
                                _ => {
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        upload_gen,
                                        DeskEvent::FileUploadFailed {
                                            conv_id,
                                            config_gen: upload_gen,
                                            detail: "Phản hồi tải tệp từ Bridge không hợp lệ."
                                                .to_string(),
                                        },
                                    );
                                }
                            }
                        }
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let body = resp.text().await.unwrap_or_default();
                            let parsed_detail = serde_json::from_str::<serde_json::Value>(&body)
                                .ok()
                                .map(|v| extract_json_detail(&v))
                                .map(|s| {
                                    sanitize_desk_error_with_token(&s, &cfg_snap.api_token, 200)
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| format!("Tải tệp thất bại (HTTP {status})."));
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::FileUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: parsed_detail,
                                },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                upload_gen,
                                DeskEvent::FileUploadFailed {
                                    conv_id,
                                    config_gen: upload_gen,
                                    detail: format!("Lỗi kết nối khi tải tệp: {detail}"),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::FetchImage { url, generation } => {
                let cfg_snap = cfg.clone();
                let image_http = image_http.clone();
                let sem = image_fetch_sem.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let media_gen = media_gen.clone();
                let guard = config_gen.clone();
                let scope_snap = active_cache_scope.read().await.clone();
                tokio::spawn(async move {
                    if !media_gen.is_current(generation) || !guard.is_current(req_gen) {
                        return;
                    }
                    let _permit = match sem.acquire_owned().await {
                        Ok(p) => p,
                        Err(_) => {
                            if media_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::ImageLoaded {
                                        url,
                                        generation,
                                        image: None,
                                        raw_bytes: None,
                                    },
                                );
                            }
                            return;
                        }
                    };
                    match fetch_and_decode_image(
                        cfg_snap,
                        url.clone(),
                        image_http,
                        media_gen.clone(),
                        generation,
                        scope_snap,
                    )
                    .await
                    {
                        Ok(Some((image, raw_bytes))) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ImageLoaded {
                                    url,
                                    generation,
                                    image: Some(image),
                                    raw_bytes: Some(raw_bytes),
                                },
                            );
                        }
                        Ok(None) => {
                            if media_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::ImageLoaded {
                                        url,
                                        generation,
                                        image: None,
                                        raw_bytes: None,
                                    },
                                );
                            }
                        }
                        Err(()) => {}
                    }
                });
            }
            DeskCmd::FetchDocument {
                url,
                filename,
                generation,
            } => {
                let cfg_snap = cfg.clone();
                let doc_http = doc_http.clone();
                let sem = image_fetch_sem.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let media_gen = media_gen.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !media_gen.is_current(generation) || !guard.is_current(req_gen) {
                        return;
                    }
                    let _permit = match sem.acquire_owned().await {
                        Ok(p) => p,
                        Err(_) => {
                            if media_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::DocumentLoaded {
                                        url,
                                        filename,
                                        generation,
                                        bytes: None,
                                        error: Some("Hàng đợi tải tài liệu tạm thời bận.".to_string()),
                                    },
                                );
                            }
                            return;
                        }
                    };
                    match fetch_document_bytes(
                        cfg_snap,
                        url.clone(),
                        doc_http,
                        media_gen.clone(),
                        generation,
                    )
                    .await
                    {
                        Ok(bytes) => {
                            if media_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::DocumentLoaded {
                                        url,
                                        filename,
                                        generation,
                                        bytes: Some(bytes),
                                        error: None,
                                    },
                                );
                            }
                        }
                        Err(Ok(error)) => {
                            if media_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::DocumentLoaded {
                                        url,
                                        filename,
                                        generation,
                                        bytes: None,
                                        error: Some(error),
                                    },
                                );
                            }
                        }
                        Err(Err(())) => {}
                    }
                });
            }
            DeskCmd::FetchAvatar { url, generation } => {
                let cfg_snap = cfg.clone();
                let image_http = image_http.clone();
                let sem = avatar_fetch_sem.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let avatar_gen = avatar_gen.clone();
                let guard = config_gen.clone();
                let scope_snap = active_cache_scope.read().await.clone();
                tokio::spawn(async move {
                    if !avatar_gen.is_current(generation) || !guard.is_current(req_gen) {
                        return;
                    }
                    let _permit = match sem.acquire_owned().await {
                        Ok(p) => p,
                        Err(_) => {
                            if avatar_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::AvatarLoaded {
                                        url,
                                        generation,
                                        image: None,
                                    },
                                );
                            }
                            return;
                        }
                    };
                    match fetch_and_decode_image(
                        cfg_snap,
                        url.clone(),
                        image_http,
                        avatar_gen.clone(),
                        generation,
                        scope_snap,
                    )
                    .await
                    {
                        Ok(Some((image, _))) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::AvatarLoaded {
                                    url,
                                    generation,
                                    image: Some(image),
                                },
                            );
                        }
                        Ok(None) => {
                            if avatar_gen.is_current(generation) {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::AvatarLoaded {
                                        url,
                                        generation,
                                        image: None,
                                    },
                                );
                            }
                        }
                        Err(()) => {}
                    }
                });
            }
            DeskCmd::EnsureZaloThread {
                native_conv_id,
                generation,
                uin,
                thread_id,
                thread_name,
                is_group,
                messages,
            } => {
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloThreadEnsureFailed {
                                native_conv_id,
                                generation,
                                error: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    if cfg_snap.api_token.trim().is_empty()
                        || uin.trim().is_empty()
                        || thread_id.trim().is_empty()
                    {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloThreadEnsureFailed {
                                native_conv_id,
                                generation,
                                error: "Thiếu thông tin xác thực hoặc mã hội thoại Zalo để đồng bộ."
                                    .to_string(),
                            },
                        );
                        return;
                    }
                    let url = format!("{safe_base}/api/desk/v1/zalo/ensure-thread");
                    let body = build_ensure_zalo_thread_body(
                        &uin,
                        &thread_id,
                        &thread_name,
                        is_group,
                        &messages,
                    );
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let txt = resp.text().await.unwrap_or_default();
                            match parse_ensure_zalo_thread_response(status, &txt) {
                                Ok(data) => emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::ZaloThreadEnsured {
                                        native_conv_id,
                                        generation,
                                        thread: Box::new(data.conversation),
                                        messages: data.messages,
                                        tags: data.tags,
                                        notes: data.notes,
                                        has_more: data.has_more,
                                        next_cursor: data.next_cursor,
                                        latest_cursor: data.latest_cursor,
                                        delivery_updates: data.delivery_updates,
                                    },
                                ),
                                Err(error) => emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::ZaloThreadEnsureFailed {
                                        native_conv_id,
                                        generation,
                                        error: sanitize_desk_error_with_token(
                                            &error,
                                            &cfg_snap.api_token,
                                            240,
                                        ),
                                    },
                                ),
                            }
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ZaloThreadEnsureFailed {
                                    native_conv_id,
                                    generation,
                                    error: format!(
                                        "Lỗi kết nối khi đồng bộ hội thoại Zalo: {detail}"
                                    ),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::AutoBindZalo {
                uin,
                display_name,
                api_port,
                version,
                relay_mode,
            } => {
                if cfg.api_token.trim().is_empty() || uin.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloAutoBindFailed {
                                uin: uin.trim().to_string(),
                                conflict: false,
                                error: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    let url = format!("{safe_base}/api/desk/v1/zalo/auto-bind");
                    let clean_display: String = display_name.trim().chars().take(120).collect();
                    let body = serde_json::json!({
                        "uin": uin.trim(),
                        "display_name": clean_display,
                        "api_port": api_port,
                        "version": version.trim(),
                        "relay_mode": relay_mode,
                    });
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ZaloAutoBound {
                                    uin: uin.trim().to_string(),
                                },
                            );
                        }
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let txt = resp.text().await.unwrap_or_default();
                            let error = serde_json::from_str::<serde_json::Value>(&txt)
                                .ok()
                                .map(|v| extract_json_detail(&v))
                                .map(|s| {
                                    sanitize_desk_error_with_token(&s, &cfg_snap.api_token, 200)
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    format!(
                                        "Không tự động liên kết được tài khoản Zalo (HTTP {status})."
                                    )
                                });
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ZaloAutoBindFailed {
                                    uin: uin.trim().to_string(),
                                    conflict: status == 409,
                                    error,
                                },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ZaloAutoBindFailed {
                                    uin: uin.trim().to_string(),
                                    conflict: false,
                                    error: format!(
                                        "Lỗi kết nối khi tự động liên kết Zalo: {detail}"
                                    ),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::ResolveUncertainTask {
                conv_id,
                task_id,
                expected_status,
                expected_generation,
                resolution,
                actor_name,
            } => {
                if cfg.api_token.trim().is_empty()
                    || conv_id.trim().is_empty()
                    || task_id.trim().is_empty()
                {
                    emit_ev(DeskEvent::UncertainTaskResolveFailed {
                        conv_id,
                        task_id,
                        conflict: false,
                        error: "Thiếu thông tin xác thực hoặc mã tác vụ để đối soát.".to_string(),
                    });
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::UncertainTaskResolveFailed {
                                conv_id,
                                task_id,
                                conflict: false,
                                error: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    let url = format!(
                        "{safe_base}/api/desk/v1/threads/{}/resolve-uncertain",
                        conv_id.trim()
                    );
                    let body = build_resolve_uncertain_body(
                        &task_id,
                        &expected_status,
                        &resolution,
                        &actor_name,
                        expected_generation,
                    );
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            let txt = resp.text().await.unwrap_or_default();
                            let parsed = serde_json::from_str::<serde_json::Value>(&txt).ok();
                            let ok_flag = parsed
                                .as_ref()
                                .and_then(|v| v.get("ok"))
                                .and_then(|v| v.as_bool());
                            if ok_flag == Some(false) {
                                let detail = parsed
                                    .as_ref()
                                    .map(extract_json_detail)
                                    .map(|s| {
                                        sanitize_desk_error_with_token(
                                            &s,
                                            &cfg_snap.api_token,
                                            200,
                                        )
                                    })
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or_else(|| {
                                        "Bridge từ chối mở khóa lệnh gửi kẹt.".to_string()
                                    });
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::UncertainTaskResolveFailed {
                                        conv_id,
                                        task_id,
                                        conflict: false,
                                        error: detail,
                                    },
                                );
                            } else {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::UncertainTaskResolved {
                                        conv_id,
                                        task_id,
                                    },
                                );
                            }
                        }
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let txt = resp.text().await.unwrap_or_default();
                            let detail = serde_json::from_str::<serde_json::Value>(&txt)
                                .ok()
                                .map(|v| extract_json_detail(&v))
                                .map(|s| {
                                    sanitize_desk_error_with_token(&s, &cfg_snap.api_token, 200)
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    format!("Không mở khóa được lệnh gửi kẹt (HTTP {status}).")
                                });
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::UncertainTaskResolveFailed {
                                    conv_id,
                                    task_id,
                                    conflict: status == 409,
                                    error: detail,
                                },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::UncertainTaskResolveFailed {
                                    conv_id,
                                    task_id,
                                    conflict: false,
                                    error: format!(
                                        "Lỗi kết nối khi mở khóa lệnh gửi kẹt: {detail}"
                                    ),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::TriggerSyncNow => {
                if cfg.api_token.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::Error(unsafe_bridge_url_vietnamese_error().to_string()),
                        );
                        return;
                    };
                    let url = format!("{safe_base}/api/desk/v1/sync-now");
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&serde_json::json!({}))
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {}
                        Ok(resp) => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::Error(format!(
                                    "Không kích hoạt được đồng bộ ngay (HTTP {}).",
                                    resp.status().as_u16()
                                )),
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                200,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::Error(format!(
                                    "Lỗi mạng khi kích hoạt đồng bộ: {detail}"
                                )),
                            );
                        }
                    }
                });
            }
            DeskCmd::PostPresence { conv_id, state } => {
                if cfg.api_token.trim().is_empty() || conv_id.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        return;
                    };
                    let url = format!(
                        "{safe_base}/api/desk/v1/threads/{}/presence",
                        percent_encode_query_component(conv_id.trim())
                    );
                    let _ = http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&serde_json::json!({ "state": state }))
                        .send()
                        .await;
                });
            }
            DeskCmd::SetAvailability { status } => {
                if cfg.api_token.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        return;
                    };
                    let url = format!("{safe_base}/api/desk/v1/me/availability");
                    let _ = http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&serde_json::json!({ "status": status }))
                        .send()
                        .await;
                });
            }
            DeskCmd::PollZaloOutboundRelay { uin } => {
                if cfg.api_token.trim().is_empty()
                    || uin.trim().is_empty()
                    || !should_use_zalo_relay_mode(&cfg.base_url)
                {
                    emit_ev(DeskEvent::ZaloOutboundRelayPollDone { had_task: false });
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloOutboundRelayPollDone { had_task: false },
                        );
                        return;
                    };
                    let lease_url = format!("{safe_base}/api/desk/v1/zalo/outbound-lease");
                    let complete_url = format!("{safe_base}/api/desk/v1/zalo/outbound-complete");
                    let lease_started = std::time::Instant::now();
                    let lease_resp = http_snap
                        .post(&lease_url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&serde_json::json!({
                            "uin": uin.trim(),
                            "lease_seconds": 60,
                            "reaction_v1": true,
                        }))
                        .send()
                        .await;
                    let Ok(resp) = lease_resp else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloOutboundRelayPollDone { had_task: false },
                        );
                        return;
                    };
                    if !resp.status().is_success() {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloOutboundRelayPollDone { had_task: false },
                        );
                        return;
                    }
                    let val = resp.json::<serde_json::Value>().await.unwrap_or_default();
                    let Some((mut relayed, attachments)) = parse_zalo_relay_leased_json(&val) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloOutboundRelayPollDone { had_task: false },
                        );
                        return;
                    };
                    if relayed.reaction.is_some() && relayed.uin == uin.trim() {
                        relayed.reaction_lease_started = Some(lease_started);
                    }
                    if relayed.uin.is_empty() {
                        relayed.uin = uin.trim().to_string();
                    }
                    let stage_dir = std::env::temp_dir()
                        .join(format!("citilap_zalo_relay_{}", std::process::id()));
                    let mut staged: Vec<PathBuf> = Vec::new();
                    let mut stage_failed = false;
                    if !attachments.is_empty() {
                        if std::fs::create_dir_all(&stage_dir).is_err() {
                            stage_failed = true;
                        } else {
                            let safe_tid: String = relayed
                                .task_id
                                .chars()
                                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                                .take(48)
                                .collect();
                            for (idx, att) in attachments.iter().enumerate() {
                                let rel = att.preferred_fetch_url().trim();
                                if !is_safe_bridge_media_relative_path(rel) {
                                    stage_failed = true;
                                    break;
                                }
                                let dl_url = format!("{safe_base}{rel}");
                                let dl_res = http_snap
                                    .get(&dl_url)
                                    .headers(auth_headers(&cfg_snap.api_token))
                                    .send()
                                    .await;
                                let Ok(dresp) = dl_res else {
                                    stage_failed = true;
                                    break;
                                };
                                if !dresp.status().is_success() {
                                    stage_failed = true;
                                    break;
                                }
                                let Ok(bytes) = dresp.bytes().await else {
                                    stage_failed = true;
                                    break;
                                };
                                if bytes.is_empty() || bytes.len() > 25 * 1024 * 1024 {
                                    stage_failed = true;
                                    break;
                                }
                                let raw_name = att.display_name();
                                let safe_name: String = raw_name
                                    .chars()
                                    .filter(|c| {
                                        c.is_ascii_alphanumeric()
                                            || *c == '.'
                                            || *c == '_'
                                            || *c == '-'
                                    })
                                    .take(64)
                                    .collect();
                                let fname = if safe_name.is_empty() {
                                    format!("att_{idx}.bin")
                                } else {
                                    safe_name
                                };
                                let dest = stage_dir.join(format!("{safe_tid}_{idx}_{fname}"));
                                if crate::data_dir::write_private_atomic(&dest, &bytes).is_err() {
                                    stage_failed = true;
                                    break;
                                }
                                staged.push(dest);
                            }
                        }
                    }
                    if stage_failed {
                        for p in staged {
                            let _ = std::fs::remove_file(p);
                        }
                        let _ = http_snap
                            .post(&complete_url)
                            .headers(auth_headers(&cfg_snap.api_token))
                            .json(&serde_json::json!({
                                "uin": relayed.uin,
                                "task_id": relayed.task_id,
                                "task_lease_generation": relayed.task_lease_generation,
                                "account_lock_generation": relayed.account_lock_generation,
                                "outcome": "FAILED",
                                "external_msg_id": "",
                                "error_message": "RELAY_ATTACHMENT_STAGE_FAILED",
                            }))
                            .send()
                            .await;
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ZaloOutboundRelayPollDone { had_task: false },
                        );
                        return;
                    }
                    relayed.staged_file_paths = staged;
                    emit_gen(
                        &evt_tx,
                        &ctx,
                        &guard,
                        req_gen,
                        DeskEvent::ZaloOutboundRelayLeased(relayed),
                    );
                });
            }
            DeskCmd::CompleteZaloOutboundRelay {
                reaction_ack,
                uin,
                task_id,
                task_lease_generation,
                account_lock_generation,
                outcome,
                external_msg_id,
                error_message,
                staged_file_paths,
            } => {
                for p in staged_file_paths {
                    let _ = std::fs::remove_file(p);
                }
                if cfg.api_token.trim().is_empty() || task_id.trim().is_empty() {
                    emit_ev(DeskEvent::ZaloOutboundRelayPollDone { had_task: false });
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    if let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) {
                        let complete_url = format!("{safe_base}/api/desk/v1/zalo/outbound-complete");
                        let _ = http_snap
                            .post(&complete_url)
                            .headers(auth_headers(&cfg_snap.api_token))
                            .json(&serde_json::json!({
                                "uin": uin.trim(),
                                "task_id": task_id.trim(),
                                "task_lease_generation": task_lease_generation,
                                "account_lock_generation": account_lock_generation,
                                "reaction_ack": reaction_ack,
                                "outcome": outcome,
                                "external_msg_id": external_msg_id,
                                "error_message": error_message,
                            }))
                            .send()
                            .await;
                    }
                    emit_gen(
                        &evt_tx,
                        &ctx,
                        &guard,
                        req_gen,
                        DeskEvent::ZaloOutboundRelayPollDone { had_task: true },
                    );
                });
            }
            DeskCmd::ClaimThread {
                conv_id,
                expected_handoff_version,
            } => {
                if cfg.api_token.trim().is_empty() || conv_id.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::ThreadClaimed {
                                conv_id,
                                ok: false,
                                conflict: false,
                                handoff_state: String::new(),
                                handoff_version: None,
                                assignment: None,
                                detail: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    let url = format!(
                        "{safe_base}/api/desk/v1/threads/{}/claim",
                        percent_encode_query_component(conv_id.trim())
                    );
                    let claim_body = match expected_handoff_version {
                        Some(v) => serde_json::json!({ "expected_handoff_version": v }),
                        None => serde_json::json!({}),
                    };
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&claim_body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            let val = resp.json::<serde_json::Value>().await.unwrap_or_default();
                            let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(true);
                            let handoff_state = val
                                .get("handoff_state")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let handoff_version =
                                val.get("handoff_version").and_then(|v| v.as_i64());
                            let assignment = val
                                .get("assignment")
                                .and_then(|v| serde_json::from_value(v.clone()).ok());
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ThreadClaimed {
                                    conv_id,
                                    ok,
                                    conflict: false,
                                    handoff_state,
                                    handoff_version,
                                    assignment,
                                    detail: String::new(),
                                },
                            );
                        }
                        Ok(resp) => {
                            let code = resp.status().as_u16();
                            if code == 401 {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::AuthDenied {
                                        status: 401,
                                        detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string(),
                                        revoked: true,
                                    },
                                );
                            }
                            let detail = if code == 409 {
                                "Hội thoại vừa được người khác tiếp quản hoặc thay đổi trạng thái. Đang tải lại...".to_string()
                            } else if code == 403 {
                                "Tài khoản không có quyền tiếp quản hội thoại này (HTTP 403).".to_string()
                            } else {
                                format!("Không thể tiếp nhận hội thoại (HTTP {code}).")
                            };
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ThreadClaimed {
                                    conv_id,
                                    ok: false,
                                    conflict: code == 409,
                                    handoff_state: String::new(),
                                    handoff_version: None,
                                    assignment: None,
                                    detail,
                                },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                180,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::ThreadClaimed {
                                    conv_id,
                                    ok: false,
                                    conflict: false,
                                    handoff_state: String::new(),
                                    handoff_version: None,
                                    assignment: None,
                                    detail: format!("Lỗi kết nối khi tiếp nhận hội thoại: {detail}"),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::SaveView { name, filters } => {
                if cfg.api_token.trim().is_empty() || name.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::Error(unsafe_bridge_url_vietnamese_error().to_string()),
                        );
                        return;
                    };
                    let url = format!("{safe_base}/api/desk/v1/saved-views");
                    let body = serde_json::json!({
                        "name": name.trim(),
                        "filters": filters,
                        "server_origin": safe_base,
                    });
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            let val = resp.json::<serde_json::Value>().await.unwrap_or_default();
                            let views: Vec<DeskSavedView> = val
                                .get("views")
                                .and_then(|v| serde_json::from_value(v.clone()).ok())
                                .unwrap_or_default();
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::SavedViewsLoaded { views },
                            );
                        }
                        Ok(resp) => {
                            let code = resp.status().as_u16();
                            if code == 401 {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::AuthDenied {
                                        status: code,
                                        detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string(),
                                        revoked: true,
                                    },
                                );
                            } else {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::Error(format!("Không thể lưu bộ lọc (HTTP {code}).")),
                                );
                            }
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                180,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::Error(format!("Lỗi kết nối khi lưu bộ lọc: {detail}")),
                            );
                        }
                    }
                });
            }
            DeskCmd::DeleteSavedView { view_id } => {
                if cfg.api_token.trim().is_empty() || view_id.trim().is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        return;
                    };
                    let url = format!(
                        "{safe_base}/api/desk/v1/saved-views/{}?server_origin={}",
                        percent_encode_query_component(view_id.trim()),
                        percent_encode_query_component(&safe_base)
                    );
                    match http_snap
                        .delete(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            let val = resp.json::<serde_json::Value>().await.unwrap_or_default();
                            let views: Vec<DeskSavedView> = val
                                .get("views")
                                .and_then(|v| serde_json::from_value(v.clone()).ok())
                                .unwrap_or_default();
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::SavedViewsLoaded { views },
                            );
                        }
                        Ok(resp) if resp.status().as_u16() == 401 => {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::AuthDenied {
                                    status: 401,
                                    detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string(),
                                    revoked: true,
                                },
                            );
                        }
                        _ => {}
                    }
                });
            }
            DeskCmd::BulkAssign {
                items,
                target_user_id,
                confirmed,
            } => {
                if cfg.api_token.trim().is_empty() || items.is_empty() {
                    continue;
                }
                let cfg_snap = cfg.clone();
                let http_snap = http.clone();
                let evt_tx = evt_tx.clone();
                let ctx = ctx.clone();
                let guard = config_gen.clone();
                tokio::spawn(async move {
                    if !guard.is_current(req_gen) {
                        return;
                    }
                    let Ok(safe_base) = validate_bridge_base_url(&cfg_snap.base_url) else {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &guard,
                            req_gen,
                            DeskEvent::BulkAssignFailed {
                                error: unsafe_bridge_url_vietnamese_error().to_string(),
                            },
                        );
                        return;
                    };
                    let url = format!("{safe_base}/api/desk/v1/threads/bulk-assign");
                    let body = serde_json::json!({
                        "items": items,
                        "target_user_id": target_user_id,
                        "confirmed": confirmed,
                    });
                    match http_snap
                        .post(&url)
                        .headers(auth_headers(&cfg_snap.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            match resp.json::<DeskBulkAssignResult>().await {
                                Ok(result) => {
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        req_gen,
                                        DeskEvent::BulkAssignDone { result },
                                    );
                                }
                                Err(e) => {
                                    let detail = sanitize_desk_error_with_token(
                                        &e.without_url().to_string(),
                                        &cfg_snap.api_token,
                                        180,
                                    );
                                    emit_gen(
                                        &evt_tx,
                                        &ctx,
                                        &guard,
                                        req_gen,
                                        DeskEvent::BulkAssignFailed {
                                            error: format!("Lỗi đọc kết quả giao hàng loạt: {detail}"),
                                        },
                                    );
                                }
                            }
                        }
                        Ok(resp) => {
                            let code = resp.status().as_u16();
                            if code == 401 {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &guard,
                                    req_gen,
                                    DeskEvent::AuthDenied {
                                        status: 401,
                                        detail: "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string(),
                                        revoked: true,
                                    },
                                );
                            }
                            let detail = if code == 403 {
                                "Không có quyền giao hội thoại hàng loạt (HTTP 403).".to_string()
                            } else {
                                format!("Giao hàng loạt không thành công (HTTP {code}).")
                            };
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::BulkAssignFailed { error: detail },
                            );
                        }
                        Err(e) => {
                            let detail = sanitize_desk_error_with_token(
                                &e.without_url().to_string(),
                                &cfg_snap.api_token,
                                180,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &guard,
                                req_gen,
                                DeskEvent::BulkAssignFailed {
                                    error: format!("Lỗi kết nối khi giao hàng loạt: {detail}"),
                                },
                            );
                        }
                    }
                });
            }
            DeskCmd::PushZaloEvents { uin, messages } => {
                if uin.trim().is_empty() || messages.is_empty() {
                    continue;
                }
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::ZaloEventsPushFailed {
                        uin,
                        messages,
                        retryable: false,
                        status_code: None,
                        error_code: Some("INVALID_URL".to_string()),
                    });
                    emit_ev(DeskEvent::Error(
                        unsafe_bridge_url_vietnamese_error().to_string(),
                    ));
                    continue;
                };
                if cfg.api_token.trim().is_empty() {
                    emit_ev(DeskEvent::ZaloEventsPushFailed {
                        uin,
                        messages,
                        retryable: true,
                        status_code: Some(401),
                        error_code: Some("AUTH_MISSING_TOKEN".to_string()),
                    });
                    continue;
                }
                let url = format!("{safe_base}/api/desk/v1/zalo/events");
                let clamped_all: Vec<DeskZaloPushMessage> =
                    messages.iter().map(clamp_zalo_push_message).collect();
                let chunks: Vec<&[DeskZaloPushMessage]> =
                    clamped_all.chunks(ZALO_PUSH_BATCH_SIZE).collect();
                for (idx, chunk) in chunks.iter().enumerate() {
                    if !config_gen.is_current(req_gen) {
                        break;
                    }
                    let corr_id = crate::zalo_push_queue::next_correlation_id();
                    let body = serde_json::json!({
                        "uin": uin.trim(),
                        "messages": chunk,
                    });
                    match http
                        .post(&url)
                        .headers(auth_headers(&cfg.api_token))
                        .json(&body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            let status = resp.status().as_u16();
                            let resp_text = match resp.text().await {
                                Ok(t) => t,
                                Err(_) => {
                                    let failed: Vec<DeskZaloPushMessage> = chunks[idx..]
                                        .iter()
                                        .flat_map(|c| c.iter().cloned())
                                        .collect();
                                    emit_ev(DeskEvent::ZaloEventsPushFailed {
                                        uin,
                                        messages: failed,
                                        retryable: true,
                                        status_code: Some(status),
                                        error_code: Some("HTTP_BODY_READ_ERROR".to_string()),
                                    });
                                    break;
                                }
                            };
                            let ack = parse_zalo_push_ack_response(&resp_text);
                            if !ack.ok {
                                let failed: Vec<DeskZaloPushMessage> = chunks[idx..]
                                    .iter()
                                    .flat_map(|c| c.iter().cloned())
                                    .collect();
                                emit_ev(DeskEvent::ZaloEventsPushFailed {
                                    uin,
                                    messages: failed,
                                    retryable: true,
                                    status_code: Some(status),
                                    error_code: Some("BRIDGE_ACK_FALSE".to_string()),
                                });
                                break;
                            }
                            emit_ev(DeskEvent::ZaloEventsPushed {
                                uin: uin.clone(),
                                count: chunk.len(),
                                acked_msg_ids: ack.acked_msg_ids,
                                rejected_items: ack.rejected_items,
                            });
                        }
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            let diag = crate::zalo_push_queue::sanitize_http_error_diagnostic(
                                status,
                                chunk.len(),
                                &corr_id,
                            );
                            eprintln!(
                                "[zalo-push] code={} status={} batch={} corr={}",
                                diag.code,
                                status,
                                diag.batch_size,
                                diag.correlation_id,
                            );
                            if diag.is_auth_error {
                                let failed: Vec<DeskZaloPushMessage> = chunks[idx..]
                                    .iter()
                                    .flat_map(|c| c.iter().cloned())
                                    .collect();
                                for ev in build_zalo_push_auth_error_events(
                                    uin,
                                    failed,
                                    status,
                                    diag.code,
                                ) {
                                    emit_ev(ev);
                                }
                                break;
                            }
                            let retryable = is_zalo_push_retryable_status(status);
                            if retryable {
                                let failed: Vec<DeskZaloPushMessage> = chunks[idx..]
                                    .iter()
                                    .flat_map(|c| c.iter().cloned())
                                    .collect();
                                emit_ev(DeskEvent::ZaloEventsPushFailed {
                                    uin,
                                    messages: failed,
                                    retryable: true,
                                    status_code: Some(status),
                                    error_code: Some(diag.code),
                                });
                                break;
                            }
                            emit_ev(DeskEvent::ZaloEventsPushFailed {
                                uin: uin.clone(),
                                messages: chunk.to_vec(),
                                retryable: false,
                                status_code: Some(status),
                                error_code: Some(diag.code),
                            });
                        }
                        Err(err) => {
                            let diag = crate::zalo_push_queue::sanitize_network_error_diagnostic(
                                &err,
                                chunk.len(),
                                &corr_id,
                            );
                            eprintln!(
                                "[zalo-push] code={} batch={} corr={}",
                                diag.code,
                                diag.batch_size,
                                diag.correlation_id,
                            );
                            let failed: Vec<DeskZaloPushMessage> = chunks[idx..]
                                .iter()
                                .flat_map(|c| c.iter().cloned())
                                .collect();
                            emit_ev(DeskEvent::ZaloEventsPushFailed {
                                uin,
                                messages: failed,
                                retryable: true,
                                status_code: diag.status_code,
                                error_code: Some(diag.code),
                            });
                            break;
                        }
                    }
                }
            }
            DeskCmd::CompareCatalog {
                request_seq,
                sku_a,
                sku_b,
                expected_price_a_vnd,
                expected_price_b_vnd,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SalesCompareLoaded {
                        request_seq,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/sales/compare");
                let body = build_sales_compare_body(
                    &sku_a,
                    &sku_b,
                    expected_price_a_vnd,
                    expected_price_b_vnd,
                );
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskSalesCompareResponse>(&txt).map_err(|_| {
                                DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc dữ liệu so sánh từ Bridge.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                }
                            })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi so sánh máy: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::SalesCompareLoaded { request_seq, result });
            }
            DeskCmd::CalculateInstallment {
                request_seq,
                sku,
                down_payment_pct,
                terms,
                expected_price_vnd,
                expected_item_version,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SalesInstallmentLoaded {
                        request_seq,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/sales/installment");
                let body = build_sales_installment_body(
                    &sku,
                    down_payment_pct,
                    &terms,
                    expected_price_vnd,
                    expected_item_version.as_deref(),
                );
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskSalesInstallmentResponse>(&txt).map_err(|_| {
                                DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc bảng tính trả góp từ Bridge.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                }
                            })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi tính trả góp: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::SalesInstallmentLoaded { request_seq, result });
            }
            DeskCmd::FetchSalesContext {
                conv_id,
                request_seq,
                principal_user_id,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::SalesContextLoaded {
                        conv_id,
                        request_seq,
                        principal_user_id,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/sales-context");
                let result = match http
                    .get(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskSalesContextResponse>(&txt)
                                .map(Box::new)
                                .map_err(|_| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc dữ liệu bán hàng từ Bridge.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi tải dữ liệu bán hàng: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::SalesContextLoaded {
                    conv_id,
                    request_seq,
                    principal_user_id,
                    result,
                });
            }
            DeskCmd::CreateOrderDraft {
                conv_id,
                request_seq,
                principal_user_id,
                req,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::OrderDraftMutated {
                        conv_id,
                        draft_id: String::new(),
                        request_seq,
                        principal_user_id,
                        action: "create".to_string(),
                        idempotent_replay: false,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/order-drafts");
                let body = build_create_order_draft_body(&req);
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskOrderDraftMutationWire>(&txt)
                                .ok()
                                .and_then(|w| w.draft)
                                .map(Box::new)
                                .ok_or_else(|| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc đơn nháp vừa tạo.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi tạo đơn nháp: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                let created_id = result.as_ref().map(|d| d.id.clone()).unwrap_or_default();
                emit_ev(DeskEvent::OrderDraftMutated {
                    conv_id,
                    draft_id: created_id,
                    request_seq,
                    principal_user_id,
                    action: "create".to_string(),
                    idempotent_replay: false,
                    result,
                });
            }
            DeskCmd::UpdateOrderDraft {
                conv_id,
                draft_id,
                request_seq,
                principal_user_id,
                req,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::OrderDraftMutated {
                        conv_id,
                        draft_id,
                        request_seq,
                        principal_user_id,
                        action: "update".to_string(),
                        idempotent_replay: false,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/order-drafts/{draft_id}");
                let body = build_update_order_draft_body(&req);
                let result = match http
                    .patch(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskOrderDraftMutationWire>(&txt)
                                .ok()
                                .and_then(|w| w.draft)
                                .map(Box::new)
                                .ok_or_else(|| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc đơn nháp sau cập nhật.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi cập nhật đơn nháp: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::OrderDraftMutated {
                    conv_id,
                    draft_id,
                    request_seq,
                    principal_user_id,
                    action: "update".to_string(),
                    idempotent_replay: false,
                    result,
                });
            }
            DeskCmd::ConfirmOrderDraft {
                conv_id,
                draft_id,
                request_seq,
                principal_user_id,
                req,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::OrderDraftMutated {
                        conv_id,
                        draft_id,
                        request_seq,
                        principal_user_id,
                        action: "confirm".to_string(),
                        idempotent_replay: false,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/order-drafts/{draft_id}/confirm");
                let body = build_confirm_order_draft_body(&req);
                let mut replayed = false;
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            match serde_json::from_str::<DeskOrderDraftMutationWire>(&txt) {
                                Ok(w) => {
                                    replayed = w.idempotent_replay;
                                    w.draft.map(Box::new).ok_or_else(|| DeskSalesErrorDetail {
                                        http_status: status,
                                        code: "PARSE_ERROR".to_string(),
                                        message: "Lỗi đọc đơn nháp sau xác nhận.".to_string(),
                                        ..DeskSalesErrorDetail::default()
                                    })
                                }
                                Err(_) => Err(DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc đơn nháp sau xác nhận.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                }),
                            }
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi xác nhận đơn nháp: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::OrderDraftMutated {
                    conv_id,
                    draft_id,
                    request_seq,
                    principal_user_id,
                    action: "confirm".to_string(),
                    idempotent_replay: replayed,
                    result,
                });
            }
            DeskCmd::CancelOrderDraft {
                conv_id,
                draft_id,
                request_seq,
                principal_user_id,
                expected_version,
                expected_account_id,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::OrderDraftMutated {
                        conv_id,
                        draft_id,
                        request_seq,
                        principal_user_id,
                        action: "cancel".to_string(),
                        idempotent_replay: false,
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/order-drafts/{draft_id}/cancel");
                let mut body = serde_json::json!({ "expected_version": expected_version });
                if let (Some(map), Some(acc)) = (
                    body.as_object_mut(),
                    expected_account_id.as_deref().filter(|s| !s.trim().is_empty()),
                ) {
                    map.insert("expected_account_id".to_string(), serde_json::json!(acc.trim()));
                }
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskOrderDraftMutationWire>(&txt)
                                .ok()
                                .and_then(|w| w.draft)
                                .map(Box::new)
                                .ok_or_else(|| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc đơn nháp sau khi hủy.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi hủy đơn nháp: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::OrderDraftMutated {
                    conv_id,
                    draft_id,
                    request_seq,
                    principal_user_id,
                    action: "cancel".to_string(),
                    idempotent_replay: false,
                    result,
                });
            }
            DeskCmd::CreateAppointment {
                conv_id,
                request_seq,
                principal_user_id,
                req,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::AppointmentMutated {
                        conv_id,
                        appointment_id: String::new(),
                        request_seq,
                        principal_user_id,
                        action: "create".to_string(),
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/appointments");
                let body = build_create_appointment_body(&req);
                let result = match http
                    .post(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskAppointmentMutationWire>(&txt)
                                .ok()
                                .and_then(|w| w.appointment)
                                .map(Box::new)
                                .ok_or_else(|| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc lịch hẹn vừa tạo.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi lưu lịch hẹn: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                let appt_id = result.as_ref().map(|a| a.id.clone()).unwrap_or_default();
                emit_ev(DeskEvent::AppointmentMutated {
                    conv_id,
                    appointment_id: appt_id,
                    request_seq,
                    principal_user_id,
                    action: "create".to_string(),
                    result,
                });
            }
            DeskCmd::UpdateAppointment {
                conv_id,
                appointment_id,
                request_seq,
                principal_user_id,
                expected_version,
                status: next_status,
                expected_account_id,
            } => {
                let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
                    emit_ev(DeskEvent::AppointmentMutated {
                        conv_id,
                        appointment_id,
                        request_seq,
                        principal_user_id,
                        action: "update".to_string(),
                        result: Err(DeskSalesErrorDetail {
                            http_status: 0,
                            code: "UNSAFE_URL".to_string(),
                            message: unsafe_bridge_url_vietnamese_error().to_string(),
                            ..DeskSalesErrorDetail::default()
                        }),
                    });
                    continue;
                };
                let url = format!("{safe_base}/api/desk/v1/threads/{conv_id}/appointments/{appointment_id}");
                let mut body = serde_json::json!({
                    "expected_version": expected_version,
                    "status": next_status.trim(),
                });
                if let (Some(map), Some(acc)) = (
                    body.as_object_mut(),
                    expected_account_id.as_deref().filter(|s| !s.trim().is_empty()),
                ) {
                    map.insert("expected_account_id".to_string(), serde_json::json!(acc.trim()));
                }
                let result = match http
                    .patch(&url)
                    .headers(auth_headers(&cfg.api_token))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let txt = resp.text().await.unwrap_or_default();
                        if (200..300).contains(&status) {
                            serde_json::from_str::<DeskAppointmentMutationWire>(&txt)
                                .ok()
                                .and_then(|w| w.appointment)
                                .map(Box::new)
                                .ok_or_else(|| DeskSalesErrorDetail {
                                    http_status: status,
                                    code: "PARSE_ERROR".to_string(),
                                    message: "Lỗi đọc lịch hẹn sau cập nhật.".to_string(),
                                    ..DeskSalesErrorDetail::default()
                                })
                        } else {
                            let err = parse_sales_error_detail(status, &txt, &cfg.api_token);
                            if status == 401 {
                                emit_ev(DeskEvent::AuthDenied {
                                    status,
                                    detail: err.message.clone(),
                                    revoked: true,
                                });
                            }
                            Err(err)
                        }
                    }
                    Err(e) => Err(DeskSalesErrorDetail {
                        http_status: 0,
                        code: "NETWORK_ERROR".to_string(),
                        message: format!(
                            "Lỗi mạng khi cập nhật lịch hẹn: {}",
                            sanitize_desk_error_with_token(&e.without_url().to_string(), &cfg.api_token, 200)
                        ),
                        ..DeskSalesErrorDetail::default()
                    }),
                };
                emit_ev(DeskEvent::AppointmentMutated {
                    conv_id,
                    appointment_id,
                    request_seq,
                    principal_user_id,
                    action: "update".to_string(),
                    result,
                });
            }
        }
    }
    media_gen.cancel();
    avatar_gen.cancel();
    drop(cfg_gen_tx);
    sse_handle.abort();
    let _ = sse_handle.await;
    let _ = forwarder.await;
}

async fn sse_watch_loop(
    cfg_lock: Arc<tokio::sync::RwLock<(BridgeConfig, u64)>>,
    last_cursor: Arc<AtomicI64>,
    config_gen: RequestGeneration,
    mut cfg_gen_rx: tokio::sync::watch::Receiver<u64>,
    evt_tx: Sender<DeskEventEnvelope>,
    ctx: egui::Context,
) {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(SSE_CONNECT_TIMEOUT_SECS))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let mut reported_connected: Option<bool> = None;
    let mut reported_bad_url_gen: Option<u64> = None;
    let mut fail_streak: u32 = 0;

    loop {
        let (cfg, sse_config_gen) = cfg_lock.read().await.clone();
        if !config_gen.is_current(sse_config_gen) {
            if cfg_gen_rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        let Ok(safe_base) = validate_bridge_base_url(&cfg.base_url) else {
            if reported_connected != Some(false) {
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::Connected(false),
                );
                reported_connected = Some(false);
            }
            emit_gen(
                &evt_tx,
                &ctx,
                &config_gen,
                sse_config_gen,
                DeskEvent::SseDisconnected,
            );
            if reported_bad_url_gen != Some(sse_config_gen) {
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::Error(unsafe_bridge_url_vietnamese_error().to_string()),
                );
                reported_bad_url_gen = Some(sse_config_gen);
            }
            fail_streak = 0;
            if cfg_gen_rx.changed().await.is_err() {
                break;
            }
            continue;
        };
        if cfg.api_token.trim().is_empty() {
            if reported_connected != Some(false) {
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::Connected(false),
                );
                reported_connected = Some(false);
            }
            emit_gen(
                &evt_tx,
                &ctx,
                &config_gen,
                sse_config_gen,
                DeskEvent::SseDisconnected,
            );
            fail_streak = 0;
            if cfg_gen_rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        let cur_raw = last_cursor.load(Ordering::Relaxed);
        let after_cursor = (cur_raw >= 0).then_some(cur_raw);
        let url = build_sse_stream_url(&safe_base, after_cursor);
        let headers = build_sse_headers(&cfg.api_token, after_cursor);
        let connect_res = tokio::select! {
            res = tokio::time::timeout(
                Duration::from_secs(SSE_CONNECT_TIMEOUT_SECS + 5),
                client.get(&url).headers(headers).send(),
            ) => Some(res),
            changed = cfg_gen_rx.changed() => {
                if reported_connected != Some(false) {
                    emit_gen(&evt_tx, &ctx, &config_gen, sse_config_gen, DeskEvent::Connected(false));
                    reported_connected = Some(false);
                }
                emit_gen(&evt_tx, &ctx, &config_gen, sse_config_gen, DeskEvent::SseDisconnected);
                if changed.is_err() {
                    break;
                }
                fail_streak = 0;
                None
            }
        };
        let Some(connect_res) = connect_res else {
            continue;
        };
        let resp = match connect_res {
            Ok(Ok(r)) if r.status().is_success() => r,
            Ok(Ok(r)) if matches!(r.status().as_u16(), 401 | 403) => {
                let code = r.status().as_u16();
                if reported_connected != Some(false) {
                    emit_gen(
                        &evt_tx,
                        &ctx,
                        &config_gen,
                        sse_config_gen,
                        DeskEvent::Connected(false),
                    );
                    reported_connected = Some(false);
                }
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::SseDisconnected,
                );
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::AuthDenied {
                        status: code,
                        detail: if code == 401 {
                            "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string()
                        } else {
                            "Tài khoản không có quyền nhận luồng sự kiện (HTTP 403).".to_string()
                        },
                        revoked: code == 401,
                    },
                );
                if cfg_gen_rx.changed().await.is_err() {
                    break;
                }
                fail_streak = 0;
                continue;
            }
            _ => {
                if reported_connected != Some(false) {
                    emit_gen(
                        &evt_tx,
                        &ctx,
                        &config_gen,
                        sse_config_gen,
                        DeskEvent::Connected(false),
                    );
                    reported_connected = Some(false);
                }
                emit_gen(
                    &evt_tx,
                    &ctx,
                    &config_gen,
                    sse_config_gen,
                    DeskEvent::SseDisconnected,
                );
                let delay = next_sse_retry_delay(fail_streak);
                fail_streak = fail_streak.saturating_add(1);
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    changed = cfg_gen_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        fail_streak = 0;
                    }
                }
                continue;
            }
        };
        if reported_connected != Some(true) {
            emit_gen(
                &evt_tx,
                &ctx,
                &config_gen,
                sse_config_gen,
                DeskEvent::Connected(true),
            );
            reported_connected = Some(true);
        }
        let mut resp = resp;
        let mut raw_buf: Vec<u8> = Vec::new();
        let mut config_changed = false;
        let connected_at = std::time::Instant::now();
        loop {
            let chunk_res = tokio::select! {
                res = tokio::time::timeout(Duration::from_secs(SSE_IDLE_TIMEOUT_SECS), resp.chunk()) => res,
                changed = cfg_gen_rx.changed() => {
                    if reported_connected != Some(false) {
                        emit_gen(&evt_tx, &ctx, &config_gen, sse_config_gen, DeskEvent::Connected(false));
                        reported_connected = Some(false);
                    }
                    emit_gen(&evt_tx, &ctx, &config_gen, sse_config_gen, DeskEvent::SseDisconnected);
                    if changed.is_err() {
                        return;
                    }
                    fail_streak = 0;
                    config_changed = true;
                    break;
                }
            };
            match chunk_res {
                Ok(Ok(Some(chunk))) => {
                    if raw_buf.len().saturating_add(chunk.len()) > MAX_SSE_BUFFER_BYTES {
                        raw_buf.clear();
                        if reported_connected != Some(false) {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::Connected(false),
                            );
                            reported_connected = Some(false);
                        }
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &config_gen,
                            sse_config_gen,
                            DeskEvent::SseDisconnected,
                        );
                        break;
                    }
                    raw_buf.extend_from_slice(&chunk);
                    for frame in parse_sse_frames_bytes(&mut raw_buf) {

                        if frame.event_type == "auth_revoked" {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::Connected(false),
                            );
                            reported_connected = Some(false);
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::SseDisconnected,
                            );
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::AuthDenied {
                                    status: 401,
                                    detail: "Phiên đăng nhập đã bị thu hồi từ máy chủ. Đã xóa bộ nhớ đệm cục bộ.".to_string(),
                                    revoked: true,
                                },
                            );
                            config_changed = true;
                            break;
                        }
                        let frame_seq = frame.seq.or(frame.id);
                        if frame.event_type == "connected" || frame.event_type == "resync" {
                            let is_durable = frame.latest_cursor.is_some()
                                || frame.cursor.is_some()
                                || frame.resync_reason.is_some();
                            if is_durable {
                                let latest_cur = frame
                                    .latest_cursor
                                    .or(frame.cursor)
                                    .or(frame.seq)
                                    .or(frame.id)
                                    .unwrap_or(0)
                                    .max(0);
                                let is_resync =
                                    frame.resync_required || frame.event_type == "resync";
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &config_gen,
                                    sse_config_gen,
                                    DeskEvent::SseSyncConnected {
                                        latest_cursor: latest_cur,
                                        next_cursor: frame.next_cursor,
                                        replay_count: frame.replay_count,
                                        has_more: frame.has_more,
                                        resync_required: is_resync,
                                        resync_reason: frame.resync_reason,
                                    },
                                );
                            } else {
                                emit_gen(
                                    &evt_tx,
                                    &ctx,
                                    &config_gen,
                                    sse_config_gen,
                                    DeskEvent::SseConnected {
                                        seq: frame_seq,
                                        resync: frame.event_type == "resync",
                                    },
                                );
                            }
                        } else if let Some(ev) = frame.sync_event {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::SseSyncEvent(ev),
                            );
                        } else {
                            emit_gen(
                                &evt_tx,
                                &ctx,
                                &config_gen,
                                sse_config_gen,
                                DeskEvent::RealtimeBump {
                                    conv_id: frame.conv_id,
                                    seq: frame_seq,
                                    from_sse: true,
                                },
                            );
                        }
                    }
                }
                Ok(Ok(None)) | Ok(Err(_)) | Err(_) => {
                    if reported_connected != Some(false) {
                        emit_gen(
                            &evt_tx,
                            &ctx,
                            &config_gen,
                            sse_config_gen,
                            DeskEvent::Connected(false),
                        );
                        reported_connected = Some(false);
                    }
                    emit_gen(
                        &evt_tx,
                        &ctx,
                        &config_gen,
                        sse_config_gen,
                        DeskEvent::SseDisconnected,
                    );
                    break;
                }
            }
        }
        if config_changed {
            continue;
        }
        if connected_at.elapsed() >= Duration::from_secs(30) {
            fail_streak = 0;
        }
        let delay = next_sse_retry_delay(fail_streak);
        fail_streak = fail_streak.saturating_add(1);
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            changed = cfg_gen_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                fail_streak = 0;
            }
        }
    }
}

impl DeskCustomer360 {
    pub fn order_history(&self, conv: &DeskThread, linked: bool) -> Vec<&DeskCustomer360LinkedOrder> {
        if self.conversation_id != conv.id || conv.id.is_empty() || conv.account_id.is_empty() || conv.channel_type.is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<_> = self.linked_orders.iter().filter(|row| {
            if row.conversation_id == conv.id {
                !linked && row.account_id == conv.account_id && row.channel_type == conv.channel_type
            } else {
                linked && !row.conversation_id.is_empty() && !row.account_id.is_empty()
                    && !row.channel_type.is_empty() && self.linked_conversations.iter().any(|peer| {
                        peer.conversation_id == row.conversation_id && peer.account_id == row.account_id
                            && peer.channel_type == row.channel_type
                    })
            }
        }).collect();
        rows.sort_by_key(|row| std::cmp::Reverse(if row.kind == "ORDER_CODE" {
            None
        } else {
            chrono::DateTime::parse_from_rfc3339(&row.updated_at).ok()
        }));
        rows
    }
}
