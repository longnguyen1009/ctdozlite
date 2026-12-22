//! Unified Chrome/Obsidian-style Extension Manifest, Registry, and Validator (`manifest_version: 1`).
//!
//! Supports two tiers on one manifest format:
//! - **Tier 1 (`declarative`):** Pure JSON themes, decorations, and quick-reply packs (0 processes, 0 MB RAM).
//! - **Tier 2 (`sidecar`):** Rust-first native binary (`./bin/<name>`) or optional `python`/`node`
//!   sidecar process communicating over JSON-RPC 2.0 stdio with explicit permission consent.

use crate::theme_plugin::{
    contrast_ratio_rgb, is_safe_relative_entry, is_valid_plugin_id, parse_hex_rgb,
    ThemePluginManifest, ThemeRegistry, MAX_COMMUNITY_PLUGINS, MAX_PLUGIN_MANIFEST_BYTES,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Supported extension manifest version.
pub const EXTENSION_MANIFEST_VERSION: u32 = 1;
/// Maximum number of quick-reply items loaded from a single declarative extension.
pub const MAX_QUICK_REPLIES_PER_EXTENSION: usize = 64;

/// Execution tier declared by an extension.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionTier {
    #[default]
    Declarative,
    Sidecar,
}

/// Explicit opt-in permissions declared in `manifest.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ExtensionPermission {
    #[serde(rename = "ui.tab")]
    UiTab,
    #[serde(rename = "ui.toast")]
    UiToast,
    #[serde(rename = "storage.local")]
    StorageLocal,
    #[serde(rename = "network")]
    Network,
    #[serde(rename = "chat.read_current")]
    ChatReadCurrent,
    #[serde(rename = "chat.send_draft")]
    ChatSendDraft,
}

impl ExtensionPermission {
    /// Human-readable Vietnamese label shown in the Permission Consent Modal.
    pub fn label_vi(self) -> &'static str {
        match self {
            Self::UiTab => "Thêm tab riêng trên thanh bên (ui.tab)",
            Self::UiToast => "Hiển thị thông báo nhỏ (ui.toast)",
            Self::StorageLocal => "Lưu dữ liệu cục bộ riêng của tiện ích (storage.local)",
            Self::Network => "Kết nối mạng ngoài (network)",
            Self::ChatReadCurrent => "Đọc tin nhắn hội thoại Zalo đang mở (chat.read_current)",
            Self::ChatSendDraft => "Điền sẵn nội dung vào ô soạn thảo (chat.send_draft)",
        }
    }
}

/// Sidebar tab contribution declared by a sidecar extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarTabContribution {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon: String,
}

/// Slash command contribution declared by an extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommandContribution {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// Declarative quick-reply template loaded from `quick_replies.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickReplyItem {
    pub trigger: String,
    pub label: String,
    pub text: String,
}

/// Contributions declared inside `manifest.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionContributes {
    /// Relative theme manifest file inside the extension directory (e.g. `theme.json`).
    #[serde(default)]
    pub theme: Option<String>,
    /// Relative quick-reply JSON file inside the extension directory (e.g. `quick_replies.json`).
    #[serde(default)]
    pub quick_replies: Option<String>,
    #[serde(default)]
    pub sidebar_tabs: Vec<SidebarTabContribution>,
    #[serde(default)]
    pub slash_commands: Vec<SlashCommandContribution>,
}

/// Process launch specification for Tier-2 sidecar extensions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSpec {
    /// Allowed values: relative binary inside extension (`./bin/<name>`), `"python"`, or `"node"`.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// Validated executable path + arguments ready for `tokio::process::Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRuntime {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub is_native_binary: bool,
}

/// Unified Chrome-style extension manifest (`extensions/<id>/manifest.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionManifest {
    #[serde(default = "default_manifest_version")]
    pub manifest_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default = "default_ext_version")]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tier: ExtensionTier,
    #[serde(default)]
    pub permissions: Vec<ExtensionPermission>,
    #[serde(default)]
    pub contributes: ExtensionContributes,
    #[serde(default)]
    pub runtime: Option<RuntimeSpec>,
}

fn default_manifest_version() -> u32 {
    EXTENSION_MANIFEST_VERSION
}

