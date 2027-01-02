//! Local HTTP REST API, Model Context Protocol (MCP) JSON-RPC 2.0 server, and Auto-Reply rules (#35).
//!
//! Enables third-party tools, automation scripts, and AI agents (Claude Desktop, Cursor, MCP clients)
//! to query threads/messages, search local history, send or schedule messages, configure auto-reply
//! rules, and export/sync conversation data over `127.0.0.1` or `stdio`.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use crate::background_accounts::{ManagedState, ManagedStatusContext};
use crate::chat;
use crate::scheduler;
use crate::session::Session;
use crate::store::{self, MessageStore};

pub const AUTOREPLY_FILE: &str = "autoreply_rules.json";
pub const DEFAULT_API_PORT: u16 = 17890;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutoReplyRule {
    pub id: String,
    pub keyword: String,
    /// `"contains"` (default), `"exact"`, or `"prefix"`.
    #[serde(default = "default_match_mode")]
    pub match_mode: String,
    pub reply_text: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional filter: `"all"`, `"direct"`, or `"group"`.
    #[serde(default = "default_scope")]
    pub scope: String,
}

fn default_match_mode() -> String {
    "contains".into()
}

fn default_true() -> bool {
    true
}

fn default_scope() -> String {
    "all".into()
}

pub fn load_autoreply_rules() -> Vec<AutoReplyRule> {
    std::fs::read_to_string(AUTOREPLY_FILE)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<AutoReplyRule>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_autoreply_rules(rules: &[AutoReplyRule]) -> Result<()> {
    let text = serde_json::to_string_pretty(rules)?;
    crate::data_dir::write_private_atomic(std::path::Path::new(AUTOREPLY_FILE), text.as_bytes())?;
    Ok(())
}

/// Match an incoming message against active auto-reply rules.
pub fn match_autoreply_rule(
    rules: &[AutoReplyRule],
    incoming_text: &str,
    is_group: bool,
) -> Option<AutoReplyRule> {
    let msg_lower = incoming_text.trim().to_lowercase();
    if msg_lower.is_empty() {
        return None;
    }
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let kw = rule.keyword.trim().to_lowercase();
        if kw.is_empty() || rule.reply_text.trim().is_empty() {
            continue;
        }
        match rule.scope.as_str() {
            "direct" if is_group => continue,
            "group" if !is_group => continue,
            _ => {}
        }
        let matched = match rule.match_mode.as_str() {
            "exact" => msg_lower == kw,
            "prefix" => msg_lower.starts_with(&kw),
            _ => msg_lower.contains(&kw),
        };
        if matched {
            return Some(rule.clone());
        }
    }
    None
}

async fn session_account(session: &Arc<Mutex<Session>>) -> String {
    session
        .lock()
        .await
        .login
        .as_ref()
        .map(|login| login.uin.clone())
        .unwrap_or_default()
}

const PROFILE_ACCESS_ERROR: &str = "Hồ sơ dữ liệu thuộc tài khoản khác hoặc chưa đăng nhập";
const PROFILE_ACCESS_RPC_CODE: i64 = -32000;

#[derive(Debug)]
struct ProfileAccessDenied;

impl std::fmt::Display for ProfileAccessDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(PROFILE_ACCESS_ERROR)
    }
}

impl std::error::Error for ProfileAccessDenied {}

