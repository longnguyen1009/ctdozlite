pub mod account_manager;
/// Application passcode lock config, PBKDF2-HMAC-SHA256 verification, and sleep/idle policy.
pub mod app_lock;
pub mod audio;
pub mod background_accounts;
/// Compatibility helpers for Zalo Desktop backup files.
pub mod backup;
/// Temporary local recovery of an authorized Desktop backup key.
pub mod backup_recovery;
pub mod call;
pub mod chat;
/// CitiLap Bridge Omnichannel Client (`/api/desk/v1/*`) for unified Zalo/Fanpage/Messenger/Pancake/TikTok Desk.
pub mod citilap_bridge;
/// Durable, account+origin scoped incoming Zalo event push queue for CitiLap Desk.
pub mod zalo_push_queue;
pub mod clock;
pub mod crypto;
pub mod doc_preview;
/// Attachment downloads: idle-bounded, cancellable, resumable only when safe.
pub mod download;
pub mod endpoints;
pub mod feed;
pub mod gui;
pub mod history_sync;
pub mod hydrate_match;
/// Location parsing, Web Mercator tile math, stitching, and cookieless tile fetching.
pub mod location;
pub mod logger;
pub mod login;
pub mod login_error;
pub mod media;
pub mod message_model;
/// Exact quoted-message references in loaded conversations.
pub mod message_navigation;
pub mod param_cipher;
pub mod photo_album_layout;
/// Group poll detail, vote state and request params.
pub mod poll;
pub mod qr;
pub mod reactions;
pub mod session;
/// Machine- and OS-user-bound encrypted envelope storage for session credentials.
pub mod session_vault;
/// One GUI process per data folder: instance lock and "show window" requests.
pub mod single_instance;
/// Deferred raise/focus after tray or second-instance show (X11 YesWait + Wayland).
pub mod window_activate;
/// Updates for installations from a `.deb` or `.rpm`, through the system package manager.
#[cfg(target_os = "linux")]
pub mod linux_package;
/// Exit with `_exit` when the X server connection is lost, instead of hanging in Xlib.
#[cfg(target_os = "linux")]
pub mod x11_io_error;
pub mod proxy_tunnel;
pub mod socket;
pub mod storage_manager;
pub mod store;
/// Declarative Theme Plugin engine (built-in Christmas, Tet + community `themes/` plugins).
pub mod theme_plugin;
/// Unified Chrome/Obsidian-style Extension Manifest, Registry, and CLI validator.
pub mod extension_manifest;
/// Cookieless GitHub Community Extension Store client & zip-slip-safe installer.
pub mod extension_store;
/// Pure-Rust async JSON-RPC 2.0 Sidecar Host & `UiNode` protocol for Tier-2 extensions.
pub mod extension_host;
/// Pure Sync V2 protobuf decoder, message/conversation normalizer, and bounded decompression.
pub mod sync_proto;
/// Typed, `sync_id`-keyed Sync V2 session state machine and Idle/Active timer engine.
pub mod sync_state;
/// Pure-Rust Sync V2 cryptography matching `libzproto_wasm_bg`.
pub mod sync_v2_crypto;
pub mod group_llm;
pub mod group_stats;
pub mod group_watch;
pub mod tui;
pub mod ui;
pub mod unread;
pub mod voip_log;
pub mod zproto_host;

/// Writable storage selection and private atomic session writes.
pub mod data_dir;
/// Bounded media downloads, cache isolation, and resource admission.
pub mod media_resources;
/// High-ratio Zstd memory compression and bounded cache eviction helpers.
pub mod mem_compact;
/// Bounded release downloads and transactional installation.
pub mod updater;
/// Scheduled message queue backed by SQLite (#38, #24).
pub mod scheduler;
/// Global screenshot capture, annotation rasterization and clipboard export.
pub mod screen_capture;
/// Newline command and result framing for the on-demand screenshot helper process.
pub mod screenshot_ipc;
/// Local HTTP REST API, MCP JSON-RPC 2.0 server, and auto-reply rules (#35).
pub mod agent;
pub mod api_mcp;
pub mod auth;
pub mod llm;
/// Fire-and-forget OS desktop banners + notification sound for chat events.
/// Shared backend for chat/message/reaction banners
/// (DailyNotifier is intentionally NOT used: its payload is hardcoded generic).
pub mod os_notify;
/// Native Windows 11 WinRT Toast Notifications with rounded avatar and inline Quick Reply (#288).
pub mod windows_toast;
/// OS light/dark preference for the GUI "system" theme mode (Linux via gsettings).
pub mod os_theme;
pub mod thread_script;
pub mod tg_bridge;

/// Native notification authorization without delivery.
pub mod native_notifications;
/// Direct cross-platform image layout and OS printing backend (#277).
pub mod image_print;
pub mod startup_diagnostics;

/// Clipboard DIB/PNG encoding & checked decoding across platforms.
pub mod clipboard_dib;
mod native_video_session;