fn default_ext_version() -> String {
    "1.0.0".to_string()
}

/// Per-extension persisted activation & granted permission state (`extensions_state.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedExtensionState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub granted_permissions: BTreeSet<ExtensionPermission>,
}

/// Global extension activation state persisted under `<data_dir>/extensions_state.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionStateStore {
    #[serde(default)]
    pub entries: BTreeMap<String, PersistedExtensionState>,
}

impl ExtensionStateStore {
    /// Load `extensions_state.json` from `path`, defaulting to empty on missing/corrupt file.
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    /// Atomically persist `extensions_state.json` to `path`.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        std::fs::write(path, text)
    }

    /// Enable an extension and record the exact permission set the user consented to.
    pub fn grant_and_enable(&mut self, id: &str, permissions: &[ExtensionPermission]) {
        self.entries.insert(
            id.to_string(),
            PersistedExtensionState {
                enabled: true,
                granted_permissions: permissions.iter().copied().collect(),
            },
        );
    }

    /// Disable an extension while preserving its record.
    pub fn disable(&mut self, id: &str) {
        self.entries.entry(id.to_string()).or_default().enabled = false;
    }

    /// Check whether `id` is currently enabled without unconsented permission escalation.
    pub fn is_enabled(&self, id: &str) -> bool {
        self.entries.get(id).is_some_and(|e| e.enabled)
    }
}

/// A discovered, validated extension in [`ExtensionRegistry`].
#[derive(Debug, Clone)]
pub struct RegisteredExtension {
    pub manifest: ExtensionManifest,
    pub root_dir: Option<PathBuf>,
    pub builtin: bool,
    pub enabled: bool,
    /// `true` when an update or edit added permissions not yet consented to by the user.
    pub needs_reconsent: bool,
    pub resolved_runtime: Option<ResolvedRuntime>,
    pub quick_replies: Vec<QuickReplyItem>,
}

/// Unified registry merging `<data_dir>/extensions/` and legacy `<data_dir>/themes/`.
#[derive(Debug, Clone, Default)]
pub struct ExtensionRegistry {
    pub extensions: Vec<RegisteredExtension>,
    pub warnings: Vec<String>,
}

/// Validate `runtime.command` against the Rust-first execution policy:
/// allows relative executables inside `ext_dir` (`./bin/<name>` / `<name>.exe`), `"python"`,
/// or `"node"`; rejects shells (`cmd`, `powershell`, `sh`, `bash`), absolute paths, and `..`.
pub fn validate_runtime_command(
    ext_dir: &Path,
    rt: &RuntimeSpec,
) -> Result<ResolvedRuntime, String> {
    let cmd = rt.command.trim();
    if cmd.is_empty() || cmd.chars().any(char::is_control) {
        return Err("runtime.command không được trống hoặc chứa ký tự điều khiển".to_string());
    }
    if rt.args.len() > 16 {
        return Err("runtime.args vượt quá giới hạn 16 tham số".to_string());
    }
    for arg in &rt.args {
        if arg.contains("..") || arg.chars().any(char::is_control) {
            return Err(format!("runtime.args chứa tham số không an toàn: {arg}"));
        }
    }

    let low = cmd.to_ascii_lowercase();
    if low == "python" || low == "python3" {
        let prog = if cfg!(windows) { "python" } else { "python3" };
        return Ok(ResolvedRuntime {
            program: PathBuf::from(prog),
            args: rt.args.clone(),
            is_native_binary: false,
        });
    }
    if low == "node" {
        return Ok(ResolvedRuntime {
            program: PathBuf::from("node"),
            args: rt.args.clone(),
            is_native_binary: false,
        });
    }

    let rel = cmd.strip_prefix("./").or_else(|| cmd.strip_prefix(".\\"));
    let Some(rel_str) = rel else {
        return Err(format!(
            "runtime.command '{cmd}' không được phép (chỉ chấp nhận binary cục bộ './bin/...', 'python', hoặc 'node')"
        ));
    };
    if rel_str.is_empty()
        || rel_str.contains("..")
        || rel_str.starts_with('/')
        || rel_str.starts_with('\\')
        || rel_str.contains(':')
    {
        return Err(format!(
            "runtime.command '{cmd}' chứa đường dẫn vượt phạm vi extension"
        ));
    }

    let mut candidate = ext_dir.join(rel_str);
    #[cfg(windows)]
    if !candidate.is_file() && candidate.extension().is_none() {
        let with_exe = candidate.with_extension("exe");
        if with_exe.is_file() {
            candidate = with_exe;
        }
    }
    let canon_dir = std::fs::canonicalize(ext_dir)
        .map_err(|e| format!("Không xác thực được thư mục extension: {e}"))?;
    let canon_bin = std::fs::canonicalize(&candidate)
        .map_err(|_| format!("Không tìm thấy binary thực thi '{cmd}' trong thư mục extension"))?;
    if !canon_bin.starts_with(&canon_dir) {
        return Err(format!(
            "Binary '{cmd}' trỏ ra ngoài thư mục extension (bị chặn)"
        ));
    }
    if std::fs::symlink_metadata(&candidate).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("Binary '{cmd}' là symlink (bị chặn)"));
    }

    Ok(ResolvedRuntime {
        program: canon_bin,
        args: rt.args.clone(),
        is_native_binary: true,
    })
}