fn check_configured_history_owner(conn: &Connection, uin: &str) -> Result<()> {
    let has_owner_table: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'profile_owner')",
        [],
        |row| row.get(0),
    )?;
    if has_owner_table {
        let owner: Option<String> = conn
            .query_row(
                "SELECT account_id FROM profile_owner WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if owner
            .as_deref()
            .is_some_and(|owner| uin.is_empty() || owner != uin)
        {
            return Err(ProfileAccessDenied.into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum HistoryAccess {
    ReadMessages,
    ReadScheduled,
    WriteMessages,
    WriteScheduled,
}

async fn with_history<T: Send + 'static>(
    uin: String,
    configured_db: &str,
    access: HistoryAccess,
    operation: impl FnOnce(&mut MessageStore, &str) -> Result<T> + Send + 'static,
) -> Result<Option<T>> {
    if configured_db.is_empty() && uin.is_empty() {
        return Ok(None);
    }
    let configured_db = configured_db.to_owned();
    tokio::task::spawn_blocking(move || {
        let configured = !configured_db.is_empty();
        let path = if configured {
            configured_db
        } else {
            store::db_path_for_account(&uin)
        };
        let mut store = MessageStore::open_no_migrate_checked(&path, |conn| {
            if configured {
                let tx = conn.unchecked_transaction()?;
                check_configured_history_owner(&tx, &uin)?;
                tx.commit()?;
            }
            Ok(())
        })?;
        if matches!(
            access,
            HistoryAccess::ReadMessages | HistoryAccess::WriteMessages
        ) {
            store.ensure_schema()?;
        }
        // The owned connection rolls back on error before it leaves this closure.
        store.conn.execute_batch(match access {
            HistoryAccess::WriteMessages | HistoryAccess::WriteScheduled => "BEGIN IMMEDIATE",
            HistoryAccess::ReadMessages | HistoryAccess::ReadScheduled => "BEGIN DEFERRED",
        })?;
        // Bind the authorization decision to the same SQLite snapshot as the operation.
        if configured {
            check_configured_history_owner(&store.conn, &uin)?;
        }
        if matches!(access, HistoryAccess::WriteScheduled) {
            scheduler::init_scheduler_schema(&store.conn)?;
        }
        let result = operation(&mut store, &uin)?;
        store.conn.execute_batch("COMMIT")?;
        Ok(Some(result))
    })
    .await?
}

fn history_api_error(error: anyhow::Error, operation_status: u16) -> (u16, Value) {
    if error.is::<ProfileAccessDenied>() {
        (403, json!({ "error": PROFILE_ACCESS_ERROR }))
    } else {
        (operation_status, json!({ "error": error.to_string() }))
    }
}

fn history_rpc_denial(id: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": PROFILE_ACCESS_RPC_CODE, "message": PROFILE_ACCESS_ERROR }
    })
}

fn load_account_threads(uin: &str, store: &MessageStore, max_msgs: usize) -> Vec<chat::Thread> {
    let mut threads = if !uin.is_empty() {
        chat::load_threads_cache_for(uin)
    } else {
        chat::load_threads_cache()
    };
    let _ = store.hydrate_threads(&mut threads, max_msgs);
    threads
}

fn effective_managed_state(session: &Session, ctx: &ManagedStatusContext) -> ManagedState {
    if !crate::account_manager::is_safe_uin(ctx.expected_uin()) {
        return ManagedState::WrongUin;
    }
    let Some(login) = session.login.as_ref() else {
        return ManagedState::NeedsQr;
    };
    if login.uin != ctx.expected_uin() {
        return ManagedState::WrongUin;
    }
    if !crate::background_accounts::should_listen(session) {
        return ManagedState::NeedsQr;
    }
    ctx.state()
}

async fn check_managed_access(
    session: &Arc<Mutex<Session>>,
    managed: Option<&ManagedStatusContext>,
) -> Option<(u16, Value)> {
    let ctx = managed?;
    let eff = {
        let guard = session.lock().await;
        effective_managed_state(&guard, ctx)
    };
    if matches!(eff, ManagedState::WrongUin | ManagedState::NeedsQr) {
        Some((403, json!({ "error": PROFILE_ACCESS_ERROR })))
    } else {
        None
    }
}

/// Handle a single MCP JSON-RPC 2.0 request object and return the JSON-RPC response (`None` for notifications).
pub async fn handle_mcp_request(
    session: &Arc<Mutex<Session>>,
    req: &Value,
    db_path: &str,
) -> Option<Value> {
    handle_mcp_request_bound_managed(session, req, db_path, &None, None).await
}

/// Bound variant: `bound = Some(thread_id)` locks thread-scoped tools to one thread.
pub async fn handle_mcp_request_bound(
    session: &Arc<Mutex<Session>>,
    req: &Value,
    db_path: &str,
    bound: &BoundThread,
) -> Option<Value> {
    handle_mcp_request_bound_managed(session, req, db_path, bound, None).await
}

async fn handle_mcp_request_bound_managed(
    session: &Arc<Mutex<Session>>,
    req: &Value,
    db_path: &str,
    bound: &BoundThread,
    managed: Option<&ManagedStatusContext>,
) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // JSON-RPC notifications have no `id`
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let req_id = id.unwrap_or(Value::Null);

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": {
                    "name": "ctdozlite-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "listChanged": false }
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "resources": [
                    {
                        "uri": "zalo://threads",
                        "name": "Danh sách hội thoại Zalo",
                        "mimeType": "application/json",
                        "description": "Danh sách tất cả cuộc trò chuyện cá nhân, nhóm và Cloud của tôi"
                    },
                    {
                        "uri": "zalo://scheduled",
                        "name": "Danh sách tin nhắn hẹn giờ",
                        "mimeType": "application/json",
                        "description": "Các tin nhắn đang chờ phát theo lịch hẹn"
                    },
                    {
                        "uri": "zalo://autoreply",
                        "name": "Quy tắc trả lời tự động",
                        "mimeType": "application/json",
                        "description": "Cấu hình từ khóa tự động trả lời tin nhắn"
                    }
                ]
            }
        })),
        "resources/read" => {
            if check_managed_access(session, managed).await.is_some() {
                return Some(history_rpc_denial(req_id));
            }
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            let content = match uri {
                "zalo://threads" | "zalo://scheduled" => {
                    let threads = uri == "zalo://threads";
                    let access = if threads {
                        HistoryAccess::ReadMessages
                    } else {
                        HistoryAccess::ReadScheduled
                    };
                    let bound_tid = bound.clone();
                    let managed_ctx = managed.cloned();
                    match with_history(
                        session_account(session).await,
                        db_path,
                        access,
                        move |store, uin| {
                            if threads {
                                let mut list = load_account_threads(uin, store, 20);
                                if let Some(tid) = bound_tid.as_deref() {
                                    list.retain(|t| t.id == tid);
                                }
                                if let Some(ctx) = managed_ctx.as_ref() {
                                    for t in &mut list {
                                        ctx.enrich_group(uin, t);
                                    }
                                }
                                Ok(serde_json::to_string_pretty(&list)?)
                            } else {
                                let scheduled = scheduler::list_pending_scheduled_on(
                                    &store.conn,
                                    bound_tid.as_deref(),
                                )?;
                                Ok(serde_json::to_string_pretty(&scheduled)?)
                            }
                        },
                    )
                    .await
                    {
                        Err(error) if error.is::<ProfileAccessDenied>() => {
                            return Some(history_rpc_denial(req_id));
                        }
                        Ok(Some(content)) => content,
                        _ => "[]".into(),
                    }
                }
                "zalo://autoreply" => {
                    if let Some(tid) = bound {
                        return Some(json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "error": {
                                "code": -32000,
                                "message": format!("Resource zalo://autoreply is blocked for thread-bound MCP session ({tid})")
                            }
                        }));
                    }
                    let rules = load_autoreply_rules();
                    serde_json::to_string_pretty(&rules).unwrap_or_else(|_| "[]".into())
                }
                _ => json!({ "error": format!("Unknown resource URI: {uri}") }).to_string(),
            };
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": content
                    }]
                }
            }))
        }
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": [
                    {
                        "name": "zalo_status",
                        "description": "Kiểm tra trạng thái phiên đăng nhập ctdozlite và thống kê dữ liệu cục bộ",
                        "inputSchema": {
                            "type": "object",
                            "properties": {}
                        }
                    },
                    {
                        "name": "zalo_list_threads",
                        "description": "Liệt kê danh sách hội thoại (cá nhân, nhóm, Cloud của tôi)",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "limit": { "type": "integer", "description": "Số hội thoại tối đa (mặc định 50)" }
                            }
                        }
                    },
                    {
                        "name": "zalo_get_messages",
                        "description": "Đọc lịch sử tin nhắn của một hội thoại từ cơ sở dữ liệu cục bộ",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "thread_id": { "type": "string", "description": "ID hội thoại hoặc nhóm" },
                                "limit": { "type": "integer", "description": "Số tin nhắn gần nhất (mặc định 50)" }
                            },
                            "required": ["thread_id"]
                        }
                    },
                    {
                        "name": "zalo_search_messages",
                        "description": "Tìm kiếm tin nhắn theo từ khóa trên toàn bộ lịch sử lưu trữ",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "query": { "type": "string", "description": "Từ khóa cần tìm" },
                                "limit": { "type": "integer", "description": "Số kết quả tối đa (mặc định 50)" }
                            },
                            "required": ["query"]
                        }
                    },
                    {
                        "name": "zalo_send_message",
                        "description": "Gửi tin nhắn văn bản tới người dùng hoặc nhóm Zalo",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "to_id": { "type": "string", "description": "ID người nhận hoặc nhóm" },
                                "text": { "type": "string", "description": "Nội dung tin nhắn" },
                                "is_group": { "type": "boolean", "description": "true nếu gửi vào nhóm" }
                            },
                            "required": ["to_id", "text"]
                        }
                    },
                    {
                        "name": "zalo_schedule_message",
                        "description": "Hẹn giờ gửi tin nhắn vào một thời điểm trong tương lai",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "to_id": { "type": "string", "description": "ID người nhận hoặc nhóm" },
                                "thread_name": { "type": "string", "description": "Tên hiển thị của hội thoại" },
                                "text": { "type": "string", "description": "Nội dung tin nhắn" },
                                "when": { "type": "string", "description": "Thời điểm phát tin: +15m, +2h, HH:MM, hoặc YYYY-MM-DD HH:MM" },
                                "is_group": { "type": "boolean", "description": "true nếu gửi vào nhóm" }
                            },
                            "required": ["to_id", "text", "when"]
                        }
                    },
                    {
                        "name": "zalo_list_scheduled",
                        "description": "Liệt kê các tin nhắn hẹn giờ chưa gửi (lọc theo hội thoại nếu có)",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "thread_id": { "type": "string", "description": "ID hội thoại cần lọc (tùy chọn)" }
                            }
                        }
                    },
                    {
                        "name": "zalo_cancel_scheduled",
                        "description": "Hủy một tin nhắn hẹn giờ chưa gửi theo ID",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "integer", "description": "ID tin nhắn hẹn giờ (lấy từ zalo_list_scheduled)" }
                            },
                            "required": ["id"]
                        }
                    },
                    {
                        "name": "zalo_list_unread",
                        "description": "Liệt kê hội thoại có tin nhắn chưa đọc (theo mốc đã đọc lưu cục bộ)",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "limit": { "type": "integer", "description": "Số hội thoại tối đa (mặc định 50)" }
                            }
                        }
                    },
                    {
                        "name": "zalo_mark_read",
                        "description": "Đánh dấu đã đọc một hội thoại (gửi xác nhận đã xem lên Zalo và lưu mốc đã đọc)",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "thread_id": { "type": "string", "description": "ID hội thoại hoặc nhóm" },
                                "msg_id": { "type": "string", "description": "ID tin cuối đã đọc (mặc định: tin mới nhất đã lưu)" },
                                "is_group": { "type": "boolean", "description": "true nếu là nhóm (mặc định: tra trong lịch sử)" }
                            },
                            "required": ["thread_id"]
                        }
                    },
                    {
                        "name": "zalo_send_file",
                        "description": "Gửi ảnh/video/tệp từ máy tới người dùng hoặc nhóm. Chỉ cho phép tệp nằm trong thư mục khai báo ở CTDOZLITE_MCP_FILE_ROOTS",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "to_id": { "type": "string", "description": "ID người nhận hoặc nhóm" },
                                "file_path": { "type": "string", "description": "Đường dẫn tuyệt đối tới tệp, ví dụ C:\\Users\\ban\\Documents\\baocao.pdf" },
                                "caption": { "type": "string", "description": "Chú thích kèm theo (tùy chọn)" },
                                "is_group": { "type": "boolean", "description": "true nếu gửi vào nhóm" }
                            },
                            "required": ["to_id", "file_path"]
                        }
                    },
                    {
                        "name": "zalo_privacy",
                        "description": "Xem hoặc bật/tắt quyền LLM đọc ảnh/file của 1 thread (mặc định TẮT)",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "action": { "type": "string", "description": "'status', 'on', hoặc 'off'" },
                                "thread_id": { "type": "string", "description": "ID hội thoại" }
                            },
                            "required": ["action", "thread_id"]
                        }
                    },
                    {
                        "name": "zalo_configure_autoreply",
                        "description": "Xem hoặc thêm quy tắc tự động trả lời tin nhắn theo từ khóa",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "action": { "type": "string", "description": "'list', 'add', hoặc 'clear'" },
                                "keyword": { "type": "string", "description": "Từ khóa kích hoạt (khi action='add')" },
                                "reply_text": { "type": "string", "description": "Nội dung tự động trả lời (khi action='add')" },
                                "match_mode": { "type": "string", "description": "'contains', 'exact', hoặc 'prefix'" }
                            },
                            "required": ["action"]
                        }
                    }
                ]
            }
        })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let (status, payload) =
                execute_tool_call_managed(session, name, &args, db_path, bound, managed).await;
            if status == 403 {
                return Some(history_rpc_denial(req_id));
            }
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "isError": status != 200,
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string())
                    }]
                }
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

