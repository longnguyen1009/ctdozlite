//! Pure-Rust async JSON-RPC 2.0 Sidecar Host for Tier-2 ctdozlite extensions.
//!
//! Spawns validated extension executables lazily on demand with a sanitized environment,
//! communicates via newline-delimited JSON-RPC 2.0 over `stdin`/`stdout` (1 MiB frame cap),
//! enforces permission checks on all host API calls, isolates timeouts/crashes without blocking
//! the `egui` UI thread, and validates `UiNode` trees (`<= 500` nodes, depth `<= 12`).

use crate::extension_manifest::{ExtensionPermission, ResolvedRuntime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

/// Maximum number of `UiNode` items allowed in a single rendered view tree.
pub const MAX_UI_NODES: usize = 500;
/// Maximum nesting depth allowed in a single `UiNode` tree.
pub const MAX_UI_DEPTH: usize = 12;
/// Maximum single JSON-RPC line length accepted from a sidecar process (1 MiB).
pub const MAX_RPC_LINE_BYTES: usize = 1024 * 1024;
/// Maximum size of a single extension's scoped `storage.json` file (1 MiB).
pub const MAX_SCOPED_STORAGE_BYTES: usize = 1024 * 1024;
/// Maximum time allowed for `init` handshake before marking the sidecar as failed.
pub const INIT_HANDSHAKE_TIMEOUT_SECS: u64 = 5;

/// Declarative native UI tree returned by Tier-2 extensions and rendered by `egui`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiNode {
    Column {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Row {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Split {
        #[serde(default = "default_split_left")]
        left_width: u16,
        left: Box<UiNode>,
        right: Box<UiNode>,
    },
    Scroll {
        #[serde(default)]
        id: String,
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Card {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Divider,
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    Muted {
        text: String,
    },
    Badge {
        text: String,
    },
    Banner {
        text: String,
        #[serde(default)]
        tone: String,
    },
    EmptyState {
        title: String,
        #[serde(default)]
        subtitle: String,
    },
    ListItem {
        id: String,
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        meta: String,
        #[serde(default)]
        badge: String,
        #[serde(default)]
        selected: bool,
        action_id: String,
    },
    Button {
        label: String,
        #[serde(default)]
        variant: String,
        action_id: String,
    },
    TextInput {
        field_id: String,
        #[serde(default)]
        placeholder: String,
        #[serde(default)]
        submit_action_id: Option<String>,
    },
    Toggle {
        field_id: String,
        label: String,
        #[serde(default)]
        value: bool,
        action_id: String,
    },
}

fn default_split_left() -> u16 {
    260
}

impl UiNode {
    /// Validate depth (`<= MAX_UI_DEPTH`) and total node count (`<= MAX_UI_NODES`).
    pub fn validate(&self) -> Result<usize, String> {
        let mut count = 0usize;
        self.visit_checked(1, &mut count)?;
        Ok(count)
    }

    fn visit_checked(&self, depth: usize, count: &mut usize) -> Result<(), String> {
        if depth > MAX_UI_DEPTH {
            return Err(format!("UiNode vượt quá độ sâu tối đa ({MAX_UI_DEPTH})"));
        }
        *count = count.saturating_add(1);
        if *count > MAX_UI_NODES {
            return Err(format!("UiNode vượt quá số nút tối đa ({MAX_UI_NODES})"));
        }
        match self {
            Self::Column { children }
            | Self::Row { children }
            | Self::Scroll { children, .. }
            | Self::Card { children } => {
                for ch in children {
                    ch.visit_checked(depth + 1, count)?;
                }
            }
            Self::Split { left, right, .. } => {
                left.visit_checked(depth + 1, count)?;
                right.visit_checked(depth + 1, count)?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// Live lifecycle status of a Tier-2 sidecar extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionRuntimeStatus {
    Stopped,
    Starting,
    Running,
    Crashed(String),
}

/// Events emitted from background sidecar tasks back to the GUI thread.
#[derive(Debug, Clone)]
pub enum HostInboundEvent {
    UiUpdate {
        ext_id: String,
        tab_id: String,
        tree: UiNode,
    },
    Toast {
        ext_id: String,
        message: String,
    },
    TabBadge {
        ext_id: String,
        tab_id: String,
        count: u32,
    },
    DraftText {
        ext_id: String,
        text: String,
    },
    StatusChanged {
        ext_id: String,
        status: ExtensionRuntimeStatus,
    },
}

/// Read a key from an extension's scoped `storage.json` (`<= 1 MiB`, no symlink).
pub fn scoped_storage_get(ext_dir: &Path, key: &str) -> Result<Option<Value>, String> {
    let path = ext_dir.join("storage.json");
    if !path.exists() {
        return Ok(None);
    }
    let meta = std::fs::symlink_metadata(&path)
        .map_err(|e| format!("Không kiểm tra được storage.json: {e}"))?;
    if meta.file_type().is_symlink() || meta.len() as usize > MAX_SCOPED_STORAGE_BYTES {
        return Err("storage.json không hợp lệ hoặc vượt quá 1 MiB".to_string());
    }
    let raw =
        std::fs::read_to_string(&path).map_err(|e| format!("Không đọc được storage.json: {e}"))?;
    let map: BTreeMap<String, Value> =
        serde_json::from_str(&raw).map_err(|e| format!("Lỗi JSON storage.json: {e}"))?;
    Ok(map.get(key).cloned())
}

/// Write a key into an extension's scoped `storage.json`, enforcing the `1 MiB` total cap.
pub fn scoped_storage_set(ext_dir: &Path, key: &str, value: Value) -> Result<(), String> {
    if key.is_empty() || key.len() > 128 {
        return Err("Khóa storage không hợp lệ".to_string());
    }
    let path = ext_dir.join("storage.json");
    let mut map: BTreeMap<String, Value> = if path.exists() {
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("Không kiểm tra được storage.json: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("Từ chối ghi symlink storage.json".to_string());
        }
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    if value.is_null() {
        map.remove(key);
    } else {
        map.insert(key.to_string(), value);
    }
    let encoded = serde_json::to_vec_pretty(&map)
        .map_err(|e| format!("Không mã hoá được storage.json: {e}"))?;
    if encoded.len() > MAX_SCOPED_STORAGE_BYTES {
        return Err("storage.json vượt quá giới hạn 1 MiB".to_string());
    }
    std::fs::write(&path, encoded).map_err(|e| format!("Không ghi được storage.json: {e}"))
}

enum OutboundMsg {
    JsonLine(String),
    Shutdown,
}

struct RunningSidecar {
    tx: UnboundedSender<OutboundMsg>,
}

/// Manages all live Tier-2 sidecar extension processes on a dedicated background Tokio runtime.
pub struct ExtensionHostManager {
    rt: Arc<tokio::runtime::Runtime>,
    running: Arc<Mutex<HashMap<String, RunningSidecar>>>,
    next_id: Arc<std::sync::atomic::AtomicU64>,
    inbound_tx: Sender<HostInboundEvent>,
}

impl ExtensionHostManager {
    /// Create a new host manager forwarding sidecar events to `inbound_tx`.
    pub fn new(inbound_tx: Sender<HostInboundEvent>) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ctdozlite-ext-host")
            .enable_all()
            .build()
            .map_err(|e| format!("Không khởi tạo được extension runtime: {e}"))?;
        Ok(Self {
            rt: Arc::new(rt),
            running: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(std::sync::atomic::AtomicU64::new(1)),
            inbound_tx,
        })
    }

    /// Return `true` if extension `ext_id` currently has an active sidecar process.
    pub fn is_running(&self, ext_id: &str) -> bool {
        self.running
            .lock()
            .map(|m| m.contains_key(ext_id))
            .unwrap_or(false)
    }

    /// Lazily spawn the sidecar for `ext_id` if not already running.
    pub fn ensure_started(
        &self,
        ext_id: String,
        ext_dir: PathBuf,
        runtime: ResolvedRuntime,
        permissions: Vec<ExtensionPermission>,
    ) {
        if self.is_running(&ext_id) {
            return;
        }
        let (out_tx, mut out_rx) = unbounded_channel::<OutboundMsg>();
        if let Ok(mut map) = self.running.lock() {
            map.insert(ext_id.clone(), RunningSidecar { tx: out_tx.clone() });
        }
        let _ = self.inbound_tx.send(HostInboundEvent::StatusChanged {
            ext_id: ext_id.clone(),
            status: ExtensionRuntimeStatus::Starting,
        });

        let running_ref = Arc::clone(&self.running);
        let inbound_tx = self.inbound_tx.clone();
        let perm_set: BTreeSet<ExtensionPermission> = permissions.iter().copied().collect();

        self.rt.spawn(async move {
            let mut cmd = tokio::process::Command::new(&runtime.program);
            cmd.args(&runtime.args)
                .current_dir(&ext_dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true);
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            for secret_var in ["CTDOZLITE_API_TOKEN", "ZALO_SESSION", "HTTP_PROXY", "HTTPS_PROXY"] {
                cmd.env_remove(secret_var);
            }

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    if let Ok(mut m) = running_ref.lock() {
                        m.remove(&ext_id);
                    }
                    let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                        ext_id,
                        status: ExtensionRuntimeStatus::Crashed(format!(
                            "Không khởi chạy được tiến trình extension: {e}"
                        )),
                    });
                    return;
                }
            };

            let (Some(mut child_stdin), Some(child_stdout)) =
                (child.stdin.take(), child.stdout.take())
            else {
                let _ = child.kill().await;
                if let Ok(mut m) = running_ref.lock() {
                    m.remove(&ext_id);
                }
                let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                    ext_id,
                    status: ExtensionRuntimeStatus::Crashed("Thiếu stdin/stdout pipe".to_string()),
                });
                return;
            };

            let init_req = json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "init",
                "params": {
                    "host_version": env!("CARGO_PKG_VERSION"),
                    "extension_id": ext_id,
                    "data_dir": ext_dir.display().to_string(),
                    "permissions": permissions,
                }
            });
            let init_line = format!("{init_req}\n");
            if child_stdin.write_all(init_line.as_bytes()).await.is_err()
                || child_stdin.flush().await.is_err()
            {
                let _ = child.kill().await;
                if let Ok(mut m) = running_ref.lock() {
                    m.remove(&ext_id);
                }
                let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                    ext_id,
                    status: ExtensionRuntimeStatus::Crashed("Không gửi được gói init".to_string()),
                });
                return;
            }

            let mut reader = BufReader::new(child_stdout);
            let mut first_line = String::new();
            let init_ok = tokio::time::timeout(
                std::time::Duration::from_secs(INIT_HANDSHAKE_TIMEOUT_SECS),
                reader.read_line(&mut first_line),
            )
            .await;

            let ready = match init_ok {
                Ok(Ok(n)) if n > 0 && n <= MAX_RPC_LINE_BYTES => {
                    serde_json::from_str::<Value>(first_line.trim())
                        .ok()
                        .and_then(|v| v.get("result").and_then(|r| r.get("ready")).and_then(Value::as_bool))
                        .unwrap_or(false)
                }
                _ => false,
            };

            if !ready {
                let _ = child.kill().await;
                if let Ok(mut m) = running_ref.lock() {
                    m.remove(&ext_id);
                }
                let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                    ext_id,
                    status: ExtensionRuntimeStatus::Crashed(
                        "Extension không phản hồi init trong 5 giây".to_string(),
                    ),
                });
                return;
            }

            let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                ext_id: ext_id.clone(),
                status: ExtensionRuntimeStatus::Running,
            });

            let mut line_buf = String::new();
            loop {
                line_buf.clear();
                tokio::select! {
                    msg = out_rx.recv() => {
                        match msg {
                            Some(OutboundMsg::JsonLine(line)) => {
                                if child_stdin.write_all(line.as_bytes()).await.is_err()
                                    || child_stdin.flush().await.is_err()
                                {
                                    break;
                                }
                            }
                            Some(OutboundMsg::Shutdown) | None => {
                                let bye = "{\"jsonrpc\":\"2.0\",\"method\":\"shutdown\"}\n";
                                let _ = child_stdin.write_all(bye.as_bytes()).await;
                                let _ = child_stdin.flush().await;
                                let _ = tokio::time::timeout(
                                    std::time::Duration::from_secs(2),
                                    child.wait(),
                                ).await;
                                let _ = child.kill().await;
                                if let Ok(mut m) = running_ref.lock() {
                                    m.remove(&ext_id);
                                }
                                let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                                    ext_id,
                                    status: ExtensionRuntimeStatus::Stopped,
                                });
                                return;
                            }
                        }
                    }
                    read_res = reader.read_line(&mut line_buf) => {
                        match read_res {
                            Ok(0) => break,
                            Ok(n) if n > MAX_RPC_LINE_BYTES => break,
                            Ok(_) => {
                                if let Ok(val) = serde_json::from_str::<Value>(line_buf.trim()) {
                                    if let Some(reply) = handle_sidecar_message(
                                        &ext_id,
                                        &ext_dir,
                                        &perm_set,
                                        &val,
                                        &inbound_tx,
                                    ) {
                                        let reply_line = format!("{reply}\n");
                                        if child_stdin.write_all(reply_line.as_bytes()).await.is_err()
                                            || child_stdin.flush().await.is_err()
                                        {
                                            break;
                                        }
                                    }
                                }
                            }
                            Err(_) => break,
                        }
                    }
                }
            }

            let _ = child.kill().await;
            if let Ok(mut m) = running_ref.lock() {
                m.remove(&ext_id);
            }
            let _ = inbound_tx.send(HostInboundEvent::StatusChanged {
                ext_id,
                status: ExtensionRuntimeStatus::Crashed("Tiến trình extension đã dừng bất ngờ".to_string()),
            });
        });
    }

    /// Ask a running sidecar to render its view for `tab_id`.
    pub fn request_render(&self, ext_id: &str, tab_id: &str, width: f32, dark_mode: bool) {
        let id = self
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "ui.render",
            "params": {
                "tab_id": tab_id,
                "width": width.round() as i32,
                "dark_mode": dark_mode,
            }
        });
        self.send_raw(ext_id, &msg);
    }

    /// Forward a UI interaction (`action_id` + input field values) to a running sidecar.
    pub fn send_ui_event(
        &self,
        ext_id: &str,
        tab_id: &str,
        action_id: &str,
        fields: &HashMap<String, String>,
    ) {
        let id = self
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "ui.event",
            "params": {
                "tab_id": tab_id,
                "action_id": action_id,
                "fields": fields,
            }
        });
        self.send_raw(ext_id, &msg);
    }

    /// Invoke a slash command contributed by a running sidecar.
    pub fn invoke_command(&self, ext_id: &str, command: &str, args: &str, thread_id: &str) {
        let id = self
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "command.invoke",
            "params": {
                "command": command,
                "args": args,
                "thread_id": thread_id,
            }
        });
        self.send_raw(ext_id, &msg);
    }

    fn send_raw(&self, ext_id: &str, val: &Value) {
        if let Ok(map) = self.running.lock() {
            if let Some(sc) = map.get(ext_id) {
                let _ = sc.tx.send(OutboundMsg::JsonLine(format!("{val}\n")));
            }
        }
    }

    /// Gracefully stop one running sidecar.
    pub fn stop_extension(&self, ext_id: &str) {
        if let Ok(map) = self.running.lock() {
            if let Some(sc) = map.get(ext_id) {
                let _ = sc.tx.send(OutboundMsg::Shutdown);
            }
        }
    }

    /// Gracefully stop all active sidecars (called on app exit).
    pub fn shutdown_all(&self) {
        if let Ok(map) = self.running.lock() {
            for sc in map.values() {
                let _ = sc.tx.send(OutboundMsg::Shutdown);
            }
        }
    }
}