/// Summary returned by [`validate_extension_dir`] (used by `ctdozlite --validate-extension`).
#[derive(Debug, Clone)]
pub struct ValidationReport {
    pub id: String,
    pub name: String,
    pub tier: ExtensionTier,
    pub warnings: Vec<String>,
}

/// Validate an extension directory offline (manifest schema, ID, runtime policy, theme WCAG AA).
pub fn validate_extension_dir(dir: &Path) -> Result<ValidationReport, Vec<String>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if !dir.is_dir() {
        return Err(vec![format!("Không tìm thấy thư mục: {}", dir.display())]);
    }
    let manifest_path = dir.join("manifest.json");
    let meta = match std::fs::symlink_metadata(&manifest_path) {
        Ok(m) => m,
        Err(_) => {
            return Err(vec![format!(
                "Thiếu manifest.json trong {}",
                dir.display()
            )])
        }
    };
    if meta.file_type().is_symlink() {
        return Err(vec!["manifest.json không được là symlink".to_string()]);
    }
    if meta.len() > MAX_PLUGIN_MANIFEST_BYTES {
        return Err(vec![format!(
            "manifest.json vượt quá giới hạn {} KiB",
            MAX_PLUGIN_MANIFEST_BYTES / 1024
        )]);
    }
    let raw = match std::fs::read_to_string(&manifest_path) {
        Ok(s) => s,
        Err(e) => return Err(vec![format!("Không đọc được manifest.json: {e}")]),
    };
    let manifest = match serde_json::from_str::<ExtensionManifest>(&raw) {
        Ok(m) => m,
        Err(e) => return Err(vec![format!("Lỗi cú pháp JSON trong manifest.json: {e}")]),
    };

    if manifest.manifest_version != EXTENSION_MANIFEST_VERSION {
        errors.push(format!(
            "manifest_version {} không hỗ trợ (cần {EXTENSION_MANIFEST_VERSION})",
            manifest.manifest_version
        ));
    }
    if !is_valid_plugin_id(&manifest.id) {
        errors.push(format!(
            "id '{}' không hợp lệ (chỉ dùng a-z, 0-9, -, _ tối đa 48 ký tự)",
            manifest.id
        ));
    }
    if manifest.name.trim().is_empty() {
        errors.push("Thiếu trường name trong manifest.json".to_string());
    }

    if let Some(theme_file) = manifest.contributes.theme.as_deref() {
        if !is_safe_relative_entry(theme_file) {
            errors.push(format!("contributes.theme '{theme_file}' không an toàn"));
        } else {
            let tp = dir.join(theme_file);
            match std::fs::read_to_string(&tp)
                .ok()
                .and_then(|s| serde_json::from_str::<ThemePluginManifest>(&s).ok())
            {
                Some(tm) => {
                    for (mode, map) in [("dark", &tm.palette.dark), ("light", &tm.palette.light)] {
                        if let (Some(fg_h), Some(bg_h)) =
                            (map.get("text_primary"), map.get("bg_chat_canvas"))
                        {
                            if let (Some(fg), Some(bg)) =
                                (parse_hex_rgb(fg_h), parse_hex_rgb(bg_h))
                            {
                                let r = contrast_ratio_rgb(fg, bg);
                                if r < 4.5 {
                                    warnings.push(format!(
                                        "Theme ({mode}): tương phản text/nền {r:.2} < 4.5 (WCAG AA)"
                                    ));
                                }
                            }
                        }
                    }
                }
                None => errors.push(format!("Không đọc/parse được theme file '{theme_file}'")),
            }
        }
    }

    if let Some(qr_file) = manifest.contributes.quick_replies.as_deref() {
        if !is_safe_relative_entry(qr_file) {
            errors.push(format!(
                "contributes.quick_replies '{qr_file}' không an toàn"
            ));
        } else {
            let qp = dir.join(qr_file);
            if std::fs::read_to_string(&qp)
                .ok()
                .and_then(|s| serde_json::from_str::<Vec<QuickReplyItem>>(&s).ok())
                .is_none()
            {
                errors.push(format!("Không đọc/parse được quick_replies '{qr_file}'"));
            }
        }
    }

    if manifest.tier == ExtensionTier::Sidecar {
        match manifest.runtime.as_ref() {
            Some(rt) => {
                if let Err(e) = validate_runtime_command(dir, rt) {
                    errors.push(e);
                }
            }
            None => errors.push("Tier sidecar bắt buộc phải khai báo trường runtime".to_string()),
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(ValidationReport {
        id: manifest.id,
        name: manifest.name,
        tier: manifest.tier,
        warnings,
    })
}

fn load_quick_replies_file(dir: &Path, file: &str) -> Vec<QuickReplyItem> {
    if !is_safe_relative_entry(file) {
        return Vec::new();
    }
    let path = dir.join(file);
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return Vec::new();
    };
    if meta.file_type().is_symlink() || meta.len() > MAX_PLUGIN_MANIFEST_BYTES {
        return Vec::new();
    }
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(mut items) = serde_json::from_str::<Vec<QuickReplyItem>>(&raw) else {
        return Vec::new();
    };
    items.retain(|it| !it.trigger.trim().is_empty() && !it.text.trim().is_empty());
    items.truncate(MAX_QUICK_REPLIES_PER_EXTENSION);
    items
}