/// Environment variable listing the folders `zalo_send_file` may read from, separated like
/// `PATH` (`;` on Windows, `:` elsewhere). Unset or empty disables the tool.
pub const MCP_FILE_ROOTS_ENV: &str = "CTDOZLITE_MCP_FILE_ROOTS";

/// Largest file `zalo_send_file` accepts (100 MiB); the upload path buffers the whole file.
pub const MAX_MCP_SEND_FILE_BYTES: u64 = 100 * 1024 * 1024;

/// Folders configured in [`MCP_FILE_ROOTS_ENV`].
pub fn mcp_file_roots_from_env() -> Vec<std::path::PathBuf> {
    std::env::var_os(MCP_FILE_ROOTS_ENV)
        .map(|raw| {
            std::env::split_paths(&raw)
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// File names an agent must never upload even inside an allowed root (session keys, history
/// databases, cookies, private keys, app settings and logs).
fn is_sensitive_file_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("session.json")
        || lower.starts_with("app_settings")
        || lower.contains("cookie")
        || lower.contains("session_vault")
        || [".db", ".db-wal", ".db-shm", ".db-journal", ".sqlite", ".sqlite3", ".pem", ".key", ".pfx", ".p12", ".log"]
            .iter()
            .any(|ext| lower.ends_with(ext))
}

/// Validate a `zalo_send_file` path against the allowed roots and return its canonical form.
///
/// The path must be absolute, name an existing regular file (no Windows alternate data stream,
/// i.e. no `:` in the file name), resolve (after following links) inside one of `roots`, not be a
/// sensitive file, not exceed [`MAX_MCP_SEND_FILE_BYTES`], and not sit inside the app data
/// directory unless the matching root is itself a sub-folder of it.
///
/// # Errors
/// Returns a Vietnamese, user-facing reason when the file is rejected.
pub fn resolve_mcp_send_file(
    raw: &str,
    roots: &[std::path::PathBuf],
    data_dir: Option<&std::path::Path>,
) -> std::result::Result<std::path::PathBuf, String> {
    if roots.is_empty() {
        return Err(format!(
            "Chức năng gửi tệp qua MCP đang tắt: đặt biến môi trường {MCP_FILE_ROOTS_ENV} là thư mục được phép gửi"
        ));
    }
    let trimmed = raw.trim().trim_matches('"');
    let requested = std::path::Path::new(trimmed);
    if trimmed.is_empty() || !requested.is_absolute() {
        return Err("Đường dẫn tệp phải là đường dẫn tuyệt đối".into());
    }
    let name = requested
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.is_empty() || name.contains(':') {
        return Err("Tên tệp không hợp lệ".into());
    }
    let canonical = std::fs::canonicalize(requested)
        .map_err(|_| "Không tìm thấy tệp cần gửi".to_string())?;
    let meta = std::fs::metadata(&canonical).map_err(|_| "Không đọc được tệp cần gửi".to_string())?;
    if !meta.is_file() {
        return Err("Đường dẫn không phải là tệp".into());
    }
    let canonical_name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_sensitive_file_name(&name) || is_sensitive_file_name(&canonical_name) {
        return Err("Không được phép gửi tệp nhạy cảm (phiên đăng nhập, cơ sở dữ liệu, cookie, khóa, nhật ký)".into());
    }
    if meta.len() == 0 {
        return Err("Tệp rỗng (0 byte)".into());
    }
    if meta.len() > MAX_MCP_SEND_FILE_BYTES {
        return Err("Tệp vượt giới hạn 100 MB cho gửi qua MCP".into());
    }
    let data_dir = data_dir.and_then(|d| std::fs::canonicalize(d).ok());
    let allowed = roots
        .iter()
        .filter_map(|root| std::fs::canonicalize(root).ok())
        .any(|root| {
            if !canonical.starts_with(&root) {
                return false;
            }
            match data_dir.as_deref() {
                Some(data) if canonical.starts_with(data) => {
                    root.starts_with(data) && root.as_path() != data
                }
                _ => true,
            }
        });
    if !allowed {
        return Err(format!(
            "Tệp nằm ngoài thư mục được phép gửi ({MCP_FILE_ROOTS_ENV})"
        ));
    }
    Ok(canonical)
}

/// Bound thread scope for a per-thread agent session (`--mcp --thread <id>`).
/// `None` = global mode (legacy behaviour, all threads allowed).
pub type BoundThread = Option<String>;

/// Reject a tool call that targets a thread outside the bound scope.
fn check_thread_bound(bound: &BoundThread, tool: &str, got: Option<&str>) -> Option<(u16, Value)> {
    match (bound, got) {
        (Some(want), Some(got)) if got != want => Some((
            400,
            json!({ "error": format!("wrong_thread: tool '{tool}' locked to thread '{want}'") }),
        )),
        (Some(want), None) => Some((
            400,
            json!({ "error": format!("wrong_thread: tool '{tool}' requires thread '{want}'") }),
        )),
        _ => None,
    }
}

async fn execute_tool_call_managed(
    session: &Arc<Mutex<Session>>,
    name: &str,
    args: &Value,
    db_path: &str,
    bound: &BoundThread,
    managed: Option<&ManagedStatusContext>,
) -> (u16, Value) {
    if name != "zalo_status" {
        if let Some(denied) = check_managed_access(session, managed).await {
            return denied;
        }
    }
    match name {
        "zalo_status" => {
            let (logged_in, uin, display_name, managed_verdict) = {
                let s = session.lock().await;
                let logged_in = s.login.is_some() && s.zpw_sek.is_some();
                let uin = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
                let display_name = s
                    .login
                    .as_ref()
                    .map(|l| l.display_name.clone())
                    .unwrap_or_default();
                let managed_verdict = managed.map(|ctx| effective_managed_state(&s, ctx));
                (logged_in, uin, display_name, managed_verdict)
            };
            if let Some(state) = managed_verdict {
                if matches!(state, ManagedState::WrongUin | ManagedState::NeedsQr) {
                    let reported_logged_in = if state == ManagedState::NeedsQr {
                        false
                    } else {
                        logged_in
                    };
                    return (
                        200,
                        json!({
                            "ok": true,
                            "app": "ctdozlite",
                            "version": env!("CARGO_PKG_VERSION"),
                            "logged_in": reported_logged_in,
                            "uin": uin,
                            "display_name": display_name,
                            "threads_in_db": 0,
                            "pending_scheduled": 0,
                            "managed_mode": true,
                            "managed_state": state.as_str(),
                            "listener_active": false,
                        }),
                    );
                }
            }
            let counts = with_history(
                uin.clone(),
                db_path,
                HistoryAccess::ReadMessages,
                |store, _| {
                    let threads = store.all_threads().map_or(0, |v| v.len());
                    let scheduled = scheduler::list_pending_scheduled_on(&store.conn, None)
                        .map_or(0, |v| v.len());
                    Ok((threads, scheduled))
                },
            )
            .await;
            let (thread_count, scheduled_count) = match counts {
                Err(error) if error.is::<ProfileAccessDenied>() => {
                    if let Some(ctx) = managed {
                        ctx.set_state(ManagedState::WrongUin);
                        return (
                            200,
                            json!({
                                "ok": true,
                                "app": "ctdozlite",
                                "version": env!("CARGO_PKG_VERSION"),
                                "logged_in": logged_in,
                                "uin": uin,
                                "display_name": display_name,
                                "threads_in_db": 0,
                                "pending_scheduled": 0,
                                "managed_mode": true,
                                "managed_state": ManagedState::WrongUin.as_str(),
                                "listener_active": false,
                            }),
                        );
                    }
                    return history_api_error(error, 400);
                }
                _ => counts.ok().flatten().unwrap_or_default(),
            };
            let mut payload = json!({
                "ok": true,
                "app": "ctdozlite",
                "version": env!("CARGO_PKG_VERSION"),
                "logged_in": logged_in,
                "uin": uin,
                "display_name": display_name,
                "threads_in_db": thread_count,
                "pending_scheduled": scheduled_count,
            });
            if let Some(state) = managed_verdict {
                payload["managed_mode"] = json!(true);
                payload["managed_state"] = json!(state.as_str());
                payload["listener_active"] = json!(state == ManagedState::Connected);
            }
            (200, payload)
        }
        "zalo_list_threads" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(500) as usize;
            let owner = session_account(session).await;
            if let Some(ctx) = managed {
                if owner != ctx.expected_uin() {
                    return (403, json!({ "error": PROFILE_ACCESS_ERROR }));
                }
            }
            let result = with_history(
                owner.clone(),
                db_path,
                HistoryAccess::ReadMessages,
                |store, uin| Ok(load_account_threads(uin, store, 5)),
            )
            .await;
            let threads = match result {
                Err(error) if error.is::<ProfileAccessDenied>() => {
                    return history_api_error(error, 400)
                }
                _ => result.ok().flatten().unwrap_or_default(),
            };
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let mut threads = threads;
            threads.retain(|t| bound.as_deref().is_none_or(|tid| t.id == tid));
            let total = threads.len();
            let items: Vec<Value> = threads
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|mut t| {
                    if let Some(ctx) = managed {
                        ctx.enrich_group(&owner, &mut t);
                    }
                    json!({
                        "id": t.id,
                        "name": t.name,
                        "is_group": t.is_group,
                        "member_count": t.presentation.member_count.filter(|n| t.is_group && *n > 0 && *n <= i32::MAX as u64),
                        "group_avatar": crate::citilap_bridge::group_avatar_for_push(t.is_group, t.avatar.as_deref()),
                        "preview": t.preview,
                        "time": t.time,
                        "message_count": t.messages.len(),
                    })
                })
                .collect();
            (200, json!({ "threads": items, "offset": offset, "total": total }))
        }
        "zalo_get_messages" => {
            if let Some(reject) = check_thread_bound(bound, "zalo_get_messages", args.get("thread_id").and_then(Value::as_str)) {
                return reject;
            }
            let Some(tid) = args.get("thread_id").and_then(Value::as_str) else {
                return (
                    400,
                    json!({ "error": "Missing required argument: thread_id" }),
                );
            };
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(500) as usize;
            let thread_id = tid.to_owned();
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadMessages,
                move |store, _| store.messages_for(&thread_id, limit),
            )
            .await
            {
                Ok(msgs) => (
                    200,
                    json!({ "thread_id": tid, "messages": msgs.unwrap_or_default() }),
                ),
                Err(error) => history_api_error(error, 400),
            }
        }
        "zalo_search_messages" => {
            if bound.is_some() {
                return (
                    400,
                    json!({ "error": "wrong_thread: global search disabled in bound mode (run unbound --mcp)" }),
                );
            }
            let Some(q) = args.get("query").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: query" }));
            };
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(200) as usize;
            let query = q.to_owned();
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadMessages,
                move |store, _| store.search_messages(&query, limit),
            )
            .await
            {
                Ok(hits) => (
                    200,
                    json!({ "query": q, "results": hits.unwrap_or_default() }),
                ),
                Err(error) => history_api_error(error, 400),
            }
        }
        "zalo_send_message" => {
            if let Some(reject) = check_thread_bound(bound, "zalo_send_message", args.get("to_id").and_then(Value::as_str)) {
                return reject;
            }
            let Some(to_id) = args.get("to_id").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: to_id" }));
            };
            let Some(text) = args.get("text").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: text" }));
            };
            let is_group = args.get("is_group").and_then(Value::as_bool).unwrap_or(false);
            let s = session.lock().await.clone();
            let res = if is_group {
                chat::send_group_message(&s, to_id, text).await
            } else {
                chat::send_message(&s, to_id, text).await
            };
            match res {
                Ok(resp) => (200, json!({ "ok": true, "to_id": to_id, "response": resp })),
                Err(e) => (400, json!({ "error": e.to_string() })),
            }
        }
        "zalo_schedule_message" => {
            if let Some(reject) = check_thread_bound(bound, "zalo_schedule_message", args.get("to_id").and_then(Value::as_str)) {
                return reject;
            }
            let Some(to_id) = args.get("to_id").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: to_id" }));
            };
            let Some(text) = args.get("text").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: text" }));
            };
            let Some(when) = args.get("when").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: when" }));
            };
            let thread_name = args
                .get("thread_name")
                .and_then(Value::as_str)
                .unwrap_or(to_id);
            let is_group = args.get("is_group").and_then(Value::as_bool).unwrap_or(false);
            let now_ts = crate::login::unix_now();
            let deliver_at = match when.parse::<i64>() {
                Ok(ts) if ts > now_ts => ts,
                _ => match scheduler::parse_custom_schedule_input(when, now_ts) {
                    Ok(ts) => ts,
                    Err(e) => return (400, json!({ "error": e })),
                },
            };
            let uin = session_account(session).await;
            if uin.is_empty() && db_path.is_empty() {
                return (400, json!({ "error": "Chưa đăng nhập phiên Zalo" }));
            }
            if let Err(error) =
                scheduler::validate_scheduled_message(to_id, text, deliver_at, now_ts)
            {
                return history_api_error(error, 400);
            }
            let (to_id, thread_name, text) =
                (to_id.to_owned(), thread_name.to_owned(), text.to_owned());
            match with_history(
                uin,
                db_path,
                HistoryAccess::WriteScheduled,
                move |store, _| {
                    scheduler::insert_scheduled_message(
                        &store.conn,
                        &to_id,
                        &thread_name,
                        is_group,
                        &text,
                        deliver_at,
                        now_ts,
                    )
                },
            )
            .await
            {
                Ok(Some(item)) => (200, json!({ "ok": true, "scheduled": item })),
                Ok(None) => (400, json!({ "error": "Chưa đăng nhập phiên Zalo" })),
                Err(error) => history_api_error(error, 400),
            }
        }
        "zalo_list_unread" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .clamp(1, 500) as usize;
            let scope = bound.clone();
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadMessages,
                move |store, _| {
                    match scope.as_deref() {
                        Some(tid) => Ok(store.unread_thread(tid)?.into_iter().collect()),
                        None => store.list_unread_threads(limit),
                    }
                },
            )
            .await
            {
                Ok(items) => {
                    let items = items.unwrap_or_default();
                    let total: usize = items.iter().map(|item| item.unread_count).sum();
                    (
                        200,
                        json!({ "ok": true, "total_unread": total, "threads": items }),
                    )
                }
                Err(error) => history_api_error(error, 500),
            }
        }
        "zalo_mark_read" => {
            let Some(tid) = args.get("thread_id").and_then(Value::as_str).map(str::trim) else {
                return (400, json!({ "error": "Missing required argument: thread_id" }));
            };
            if tid.is_empty() {
                return (400, json!({ "error": "Missing required argument: thread_id" }));
            }
            if let Some(reject) = check_thread_bound(bound, "zalo_mark_read", Some(tid)) {
                return reject;
            }
            let s = session.lock().await.clone();
            let Some(account) = s.login.as_ref().map(|login| login.uin.clone()) else {
                return (400, json!({ "error": "Chưa đăng nhập phiên Zalo" }));
            };
            let explicit_msg = args
                .get("msg_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            if explicit_msg
                .as_deref()
                .is_some_and(|id| !id.bytes().all(|b| b.is_ascii_digit()))
            {
                return (400, json!({ "error": "msg_id phải là mã tin nhắn dạng số của Zalo" }));
            }
            let lookup_tid = tid.to_owned();
            let latest = match with_history(
                account.clone(),
                db_path,
                HistoryAccess::ReadMessages,
                move |store, _| store.latest_server_message(&lookup_tid),
            )
            .await
            {
                Ok(found) => found.flatten(),
                Err(error) => return history_api_error(error, 500),
            };
            let Some(msg_id) = explicit_msg.or_else(|| latest.as_ref().map(|(id, _)| id.clone()))
            else {
                return (
                    404,
                    json!({ "error": "Không tìm thấy tin nhắn nào của hội thoại trong lịch sử cục bộ" }),
                );
            };
            let is_group = args
                .get("is_group")
                .and_then(Value::as_bool)
                .or_else(|| latest.as_ref().map(|(_, group)| *group))
                .unwrap_or(false);
            let seen_blocked = crate::session::privacy_blocker_state().2;
            if !seen_blocked {
                let receipt = chat::send_seen_v2(&s, tid, is_group, &msg_id)
                    .await
                    .and_then(Session::check_api_error);
                if let Err(error) = receipt {
                    return (502, json!({ "error": format!("Gửi xác nhận đã xem thất bại: {error}") }));
                }
            }
            let (store_tid, store_msg) = (tid.to_owned(), msg_id.clone());
            let saved = with_history(
                account,
                db_path,
                HistoryAccess::WriteMessages,
                move |store, _| store.set_thread_read(&store_tid, &store_msg),
            )
            .await;
            if let Err(error) = saved {
                return history_api_error(error, 500);
            }
            (
                200,
                json!({
                    "ok": true,
                    "thread_id": tid,
                    "msg_id": msg_id,
                    "is_group": is_group,
                    "seen_receipt_sent": !seen_blocked,
                }),
            )
        }
        "zalo_send_file" => {
            if let Some(reject) = check_thread_bound(bound, "zalo_send_file", args.get("to_id").and_then(Value::as_str)) {
                return reject;
            }
            let Some(to_id) = args.get("to_id").and_then(Value::as_str).map(str::trim) else {
                return (400, json!({ "error": "Missing required argument: to_id" }));
            };
            let Some(raw_path) = args.get("file_path").and_then(Value::as_str) else {
                return (400, json!({ "error": "Missing required argument: file_path" }));
            };
            let caption = args.get("caption").and_then(Value::as_str).unwrap_or("");
            let is_group = args.get("is_group").and_then(Value::as_bool).unwrap_or(false);
            let roots = mcp_file_roots_from_env();
            let data_dir = std::env::current_dir().ok();
            let path = match resolve_mcp_send_file(raw_path, &roots, data_dir.as_deref()) {
                Ok(path) => path,
                Err(error) => return (400, json!({ "error": error })),
            };
            let s = session.lock().await.clone();
            if s.login.is_none() {
                return (400, json!({ "error": "Chưa đăng nhập phiên Zalo" }));
            }
            match chat::send_attachment(&s, to_id, is_group, &path, caption).await {
                Ok((resp, _)) => (
                    200,
                    json!({
                        "ok": true,
                        "to_id": to_id,
                        "file_name": path.file_name().map(|n| n.to_string_lossy().into_owned()),
                        "response": resp,
                    }),
                ),
                Err(e) => (400, json!({ "error": e.to_string() })),
            }
        }
        "zalo_list_scheduled" => {
            let requested = args.get("thread_id").and_then(Value::as_str);
            if requested.is_some() {
                if let Some(reject) = check_thread_bound(bound, "zalo_list_scheduled", requested) {
                    return reject;
                }
            }
            let filter = bound.clone().or_else(|| requested.map(str::to_owned));
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadScheduled,
                move |store, _| scheduler::list_pending_scheduled_on(&store.conn, filter.as_deref()),
            )
            .await
            {
                Ok(list) => (
                    200,
                    json!({ "ok": true, "scheduled": list.unwrap_or_default() }),
                ),
                Err(error) => history_api_error(error, 500),
            }
        }
        "zalo_cancel_scheduled" => {
            let Some(id) = args.get("id").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            }) else {
                return (400, json!({ "error": "Missing or invalid argument: id" }));
            };
            let scope = bound.clone();
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::WriteScheduled,
                move |store, _| {
                    // A thread-bound agent may only cancel messages queued for its own thread.
                    if let Some(tid) = scope.as_deref() {
                        let owned = scheduler::list_pending_scheduled_on(&store.conn, Some(tid))?
                            .iter()
                            .any(|item| item.id == id);
                        if !owned {
                            return Ok(false);
                        }
                    }
                    scheduler::cancel_scheduled_message_on(&store.conn, id)
                },
            )
            .await
            {
                Ok(Some(true)) => (200, json!({ "ok": true, "cancelled": true, "id": id })),
                Ok(Some(false)) => (
                    404,
                    json!({ "ok": false, "cancelled": false, "error": "Không tìm thấy tin nhắn hẹn giờ có thể hủy" }),
                ),
                Ok(None) => (400, json!({ "error": "Chưa đăng nhập phiên Zalo" })),
                Err(error) => history_api_error(error, 500),
            }
        }
        "zalo_privacy" => {
            let Some(tid) = args.get("thread_id").and_then(Value::as_str) else {
                return (
                    400,
                    json!({ "error": "Missing required argument: thread_id" }),
                );
            };
            if let Some(reject) = check_thread_bound(bound, "zalo_privacy", Some(tid)) {
                return reject;
            }
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("status");
            let thread_id = tid.to_owned();
            let setting = match action {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            };
            match with_history(
                session_account(session).await,
                db_path,
                if setting.is_some() {
                    HistoryAccess::WriteMessages
                } else {
                    HistoryAccess::ReadMessages
                },
                move |store, _| match setting {
                    Some(on) => {
                        let val = if on { "true" } else { "false" };
                        store.thread_kv_set(&thread_id, crate::thread_script::PRIVACY_KEY, val)?;
                        let _ = store.push_script_log(
                            &thread_id,
                            "privacy",
                            "info",
                            &format!("MCP set llm_read_attachments={val}"),
                        );
                        Ok(on)
                    }
                    None => Ok(crate::thread_script::privacy_allowed(store, &thread_id)),
                },
            )
            .await
            {
                Ok(Some(on)) => (200, json!({ "thread_id": tid, "llm_read_attachments": on })),
                Ok(None) => (400, json!({ "error": "Chưa đăng nhập phiên Zalo" })),
                Err(error) => history_api_error(error, 400),
            }
        }
        "zalo_configure_autoreply" => {
            // Bound sessions must not see or touch global autoreply rules:
            // rules match across ALL threads by keyword, so even `list`
            // leaks another thread's automation surface.
            if bound.is_some() {
                return (
                    400,
                    json!({ "error": "wrong_thread: autoreply is global-only (run unbound --mcp)" }),
                );
            }
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("list");
            let mut rules = load_autoreply_rules();
            match action {
                "list" => (200, json!({ "rules": rules })),
                "clear" => {
                    rules.clear();
                    let _ = save_autoreply_rules(&rules);
                    (200, json!({ "ok": true, "rules": rules }))
                }
                "add" => {
                    let kw = args
                        .get("keyword")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let reply = args
                        .get("reply_text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    if kw.is_empty() || reply.is_empty() {
                        return (
                            400,
                            json!({ "error": "Cần cung cấp cả keyword và reply_text" }),
                        );
                    }
                    let mode = args
                        .get("match_mode")
                        .and_then(Value::as_str)
                        .unwrap_or("contains")
                        .to_string();
                    let rule = AutoReplyRule {
                        id: format!("rule_{}", rules.len() + 1),
                        keyword: kw.to_string(),
                        match_mode: mode,
                        reply_text: reply.to_string(),
                        enabled: true,
                        scope: "all".into(),
                    };
                    rules.push(rule);
                    if let Err(e) = save_autoreply_rules(&rules) {
                        return (400, json!({ "error": e.to_string() }));
                    }
                    (200, json!({ "ok": true, "rules": rules }))
                }
                _ => (
                    400,
                    json!({ "error": format!("Unsupported action: {action}") }),
                ),
            }
        }
        _ => (400, json!({ "error": format!("Unknown tool: {name}") })),
    }
}