fn handle_sidecar_message(
    ext_id: &str,
    ext_dir: &Path,
    perms: &BTreeSet<ExtensionPermission>,
    val: &Value,
    inbound_tx: &Sender<HostInboundEvent>,
) -> Option<Value> {
    if let Some(method) = val.get("method").and_then(Value::as_str) {
        let req_id = val.get("id").cloned();
        let params = val.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "ui.update" => {
                if perms.contains(&ExtensionPermission::UiTab) {
                    let tab_id = params
                        .get("tab_id")
                        .and_then(Value::as_str)
                        .unwrap_or("main")
                        .to_string();
                    if let Some(tree_val) = params.get("tree") {
                        if let Ok(tree) = serde_json::from_value::<UiNode>(tree_val.clone()) {
                            if tree.validate().is_ok() {
                                let _ = inbound_tx.send(HostInboundEvent::UiUpdate {
                                    ext_id: ext_id.to_string(),
                                    tab_id,
                                    tree,
                                });
                            }
                        }
                    }
                }
                return None;
            }
            "host.toast" => {
                if perms.contains(&ExtensionPermission::UiToast) {
                    if let Some(msg) = params.get("message").and_then(Value::as_str) {
                        let clean: String = msg.trim().chars().take(180).collect();
                        if !clean.is_empty() {
                            let _ = inbound_tx.send(HostInboundEvent::Toast {
                                ext_id: ext_id.to_string(),
                                message: clean,
                            });
                        }
                    }
                }
                return req_id.map(|id| json!({"jsonrpc":"2.0","id":id,"result":{"ok":true}}));
            }
            "host.tab.badge" => {
                if perms.contains(&ExtensionPermission::UiTab) {
                    let tab_id = params
                        .get("tab_id")
                        .and_then(Value::as_str)
                        .unwrap_or("main")
                        .to_string();
                    let count = params.get("count").and_then(Value::as_u64).unwrap_or(0) as u32;
                    let _ = inbound_tx.send(HostInboundEvent::TabBadge {
                        ext_id: ext_id.to_string(),
                        tab_id,
                        count,
                    });
                }
                return req_id.map(|id| json!({"jsonrpc":"2.0","id":id,"result":{"ok":true}}));
            }
            "host.chat.draft" => {
                if perms.contains(&ExtensionPermission::ChatSendDraft) {
                    if let Some(text) = params.get("text").and_then(Value::as_str) {
                        let _ = inbound_tx.send(HostInboundEvent::DraftText {
                            ext_id: ext_id.to_string(),
                            text: text.chars().take(2000).collect(),
                        });
                    }
                }
                return req_id.map(|id| json!({"jsonrpc":"2.0","id":id,"result":{"ok":true}}));
            }
            "host.storage.get" => {
                let id = req_id?;
                if !perms.contains(&ExtensionPermission::StorageLocal) {
                    return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32001,"message":"permission storage.local denied"}}));
                }
                let key = params.get("key").and_then(Value::as_str).unwrap_or("");
                return match scoped_storage_get(ext_dir, key) {
                    Ok(v) => Some(json!({"jsonrpc":"2.0","id":id,"result":{"value":v}})),
                    Err(e) => Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32002,"message":e}})),
                };
            }
            "host.storage.set" => {
                let id = req_id?;
                if !perms.contains(&ExtensionPermission::StorageLocal) {
                    return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32001,"message":"permission storage.local denied"}}));
                }
                let key = params.get("key").and_then(Value::as_str).unwrap_or("");
                let value = params.get("value").cloned().unwrap_or(Value::Null);
                return match scoped_storage_set(ext_dir, key, value) {
                    Ok(()) => Some(json!({"jsonrpc":"2.0","id":id,"result":{"ok":true}})),
                    Err(e) => Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32002,"message":e}})),
                };
            }
            _ => {}
        }
    }

    if let Some(result) = val.get("result") {
        if let Some(tree_val) = result.get("tree") {
            if perms.contains(&ExtensionPermission::UiTab) {
                let tab_id = result
                    .get("tab_id")
                    .and_then(Value::as_str)
                    .unwrap_or("main")
                    .to_string();
                if let Ok(tree) = serde_json::from_value::<UiNode>(tree_val.clone()) {
                    if tree.validate().is_ok() {
                        let _ = inbound_tx.send(HostInboundEvent::UiUpdate {
                            ext_id: ext_id.to_string(),
                            tab_id,
                            tree,
                        });
                    }
                }
            }
        }
        if let Some(toast) = result.get("toast").and_then(Value::as_str) {
            if perms.contains(&ExtensionPermission::UiToast) {
                let _ = inbound_tx.send(HostInboundEvent::Toast {
                    ext_id: ext_id.to_string(),
                    message: toast.chars().take(180).collect(),
                });
            }
        }
        if let Some(draft) = result.get("draft").and_then(Value::as_str) {
            if perms.contains(&ExtensionPermission::ChatSendDraft) {
                let _ = inbound_tx.send(HostInboundEvent::DraftText {
                    ext_id: ext_id.to_string(),
                    text: draft.chars().take(2000).collect(),
                });
            }
        }
    }
    None
}