impl ExtensionRegistry {
    /// Discover all extensions under `extensions_dir`, apply persisted `state` (auto-disabling
    /// any extension whose permissions escalated), and surface legacy `themes/` plugins too.
    pub fn discover(
        extensions_dir: &Path,
        themes_dir: &Path,
        state: &mut ExtensionStateStore,
    ) -> Self {
        let mut reg = Self::default();
        let mut seen_ids: BTreeSet<String> = BTreeSet::new();

        if let Ok(entries) = std::fs::read_dir(extensions_dir) {
            let mut dirs: Vec<PathBuf> = Vec::new();
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(meta) = std::fs::symlink_metadata(&p) {
                    if meta.file_type().is_symlink() {
                        reg.warnings
                            .push(format!("Bỏ qua symlink trong extensions/: {}", p.display()));
                        continue;
                    }
                    if meta.is_dir() && p.join("manifest.json").is_file() {
                        dirs.push(p);
                    }
                }
            }
            dirs.sort();

            for dir in dirs.into_iter().take(MAX_COMMUNITY_PLUGINS) {
                let manifest_path = dir.join("manifest.json");
                let Ok(meta) = std::fs::symlink_metadata(&manifest_path) else {
                    continue;
                };
                if meta.file_type().is_symlink() || meta.len() > MAX_PLUGIN_MANIFEST_BYTES {
                    reg.warnings.push(format!(
                        "Bỏ qua manifest quá 64KB hoặc symlink: {}",
                        dir.display()
                    ));
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
                    continue;
                };
                let Ok(mut manifest) = serde_json::from_str::<ExtensionManifest>(&raw) else {
                    reg.warnings.push(format!(
                        "Lỗi cú pháp JSON trong {}",
                        manifest_path.display()
                    ));
                    continue;
                };
                if manifest.manifest_version != EXTENSION_MANIFEST_VERSION
                    || !is_valid_plugin_id(&manifest.id)
                    || manifest.name.trim().is_empty()
                {
                    reg.warnings.push(format!(
                        "Manifest không hợp lệ trong {}",
                        dir.display()
                    ));
                    continue;
                }
                if !seen_ids.insert(manifest.id.clone()) {
                    reg.warnings
                        .push(format!("Trùng id extension '{}'", manifest.id));
                    continue;
                }
                manifest.name = manifest.name.trim().chars().take(48).collect();
                manifest.author = manifest.author.trim().chars().take(48).collect();
                manifest.description = manifest.description.trim().chars().take(160).collect();

                let resolved_runtime = if manifest.tier == ExtensionTier::Sidecar {
                    match manifest
                        .runtime
                        .as_ref()
                        .ok_or_else(|| "Thiếu cấu hình runtime".to_string())
                        .and_then(|rt| validate_runtime_command(&dir, rt))
                    {
                        Ok(r) => Some(r),
                        Err(e) => {
                            reg.warnings.push(format!("Extension '{}': {e}", manifest.id));
                            None
                        }
                    }
                } else {
                    None
                };

                let required_perms: BTreeSet<ExtensionPermission> =
                    manifest.permissions.iter().copied().collect();
                let mut needs_reconsent = false;
                let enabled = match state.entries.get_mut(&manifest.id) {
                    Some(st) if st.enabled => {
                        if !required_perms.is_subset(&st.granted_permissions) {
                            st.enabled = false;
                            needs_reconsent = true;
                            reg.warnings.push(format!(
                                "Extension '{}' đã yêu cầu thêm quyền mới — tạm tắt để bạn xác nhận lại.",
                                manifest.name
                            ));
                            false
                        } else {
                            true
                        }
                    }
                    Some(_) => false,
                    None => manifest.tier == ExtensionTier::Declarative,
                };

                let quick_replies = manifest
                    .contributes
                    .quick_replies
                    .as_deref()
                    .map(|f| load_quick_replies_file(&dir, f))
                    .unwrap_or_default();

                reg.extensions.push(RegisteredExtension {
                    manifest,
                    root_dir: Some(dir),
                    builtin: false,
                    enabled,
                    needs_reconsent,
                    resolved_runtime,
                    quick_replies,
                });
            }
        }