/// Run the MCP JSON-RPC 2.0 server over `stdin`/`stdout` (`ctdozlite --mcp`).
pub async fn run_mcp_stdio_server(session: Arc<Mutex<Session>>, db_path: &str) -> Result<()> {
    run_mcp_stdio_server_bound(session, db_path, None).await
}

/// Bound variant: `--mcp --thread <id>` locks thread-scoped tools to one thread.
pub async fn run_mcp_stdio_server_bound(
    session: Arc<Mutex<Session>>,
    db_path: &str,
    bound: BoundThread,
) -> Result<()> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    if let Some(ref tid) = bound {
        eprintln!("🔒 MCP bound to thread: {tid}");
    }

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => handle_mcp_request_bound(&session, &req, db_path, &bound).await,
            Err(e) => Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": {
                    "code": -32700,
                    "message": format!("Parse error: {e}")
                }
            })),
        };
        if let Some(r) = resp {
            let mut out = serde_json::to_string(&r)?;
            out.push('\n');
            stdout.write_all(out.as_bytes())?;
            stdout.flush()?;
        }
    }
    Ok(())
}

const MANAGED_PHONE_LOOKUP_PATH: &str = "/api/v1/lookup/phone";
const MANAGED_REACTION_PATH: &str = "/api/v1/managed/reaction";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ManagedReaction {
    uin: String,
    thread: String,
    is_group: bool,
    reaction: crate::citilap_bridge::RelayReaction,
}

async fn managed_reaction(
    session: &Arc<Mutex<Session>>, body: &str, db_path: &str, managed: Option<&ManagedStatusContext>,
) -> (u16, Value) {
    let Some(ctx) = managed else { return (403, json!({"status":"OFFLINE"})) };
    let Ok(req) = serde_json::from_str::<ManagedReaction>(body) else {
        return (400, json!({"status":"INVALID_REQUEST"}));
    };
    if req.uin != ctx.expected_uin() || !req.reaction.valid() || req.thread.starts_with('0')
        || !req.thread.bytes().all(|b| b.is_ascii_digit()) || req.thread.parse::<u64>().is_err()
    {
        return (400, json!({"status":"INVALID_REQUEST"}));
    }
    let guard = session.lock().await;
    if effective_managed_state(&guard, ctx) != ManagedState::Connected
        || crate::background_accounts::validate_managed_session(&guard, ctx.expected_uin(), db_path)
            != ManagedState::Starting
    {
        return (403, json!({"status":"OFFLINE"}));
    }
    let action = req.reaction;
    let mut target = crate::chat::ChatMessage {
        id: action.message_id.clone(), client_message_id: action.client_id.clone(), ..Default::default()
    };
    target.wire_ref.server_id = Some(json!(action.message_id));
    target.wire_ref.client_id = Some(json!(action.client_id));
    match tokio::time::timeout(std::time::Duration::from_secs(20),
        chat::send_reaction(&guard, &req.thread, req.is_group, &target, &action.icon)).await {
        Ok(Ok(value)) if crate::citilap_bridge::RelayReaction::acknowledged(&value) =>
            (200, json!({"reaction_ack":true,"uin":req.uin,"reaction":action,"thread":req.thread,"is_group":req.is_group})),
        _ => (503, json!({"status":"UNCERTAIN"})),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManagedPhoneLookupRequest {
    uin: String,
    phone: String,
}

fn valid_lookup_phone(phone: &str) -> bool {
    let bytes = phone.as_bytes();
    bytes.len() == 10
        && bytes.first() == Some(&b'0')
        && bytes.get(1).is_some_and(|b| matches!(*b, b'3' | b'5' | b'7' | b'8' | b'9'))
        && bytes.iter().all(u8::is_ascii_digit)
}

/// A dedicated read-only managed operation. Never exposes a full user profile
/// or raw provider errors. The outer HTTP server enforces the separate token.
async fn managed_phone_lookup(
    session: &Arc<Mutex<Session>>,
    body: &str,
    db_path: &str,
    managed: Option<&ManagedStatusContext>,
) -> (u16, Value) {
    let Some(ctx) = managed else {
        return (403, json!({"status": "OFFLINE"}));
    };
    let Ok(req) = serde_json::from_str::<ManagedPhoneLookupRequest>(body) else {
        return (400, json!({"status": "INVALID_REQUEST"}));
    };
    if !valid_lookup_phone(&req.phone) || req.uin != ctx.expected_uin() {
        return (400, json!({"status": "INVALID_REQUEST"}));
    }
    let guard = session.lock().await;
    if effective_managed_state(&guard, ctx) != ManagedState::Connected
        || crate::background_accounts::validate_managed_session(&guard, ctx.expected_uin(), db_path)
            != ManagedState::Starting
    {
        return (403, json!({"status": "OFFLINE"}));
    }
    match tokio::time::timeout(
        std::time::Duration::from_secs(10),
        chat::find_user_by_phone(&guard, &req.phone),
    ).await {
        Ok(Ok(result)) if !result.user_id.is_empty()
            && result.user_id.len() <= 64
            && result.user_id.bytes().all(|b| b.is_ascii_digit()) => {
            let normalized = chat::normalize_phone_for_lookup(&req.phone);
            let name = if result.display_name.contains(&req.phone) || result.display_name.contains(&normalized) {
                "Khách Zalo".to_owned()
            } else {
                result.display_name.chars().filter(|c| !c.is_control()).take(200).collect()
            };
            (200, json!({"status": "FOUND", "uin": ctx.expected_uin(), "uid": result.user_id, "display_name": name}))
        }
        Ok(Err(err)) if err.downcast_ref::<chat::PhoneLookupNotFound>().is_some() => {
            (200, json!({"status": "NOT_FOUND", "uin": ctx.expected_uin()}))
        }
        _ => (503, json!({"status": "OFFLINE"})),
    }
}

fn lookup_token_matches(head: &str, expected: &str) -> bool {
    let mut headers = head.lines().filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("authorization").then_some(value.trim())
    });
    let Some(value) = headers.next() else { return false; };
    if headers.next().is_some() { return false; }
    value.strip_prefix("Bearer ").is_some_and(|candidate| {
        crate::app_lock::constant_time_eq(candidate.as_bytes(), expected.as_bytes())
    })
}