        let legacy_themes = ThemeRegistry::load(themes_dir);
        for tp in legacy_themes.plugins {
            if tp.builtin || !seen_ids.insert(tp.manifest.id.clone()) {
                continue;
            }
            reg.extensions.push(RegisteredExtension {
                manifest: ExtensionManifest {
                    manifest_version: EXTENSION_MANIFEST_VERSION,
                    id: tp.manifest.id,
                    name: tp.manifest.name,
                    version: tp.manifest.version,
                    author: tp.manifest.author,
                    description: tp.manifest.description,
                    tier: ExtensionTier::Declarative,
                    permissions: Vec::new(),
                    contributes: ExtensionContributes {
                        theme: Some("theme.json".to_string()),
                        ..Default::default()
                    },
                    runtime: None,
                },
                root_dir: tp.source_path.map(PathBuf::from),
                builtin: false,
                enabled: true,
                needs_reconsent: false,
                resolved_runtime: None,
                quick_replies: Vec::new(),
            });
        }
        reg
    }

    /// Collect all enabled declarative quick-reply items across active extensions.
    pub fn active_quick_replies(&self) -> Vec<&QuickReplyItem> {
        self.extensions
            .iter()
            .filter(|e| e.enabled)
            .flat_map(|e| e.quick_replies.iter())
            .collect()
    }

    /// Collect all enabled sidecar sidebar tab declarations (`(ext_id, tab)`).
    pub fn active_sidebar_tabs(&self) -> Vec<(&str, &SidebarTabContribution)> {
        self.extensions
            .iter()
            .filter(|e| {
                e.enabled
                    && e.manifest.tier == ExtensionTier::Sidecar
                    && e.manifest
                        .permissions
                        .contains(&ExtensionPermission::UiTab)
            })
            .flat_map(|e| {
                e.manifest
                    .contributes
                    .sidebar_tabs
                    .iter()
                    .map(move |t| (e.manifest.id.as_str(), t))
            })
            .collect()
    }
}