/// Handle a REST API request and return `(status_code, json_body)`.
pub async fn handle_rest_request(
    session: &Arc<Mutex<Session>>,
    method: &str,
    path_and_query: &str,
    body: &str,
    db_path: &str,
) -> (u16, Value) {
    handle_rest_request_with_managed(session, method, path_and_query, body, db_path, None).await
}

/// Handle a REST API request with optional opt-in managed headless state context.
pub async fn handle_rest_request_with_managed(
    session: &Arc<Mutex<Session>>,
    method: &str,
    path_and_query: &str,
    body: &str,
    db_path: &str,
    managed: Option<&ManagedStatusContext>,
) -> (u16, Value) {
    let (path, query_str) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    let query_params: HashMap<String, String> = query_str
        .split('&')
        .filter(|s| !s.is_empty())
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((url_decode(k), url_decode(v)))
        })
        .collect();

    match (method, path) {
        ("POST", MANAGED_REACTION_PATH) if query_str.is_empty() => {
            managed_reaction(session, body, db_path, managed).await
        }
        ("POST", MANAGED_PHONE_LOOKUP_PATH) => {
            if !query_str.is_empty() {
                return (400, json!({"status": "INVALID_REQUEST"}));
            }
            managed_phone_lookup(session, body, db_path, managed).await
        }
        ("GET", "/api/v1/status") | ("GET", "/health") => {
            execute_tool_call_managed(session, "zalo_status", &json!({}), db_path, &None, managed)
                .await
        }
        ("GET", "/api/v1/threads") => {
            let offset = query_params
                .get("offset")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let limit = query_params
                .get("limit")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(100);
            execute_tool_call_managed(
                session,
                "zalo_list_threads",
                &json!({ "limit": limit, "offset": offset }),
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("GET", p) if p.starts_with("/api/v1/threads/") && p.ends_with("/messages") => {
            let tid = p
                .trim_start_matches("/api/v1/threads/")
                .trim_end_matches("/messages")
                .trim_matches('/');
            let limit = query_params
                .get("limit")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(100);
            execute_tool_call_managed(
                session,
                "zalo_get_messages",
                &json!({ "thread_id": tid, "limit": limit }),
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("GET", "/api/v1/search") => {
            let q = query_params.get("q").cloned().unwrap_or_default();
            let limit = query_params
                .get("limit")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(50);
            execute_tool_call_managed(
                session,
                "zalo_search_messages",
                &json!({ "query": q, "limit": limit }),
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("POST", "/api/v1/messages/send") => {
            let payload: Value = serde_json::from_str(body).unwrap_or_else(|_| json!({}));
            execute_tool_call_managed(
                session,
                "zalo_send_message",
                &payload,
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("POST", "/api/v1/messages/schedule") => {
            let payload: Value = serde_json::from_str(body).unwrap_or_else(|_| json!({}));
            let mut normalized = payload.clone();
            if normalized.get("when").is_none() {
                if let Some(ts) = normalized.get("deliver_at") {
                    normalized["when"] = json!(ts.to_string());
                }
            }
            execute_tool_call_managed(
                session,
                "zalo_schedule_message",
                &normalized,
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("GET", "/api/v1/scheduled") => {
            if let Some(denied) = check_managed_access(session, managed).await {
                return denied;
            }
            let tid = query_params.get("thread_id").cloned();
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadScheduled,
                move |store, _| scheduler::list_pending_scheduled_on(&store.conn, tid.as_deref()),
            )
            .await
            {
                Ok(list) => (
                    200,
                    json!({ "ok": true, "scheduled": list.unwrap_or_default() }),
                ),
                Err(error) if error.is::<ProfileAccessDenied>() => history_api_error(error, 500),
                Err(error) => (500, json!({ "ok": false, "error": error.to_string() })),
            }
        }
        ("DELETE", p) if p.starts_with("/api/v1/scheduled/") => {
            if let Some(denied) = check_managed_access(session, managed).await {
                return denied;
            }
            let id_str = p.trim_start_matches("/api/v1/scheduled/").trim();
            let Ok(id) = id_str.parse::<i64>() else {
                return (400, json!({ "ok": false, "error": "Invalid scheduled id" }));
            };
            match with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::WriteScheduled,
                move |store, _| scheduler::cancel_scheduled_message_on(&store.conn, id),
            )
            .await
            {
                Ok(Some(cancelled)) => (200, json!({ "ok": true, "cancelled": cancelled })),
                Ok(None) => (
                    400,
                    json!({ "ok": false, "error": "Chưa đăng nhập phiên Zalo" }),
                ),
                Err(error) if error.is::<ProfileAccessDenied>() => history_api_error(error, 500),
                Err(error) => (500, json!({ "ok": false, "error": error.to_string() })),
            }
        }
        ("GET", "/api/v1/unread") => {
            let limit = query_params
                .get("limit")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(50);
            execute_tool_call_managed(
                session,
                "zalo_list_unread",
                &json!({ "limit": limit }),
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("POST", p) if p.starts_with("/api/v1/threads/") && p.ends_with("/read") => {
            let tid = p
                .trim_start_matches("/api/v1/threads/")
                .trim_end_matches("/read")
                .trim_matches('/');
            let mut payload: Value = serde_json::from_str(body).unwrap_or_else(|_| json!({}));
            if !payload.is_object() {
                payload = json!({});
            }
            payload["thread_id"] = json!(url_decode(tid));
            execute_tool_call_managed(session, "zalo_mark_read", &payload, db_path, &None, managed)
                .await
        }
        ("POST", "/api/v1/messages/send-file") => {
            let payload: Value = serde_json::from_str(body).unwrap_or_else(|_| json!({}));
            execute_tool_call_managed(
                session,
                "zalo_send_file",
                &payload,
                db_path,
                &None,
                managed,
            )
            .await
        }
        ("GET", "/api/v1/autoreply") => {
            if let Some(denied) = check_managed_access(session, managed).await {
                return denied;
            }
            (200, json!({ "ok": true, "rules": load_autoreply_rules() }))
        }
        ("POST", "/api/v1/autoreply") => {
            if let Some(denied) = check_managed_access(session, managed).await {
                return denied;
            }
            let payload: Value = serde_json::from_str(body).unwrap_or_else(|_| json!({}));
            if let Some(arr) = payload.get("rules").and_then(Value::as_array) {
                let rules: Vec<AutoReplyRule> = arr
                    .iter()
                    .filter_map(|v| serde_json::from_value(v.clone()).ok())
                    .collect();
                match save_autoreply_rules(&rules) {
                    Ok(()) => (200, json!({ "ok": true, "rules": rules })),
                    Err(e) => (500, json!({ "ok": false, "error": e.to_string() })),
                }
            } else {
                execute_tool_call_managed(
                    session,
                    "zalo_configure_autoreply",
                    &payload,
                    db_path,
                    &None,
                    managed,
                )
                .await
            }
        }
        ("GET", "/api/v1/export") => {
            if let Some(denied) = check_managed_access(session, managed).await {
                return denied;
            }
            let result = with_history(
                session_account(session).await,
                db_path,
                HistoryAccess::ReadMessages,
                |store, uin| {
                    Ok((
                        load_account_threads(uin, store, 1000),
                        scheduler::list_pending_scheduled_on(&store.conn, None).unwrap_or_default(),
                    ))
                },
            )
            .await;
            let (threads, scheduled) = match result {
                Err(error) if error.is::<ProfileAccessDenied>() => {
                    return history_api_error(error, 500)
                }
                _ => result.ok().flatten().unwrap_or_default(),
            };
            let autoreply = load_autoreply_rules();
            (
                200,
                json!({
                    "ok": true,
                    "exported_at": crate::login::unix_now(),
                    "version": env!("CARGO_PKG_VERSION"),
                    "threads": threads,
                    "scheduled_messages": scheduled,
                    "autoreply_rules": autoreply,
                }),
            )
        }
        ("POST", "/api/v1/mcp") => match serde_json::from_str::<Value>(body) {
            Ok(req) => match handle_mcp_request_bound_managed(session, &req, db_path, &None, managed).await {
                Some(resp) if resp["error"]["code"] == PROFILE_ACCESS_RPC_CODE => (403, resp),
                Some(resp) => (200, resp),
                None => (202, json!({ "ok": true })),
            },
            Err(e) => (
                400,
                json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Invalid JSON: {e}") }
                }),
            ),
        },
        _ => (
            404,
            json!({
                "ok": false,
                "error": format!("Endpoint not found: {method} {path}"),
                "available_endpoints": [
                    "GET /api/v1/status",
                    "GET /api/v1/threads",
                    "GET /api/v1/threads/{id}/messages",
                    "GET /api/v1/search?q=<keyword>",
                    "POST /api/v1/messages/send",
                    "POST /api/v1/messages/schedule",
                    "GET /api/v1/scheduled",
                    "DELETE /api/v1/scheduled/{id}",
                    "GET /api/v1/autoreply",
                    "POST /api/v1/autoreply",
                    "GET /api/v1/export",
                    "POST /api/v1/mcp"
                ]
            }),
        ),
    }
}

const MAX_HTTP_REQUEST_BYTES: usize = 65_536;

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_content_length(head: &str) -> std::result::Result<usize, (u16, &'static str)> {
    for line in head.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                return val
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| (400, "Invalid Content-Length header"));
            }
        }
    }
    Ok(0)
}

/// Read an HTTP/1.x request head and full `Content-Length` body across fragmented TCP writes.
///
/// # Errors
/// Returns `(status_code, message)` (`400` or `413`) if the stream closes early, times out,
/// carries a malformed `Content-Length`, or exceeds `MAX_HTTP_REQUEST_BYTES`.
pub async fn read_http_request<R: AsyncReadExt + Unpin>(
    stream: &mut R,
) -> std::result::Result<(String, String), (u16, &'static str)> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;

    loop {
        if let Some(end) = header_end {
            let needed = end + 4 + content_len;
            if buf.len() >= needed {
                let head = String::from_utf8_lossy(&buf[..end]).into_owned();
                let body = String::from_utf8_lossy(&buf[end + 4..needed]).into_owned();
                return Ok((head, body));
            }
        }

        let n = match tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut tmp))
            .await
        {
            Ok(Ok(n)) => n,
            Ok(Err(_)) | Err(_) => return Err((400, "Failed to read complete HTTP request")),
        };
        if n == 0 {
            return Err((400, "Unexpected EOF while reading HTTP request"));
        }
        if buf.len() + n > MAX_HTTP_REQUEST_BYTES {
            return Err((413, "Request entity too large"));
        }
        buf.extend_from_slice(&tmp[..n]);

        if header_end.is_none() {
            if let Some(end) = find_header_end(&buf) {
                let head = String::from_utf8_lossy(&buf[..end]).into_owned();
                let cl = parse_content_length(&head)?;
                if end
                    .checked_add(4)
                    .and_then(|n| n.checked_add(cl))
                    .is_none_or(|n| n > MAX_HTTP_REQUEST_BYTES)
                {
                    return Err((413, "Request entity too large"));
                }
                header_end = Some(end);
                content_len = cl;
            }
        }
    }
}

/// Spawn the local HTTP REST & MCP server on `127.0.0.1:<port>`.
pub async fn run_local_http_server(
    session: Arc<Mutex<Session>>,
    port: u16,
    db_path: String,
) -> Result<()> {
    run_local_http_server_managed(session, port, db_path, None).await
}

/// Spawn the local HTTP REST & MCP server with optional opt-in managed headless state.
pub async fn run_local_http_server_managed(
    session: Arc<Mutex<Session>>,
    port: u16,
    db_path: String,
    managed: Option<ManagedStatusContext>,
) -> Result<()> {
    let expected_token = std::env::var("CTDOZLITE_API_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("Cần đặt CTDOZLITE_API_TOKEN để bật REST/MCP HTTP"))?;
    let lookup_token = std::env::var("CTDOZLITE_LOOKUP_TOKEN").ok()
        .filter(|value| managed.is_some() && value.len() >= 32
            && !crate::app_lock::constant_time_eq(value.as_bytes(), expected_token.as_bytes()))
        .map(|value| Arc::new(zeroize::Zeroizing::new(value)));
    let reaction_token = std::env::var("CTDOZLITE_REACTION_TOKEN").ok()
        .filter(|value| managed.is_some() && value.len() >= 32
            && !crate::app_lock::constant_time_eq(value.as_bytes(), expected_token.as_bytes())
            && !lookup_token.as_ref().is_some_and(|other|
                crate::app_lock::constant_time_eq(value.as_bytes(), other.as_bytes())))
        .map(|value| Arc::new(zeroize::Zeroizing::new(value)));
    let bind_addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&bind_addr).await?;

    loop {
        let (mut stream, _) = listener.accept().await?;
        let sess = session.clone();
        let db = db_path.clone();
        let tok = expected_token.clone();
        let managed_ctx = managed.clone();
        let lookup_tok = lookup_token.clone();
        let reaction_tok = reaction_token.clone();
        tokio::spawn(async move {
            let (head, body_part) = match read_http_request(&mut stream).await {
                Ok(parsed) => parsed,
                Err((err_status, err_msg)) => {
                    let status_text = if err_status == 413 {
                        "413 Payload Too Large"
                    } else {
                        "400 Bad Request"
                    };
                    let body_str = json!({ "ok": false, "error": err_msg }).to_string();
                    let resp = format!(
                        "HTTP/1.1 {status_text}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body_str.len(),
                        body_str
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    return;
                }
            };
            let mut lines = head.lines();
            let req_line = lines.next().unwrap_or("");
            let mut parts = req_line.split_whitespace();
            let method = parts.next().unwrap_or("GET");
            let path = parts.next().unwrap_or("/");

            let bare_path = path.split('?').next().unwrap_or("");
            let authorized = if bare_path == MANAGED_REACTION_PATH {
                reaction_tok.as_ref().is_some_and(|token| lookup_token_matches(&head, token.as_str()))
            } else if bare_path == MANAGED_PHONE_LOOKUP_PATH {
                lookup_tok.as_ref().is_some_and(|token| lookup_token_matches(&head, token.as_str()))
            } else { head.lines().any(|line| {
                line.split_once(':').is_some_and(|(name, value)| {
                    name.eq_ignore_ascii_case("authorization")
                        && value.trim().strip_prefix("Bearer ") == Some(tok.as_str())
                })
            }) };
            if !authorized {
                let body_str = json!({ "ok": false, "error": "Unauthorized: invalid or missing Bearer token" }).to_string();
                let resp = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                    body_str.len(),
                    body_str
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                return;
            }

            let (status, mut json_val) = handle_rest_request_with_managed(
                &sess,
                method,
                path,
                &body_part,
                &db,
                managed_ctx.as_ref(),
            )
            .await;
            if method == "GET" && path == "/api/v1/status" && status == 200 && managed_ctx.is_some() {
                json_val["phone_lookup_v1"] = json!(lookup_tok.is_some());
                json_val["managed_reaction_v1"] = json!(reaction_tok.is_some());
            }
            let status_text = match status {
                200 => "200 OK",
                202 => "202 Accepted",
                400 => "400 Bad Request",
                403 => "403 Forbidden",
                404 => "404 Not Found",
                413 => "413 Payload Too Large",
                502 => "502 Bad Gateway",
                503 => "503 Service Unavailable",
                _ => "500 Internal Server Error",
            };
            let body_str = serde_json::to_string(&json_val).unwrap_or_else(|_| "{}".into());
            let resp = format!(
                "HTTP/1.1 {status_text}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body_str.len(),
                body_str
            );
            let _ = stream.write_all(resp.as_bytes()).await;
        });
    }
}

fn url_decode(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let raw = s.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'+' {
            bytes.push(b' ');
            i += 1;
        } else if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(hex) = std::str::from_utf8(&raw[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    bytes.push(val);
                    i += 3;
                    continue;
                }
            }
            bytes.push(raw[i]);
            i += 1;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
