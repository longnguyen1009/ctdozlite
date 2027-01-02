//! CitiLap Omnichannel Desk UI (egui) — unified 1-screen desktop workspace for
//! Zalo, Fanpage Messenger, Pancake, Personal Messenger, and TikTok inside ctdozlite.

use super::*;
use crate::citilap_bridge::{
    ChatAction, ChatReply, ForwardPreview,
    build_bridge_reconcile_action, build_bridge_web_root_url,
    build_host_status_overview, build_native_zalo_thread_and_messages,
    build_read_request_for_conversation,
    build_unified_threads_with_server_filter, build_visible_read_request,
    can_mutate_crm, check_colleague_composer_soft_lock, collect_live_zalo_push_messages_filtered, collect_recent_zalo_ensure_messages,
    count_unmatched_native_zalo_unread, default_bridge_url_hint, exact_bridge_zalo_match,
    format_colleague_typing_banner,
    format_desk_thread_preview, format_unresolved_task_summary,
    has_enabled_zalo_ctdozlite_connection, is_desk_document_previewable, is_generic_sender_name,
    is_native_zalo_conv_id,
    is_safe_https_external_url, is_unread_version_acceptable, is_video_thumbnail_url,
    load_persisted_desk_settings_with_source,
    make_native_zalo_conv_id, mark_known_zalo_messages, merge_desk_threads,
    native_zalo_routing_state, normalize_native_zalo_avatar_url, normalize_sender_name,
    parse_desk_document_preview_if_current, parse_native_zalo_conv_id, resolve_desk_file_name,
    resolve_desk_quote_preview, sanitize_desk_error_text,
    sanitize_desk_image_filename, same_bridge_origin, same_desk_message_sender_identity,
    should_use_zalo_relay_mode,
    save_persisted_desk_settings_to_path, LoadedDeskSettings,
    unsafe_bridge_url_vietnamese_error, validate_bridge_base_url, BridgeConfig, DeskAccount,
    PhoneAction, PhoneReply, DeskBootstrap, DeskBoundedLru, DeskBridgeHandle, DeskBulkAssignConflict,
    DeskBulkAssignItem, DeskCacheScope, DeskCatalogItem, DeskCmd,
    DeskConnectionInfo, DeskCurrentUser, DeskDeliveryOutcome, DeskEvent, DeskEventEnvelope,
    DeskFilterCounts, DeskHealthResponse, DeskImageViewerState, DeskLocalCacheStore, DeskMediaAsset,
    DeskMediaFolder, DeskMessagesFetchMode, DeskNote, DeskParsedDocument, DeskPostOutcome,
    DeskRuntimeMode, DeskSafetyState, DeskSavedView, DeskSavedViewFilters, DeskSavedViewsCache,
    DeskSendBlockReason, DeskSseAction, DeskSseFrame,
    DeskSyncQuery, DeskTag,
    DeskThread, DeskEnsuredThreadPage, DeskWhoCounts, DeskAssignableUser, DeskZaloCallBlockReason,
    DeskZaloCallContext, DeskZaloCallTarget, DeskZaloDedupCache, DeskZaloPushMessage,
    DeskZaloRelayedTask, HostStatusInput, HostStatusOverview,
    DeskAppointmentCreateRequest, DeskOrderDraftConfirmRequest, DeskOrderDraftCreateRequest,
    DeskOrderDraftUpdateRequest, DeskSalesCompareResponse, DeskSalesContextResponse,
    DeskSalesErrorDetail, DeskSalesInstallmentResponse, DeskSalesOrderDraft,
    MessagesLoadedEffect, NativeZaloRoutingState, NativeZaloSnapshot, OutboundActionKind,
    SendResultEffect, ThreadQuery, UncertainReconcileEffect, DEFAULT_DELTA_OVERLAP,
    DESK_QUICK_EMOJIS, DESK_RUNTIME_AVATAR_CACHE_ENTRIES, MAX_AVATAR_CACHE_RAW_BYTES,
    MAX_BRIDGE_THREAD_CACHE_ENTRIES, MAX_DELTA_CATCHUP_STEPS, MAX_IMAGE_CACHE_ENTRIES,
    MAX_IMAGE_CACHE_RAW_BYTES, next_fallback_poll_secs,
};
use crate::zalo_push_queue::{
    now_epoch_ms, DurableZaloPushQueue, ZaloPushDiagnostic, ZaloPushFailureOutcome,
    ZaloPushQueueScope, DEFAULT_ZALO_PUSH_BATCH_SIZE,
};
use crate::media_resources::RequestGeneration;
use crate::photo_album_layout::{
    album_columns, album_grid_width, album_row_plan, collapse_limit, row_height, row_tile_widths,
    visible_tiles, ALBUM_GAP,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeskWorkspaceMode {
    ZaloNative,
    Omnichannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightPanelTab {
    Crm,
    Catalog,
    Media,
}

struct DeskSettingsDraft {
    base_url: String,
    api_token: Zeroizing<String>,
    sender_name: String,
    remember_token: bool,
    error: Option<String>,
}

#[derive(Default)]
struct PhoneDialog {
    phone: String,
    accounts: Vec<(String, String)>,
    account: String,
    found: Option<(String, String)>,
    notice: String,
    busy: bool,
}

struct ChatDialog {
    intent: MessageIntent,
    cid: String,
    account: String,
    mid: String,
    source: String,
    target: String,
    preview: Option<(ForwardPreview, String)>,
    busy: bool,
}

pub(super) struct CitiLapDeskState {
    chat_dialog: Option<ChatDialog>,
    chat_seq: u64,
    phone_dialog: Option<PhoneDialog>,
    phone_seq: u64,
    pub mode: DeskWorkspaceMode,
    cfg: BridgeConfig,
    safety: DeskSafetyState,
    handle: Option<DeskBridgeHandle>,

    channel_filter: String,
    account_filter: String,
    peer_filter: String,
    handoff_filter: String,
    outcome_filter: String,
    who_filter: String,
    bucket_filter: String,
    search_query: String,
    unread_only: bool,

    accounts: Vec<DeskAccount>,
    authorized_accounts_loaded: bool,
    last_composer_rects: (Option<Rect>, Option<Rect>, Option<Rect>, Option<Rect>),
    connections: Vec<DeskConnectionInfo>,
    health: Option<DeskHealthResponse>,
    health_loading: bool,
    health_error: String,
    who_counts: DeskWhoCounts,
    unfiltered_who_counts: Option<DeskWhoCounts>,
    pending_search_debounce_at: Option<f64>,
    filter_counts: DeskFilterCounts,
    channel_counts: HashMap<String, usize>,
    account_counts: HashMap<String, usize>,
    assignable_users: Vec<DeskAssignableUser>,
    saved_views_cache: DeskSavedViewsCache,
    save_view_name_input: String,
    show_channel_rail: bool,
    composer_internal_note_mode: bool,
    custom_tag_input: String,
    bulk_selected_ids: HashSet<String>,
    bulk_target_user_id: String,
    bulk_confirm_open: bool,
    bulk_in_flight: bool,
    bulk_conflicts: Vec<DeskBulkAssignConflict>,
    bridge_threads: Vec<DeskThread>,
    bridge_thread_cache: DeskBoundedLru<DeskThread>,
    bridge_threads_match_current_query: bool,
    threads: Vec<DeskThread>,
    native_zalo: NativeZaloSnapshot,
    narrow_list: bool,
    crm_collapsed: bool,
    bridge_total: Option<usize>,
    tags: Vec<DeskTag>,
    notes: Vec<DeskNote>,
    preset_tags: Vec<DeskTag>,
    quick_replies: Vec<crate::citilap_bridge::DeskQuickReply>,

    sender_name: String,
    note_input: String,
    note_drafts: HashMap<String, String>,
    manual_link_target_input: String,
    manual_link_note_input: String,
    order_code_input: String,
    right_tab: RightPanelTab,
    catalog_query: String,
    catalog_items: Vec<DeskCatalogItem>,
    catalog_stale: bool,
    sales_compare_sku_a: String,
    sales_compare_sku_b: String,
    sales_compare_result: Option<DeskSalesCompareResponse>,
    sales_installment_sku: String,
    sales_installment_down_pct: i64,
    sales_installment_result: Option<DeskSalesInstallmentResponse>,
    sales_draft_editing_id: Option<String>,
    sales_create_key: Option<String>,
    sales_edit_version: Option<i64>,
    sales_draft_sku: String,
    sales_draft_qty: i64,
    sales_draft_deposit_input: String,
    sales_draft_payment: String,
    sales_draft_down_pct: i64,
    sales_draft_months: i64,
    sales_draft_delivery: String,
    sales_draft_address: String,
    sales_draft_note: String,
    sales_draft_confirm_checked: HashMap<String, (i64, bool)>,
    sales_draft_reconfirm_notice: Option<DeskSalesErrorDetail>,
    sales_appt_time: String,
    sales_appt_location: String,
    sales_appt_purpose: String,
    sales_appt_sku: String,
    sales_appt_note: String,
    media_folders: Vec<DeskMediaFolder>,
    media_assets: Vec<DeskMediaAsset>,
    active_media_folder: String,
    zalo_dedup: DeskZaloDedupCache,
    settings: Option<DeskSettingsDraft>,
    settings_path: Option<std::path::PathBuf>,
    preserve_settings_file: bool,
    settings_error: Option<&'static str>,
    remember_token: bool,
    show_health: bool,
    show_details: bool,
    config_gen: RequestGeneration,
    translation_gen: RequestGeneration,
    media_gen: RequestGeneration,
    avatar_gen: RequestGeneration,
    ensure_zalo_gen: RequestGeneration,
    images: DeskBoundedLru<DeskImage>,
    avatars: DeskBoundedLru<DeskImage>,
    loading_avatars: HashMap<String, u64>,
    pending_threads_refresh: bool,
    refresh_window: usize,
    pub(super) pending_zalo_actions: Vec<DeskNativeZaloAction>,
    native_account_switch_in_flight: bool,
    native_has_active_call: bool,
    ensuring_native_zalo: HashSet<String>,
    token_from_ambient: bool,
    auto_bound_uins: HashSet<String>,
    auto_bind_in_flight_uins: HashSet<String>,
    auto_bind_conflict_errors: HashMap<String, String>,
    resolving_uncertain: HashSet<String>,
    pending_cancel_task_confirm: Option<(String, String)>,
    pending_send_after_ensure: Option<String>,
    delta_catchup_steps: u8,
    delta_catchup_fallback_used: bool,
    sync_catchup_steps: u8,
    sync_catchup_pending: bool,
    sync_live_high: i64,
    replay_last_seen: i64,
    sse_replay_remaining: usize,
    sse_replay_has_more: bool,
    sse_replay_next_cursor: Option<i64>,
    sse_connected: bool,
    fallback_poll_in_flight: bool,
    fallback_poll_fail_streak: u32,
    next_fallback_poll_at: Option<f64>,
    fallback_recovery_refresh_needed: bool,
    zalo_push_queue: Option<DurableZaloPushQueue>,
    in_flight_prior_zalo_queues: HashMap<ZaloPushQueueScope, DurableZaloPushQueue>,
    zalo_push_queue_root: Option<std::path::PathBuf>,
    zalo_native_db_path_override: Option<std::path::PathBuf>,
    next_zalo_push_retry_at: Option<f64>,
    zalo_push_had_issue: bool,
    status_banner_is_zalo_push: bool,
    messages_initial_load_failed: bool,
    snap_chat_bottom_conv: Option<String>,
    snap_chat_bottom_frames: u8,
    chat_scroll_anchor: Option<(String, String, f32)>,
    chat_prev_scroll_metrics: Option<(String, f32, f32)>,
    pending_chat_scroll_offset: Option<(String, f32)>,
    older_scroll_anchor: Option<(String, String)>,
    first_visible_msg_id: Option<(String, String)>,
    chat_at_bottom: HashMap<String, bool>,
    unseen_while_scrolled_up: HashMap<String, usize>,
    last_visible_mark_read_key: Option<(String, Option<String>)>,
    image_viewer: Option<DeskImageViewerState>,
    expanded_albums: HashSet<String>,
    doc_viewer: Option<DeskDocViewerState>,
    pub(super) embedded_conv: Option<String>,
    pub(super) embedded_rect: Option<Rect>,
    chat_search: Option<DeskChatSearch>,
    quote_jump: Option<DeskQuoteJump>,
    private_marks: HashMap<(String, String), HashMap<String, MessageIntent>>,
    quote_jump_return: Option<(String, String)>,
    composer_ime_composing: bool,
    emoji_popover_open: bool,
    attach_menu_open: bool,
    pending_local_attachments: HashMap<String, Vec<DeskPendingLocalAttachment>>,
    local_evt_tx: Sender<DeskLocalEvent>,
    local_evt_rx: Receiver<DeskLocalEvent>,
    uploads: HashMap<String, usize>,
    pub(super) new_unread: bool,
    status_banner: String,
    status_banner_expires_at: Option<f64>,
    status_banner_pending_ttl: Option<f64>,
    status_is_error: bool,
    text_paste_gate: messages::ClipboardPasteGate,
    last_win32_os_paste_secs: Option<f64>,
    current_user: Option<DeskCurrentUser>,
    cache_verified_at: Option<std::time::SystemTime>,
    cache_last_attempt_age: Option<std::time::Duration>,
    auth_revoked: bool,
    active_cache_scope: Option<DeskCacheScope>,
    last_typing_presence_at: Option<(String, f64)>,
    last_view_presence_at: Option<(String, f64)>,
    zalo_relay_in_flight: bool,
    next_zalo_relay_poll_at: Option<f64>,
    local_cache: Option<DeskLocalCacheStore>,
    runtime_mode: DeskRuntimeMode,
    server_host_authorized: bool,
    server_role: String,
}

struct DeskReadyImage {
    texture: egui::TextureHandle,
    raw_bytes: Arc<Vec<u8>>,
    approx_bytes: usize,
}

enum DeskImage {
    Loading { generation: u64 },
    Ready(DeskReadyImage),
    Failed,
}

fn desk_image_raw_bytes(img: &DeskImage) -> usize {
    match img {
        DeskImage::Ready(ready) => ready.approx_bytes,
        _ => 0,
    }
}

#[derive(Debug, Clone)]
pub(super) enum DeskNativeZaloAction {
    OpenPhoneLookup {
        initial_phone: String,
        auto_submit: bool,
    },
    OpenPhoneSync,
    StartCall {
        partner_id: String,
        partner_name: String,
        is_video: bool,
    },
    ExecuteRelayedSend(DeskZaloRelayedTask),
}

#[derive(Default)]
struct DeskDocViewerState {
    url: String,
    filename: String,
    ext: String,
    loading: bool,
    parsed: Option<DeskParsedDocument>,
    page_textures: Vec<egui::TextureHandle>,
    text_mode: bool,
    active_sheet: usize,
    error: Option<String>,
}

struct DeskQuoteJump {
    conv_id: String,
    target_msg_id: Option<String>,
    target_ref: Option<serde_json::Value>,
    highlight_until_secs: f64,
    scroll_pending: bool,
    pages_loaded: u8,
}

enum DeskLocalEvent {
    Notice(String),
    Error(String),
    DocParsed {
        url: String,
        generation: u64,
        parsed: Option<DeskParsedDocument>,
    },
}

enum DeskPictureAction {
    None,
    Open { url: String },
    Copy { url: String },
    Save { url: String },
}

/// Broad media category for a locally selected composer attachment pending Bridge support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeskPendingAttachmentKind {
    Image,
    Video,
    Document,
}

/// Locally staged attachment that Bridge cannot currently upload or deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeskPendingLocalAttachment {
    pub path: std::path::PathBuf,
    pub file_name: String,
    pub ext: String,
    pub kind: DeskPendingAttachmentKind,
    pub unsupported_reason: String,
}

enum DeskAttachmentSupport {
    SupportedImage,
    SupportedFile,
    Unsupported {
        kind: DeskPendingAttachmentKind,
        reason: &'static str,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeskComposerSendGate {
    can_click_send: bool,
    block_reason: Option<String>,
    show_inline_hint: bool,
}

#[doc(hidden)]
pub fn render_desk_for_test(
    ui: &mut egui::Ui,
    threads: Vec<DeskThread>,
    safety: DeskSafetyState,
) {
    render_desk_with_base_url_for_test(ui, "http://127.0.0.1:8080", threads, safety);
}

#[doc(hidden)]
pub fn render_desk_with_base_url_for_test(
    ui: &mut egui::Ui,
    base_url: &str,
    threads: Vec<DeskThread>,
    safety: DeskSafetyState,
) {
    let mut desk = CitiLapDeskState::with_settings(Default::default());
    desk.cfg.base_url = base_url.to_string();
    desk.threads = threads;
    desk.safety = safety;
    let pal = ThemePalette::dark();
    desk.render_mode_strip(ui, &pal, false, "");
    desk.render_panels(ui, &pal);
}

#[doc(hidden)]
pub struct DeskRuntimeModeTestHarness {
    state: CitiLapDeskState,
    _evt_tx: Sender<DeskEventEnvelope>,
}

#[doc(hidden)]
impl DeskRuntimeModeTestHarness {
    pub fn into_sync_harness(self) -> DeskNativeZaloTestHarness {
        DeskNativeZaloTestHarness { state: self.state }
    }

    pub fn new(
        loaded: LoadedDeskSettings,
        mode: DeskRuntimeMode,
    ) -> (Self, Receiver<DeskCmd>) {
        let mut state = CitiLapDeskState::with_settings_and_mode(loaded, mode);
        let (cmd_tx, cmd_rx) = channel();
        let (evt_tx, evt_rx) = channel();
        state.handle = Some(DeskBridgeHandle { cmd_tx, evt_rx });
        (
            Self {
                state,
                _evt_tx: evt_tx,
            },
            cmd_rx,
        )
    }

    pub fn runtime_mode(&self) -> DeskRuntimeMode {
        self.state.runtime_mode
    }

    pub fn base_url(&self) -> &str {
        &self.state.cfg.base_url
    }

    pub fn has_api_token(&self) -> bool {
        !self.state.cfg.api_token.trim().is_empty()
    }

    pub fn token_from_ambient(&self) -> bool {
        self.state.token_from_ambient
    }

    pub fn render_workspace_without_handle(&mut self, ui: &mut egui::Ui) -> bool {
        let pal = ThemePalette::dark();
        self.state.handle = None;
        self.state.render_workspace(ui, &pal);
        self.state.handle.is_some()
    }

    pub fn has_zalo_push_queue(&self) -> bool {
        self.state.zalo_push_queue.is_some()
    }

    pub fn zalo_push_queue_root_is_some(&self) -> bool {
        self.state.zalo_push_queue_root.is_some()
    }

    pub fn set_connected_and_bootstrap(&mut self, connected: bool, bootstrap_loaded: bool) {
        self.state.safety.connected = connected;
        self.state.safety.bootstrap_loaded = bootstrap_loaded;
    }

    pub fn apply_bootstrap(&mut self, boot: DeskBootstrap) {
        self.state.safety.connected = boot.ok;
        self.state.safety.bootstrap_loaded = boot.ok;
        self.state.safety.stop_all = boot.stop_all;
        self.state.server_host_authorized = boot.host_authorized
            || boot.current_user.as_ref().is_some_and(|u| {
                u.is_master_token
                    || u.role.eq_ignore_ascii_case("OWNER")
                    || u.role.eq_ignore_ascii_case("ADMIN")
            });
        self.state.server_role = boot.server_role;
        self.state.current_user = boot.current_user;
        self.state.accounts = boot.accounts;
        self.state.connections = boot.connections;
        self.state.rebuild_unified_threads();
    }

    pub fn set_bridge_threads(&mut self, threads: Vec<DeskThread>) {
        self.state.bridge_threads = threads;
        self.state.rebuild_unified_threads();
    }

    pub fn select_thread(&mut self, conv_id: &str) {
        self.state.select_thread(conv_id.to_string());
        self.state.safety.active_conv = self
            .state
            .threads
            .iter()
            .find(|t| t.id == conv_id)
            .cloned();
    }

    pub fn set_active_messages(&mut self, messages: Vec<crate::citilap_bridge::DeskMessage>) {
        self.state.safety.active_messages = messages;
    }

    pub fn set_draft_text(&mut self, conv_id: &str, text: &str) {
        self.state.safety.draft_mut(conv_id).text = text.to_string();
    }

    pub fn check_send_message(
        &self,
        conv_id: &str,
    ) -> Result<crate::citilap_bridge::DeskDraft, DeskSendBlockReason> {
        self.state.safety.check_send_message(conv_id)
    }

    pub fn sync_native(&mut self, snapshot: NativeZaloSnapshot) {
        self.state.sync_native_zalo_snapshot(snapshot);
    }

    pub fn try_trigger_all_native_paths(&mut self, ctx: &egui::Context, native_conv_id: &str) {
        self.state.maybe_dispatch_auto_bind_zalo();
        self.state.maybe_dispatch_ensure_zalo_thread(native_conv_id);
        self.state.flush_pending_zalo_pushes();
        let _ = self.state.tick_background_relay(ctx);
        self.state.maybe_poll_zalo_outbound_relay(100.0);
    }

    pub fn threads(&self) -> &[DeskThread] {
        &self.state.threads
    }

    pub fn host_status_overview(&self) -> HostStatusOverview {
        self.state.host_status_overview()
    }

    pub fn set_auto_bind_conflict(&mut self, uin: &str, msg: &str) {
        self.state
            .auto_bind_conflict_errors
            .insert(uin.to_string(), msg.to_string());
    }

    pub fn enqueue_push_for_test(&mut self, uin: &str, msg: DeskZaloPushMessage) {
        self.state.queue_pending_zalo_pushes(uin, vec![msg]);
    }

    pub fn set_show_health(&mut self, show: bool) {
        self.state.show_health = show;
    }

    pub fn open_settings(&mut self) {
        self.state.open_settings();
    }

    pub fn mode_is_zalo_native(&self) -> bool {
        self.state.mode == DeskWorkspaceMode::ZaloNative
    }

    pub fn take_phone_sync_for_test(&mut self) -> bool {
        self.state.take_native_actions().iter()
            .any(|action| matches!(action, DeskNativeZaloAction::OpenPhoneSync))
    }

    pub fn revoke_for_test(&self) {
        self._evt_tx.send(DeskEventEnvelope {
            config_gen: self.state.config_gen.capture(),
            event: DeskEvent::AuthDenied {
                status: 401, detail: String::new(), revoked: true,
            },
        }).unwrap();
    }

    pub fn should_show_client_login_screen(&self) -> bool {
        self.state.should_show_client_login_screen()
    }

    pub fn render_full_headless(
        &mut self,
        ui: &mut egui::Ui,
        zalo_logged_in: bool,
        zalo_user_name: &str,
    ) {
        let pal = ThemePalette::dark();
        let ctx = ui.ctx().clone();
        self.state
            .render_mode_strip(ui, &pal, zalo_logged_in, zalo_user_name);
        self.state.render_panels(ui, &pal);
        if self.state.show_health {
            self.state.render_health_window(&ctx, &pal);
        }
        self.state.render_settings_modal(&ctx, &pal);
    }
}

#[doc(hidden)]
pub struct DeskNativeZaloTestHarness {
    state: CitiLapDeskState,
}

#[doc(hidden)]
impl DeskNativeZaloTestHarness {
    pub fn list_counts_for_test(&self) -> (Option<usize>, &DeskWhoCounts, &DeskFilterCounts) {
        (self.state.bridge_total, &self.state.who_counts, &self.state.filter_counts)
    }

    pub fn request_page_for_test(&mut self, append: bool) {
        if append {
            self.state.dispatch_load_more_threads();
        } else {
            self.state.dispatch_fetch_threads(true);
        }
    }

    pub fn new(bridge_threads: Vec<DeskThread>, connections: Vec<DeskConnectionInfo>) -> Self {
        let mut state = CitiLapDeskState::with_settings(Default::default());
        state.safety.connected = true;
        state.safety.bootstrap_loaded = true;
        state.bridge_threads = bridge_threads;
        state.connections = connections;
        state.rebuild_unified_threads();
        Self { state }
    }

    pub fn sync_native(&mut self, snapshot: NativeZaloSnapshot) {
        self.state.sync_native_zalo_snapshot(snapshot);
    }

    pub fn set_channel_filter(&mut self, channel: &str) {
        self.state.channel_filter = channel.to_string();
        self.state.rebuild_unified_threads();
    }

    pub fn threads(&self) -> &[DeskThread] {
        &self.state.threads
    }

    pub fn select_thread(&mut self, conv_id: &str) {
        self.state.select_thread(conv_id.to_string());
    }

    pub fn selected_conv_id(&self) -> Option<&str> {
        self.state.safety.selected_conv_id.as_deref()
    }

    pub fn active_conv(&self) -> Option<&DeskThread> {
        self.state.safety.active_conv.as_ref()
    }

    pub fn active_messages(&self) -> &[crate::citilap_bridge::DeskMessage] {
        &self.state.safety.active_messages
    }

    pub fn check_send_message(&self, conv_id: &str) -> Result<crate::citilap_bridge::DeskDraft, DeskSendBlockReason> {
        self.state.safety.check_send_message(conv_id)
    }

    pub fn set_draft_text(&mut self, conv_id: &str, text: &str) {
        self.state.safety.draft_mut(conv_id).text = text.to_string();
    }

    pub fn can_mutate_active_crm(&self) -> bool {
        self.state
            .safety
            .active_conv
            .as_ref()
            .is_some_and(|c| can_mutate_crm(&c.id))
    }

    pub fn render_crm(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::dark();
        egui::CentralPanel::default().show(ui, |ui| {
            self.state.render_right_crm(ui, &pal);
        });
    }

    pub fn set_active_conv_and_messages(
        &mut self,
        conv: DeskThread,
        messages: Vec<crate::citilap_bridge::DeskMessage>,
    ) {
        self.state.safety.select_thread(conv.id.clone());
        self.state.safety.active_conv = Some(conv);
        self.state.safety.active_messages = messages;
    }

    pub fn open_image_viewer(
        &mut self,
        urls: Vec<String>,
        index: usize,
        sender_name: &str,
        timestamp: &str,
    ) {
        self.state.image_viewer = DeskImageViewerState::open(
            urls,
            index,
            sender_name.to_string(),
            timestamp.to_string(),
        );
    }

    pub fn open_doc_viewer_parsed(&mut self, url: &str, parsed: DeskParsedDocument) {
        let text_mode = parsed.visual_pages.is_empty();
        let error = parsed.error.clone();
        let ext = parsed.ext.clone();
        let filename = parsed.filename.clone();
        self.state.doc_viewer = Some(DeskDocViewerState {
            url: url.to_string(),
            filename,
            ext,
            loading: false,
            parsed: Some(parsed),
            page_textures: Vec::new(),
            text_mode,
            active_sheet: 0,
            error,
        });
    }

    pub fn set_emoji_popover_open(&mut self, open: bool) {
        self.state.emoji_popover_open = open;
    }

    pub fn set_attach_menu_open(&mut self, open: bool) {
        self.state.attach_menu_open = open;
    }

    pub fn attach_menu_open(&self) -> bool {
        self.state.attach_menu_open
    }

    pub fn queue_picked_attachments_for_test(
        &mut self,
        conv_id: &str,
        paths: Vec<std::path::PathBuf>,
    ) {
        self.state.queue_picked_attachments(conv_id, paths);
    }

    pub fn pending_local_attachment_names(&self, conv_id: &str) -> Vec<String> {
        self.state
            .pending_local_attachments
            .get(conv_id)
            .map(|items| items.iter().map(|i| i.file_name.clone()).collect())
            .unwrap_or_default()
    }

    pub fn sync_cursor_for_test(&self) -> Option<i64> {
        self.state.safety.sync_cursor()
    }

    pub fn clear_pending_local_attachments(&mut self, conv_id: &str) {
        self.state.pending_local_attachments.remove(conv_id);
    }

    pub fn uploading_count(&self, conv_id: &str) -> usize {
        self.state.uploads.get(conv_id).copied().unwrap_or(0)
    }

    pub fn can_click_send_for_test(&self) -> (bool, Option<String>) {
        let Some(conv) = self.state.safety.active_conv.as_ref() else {
            return (false, None);
        };
        let gate = self.state.evaluate_composer_send_gate(conv);
        (gate.can_click_send, gate.block_reason)
    }

    pub fn extract_call_card_summary_for_test(
        msg: &crate::citilap_bridge::DeskMessage,
    ) -> Option<(String, String, bool, bool)> {
        extract_desk_call_card_view(msg)
            .map(|c| (c.title, c.status_badge, c.is_video, c.is_missed_or_failed))
    }

    pub fn album_run_lengths_for_test(
        msgs: &[crate::citilap_bridge::DeskMessage],
    ) -> Vec<usize> {
        desk_photo_album_run_lengths(msgs)
    }

    pub fn album_run_lengths_for_peer_for_test(
        msgs: &[crate::citilap_bridge::DeskMessage],
        is_group: bool,
    ) -> Vec<usize> {
        desk_photo_album_run_lengths_for_peer(msgs, is_group)
    }

    pub fn messages_cluster_together_for_test(
        prev: &crate::citilap_bridge::DeskMessage,
        curr: &crate::citilap_bridge::DeskMessage,
        is_group: bool,
    ) -> bool {
        desk_messages_cluster_together(prev, curr, is_group)
    }

    pub fn set_chat_at_bottom_for_test(&mut self, conv_id: &str, at_bottom: bool) {
        self.state.chat_at_bottom.insert(conv_id.to_string(), at_bottom);
    }

    pub fn unseen_while_scrolled_up_for_test(&self, conv_id: &str) -> usize {
        self.state
            .unseen_while_scrolled_up
            .get(conv_id)
            .copied()
            .unwrap_or(0)
    }

    pub fn is_album_expanded(&self, msg_id: &str) -> bool {
        self.state.expanded_albums.contains(msg_id)
    }

    pub fn set_connected_and_bootstrap(&mut self, connected: bool, bootstrap_loaded: bool) {
        self.state.safety.connected = connected;
        self.state.safety.bootstrap_loaded = bootstrap_loaded;
    }

    pub fn seed_ready_image(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        image: egui::ColorImage,
        raw_bytes: Vec<u8>,
    ) {
        let approx_bytes = raw_bytes.len();
        let texture = ctx.load_texture("desk-image-test", image, egui::TextureOptions::LINEAR);
        let ready = DeskImage::Ready(DeskReadyImage {
            texture,
            raw_bytes: Arc::new(raw_bytes),
            approx_bytes,
        });
        self.state.images.insert_with_limits(
            url.to_string(),
            ready,
            MAX_IMAGE_CACHE_RAW_BYTES,
            |v| !matches!(v, DeskImage::Loading { .. }),
            desk_image_raw_bytes,
        );
    }

    pub fn set_accounts_and_stop_all(&mut self, accounts: Vec<DeskAccount>, stop_all: bool) {
        self.state.accounts = accounts;
        self.state.authorized_accounts_loaded = true;
        self.state.safety.stop_all = stop_all;
        self.state.sanitize_active_filters_against_accounts();
        self.state.rebuild_unified_threads();
    }

    pub fn seed_ready_avatar(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        image: egui::ColorImage,
    ) {
        let approx_bytes = image.pixels().len().saturating_mul(4);
        let texture = ctx.load_texture("desk-avatar-test", image, egui::TextureOptions::LINEAR);
        let ready = DeskImage::Ready(DeskReadyImage {
            texture,
            raw_bytes: Arc::new(Vec::new()),
            approx_bytes,
        });
        self.state.avatars.insert_with_limits(
            url.to_string(),
            ready,
            MAX_AVATAR_CACHE_RAW_BYTES,
            |v| !matches!(v, DeskImage::Loading { .. }),
            desk_image_raw_bytes,
        );
    }

    pub fn avatar_cache_len(&self) -> usize {
        self.state.avatars.len()
    }

    pub fn current_avatar_generation(&self) -> u64 {
        self.state.avatar_gen.capture()
    }

    pub fn tags(&self) -> &[DeskTag] {
        &self.state.tags
    }

    pub fn notes(&self) -> &[DeskNote] {
        &self.state.notes
    }

    pub fn status_banner(&self) -> (&str, bool) {
        (&self.state.status_banner, self.state.status_is_error)
    }

    pub fn set_draft_media_ids(&mut self, conv_id: &str, ids: Vec<String>) {
        self.state.safety.draft_mut(conv_id).media_asset_ids = ids;
    }

    pub fn draft_media_ids(&self, conv_id: &str) -> Vec<String> {
        self.state.safety.draft(conv_id).media_asset_ids
    }

    pub fn normalize_clipboard_text(raw: &str, max_bytes: usize) -> String {
        normalize_and_cap_clipboard_text(raw, max_bytes)
    }

    pub fn run_clipboard_frame_with_stub(
        &mut self,
        ctx: &egui::Context,
        raw_input: egui::RawInput,
        win32_paste_down: Option<bool>,
        stub_read_text: Option<&str>,
    ) -> (egui::FullOutput, Vec<String>) {
        let (output, _, writes) =
            self.run_clipboard_frame_with_stub_counts(ctx, raw_input, win32_paste_down, stub_read_text);
        (output, writes)
    }

    pub fn run_clipboard_frame_with_stub_counts(
        &mut self,
        ctx: &egui::Context,
        raw_input: egui::RawInput,
        win32_paste_down: Option<bool>,
        stub_read_text: Option<&str>,
    ) -> (egui::FullOutput, usize, Vec<String>) {
        struct StubTextClipboard<'a> {
            read_text: Option<&'a str>,
            read_count: std::cell::Cell<usize>,
            writes: std::cell::RefCell<Vec<String>>,
        }
        impl DeskTextClipboardBackend for StubTextClipboard<'_> {
            fn read_text(&self) -> Option<String> {
                self.read_count.set(self.read_count.get().saturating_add(1));
                self.read_text.map(ToOwned::to_owned)
            }
            fn write_text(&self, text: &str) -> bool {
                self.writes.borrow_mut().push(text.to_string());
                true
            }
        }
        let backend = StubTextClipboard {
            read_text: stub_read_text,
            read_count: std::cell::Cell::new(0),
            writes: std::cell::RefCell::new(Vec::new()),
        };
        let pal = ThemePalette::dark();
        let mut output = ctx.run_ui(raw_input, |ui| {
            let ui_ctx = ui.ctx().clone();
            self.state
                .sync_os_clipboard_paste_input_with(&ui_ctx, win32_paste_down, &backend);
            self.state.render_mode_strip(ui, &pal, false, "");
            self.state.render_panels(ui, &pal);
            self.state.mirror_copy_text_output_with(&ui_ctx, &backend);
        });
        output.textures_delta.clear();
        (output, backend.read_count.get(), backend.writes.into_inner())
    }

    pub fn attach_mock_cmd_channel(&mut self) -> Receiver<DeskCmd> {
        let (cmd_tx, cmd_rx) = channel();
        let (_evt_tx, evt_rx) = channel::<DeskEventEnvelope>();
        self.state.handle = Some(DeskBridgeHandle { cmd_tx, evt_rx });
        cmd_rx
    }

    pub fn attach_mock_channel_pair_for_test(
        &mut self,
    ) -> (std::sync::mpsc::Sender<DeskEventEnvelope>, Receiver<DeskCmd>) {
        let (cmd_tx, cmd_rx) = channel();
        let (evt_tx, evt_rx) = channel::<DeskEventEnvelope>();
        self.state.handle = Some(DeskBridgeHandle { cmd_tx, evt_rx });
        (evt_tx, cmd_rx)
    }

    pub fn current_config_gen_for_test(&self) -> u64 {
        self.state.config_gen.capture()
    }

    pub fn set_sync_cursor_for_test(&mut self, cursor: i64) {
        self.state.safety.set_sync_cursor_monotonic(cursor);
    }

    pub fn sync_catchup_pending_for_test(&self) -> bool {
        self.state.sync_catchup_pending
    }

    pub fn sse_replay_remaining_for_test(&self) -> usize {
        self.state.sse_replay_remaining
    }

    pub fn current_ensure_zalo_generation(&self) -> u64 {
        self.state.ensure_zalo_gen.capture()
    }

    pub fn is_ensuring_native_zalo(&self, conv_id: &str) -> bool {
        self.state.ensuring_native_zalo.contains(conv_id)
    }

    pub fn bridge_thread_ids(&self) -> Vec<String> {
        self.state
            .bridge_threads
            .iter()
            .map(|t| t.id.clone())
            .collect()
    }

    pub fn image_cache_len(&self) -> usize {
        self.state.images.len()
    }

    pub fn image_cache_raw_bytes(&self) -> usize {
        self.state.images.total_bytes(desk_image_raw_bytes)
    }

    pub fn current_media_generation(&self) -> u64 {
        self.state.media_gen.capture()
    }

    pub fn cancel_media_generation(&mut self) {
        self.state.media_gen.cancel();
    }

    pub fn open_doc_viewer_loading(&mut self, url: &str, filename: &str) {
        let ext = crate::chat::attachment_file_extension(filename);
        self.state.doc_viewer = Some(DeskDocViewerState {
            url: url.to_string(),
            filename: filename.to_string(),
            ext,
            loading: true,
            parsed: None,
            page_textures: Vec::new(),
            text_mode: false,
            active_sheet: 0,
            error: None,
        });
    }

    pub fn request_previews_for_test(&mut self, url: &str) {
        self.state.open_document_preview(url.into(), "test.csv".into(), "csv".into());
        self.state.open_image_viewer_url(url);
    }

    pub fn apply_event_for_test(&mut self, ctx: &egui::Context, ev: DeskEvent) {
        let config_gen = self.state.config_gen.capture();
        self.state.apply_desk_event_envelope(
            ctx,
            DeskEventEnvelope {
                config_gen,
                event: ev,
            },
        );
    }

    pub fn current_config_generation(&self) -> u64 {
        self.state.config_gen.capture()
    }

    pub fn apply_event_with_config_gen_for_test(
        &mut self,
        ctx: &egui::Context,
        config_gen: u64,
        ev: DeskEvent,
    ) {
        self.state.apply_desk_event_envelope(
            ctx,
            DeskEventEnvelope {
                config_gen,
                event: ev,
            },
        );
    }

    pub fn reconfigure_for_test(
        &mut self,
        base_url: &str,
        api_token: &str,
        sender_name: &str,
        persist_token: bool,
    ) -> Result<(), String> {
        self.state
            .apply_bridge_settings(base_url, api_token, sender_name, persist_token, None)
    }

    pub fn with_settings_for_test(loaded: LoadedDeskSettings) -> Self {
        Self { state: CitiLapDeskState::with_settings(loaded) }
    }

    pub fn active_settings_for_test(&self) -> (&BridgeConfig, &str) {
        (&self.state.cfg, &self.state.sender_name)
    }

    pub fn set_composer_internal_note_mode_for_test(&mut self, is_note: bool) {
        self.state.save_current_note_draft();
        self.state.composer_internal_note_mode = is_note;
        if is_note {
            if let Some(cid) = self.state.safety.selected_conv_id.clone() {
                self.state.load_note_draft(&cid);
            }
        }
    }

    pub fn is_composer_internal_note_mode_for_test(&self) -> bool {
        self.state.composer_internal_note_mode
    }

    pub fn set_note_input_for_test(&mut self, text: &str) {
        self.state.note_input = text.to_string();
        self.state.save_current_note_draft();
    }

    pub fn note_input_for_test(&self) -> &str {
        &self.state.note_input
    }

    pub fn note_draft_for_test(&self, conv_id: &str) -> Option<&str> {
        self.state.note_drafts.get(conv_id).map(|s| s.as_str())
    }

    pub fn draft_text_for_test(&self, conv_id: &str) -> String {
        self.state.safety.draft(conv_id).text
    }

    pub fn submit_internal_note_for_test(&mut self) -> bool {
        let Some(conv_id) = self.state.safety.selected_conv_id.clone() else {
            return false;
        };
        let crm_ready = can_mutate_crm(&conv_id)
            && self.state.safety.connected
            && self.state.safety.bootstrap_loaded;
        let txt = self.state.note_input.trim().to_string();
        if !crm_ready || txt.is_empty() {
            return false;
        }
        self.state.note_input.clear();
        self.state.note_drafts.remove(&conv_id);
        if let Some(h) = &self.state.handle {
            let _ = h.cmd_tx.send(DeskCmd::AddNote {
                conv_id,
                note_text: txt,
                author: self.state.sender_name.clone(),
            });
            return true;
        }
        false
    }

    pub fn set_account_filter_for_test(&mut self, account_id: &str) {
        self.state.account_filter = account_id.to_string();
        self.state.rebuild_unified_threads();
    }

    pub fn account_filter_for_test(&self) -> &str {
        &self.state.account_filter
    }

    pub fn apply_saved_view_for_test(&mut self, sv: &DeskSavedView) {
        self.state.apply_saved_view_filters(&sv.filters);
        self.state.rebuild_unified_threads();
    }

    pub fn sanitize_filters_for_test(&mut self) -> bool {
        let dropped = self.state.sanitize_active_filters_against_accounts();
        self.state.rebuild_unified_threads();
        dropped
    }

    pub fn last_composer_layout_for_test(
        &self,
    ) -> (Option<Rect>, Option<Rect>, Option<Rect>, Option<Rect>) {
        self.state.last_composer_rects
    }

    pub fn render_full_desk_with_zalo_for_test(
        &mut self,
        ui: &mut egui::Ui,
        zalo_logged_in: bool,
        zalo_user_name: &str,
    ) {
        let pal = match ui.ctx().theme() {
            egui::Theme::Dark => ThemePalette::dark(),
            egui::Theme::Light => ThemePalette::light(),
        };
        self.state
            .render_mode_strip(ui, &pal, zalo_logged_in, zalo_user_name);
        self.state.render_panels(ui, &pal);
    }

    pub fn set_who_counts_for_test(&mut self, counts: DeskWhoCounts) {
        self.state.who_counts = counts;
    }

    pub fn set_unfiltered_who_counts_for_test(&mut self, counts: DeskWhoCounts) {
        self.state.unfiltered_who_counts = Some(counts);
    }

    pub fn set_channel_filter_for_test(&mut self, channel: &str) {
        self.state.channel_filter = channel.to_string();
        self.state.rebuild_unified_threads();
    }

    pub fn set_search_query_for_test(&mut self, query: &str) {
        self.state.search_query = query.to_string();
        self.state.rebuild_unified_threads();
    }

    pub fn begin_filter_fetch_for_test(&mut self) -> u64 {
        self.state.bridge_total = None;
        self.state.bridge_threads_match_current_query = false;
        self.state.rebuild_unified_threads();
        self.state.safety.begin_fetch_threads(true)
    }

    pub fn apply_threads_response_for_test(
        &mut self,
        request_seq: u64,
        response: crate::citilap_bridge::DeskThreadsResponse,
    ) -> bool {
        if self.state.safety.apply_threads_loaded(request_seq, false, &response) {
            if !self.state.has_active_filters() {
                self.state.unfiltered_who_counts = Some(response.who_counts.clone());
            }
            self.state.bridge_threads_match_current_query = true;
            self.state.bridge_total = Some(response.total);
            self.state.who_counts = response.who_counts;
            self.state.filter_counts = response.filter_counts;
            self.state.channel_counts = response.channel_counts;
            self.state.account_counts = response.account_counts;
            self.state.bridge_threads = response.threads;
            self.state.rebuild_unified_threads();
            true
        } else {
            false
        }
    }

    pub fn trigger_search_jump_for_test(&mut self, conv_id: &str, msg_id: &str) {
        self.state.quote_jump = Some(DeskQuoteJump {
            conv_id: conv_id.to_string(),
            target_msg_id: Some(msg_id.to_string()),
            target_ref: None,
            highlight_until_secs: 999_999.0,
            scroll_pending: true,
            pages_loaded: 0,
        });
    }

    pub fn chat_scroll_metrics_for_test(&self) -> Option<(String, f32, f32)> {
        self.state.chat_prev_scroll_metrics.clone()
    }

    pub fn is_chat_at_bottom_for_test(&self, conv_id: &str) -> bool {
        self.state.chat_at_bottom.get(conv_id).copied().unwrap_or(true)
    }

    pub fn selected_conv_id_for_test(&self) -> Option<&str> {
        self.state.safety.selected_conv_id.as_deref()
    }

    pub fn seed_catalog_for_test(&mut self, items: Vec<DeskCatalogItem>) {
        self.state.catalog_items = items;
    }

    pub fn set_catalog_stale_for_test(&mut self, stale: bool) {
        self.state.catalog_stale = stale;
    }

    pub fn set_current_user_for_test(&mut self, user: Option<DeskCurrentUser>) {
        self.state.current_user = user;
    }

    pub fn selected_call_target_for_test(&self) -> Result<DeskZaloCallTarget, DeskZaloCallBlockReason> {
        self.state.resolve_selected_zalo_call_target(true, "888001", false, false, &HashSet::new())
    }

    pub fn active_sales_context(&self) -> Option<&DeskSalesContextResponse> {
        self.state.safety.active_sales_context.as_ref()
    }

    pub fn sales_context_req_seq(&self) -> u64 {
        self.state.safety.sales_context_req_seq
    }

    pub fn sales_compare_result(&self) -> Option<&DeskSalesCompareResponse> {
        self.state.sales_compare_result.as_ref()
    }

    pub fn sales_installment_result(&self) -> Option<&DeskSalesInstallmentResponse> {
        self.state.sales_installment_result.as_ref()
    }

    pub fn pick_order_sku_for_test(&mut self, previous: &str, next: &str) -> bool {
        self.state.sales_draft_sku = previous.to_string();
        self.state.sales_create_key = Some("pending_key".into());
        self.state.pick_order_sku(next.to_string());
        self.state.sales_create_key.is_some()
    }

    pub fn sales_draft_editing_id(&self) -> Option<&str> {
        self.state.sales_draft_editing_id.as_deref()
    }

    pub fn set_sales_draft_editing_id_for_test(&mut self, draft_id: Option<&str>) {
        self.state.sales_draft_editing_id = draft_id.map(str::to_string);
    }

    pub fn sales_reconfirm_notice(&self) -> Option<&DeskSalesErrorDetail> {
        self.state.sales_draft_reconfirm_notice.as_ref()
    }

    pub fn begin_sales_mutation_for_test(&mut self, key: &str) -> bool {
        self.state.safety.begin_sales_mutation(key)
    }

    pub fn is_sales_mutation_in_flight_for_test(&self, key: &str) -> bool {
        self.state.safety.is_sales_mutation_in_flight(key)
    }

    pub fn render_catalog_for_test(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::dark();
        egui::CentralPanel::default().show(ui, |ui| {
            self.state.render_right_catalog(ui, &pal);
        });
    }

    pub fn loading_avatars_len(&self) -> usize {
        self.state.loading_avatars.len()
    }

    pub fn insert_loading_avatar_for_test(&mut self, url: &str) -> u64 {
        let gen_id = self.state.avatar_gen.capture();
        self.state.loading_avatars.insert(url.to_string(), gen_id);
        gen_id
    }

    pub fn fallback_poll_in_flight(&self) -> bool {
        self.state.fallback_poll_in_flight
    }

    pub fn bootstrap_loaded(&self) -> bool {
        self.state.safety.bootstrap_loaded
    }

    pub fn stop_all(&self) -> bool {
        self.state.safety.stop_all
    }

    pub fn is_uncertain_blocked(&self, conv_id: &str) -> bool {
        self.state.safety.is_uncertain_blocked(conv_id)
    }

    pub fn set_base_url(&mut self, base_url: &str) {
        self.state.cfg.base_url = base_url.to_string();
    }

    pub fn doc_viewer_loading_and_error(&self) -> Option<(bool, Option<&str>)> {
        self.state
            .doc_viewer
            .as_ref()
            .map(|v| (v.loading, v.error.as_deref()))
    }

    pub fn image_viewer_state(&self) -> Option<&DeskImageViewerState> {
        self.state.image_viewer.as_ref()
    }

    pub fn draft_text(&self, conv_id: &str) -> String {
        self.state.safety.draft(conv_id).text
    }

    pub fn deselect_active_thread(&mut self) {
        self.state.deselect_active_thread();
    }

    pub fn messages_initial_load_failed(&self) -> bool {
        self.state.messages_initial_load_failed
    }

    pub fn check_cache_age_for_test(&mut self, ctx: &egui::Context, seconds: i64) {
        if let Some(start) = self.state.cache_verified_at {
            let delta = std::time::Duration::from_secs(seconds.unsigned_abs());
            let now = if seconds < 0 { start - delta } else { start + delta };
            self.state.check_cache_lease(ctx, now);
        }
    }

    pub fn set_local_cache_for_test(&mut self, store: DeskLocalCacheStore) {
        self.state.local_cache = Some(store);
    }

    pub fn active_cache_scope_for_test(&self) -> Option<&DeskCacheScope> {
        self.state.active_cache_scope.as_ref()
    }

    pub fn current_user_id_for_test(&self) -> Option<&str> {
        self.state.current_user.as_ref().map(|u| u.user_id.as_str())
    }

    pub fn bridge_threads_len_for_test(&self) -> usize {
        self.state.bridge_threads.len()
    }

    pub fn status_banner_for_test(&self) -> (&str, bool) {
        (&self.state.status_banner, self.state.status_is_error)
    }

    pub fn config_gen_for_test(&self) -> u64 {
        self.state.config_gen.capture()
    }

    pub fn order_code_input(&self) -> &str {
        &self.state.order_code_input
    }

    pub fn set_order_code_input(&mut self, value: &str) {
        self.state.order_code_input = value.to_string();
    }

    pub fn note_input(&self) -> &str {
        &self.state.note_input
    }

    pub fn set_note_input(&mut self, value: &str) {
        self.state.note_input = value.to_string();
    }

    pub fn has_older_scroll_anchor(&self, conv_id: &str, msg_id: &str) -> bool {
        self.state
            .older_scroll_anchor
            .as_ref()
            .is_some_and(|(c, m)| c == conv_id && m == msg_id)
    }

    pub fn set_scrolled_up_visible_anchor_for_test(&mut self, conv_id: &str, msg_id: &str) {
        self.state.chat_at_bottom.insert(conv_id.to_string(), false);
        self.state.first_visible_msg_id = Some((conv_id.to_string(), msg_id.to_string()));
    }

    pub fn trigger_quote_jump_for_test(
        &mut self,
        conv_id: &str,
        origin_msg_id: &str,
        target_msg_id: Option<&str>,
        target_ref: Option<serde_json::Value>,
    ) {
        self.state.quote_jump = Some(DeskQuoteJump {
            conv_id: conv_id.to_string(),
            target_msg_id: target_msg_id.map(str::to_string),
            target_ref,
            highlight_until_secs: 9999.0,
            scroll_pending: true,
            pages_loaded: 0,
        });
        self.state.quote_jump_return = Some((conv_id.to_string(), origin_msg_id.to_string()));
    }

    pub fn quote_jump_target_for_test(&self) -> Option<&str> {
        self.state
            .quote_jump
            .as_ref()
            .and_then(|j| j.target_msg_id.as_deref())
    }

    pub fn quote_jump_return_for_test(&self) -> Option<(&str, &str)> {
        self.state
            .quote_jump_return
            .as_ref()
            .map(|(c, m)| (c.as_str(), m.as_str()))
    }

    pub fn trigger_quote_return_for_test(&mut self, conv_id: &str) -> bool {
        if let Some((cid, origin_id)) = self.state.quote_jump_return.take() {
            if cid == conv_id {
                self.state.quote_jump = Some(DeskQuoteJump {
                    conv_id: cid,
                    target_msg_id: Some(origin_id),
                    target_ref: None,
                    highlight_until_secs: 9999.0,
                    scroll_pending: true,
                    pages_loaded: 0,
                });
                return true;
            }
        }
        false
    }

    pub fn set_composer_ime_composing_for_test(&mut self, active: bool) {
        self.state.composer_ime_composing = active;
    }

    pub fn is_composer_ime_composing_for_test(&self) -> bool {
        self.state.composer_ime_composing
    }

    pub fn delta_catchup_steps(&self) -> u8 {
        self.state.delta_catchup_steps
    }

    pub fn pending_send_after_ensure(&self) -> Option<&str> {
        self.state.pending_send_after_ensure.as_deref()
    }

    pub fn resolving_uncertain_len(&self) -> usize {
        self.state.resolving_uncertain.len()
    }

    pub fn pending_zalo_actions_len(&self) -> usize {
        self.state.pending_zalo_actions.len()
    }

    pub fn is_saved_in_session_for_test(&self, mid: &str) -> bool {
        self.state.safety.active_conv.as_ref().is_some_and(|conv| {
            self.state.private_marks.get(&(conv.account_id.clone(), conv.id.clone()))
                .and_then(|marks| marks.get(mid)) == Some(&MessageIntent::Save)
        })
    }


    pub fn set_native_zalo_call_runtime(
        &mut self,
        account_switch_in_flight: bool,
        has_active_call: bool,
    ) {
        self.state
            .set_native_zalo_call_runtime(account_switch_in_flight, has_active_call);
    }

    pub fn messages_has_more_older(&self) -> bool {
        self.state.safety.messages_has_more_older
    }

    pub fn messages_older_cursor(&self) -> Option<&str> {
        self.state.safety.messages_older_cursor.as_deref()
    }

    pub fn messages_latest_cursor(&self) -> Option<&str> {
        self.state.safety.messages_latest_cursor.as_deref()
    }

    pub fn poll_events_at_for_test(&mut self, ctx: &egui::Context, now_secs: f64) {
        self.state.poll_events(ctx, now_secs);
    }

    pub fn sse_connected(&self) -> bool {
        self.state.sse_connected
    }

    pub fn pending_cancel_confirm(&self) -> Option<(&str, &str)> {
        self.state
            .pending_cancel_task_confirm
            .as_ref()
            .map(|(c, t)| (c.as_str(), t.as_str()))
    }

    pub fn pending_zalo_push_count(&self) -> usize {
        self.state
            .zalo_push_queue
            .as_ref()
            .map_or(0, DurableZaloPushQueue::pending_count)
    }

    pub fn set_zalo_push_queue_root_for_test(&mut self, root: std::path::PathBuf) {
        self.state.zalo_push_queue_root = Some(root);
        self.state.zalo_push_queue = None;
        self.state.ensure_zalo_push_queue_for_active_scope();
    }

    pub fn set_zalo_native_db_path_for_test(&mut self, db_path: std::path::PathBuf) {
        self.state.zalo_native_db_path_override = Some(db_path);
    }

    pub fn durable_zalo_unacked_count(&self) -> usize {
        self.state
            .zalo_push_queue
            .as_ref()
            .map_or(0, DurableZaloPushQueue::total_unacked_count)
    }

    pub fn durable_zalo_in_flight_count(&self) -> usize {
        self.state
            .zalo_push_queue
            .as_ref()
            .map_or(0, DurableZaloPushQueue::in_flight_count)
    }

    pub fn durable_zalo_quarantined_count(&self) -> usize {
        self.state
            .zalo_push_queue
            .as_ref()
            .map_or(0, DurableZaloPushQueue::quarantined_count)
    }

    pub fn zalo_push_diagnostics(&self) -> Vec<ZaloPushDiagnostic> {
        self.state
            .zalo_push_queue
            .as_ref()
            .map_or_else(Vec::new, DurableZaloPushQueue::diagnostics)
    }

    pub fn is_zalo_push_paused_for_auth(&self) -> bool {
        self.state
            .zalo_push_queue
            .as_ref()
            .is_some_and(DurableZaloPushQueue::is_paused_for_auth)
    }

    pub fn next_zalo_push_retry_at_for_test(&self) -> Option<f64> {
        self.state.next_zalo_push_retry_at
    }

    pub fn set_error_for_test(&mut self, msg: &str) {
        self.state.set_error(msg.to_string());
    }

    pub fn flush_zalo_push_queue_for_test(&mut self) {
        self.state.flush_pending_zalo_pushes();
    }

    pub fn ensure_zalo_push_queue_for_uin_for_test(&mut self, uin: &str) {
        let _ = self.state.ensure_zalo_push_queue_for_uin(uin);
    }

    pub fn in_flight_prior_zalo_queues_len_for_test(&self) -> usize {
        self.state.in_flight_prior_zalo_queues.len()
    }

    pub fn active_conv_marked_unread_manually(&self) -> Option<bool> {
        self.state
            .safety
            .active_conv
            .as_ref()
            .map(|c| c.marked_unread_manually)
    }

    pub fn poll_events_for_test(&mut self, ctx: &egui::Context, now_secs: f64) {
        self.state.poll_events(ctx, now_secs);
    }

    pub fn pending_uncertain_request_id(&self, conv_id: &str) -> Option<String> {
        self.state.safety.pending_uncertain_request_id(conv_id)
    }

    pub fn set_api_token(&mut self, token: &str) {
        self.state.cfg.api_token = token.to_string();
    }

    pub fn push_live_zalo_for_test(
        &mut self,
        ctx: &egui::Context,
        uin: &str,
        updates: &[Thread],
        existing_threads: &[Thread],
        hidden_ids: &HashSet<String>,
    ) {
        self.state
            .push_live_zalo_threads(ctx, uin, updates, existing_threads, hidden_ids);
    }

    pub fn render_full_desk(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::dark();
        self.state.render_mode_strip(ui, &pal, false, "");
        self.state.render_panels(ui, &pal);
    }
}

#[doc(hidden)]
pub fn render_desk_health_for_test(
    ctx: &egui::Context,
    health: DeskHealthResponse,
    safety: DeskSafetyState,
) {
    let mut desk = CitiLapDeskState::with_settings(Default::default());
    desk.safety = safety;
    desk.health = Some(health);
    desk.show_health = true;
    let pal = ThemePalette::dark();
    desk.render_health_window(ctx, &pal);
}

#[cfg(test)]
#[test]
fn translation_session_requires_live_master_and_full_native_workspace() {
    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        let (mut desk, commands) = DeskRuntimeModeTestHarness::new(Default::default(), mode);
        desk.apply_bootstrap(DeskBootstrap {
            ok: true, stop_all: false, host_authorized: true,
            current_user: Some(DeskCurrentUser { is_master_token: true, ..Default::default() }),
            ..Default::default()
        });
        assert!(desk.state.translation_session().is_none());
        desk.state.mode = DeskWorkspaceMode::ZaloNative;
        assert_eq!(desk.state.translation_session().is_some(), mode.is_host());
        let pending = desk.state.translation_session().map(|guard| (guard.clone(), guard.capture()));
        desk.state.apply_desk_event_envelope(&egui::Context::default(), DeskEventEnvelope {
            config_gen: desk.state.config_gen.capture(),
            event: DeskEvent::HealthLoaded(Box::new(crate::citilap_bridge::DeskHealthResponse {
                stop_all: true, ..Default::default()
            })),
        });
        assert!(desk.state.translation_session().is_none());
        desk.state.safety.stop_all = false;
        if let Some((guard, generation)) = pending {
            assert!(!guard.is_current(generation), "clearing STOP_ALL cannot revive consent");
        }
        desk.state.composer_internal_note_mode = true;
        assert!(desk.state.translation_session().is_none());
        desk.state.composer_internal_note_mode = false;
        desk.state.auth_revoked = true;
        assert!(desk.state.translation_session().is_none());
        desk.state.auth_revoked = false;
        desk.state.current_user = Some(DeskCurrentUser::default());
        assert!(desk.state.translation_session().is_none());
        assert!(commands.try_recv().is_err());
    }
}

impl CitiLapDeskState {
    pub fn new() -> Self {
        Self::new_with_mode(DeskRuntimeMode::Host)
    }

    pub fn new_with_mode(runtime_mode: DeskRuntimeMode) -> Self {
        Self::with_settings_and_mode(load_persisted_desk_settings_with_source(), runtime_mode)
    }

    fn with_settings(loaded: LoadedDeskSettings) -> Self {
        Self::with_settings_and_mode(loaded, DeskRuntimeMode::Host)
    }

    fn with_settings_and_mode(loaded: LoadedDeskSettings, runtime_mode: DeskRuntimeMode) -> Self {
        let LoadedDeskSettings {
            mut cfg,
            sender_name,
            mut token_from_ambient,
            error,
            path,
            preserve_file,
            desk_mode: _,
            has_explicit_base_url,
        } = loaded;
        if runtime_mode.is_client() && !has_explicit_base_url {
            cfg.base_url.clear();
            cfg.api_token.zeroize();
            token_from_ambient = false;
        }
        let (local_evt_tx, local_evt_rx) = channel();
        let local_cache = DeskLocalCacheStore::default_store();
        let zalo_push_queue_root = if runtime_mode.is_host() {
            path.as_deref()
                .and_then(std::path::Path::parent)
                .map(|p| p.join("desk_zalo_push_queue"))
        } else {
            None
        };
        let state = Self {
            mode: DeskWorkspaceMode::Omnichannel,
            remember_token: cfg!(windows) && !token_from_ambient && !cfg.api_token.is_empty(),
            cfg,
            safety: DeskSafetyState::new(),
            handle: None,
            channel_filter: String::new(),
            account_filter: String::new(),
            peer_filter: String::new(),
            handoff_filter: String::new(),
            outcome_filter: String::new(),
            who_filter: String::new(),
            bucket_filter: String::new(),
            search_query: String::new(),
            unread_only: false,
            accounts: Vec::new(),
            authorized_accounts_loaded: false,
            last_composer_rects: (None, None, None, None),
            connections: Vec::new(),
            health: None,
            health_loading: false,
            phone_dialog: None,
            phone_seq: 0,
            chat_dialog: None,
            chat_seq: 0,
            health_error: String::new(),
            who_counts: DeskWhoCounts::default(),
            unfiltered_who_counts: None,
            pending_search_debounce_at: None,
            filter_counts: DeskFilterCounts::default(),
            channel_counts: HashMap::new(),
            account_counts: HashMap::new(),
            assignable_users: Vec::new(),
            saved_views_cache: DeskSavedViewsCache::new(),
            save_view_name_input: String::new(),
            show_channel_rail: false,
            composer_internal_note_mode: false,
            custom_tag_input: String::new(),
            bulk_selected_ids: HashSet::new(),
            bulk_target_user_id: "__owner__".to_string(),
            bulk_confirm_open: false,
            bulk_in_flight: false,
            bulk_conflicts: Vec::new(),
            bridge_threads: Vec::new(),
            bridge_thread_cache: DeskBoundedLru::new(MAX_BRIDGE_THREAD_CACHE_ENTRIES),
            bridge_threads_match_current_query: false,
            threads: Vec::new(),
            native_zalo: NativeZaloSnapshot::default(),
            narrow_list: false,
            crm_collapsed: false,
            bridge_total: None,
            tags: Vec::new(),
            notes: Vec::new(),
            preset_tags: Vec::new(),
            quick_replies: Vec::new(),
            sender_name,
            note_input: String::new(),
            note_drafts: HashMap::new(),
            manual_link_target_input: String::new(),
            manual_link_note_input: String::new(),
            order_code_input: String::new(),
            right_tab: RightPanelTab::Crm,
            catalog_query: String::new(),
            catalog_items: Vec::new(),
            catalog_stale: false,
            sales_compare_sku_a: String::new(),
            sales_compare_sku_b: String::new(),
            sales_compare_result: None,
            sales_installment_sku: String::new(),
            sales_installment_down_pct: 20,
            sales_installment_result: None,
            sales_draft_editing_id: None,
            sales_create_key: None,
            sales_edit_version: None,
            sales_draft_sku: String::new(),
            sales_draft_qty: 1,
            sales_draft_deposit_input: "0".to_string(),
            sales_draft_payment: "COD".to_string(),
            sales_draft_down_pct: 20,
            sales_draft_months: 6,
            sales_draft_delivery: "SHOWROOM".to_string(),
            sales_draft_address: String::new(),
            sales_draft_note: String::new(),
            sales_draft_confirm_checked: HashMap::new(),
            sales_draft_reconfirm_notice: None,
            sales_appt_time: String::new(),
            sales_appt_location: "Showroom HN: 23/40 Tạ Quang Bửu".to_string(),
            sales_appt_purpose: "TEST_MACHINE".to_string(),
            sales_appt_sku: String::new(),
            sales_appt_note: String::new(),
            media_folders: Vec::new(),
            media_assets: Vec::new(),
            active_media_folder: String::new(),
            zalo_dedup: DeskZaloDedupCache::new(),
            settings: None,
            settings_path: path,
            preserve_settings_file: preserve_file,
            settings_error: error,
            show_health: false,
            show_details: false,
            config_gen: RequestGeneration::default(),
            translation_gen: RequestGeneration::default(),
            media_gen: RequestGeneration::default(),
            avatar_gen: RequestGeneration::default(),
            ensure_zalo_gen: RequestGeneration::default(),
            images: DeskBoundedLru::new(MAX_IMAGE_CACHE_ENTRIES),
            avatars: DeskBoundedLru::new(DESK_RUNTIME_AVATAR_CACHE_ENTRIES),
            loading_avatars: HashMap::new(),
            pending_threads_refresh: false,
            refresh_window: 0,
            pending_zalo_actions: Vec::new(),
            native_account_switch_in_flight: false,
            native_has_active_call: false,
            ensuring_native_zalo: HashSet::new(),
            token_from_ambient,
            auto_bound_uins: HashSet::new(),
            auto_bind_in_flight_uins: HashSet::new(),
            auto_bind_conflict_errors: HashMap::new(),
            resolving_uncertain: HashSet::new(),
            pending_cancel_task_confirm: None,
            pending_send_after_ensure: None,
            delta_catchup_steps: 0,
            delta_catchup_fallback_used: false,
            sync_catchup_steps: 0,
            sync_catchup_pending: false,
            sync_live_high: 0,
            replay_last_seen: 0,
            sse_replay_remaining: 0,
            sse_replay_has_more: false,
            sse_replay_next_cursor: None,
            sse_connected: false,
            fallback_poll_in_flight: false,
            fallback_poll_fail_streak: 0,
            next_fallback_poll_at: None,
            fallback_recovery_refresh_needed: false,
            zalo_push_queue: None,
            in_flight_prior_zalo_queues: HashMap::new(),
            zalo_push_queue_root,
            zalo_native_db_path_override: None,
            next_zalo_push_retry_at: None,
            zalo_push_had_issue: false,
            status_banner_is_zalo_push: false,
            messages_initial_load_failed: false,
            snap_chat_bottom_conv: None,
            snap_chat_bottom_frames: 0,
            chat_scroll_anchor: None,
            chat_prev_scroll_metrics: None,
            pending_chat_scroll_offset: None,
            older_scroll_anchor: None,
            first_visible_msg_id: None,
            chat_at_bottom: HashMap::new(),
            unseen_while_scrolled_up: HashMap::new(),
            last_visible_mark_read_key: None,
            image_viewer: None,
            expanded_albums: HashSet::new(),
            doc_viewer: None,
            embedded_conv: None,
            embedded_rect: None,
            chat_search: None,
            quote_jump: None,
            private_marks: HashMap::new(),
            quote_jump_return: None,
            composer_ime_composing: false,
            emoji_popover_open: false,
            attach_menu_open: false,
            pending_local_attachments: HashMap::new(),
            local_evt_tx,
            local_evt_rx,
            uploads: HashMap::new(),
            new_unread: false,
            status_banner: String::new(),
            status_banner_expires_at: None,
            status_banner_pending_ttl: None,
            status_is_error: false,
            text_paste_gate: messages::ClipboardPasteGate::default(),
            last_win32_os_paste_secs: None,
            current_user: None,
            cache_verified_at: None,
            cache_last_attempt_age: None,
            auth_revoked: false,
            active_cache_scope: None,
            last_typing_presence_at: None,
            last_view_presence_at: None,
            zalo_relay_in_flight: false,
            next_zalo_relay_poll_at: None,
            local_cache,
            runtime_mode,
            server_host_authorized: false,
            server_role: String::new(),
        };
        state
    }

    pub fn runtime_mode(&self) -> DeskRuntimeMode {
        self.runtime_mode
    }

    pub fn host_status_overview(&self) -> HostStatusOverview {
        let (q_pending, q_in_flight, q_quarantined, q_auth_paused, q_last_err) =
            if let Some(q) = self.zalo_push_queue.as_ref() {
                let last_err = q
                    .diagnostics()
                    .last()
                    .map(|d| d.code.clone())
                    .unwrap_or_default();
                (
                    q.pending_count(),
                    q.in_flight_count(),
                    q.quarantined_count(),
                    q.is_paused_for_auth(),
                    last_err,
                )
            } else {
                (0, 0, 0, false, String::new())
            };
        build_host_status_overview(&HostStatusInput {
            base_url: &self.cfg.base_url,
            has_token: !self.cfg.api_token.trim().is_empty(),
            connected: self.safety.connected,
            bootstrap_loaded: self.safety.bootstrap_loaded,
            stop_all: self.safety.stop_all,
            native_zalo: &self.native_zalo,
            connections: &self.connections,
            auto_bind_conflict_errors: &self.auto_bind_conflict_errors,
            queue_pending: q_pending,
            queue_in_flight: q_in_flight,
            queue_quarantined: q_quarantined,
            queue_auth_paused: q_auth_paused,
            queue_last_error: &q_last_err,
            queue_retry_scheduled: self.next_zalo_push_retry_at.is_some(),
        })
    }

    fn invalidate_sale_session(&mut self, refresh: bool) {
        self.auth_revoked = !refresh;
        self.phone_dialog = None; self.config_gen.cancel();
        self.translation_gen.cancel();
        self.clear_session_caches(true);
        self.current_user = None;
        self.active_cache_scope = None;
        self.server_host_authorized = false;
        self.server_role.clear();
        self.sse_connected = false;
        self.fallback_poll_in_flight = false;
        if refresh {
            self.fallback_recovery_refresh_needed = true;
            if let Some(h) = &self.handle {
                let _ = h.cmd_tx.send(DeskCmd::Configure {
                    cfg: self.cfg.clone(),
                    config_gen: self.config_gen.capture(),
                });
                let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
            }
        }
    }

    fn check_cache_lease(&mut self, ctx: &egui::Context, now: std::time::SystemTime) {
        let Some(verified) = self.cache_verified_at else { return };
        let viewing = self.image_viewer.is_some() || self.doc_viewer.is_some();
        let sale = self.current_user.as_ref().is_some_and(|u| u.role.eq_ignore_ascii_case("SALE"));
        if !sale && !viewing { return; }
        let age = now.duration_since(verified).unwrap_or(std::time::Duration::MAX);
        if sale && age.as_secs() >= 900 {
            self.invalidate_sale_session(true);
            self.set_error("Đã khóa dữ liệu sau 15 phút chưa xác thực lại với máy chủ.".to_string());
        } else {
            let retry_interval = std::time::Duration::from_secs(if viewing { 10 } else { 30 });
            if age.as_secs() >= (if viewing { 10 } else { 600 }) && self.cache_last_attempt_age
                .is_none_or(|last| age.saturating_sub(last) >= retry_interval)
            {
                if let Some(h) = &self.handle {
                    self.cache_last_attempt_age = Some(age);
                    let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                }
            }
            ctx.request_repaint_after(if sale {
                retry_interval.min(std::time::Duration::from_secs(900).saturating_sub(age))
            } else {
                retry_interval
            });
        }
    }

    fn clear_session_caches(&mut self, clear_disk_scope: bool) {
        self.chat_dialog = None;
        self.private_marks.clear();
        self.close_native_workspace();
        self.chat_search = None;
        self.sync_live_high = 0;
        self.sync_catchup_pending = false;
        self.media_gen.cancel();
        self.avatar_gen.cancel();
        self.cache_verified_at = None;
        self.cache_last_attempt_age = None;
        self.preset_tags.clear();
        self.authorized_accounts_loaded = false;
        self.account_filter.clear();
        self.bucket_filter.clear();
        self.search_query.clear();
        self.catalog_query.clear();
        self.bulk_target_user_id.clear();
        self.manual_link_target_input.clear();
        self.manual_link_note_input.clear();
        self.sales_compare_sku_a.clear();
        self.sales_compare_sku_b.clear();
        self.sales_installment_sku.clear();
        self.reset_order_form();
        self.sales_appt_time.clear();
        self.sales_appt_location.clear();
        self.sales_appt_purpose.clear();
        self.sales_appt_sku.clear();
        self.sales_appt_note.clear();
        self.clear_banner();
        self.quick_replies.clear();
        if clear_disk_scope {
            if let (Some(cache), Some(scope)) = (&self.local_cache, &self.active_cache_scope) {
                cache.clear_scope(scope);
            }
        }
        self.safety.clear_session_drafts_and_state();
        self.catalog_stale = false;
        self.sales_compare_result = None;
        self.sales_installment_result = None;
        self.sales_draft_editing_id = None;
        self.sales_draft_confirm_checked.clear();
        self.sales_draft_reconfirm_notice = None;
        self.note_drafts.clear();
        self.note_input.clear();
        self.order_code_input.clear();
        self.saved_views_cache.clear();
        self.save_view_name_input.clear();
        self.bulk_selected_ids.clear();
        self.bulk_confirm_open = false;
        self.bulk_in_flight = false;
        self.bulk_conflicts.clear();
        self.filter_counts = DeskFilterCounts::default();
        self.channel_counts.clear();
        self.account_counts.clear();
        self.assignable_users.clear();
        self.composer_internal_note_mode = false;
        self.custom_tag_input.clear();
        self.images.clear();
        self.avatars.clear();
        self.loading_avatars.clear();
        self.image_viewer = None;
        self.doc_viewer = None;
        self.expanded_albums.clear();
        self.quote_jump = None;
        self.quote_jump_return = None;
        self.first_visible_msg_id = None;
        self.composer_ime_composing = false;
        self.pending_local_attachments.clear();
        self.uploads.clear();
        self.bridge_threads.clear();
        self.bridge_thread_cache.clear();
        self.accounts.clear();
        self.connections.clear();
        self.catalog_items.clear();
        self.media_folders.clear();
        self.media_assets.clear();
        self.active_media_folder.clear();
        self.tags.clear();
        self.notes.clear();
        self.health = None;
        self.health_error.clear();
        self.narrow_list = false;
        self.bridge_total = None;
        self.who_counts = DeskWhoCounts::default();
        self.unfiltered_who_counts = None;
        self.pending_search_debounce_at = None;
        self.chat_scroll_anchor = None;
        self.chat_prev_scroll_metrics = None;
        self.pending_chat_scroll_offset = None;
        self.snap_chat_bottom_frames = 0;
        self.rebuild_unified_threads();
    }

    fn set_notice(&mut self, msg: String) {
        self.status_banner = msg;
        self.status_banner_expires_at = None;
        self.status_banner_pending_ttl = Some(5.0);
        self.status_is_error = false;
        self.status_banner_is_zalo_push = false;
    }

    pub(super) fn set_error(&mut self, msg: String) {
        self.status_banner = msg;
        self.status_banner_expires_at = None;
        self.status_banner_pending_ttl = Some(9.0);
        self.status_is_error = true;
        self.status_banner_is_zalo_push = false;
    }

    fn set_zalo_push_notice(&mut self, msg: String) {
        self.set_notice(msg);
        self.status_banner_is_zalo_push = true;
    }

    fn set_zalo_push_error(&mut self, msg: String) {
        self.set_error(msg);
        self.status_banner_is_zalo_push = true;
    }

    pub(super) fn set_native_zalo_call_runtime(
        &mut self,
        account_switch_in_flight: bool,
        has_active_call: bool,
    ) {
        self.native_account_switch_in_flight = account_switch_in_flight;
        self.native_has_active_call = has_active_call;
    }

    fn save_current_note_draft(&mut self) {
        if let Some(prev_id) = self.safety.selected_conv_id.clone() {
            if self.note_input.trim().is_empty() {
                self.note_drafts.remove(&prev_id);
            } else {
                self.note_drafts.insert(prev_id, self.note_input.clone());
            }
        }
    }

    fn load_note_draft(&mut self, conv_id: &str) {
        self.note_input = self.note_drafts.get(conv_id).cloned().unwrap_or_default();
    }

    /// Drops any active account filter that is no longer authorized once accounts are loaded.
    fn sanitize_active_filters_against_accounts(&mut self) -> bool {
        if self.account_filter.is_empty() || !self.authorized_accounts_loaded {
            return false;
        }
        if self.accounts.iter().any(|a| a.id == self.account_filter) {
            return false;
        }
        self.account_filter.clear();
        self.set_notice("Đã bỏ bộ lọc tài khoản không còn quyền truy cập.".to_string());
        true
    }

    /// Applies saved view filters while dropping any account filter that lost permission.
    fn apply_saved_view_filters(&mut self, filters: &DeskSavedViewFilters) {
        self.channel_filter = filters.channel.clone();
        self.account_filter = filters.account_id.clone();
        self.bucket_filter = filters.bucket.clone();
        self.who_filter = filters.who.clone();
        self.peer_filter = filters.peer.clone();
        self.handoff_filter = filters.handoff.clone();
        self.outcome_filter = filters.outcome.clone();
        self.search_query = filters.q.clone();
        self.unread_only = filters.unread_only;
        self.sanitize_active_filters_against_accounts();
    }

    fn thread_display_name(&self, conv_id: &str) -> Option<String> {
        self.bridge_threads
            .iter()
            .chain(self.bridge_thread_cache.values())
            .find(|t| t.id == conv_id)
            .map(|t| t.customer_name.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn clear_banner(&mut self) {
        self.status_banner.clear();
        self.status_banner_expires_at = None;
        self.status_banner_pending_ttl = None;
        self.status_is_error = false;
    }

    fn has_active_filters(&self) -> bool {
        !self.channel_filter.is_empty()
            || !self.account_filter.is_empty()
            || !self.peer_filter.is_empty()
            || !self.handoff_filter.is_empty()
            || !self.outcome_filter.is_empty()
            || !self.who_filter.is_empty()
            || !self.bucket_filter.is_empty()
            || !self.search_query.trim().is_empty()
            || self.unread_only
    }

    fn rebuild_unified_threads(&mut self) {
        let q = self.current_query(None);
        let queue_confirmed = self.bridge_threads_match_current_query && self.safety.connected;
        if !q.bucket.is_empty() && !queue_confirmed {
            self.threads.clear();
            return;
        }
        let empty_native = NativeZaloSnapshot::default();
        let native_ref = if self.runtime_mode.is_host() {
            &self.native_zalo
        } else {
            &empty_native
        };
        self.threads = build_unified_threads_with_server_filter(
            &self.bridge_threads,
            native_ref,
            &self.connections,
            &self.accounts,
            self.safety.stop_all,
            &q,
            self.bridge_threads_match_current_query && self.safety.connected,
        );
        if self.current_user.as_ref().is_some_and(|u| u.is_master_token) {
            for row in &mut self.threads {
                if let Some(group) = matched_group(row, native_ref, &self.connections) {
                    apply_group_title(row, group);
                }
            }
        }
        if !self.can_view_avatars() {
            for row in &mut self.threads {
                row.avatar_url.clear();
            }
        }
    }

    fn can_view_avatars(&self) -> bool {
        self.current_user.as_ref().is_none_or(|u| u.has_permission("read_attachments"))
    }

    pub(super) fn open_zalo_user_thread(&mut self, uin: &str, thread_id: &str) {
        let clean_uin = uin.trim();
        let clean_tid = thread_id.trim();
        if clean_uin.is_empty() || clean_tid.is_empty() {
            return;
        }
        if !self.channel_filter.is_empty() && !self.channel_filter.eq_ignore_ascii_case("ZALO") {
            self.channel_filter.clear();
        }
        self.search_query.clear();
        self.rebuild_unified_threads();
        let existing_bridge_id = self
            .bridge_threads
            .iter()
            .chain(self.bridge_thread_cache.values())
            .find(|bt| exact_bridge_zalo_match(bt, clean_uin, clean_tid, &self.connections))
            .map(|bt| bt.id.clone());
        let target_id =
            existing_bridge_id.unwrap_or_else(|| make_native_zalo_conv_id(clean_uin, clean_tid));
        self.select_thread(target_id);
        self.dispatch_fetch_threads(true);
    }

    fn hydrate_avatar_from_native(&self, conv: &mut DeskThread) {
        if !self.can_view_avatars() {
            conv.avatar_url.clear();
            return;
        }
        if self.runtime_mode.is_client()
            || !conv.avatar_url.trim().is_empty()
            || !self.native_zalo.logged_in
            || self.native_zalo.user_uin.trim().is_empty()
        {
            return;
        }
        let clean_uin = self.native_zalo.user_uin.trim();
        for raw in &self.native_zalo.threads {
            let tid = raw.id.trim();
            if tid.is_empty()
                || tid == "0"
                || raw.presentation.hidden
                || self.native_zalo.hidden_ids.contains(tid)
            {
                continue;
            }
            if exact_bridge_zalo_match(conv, clean_uin, tid, &self.connections) {
                let av = normalize_native_zalo_avatar_url(raw.avatar.as_deref());
                if !av.is_empty() {
                    conv.avatar_url = av;
                }
                break;
            }
        }
    }

    fn maybe_dispatch_auto_bind_zalo(&mut self) {
        if self.runtime_mode.is_client()
            || !self.safety.connected
            || !self.safety.bootstrap_loaded
            || !self.native_zalo.logged_in
            || (self.current_user.is_some() && !self.server_host_authorized)
        {
            return;
        }
        let clean_uin = self.native_zalo.user_uin.trim().to_string();
        if clean_uin.is_empty()
            || has_enabled_zalo_ctdozlite_connection(&clean_uin, &self.connections)
            || self.auto_bound_uins.contains(&clean_uin)
        {
            return;
        }
        let args: Vec<String> = std::env::args().collect();
        let api_port = crate::data_dir::api_port(&args)
            .filter(|p| (17890..=17909).contains(p))
            .unwrap_or(17890);
        if let Some(h) = &self.handle {
            if h.cmd_tx
                .send(DeskCmd::AutoBindZalo {
                    uin: clean_uin.clone(),
                    display_name: self.native_zalo.user_name.trim().to_string(),
                    api_port,
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    relay_mode: should_use_zalo_relay_mode(&self.cfg.base_url),
                })
                .is_ok()
            {
                self.auto_bound_uins.insert(clean_uin.clone());
                self.auto_bind_in_flight_uins.insert(clean_uin);
            }
        }
    }

    fn maybe_dispatch_ensure_zalo_thread(&mut self, cid: &str) {
        if self.runtime_mode.is_client() {
            return;
        }
        let Some((uin, tid)) = parse_native_zalo_conv_id(cid) else {
            return;
        };
        if !has_enabled_zalo_ctdozlite_connection(uin, &self.connections) {
            self.maybe_dispatch_auto_bind_zalo();
        }
        if !self.safety.connected
            || !has_enabled_zalo_ctdozlite_connection(uin, &self.connections)
            || self.ensuring_native_zalo.contains(cid)
            || !self.native_zalo.logged_in
            || self.native_zalo.user_uin.trim() != uin
            || self.native_zalo.hidden_ids.contains(tid)
        {
            return;
        }
        let Some(raw_thread) = self
            .native_zalo
            .threads
            .iter()
            .find(|t| t.id.trim() == tid && !t.presentation.hidden)
        else {
            return;
        };
        let messages = collect_recent_zalo_ensure_messages(uin, raw_thread, 50);
        if let Some(h) = &self.handle {
            let generation = self.ensure_zalo_gen.capture();
            if h.cmd_tx
                .send(DeskCmd::EnsureZaloThread {
                    native_conv_id: cid.to_string(),
                    generation,
                    uin: uin.to_string(),
                    thread_id: tid.to_string(),
                    thread_name: raw_thread.name.trim().to_string(),
                    is_group: raw_thread.is_group,
                    messages,
                })
                .is_ok()
            {
                self.ensuring_native_zalo.insert(cid.to_string());
            }
        }
    }

    pub fn sync_native_zalo_snapshot(&mut self, snapshot: NativeZaloSnapshot) {
        if self.runtime_mode.is_client() {
            return;
        }
        let prev_uin = self.native_zalo.user_uin.trim().to_string();
        let next_uin = snapshot.user_uin.trim().to_string();
        let logged_out_or_switched =
            !snapshot.logged_in || next_uin.is_empty() || (!prev_uin.is_empty() && prev_uin != next_uin);
        if logged_out_or_switched {
            self.embedded_conv = None;
            self.chat_search = None;
            self.zalo_dedup = DeskZaloDedupCache::new();
            self.avatar_gen.cancel();
            self.ensure_zalo_gen.cancel();
            self.avatars.clear();
            self.loading_avatars.clear();
            self.ensuring_native_zalo.clear();
            self.auto_bound_uins.clear();
            self.auto_bind_in_flight_uins.clear();
            self.auto_bind_conflict_errors.clear();
            self.pending_send_after_ensure = None;
            if let Some(prev_q) = self.zalo_push_queue.take() {
                if prev_q.in_flight_count() > 0 {
                    self.in_flight_prior_zalo_queues
                        .insert(prev_q.scope().clone(), prev_q);
                }
            }
            self.next_zalo_push_retry_at = None;
            self.native_zalo = if snapshot.logged_in && !next_uin.is_empty() {
                snapshot
            } else {
                NativeZaloSnapshot::default()
            };
            self.ensure_zalo_push_queue_for_active_scope();
            if self
                .safety
                .selected_conv_id
                .as_deref()
                .is_some_and(is_native_zalo_conv_id)
            {
                self.deselect_active_thread();
            }
            self.rebuild_unified_threads();
            self.maybe_dispatch_auto_bind_zalo();
            self.flush_pending_zalo_pushes();
            return;
        }
        self.native_zalo = snapshot;
        self.ensure_zalo_push_queue_for_active_scope();
        self.rebuild_unified_threads();
        self.maybe_dispatch_auto_bind_zalo();
        if let Some(sel_id) = self.safety.selected_conv_id.clone() {
            if let Some((uin, tid)) = parse_native_zalo_conv_id(&sel_id) {
                if self.native_zalo.logged_in && self.native_zalo.user_uin.trim() == uin {
                    if let Some((conv, msgs)) = build_native_zalo_thread_and_messages(
                        &self.native_zalo,
                        tid,
                        &self.connections,
                        &self.accounts,
                        self.safety.stop_all,
                    ) {
                        self.safety.active_conv = Some(conv);
                        self.safety.active_messages = msgs;
                    } else {
                        self.deselect_active_thread();
                    }
                } else {
                    self.deselect_active_thread();
                }
            } else if let Some(mut active) = self.safety.active_conv.take() {
                self.hydrate_avatar_from_native(&mut active);
                self.safety.active_conv = Some(active);
            }
        }
    }

    fn dispatch_fetch_threads(&mut self, filters_changed: bool) {
        if filters_changed {
            self.bridge_total = None;
            self.bridge_threads_match_current_query = false;
            self.refresh_window = 0;
            self.pending_threads_refresh = false;
        } else if self.bridge_threads_match_current_query {
            self.refresh_window = self.refresh_window.max(self.bridge_threads.len());
        }
        self.rebuild_unified_threads();
        let request_seq = self.safety.begin_fetch_threads(filters_changed);
        let mut query = self.current_query(None);
        query.refresh_window = self.refresh_window;
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::FetchThreads {
                request_seq,
                query,
                append: false,
            });
        }
    }

    fn dispatch_load_more_threads(&mut self) {
        if let Some((request_seq, cursor)) = self.safety.begin_load_more_threads() {
            let query = self.current_query(Some(cursor));
            let sent = self.handle.as_ref().is_some_and(|h| {
                h.cmd_tx
                    .send(DeskCmd::FetchThreads {
                        request_seq,
                        query,
                        append: true,
                    })
                    .is_ok()
            });
            if !sent {
                self.safety.on_threads_fetch_failed(request_seq, true);
                self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            }
        }
    }

    fn dispatch_refresh_active_messages(&mut self) {
        if self
            .safety
            .selected_conv_id
            .as_deref()
            .is_some_and(is_native_zalo_conv_id)
        {
            return;
        }
        if let Some((conv_id, request_seq, mode)) = self
            .safety
            .begin_delta_refresh_messages(DEFAULT_DELTA_OVERLAP)
        {
            let client_request_id = self.safety.pending_uncertain_request_id(&conv_id);
            if let Some(h) = &self.handle {
                if h.cmd_tx
                    .send(DeskCmd::FetchMessages {
                        conv_id: conv_id.clone(),
                        request_seq,
                        mode: mode.clone(),
                        client_request_id,
                    })
                    .is_err()
                {
                    self.safety
                        .on_messages_fetch_failed(&conv_id, request_seq, &mode);
                    if matches!(mode, DeskMessagesFetchMode::Initial)
                        && self.safety.active_conv.is_none()
                    {
                        self.messages_initial_load_failed = true;
                    }
                    self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
                }
            }
        }
    }

    fn dispatch_load_older_messages(&mut self) {
        if self
            .safety
            .selected_conv_id
            .as_deref()
            .is_some_and(is_native_zalo_conv_id)
        {
            return;
        }
        if let Some((conv_id, request_seq, mode)) = self.safety.begin_load_older_messages() {
            let sent = self.handle.as_ref().is_some_and(|h| {
                h.cmd_tx
                    .send(DeskCmd::FetchMessages {
                        conv_id: conv_id.clone(),
                        request_seq,
                        mode: mode.clone(),
                        client_request_id: None,
                    })
                    .is_ok()
            });
            if !sent {
                self.safety
                    .on_messages_fetch_failed(&conv_id, request_seq, &mode);
                self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            }
        }
    }

    fn dispatch_send_cmd_or_rollback(&mut self, conv_id: &str, cmd: DeskCmd, kind: OutboundActionKind, client_request_id: &str) {
        let sent = self
            .handle
            .as_ref()
            .is_some_and(|h| h.cmd_tx.send(cmd).is_ok());
        if !sent {
            let fail = DeskPostOutcome {
                outcome: DeskDeliveryOutcome::Failed,
                action: String::new(),
                client_request_id: Some(client_request_id.to_string()),
                delivery_status: "failed".to_string(),
                detail: "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                http_status: 0,
                stop_all_triggered: false,
                version_conflict: false,
                message_id: None,
                created_task_id: None,
            };
            let _ = self
                .safety
                .apply_send_result(conv_id, kind, client_request_id, fail);
            self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
        }
    }

    fn dispatch_fetch_health(&mut self) {
        if let Some(h) = &self.handle {
            if h.cmd_tx.send(DeskCmd::FetchHealth).is_ok() {
                self.health_loading = true;
            }
        }
    }

    fn dispatch_fetch_sync(&mut self, after_cursor: i64) {
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::FetchSync {
                query: DeskSyncQuery {
                    after_cursor: after_cursor.max(0),
                    limit: 200,
                    ..Default::default()
                },
            });
        }
    }

    fn mirror_bridge_thread_cache(&mut self, conv_id: &str) {
        if conv_id.is_empty() {
            return;
        }
        if let Some(row) = self
            .bridge_threads
            .iter()
            .find(|t| t.id == conv_id)
            .cloned()
        {
            self.bridge_thread_cache.insert(row.id.clone(), row);
        }
    }

    fn dispatch_full_resync(&mut self) {
        self.sync_catchup_steps = 0;
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
        }
        self.dispatch_fetch_health();
        self.dispatch_fetch_threads(false);
        self.dispatch_refresh_active_messages();
    }

    fn clear_filters(&mut self) {
        self.channel_filter.clear();
        self.account_filter.clear();
        self.peer_filter.clear();
        self.handoff_filter.clear();
        self.outcome_filter.clear();
        self.who_filter.clear();
        self.bucket_filter.clear();
        self.search_query.clear();
        self.unread_only = false;
        self.dispatch_fetch_threads(true);
    }

    fn dispatch_initial_refresh_active_messages(&mut self) {
        if self
            .safety
            .selected_conv_id
            .as_deref()
            .is_some_and(is_native_zalo_conv_id)
        {
            return;
        }
        self.safety.clear_pending_mark_read();
        if let Some((conv_id, request_seq)) = self.safety.begin_refresh_messages() {
            let client_request_id = self.safety.pending_uncertain_request_id(&conv_id);
            let sent = self.handle.as_ref().is_some_and(|h| {
                h.cmd_tx
                    .send(DeskCmd::FetchMessages {
                        conv_id: conv_id.clone(),
                        request_seq,
                        mode: DeskMessagesFetchMode::Initial,
                        client_request_id,
                    })
                    .is_ok()
            });
            if !sent {
                self.safety.on_messages_fetch_failed(
                    &conv_id,
                    request_seq,
                    &DeskMessagesFetchMode::Initial,
                );
                if self.safety.active_conv.is_none() {
                    self.messages_initial_load_failed = true;
                }
                self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            }
        }
    }

    fn native_db_path_for_uin(&self, uin: &str) -> Option<std::path::PathBuf> {
        if let Some(override_path) = self.zalo_native_db_path_override.as_ref() {
            return Some(override_path.clone());
        }
        if self.zalo_push_queue_root.is_some() && !uin.trim().is_empty() {
            return Some(std::path::PathBuf::from(
                crate::store::db_path_for_account(uin.trim()),
            ));
        }
        None
    }

    fn active_zalo_uin(&self) -> Option<String> {
        if self.runtime_mode.is_client() {
            return None;
        }
        if self.native_zalo.logged_in {
            let clean = self.native_zalo.user_uin.trim();
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
        None
    }

    fn ensure_zalo_push_queue_for_uin(&mut self, uin: &str) -> Option<&mut DurableZaloPushQueue> {
        if self.runtime_mode.is_client() {
            return None;
        }
        let scope = ZaloPushQueueScope::from_validated(&self.cfg.base_url, uin)?;
        let needs_open = self
            .zalo_push_queue
            .as_ref()
            .is_none_or(|q| q.scope() != &scope);
        if needs_open {
            if let Some(prev_q) = self.zalo_push_queue.take() {
                if prev_q.in_flight_count() > 0 {
                    self.in_flight_prior_zalo_queues
                        .insert(prev_q.scope().clone(), prev_q);
                }
            }
            let restored = self
                .in_flight_prior_zalo_queues
                .remove(&scope)
                .unwrap_or_else(|| {
                    DurableZaloPushQueue::open_scoped(self.zalo_push_queue_root.as_deref(), scope)
                });
            self.zalo_push_queue = Some(restored);
        }
        self.zalo_push_queue.as_mut()
    }

    fn ensure_zalo_push_queue_for_active_scope(&mut self) {
        if let Some(uin) = self.active_zalo_uin() {
            let _ = self.ensure_zalo_push_queue_for_uin(&uin);
        } else {
            if let Some(prev_q) = self.zalo_push_queue.take() {
                if prev_q.in_flight_count() > 0 {
                    self.in_flight_prior_zalo_queues
                        .insert(prev_q.scope().clone(), prev_q);
                }
            }
        }
    }

    fn reset_zalo_push_retry_and_flush(&mut self) {
        self.ensure_zalo_push_queue_for_active_scope();
        if let Some(q) = self.zalo_push_queue.as_mut() {
            q.reset_retry_budget();
        }
        self.next_zalo_push_retry_at = None;
        self.flush_pending_zalo_pushes();
    }

    fn queue_pending_zalo_pushes(&mut self, uin: &str, messages: Vec<DeskZaloPushMessage>) {
        let clean_uin = uin.trim();
        if clean_uin.is_empty() || messages.is_empty() {
            return;
        }
        if self.active_zalo_uin().as_deref() != Some(clean_uin) {
            return;
        }
        let db_path = self.native_db_path_for_uin(clean_uin);
        if let Some(queue) = self.ensure_zalo_push_queue_for_uin(clean_uin) {
            let _ = queue.enqueue_messages(messages, db_path.as_deref());
        }
    }

    fn flush_pending_zalo_pushes(&mut self) {
        if self.runtime_mode.is_client()
            || !self.safety.connected
            || !self.safety.bootstrap_loaded
            || self.cfg.api_token.trim().is_empty()
        {
            return;
        }
        if self.handle.is_none() {
            return;
        }
        let Some(active_uin) = self.active_zalo_uin() else {
            return;
        };
        let _ = self.ensure_zalo_push_queue_for_uin(&active_uin);
        let Some(scope) = self.zalo_push_queue.as_ref().map(|q| q.scope().clone()) else {
            return;
        };
        if scope.account_uin != active_uin {
            return;
        }
        if !self
            .zalo_push_queue
            .as_ref()
            .is_some_and(|q| q.matches_scope(&self.cfg.base_url, &scope.account_uin))
        {
            return;
        }
        let db_path = self.native_db_path_for_uin(&scope.account_uin);
        let batch = {
            let Some(queue) = self.zalo_push_queue.as_mut() else {
                return;
            };
            queue.take_next_batch(
                now_epoch_ms(),
                DEFAULT_ZALO_PUSH_BATCH_SIZE,
                db_path.as_deref(),
            )
        };
        let Some(batch) = batch else {
            return;
        };
        let sent = self.handle.as_ref().is_some_and(|h| {
            h.cmd_tx
                .send(DeskCmd::PushZaloEvents {
                    uin: scope.account_uin.clone(),
                    messages: batch.messages,
                })
                .is_ok()
        });
        if !sent {
            if let Some(queue) = self.zalo_push_queue.as_mut() {
                queue.rollback_in_flight_to_pending();
            }
        }
    }

    fn dispatch_cancel_stale_task(
        &mut self,
        conv_id: &str,
        task: crate::citilap_bridge::DeskUnresolvedSendTask,
    ) {
        let tid = task.task_id.clone();
        if self.resolving_uncertain.insert(tid.clone()) {
            let sent = self.handle.as_ref().is_some_and(|h| {
                h.cmd_tx
                    .send(DeskCmd::ResolveUncertainTask {
                        conv_id: conv_id.to_string(),
                        task_id: tid.clone(),
                        expected_status: task.status,
                        expected_generation: task.lease_generation,
                        resolution: "CANCELLED_STALE".to_string(),
                        actor_name: normalize_sender_name(&self.sender_name),
                    })
                    .is_ok()
            });
            if !sent {
                self.resolving_uncertain.remove(&tid);
                self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            }
        }
    }

    fn deselect_active_thread(&mut self) {
        self.chat_dialog = None;
        self.embedded_conv = None;
        self.chat_search = None;
        self.save_current_note_draft();
        self.safety.clear_selection();
        self.media_gen.cancel();
        self.images
            .retain(|_, v| !matches!(v, DeskImage::Loading { .. }));
        self.quote_jump = None;
        self.quote_jump_return = None;
        self.older_scroll_anchor = None;
        self.first_visible_msg_id = None;
        self.composer_ime_composing = false;
        self.snap_chat_bottom_conv = None;
        self.snap_chat_bottom_frames = 0;
        self.chat_scroll_anchor = None;
        self.chat_prev_scroll_metrics = None;
        self.pending_chat_scroll_offset = None;
        self.last_visible_mark_read_key = None;
        self.emoji_popover_open = false;
        self.attach_menu_open = false;
        self.pending_cancel_task_confirm = None;
        self.pending_send_after_ensure = None;
        self.messages_initial_load_failed = false;
        self.delta_catchup_steps = 0;
        self.delta_catchup_fallback_used = false;
        self.sync_catchup_steps = 0;
        if self.doc_viewer.as_ref().is_some_and(|d| d.loading) {
            self.doc_viewer = None;
        }
        self.tags.clear();
        self.notes.clear();
        self.order_code_input.clear();
        self.note_input.clear();
    }

    fn pick_order_sku(&mut self, sku: String) {
        if let Some(cid) = self.safety.selected_conv_id.as_deref() {
            if self.safety.is_sales_mutation_in_flight(&format!("draft_create:{cid}")) {
                self.set_error("Đang lưu đơn nháp. Vui lòng chờ trước khi chọn máy khác.".into());
                return;
            }
        }
        if self.sales_draft_editing_id.is_some() {
            self.reset_order_form();
        } else if self.sales_draft_sku.trim() != sku {
            self.sales_create_key = None;
        }
        self.sales_draft_sku = sku;
    }

    fn reset_order_form(&mut self) {
        self.sales_draft_editing_id = None;
        self.sales_create_key = None;
        self.sales_edit_version = None;
        self.sales_draft_sku.clear();
        self.sales_draft_qty = 1;
        self.sales_draft_deposit_input = "0".into();
        self.sales_draft_payment = "COD".into();
        self.sales_draft_down_pct = 20;
        self.sales_draft_months = 6;
        self.sales_draft_delivery = "SHOWROOM".into();
        self.sales_draft_address.clear();
        self.sales_draft_note.clear();
        self.sales_draft_confirm_checked.clear();
        self.sales_draft_reconfirm_notice = None;
    }

    fn select_thread(&mut self, cid: String) {
        self.chat_dialog = None;
        self.narrow_list = false;
        let switched = self.safety.selected_conv_id.as_deref() != Some(cid.as_str());
        if switched {
            self.save_current_note_draft();
            self.embedded_conv = None;
            self.chat_search = None;
            self.media_gen.cancel();
            self.images
                .retain(|_, v| !matches!(v, DeskImage::Loading { .. }));
            self.quote_jump = None;
            self.quote_jump_return = None;
            self.older_scroll_anchor = None;
            self.first_visible_msg_id = None;
            self.composer_ime_composing = false;
            self.snap_chat_bottom_conv = Some(cid.clone());
            self.snap_chat_bottom_frames = 2;
            self.chat_scroll_anchor = None;
            self.chat_prev_scroll_metrics = None;
            self.pending_chat_scroll_offset = None;
            self.chat_at_bottom.insert(cid.clone(), true);
            self.unseen_while_scrolled_up.remove(&cid);
            self.last_visible_mark_read_key = None;
            self.emoji_popover_open = false;
            self.attach_menu_open = false;
            self.pending_cancel_task_confirm = None;
            self.pending_send_after_ensure = None;
            self.messages_initial_load_failed = false;
            self.delta_catchup_steps = 0;
            self.delta_catchup_fallback_used = false;
            if self.doc_viewer.as_ref().is_some_and(|d| d.loading) {
                self.doc_viewer = None;
            }
            self.tags.clear();
            self.notes.clear();
            self.order_code_input.clear();
            self.reset_order_form();
            self.load_note_draft(&cid);
        }
        if let Some((uin, tid)) = parse_native_zalo_conv_id(&cid) {
            let _ = self.safety.select_thread(cid.clone());
            if self.native_zalo.logged_in && self.native_zalo.user_uin.trim() == uin {
                if let Some((conv, msgs)) = build_native_zalo_thread_and_messages(
                    &self.native_zalo,
                    tid,
                    &self.connections,
                    &self.accounts,
                    self.safety.stop_all,
                ) {
                    self.safety.active_conv = Some(conv);
                    self.safety.active_messages = msgs;
                }
            }
            self.maybe_dispatch_ensure_zalo_thread(&cid);
            return;
        }
        let request_seq = self.safety.select_thread(cid.clone());
        if self.safety.active_messages.is_empty() {
            if let (Some(cache), Some(scope)) = (&self.local_cache, &self.active_cache_scope) {
                if let Some(cached) = cache.load_thread_messages_scoped(scope, &cid).filter(|snap| {
                    self.bridge_threads.iter().any(|row| row.id == cid
                        && row.account_id == snap.conversation.account_id)
                }) {
                    let hydrated_conv = self
                        .bridge_threads
                        .iter()
                        .find(|t| t.id == cid)
                        .cloned()
                        .unwrap_or(cached.conversation);
                    if self.safety.active_conv.is_none() {
                        self.safety.active_conv = Some(hydrated_conv);
                    }
                    self.safety.active_messages = cached.messages;
                }
            }
        }
        let client_request_id = self.safety.pending_uncertain_request_id(&cid);
        let sales_req_seq = self.safety.begin_fetch_sales_context();
        let principal_uid = self.current_sales_principal_id();
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::PostPresence {
                conv_id: cid.clone(),
                state: "viewing".to_string(),
            });
            let _ = h.cmd_tx.send(DeskCmd::FetchSalesContext {
                conv_id: cid.clone(),
                request_seq: sales_req_seq,
                principal_user_id: principal_uid,
            });
            if h.cmd_tx
                .send(DeskCmd::FetchMessages {
                    conv_id: cid.clone(),
                    request_seq,
                    mode: DeskMessagesFetchMode::Initial,
                    client_request_id,
                })
                .is_err()
            {
                self.safety.on_messages_fetch_failed(
                    &cid,
                    request_seq,
                    &DeskMessagesFetchMode::Initial,
                );
                if self.safety.active_conv.is_none() {
                    self.messages_initial_load_failed = true;
                }
                self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            }
        }
    }

    fn open_settings(&mut self) {
        self.settings = Some(DeskSettingsDraft {
            base_url: self.cfg.base_url.clone(),
            api_token: Zeroizing::new(if self.token_from_ambient {
                String::new()
            } else {
                self.cfg.api_token.clone()
            }),
            sender_name: self.sender_name.clone(),
            remember_token: self.remember_token,
            error: self.settings_error.map(str::to_owned),
        });
    }

    fn is_new_bridge_token(&self, token: &str) -> bool {
        let token = token.trim();
        !token.is_empty() && !bool::from(token.as_bytes().ct_eq(self.cfg.api_token.as_bytes()))
    }

    fn apply_bridge_settings(
        &mut self,
        next_base_url: &str,
        next_token: &str,
        next_sender_name: &str,
        persist_explicit_token: bool,
        target: Option<&std::path::Path>,
    ) -> Result<(), String> {
        let safe_base = validate_bridge_base_url(next_base_url)
            .map_err(|_| unsafe_bridge_url_vietnamese_error().to_string())?;
        let clean_sender = normalize_sender_name(next_sender_name);
        let same_origin = same_bridge_origin(&self.cfg.base_url, &safe_base);
        let token = next_token.trim();
        let new_token = self.is_new_bridge_token(token);
        if !same_origin && !self.cfg.api_token.is_empty() && !new_token {
            return Err("Đã đổi máy chủ Bridge. Hãy nhập token mới cho máy chủ này.".into());
        }
        let ambient = same_origin && self.token_from_ambient && !new_token;
        let next_cfg = BridgeConfig {
            base_url: safe_base,
            api_token: if ambient {
                self.cfg.api_token.clone()
            } else {
                token.into()
            },
        };
        let remember = persist_explicit_token && !ambient && !token.is_empty();
        if let Some(target) = target.filter(|_| remember || !self.preserve_settings_file) {
            save_persisted_desk_settings_to_path(target, &next_cfg, &clean_sender, remember)?;
            self.preserve_settings_file = false;
        }
        let session_changed = !same_origin || new_token || next_cfg.api_token.trim().is_empty();
        if !session_changed {
            self.save_current_note_draft();
        }
        self.safety.on_reconfigure_for_origin(&self.cfg.base_url, &next_cfg.base_url);
        if session_changed {
            self.clear_session_caches(true);
            self.server_host_authorized = false;
            self.server_role.clear();
            self.current_user = None;
            self.active_cache_scope = None;
            self.last_typing_presence_at = None;
            self.last_view_presence_at = None;
        }
        self.cfg = next_cfg;
        self.auth_revoked = false;
        self.sender_name = clean_sender;
        self.token_from_ambient = ambient;
        self.remember_token = remember;
        self.settings_error = None;
        self.auto_bound_uins.clear();
        self.auto_bind_in_flight_uins.clear();
        self.auto_bind_conflict_errors.clear();
        self.resolving_uncertain.clear();
        self.pending_cancel_task_confirm = None;
        self.pending_send_after_ensure = None;
        self.delta_catchup_steps = 0;
        self.delta_catchup_fallback_used = false;
        self.sync_catchup_steps = 0;
        self.sse_connected = false;
        self.fallback_poll_in_flight = false;
        self.fallback_poll_fail_streak = 0;
        self.next_fallback_poll_at = None;
        self.fallback_recovery_refresh_needed = false;
        self.zalo_push_queue = None;
        self.in_flight_prior_zalo_queues.clear();
        self.next_zalo_push_retry_at = None;
        self.ensure_zalo_push_queue_for_active_scope();
        self.messages_initial_load_failed = false;
        self.snap_chat_bottom_conv = None;
        self.snap_chat_bottom_frames = 0;
        self.chat_scroll_anchor = None;
        self.chat_prev_scroll_metrics = None;
        self.pending_chat_scroll_offset = None;
        self.unfiltered_who_counts = None;
        self.pending_search_debounce_at = None;
        self.older_scroll_anchor = None;
        self.bridge_threads_match_current_query = false;
        self.note_input.clear();
        self.order_code_input.clear();
        self.phone_dialog = None; self.config_gen.cancel();
        self.translation_gen.cancel();
        let next_config_gen = self.config_gen.capture();
        self.media_gen.cancel();
        self.avatar_gen.cancel();
        self.ensure_zalo_gen.cancel();
        self.images.clear();
        self.avatars.clear();
        self.loading_avatars.clear();
        self.pending_threads_refresh = false;
        self.refresh_window = 0;
        self.ensuring_native_zalo.clear();
        self.image_viewer = None;
        self.doc_viewer = None;
        self.expanded_albums.clear();
        self.quote_jump = None;
        self.quote_jump_return = None;
        self.first_visible_msg_id = None;
        self.composer_ime_composing = false;
        self.emoji_popover_open = false;
        self.attach_menu_open = false;
        self.pending_local_attachments.clear();
        self.uploads.clear();
        self.bridge_threads.clear();
        self.bridge_thread_cache.clear();
        self.accounts.clear();
        self.connections.clear();
        self.rebuild_unified_threads();
        self.health = None;
        self.health_error.clear();
        self.health_loading = false;
        self.tags.clear();
        self.notes.clear();
        let req_seq = self.safety.begin_fetch_threads(true);
        let query = self.current_query(None);
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::Configure {
                cfg: self.cfg.clone(),
                config_gen: next_config_gen,
            });
            let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
            self.health_loading = h.cmd_tx.send(DeskCmd::FetchHealth).is_ok();
            let _ = h.cmd_tx.send(DeskCmd::FetchThreads {
                request_seq: req_seq,
                query,
                append: false,
            });
            let _ = h.cmd_tx.send(DeskCmd::SearchCatalog {
                q: self.catalog_query.clone(),
            });
            let _ = h.cmd_tx.send(DeskCmd::FetchMedia {
                folder_id: self.active_media_folder.clone(),
                q: String::new(),
            });
        }
        Ok(())
    }

    fn ensure_started(&mut self, ctx: &egui::Context) {
        if self.handle.is_none() {
            let handle = DeskBridgeHandle::spawn_with_config_generation(
                self.cfg.clone(),
                ctx.clone(),
                self.media_gen.clone(),
                self.avatar_gen.clone(),
                self.config_gen.clone(),
            );
            if let Some(cur) = self.safety.sync_cursor().filter(|&c| c > 0) {
                let _ = handle.cmd_tx.send(DeskCmd::SeedSyncCursor { cursor: cur });
            }
            let _ = handle.cmd_tx.send(DeskCmd::Bootstrap);
            let req_seq = self.safety.begin_fetch_threads(true);
            let _ = handle.cmd_tx.send(DeskCmd::FetchThreads {
                request_seq: req_seq,
                query: self.current_query(None),
                append: false,
            });
            let _ = handle
                .cmd_tx
                .send(DeskCmd::SearchCatalog { q: String::new() });
            let _ = handle.cmd_tx.send(DeskCmd::FetchMedia {
                folder_id: String::new(),
                q: String::new(),
            });
            let _ = handle.cmd_tx.send(DeskCmd::FetchHealth);
            self.health_loading = true;
            self.handle = Some(handle);
        }
    }

    fn current_query(&self, cursor: Option<String>) -> ThreadQuery {
        ThreadQuery {
            refresh_window: 0,
            channel: self.channel_filter.clone(),
            peer: self.peer_filter.clone(),
            account_id: self.account_filter.clone(),
            who: self.who_filter.clone(),
            bucket: self.bucket_filter.clone(),
            handoff: self.handoff_filter.clone(),
            outcome: self.outcome_filter.clone(),
            q: self.search_query.clone(),
            unread_only: self.unread_only,
            cursor,
        }
    }

    pub fn mark_known_zalo_threads(&mut self, uin: &str, threads: &[Thread]) {
        mark_known_zalo_messages(&mut self.zalo_dedup, uin, threads);
    }

    pub fn push_live_zalo_threads(
        &mut self,
        ctx: &egui::Context,
        uin: &str,
        updates: &[Thread],
        existing_threads: &[Thread],
        hidden_ids: &HashSet<String>,
    ) {
        let clean_uin = uin.trim();
        if clean_uin.is_empty() || self.active_zalo_uin().as_deref() != Some(clean_uin) {
            return;
        }
        let messages = collect_live_zalo_push_messages_filtered(
            &mut self.zalo_dedup,
            clean_uin,
            updates,
            existing_threads,
            hidden_ids,
        );
        if messages.is_empty() {
            return;
        }
        self.queue_pending_zalo_pushes(clean_uin, messages);
        if self.cfg.api_token.trim().is_empty() {
            return;
        }
        self.ensure_started(ctx);
        if !self.safety.connected || !self.safety.bootstrap_loaded {
            return;
        }
        self.flush_pending_zalo_pushes();
    }

    fn poll_events(&mut self, ctx: &egui::Context, now_secs: f64) {
        self.check_cache_lease(ctx, std::time::SystemTime::now());
        if let Some(ttl) = self.status_banner_pending_ttl.take() {
            self.status_banner_expires_at = Some(now_secs + ttl);
        }
        if let Some(exp) = self.status_banner_expires_at {
            if now_secs >= exp {
                self.clear_banner();
            }
        }
        let mut local_pending = Vec::new();
        while let Ok(ev) = self.local_evt_rx.try_recv() {
            local_pending.push(ev);
        }
        for ev in local_pending {
            match ev {
                DeskLocalEvent::Notice(msg) => self.set_notice(msg),
                DeskLocalEvent::Error(err) => self.set_error(err),
                DeskLocalEvent::DocParsed {
                    url,
                    generation,
                    parsed,
                } => {
                    if !self.media_gen.is_current(generation) {
                        continue;
                    }
                    if let Some(viewer) = self.doc_viewer.as_mut() {
                        if viewer.url == url {
                            viewer.loading = false;
                            viewer.page_textures.clear();
                            if let Some(doc) = parsed {
                                viewer.text_mode = doc.visual_pages.is_empty();
                                viewer.error = doc.error.clone();
                                viewer.ext = doc.ext.clone();
                                viewer.parsed = Some(doc);
                            } else {
                                viewer.error = Some(
                                    "Không thể phân tích tài liệu (tệp bị lỗi hoặc đã hủy)."
                                        .to_string(),
                                );
                            }
                        }
                    }
                }
            }
        }
        let mut pending = Vec::new();
        if let Some(h) = &self.handle {
            while let Ok(ev) = h.evt_rx.try_recv() {
                pending.push(ev);
            }
        }
        for ev in pending {
            self.apply_desk_event_envelope(ctx, ev);
        }
        if self
            .zalo_push_queue
            .as_ref()
            .is_some_and(|q| {
                q.pending_count() > 0
                    && q.in_flight_count() == 0
                    && !q.is_paused_for_auth()
                    && !q.is_retry_exhausted()
            })
            && self.safety.connected
            && self.safety.bootstrap_loaded
            && !self.cfg.api_token.trim().is_empty()
        {
            let should_try_flush = match self.next_zalo_push_retry_at {
                Some(due) if now_secs >= due => {
                    self.next_zalo_push_retry_at = None;
                    true
                }
                Some(due) => {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                        (due - now_secs).clamp(0.1, 30.0),
                    ));
                    false
                }
                None => true,
            };
            if should_try_flush {
                self.flush_pending_zalo_pushes();
                if let Some(remaining) = self
                    .zalo_push_queue
                    .as_ref()
                    .and_then(|q| q.next_retry_delay_secs(now_epoch_ms()))
                {
                    let wait = remaining.clamp(0.1, 60.0);
                    self.next_zalo_push_retry_at = Some(now_secs + wait);
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                        wait.clamp(0.1, 30.0),
                    ));
                }
            }
        }
        if self.handle.is_some()
            && !self.auth_revoked
            && !self.cfg.api_token.trim().is_empty()
            && validate_bridge_base_url(&self.cfg.base_url).is_ok()
            && (!self.sse_connected || !self.safety.bootstrap_loaded)
            && !self.fallback_poll_in_flight
        {
            let due = match self.next_fallback_poll_at {
                Some(t) => t,
                None => {
                    let wait = next_fallback_poll_secs(
                        self.safety.connected,
                        self.fallback_poll_fail_streak,
                    );
                    let t = now_secs + wait;
                    self.next_fallback_poll_at = Some(t);
                    t
                }
            };
            if now_secs >= due {
                self.next_fallback_poll_at = None;
                if !self.safety.connected || !self.safety.bootstrap_loaded {
                    let sent = self
                        .handle
                        .as_ref()
                        .is_some_and(|h| h.cmd_tx.send(DeskCmd::Bootstrap).is_ok());
                    if sent {
                        self.fallback_poll_in_flight = true;
                        self.fallback_recovery_refresh_needed = true;
                    } else {
                        self.fallback_poll_fail_streak =
                            self.fallback_poll_fail_streak.saturating_add(1);
                        let wait = next_fallback_poll_secs(false, self.fallback_poll_fail_streak);
                        self.next_fallback_poll_at = Some(now_secs + wait);
                    }
                } else {
                    let mut sent_any = false;
                    if !self.safety.threads_loading_more {
                        self.dispatch_fetch_threads(false);
                        sent_any = true;
                    }
                    if self
                        .safety
                        .selected_conv_id
                        .as_deref()
                        .is_some_and(|id| !is_native_zalo_conv_id(id))
                    {
                        self.dispatch_refresh_active_messages();
                        sent_any = true;
                    }
                    if sent_any {
                        self.fallback_poll_in_flight = true;
                    } else {
                        let wait =
                            next_fallback_poll_secs(true, self.fallback_poll_fail_streak);
                        self.next_fallback_poll_at = Some(now_secs + wait);
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    (due - now_secs).clamp(0.25, 30.0),
                ));
            }
        }
    }

    fn apply_desk_event_envelope(&mut self, ctx: &egui::Context, env: DeskEventEnvelope) {
        if !self.config_gen.is_current(env.config_gen) {
            return;
        }
        self.apply_desk_event(ctx, env.event);
        if self.safety.stop_all || !self.can_use_native_workspace() {
            self.translation_gen.cancel();
        }
    }

    fn apply_desk_event(&mut self, ctx: &egui::Context, ev: DeskEvent) {
            match ev {
                DeskEvent::ImageLoaded {
                    url,
                    generation,
                    image,
                    raw_bytes,
                } => {
                    if !self.media_gen.is_current(generation) {
                        return;
                    }
                    let next_entry = match (image, raw_bytes) {
                        (Some(pixels), Some(bytes)) => {
                            let approx_bytes = bytes.len();
                            DeskImage::Ready(DeskReadyImage {
                                texture: ctx.load_texture(
                                    "desk-image",
                                    pixels,
                                    egui::TextureOptions::LINEAR,
                                ),
                                raw_bytes: bytes,
                                approx_bytes,
                            })
                        }
                        _ => DeskImage::Failed,
                    };
                    let became_ready = matches!(next_entry, DeskImage::Ready(_));
                    self.images.insert_with_limits(
                        url,
                        next_entry,
                        MAX_IMAGE_CACHE_RAW_BYTES,
                        |v| !matches!(v, DeskImage::Loading { .. }),
                        desk_image_raw_bytes,
                    );
                    if became_ready {
                        if let Some((cid, anchor_mid)) = self.first_visible_msg_id.clone() {
                            let is_active =
                                self.safety.selected_conv_id.as_deref() == Some(cid.as_str());
                            let at_bottom =
                                self.chat_at_bottom.get(&cid).copied().unwrap_or(true);
                            if is_active && !at_bottom && self.older_scroll_anchor.is_none() {
                                self.older_scroll_anchor = Some((cid, anchor_mid));
                            }
                        }
                    }
                }
                DeskEvent::AvatarLoaded {
                    url,
                    generation,
                    image,
                } => {
                    if self.loading_avatars.get(&url) == Some(&generation) {
                        self.loading_avatars.remove(&url);
                    }
                    if !self.avatar_gen.is_current(generation) {
                        return;
                    }
                    let next_entry = match image {
                        Some(pixels) => {
                            let approx_bytes = pixels.pixels().len().saturating_mul(4);
                            DeskImage::Ready(DeskReadyImage {
                                texture: ctx.load_texture(
                                    "desk-avatar",
                                    pixels,
                                    egui::TextureOptions::LINEAR,
                                ),
                                raw_bytes: Arc::new(Vec::new()),
                                approx_bytes,
                            })
                        }
                        None => DeskImage::Failed,
                    };
                    self.avatars.insert_with_limits(
                        url,
                        next_entry,
                        MAX_AVATAR_CACHE_RAW_BYTES,
                        |v| !matches!(v, DeskImage::Loading { .. }),
                        desk_image_raw_bytes,
                    );
                }
                DeskEvent::AvatarFetchCancelled { url, generation } => {
                    if self.loading_avatars.get(&url) == Some(&generation) {
                        self.loading_avatars.remove(&url);
                    }
                }
                DeskEvent::ImageFetchCancelled { url, generation } => {
                    if matches!(
                        self.images.get(&url),
                        Some(DeskImage::Loading { generation: g }) if *g == generation
                    ) {
                        self.images.remove(&url);
                    }
                }
                DeskEvent::ZaloThreadEnsured {
                    native_conv_id,
                    generation,
                    thread,
                    messages,
                    tags,
                    notes,
                    has_more,
                    next_cursor,
                    latest_cursor,
                    delivery_updates,
                } => {
                    if !self.ensure_zalo_gen.is_current(generation) {
                        return;
                    }
                    self.ensuring_native_zalo.remove(&native_conv_id);
                    let mut thread = *thread;
                    if self.can_view_avatars() && thread.avatar_url.trim().is_empty() {
                        if let Some((uin, tid)) = parse_native_zalo_conv_id(&native_conv_id) {
                            if self.native_zalo.logged_in && self.native_zalo.user_uin.trim() == uin
                            {
                                if let Some(raw) = self
                                    .native_zalo
                                    .threads
                                    .iter()
                                    .find(|t| t.id.trim() == tid && !t.presentation.hidden)
                                {
                                    let av = normalize_native_zalo_avatar_url(raw.avatar.as_deref());
                                    if !av.is_empty() {
                                        thread.avatar_url = av;
                                    }
                                }
                            }
                        }
                    }
                    self.hydrate_avatar_from_native(&mut thread);
                    self.bridge_thread_cache
                        .insert(thread.id.clone(), thread.clone());
                    merge_desk_threads(&mut self.bridge_threads, vec![thread.clone()], true);
                    self.rebuild_unified_threads();
                    let was_pending_send =
                        self.pending_send_after_ensure.as_deref() == Some(native_conv_id.as_str());
                    if was_pending_send {
                        self.pending_send_after_ensure = None;
                    }
                    if self.safety.apply_ensured_zalo_thread_with_pagination(
                        &native_conv_id,
                        thread.clone(),
                        DeskEnsuredThreadPage {
                            messages,
                            has_more,
                            next_cursor,
                            latest_cursor,
                            delivery_updates,
                        },
                    ) {
                        self.order_code_input = thread.order_code.clone();
                        self.tags = tags;
                        self.notes = notes;
                        self.snap_chat_bottom_conv = Some(thread.id.clone());
                        if was_pending_send {
                            match self
                                .safety
                                .prepare_send_message(&thread.id, &self.sender_name)
                            {
                                Ok(req) => {
                                    let req_id = req.client_request_id.clone();
                                    self.dispatch_send_cmd_or_rollback(
                                        &thread.id,
                                        DeskCmd::SendMessage(req),
                                        OutboundActionKind::SendMessage,
                                        &req_id,
                                    );
                                }
                                Err(DeskSendBlockReason::EmptyPayload) => {}
                                Err(reason) => {
                                    self.set_error(reason.vietnamese_message().to_string());
                                }
                            }
                        }
                    }
                }
                DeskEvent::ZaloThreadEnsureFailed {
                    native_conv_id,
                    generation,
                    error,
                } => {
                    if !self.ensure_zalo_gen.is_current(generation) {
                        return;
                    }
                    self.ensuring_native_zalo.remove(&native_conv_id);
                    if self.pending_send_after_ensure.as_deref() == Some(native_conv_id.as_str()) {
                        self.pending_send_after_ensure = None;
                    }
                    let msg = if error.trim().is_empty() {
                        "Không thể đồng bộ hội thoại Zalo với Bridge.".to_string()
                    } else {
                        error
                    };
                    self.set_error(msg);
                }
                DeskEvent::ZaloAutoBound { uin } => {
                    let clean_uin = uin.trim().to_string();
                    self.auto_bind_in_flight_uins.remove(&clean_uin);
                    self.auto_bind_conflict_errors.remove(&clean_uin);
                    if let Some(h) = &self.handle {
                        let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                    }
                    self.dispatch_fetch_threads(false);
                    self.reset_zalo_push_retry_and_flush();
                }
                DeskEvent::ZaloOutboundRelayLeased(task) => {
                    self.pending_zalo_actions
                        .push(DeskNativeZaloAction::ExecuteRelayedSend(task));
                }
                DeskEvent::ZaloOutboundRelayPollDone { had_task } => {
                    self.zalo_relay_in_flight = false;
                    if had_task {
                        self.next_zalo_relay_poll_at = None;
                    }
                }
                DeskEvent::ZaloAutoBindFailed {
                    uin,
                    conflict,
                    error,
                } => {
                    let clean_uin = uin.trim().to_string();
                    self.auto_bind_in_flight_uins.remove(&clean_uin);
                    let msg = if error.trim().is_empty() {
                        "Không tự động liên kết được tài khoản Zalo với Bridge.".to_string()
                    } else {
                        error
                    };
                    if conflict {
                        self.auto_bind_conflict_errors
                            .insert(clean_uin.clone(), msg.clone());
                    } else {
                        self.auto_bound_uins.remove(&clean_uin);
                    }
                    let cleared_pending = self
                        .pending_send_after_ensure
                        .as_deref()
                        .and_then(parse_native_zalo_conv_id)
                        .is_some_and(|(p_uin, _)| p_uin == clean_uin);
                    if cleared_pending {
                        self.pending_send_after_ensure = None;
                    }
                    if cleared_pending || conflict {
                        self.set_error(msg);
                    }
                }
                DeskEvent::ZaloEventsPushed {
                    uin,
                    count,
                    acked_msg_ids,
                    rejected_items,
                } => {
                    let clean_uin = uin.trim();
                    let now_ms = now_epoch_ms();
                    if self.active_zalo_uin().as_deref() == Some(clean_uin) {
                        let ack_report = self
                            .zalo_push_queue
                            .as_mut()
                            .filter(|q| q.matches_scope(&self.cfg.base_url, clean_uin))
                            .map(|q| {
                                q.ack_in_flight_partial(
                                    count,
                                    acked_msg_ids.as_deref(),
                                    &rejected_items,
                                    now_ms,
                                )
                            })
                            .unwrap_or_default();
                        if ack_report.requeued > 0 {
                            self.zalo_push_had_issue = true;
                            if ack_report.retry_budget_exhausted {
                                self.next_zalo_push_retry_at = None;
                                self.set_zalo_push_error(
                                    "Chưa đẩy được tin nhắn Zalo trực tiếp lên Bridge sau nhiều lần thử."
                                        .to_string(),
                                );
                            } else if let Some(delay_secs) = ack_report.next_retry_delay_secs {
                                self.next_zalo_push_retry_at =
                                    Some(ctx.input(|i| i.time) + delay_secs);
                                self.set_zalo_push_notice(format!(
                                    "Đang chờ đồng bộ {} tin Zalo chưa được xác nhận (thử lại sau {}s).",
                                    ack_report.requeued,
                                    delay_secs.round().max(1.0) as u64
                                ));
                            } else {
                                self.next_zalo_push_retry_at = None;
                                self.set_zalo_push_notice(format!(
                                    "Đang chờ đồng bộ {} tin Zalo chưa được xác nhận.",
                                    ack_report.requeued
                                ));
                            }
                        } else {
                            self.next_zalo_push_retry_at = None;
                            if ack_report.quarantined > 0 {
                                self.zalo_push_had_issue = true;
                                self.set_zalo_push_error(format!(
                                    "Dữ liệu đồng bộ Zalo không hợp lệ: đã cách ly {} mục bị từ chối.",
                                    ack_report.quarantined
                                ));
                            } else if self.zalo_push_had_issue {
                                self.zalo_push_had_issue = false;
                                if self.status_banner.is_empty()
                                    || self.status_banner_is_zalo_push
                                {
                                    self.set_zalo_push_notice(
                                        "Đã phục hồi đồng bộ tin nhắn Zalo lên Bridge.".to_string(),
                                    );
                                }
                            }
                            self.flush_pending_zalo_pushes();
                        }
                    } else if let Some(scope) =
                        ZaloPushQueueScope::from_validated(&self.cfg.base_url, clean_uin)
                    {
                        if let Some(mut prior_q) = self.in_flight_prior_zalo_queues.remove(&scope) {
                            let _ = prior_q.ack_in_flight_partial(
                                count,
                                acked_msg_ids.as_deref(),
                                &rejected_items,
                                now_ms,
                            );
                        }
                    }
                }
                DeskEvent::ZaloEventsPushFailed {
                    uin,
                    messages,
                    retryable,
                    status_code,
                    error_code,
                } => {
                    let clean_uin = uin.trim();
                    let db_path = self.native_db_path_for_uin(clean_uin);
                    let default_code = if retryable {
                        "PUSH_RETRYABLE"
                    } else {
                        "PUSH_INVALID_PAYLOAD"
                    };
                    let eff_code = error_code
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(default_code);

                    if self.active_zalo_uin().as_deref() != Some(clean_uin) {
                        if let Some(scope) =
                            ZaloPushQueueScope::from_validated(&self.cfg.base_url, clean_uin)
                        {
                            if let Some(mut prior_q) =
                                self.in_flight_prior_zalo_queues.remove(&scope)
                            {
                                let _ = prior_q.handle_batch_failure(
                                    now_epoch_ms(),
                                    retryable,
                                    status_code,
                                    eff_code,
                                    &messages,
                                    db_path.as_deref(),
                                );
                            }
                        }
                        return;
                    }

                    let outcome = self.ensure_zalo_push_queue_for_uin(clean_uin).map(|q| {
                        q.handle_batch_failure(
                            now_epoch_ms(),
                            retryable,
                            status_code,
                            eff_code,
                            &messages,
                            db_path.as_deref(),
                        )
                    });
                    match outcome {
                        Some(ZaloPushFailureOutcome::Bisecting { .. }) => {
                            self.zalo_push_had_issue = true;
                            self.next_zalo_push_retry_at = None;
                            self.flush_pending_zalo_pushes();
                        }
                        Some(ZaloPushFailureOutcome::QuarantinedInvalid { count }) => {
                            self.zalo_push_had_issue = true;
                            self.set_zalo_push_error(format!(
                                "Dữ liệu đồng bộ Zalo không hợp lệ: đã cách ly {} mục lỗi để không chặn tin hợp lệ.",
                                count.max(1)
                            ));
                            self.next_zalo_push_retry_at = None;
                            self.flush_pending_zalo_pushes();
                        }
                        Some(ZaloPushFailureOutcome::ScheduledRetry { delay_secs, .. }) => {
                            self.zalo_push_had_issue = true;
                            self.next_zalo_push_retry_at =
                                Some(ctx.input(|i| i.time) + delay_secs);
                            self.set_zalo_push_notice(format!(
                                "Đang chờ đồng bộ tin Zalo lên Bridge (thử lại sau {}s).",
                                delay_secs.round().max(1.0) as u64
                            ));
                        }
                        Some(ZaloPushFailureOutcome::RetryBudgetExhausted) => {
                            self.zalo_push_had_issue = true;
                            self.next_zalo_push_retry_at = None;
                            self.set_zalo_push_error(
                                "Chưa đẩy được tin nhắn Zalo trực tiếp lên Bridge sau nhiều lần thử."
                                    .to_string(),
                            );
                        }
                        Some(ZaloPushFailureOutcome::PausedForAuth) => {
                            self.zalo_push_had_issue = true;
                            self.next_zalo_push_retry_at = None;
                            self.set_zalo_push_error(
                                "Cần đăng nhập lại Bridge để tiếp tục đẩy tin Zalo (hàng đợi đã được giữ an toàn)."
                                    .to_string(),
                            );
                        }
                        None => {
                            self.next_zalo_push_retry_at = None;
                        }
                    }
                }
                DeskEvent::UncertainTaskResolved {
                    conv_id,
                    task_id,
                } => {
                    self.resolving_uncertain.remove(&task_id);
                    if self
                        .pending_cancel_task_confirm
                        .as_ref()
                        .is_some_and(|(_, t)| t == &task_id)
                    {
                        self.pending_cancel_task_confirm = None;
                    }
                    self.set_notice(
                        "Đã bỏ lệnh kẹt trên Bridge — đang tải lại trạng thái hội thoại."
                            .to_string(),
                    );
                    self.dispatch_fetch_threads(false);
                    if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str()) {
                        self.dispatch_refresh_active_messages();
                    }
                }
                DeskEvent::UncertainTaskResolveFailed {
                    conv_id,
                    task_id,
                    conflict,
                    error,
                } => {
                    self.resolving_uncertain.remove(&task_id);
                    if self
                        .pending_cancel_task_confirm
                        .as_ref()
                        .is_some_and(|(_, t)| t == &task_id)
                    {
                        self.pending_cancel_task_confirm = None;
                    }
                    let msg = if error.trim().is_empty() {
                        "Không bỏ được lệnh gửi kẹt trên Bridge.".to_string()
                    } else {
                        error
                    };
                    self.set_error(msg);
                    if conflict {
                        self.dispatch_fetch_threads(false);
                        if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str()) {
                            self.dispatch_refresh_active_messages();
                        }
                    }
                }
                DeskEvent::NoteAddFailed {
                    conv_id,
                    note_text,
                    error,
                } => {
                    if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                        && self.note_input.trim().is_empty()
                    {
                        self.note_input = note_text;
                    } else {
                        self.note_drafts.entry(conv_id).or_insert(note_text);
                    }
                    self.set_error(error);
                }
                DeskEvent::DocumentLoaded {
                    url,
                    filename,
                    generation,
                    bytes,
                    error,
                } => {
                    if !self.media_gen.is_current(generation) {
                        return;
                    }
                    let matches_active = self
                        .doc_viewer
                        .as_ref()
                        .is_some_and(|v| v.url == url);
                    if !matches_active {
                        return;
                    }
                    if let Some(err) = error {
                        if let Some(v) = self.doc_viewer.as_mut() {
                            v.loading = false;
                            v.error = Some(err.clone());
                        }
                        self.set_error(err);
                    } else if let Some(raw) = bytes {
                        let tx = self.local_evt_tx.clone();
                        let ctx_bg = ctx.clone();
                        let media_gen = self.media_gen.clone();
                        let ticket = generation;
                        let fname = filename.clone();
                        let url_bg = url.clone();
                        let spawned = std::thread::Builder::new()
                            .name("desk-doc-parse".into())
                            .spawn(move || {
                                let parsed = parse_desk_document_preview_if_current(
                                    &raw, &fname, &media_gen, ticket,
                                );
                                let _ = tx.send(DeskLocalEvent::DocParsed {
                                    url: url_bg,
                                    generation: ticket,
                                    parsed,
                                });
                                ctx_bg.request_repaint();
                            });
                        if spawned.is_err() {
                            if let Some(v) = self.doc_viewer.as_mut() {
                                v.loading = false;
                                v.error = Some(
                                    "Không thể khởi tạo tác vụ xem trước tài liệu.".to_string(),
                                );
                            }
                        }
                    } else if let Some(v) = self.doc_viewer.as_mut() {
                        v.loading = false;
                        v.error = Some("Không tải được dữ liệu tài liệu.".to_string());
                    }
                }
                DeskEvent::ImageUploaded {
                    conv_id,
                    config_gen,
                    asset,
                } => {
                    if !self.config_gen.is_current(config_gen) {
                        return;
                    }
                    self.finish_upload(&conv_id);
                    let draft = self.safety.draft_mut(&conv_id);
                    if draft.media_asset_ids.len() < 4 && !draft.media_asset_ids.contains(&asset.id)
                    {
                        draft.media_asset_ids.push(asset.id.clone());
                    }
                    self.media_assets.push(asset);
                }
                DeskEvent::ImageUploadFailed {
                    conv_id,
                    config_gen,
                    detail,
                } => {
                    if !self.config_gen.is_current(config_gen) {
                        return;
                    }
                    self.finish_upload(&conv_id);
                    self.set_error(detail);
                }
                DeskEvent::FileUploaded {
                    conv_id,
                    config_gen,
                    asset,
                } => {
                    if !self.config_gen.is_current(config_gen) {
                        return;
                    }
                    self.finish_upload(&conv_id);
                    if asset.is_file_asset() {
                        self.safety.mark_file_asset(&asset.id);
                    }
                    let draft = self.safety.draft_mut(&conv_id);
                    if draft.media_asset_ids.len() < 4 && !draft.media_asset_ids.contains(&asset.id)
                    {
                        draft.media_asset_ids.push(asset.id.clone());
                    }
                    self.media_assets.push(asset);
                }
                DeskEvent::FileUploadFailed {
                    conv_id,
                    config_gen,
                    detail,
                } => {
                    if !self.config_gen.is_current(config_gen) {
                        return;
                    }
                    self.finish_upload(&conv_id);
                    self.set_error(detail);
                }
                DeskEvent::Connected(ok) => {
                    self.safety.on_connected(ok);
                    if !ok {
                        self.sse_connected = false;
                        self.fallback_poll_in_flight = false;
                        self.fallback_poll_fail_streak =
                            self.fallback_poll_fail_streak.saturating_add(1);
                        self.next_fallback_poll_at = None;
                        self.pending_cancel_task_confirm = None;
                        self.ensuring_native_zalo.clear();
                        self.resolving_uncertain.clear();
                        self.ensure_zalo_gen.cancel();
                        if self.pending_send_after_ensure.take().is_some() {
                            self.set_error(
                                "Bridge mất kết nối — đã hủy lệnh gửi đang chờ đồng bộ."
                                    .to_string(),
                            );
                        }
                    } else if let Some(sel_id) = self.safety.selected_conv_id.clone() {
                        if is_native_zalo_conv_id(&sel_id) {
                            self.maybe_dispatch_ensure_zalo_thread(&sel_id);
                        }
                    }
                }
                DeskEvent::SseConnected { seq, resync } => {
                    self.sse_connected = true;
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak = 0;
                    self.next_fallback_poll_at = None;
                    let frame = DeskSseFrame {
                        id: seq,
                        event_type: if resync { "resync" } else { "connected" }.to_string(),
                        seq,
                        conv_id: String::new(),
                        ..Default::default()
                    };
                    if self.safety.on_sse_frame(&frame) == DeskSseAction::ResyncAll
                        || !self.safety.bootstrap_loaded
                    {
                        self.dispatch_full_resync();
                    }
                    self.reset_zalo_push_retry_and_flush();
                }
                DeskEvent::SseSyncConnected {
                    latest_cursor,
                    next_cursor,
                    replay_count,
                    has_more,
                    resync_required,
                    resync_reason,
                } => {
                    if resync_reason.as_deref() == Some("PERMISSIONS_CHANGED") {
                        self.invalidate_sale_session(true);
                        return;
                    }
                    self.replay_last_seen = 0;
                    if self.sync_catchup_pending && !resync_required {
                        self.sse_connected = true;
                        self.sync_live_high = self.sync_live_high.max(latest_cursor);
                        return;
                    }
                    self.sse_connected = true;
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak = 0;
                    self.next_fallback_poll_at = None;
                    if resync_required {
                        self.sync_catchup_pending = false;
                        self.sse_replay_remaining = 0;
                        self.sse_replay_has_more = false;
                        self.sse_replay_next_cursor = None;
                        if let (Some(cache), Some(scope)) =
                            (&self.local_cache, &self.active_cache_scope)
                        {
                            cache.clear_scope(scope);
                        }
                        self.safety.mark_resync_required(latest_cursor);
                        self.dispatch_full_resync();
                    } else if !self.safety.bootstrap_loaded {
                        self.sync_catchup_pending = false;
                        self.sse_replay_remaining = 0;
                        self.sse_replay_has_more = false;
                        self.sse_replay_next_cursor = None;
                        self.dispatch_full_resync();
                    } else if has_more && replay_count > 0 {
                        self.sync_catchup_pending = false;
                        self.sse_replay_remaining = replay_count;
                        self.sse_replay_has_more = true;
                        self.sse_replay_next_cursor = next_cursor.filter(|&c| c >= 0);
                    } else if has_more {
                        self.sse_replay_remaining = 0;
                        self.sse_replay_has_more = false;
                        self.sse_replay_next_cursor = None;
                        self.sync_catchup_pending = true;
                        let after = next_cursor
                            .filter(|&c| c >= 0)
                            .unwrap_or_else(|| self.safety.sync_cursor().unwrap_or(0));
                        self.dispatch_fetch_sync(after);
                    } else {
                        self.sse_replay_remaining = replay_count;
                        self.sse_replay_has_more = false;
                        self.sse_replay_next_cursor = None;
                        self.sync_catchup_pending = false;
                        if replay_count == 0 {
                            match self.safety.sync_cursor() {
                                Some(cur) if latest_cursor < cur => {
                                    self.safety.mark_resync_required(latest_cursor);
                                    self.dispatch_full_resync();
                                }
                                Some(cur) if latest_cursor > cur => {
                                    let nc = next_cursor.filter(|&c| c >= cur);
                                    if let Some(advanced) = nc.filter(|&c| c >= latest_cursor) {
                                        self.safety.set_sync_cursor_monotonic(advanced);
                                    } else {
                                        self.sync_catchup_pending = true;
                                        self.dispatch_fetch_sync(nc.unwrap_or(cur));
                                    }
                                }
                                Some(_) => {
                                    self.safety.set_sync_cursor_monotonic(latest_cursor);
                                }
                                None => {
                                    self.safety.set_sync_cursor_monotonic(latest_cursor);
                                }
                            }
                        }
                    }
                    self.reset_zalo_push_retry_and_flush();
                }
                DeskEvent::SseSyncEvent(ev) => {
                    self.sse_connected = true;
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak = 0;
                    self.next_fallback_poll_at = None;
                    self.next_zalo_relay_poll_at = None;
                    if self.sync_catchup_pending {
                        self.sync_live_high = self.sync_live_high.max(ev.cursor);
                    } else {
                        let conv_id = ev.conversation_id.clone();
                        let prev_active_len = self.safety.active_messages.len();
                        let active_matches_before = self
                            .safety
                            .active_conv
                            .as_ref()
                            .is_some_and(|c| c.id == conv_id);
                        let effect = self.safety.apply_sync_event(&ev, &mut self.bridge_threads);
                        if !effect.duplicate_cursor {
                            if ev.event_type == "message.created"
                                && active_matches_before
                                && self.safety.active_messages.len() > prev_active_len
                                && !self.chat_at_bottom.get(&conv_id).copied().unwrap_or(true)
                            {
                                let added = self
                                    .safety
                                    .active_messages
                                    .len()
                                    .saturating_sub(prev_active_len);
                                *self
                                    .unseen_while_scrolled_up
                                    .entry(conv_id.clone())
                                    .or_insert(0) += added;
                            }
                            self.mirror_bridge_thread_cache(&conv_id);
                            self.rebuild_unified_threads();
                            if effect.refresh_bootstrap {
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                                }
                            }
                            if effect.refresh_threads {
                                if self.safety.threads_loading_more {
                                    self.pending_threads_refresh = true;
                                } else {
                                    self.dispatch_fetch_threads(false);
                                }
                            }
                            if effect.refresh_active_messages {
                                self.dispatch_refresh_active_messages();
                            }
                            if ev.event_type == "system.updated"
                                || (active_matches_before
                                    && matches!(
                                        ev.event_type.as_str(),
                                        "thread.updated"
                                            | "conversation.updated"
                                            | "presence.updated"
                                            | "sales_draft_updated"
                                            | "sales_appointment_updated"
                                    ))
                            {
                                if let Some(sel_id) = self.safety.selected_conv_id.clone() {
                                    self.dispatch_refresh_sales_context(&sel_id);
                                }
                            }
                        }
                        if self.sse_replay_remaining > 0 && ev.cursor > self.replay_last_seen {
                            self.replay_last_seen = ev.cursor;
                            self.sse_replay_remaining = self.sse_replay_remaining.saturating_sub(1);
                            if self.sse_replay_remaining == 0 && self.sse_replay_has_more {
                                self.sse_replay_has_more = false;
                                let applied_cur = self.safety.sync_cursor().unwrap_or(0);
                                let resume_after = self
                                    .sse_replay_next_cursor
                                    .take()
                                    .unwrap_or(applied_cur)
                                    .max(applied_cur);
                                self.sync_catchup_pending = true;
                                self.dispatch_fetch_sync(resume_after);
                            }
                        }
                    }
                }
                DeskEvent::SyncDeltaLoaded(resp) => {
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak = 0;
                    self.next_fallback_poll_at = None;
                    let touched_ids: Vec<String> = resp
                        .events
                        .iter()
                        .map(|e| e.conversation_id.clone())
                        .filter(|id| !id.is_empty())
                        .collect();
                    let batch = self
                        .safety
                        .apply_sync_response(&resp, &mut self.bridge_threads);
                    if batch.resync_required {
                        self.sync_catchup_pending = false;
                        self.sync_catchup_steps = 0;
                        if let (Some(cache), Some(scope)) =
                            (&self.local_cache, &self.active_cache_scope)
                        {
                            cache.clear_scope(scope);
                        }
                        self.dispatch_full_resync();
                    } else {
                        for cid in touched_ids {
                            self.mirror_bridge_thread_cache(&cid);
                        }
                        self.rebuild_unified_threads();
                        if batch.refresh_bootstrap {
                            if let Some(h) = &self.handle {
                                let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                            }
                        }
                        if batch.refresh_threads {
                            if self.safety.threads_loading_more {
                                self.pending_threads_refresh = true;
                            } else {
                                self.dispatch_fetch_threads(false);
                            }
                        }
                        if batch.refresh_active_messages {
                            self.dispatch_refresh_active_messages();
                        }
                        let live_ahead = std::mem::take(&mut self.sync_live_high) > resp.next_cursor;
                        if resp.has_more || live_ahead {
                            self.sync_catchup_pending = true;
                            if self.sync_catchup_steps < MAX_DELTA_CATCHUP_STEPS {
                                self.sync_catchup_steps = self.sync_catchup_steps.saturating_add(1);
                                self.dispatch_fetch_sync(resp.next_cursor);
                            } else {
                                self.sync_catchup_pending = false;
                                self.sync_catchup_steps = 0;
                                self.dispatch_full_resync();
                            }
                        } else {
                            self.sync_catchup_pending = false;
                            self.sync_catchup_steps = 0;
                            if let (Some(h), Some(cur)) = (&self.handle, self.safety.sync_cursor())
                            {
                                let _ = h.cmd_tx.send(DeskCmd::SeedSyncCursor { cursor: cur });
                            }
                        }
                    }
                }
                DeskEvent::SyncDeltaFailed(_) => {
                    if self.sync_catchup_pending {
                        self.sync_catchup_pending = false;
                        self.sync_live_high = 0;
                        self.dispatch_full_resync();
                    }
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak =
                        self.fallback_poll_fail_streak.saturating_add(1);
                    self.next_fallback_poll_at = None;
                }
                DeskEvent::SseDisconnected => {
                    self.sse_connected = false;
                    self.sse_replay_remaining = 0;
                    self.sse_replay_has_more = false;
                    self.sse_replay_next_cursor = None;
                    if let (Some(h), Some(cur)) = (&self.handle, self.safety.sync_cursor()) {
                        let _ = h.cmd_tx.send(DeskCmd::SeedSyncCursor { cursor: cur });
                    }
                }
                DeskEvent::BootstrapLoaded(boot) => {
                    let restore_snapshot = self.active_cache_scope.is_none()
                        && self.bridge_threads.is_empty()
                        && self.safety.sync_cursor().is_none();
                    self.safety.on_bootstrap_loaded(&boot);
                    self.fallback_poll_in_flight = false;
                    if !boot.ok {
                        self.safety.invalidate_sales_context();
                        self.close_native_workspace();
                        self.fallback_poll_fail_streak =
                            self.fallback_poll_fail_streak.saturating_add(1);
                        self.next_fallback_poll_at = None;
                        self.pending_cancel_task_confirm = None;
                        self.ensuring_native_zalo.clear();
                        self.resolving_uncertain.clear();
                        self.ensure_zalo_gen.cancel();
                        if self.pending_send_after_ensure.take().is_some() {
                            self.set_error(
                                "Bridge chưa sẵn sàng — đã hủy lệnh gửi đang chờ đồng bộ."
                                    .to_string(),
                            );
                        }
                    } else {
                        self.fallback_poll_fail_streak = 0;
                        self.next_fallback_poll_at = None;
                        let next_scope = DeskCacheScope::from_bootstrap(&self.cfg.base_url, &boot);
                        let DeskBootstrap {
                            current_user,
                            host_authorized,
                            server_role,
                            accounts,
                            connections,
                            preset_tags,
                            quick_replies,
                            assignable_users,
                            saved_views,
                            ..
                        } = boot;
                        self.server_host_authorized = host_authorized
                            || current_user.as_ref().is_some_and(|u| {
                                u.is_master_token
                                    || u.role.eq_ignore_ascii_case("OWNER")
                                    || u.role.eq_ignore_ascii_case("ADMIN")
                            });
                        self.server_role = server_role;
                        let lost_media = self.media_access_allowed()
                            && !current_user.as_ref().is_some_and(Self::user_can_view_media);
                        if lost_media || (self.active_cache_scope.is_some()
                            && self.active_cache_scope != next_scope)
                        {
                            self.clear_session_caches(true);
                            self.phone_dialog = None; self.config_gen.cancel();
                            if let Some(h) = &self.handle {
                                let _ = h.cmd_tx.send(DeskCmd::Configure {
                                    cfg: self.cfg.clone(),
                                    config_gen: self.config_gen.capture(),
                                });
                            }
                        }
                        self.cache_verified_at = current_user.as_ref()
                            .filter(|u| !u.is_master_token)
                            .map(|_| std::time::SystemTime::now());
                        self.cache_last_attempt_age = None;
                        self.auth_revoked = false;
                        self.current_user = current_user;
                        self.enforce_native_access();
                        self.active_cache_scope = next_scope.clone();
                        if let Some(scope) = next_scope.clone() {
                            self.saved_views_cache.set_for_scope(scope, saved_views);
                        } else {
                            self.saved_views_cache.clear();
                        }
                        self.assignable_users = assignable_users;
                        if restore_snapshot {
                            if let (Some(cache), Some(scope)) = (&self.local_cache, &next_scope) {
                                if let Some(snap) = cache.load_sync_snapshot_scoped(scope)
                                    .filter(|snap| snap.last_cursor >= boot.pruned_through_cursor
                                        && (boot.latest_cursor == 0 || snap.last_cursor <= boot.latest_cursor))
                                {
                                    if snap.last_cursor < boot.latest_cursor {
                                        self.safety.resume_cached_cursor(snap.last_cursor);
                                        self.sync_catchup_pending = true;
                                        self.dispatch_fetch_sync(snap.last_cursor);
                                    }
                                    for th in &snap.threads {
                                        self.bridge_thread_cache.insert(th.id.clone(), th.clone());
                                    }
                                    self.bridge_threads = snap.threads;
                                }
                            }
                        }
                        self.accounts = accounts;
                        self.authorized_accounts_loaded = true;
                        self.sanitize_active_filters_against_accounts();
                        self.connections = connections;
                        self.preset_tags = preset_tags;
                        self.quick_replies = quick_replies;
                        self.safety.invalidate_sales_context();
                        if let Some(sel_id) = self.safety.selected_conv_id.clone() {
                            if !is_native_zalo_conv_id(&sel_id) {
                                self.dispatch_refresh_sales_context(&sel_id);
                            }
                        }
                        let enabled_uins: Vec<String> = self
                            .auto_bind_conflict_errors
                            .keys()
                            .filter(|uin| has_enabled_zalo_ctdozlite_connection(uin, &self.connections))
                            .cloned()
                            .collect();
                        for uin in enabled_uins {
                            self.auto_bind_conflict_errors.remove(&uin);
                            self.auto_bound_uins.remove(&uin);
                        }
                        self.rebuild_unified_threads();
                        self.maybe_dispatch_auto_bind_zalo();
                        if std::mem::take(&mut self.fallback_recovery_refresh_needed) {
                            self.dispatch_fetch_threads(false);
                            self.dispatch_refresh_active_messages();
                        }
                        self.reset_zalo_push_retry_and_flush();
                        if let Some(sel_id) = self.safety.selected_conv_id.clone() {
                            if let Some((uin, tid)) = parse_native_zalo_conv_id(&sel_id) {
                                if self.native_zalo.logged_in
                                    && self.native_zalo.user_uin.trim() == uin
                                {
                                    if let Some((conv, _)) = build_native_zalo_thread_and_messages(
                                        &self.native_zalo,
                                        tid,
                                        &self.connections,
                                        &self.accounts,
                                        self.safety.stop_all,
                                    ) {
                                        self.safety.active_conv = Some(conv);
                                    }
                                }
                                let routing = native_zalo_routing_state(
                                    uin,
                                    &self.connections,
                                    &self.accounts,
                                    self.safety.stop_all,
                                );
                                if self.pending_send_after_ensure.as_deref()
                                    == Some(sel_id.as_str())
                                    && matches!(
                                        routing,
                                        NativeZaloRoutingState::AccountPaused
                                            | NativeZaloRoutingState::StopAll
                                    )
                                {
                                    self.pending_send_after_ensure = None;
                                    let reason = if routing == NativeZaloRoutingState::StopAll {
                                        "STOP_ALL đang bật — đã hủy lệnh gửi đang chờ đồng bộ."
                                    } else {
                                        "Tài khoản Zalo đang tạm dừng — đã hủy lệnh gửi đang chờ đồng bộ."
                                    };
                                    self.set_error(reason.to_string());
                                } else {
                                    self.maybe_dispatch_ensure_zalo_thread(&sel_id);
                                    if self.pending_send_after_ensure.as_deref()
                                        == Some(sel_id.as_str())
                                        && !self.ensuring_native_zalo.contains(&sel_id)
                                        && !self.auto_bound_uins.contains(uin)
                                    {
                                        self.pending_send_after_ensure = None;
                                        self.set_error(
                                            "Chưa thể đồng bộ hội thoại Zalo để gửi tin."
                                                .to_string(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                DeskEvent::ChatReply(seq, reply) => {
                    if seq != self.chat_seq { return; }
                    let Some(d) = self.chat_dialog.as_mut() else { return };
                    if !d.busy { return; }
                    d.busy = false;
                    match reply {
                        ChatReply::Copy(text) => {
                            let valid = d.intent == MessageIntent::Copy && !self.auth_revoked
                                && self.safety.selected_conv_id.as_ref() == Some(&d.cid)
                                && self.safety.active_conv.as_ref().is_some_and(|c| c.id == d.cid && c.account_id == d.account)
                                && self.safety.active_messages.iter().any(|m| m.id == d.mid && !m.is_recalled && m.content_text == d.source);
                            self.chat_dialog = None;
                            if valid {
                                ctx.copy_text(text);
                                self.set_notice("Đã sao chép nội dung tin nhắn.".into());
                            }
                        }
                        ChatReply::Denied(_) => self.chat_dialog = None,
                        ChatReply::Preview(preview, token) if d.intent == MessageIntent::Forward && d.target == preview.target_id => {
                            d.preview = Some((preview, token));
                        }
                        ChatReply::Preview(..) => self.chat_dialog = None,
                        ChatReply::Notice(msg) => {
                            self.chat_dialog = None;
                            self.set_notice(msg.to_owned());
                            self.dispatch_refresh_active_messages();
                        }
                    }
                }
                DeskEvent::Phone(seq, reply) => {
                    if seq != self.phone_seq { return; }
                    let Some(d) = self.phone_dialog.as_mut() else { return };
                    d.busy = false;
                    match reply {
                        PhoneReply::Accounts(accounts) => {
                            if accounts.is_empty() {
                                d.notice = "Chưa có nick quản lý trực tuyến được cấp quyền tra SĐT.".into();
                            } else if accounts.len() == 1 {
                                d.account = accounts[0].0.clone();
                            }
                            d.accounts = accounts;
                        }
                        PhoneReply::Notice(msg) => d.notice = msg.into(),
                        PhoneReply::Found(id, name) => d.found = Some((id, name)),
                        PhoneReply::Opened(cid) => {
                            self.phone_dialog = None;
                            self.search_query.clear();
                            self.select_thread(cid);
                            self.dispatch_fetch_threads(true);
                        }
                    }
                }
                DeskEvent::HealthLoaded(h) => {
                    self.health_loading = false;
                    self.health_error.clear();
                    self.safety.stop_all = h.stop_all;
                    self.health = Some(*h);
                }
                DeskEvent::HealthFetchFailed(err) => {
                    self.health_loading = false;
                    self.health_error = err;
                }
                DeskEvent::ThreadsLoaded {
                    request_seq,
                    append,
                    response,
                } => {
                    self.fallback_poll_in_flight = false;
                    self.next_fallback_poll_at = None;
                    if response.ok {
                        self.fallback_poll_fail_streak = 0;
                    }
                    if self
                        .safety
                        .apply_threads_loaded(request_seq, append, &response)
                    {
                        if !append
                            && !self.threads.is_empty()
                            && !self.has_active_filters()
                            && response.who_counts.unread > self.who_counts.unread
                        {
                            self.new_unread = true;
                        }
                        if !append && !self.has_active_filters() {
                            self.unfiltered_who_counts = Some(response.who_counts.clone());
                        }
                        self.bridge_threads_match_current_query = true;
                        self.bridge_total = Some(response.total);
                        self.who_counts = response.who_counts;
                        self.filter_counts = response.filter_counts;
                        self.channel_counts = response.channel_counts;
                        self.account_counts = response.account_counts;
                        for th in &response.threads {
                            self.bridge_thread_cache.insert(th.id.clone(), th.clone());
                        }
                        let previous_len = self.bridge_threads.len();
                        merge_desk_threads(&mut self.bridge_threads, response.threads, append);
                        if !append && !self.has_active_filters() {
                            if let (Some(cache), Some(scope)) =
                                (&self.local_cache, &self.active_cache_scope)
                            {
                                let applied = self.safety.sync_cursor().unwrap_or(0);
                                let checkpoint = response.sync_cursor.unwrap_or(applied).min(applied);
                                if cache.save_sync_snapshot_scoped(scope, checkpoint, &self.bridge_threads).is_ok() {
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::SeedSyncCursor { cursor: checkpoint });
                                    }
                                }
                            }
                        }
                        self.rebuild_unified_threads();
                        if let Some(sel_id) = self.safety.selected_conv_id.clone() {
                            if let Some((uin, tid)) = parse_native_zalo_conv_id(&sel_id) {
                                if self.native_zalo.logged_in
                                    && self.native_zalo.user_uin.trim() == uin
                                {
                                    if let Some((conv, _)) = build_native_zalo_thread_and_messages(
                                        &self.native_zalo,
                                        tid,
                                        &self.connections,
                                        &self.accounts,
                                        self.safety.stop_all,
                                    ) {
                                        self.safety.active_conv = Some(conv);
                                    }
                                }
                            }
                        }
                        let continue_refresh = response.has_more
                            && self.bridge_threads.len() < self.refresh_window.min(response.total)
                            && (!append || self.bridge_threads.len() > previous_len)
                            && self.safety.threads_next_cursor.is_some();
                        if continue_refresh {
                            self.dispatch_load_more_threads();
                        } else {
                            self.refresh_window = 0;
                        }
                        if !continue_refresh && self.pending_threads_refresh {
                            self.pending_threads_refresh = false;
                            self.dispatch_fetch_threads(false);
                        }
                    }
                }
                DeskEvent::ThreadsFetchFailed {
                    request_seq,
                    append,
                } => {
                    self.fallback_poll_in_flight = false;
                    self.fallback_poll_fail_streak =
                        self.fallback_poll_fail_streak.saturating_add(1);
                    self.next_fallback_poll_at = None;
                    self.safety.on_threads_fetch_failed(request_seq, append);
                    if self.pending_threads_refresh {
                        self.pending_threads_refresh = false;
                    }
                }
                DeskEvent::MessagesLoaded {
                    request_seq,
                    mode,
                    mut detail,
                } => {
                    let detail_ok_for_poll = detail.ok;
                    self.hydrate_avatar_from_native(&mut detail.conversation);
                    let prev_first_id = self
                        .safety
                        .active_messages
                        .first()
                        .map(|m| m.id.clone());
                    let prev_order_code = self
                        .safety
                        .active_conv
                        .as_ref()
                        .map(|c| c.order_code.clone())
                        .unwrap_or_default();
                    let prev_latest_cursor = self.safety.messages_latest_cursor.clone();
                    let prev_conv_version = self
                        .safety
                        .active_conv
                        .as_ref()
                        .and_then(|c| c.context_version);
                    let is_initial = matches!(mode, DeskMessagesFetchMode::Initial);
                    let is_older = matches!(mode, DeskMessagesFetchMode::Older { .. });
                    let prev_msg_len = self.safety.active_messages.len();
                    if let MessagesLoadedEffect::Applied {
                        detail,
                        mark_read: _,
                        reconciled,
                    } = self
                        .safety
                        .apply_messages_loaded_with_mode(request_seq, &mode, *detail)
                    {
                        self.messages_initial_load_failed = false;
                        if !is_initial
                            && !is_older
                            && self.safety.active_messages.len() > prev_msg_len
                            && !self
                                .chat_at_bottom
                                .get(&detail.conversation.id)
                                .copied()
                                .unwrap_or(true)
                        {
                            let added = self
                                .safety
                                .active_messages
                                .len()
                                .saturating_sub(prev_msg_len);
                            *self
                                .unseen_while_scrolled_up
                                .entry(detail.conversation.id.clone())
                                .or_insert(0) += added;
                        }
                        if !is_older {
                            if let (Some(cache), Some(scope), Some(active_c)) = (
                                &self.local_cache,
                                &self.active_cache_scope,
                                &self.safety.active_conv,
                            ) {
                                let _ = cache.save_thread_messages_scoped(
                                    scope,
                                    active_c,
                                    &self.safety.active_messages,
                                );
                            }
                        }
                        if is_older {
                            if let Some(anchor) = prev_first_id {
                                let new_first_id = self
                                    .safety
                                    .active_messages
                                    .first()
                                    .map(|m| m.id.as_str());
                                if new_first_id != Some(anchor.as_str()) {
                                    self.older_scroll_anchor =
                                        Some((detail.conversation.id.clone(), anchor));
                                }
                            }
                            let mut quote_search_exhausted = false;
                            let mut load_next_quote_page = false;
                            if let Some(j) = self.quote_jump.as_mut() {
                                if j.conv_id == detail.conversation.id && j.target_msg_id.is_none()
                                {
                                    if let Some(ref qref) = j.target_ref {
                                        if let Some(idx) =
                                            crate::citilap_bridge::resolve_desk_quote_target_index(
                                                &self.safety.active_messages,
                                                qref,
                                            )
                                        {
                                            if let Some(found) =
                                                self.safety.active_messages.get(idx)
                                            {
                                                j.target_msg_id = Some(found.id.clone());
                                                j.scroll_pending = true;
                                                self.older_scroll_anchor = None;
                                            }
                                        } else if j.pages_loaded < 5
                                            && self.safety.messages_has_more_older
                                            && self.safety.messages_older_cursor.is_some()
                                        {
                                            j.pages_loaded = j.pages_loaded.saturating_add(1);
                                            load_next_quote_page = true;
                                        } else {
                                            quote_search_exhausted = true;
                                        }
                                    }
                                }
                            }
                            if load_next_quote_page {
                                self.dispatch_load_older_messages();
                            } else if quote_search_exhausted {
                                self.quote_jump = None;
                                self.quote_jump_return = None;
                                self.set_notice(
                                    "Không tìm thấy tin nhắn gốc trong lịch sử đã tải.".to_string(),
                                );
                            }
                        }
                        let should_update_order_code = is_initial
                            || self.order_code_input.trim().is_empty()
                            || self.order_code_input == prev_order_code;
                        if should_update_order_code && !is_older {
                            self.order_code_input = detail.conversation.order_code.clone();
                        }
                        let should_update_meta = !is_older
                            || detail.conversation.context_version != prev_conv_version;
                        if should_update_meta {
                            self.tags = detail.tags;
                            self.notes = detail.notes;
                        }
                        if let Some(row) = self
                            .bridge_threads
                            .iter_mut()
                            .find(|t| t.id == detail.conversation.id)
                        {
                            row.handoff_state = detail.conversation.handoff_state.clone();
                            row.lead_outcome = detail.conversation.lead_outcome.clone();
                            row.is_unread = detail.conversation.is_unread;
                            row.unread_count = detail.conversation.unread_count;
                            row.marked_unread_manually = detail.conversation.marked_unread_manually;
                            row.has_unresolved_send = detail.conversation.has_unresolved_send;
                            row.previous_send_uncertain =
                                detail.conversation.previous_send_uncertain;
                            row.unresolved_send_count = detail.conversation.unresolved_send_count;
                            row.unresolved_send_task =
                                detail.conversation.unresolved_send_task.clone();
                        }
                        if let Some(mut cached) =
                            self.bridge_thread_cache.get(&detail.conversation.id).cloned()
                        {
                            cached.handoff_state = detail.conversation.handoff_state.clone();
                            cached.lead_outcome = detail.conversation.lead_outcome.clone();
                            cached.is_unread = detail.conversation.is_unread;
                            cached.unread_count = detail.conversation.unread_count;
                            cached.marked_unread_manually =
                                detail.conversation.marked_unread_manually;
                            cached.has_unresolved_send = detail.conversation.has_unresolved_send;
                            cached.previous_send_uncertain =
                                detail.conversation.previous_send_uncertain;
                            cached.unresolved_send_count =
                                detail.conversation.unresolved_send_count;
                            cached.unresolved_send_task =
                                detail.conversation.unresolved_send_task.clone();
                            self.bridge_thread_cache
                                .insert(cached.id.clone(), cached);
                        }
                        match reconciled {
                            Some(UncertainReconcileEffect::ReconciledSent { notice }) => {
                                self.set_notice(notice);
                                self.dispatch_fetch_threads(false);
                            }
                            Some(UncertainReconcileEffect::ReconciledTerminalError { error }) => {
                                self.set_error(error);
                                self.dispatch_fetch_threads(false);
                            }
                            None => {}
                        }
                        if detail.delta
                            && detail.has_more
                            && !self.delta_catchup_fallback_used
                            && self.delta_catchup_steps < MAX_DELTA_CATCHUP_STEPS
                            && self.safety.messages_latest_cursor.is_some()
                            && self.safety.messages_latest_cursor != prev_latest_cursor
                        {
                            self.delta_catchup_steps = self.delta_catchup_steps.saturating_add(1);
                            self.dispatch_refresh_active_messages();
                        } else if detail.delta && detail.has_more && !self.delta_catchup_fallback_used {
                            self.delta_catchup_steps = 0;
                            self.delta_catchup_fallback_used = true;
                            self.dispatch_initial_refresh_active_messages();
                        } else if !is_older {
                            self.delta_catchup_steps = 0;
                            if !detail.delta {
                                self.delta_catchup_fallback_used = false;
                            }
                        }
                    }
                    self.fallback_poll_in_flight = false;
                    if detail_ok_for_poll {
                        self.fallback_poll_fail_streak = 0;
                    }
                }
                DeskEvent::MessagesFetchFailed {
                    conv_id,
                    request_seq,
                    mode,
                } => {
                    self.fallback_poll_in_flight = false;
                    self.safety
                        .on_messages_fetch_failed(&conv_id, request_seq, &mode);
                    if matches!(mode, DeskMessagesFetchMode::Initial)
                        && self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                        && self.safety.active_conv.is_none()
                    {
                        self.messages_initial_load_failed = true;
                    }
                }
                DeskEvent::ReadFinished(res) => {
                    self.safety.apply_read_result(&res);
                    if res.ok && !res.conflict {
                        if let Some(row) =
                            self.bridge_threads.iter_mut().find(|t| t.id == res.conv_id)
                        {
                            if is_unread_version_acceptable(
                                row.unread_version.as_deref(),
                                res.unread_version.as_deref(),
                            ) {
                                row.is_unread = res.is_unread.unwrap_or(false);
                                row.unread_count = res.unread_count.unwrap_or(0);
                                row.marked_unread_manually =
                                    res.marked_unread_manually.unwrap_or(false);
                                if res.unread_version.is_some() {
                                    row.unread_version = res.unread_version.clone();
                                }
                            }
                        }
                        if let Some(mut cached) =
                            self.bridge_thread_cache.get(&res.conv_id).cloned()
                        {
                            if is_unread_version_acceptable(
                                cached.unread_version.as_deref(),
                                res.unread_version.as_deref(),
                            ) {
                                cached.is_unread = res.is_unread.unwrap_or(false);
                                cached.unread_count = res.unread_count.unwrap_or(0);
                                cached.marked_unread_manually =
                                    res.marked_unread_manually.unwrap_or(false);
                                if res.unread_version.is_some() {
                                    cached.unread_version = res.unread_version.clone();
                                }
                                self.bridge_thread_cache.insert(cached.id.clone(), cached);
                            }
                        }
                        self.rebuild_unified_threads();
                        self.dispatch_fetch_threads(false);
                    } else if res.conflict {
                        self.dispatch_fetch_threads(false);
                        if self.safety.selected_conv_id.as_deref() == Some(res.conv_id.as_str()) {
                            self.dispatch_refresh_active_messages();
                        }
                    }
                }
                DeskEvent::UnreadFinished(res) => {
                    if res.ok && !res.conflict {
                        let unread = res.is_unread.unwrap_or(true);
                        let count = res.unread_count.unwrap_or(1);
                        let marked_manual = res.marked_unread_manually.unwrap_or(true);
                        if let Some(conv) = self
                            .safety
                            .active_conv
                            .as_mut()
                            .filter(|c| c.id == res.conv_id)
                        {
                            if is_unread_version_acceptable(
                                conv.unread_version.as_deref(),
                                res.unread_version.as_deref(),
                            ) {
                                conv.is_unread = unread;
                                conv.unread_count = count;
                                conv.marked_unread_manually = marked_manual;
                                if res.unread_version.is_some() {
                                    conv.unread_version = res.unread_version.clone();
                                }
                            }
                        }
                        if let Some(row) =
                            self.bridge_threads.iter_mut().find(|t| t.id == res.conv_id)
                        {
                            if is_unread_version_acceptable(
                                row.unread_version.as_deref(),
                                res.unread_version.as_deref(),
                            ) {
                                row.is_unread = unread;
                                row.unread_count = count;
                                row.marked_unread_manually = marked_manual;
                                if res.unread_version.is_some() {
                                    row.unread_version = res.unread_version.clone();
                                }
                            }
                        }
                        if self
                            .last_visible_mark_read_key
                            .as_ref()
                            .is_some_and(|(cid, _)| cid == &res.conv_id)
                        {
                            self.last_visible_mark_read_key = None;
                        }
                        self.mirror_bridge_thread_cache(&res.conv_id);
                        self.rebuild_unified_threads();
                    } else if !res.detail.trim().is_empty() {
                        self.set_error(res.detail);
                    }
                }
                DeskEvent::SendFinished {
                    conv_id,
                    action_kind,
                    client_request_id,
                    outcome,
                } => {
                    let prefix = if self.safety.selected_conv_id.as_deref() != Some(conv_id.as_str())
                    {
                        self.thread_display_name(&conv_id)
                            .map(|name| format!("[{name}] "))
                            .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    match self.safety.apply_send_result(
                        &conv_id,
                        action_kind,
                        &client_request_id,
                        outcome,
                    ) {
                        SendResultEffect::Delivered {
                            notice,
                            refresh_conv,
                        } => {
                            self.set_notice(format!("{prefix}{notice}"));
                            if refresh_conv {
                                self.dispatch_fetch_threads(false);
                                if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                                {
                                    self.dispatch_refresh_active_messages();
                                }
                            }
                        }
                        SendResultEffect::Uncertain {
                            error,
                            refresh_conv,
                        } => {
                            self.set_error(format!("{prefix}{error}"));
                            if refresh_conv {
                                self.dispatch_fetch_threads(false);
                                if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                                {
                                    self.dispatch_refresh_active_messages();
                                }
                            }
                        }
                        SendResultEffect::Failed {
                            error,
                            refresh_conv,
                            refresh_bootstrap,
                        } => {
                            self.set_error(format!("{prefix}{error}"));
                            if refresh_bootstrap {
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                                }
                            }
                            if refresh_conv {
                                self.dispatch_fetch_threads(false);
                                if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                                {
                                    self.dispatch_refresh_active_messages();
                                }
                            }
                        }
                    }
                }
                DeskEvent::HandoffFinished(res) => {
                    self.safety.apply_handoff_result(&res);
                    if res.ok {
                        self.dispatch_fetch_threads(false);
                        if self.safety.selected_conv_id.as_deref() == Some(res.conv_id.as_str()) {
                            self.safety.invalidate_sales_context();
                            self.dispatch_refresh_active_messages();
                            self.dispatch_refresh_sales_context(&res.conv_id);
                        }
                    } else if res.conflict {
                        self.set_error(
                            "Quyền trả lời đã thay đổi (HTTP 409) — đang tải lại hội thoại."
                                .to_string(),
                        );
                        self.dispatch_fetch_threads(false);
                        if self.safety.selected_conv_id.as_deref() == Some(res.conv_id.as_str()) {
                            self.safety.invalidate_sales_context();
                            self.dispatch_refresh_active_messages();
                            self.dispatch_refresh_sales_context(&res.conv_id);
                        }
                    } else {
                        let msg = if res.detail.trim().is_empty() {
                            "Không cập nhật được trạng thái bàn giao.".to_string()
                        } else {
                            format!("Lỗi bàn giao: {}", res.detail.trim())
                        };
                        self.set_error(msg);
                    }
                }
                DeskEvent::CatalogStaleStatus(stale) => {
                    self.catalog_stale = stale;
                }
                DeskEvent::CatalogLoaded(items) => {
                    self.catalog_items = items;
                }
                DeskEvent::SalesCompareLoaded {
                    request_seq,
                    result,
                } => {
                    if request_seq == self.safety.sales_tool_req_seq {
                        match result {
                            Ok(resp) => {
                                self.sales_compare_result = Some(resp);
                                self.sales_draft_reconfirm_notice = None;
                            }
                            Err(err) => {
                                if err.requires_reconfirmation || err.http_status == 409 {
                                    self.sales_draft_reconfirm_notice = Some(err.clone());
                                }
                                self.set_error(err.message);
                            }
                        }
                    }
                }
                DeskEvent::SalesInstallmentLoaded {
                    request_seq,
                    result,
                } => {
                    if request_seq == self.safety.sales_tool_req_seq {
                        match result {
                            Ok(resp) => {
                                self.sales_installment_result = Some(resp);
                                self.sales_draft_reconfirm_notice = None;
                            }
                            Err(err) => {
                                if err.requires_reconfirmation || err.http_status == 409 {
                                    self.sales_draft_reconfirm_notice = Some(err.clone());
                                }
                                self.set_error(err.message);
                            }
                        }
                    }
                }
                DeskEvent::SalesContextLoaded {
                    conv_id,
                    request_seq,
                    principal_user_id,
                    result,
                } => {
                    if self.auth_revoked || !self.safety.connected || !self.safety.bootstrap_loaded {
                        return;
                    }
                    let cur_principal = self.current_sales_principal_id();
                    match result {
                        Ok(ctx) => {
                            let applied = self.safety.apply_sales_context_loaded(
                                &conv_id,
                                request_seq,
                                &cur_principal,
                                &principal_user_id,
                                *ctx,
                            );
                            if applied {
                                if let Some(sctx) = &self.safety.active_sales_context {
                                    self.catalog_stale = sctx.catalog_stale;
                                }
                            }
                        }
                        Err(err) => {
                            if request_seq == self.safety.sales_context_req_seq
                                && self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str())
                                && cur_principal == principal_user_id
                            {
                                if err.http_status == 401 || err.http_status == 403 {
                                    self.safety.invalidate_sales_context();
                                }
                                self.set_error(err.message);
                            }
                        }
                    }
                }
                DeskEvent::OrderDraftMutated {
                    conv_id,
                    draft_id,
                    request_seq: _,
                    principal_user_id,
                    action,
                    idempotent_replay,
                    result,
                } => {
                    let mut_key = if action == "create" || draft_id.is_empty() {
                        format!("draft_create:{conv_id}")
                    } else {
                        format!("draft:{conv_id}:{draft_id}")
                    };
                    self.safety.finish_sales_mutation(&mut_key);
                    let cur_principal = self.current_sales_principal_id();
                    if self.safety.selected_conv_id.as_deref() != Some(conv_id.as_str())
                        || cur_principal != principal_user_id
                    {
                        return;
                    }
                    match result {
                        Ok(draft) => {
                            self.sales_draft_reconfirm_notice = None;
                            if action == "confirm" || action == "cancel" {
                                if self.sales_draft_editing_id.as_deref() == Some(draft.id.as_str()) {
                                    self.reset_order_form();
                                }
                                self.sales_draft_confirm_checked.remove(&draft.id);
                            } else if action == "create" && self.sales_create_key.is_some()
                                && self.sales_draft_editing_id.is_none()
                            {
                                self.sales_draft_editing_id = Some(draft.id.clone());
                                self.sales_edit_version = Some(draft.version);
                            }
                            if action == "update" && self.sales_draft_editing_id.as_deref() == Some(draft.id.as_str()) {
                                self.reset_order_form();
                            }
                            let msg = match action.as_str() {
                                "create" => format!(
                                    "Đã tạo đơn nháp cục bộ {} (chưa đồng bộ ngoài).",
                                    draft.sku
                                ),
                                "update" => format!(
                                    "Đã cập nhật đơn nháp cục bộ {} (v{}).",
                                    draft.sku, draft.version
                                ),
                                "confirm" if idempotent_replay => {
                                    "Đơn nháp đã được xác nhận cục bộ trước đó (chống trùng).".to_string()
                                }
                                "confirm" => {
                                    "Đã xác nhận đơn nháp cục bộ (chưa kết nối ngoài).".to_string()
                                }
                                _ => "Đã hủy đơn nháp cục bộ.".to_string(),
                            };
                            self.set_notice(msg);
                            self.dispatch_refresh_sales_context(&conv_id);
                        }
                        Err(err) => {
                            if err.requires_reconfirmation || err.http_status == 409 {
                                self.sales_draft_reconfirm_notice = Some(err.clone());
                                self.dispatch_refresh_sales_context(&conv_id);
                            }
                            self.set_error(err.message);
                        }
                    }
                }
                DeskEvent::AppointmentMutated {
                    conv_id,
                    appointment_id,
                    request_seq: _,
                    principal_user_id,
                    action,
                    result,
                } => {
                    let mut_key = if action == "create" || appointment_id.is_empty() {
                        format!("appt_create:{conv_id}")
                    } else {
                        format!("appt:{conv_id}:{appointment_id}")
                    };
                    self.safety.finish_sales_mutation(&mut_key);
                    let cur_principal = self.current_sales_principal_id();
                    if self.safety.selected_conv_id.as_deref() != Some(conv_id.as_str())
                        || cur_principal != principal_user_id
                    {
                        return;
                    }
                    match result {
                        Ok(_appt) => {
                            let msg = if action == "create" {
                                "Đã lưu lịch hẹn nội bộ (không gửi tin cho khách).".to_string()
                            } else {
                                "Đã cập nhật trạng thái lịch hẹn nội bộ.".to_string()
                            };
                            self.set_notice(msg);
                            self.dispatch_refresh_sales_context(&conv_id);
                        }
                        Err(err) => {
                            if err.http_status == 409 {
                                self.dispatch_refresh_sales_context(&conv_id);
                            }
                            self.set_error(err.message);
                        }
                    }
                }
                DeskEvent::MediaLoaded { folders, assets } => {
                    self.media_folders = folders;
                    self.media_assets = assets;
                }
                DeskEvent::ActionNotice(msg) => {
                    self.set_notice(msg);
                }
                DeskEvent::Error(err) => {
                    self.set_error(err);
                }
                DeskEvent::AuthDenied {
                    status,
                    detail,
                    revoked,
                } => {
                    self.chat_dialog = None;
                    self.private_marks.clear();
                    self.safety.invalidate_sales_context();
                    if revoked || status == 401 {
                        self.invalidate_sale_session(false);
                    }
                    let msg = if detail.trim().is_empty() {
                        if status == 401 {
                            "Phiên đăng nhập đã hết hạn hoặc bị thu hồi (HTTP 401).".to_string()
                        } else {
                            "Tài khoản không có quyền truy cập nội dung này (HTTP 403).".to_string()
                        }
                    } else {
                        detail
                    };
                    self.set_error(msg);
                }
                DeskEvent::ThreadClaimed {
                    conv_id,
                    ok,
                    conflict,
                    handoff_state,
                    handoff_version,
                    assignment,
                    detail,
                } => {
                    if ok {
                        if let Some(conv) = self.safety.active_conv.as_mut().filter(|c| c.id == conv_id) {
                            if !handoff_state.is_empty() { conv.handoff_state = handoff_state.clone(); }
                            if let Some(ver) = handoff_version { conv.handoff_version = Some(ver); }
                            if assignment.is_some() { conv.assignment = assignment.clone(); }
                        }
                        if let Some(row) = self.bridge_threads.iter_mut().find(|t| t.id == conv_id) {
                            if !handoff_state.is_empty() { row.handoff_state = handoff_state.clone(); }
                            if let Some(ver) = handoff_version { row.handoff_version = Some(ver); }
                            if assignment.is_some() { row.assignment = assignment.clone(); }
                        }
                        self.mirror_bridge_thread_cache(&conv_id);
                        self.rebuild_unified_threads();
                        if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str()) {
                            self.safety.invalidate_sales_context();
                            self.dispatch_refresh_sales_context(&conv_id);
                        }
                        self.set_notice("Đã tiếp nhận hội thoại.".to_string());
                    } else {
                        if !detail.is_empty() {
                            self.set_error(detail);
                        }
                        if conflict {
                            if self.safety.selected_conv_id.as_deref() == Some(conv_id.as_str()) {
                                self.safety.invalidate_sales_context();
                                self.dispatch_refresh_sales_context(&conv_id);
                            }
                            self.dispatch_fetch_threads(false);
                            self.dispatch_refresh_active_messages();
                        }
                    }
                }
                DeskEvent::SavedViewsLoaded { views } => {
                    if let Some(scope) = self.active_cache_scope.clone() {
                        self.saved_views_cache.set_for_scope(scope, views);
                    }
                }
                DeskEvent::BulkAssignDone { result } => {
                    self.bulk_in_flight = false;
                    self.bulk_confirm_open = false;
                    for ok_row in &result.assigned {
                        self.bulk_selected_ids.remove(&ok_row.conversation_id);
                        if let Some(conv) = self
                            .safety
                            .active_conv
                            .as_mut()
                            .filter(|c| c.id == ok_row.conversation_id)
                        {
                            if !ok_row.handoff_state.is_empty() {
                                conv.handoff_state = ok_row.handoff_state.clone();
                            }
                            conv.handoff_version = Some(ok_row.handoff_version);
                            if ok_row.assignment.is_some() {
                                conv.assignment = ok_row.assignment.clone();
                            }
                        }
                        if let Some(row) = self
                            .bridge_threads
                            .iter_mut()
                            .find(|t| t.id == ok_row.conversation_id)
                        {
                            if !ok_row.handoff_state.is_empty() {
                                row.handoff_state = ok_row.handoff_state.clone();
                            }
                            row.handoff_version = Some(ok_row.handoff_version);
                            if ok_row.assignment.is_some() {
                                row.assignment = ok_row.assignment.clone();
                            }
                        }
                        self.mirror_bridge_thread_cache(&ok_row.conversation_id);
                    }
                    self.bulk_conflicts = result.conflicts;
                    self.rebuild_unified_threads();
                    if self.bulk_conflicts.is_empty() {
                        self.set_notice(format!(
                            "Đã giao thành công {} hội thoại (không gửi tin khách).",
                            result.assigned_count
                        ));
                    } else {
                        self.set_error(format!(
                            "Đã giao {} hội thoại; {} xung đột (giữ nguyên chọn và bản nháp).",
                            result.assigned_count,
                            self.bulk_conflicts.len()
                        ));
                    }
                    self.dispatch_fetch_threads(false);
                }
                DeskEvent::BulkAssignFailed { error } => {
                    self.bulk_in_flight = false;
                    self.bulk_confirm_open = false;
                    self.set_error(error);
                }
                DeskEvent::RealtimeBump {
                    conv_id,
                    seq,
                    from_sse,
                } => {
                    if from_sse {
                        self.sse_connected = true;
                        self.fallback_poll_in_flight = false;
                        self.fallback_poll_fail_streak = 0;
                        self.next_fallback_poll_at = None;
                        self.next_zalo_relay_poll_at = None;
                    }
                    match self.safety.on_sse_event(false, seq, &conv_id) {
                        DeskSseAction::IgnoreDuplicate => {}
                        DeskSseAction::ResyncAll => {
                            self.dispatch_full_resync();
                        }
                        DeskSseAction::RefreshTarget { conv_id } => {
                            if self.safety.threads_loading_more {
                                self.pending_threads_refresh = true;
                            } else {
                                self.dispatch_fetch_threads(false);
                            }
                            if let Some(sel) = &self.safety.selected_conv_id {
                                if conv_id.is_empty() || sel == &conv_id {
                                    self.dispatch_refresh_active_messages();
                                }
                            }
                        }
                    }
                }
            }
    }

    pub fn render_mode_strip(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        zalo_logged_in: bool,
        zalo_user_name: &str,
    ) {
        let is_client = self.runtime_mode.is_client();
        let ctx = ui.ctx().clone();
        let now_secs = ctx.input(|i| i.time);
        self.poll_events(&ctx, now_secs);
        self.enforce_native_access();
        let native_allowed = self.can_use_native_workspace();
        let zalo_logged_in = native_allowed && zalo_logged_in;
        let screen_w = ctx.content_rect().width();
        let h_margin: i8 = if screen_w < 600.0 { 8 } else { 14 };
        egui::Panel::top("citilap_desk_mode_strip")
            .exact_size(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .inner_margin(Margin::symmetric(h_margin, 6))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if self.mode == DeskWorkspaceMode::ZaloNative {
                        let back_btn = egui::Button::new(
                            RichText::new("← Quay lại CitiLap Desk")
                                .strong()
                                .color(pal.primary_fg)
                                .size(12.0),
                        )
                        .fill(pal.primary)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(0.0, 26.0));
                        if ui
                            .add(back_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.mode = DeskWorkspaceMode::Omnichannel;
                            self.ensure_started(&ctx);
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Tiện ích Zalo (Đăng nhập QR · Đổi tài khoản · Gọi thoại/Video)",
                            )
                            .color(pal.text_secondary)
                            .size(12.0),
                        );
                    } else {
                        let width = ui.available_width();
                        if width >= 640.0 {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 4.5, pal.primary);
                            ui.label(
                                RichText::new(self.runtime_mode.window_title())
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(14.0),
                            );
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                        let compact = width < 560.0;
                        let (bridge_label, bridge_color) =
                            if self.cfg.base_url.trim().is_empty() {
                                (
                                    if compact {
                                        "Chưa cấu hình"
                                    } else {
                                        "Chưa cấu hình máy chủ"
                                    },
                                    pal.warning,
                                )
                            } else if validate_bridge_base_url(&self.cfg.base_url).is_err() {
                                (
                                    if compact {
                                        "URL lỗi"
                                    } else {
                                        "Bridge: URL không an toàn"
                                    },
                                    pal.danger_text,
                                )
                            } else if !self.safety.connected {
                            if self.cfg.api_token.trim().is_empty() {
                                (
                                    if compact {
                                        "Thiếu Token"
                                    } else {
                                        "Bridge: Thiếu API Token"
                                    },
                                    pal.warning,
                                )
                            } else {
                                (
                                    if compact {
                                        "Chưa kết nối"
                                    } else {
                                        "Bridge: Chưa kết nối"
                                    },
                                    pal.warning,
                                )
                            }
                        } else if !self.safety.bootstrap_loaded {
                            (
                                if compact {
                                    "Đang đồng bộ"
                                } else {
                                    "Bridge: Đang đồng bộ"
                                },
                                pal.warning,
                            )
                        } else if self.safety.stop_all {
                            (
                                if compact {
                                    "STOP_ALL"
                                } else {
                                    "STOP_ALL ĐANG BẬT"
                                },
                                pal.danger_text,
                            )
                        } else {
                            (
                                if compact {
                                    "Sẵn sàng"
                                } else {
                                    "Bridge: Sẵn sàng"
                                },
                                pal.accent_online,
                            )
                        };
                        paint_status_pill(ui, bridge_label, bridge_color, pal);

                        if native_allowed {
                            let zalo_color = if zalo_logged_in {
                                pal.accent_online
                            } else {
                                pal.text_muted
                            };
                            let zalo_label = if zalo_logged_in {
                                if zalo_user_name.is_empty() {
                                    "Zalo: Đã kết nối".to_string()
                                } else {
                                    let name_cap = if width < 1260.0 { 14 } else { 20 };
                                    format!("Zalo: {}", truncate_chars(zalo_user_name, name_cap))
                                }
                            } else {
                                "Zalo: Chưa đăng nhập".to_string()
                            };
                            if width >= 900.0 {
                                paint_status_pill(ui, &zalo_label, zalo_color, pal);
                            }
                        }

                        let filtered_scope = self.has_active_filters();
                        let global_unread = self
                            .unfiltered_who_counts
                            .as_ref()
                            .map(|c| c.unread)
                            .unwrap_or(0);
                        let global_you = self
                            .unfiltered_who_counts
                            .as_ref()
                            .map(|c| c.you)
                            .unwrap_or(0);
                        let show_unread_pill = if filtered_scope {
                            self.who_counts.unread > 0 || global_unread > 0
                        } else {
                            self.who_counts.unread > 0
                        };
                        if show_unread_pill
                            && (width >= 1360.0
                                || (!zalo_logged_in && width >= 1040.0)
                                || (zalo_logged_in && (1060.0..1240.0).contains(&width)))
                        {
                            let unread_lbl = if filtered_scope {
                                format!("Chưa đọc (lọc): {}", self.who_counts.unread)
                            } else {
                                format!("Chưa đọc: {}", self.who_counts.unread)
                            };
                            let unread_col = if self.who_counts.unread > 0 {
                                pal.primary_hover
                            } else {
                                pal.text_muted
                            };
                            let pill_resp = ui.scope(|ui| {
                                paint_status_pill(ui, &unread_lbl, unread_col, pal);
                            }).response;
                            if filtered_scope {
                                let tip = if self.unfiltered_who_counts.is_some() {
                                    format!(
                                        "Số chưa đọc trong phạm vi bộ lọc hiện tại. Toàn bộ gần nhất trước khi lọc: {global_unread}. Xóa lọc để xem toàn bộ."
                                    )
                                } else {
                                    "Số chưa đọc trong phạm vi bộ lọc hiện tại. Xóa lọc để xem toàn bộ.".to_string()
                                };
                                pill_resp.on_hover_text(tip);
                            }
                        }

                        let show_you_pill = if filtered_scope {
                            self.who_counts.you > 0 || global_you > 0
                        } else {
                            self.who_counts.you > 0
                        };
                        if show_you_pill
                            && (width >= 1480.0 || (!zalo_logged_in && width >= 1180.0))
                        {
                            let you_lbl = if filtered_scope {
                                format!("Cần bạn (lọc): {}", self.who_counts.you)
                            } else {
                                format!("Cần bạn: {}", self.who_counts.you)
                            };
                            let you_col = if self.who_counts.you > 0 {
                                pal.danger_text
                            } else {
                                pal.text_muted
                            };
                            let pill_resp = ui.scope(|ui| {
                                paint_status_pill(ui, &you_lbl, you_col, pal);
                            }).response;
                            if filtered_scope {
                                let tip = if self.unfiltered_who_counts.is_some() {
                                    format!(
                                        "Số hội thoại Cần bạn trong phạm vi bộ lọc hiện tại. Toàn bộ gần nhất trước khi lọc: {global_you}. Xóa lọc để xem toàn bộ."
                                    )
                                } else {
                                    "Số hội thoại Cần bạn trong phạm vi bộ lọc hiện tại. Xóa lọc để xem toàn bộ.".to_string()
                                };
                                pill_resp.on_hover_text(tip);
                            }
                        }
                        if let Some(user) = self.current_user.clone() {
                            if width >= 1020.0 && !user.display_name.trim().is_empty() {
                                paint_status_pill(
                                    ui,
                                    &format!("Sale: {}", truncate_chars(user.display_name.trim(), 16)),
                                    pal.primary_hover,
                                    pal,
                                );
                            }
                            if !user.is_master_token && self.safety.connected {
                                let is_busy = user.availability_status == "BUSY_AT_COUNTER";
                                let avail_lbl = if is_busy { "Bận tại quầy" } else { "Đang trực" };
                                if toolbar_button(ui, avail_lbl, is_busy, pal)
                                    .on_hover_text("Chuyển trạng thái nhận khách tự động từ AI")
                                    .clicked()
                                {
                                    let next_status = if is_busy { "ONLINE" } else { "BUSY_AT_COUNTER" };
                                    if let Some(u) = self.current_user.as_mut() {
                                        u.availability_status = next_status.to_string();
                                    }
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::SetAvailability {
                                            status: next_status.to_string(),
                                        });
                                    }
                                }
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                            if toolbar_button(ui, "Cấu hình", self.settings.is_some(), pal)
                                .on_hover_text("Cấu hình kết nối CitiLap Bridge và tên Sale")
                                .clicked()
                            {
                                if self.settings.is_some() {
                                    self.settings = None;
                                } else {
                                    self.open_settings();
                                }
                            }
                            if !is_client {
                                let health_label = if compact { "Kênh" } else { "Trạng thái" };
                                if toolbar_button(ui, health_label, self.show_health, pal)
                                    .on_hover_text("Xem trạng thái đồng bộ kênh, hàng đợi gửi và SSE")
                                    .clicked()
                                {
                                    self.show_health = !self.show_health;
                                    if self.show_health {
                                        self.ensure_started(&ctx);
                                        self.dispatch_fetch_health();
                                    }
                                }
                            }
                            if native_allowed {
                                let zalo_util_label = if width < 640.0 {
                                    "Zalo"
                                } else if zalo_logged_in {
                                    "Zalo gốc"
                                } else {
                                    "Đăng nhập Zalo"
                                };
                                if toolbar_button(ui, zalo_util_label, false, pal)
                                    .on_hover_text("Mở đầy đủ giao diện Zalo gốc: Tìm SĐT, Kết bạn, Danh bạ, Cloud, Nhật ký, Đồng bộ ĐT")
                                    .clicked()
                                {
                                    self.mode = DeskWorkspaceMode::ZaloNative;
                                }
                                if zalo_logged_in && width >= 1240.0 {
                                    if toolbar_button(ui, "Đồng bộ ĐT", false, pal)
                                        .on_hover_text("Đồng bộ lịch sử tin nhắn Zalo từ điện thoại")
                                        .clicked()
                                    {
                                        self.pending_zalo_actions
                                            .push(DeskNativeZaloAction::OpenPhoneSync);
                                    }
                                    if toolbar_button(ui, "Tìm SĐT", false, pal)
                                        .on_hover_text("Tra SĐT qua Bridge")
                                        .clicked()
                                    {
                                        self.start_phone_lookup(self.search_query.trim().to_owned());
                                    }
                                }
                            }
                            let refresh_label = if compact { "Tải lại" } else { "Làm mới" };
                            if toolbar_button(ui, refresh_label, false, pal)
                                .on_hover_text(
                                    "Đồng bộ lại tin nhắn từ Fanpage, Zalo, Pancake và tải lại danh sách",
                                )
                                .clicked()
                            {
                                self.auto_bind_conflict_errors.clear();
                                let inflight = self.auto_bind_in_flight_uins.clone();
                                self.auto_bound_uins.retain(|u| inflight.contains(u));
                                self.ensure_started(&ctx);
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::TriggerSyncNow);
                                    let _ = h.cmd_tx.send(DeskCmd::Bootstrap);
                                }
                                self.dispatch_fetch_health();
                                self.dispatch_fetch_threads(false);
                                self.dispatch_refresh_active_messages();
                            }
                            let can_open_admin_web = !is_client
                                || self.current_user.as_ref().is_some_and(|u| {
                                    u.is_master_token || u.has_permission("admin")
                                });
                            if width >= 760.0 && can_open_admin_web {
                                let safe_root = build_bridge_web_root_url(&self.cfg.base_url).ok();
                                let web_resp = ui
                                    .add_enabled(
                                        safe_root.is_some(),
                                        egui::Button::new(
                                            RichText::new("Web Auto")
                                                .color(if safe_root.is_some() {
                                                    pal.text_primary
                                                } else {
                                                    pal.text_muted
                                                })
                                                .size(11.5),
                                        )
                                        .fill(pal.bg_input_track)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.border.gamma_multiply(0.8),
                                        ))
                                        .corner_radius(CornerRadius::same(7))
                                        .min_size(Vec2::new(0.0, 26.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(
                                        "Mở giao diện web chính CitiLap Auto trên trình duyệt",
                                    )
                                    .on_disabled_hover_text(
                                        "URL Bridge không an toàn (chỉ cho phép HTTPS hoặc loopback HTTP).",
                                    );
                                if web_resp.clicked() {
                                    if let Some(target_url) = safe_root {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(target_url));
                                    }
                                }
                            }
                        });
                    }
                });
            });
    }

    pub(super) fn resolve_selected_zalo_call_target(
        &self,
        logged_in: bool,
        current_uin: &str,
        account_switch_in_flight: bool,
        has_active_call: bool,
        hidden_ids: &HashSet<String>,
    ) -> Result<DeskZaloCallTarget, DeskZaloCallBlockReason> {
        if self.runtime_mode.is_client() {
            return Err(DeskZaloCallBlockReason::NotLoggedIn);
        }
        let conv = self.safety.active_conv.as_ref().ok_or(DeskZaloCallBlockReason::NoSelectedConversation)?;
        if !self.can_use_native_workspace()
            || !self.current_user.as_ref().is_some_and(|user| user.permits_host_call(conv)) {
            return Err(DeskZaloCallBlockReason::CallPermissionDenied);
        }
        if !is_native_zalo_conv_id(&conv.id) {
            let connection = conv.external_thread_id.strip_prefix("zalo:")
                .and_then(|rest| rest.split_once(':')).map(|(id, _)| id.trim());
            if !self.connections.iter().any(|c| Some(c.id.as_str()) == connection
                && c.account_id.as_deref() == Some(conv.account_id.as_str())
                && matches!(c.perm_level.as_str(), "safe" | "full")
                && c.enabled && c.status.eq_ignore_ascii_case("CONNECTED")
                && c.external_id.as_deref().map(str::trim) == Some(current_uin.trim())
                && matches!(c.connector_type.as_str(), "zalo_personal" | "zalo_ctdozlite")) {
                return Err(DeskZaloCallBlockReason::CallPermissionDenied);
            }
        }
        self.resolve_peer(logged_in, current_uin, account_switch_in_flight, has_active_call, hidden_ids, false)
    }

    pub(super) fn resolve_peer(
        &self, logged_in: bool, current_uin: &str, account_switch_in_flight: bool,
        has_active_call: bool, hidden_ids: &HashSet<String>, allow_group: bool,
    ) -> Result<DeskZaloCallTarget, DeskZaloCallBlockReason> {
        crate::citilap_bridge::resolve_zalo_peer(&DeskZaloCallContext {
            bridge_connected: self.safety.connected,
            bootstrap_loaded: self.safety.bootstrap_loaded,
            logged_in,
            current_uin,
            account_switch_in_flight,
            has_active_call,
            stop_all: self.safety.stop_all,
            selected_conv_id: self.safety.selected_conv_id.as_deref(),
            active_conv: self.safety.active_conv.as_ref(),
            accounts: &self.accounts,
            connections: &self.connections,
            native_zalo: &self.native_zalo,
            hidden_ids,
        }, allow_group)
    }

    pub(super) fn total_unread(&self) -> Option<usize> {
        if self.mode != DeskWorkspaceMode::Omnichannel {
            return None;
        }
        if self.safety.bootstrap_loaded && self.safety.connected {
            return Some(self.who_counts.unread);
        }
        let native_unread =
            count_unmatched_native_zalo_unread(&self.bridge_threads, &self.native_zalo, &self.connections);
        if self.safety.bootstrap_loaded {
            Some(self.who_counts.unread.saturating_add(native_unread))
        } else if self.native_zalo.logged_in {
            Some(native_unread)
        } else {
            None
        }
    }

    fn user_can_view_media(user: &DeskCurrentUser) -> bool {
        user.is_master_token || (user.has_permission("view")
            && user.permissions.get("read_attachments") == Some(&true))
    }

    fn media_access_allowed(&self) -> bool {
        !self.auth_revoked && self.current_user.as_ref().is_some_and(Self::user_can_view_media)
    }

    fn trigger_copy_image(&mut self, ctx: &egui::Context, url: &str) {
        if !self.media_access_allowed() { return; }
        let generation = self.media_gen.clone();
        let ticket = generation.capture();
        let raw_opt = match self.images.get_touch(url) {
            Some(DeskImage::Ready(ready)) => Some(ready.raw_bytes.clone()),
            _ => None,
        };
        let Some(raw) = raw_opt else {
            self.set_error("Ảnh chưa tải xong — chưa thể sao chép.".to_string());
            return;
        };
        let tx = self.local_evt_tx.clone();
        let ctx_bg = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("desk-copy-image".into())
            .spawn(move || {
                if !generation.is_current(ticket) { return; }
                match attachments::write_image_to_clipboard_if_current(&raw, || generation.is_current(ticket)) {
                    Ok(()) => {
                        let _ = tx.send(DeskLocalEvent::Notice(
                            "Đã sao chép ảnh vào bộ nhớ tạm.".to_string(),
                        ));
                    }
                    Err(err) => {
                        let _ = tx.send(DeskLocalEvent::Error(format!(
                            "Không thể sao chép ảnh: {err}"
                        )));
                    }
                }
                ctx_bg.request_repaint();
            });
        if spawned.is_err() {
            self.set_error("Không thể khởi tạo tác vụ sao chép ảnh.".to_string());
        }
    }

    fn save_ready_album(&mut self, ctx: &egui::Context, urls: &[String]) {
        if !self.media_access_allowed() { return; }
        let mut files = Vec::with_capacity(urls.len());
        for (i, url) in urls.iter().enumerate() {
            let Some(DeskImage::Ready(image)) = self.images.get(url) else { return };
            let name = sanitize_desk_image_filename(&format!("anh-{:03}", i + 1), Some(&image.raw_bytes));
            files.push((name, image.raw_bytes.clone()));
        }
        let generation = self.media_gen.clone();
        let ticket = generation.capture();
        let tx = self.local_evt_tx.clone();
        let ctx = ctx.clone();
        if std::thread::Builder::new().name("desk-save-album".into()).spawn(move || {
            use std::io::Write;
            let Some(dir) = messages::pick_native_folder_dialog("Chọn thư mục lưu album") else { return };
            let mut saved = 0;
            for (name, raw) in &files {
                if !generation.is_current(ticket) { return; }
                if std::fs::File::create_new(dir.join(name)).and_then(|mut f| f.write_all(raw)).is_ok() {
                    saved += 1;
                }
            }
            let event = if saved == files.len() {
                DeskLocalEvent::Notice(format!("Đã lưu {saved} ảnh"))
            } else {
                DeskLocalEvent::Error(format!("Đã lưu {saved}/{} ảnh. Kiểm tra tên tệp trùng hoặc quyền ghi.", files.len()))
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        }).is_err() {
            self.set_error("Không thể mở hộp thoại lưu album.".into());
        }
    }

    fn trigger_save_image(&mut self, ctx: &egui::Context, url: &str) {
        if !self.media_access_allowed() { return; }
        let generation = self.media_gen.clone();
        let ticket = generation.capture();
        let raw_opt = match self.images.get_touch(url) {
            Some(DeskImage::Ready(ready)) => Some(ready.raw_bytes.clone()),
            _ => None,
        };
        let Some(raw) = raw_opt else {
            self.set_error("Ảnh chưa tải xong — chưa thể lưu.".to_string());
            return;
        };
        let safe_name = sanitize_desk_image_filename(url, Some(&raw));
        let tx = self.local_evt_tx.clone();
        let ctx_bg = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("desk-save-image".into())
            .spawn(move || {
                if let Some(dest) = attachments::pick_save_file_path(&safe_name) {
                    if !generation.is_current(ticket) { return; }
                    match std::fs::write(&dest, raw.as_slice()) {
                        Ok(()) => {
                            let saved_name = dest
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&safe_name);
                            let _ = tx.send(DeskLocalEvent::Notice(format!(
                                "Đã lưu ảnh: {saved_name}"
                            )));
                        }
                        Err(err) => {
                            let _ = tx.send(DeskLocalEvent::Error(format!(
                                "Không thể lưu ảnh: {err}"
                            )));
                        }
                    }
                    ctx_bg.request_repaint();
                }
            });
        if spawned.is_err() {
            self.set_error("Không thể mở hộp thoại lưu ảnh.".to_string());
        }
    }

    fn open_document_preview(&mut self, url: String, filename: String, ext: String) {
        if !self.media_access_allowed() { return; }
        if !crate::doc_preview::is_previewable_ext(&ext) {
            self.set_error(format!(
                "Định dạng .{ext} chưa hỗ trợ xem trước trực tiếp."
            ));
            return;
        }
        let ticket = self.media_gen.capture();
        self.doc_viewer = Some(DeskDocViewerState {
            url: url.clone(),
            filename: filename.clone(),
            ext,
            loading: true,
            parsed: None,
            page_textures: Vec::new(),
            text_mode: false,
            active_sheet: 0,
            error: None,
        });
        if let Some(h) = &self.handle {
            if h.cmd_tx
                .send(DeskCmd::FetchDocument {
                    url,
                    filename,
                    generation: ticket,
                })
                .is_err()
            {
                if let Some(v) = self.doc_viewer.as_mut() {
                    v.loading = false;
                    v.error = Some("Đã mất kết nối tải tài liệu từ Bridge.".to_string());
                }
            }
        } else if let Some(v) = self.doc_viewer.as_mut() {
            v.loading = false;
            v.error = Some("Bridge chưa khởi tạo — chưa thể tải tài liệu.".to_string());
        }
    }

    fn finish_upload(&mut self, cid: &str) {
        if let Some(pending) = self.uploads.get_mut(cid) {
            *pending = pending.saturating_sub(1);
            if *pending == 0 {
                self.uploads.remove(cid);
            }
        }
    }

    fn queue_picked_attachments(&mut self, cid: &str, paths: Vec<std::path::PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if validate_bridge_base_url(&self.cfg.base_url).is_err() {
            self.set_error(unsafe_bridge_url_vietnamese_error().into());
            return;
        }
        let mut supported_images = Vec::new();
        let mut supported_files = Vec::new();
        let mut unsupported_files = Vec::new();
        let can_send_file = self.safety.check_attach_file(cid).is_ok();
        for path in paths {
            match classify_desk_attachment_path(&path) {
                DeskAttachmentSupport::SupportedImage => supported_images.push(path),
                DeskAttachmentSupport::SupportedFile if can_send_file => supported_files.push(path),
                DeskAttachmentSupport::SupportedFile => {
                    let file_name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "tep_dinh_kem".to_string());
                    let ext = crate::chat::attachment_file_extension(&file_name);
                    let kind = if attachments::is_video_path(&path) {
                        DeskPendingAttachmentKind::Video
                    } else if attachments::is_image_path(&path) {
                        DeskPendingAttachmentKind::Image
                    } else {
                        DeskPendingAttachmentKind::Document
                    };
                    unsupported_files.push(DeskPendingLocalAttachment {
                        path,
                        file_name,
                        ext,
                        kind,
                        unsupported_reason:
                            "Kênh hiện tại chưa hỗ trợ gửi tệp đính kèm (chỉ hỗ trợ ảnh PNG, JPEG, WebP)."
                                .to_string(),
                    });
                }
                DeskAttachmentSupport::Unsupported { kind, reason } => {
                    let file_name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "tep_dinh_kem".to_string());
                    let ext = crate::chat::attachment_file_extension(&file_name);
                    unsupported_files.push(DeskPendingLocalAttachment {
                        path,
                        file_name,
                        ext,
                        kind,
                        unsupported_reason: reason.to_string(),
                    });
                }
            }
        }
        if !supported_images.is_empty() {
            self.queue_images(cid, supported_images);
        }
        if !supported_files.is_empty() {
            self.queue_files(cid, supported_files);
        }
        if !unsupported_files.is_empty() {
            let mut added = 0usize;
            let mut first_reason = String::new();
            let entry = self
                .pending_local_attachments
                .entry(cid.to_owned())
                .or_default();
            for item in unsupported_files {
                if entry.iter().any(|existing| existing.path == item.path) {
                    continue;
                }
                if entry.len() >= attachments::MAX_PENDING_ATTACHMENTS {
                    break;
                }
                if first_reason.is_empty() {
                    first_reason = item.unsupported_reason.clone();
                }
                entry.push(item);
                added += 1;
            }
            if added > 0 {
                self.set_error(format!(
                    "{first_reason} Đã giữ {added} tệp chờ — hãy bỏ tệp trước khi gửi."
                ));
            }
        }
    }

    fn queue_files(&mut self, cid: &str, paths: Vec<std::path::PathBuf>) {
        if validate_bridge_base_url(&self.cfg.base_url).is_err() {
            self.set_error(unsafe_bridge_url_vietnamese_error().into());
            return;
        }
        if let Err(reason) = self.safety.check_attach_file(cid) {
            self.set_error(reason.vietnamese_message().into());
            return;
        }
        for path in paths {
            let count = self.safety.draft(cid).media_asset_ids.len();
            if count + self.uploads.get(cid).copied().unwrap_or_default() >= 4 {
                self.set_error("Mỗi tin chỉ đính kèm tối đa 4 tệp hoặc ảnh.".into());
                break;
            }
            if let Some(h) = &self.handle {
                let config_gen = self.config_gen.capture();
                if h.cmd_tx
                    .send(DeskCmd::UploadFile {
                        conv_id: cid.to_owned(),
                        path,
                        config_gen,
                    })
                    .is_ok()
                {
                    *self.uploads.entry(cid.to_owned()).or_default() += 1;
                } else {
                    self.set_error("Đã mất kết nối tải tệp.".into());
                }
            }
        }
    }

    fn queue_images(&mut self, cid: &str, paths: Vec<std::path::PathBuf>) {
        if validate_bridge_base_url(&self.cfg.base_url).is_err() {
            self.set_error(unsafe_bridge_url_vietnamese_error().into());
            return;
        }
        if let Err(reason) = self.safety.check_attach_media(cid) {
            self.set_error(reason.vietnamese_message().into());
            return;
        }
        for path in paths {
            let count = self.safety.draft(cid).media_asset_ids.len();
            if count + self.uploads.get(cid).copied().unwrap_or_default() >= 4 {
                self.set_error("Mỗi tin chỉ đính kèm tối đa 4 ảnh.".into());
                break;
            }
            if !is_bridge_supported_image_path(&path) {
                self.set_error("Chọn ảnh PNG, JPEG hoặc WebP.".into());
                continue;
            }
            if let Some(h) = &self.handle {
                let config_gen = self.config_gen.capture();
                if h.cmd_tx
                    .send(DeskCmd::UploadImage {
                        conv_id: cid.to_owned(),
                        path,
                        config_gen,
                    })
                    .is_ok()
                {
                    *self.uploads.entry(cid.to_owned()).or_default() += 1;
                } else {
                    self.set_error("Đã mất kết nối tải ảnh.".into());
                }
            }
        }
    }

    fn has_unsupported_local_attachments(&self, conv_id: &str) -> bool {
        self.pending_local_attachments
            .get(conv_id)
            .is_some_and(|items| !items.is_empty())
    }

    fn evaluate_composer_send_gate(&self, conv: &DeskThread) -> DeskComposerSendGate {
        if validate_bridge_base_url(&self.cfg.base_url).is_err() {
            return DeskComposerSendGate {
                can_click_send: false,
                block_reason: Some(unsafe_bridge_url_vietnamese_error().to_string()),
                show_inline_hint: true,
            };
        }
        if self.has_unsupported_local_attachments(&conv.id) {
            return DeskComposerSendGate {
                can_click_send: false,
                block_reason: Some(
                    "Đang có tệp chưa được Bridge hỗ trợ gửi — hãy bỏ tệp đính kèm trước khi gửi tin."
                        .to_string(),
                ),
                show_inline_hint: true,
            };
        }
        let send_check = self.safety.check_send_message(&conv.id);
        let draft_snap = self.safety.draft(&conv.id);
        let draft_non_empty =
            !draft_snap.text.trim().is_empty() || !draft_snap.media_asset_ids.is_empty();
        let auto_bind_conflict_msg = parse_native_zalo_conv_id(&conv.id)
            .and_then(|(conv_uin, _)| self.auto_bind_conflict_errors.get(conv_uin))
            .cloned();
        let can_queue_native_zalo_send = parse_native_zalo_conv_id(&conv.id).is_some_and(
            |(conv_uin, _)| {
                self.native_zalo.logged_in
                    && self.native_zalo.user_uin.trim() == conv_uin
                    && !self.auto_bind_conflict_errors.contains_key(conv_uin)
                    && !matches!(
                        native_zalo_routing_state(
                            conv_uin,
                            &self.connections,
                            &self.accounts,
                            self.safety.stop_all,
                        ),
                        NativeZaloRoutingState::AccountPaused | NativeZaloRoutingState::StopAll
                    )
            },
        ) && self.safety.connected
            && self.safety.bootstrap_loaded
            && !self.safety.stop_all
            && draft_non_empty
            && draft_snap.media_asset_ids.is_empty();
        if !is_native_zalo_conv_id(&conv.id) {
            if let Some(lock_msg) =
                check_colleague_composer_soft_lock(conv, self.current_user.as_ref())
            {
                return DeskComposerSendGate {
                    can_click_send: false,
                    block_reason: Some(lock_msg),
                    show_inline_hint: true,
                };
            }
        }
        if send_check.is_ok() || can_queue_native_zalo_send {
            return DeskComposerSendGate {
                can_click_send: true,
                block_reason: None,
                show_inline_hint: false,
            };
        }
        if let Some(msg) = auto_bind_conflict_msg {
            return DeskComposerSendGate {
                can_click_send: false,
                show_inline_hint: conv.send_block_reason.trim().is_empty(),
                block_reason: Some(msg),
            };
        }
        match send_check {
            Err(reason) => {
                let show_inline_hint = conv.send_block_reason.trim().is_empty()
                    && !matches!(
                        reason,
                        DeskSendBlockReason::EmptyPayload
                            | DeskSendBlockReason::UncertainPending
                            | DeskSendBlockReason::StopAllActive
                    );
                DeskComposerSendGate {
                    can_click_send: false,
                    block_reason: Some(reason.vietnamese_message().to_string()),
                    show_inline_hint,
                }
            }
            Ok(_) => DeskComposerSendGate {
                can_click_send: true,
                block_reason: None,
                show_inline_hint: false,
            },
        }
    }

    fn sync_os_clipboard_paste_input_with(
        &mut self,
        ctx: &egui::Context,
        win32_down: Option<bool>,
        backend: &dyn DeskTextClipboardBackend,
    ) {
        let (focused, now_secs, already_has_paste, key_paste_triggered) = ctx.input(|i| {
            let has_paste = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Paste(_)));
            let key_paste = i.events.iter().any(|e| match e {
                egui::Event::Key {
                    key: Key::V,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => modifiers.command || modifiers.ctrl || modifiers.mac_cmd,
                egui::Event::Key {
                    key: Key::Insert,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => modifiers.shift,
                _ => false,
            });
            (i.focused, i.time, has_paste, key_paste)
        });
        let egui_paste = focused && (already_has_paste || key_paste_triggered);
        let triggered =
            self.text_paste_gate
                .poll(focused, now_secs, egui_paste, win32_down);
        if !focused {
            self.last_win32_os_paste_secs = None;
            return;
        }
        if !triggered {
            if already_has_paste
                && self
                    .last_win32_os_paste_secs
                    .is_some_and(|prev| now_secs >= prev && (now_secs - prev) < 0.25)
            {
                self.last_win32_os_paste_secs = None;
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_))));
            }
            return;
        }
        let Some(raw) = backend.read_text() else {
            return;
        };
        let clean = normalize_and_cap_clipboard_text(&raw, MAX_CLIPBOARD_PASTE_BYTES);
        if clean.is_empty() {
            return;
        }
        if !already_has_paste && !key_paste_triggered && win32_down == Some(true) {
            self.last_win32_os_paste_secs = Some(now_secs);
        } else {
            self.last_win32_os_paste_secs = None;
        }
        ctx.input_mut(|i| {
            i.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
            i.events.push(egui::Event::Paste(clean));
        });
    }

    fn mirror_copy_text_output_with(
        &self,
        ctx: &egui::Context,
        backend: &dyn DeskTextClipboardBackend,
    ) {
        let text_opt = ctx.output(|o| {
            o.commands.iter().rev().find_map(|c| match c {
                egui::OutputCommand::CopyText(t) if !t.is_empty() => Some(t.clone()),
                _ => None,
            })
        });
        if let Some(text) = text_opt {
            if backend.write_text(&text) {
                ctx.output_mut(|o| {
                    o.commands
                        .retain(|c| !matches!(c, egui::OutputCommand::CopyText(_)));
                });
            }
        }
    }

    pub(super) fn tick_background_relay(&mut self, ctx: &egui::Context) -> Vec<DeskZaloRelayedTask> {
        if self.runtime_mode.is_client() {
            self.pending_zalo_actions.clear();
            return Vec::new();
        }
        let now_secs = ctx.input(|i| i.time);
        self.poll_events(ctx, now_secs);
        self.maybe_poll_zalo_outbound_relay(now_secs);
        let mut relayed = Vec::new();
        let mut keep = Vec::new();
        for act in self.pending_zalo_actions.drain(..) {
            match act {
                DeskNativeZaloAction::ExecuteRelayedSend(task) => relayed.push(task),
                other => keep.push(other),
            }
        }
        self.pending_zalo_actions = keep;
        relayed
    }

    fn maybe_poll_zalo_outbound_relay(&mut self, now_secs: f64) {
        if self.runtime_mode.is_client()
            || self.zalo_relay_in_flight
            || !self.safety.connected
            || !self.safety.bootstrap_loaded
            || (self.current_user.is_some() && !self.server_host_authorized)
            || self.safety.stop_all
            || !self.native_zalo.logged_in
            || !should_use_zalo_relay_mode(&self.cfg.base_url)
        {
            return;
        }
        let uin = self.native_zalo.user_uin.trim().to_string();
        if uin.is_empty() || !has_enabled_zalo_ctdozlite_connection(&uin, &self.connections) {
            return;
        }
        if self.next_zalo_relay_poll_at.is_some_and(|due| now_secs < due) {
            return;
        }
        if let Some(h) = &self.handle {
            if h.cmd_tx
                .send(DeskCmd::PollZaloOutboundRelay { uin })
                .is_ok()
            {
                self.zalo_relay_in_flight = true;
                self.next_zalo_relay_poll_at = Some(now_secs + 4.0);
            }
        }
    }

    pub(super) fn on_zalo_relay_send_finished(
        &mut self,
        task: DeskZaloRelayedTask,
        outcome: String,
        external_msg_id: String,
        error_message: String,
    ) {
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::CompleteZaloOutboundRelay {
                reaction_ack: task.reaction.is_some() && outcome == "SUCCEEDED",
                uin: task.uin,
                task_id: task.task_id,
                task_lease_generation: task.task_lease_generation,
                account_lock_generation: task.account_lock_generation,
                outcome,
                external_msg_id,
                error_message,
                staged_file_paths: task.staged_file_paths,
            });
        } else {
            self.zalo_relay_in_flight = false;
        }
    }

    pub fn render_workspace(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if !self.should_show_client_login_screen() {
            self.ensure_started(ui.ctx());
        }
        let ctx = ui.ctx().clone();
        self.maybe_poll_zalo_outbound_relay(ctx.input(|i| i.time));
        let backend = SystemTextClipboard;
        let win32_down = win32_paste_chord_down(&ctx);
        self.sync_os_clipboard_paste_input_with(&ctx, win32_down, &backend);
        self.render_panels(ui, pal);
        self.mirror_copy_text_output_with(&ctx, &backend);
    }

    fn should_show_client_login_screen(&self) -> bool {
        self.runtime_mode.is_client()
            && !self.safety.connected
            && !self.safety.bootstrap_loaded
            && (self.cfg.base_url.trim().is_empty()
                || self.cfg.api_token.trim().is_empty()
                || validate_bridge_base_url(&self.cfg.base_url).is_err())
    }

    fn render_client_login_screen(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if self.settings.is_none() {
            self.open_settings();
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_chat_canvas)
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(20))
                        .show(ui, |ui| {
                            ui.set_max_width(420.0);
                            ui.label(
                                RichText::new("Kết nối máy chủ & Đăng nhập Sale")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(16.0),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Máy Sale chạy ở chế độ Client (không cần đăng nhập Zalo cục bộ). Nhập địa chỉ máy chủ HTTPS và token phiên Sale được cấp để bắt đầu.",
                                )
                                .color(pal.text_secondary)
                                .size(12.0),
                            );
                            ui.add_space(12.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Mở cấu hình đăng nhập Sale")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(12.5),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                self.open_settings();
                            }
                        });
                });
            });
        let ctx = ui.ctx().clone();
        self.render_settings_modal(&ctx, pal);
    }

    fn render_panels(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        self.embedded_rect = None;
        if self.should_show_client_login_screen() {
            self.render_client_login_screen(ui, pal);
            return;
        }
        let ctx = ui.ctx().clone();
        let w = ui.available_rect_before_wrap().width();
        let narrow = w < 800.0;
        let wide = w >= 1120.0;
        let docked = wide && !self.crm_collapsed;
        let group_dock = docked && w >= 1360.0 && self.safety.active_conv.as_ref()
            .is_some_and(|c| c.peer_kind == "GROUP" && c.channel_type == "ZALO");
        let dock_width = if group_dock { (w * 0.215).clamp(300.0, 420.0) } else { (w * 0.26).min(440.0) };
        let dock_range = if group_dock { (w * 0.19).clamp(270.0, 380.0)..=(w * 0.26).clamp(350.0, 440.0) }
            else { (w * 0.24).clamp(270.0, 400.0)..=(w * 0.27).clamp(320.0, 440.0) };
        if wide {
            self.show_details = false;
        }
        if !narrow {
            self.narrow_list = false;
            egui::Panel::left("citilap_desk_sidebar")
                .resizable(true)
                .default_size(if docked { dock_width } else { 300.0 })
                .size_range(if docked { dock_range.clone() } else { 260.0..=(w * 0.32).clamp(260.0, 380.0) })
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin::same(10)),
                )
                .show(ui, |ui| self.render_sidebar(ui, pal, wide));
        }
        if docked {
            egui::Panel::right("citilap_desk_crm")
                .resizable(true)
                .default_size(dock_width)
                .size_range(dock_range)
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin::same(10)),
                )
                .show(ui, |ui| self.render_right_panel(ui, pal));
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_chat_canvas)
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| {
                if narrow && !self.narrow_list && self.safety.selected_conv_id.is_some() {
                    ui.horizontal(|ui| {
                        if ui.button("‹ Hội thoại").clicked() {
                            // Keep the loaded page, draft and scroll anchor when returning to the list.
                            self.narrow_list = true;
                            self.show_details = false;
                            self.emoji_popover_open = false;
                            self.attach_menu_open = false;
                        } else if ui.button("Khách hàng · Kho · Ảnh").clicked() {
                            self.show_details = !self.show_details;
                        }
                    });
                }
                if narrow && (self.narrow_list || self.safety.selected_conv_id.is_none()) {
                    self.render_sidebar(ui, pal, wide);
                    return;
                }
                if self.embedded_conv.is_some() {
                    if self.can_embed_native() && self.embedded_conv == self.safety.selected_conv_id {
                        let back = ui.horizontal(|ui| {
                            let clicked = ui.button("‹ Chat Desk").clicked();
                            ui.label("Zalo gốc · Gửi trực tiếp bằng tài khoản Host");
                            clicked
                        }).inner;
                        if !back {
                            self.embedded_rect = Some(ui.available_rect_before_wrap());
                            return;
                        }
                    }
                    self.embedded_conv = None;
                }
                self.render_chat_center(ui, pal);
            });
        if self.show_channel_rail {
            let mut open = true;
            let screen = ctx.content_rect();
            let max_rail_w = (screen.width() - 24.0).max(200.0);
            let max_rail_h = (screen.height() - 60.0).max(220.0);
            egui::Window::new("Kênh · Hàng đợi · Bộ lọc đã lưu")
                .open(&mut open)
                .default_width(300.0_f32.min(max_rail_w))
                .max_width(max_rail_w)
                .default_height((screen.height() * 0.74).clamp(220.0_f32.min(max_rail_h), max_rail_h))
                .max_height(max_rail_h)
                .show(&ctx, |ui| self.render_channel_rail(ui, pal));
            self.show_channel_rail = open;
        }
        if !wide && self.show_details {
            let mut open = true;
            let screen = ctx.content_rect();
            let max_det_w = (screen.width() - 24.0).max(240.0);
            let max_det_h = (screen.height() - 60.0).max(220.0);
            egui::Window::new("Chi tiết hội thoại")
                .open(&mut open)
                .default_width(320.0_f32.min(max_det_w))
                .max_width(max_det_w)
                .default_height((screen.height() * 0.74).clamp(220.0_f32.min(max_det_h), max_det_h))
                .max_height(max_det_h)
                .show(&ctx, |ui| self.render_right_panel(ui, pal));
            self.show_details = open;
        }
        if self.image_viewer.is_some() {
            self.render_image_viewer_window(&ctx, pal);
        }
        if self.doc_viewer.is_some() {
            self.render_doc_viewer_window(&ctx, pal);
        }
        if self.settings.is_some() {
            self.render_settings_modal(&ctx, pal);
        }
        self.render_bridge_phone(&ctx);
        if self.show_health {
            self.render_health_window(&ctx, pal);
        }
    }

    fn render_image_viewer_window(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.image_viewer.take() else {
            return;
        };
        if !self.media_access_allowed() { return; }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        if viewer.urls.len() > 1 {
            let (left, right) =
                ctx.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
            if left {
                viewer.step_prev();
            } else if right {
                viewer.step_next();
            }
        }
        let mut copy_requested = false;
        let mut save_requested = false;
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::C)) {
            copy_requested = true;
        }
        let current_url = match viewer.current_url() {
            Some(u) => u.to_string(),
            None => return,
        };
        let is_ready = matches!(self.images.get(&current_url), Some(DeskImage::Ready(_)));
        let is_failed = matches!(self.images.get(&current_url), Some(DeskImage::Failed));
        if is_ready {
            self.images.touch(&current_url);
        }
        let active_tex = match self.images.get(&current_url) {
            Some(DeskImage::Ready(ready)) => Some(ready.texture.clone()),
            _ => None,
        };
        if active_tex.is_none() && !is_failed {
            request_desk_image_fetch(
                &current_url,
                &mut self.images,
                self.handle.as_ref(),
                &self.media_gen,
                false,
            );
        }

        let screen = ctx.content_rect();
        let max_win_w = (screen.width() - 32.0).max(280.0);
        let max_win_h = (screen.height() - 56.0).max(240.0);
        let win_w = (screen.width() * 0.86).clamp(320.0_f32.min(max_win_w), max_win_w);
        let win_h = (screen.height() * 0.84).clamp(260.0_f32.min(max_win_h), max_win_h);
        let mut open = true;
        let mut retry_fetch = false;
        let total = viewer.urls.len();
        let title = if total > 1 {
            format!("Xem ảnh ({} / {})", viewer.index + 1, total)
        } else {
            "Xem ảnh".to_string()
        };

        egui::Window::new(title)
            .id(egui::Id::unique("citilap_desk_image_viewer"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(win_w)
            .default_height(win_h)
            .max_width(max_win_w)
            .max_height(max_win_h)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    if total > 1 {
                        if ui
                            .add_enabled(
                                viewer.index > 0,
                                egui::Button::new("‹")
                                    .min_size(Vec2::new(28.0, 26.0))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text("Ảnh trước (←)")
                            .clicked()
                        {
                            viewer.step_prev();
                        }
                        ui.label(
                            RichText::new(format!("{} / {}", viewer.index + 1, total))
                                .strong()
                                .color(pal.text_primary)
                                .size(12.0),
                        );
                        if ui
                            .add_enabled(
                                viewer.index + 1 < total,
                                egui::Button::new("›")
                                    .min_size(Vec2::new(28.0, 26.0))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text("Ảnh sau (→)")
                            .clicked()
                        {
                            viewer.step_next();
                        }
                        ui.separator();
                    }
                    if ui
                        .add(
                            egui::Button::new("−")
                                .min_size(Vec2::new(28.0, 26.0))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Thu nhỏ (-25%)")
                        .clicked()
                    {
                        viewer.zoom_out();
                    }
                    let pct_label = if viewer.fit_mode {
                        "Vừa".to_string()
                    } else {
                        format!("{:.0}%", viewer.zoom * 100.0)
                    };
                    ui.label(
                        RichText::new(pct_label)
                            .strong()
                            .color(pal.primary_hover)
                            .size(11.8),
                    );
                    if ui
                        .add(
                            egui::Button::new("+")
                                .min_size(Vec2::new(28.0, 26.0))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Phóng to (+25%)")
                        .clicked()
                    {
                        viewer.zoom_in();
                    }
                    if toolbar_button(ui, "100%", !viewer.fit_mode && (viewer.zoom - 1.0).abs() < 0.01, pal)
                        .clicked()
                    {
                        viewer.set_actual_size();
                    }
                    if toolbar_button(ui, "Vừa màn hình", viewer.fit_mode, pal).clicked() {
                        viewer.set_fit_screen();
                    }
                    if ui
                        .add_enabled(
                            is_ready,
                            egui::Button::new(
                                RichText::new("Sao chép ảnh")
                                    .color(pal.text_primary)
                                    .size(11.5),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(0.0, 26.0)),
                        )
                        .on_hover_text("Sao chép ảnh vào bộ nhớ tạm (Ctrl+C)")
                        .clicked()
                    {
                        copy_requested = true;
                    }
                    if ui
                        .add_enabled(
                            is_ready,
                            egui::Button::new(
                                RichText::new("Lưu ảnh...")
                                    .color(pal.text_primary)
                                    .size(11.5),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(0.0, 26.0)),
                        )
                        .on_hover_text("Lưu ảnh về máy")
                        .clicked()
                    {
                        save_requested = true;
                    }
                });
                if !viewer.sender_name.is_empty() || !viewer.timestamp.is_empty() {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("{} · {}", viewer.sender_name, viewer.timestamp))
                            .color(pal.text_muted)
                            .size(10.8),
                    );
                }
                ui.add_space(6.0);
                let stage_size = Vec2::new(
                    ui.available_width().max(180.0),
                    (ui.available_height() - 4.0).max(160.0),
                );
                let (stage_rect, stage_resp) =
                    ui.allocate_exact_size(stage_size, Sense::click_and_drag());
                let painter = ui.painter().with_clip_rect(stage_rect);
                painter.rect_filled(stage_rect, CornerRadius::same(8), Color32::from_rgb(16, 18, 24));
                let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > f32::EPSILON
                    && ctx
                        .input(|i| i.pointer.hover_pos())
                        .is_some_and(|p| stage_rect.contains(p))
                {
                    let (new_zoom, next_accum) =
                        modals::image_viewer_wheel_zoom(viewer.zoom, viewer.wheel_accum, scroll_y, 40.0);
                    viewer.wheel_accum = next_accum;
                    if (new_zoom - viewer.zoom).abs() > f32::EPSILON {
                        let old_zoom = viewer.zoom.max(0.25);
                        viewer.fit_mode = false;
                        if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                            let rel = ptr - (stage_rect.center() + viewer.pan);
                            viewer.pan -= rel * (new_zoom / old_zoom - 1.0);
                        }
                        viewer.zoom = new_zoom;
                    }
                }
                if let Some(tex) = active_tex {
                    let [tw, th] = tex.resolution();
                    let tw_f = tw.max(1) as f32;
                    let th_f = th.max(1) as f32;
                    let (disp_w, disp_h) = if viewer.fit_mode {
                        let fit = ((stage_size.x - 16.0).max(64.0) / tw_f)
                            .min((stage_size.y - 16.0).max(64.0) / th_f)
                            .min(1.5);
                        (tw_f * fit * viewer.zoom, th_f * fit * viewer.zoom)
                    } else {
                        (tw_f * viewer.zoom, th_f * viewer.zoom)
                    };
                    let max_pan_x = ((disp_w - stage_size.x + 24.0) * 0.5).max(0.0);
                    let max_pan_y = ((disp_h - stage_size.y + 24.0) * 0.5).max(0.0);
                    if stage_resp.dragged_by(egui::PointerButton::Primary)
                        && (max_pan_x > 0.5 || max_pan_y > 0.5)
                    {
                        viewer.pan += stage_resp.drag_delta();
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                    viewer.pan.x = viewer.pan.x.clamp(-max_pan_x, max_pan_x);
                    viewer.pan.y = viewer.pan.y.clamp(-max_pan_y, max_pan_y);
                    if stage_resp.double_clicked() {
                        if viewer.fit_mode {
                            viewer.fit_mode = false;
                            viewer.zoom = 2.0;
                        } else {
                            viewer.set_fit_screen();
                        }
                    }
                    let img_rect =
                        Rect::from_center_size(stage_rect.center() + viewer.pan, Vec2::new(disp_w, disp_h));
                    painter.image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if is_failed {
                    painter.text(
                        stage_rect.center() - Vec2::new(0.0, 12.0),
                        egui::Align2::CENTER_CENTER,
                        "Không tải được hình ảnh.",
                        FontId::proportional(13.0),
                        pal.text_secondary,
                    );
                    if stage_resp.clicked() {
                        retry_fetch = true;
                    }
                    painter.text(
                        stage_rect.center() + Vec2::new(0.0, 12.0),
                        egui::Align2::CENTER_CENTER,
                        "Bấm vào khung để thử tải lại",
                        FontId::proportional(11.5),
                        pal.primary_hover,
                    );
                } else {
                    painter.text(
                        stage_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Đang tải hình ảnh...",
                        FontId::proportional(13.0),
                        pal.text_muted,
                    );
                }
            });

        if retry_fetch {
            request_desk_image_fetch(
                &current_url,
                &mut self.images,
                self.handle.as_ref(),
                &self.media_gen,
                true,
            );
        }
        if copy_requested {
            self.trigger_copy_image(ctx, &current_url);
        }
        if save_requested {
            self.trigger_save_image(ctx, &current_url);
        }
        if open {
            self.image_viewer = Some(viewer);
        }
    }

    fn render_doc_viewer_window(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.doc_viewer.take() else {
            return;
        };
        if !self.media_access_allowed() { return; }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        if viewer.page_textures.is_empty() {
            if let Some(parsed) = viewer.parsed.as_ref() {
                if !parsed.visual_pages.is_empty() {
                    viewer.page_textures = parsed
                        .visual_pages
                        .iter()
                        .enumerate()
                        .map(|(i, img)| {
                            ctx.load_texture(
                                format!("desk-doc-page-{i}"),
                                img.clone(),
                                egui::TextureOptions::LINEAR,
                            )
                        })
                        .collect();
                }
            }
        }
        let screen = ctx.content_rect();
        let max_w = (screen.width() - 32.0).max(280.0);
        let max_h = (screen.height() - 60.0).max(240.0);
        let win_w = (screen.width() * 0.78).clamp(320.0_f32.min(max_w), max_w);
        let win_h = (screen.height() * 0.8).clamp(260.0_f32.min(max_h), max_h);
        let mut open = true;
        let title = format!("Xem tài liệu · {}", truncate_chars(&viewer.filename, 42));
        let mut copied_text = false;

        egui::Window::new(title)
            .id(egui::Id::unique("citilap_desk_doc_viewer"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(win_w)
            .default_height(win_h)
            .max_width(max_w)
            .max_height(max_h)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                let has_visual = !viewer.page_textures.is_empty();
                let has_text = viewer
                    .parsed
                    .as_ref()
                    .is_some_and(|p| !p.text.trim().is_empty());
                ui.horizontal_wrapped(|ui| {
                    if has_visual {
                        if toolbar_button(
                            ui,
                            &format!("Xem trang ({})", viewer.page_textures.len()),
                            !viewer.text_mode,
                            pal,
                        )
                        .clicked()
                        {
                            viewer.text_mode = false;
                        }
                        if has_text
                            && toolbar_button(ui, "Văn bản", viewer.text_mode, pal).clicked()
                        {
                            viewer.text_mode = true;
                        }
                    }
                    if is_safe_https_external_url(&viewer.url) {
                        ui.hyperlink_to("Mở bản gốc", &viewer.url);
                    }
                    if has_text && ui.small_button("Sao chép nội dung").clicked() {
                        if let Some(p) = viewer.parsed.as_ref() {
                            ctx.copy_text(p.text.clone());
                            copied_text = true;
                        }
                    }
                });
                ui.add_space(6.0);
                if viewer.loading {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(16.0).color(pal.primary));
                        ui.label(
                            RichText::new("Đang tải và xử lý tài liệu...")
                                .color(pal.text_secondary)
                                .size(12.5),
                        );
                    });
                    return;
                }
                if let Some(err) = viewer.error.as_deref() {
                    egui::Frame::NONE
                        .fill(pal.soft_tint(pal.danger_text))
                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger_text)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(err)
                                    .color(pal.danger_text)
                                    .size(12.0),
                            );
                        });
                    return;
                }
                let Some(parsed) = viewer.parsed.as_ref() else {
                    ui.label(
                        RichText::new("Không có dữ liệu xem trước.")
                            .color(pal.text_muted)
                            .size(12.0),
                    );
                    return;
                };
                if has_visual && !viewer.text_mode {
                    egui::ScrollArea::both()
                        .id_salt("desk_doc_visual_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let target_w = (ui.available_width() - 20.0).max(200.0);
                            for (idx, tex) in viewer.page_textures.iter().enumerate() {
                                let [tw, th] = tex.resolution();
                                let aspect = (th.max(1) as f32) / (tw.max(1) as f32);
                                let draw_h = (target_w * aspect).max(100.0);
                                egui::Frame::NONE
                                    .fill(Color32::WHITE)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(Vec2::new(target_w, draw_h)),
                                        );
                                    });
                                ui.label(
                                    RichText::new(format!(
                                        "Trang {} / {}",
                                        idx + 1,
                                        viewer.page_textures.len()
                                    ))
                                    .color(pal.text_muted)
                                    .size(11.0),
                                );
                                ui.add_space(8.0);
                            }
                        });
                } else if !parsed.sheets.is_empty() {
                    if parsed.sheets.len() > 1 {
                        ui.horizontal_wrapped(|ui| {
                            for (idx, sh) in parsed.sheets.iter().enumerate() {
                                if toolbar_button(ui, &sh.name, viewer.active_sheet == idx, pal)
                                    .clicked()
                                {
                                    viewer.active_sheet = idx;
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                    let safe_idx = viewer
                        .active_sheet
                        .min(parsed.sheets.len().saturating_sub(1));
                    let sheet = &parsed.sheets[safe_idx];
                    let cols = sheet
                        .rows
                        .iter()
                        .map(|r| r.len())
                        .max()
                        .unwrap_or(0)
                        .min(crate::doc_preview::MAX_SHEET_COLS);
                    egui::ScrollArea::both()
                        .id_salt(("desk_doc_sheet_scroll", safe_idx))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Grid::new(("desk_doc_sheet_grid", safe_idx))
                                .striped(true)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    for (ri, row) in sheet.rows.iter().enumerate() {
                                        ui.label(
                                            RichText::new((ri + 1).to_string())
                                                .color(pal.text_muted)
                                                .size(11.0),
                                        );
                                        for ci in 0..cols {
                                            let cell =
                                                row.get(ci).map(String::as_str).unwrap_or("");
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(cell)
                                                        .color(pal.text_primary)
                                                        .size(11.5),
                                                )
                                                .selectable(true),
                                            );
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                } else {
                    let is_code = crate::doc_preview::is_code_ext(&viewer.ext);
                    egui::ScrollArea::both()
                        .id_salt("desk_doc_text_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut rich = RichText::new(&parsed.text)
                                .color(pal.text_primary)
                                .size(12.0);
                            if is_code {
                                rich = rich.monospace();
                            }
                            ui.add(egui::Label::new(rich).selectable(true).wrap());
                        });
                }
            });

        if copied_text {
            self.set_notice("Đã sao chép nội dung tài liệu.".to_string());
        }
        if open {
            self.doc_viewer = Some(viewer);
        }
    }

    fn start_phone_lookup(&mut self, phone: String) {
        self.phone_dialog = Some(PhoneDialog {
            phone: if looks_like_zalo_phone(&phone) { phone } else { String::new() },
            ..Default::default()
        });
        self.phone_action(PhoneAction::Accounts);
    }

    fn phone_action(&mut self, action: PhoneAction) {
        let Some(d) = self.phone_dialog.as_mut() else { return };
        d.notice.clear();
        d.found = None;
        self.phone_seq = self.phone_seq.wrapping_add(1);
        d.busy = self.handle.as_ref().is_some_and(|h| h.cmd_tx.send(DeskCmd::Phone(self.phone_seq, action)).is_ok());
        if !d.busy { d.notice = "Chưa kết nối Bridge.".into(); }
    }

    fn render_bridge_phone(&mut self, ctx: &egui::Context) {
        let Some(d) = self.phone_dialog.as_mut() else { return };
        let mut open = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut action = None;
        egui::Window::new("Tra SĐT trên Zalo").open(&mut open).collapsible(false)
            .resizable(false).default_width(350.0).show(ctx, |ui| {
                ui.add_enabled_ui(!d.busy, |ui| {
                    let before = d.account.clone();
                    egui::ComboBox::from_id_salt("bridge_phone_account")
                        .selected_text(d.accounts.iter().find(|a| a.0 == d.account)
                            .map(|a| a.1.as_str()).unwrap_or("Chọn nick Zalo"))
                        .show_ui(ui, |ui| {
                            for (id, name) in &d.accounts {
                                ui.selectable_value(&mut d.account, id.clone(), name);
                            }
                        });
                    let input = ui.add(egui::TextEdit::singleline(&mut d.phone)
                        .hint_text("Số điện thoại Việt Nam").char_limit(24));
                    if input.changed() || before != d.account {
                        d.found = None;
                        if !d.accounts.is_empty() { d.notice.clear(); }
                    }
                    let valid = !d.account.is_empty() && looks_like_zalo_phone(&d.phone);
                    if ui.add_enabled(valid, egui::Button::new("Tra cứu")).clicked() {
                        action = Some(PhoneAction::Lookup { account_id: d.account.clone(), phone: d.phone.trim().to_owned() });
                    }
                    if let Some((id, name)) = &d.found {
                        ui.separator();
                        ui.strong(name);
                        if ui.button("Mở hội thoại").clicked() {
                            action = Some(PhoneAction::Open { account_id: d.account.clone(), lookup_id: id.clone() });
                        }
                    }
                });
                if d.busy { ui.spinner(); }
                if !d.notice.is_empty() { ui.label(&d.notice); }
            });
        if !open { self.phone_dialog = None; }
        else if let Some(action) = action { self.phone_action(action); }
    }

    fn render_health_window(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let mut open = self.show_health;
        let mut refresh_clicked = false;
        let screen = ctx.content_rect();
        let win_w = (screen.width() - 28.0).clamp(280.0_f32.min((screen.width() - 28.0).max(200.0)), 760.0);
        let win_h = (screen.height() - 80.0).clamp(240.0_f32.min((screen.height() - 80.0).max(180.0)), 560.0);
        egui::Window::new("Trạng thái kênh & Hàng đợi")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(win_w)
            .default_height(win_h)
            .max_width(win_w)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let btn_lbl = if self.health_loading {
                        "Đang tải..."
                    } else {
                        "Làm mới số liệu"
                    };
                    if ui
                        .add_enabled(
                            !self.health_loading,
                            egui::Button::new(
                                RichText::new(btn_lbl)
                                    .strong()
                                    .color(pal.primary_fg)
                                    .size(11.5),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        refresh_clicked = true;
                    }
                    if let Some(h) = &self.health {
                        if h.stop_all {
                            paint_status_pill(ui, "STOP_ALL ĐANG BẬT", pal.danger_text, pal);
                        } else {
                            paint_status_pill(ui, "Hoạt động bình thường", pal.accent_online, pal);
                        }
                        ui.label(
                            RichText::new(format!("Seq: {}", h.latest_seq))
                                .color(pal.text_muted)
                                .size(11.0),
                        );
                    }
                });
                ui.add_space(6.0);
                if !self.health_error.is_empty() {
                    egui::Frame::NONE
                        .fill(pal.soft_tint(pal.danger_text))
                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger_text)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&self.health_error)
                                    .color(pal.danger_text)
                                    .size(11.5),
                            );
                        });
                    ui.add_space(6.0);
                }
                if self.runtime_mode.is_host() {
                    let host_ov = self.host_status_overview();
                    egui::Frame::NONE
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.75)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("1. Trạng thái kết nối Bridge")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(11.8),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} — {}",
                                    host_ov.bridge.label, host_ov.bridge.detail
                                ))
                                .color(if host_ov.bridge.connected {
                                    pal.accent_online
                                } else {
                                    pal.warning
                                })
                                .size(11.2),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("2. Tình trạng từng nick Zalo")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(11.8),
                            );
                            for nick in &host_ov.nicks {
                                let uin_part = if nick.uin.is_empty() {
                                    String::new()
                                } else {
                                    format!(" (UIN: {})", nick.uin)
                                };
                                let prefix = if nick.is_active_native { "● " } else { "○ " };
                                ui.label(
                                    RichText::new(format!(
                                        "{prefix}{}{uin_part}: {}",
                                        nick.label, nick.status
                                    ))
                                    .color(if nick.status.starts_with("WRONG_UIN") {
                                        pal.danger_text
                                    } else if nick.status.starts_with("CONNECTED") {
                                        pal.accent_online
                                    } else {
                                        pal.text_secondary
                                    })
                                    .size(11.0),
                                );
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("3. Tình trạng hàng đợi đẩy Zalo")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(11.8),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Chờ: {} · Đang bay: {} · Cách ly: {} · {}",
                                    host_ov.push_queue.pending,
                                    host_ov.push_queue.in_flight,
                                    host_ov.push_queue.quarantined,
                                    host_ov.push_queue.retry_label
                                ))
                                .color(if host_ov.push_queue.auth_paused {
                                    pal.danger_text
                                } else {
                                    pal.text_secondary
                                })
                                .size(11.0),
                            );
                        });
                    ui.add_space(8.0);
                }
                let Some(h) = self.health.clone() else {
                    let empty_msg = if self.health_loading {
                        "Đang tải trạng thái..."
                    } else {
                        "Chưa có dữ liệu trạng thái. Bấm Làm mới số liệu để tải."
                    };
                    ui.label(RichText::new(empty_msg).color(pal.text_muted).size(12.0));
                    return;
                };
                egui::ScrollArea::vertical()
                    .id_salt("citilap_desk_health_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width().max(180.0));
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Hàng đợi gửi: {} (Chờ: {} · Đang thuê: {} · Đang gửi: {} · UNCERTAIN: {} · Cách ly: {} · Tuổi cũ nhất: {})",
                                        h.queue.depth,
                                        h.queue.pending_count,
                                        h.queue.leased_count,
                                        h.queue.sending_count,
                                        h.queue.uncertain_count,
                                        h.queue.quarantined_count,
                                        format_health_seconds(h.queue.oldest_queue_age_seconds),
                                    ))
                                    .color(pal.text_primary)
                                    .size(11.3),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Biên nhận {}h: {} ({}/{}) · Lỗi: {} · UNCERTAIN: {}",
                                        h.delivery_receipts.window_hours,
                                        format_health_rate(h.delivery_receipts.receipt_rate),
                                        h.delivery_receipts.sent_with_receipt,
                                        h.delivery_receipts.sent,
                                        h.delivery_receipts.failed,
                                        h.delivery_receipts.uncertain,
                                    ))
                                    .color(pal.text_secondary)
                                    .size(11.2),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(format!(
                                        "SSE (từ lúc Bridge chạy): Đang kết nối {} · Kết nối lại {} · Đồng bộ lại {} · Tràn hàng đợi {}",
                                        h.sse.active_subscribers,
                                        h.sse.reconnect_count,
                                        h.sse.resync_count,
                                        h.sse.overflow_count,
                                    ))
                                    .color(pal.text_secondary)
                                    .size(11.2),
                                );
                                if h.sse.overflow_count > 0 {
                                    ui.label(
                                        RichText::new(
                                            "Tràn hàng đợi là bộ đếm cộng dồn từ lúc Bridge khởi động khi có client đọc chậm hoặc đợt sự kiện dồn (Bridge tự gửi resync trong luồng, không đồng nghĩa mất kết nối).",
                                        )
                                        .color(pal.text_muted)
                                        .size(10.3),
                                    );
                                }
                            });

                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Tổng hợp theo nhà cung cấp")
                                .strong()
                                .color(pal.text_primary)
                                .size(12.2),
                        );
                        ui.add_space(4.0);
                        if h.providers.is_empty() {
                            ui.label(
                                RichText::new("Chưa có dữ liệu nhà cung cấp.")
                                    .color(pal.text_muted)
                                    .size(11.3),
                            );
                        } else {
                            for p in &h.providers {
                                egui::Frame::NONE
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.55)))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width((ui.available_width() - 4.0).max(160.0));
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(&p.provider)
                                                    .strong()
                                                    .color(pal.text_primary)
                                                    .size(11.5),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "OK {}/{} · Gửi được {} · Độ trễ tối đa {} · P50/P95 {}/{} · Hàng đợi {} · UNCERTAIN {} · Biên nhận {} · Khử trùng {}",
                                                    p.connections_ok,
                                                    p.connections_total,
                                                    p.connections_writable,
                                                    format_health_seconds(p.max_sync_lag_seconds),
                                                    format_health_ms(p.p50_ms),
                                                    format_health_ms(p.p95_ms),
                                                    p.queue_depth,
                                                    p.uncertain_count,
                                                    format_health_rate(p.receipt_rate),
                                                    format_health_rate(p.dedup_rate),
                                                ))
                                                .color(pal.text_secondary)
                                                .size(10.8),
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }

                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Chi tiết kết nối")
                                .strong()
                                .color(pal.text_primary)
                                .size(12.2),
                        );
                        ui.add_space(4.0);
                        if h.connections.is_empty() {
                            ui.label(
                                RichText::new("Chưa có kết nối kênh nào.")
                                    .color(pal.text_muted)
                                    .size(11.3),
                            );
                        } else {
                            for c in &h.connections {
                                let state_col = health_state_color(&c.state, pal);
                                let write_lbl = if c.effective_writable {
                                    "Có thể gửi"
                                } else {
                                    "Chỉ đọc / Khóa"
                                };
                                let write_col = if c.effective_writable {
                                    pal.accent_online
                                } else {
                                    pal.warning
                                };
                                egui::Frame::NONE
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::same(9))
                                    .show(ui, |ui| {
                                        ui.set_width((ui.available_width() - 4.0).max(160.0));
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(&c.label)
                                                    .strong()
                                                    .color(pal.text_primary)
                                                    .size(11.8),
                                            );
                                            paint_mini_badge(ui, &c.provider, pal.primary_hover, pal);
                                            paint_mini_badge(ui, &c.state, state_col, pal);
                                            paint_mini_badge(
                                                ui,
                                                &format!("Quyền: {}", c.perm_level),
                                                pal.text_secondary,
                                                pal,
                                            );
                                            paint_mini_badge(ui, write_lbl, write_col, pal);
                                        });
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "Thành công gần nhất: {} · Độ trễ đồng bộ: {}",
                                                c.last_success_at.as_deref().unwrap_or("Chưa ghi nhận"),
                                                format_health_seconds(c.sync_lag_seconds),
                                            ))
                                            .color(pal.text_secondary)
                                            .size(10.8),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "Con trỏ: {} · Lỗi gần nhất: {}",
                                                c.cursor.as_deref().unwrap_or("—"),
                                                c.last_error_code.as_deref().unwrap_or("Không có"),
                                            ))
                                            .color(if c.last_error_code.is_some() {
                                                pal.danger_text
                                            } else {
                                                pal.text_muted
                                            })
                                            .size(10.8),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "P50/P95: {}/{} · Hàng đợi: {} · UNCERTAIN: {} · Biên nhận 24h: {} · Khử trùng: {}",
                                                format_health_ms(c.p50_ms),
                                                format_health_ms(c.p95_ms),
                                                c.queue_depth,
                                                c.uncertain_count,
                                                format_health_rate(c.receipt_rate),
                                                format_health_rate(c.dedup_rate),
                                            ))
                                            .color(pal.text_secondary)
                                            .size(10.8),
                                        );
                                    });
                                ui.add_space(5.0);
                            }
                        }
                    });
            });
        if !open {
            self.show_health = false;
        }
        if refresh_clicked {
            self.ensure_started(ctx);
            self.dispatch_fetch_health();
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut draft) = self.settings.take() else { return };
        let mut open = true;
        let mut close = false;
        let screen = ctx.content_rect();
        let max_modal_w = (screen.width() - 24.0).max(260.0);
        let modal_w = 360.0_f32.min(max_modal_w);
        let modal_title = if self.runtime_mode.is_client() {
            "Kết nối máy chủ & Đăng nhập Sale"
        } else {
            "Cấu hình CitiLap Desk (Host)"
        };
        egui::Window::new(modal_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(modal_w)
            .max_width(modal_w)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(16))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.is_dark { 150 } else { 40 }),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_min_width((modal_w - 32.0).max(200.0));
                ui.horizontal(|ui| {
                    let st_color = if self.safety.connected {
                        pal.accent_online
                    } else {
                        pal.warning
                    };
                    let st_label = if self.safety.connected {
                        "Đã kết nối Bridge"
                    } else {
                        "Chưa kết nối Bridge"
                    };
                    paint_status_pill(ui, st_label, st_color, pal);
                });
                ui.add_space(10.0);

                ui.label(
                    RichText::new("Bridge URL")
                        .color(pal.text_secondary)
                        .size(11.5),
                );
                ui.add_space(2.0);
                let old_url = draft.base_url.clone();
                let edited = ui.add(
                    egui::TextEdit::singleline(&mut draft.base_url)
                        .hint_text(default_bridge_url_hint(self.runtime_mode))
                        .desired_width(f32::INFINITY),
                );
                let same_origin = same_bridge_origin(&self.cfg.base_url, &draft.base_url);
                if edited.changed() && !same_bridge_origin(&old_url, &draft.base_url) {
                    draft.api_token.zeroize();
                    draft.remember_token = false;
                    if same_origin && !self.token_from_ambient {
                        draft.api_token.push_str(&self.cfg.api_token);
                        draft.remember_token = self.remember_token;
                    }
                }
                if validate_bridge_base_url(&draft.base_url).is_err() {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(unsafe_bridge_url_vietnamese_error())
                                .color(pal.danger_text)
                                .size(11.0),
                        )
                        .wrap(),
                    );
                } else if !same_origin {
                    ui.colored_label(pal.warning, "Đổi máy chủ sẽ xóa bản nháp và tệp đính kèm cũ. Hãy nhập token mới.");
                }

                ui.add_space(8.0);
                let token_label = if self.runtime_mode.is_client() {
                    "Token phiên Sale"
                } else {
                    "API Token (Host / Quản trị)"
                };
                ui.label(
                    RichText::new(token_label)
                        .color(pal.text_secondary)
                        .size(11.5),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::TextEdit::singleline(&mut *draft.api_token)
                        .id_salt(("desk_token", &draft.base_url))
                        .password(true)
                        .hint_text(if same_origin && self.token_from_ambient {
                            "Để trống để dùng token từ trình khởi chạy"
                        } else {
                            "Nhập token kết nối..."
                        })
                        .desired_width(f32::INFINITY),
                );
                let ambient = same_origin && self.token_from_ambient
                    && !self.is_new_bridge_token(&draft.api_token);
                if ambient {
                    ui.small("Token từ trình khởi chạy chỉ dùng trong phiên này.");
                } else if cfg!(windows) {
                    ui.checkbox(&mut draft.remember_token, "Ghi nhớ token cho tài khoản Windows này");
                    if self.remember_token && !draft.remember_token {
                        ui.small("Lưu sẽ xóa token đã ghi nhớ. Token mới chỉ dùng trong phiên này.");
                    }
                } else {
                    ui.small("Máy này chưa hỗ trợ bảo vệ token. Token chỉ dùng trong phiên này.");
                }
                if self.preserve_settings_file {
                    ui.small(if !ambient && draft.remember_token && !draft.api_token.trim().is_empty() {
                        "Lưu sẽ thay thế cấu hình và token đã ghi nhớ."
                    } else {
                        "Tệp cũ được giữ nguyên. Thay đổi chỉ áp dụng trong phiên này."
                    });
                }

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Tên Sale hiển thị")
                        .color(pal.text_secondary)
                        .size(11.5),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::TextEdit::singleline(&mut draft.sender_name)
                        .hint_text("VD: Long Sale")
                        .desired_width(f32::INFINITY),
                );
                if let Some(err) = &draft.error {
                    ui.colored_label(pal.danger_text, err);
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let save_btn = egui::Button::new(
                            RichText::new("Lưu & Kết nối")
                                .strong()
                                .color(pal.primary_fg)
                                .size(12.5),
                        )
                        .fill(pal.primary)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(112.0, 30.0));
                        if ui
                            .add(save_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let Some(target) = self.settings_path.clone() else {
                                draft.error = Some("Không xác định được nơi lưu cấu hình Desk.".into());
                                return;
                            };
                            match self.apply_bridge_settings(
                                &draft.base_url,
                                &draft.api_token,
                                &draft.sender_name,
                                draft.remember_token,
                                Some(&target),
                            ) {
                                Ok(()) => {
                                    self.set_notice(if self.preserve_settings_file {
                                        "Đã cập nhật cho phiên này. Tệp cấu hình cũ được giữ nguyên.".into()
                                    } else if self.remember_token {
                                        "Đã lưu cấu hình và bảo vệ token bằng tài khoản Windows.".into()
                                    } else {
                                        "Đã lưu cấu hình. Token chỉ dùng trong phiên này.".into()
                                    });
                                    close = true;
                                }
                                Err(err) => draft.error = Some(err),
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Đóng").color(pal.text_secondary).size(12.5),
                                )
                                .fill(pal.bg_hover)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(68.0, 30.0)),
                            )
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            });
        if open && !close {
            self.settings = Some(draft);
        }
    }

    fn render_channel_rail(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let mut query_changed = false;
        egui::ScrollArea::vertical()
            .id_salt("citilap_desk_channel_rail_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let peer_label = match self.peer_filter.as_str() {
                        "PERSON" => "Loại: Cá nhân",
                        "GROUP" => "Loại: Nhóm",
                        "COMMENT" => "Loại: Bình luận",
                        _ => "Loại: Tất cả",
                    };
                    egui::ComboBox::from_id_salt("citilap_desk_filter_peer")
                        .selected_text(RichText::new(peer_label).size(10.8))
                        .width(106.0)
                        .show_ui(ui, |ui| {
                            for (code, lbl) in [
                                ("", "Tất cả"),
                                ("PERSON", "Cá nhân"),
                                ("GROUP", "Nhóm"),
                                ("COMMENT", "Bình luận"),
                            ] {
                                if ui
                                    .selectable_value(&mut self.peer_filter, code.to_string(), lbl)
                                    .changed()
                                {
                                    query_changed = true;
                                }
                            }
                        });

                    let handoff_label = match self.handoff_filter.as_str() {
                        "HUMAN_ACTIVE" => "Quyền: Sale trực",
                        "AI_DRAFT" => "Quyền: AI nháp",
                        "AI_AUTO" => "Quyền: AI tự động",
                        "WAITING_HUMAN" => "Quyền: Chờ xử lý",
                        _ => "Quyền: Tất cả",
                    };
                    egui::ComboBox::from_id_salt("citilap_desk_filter_handoff")
                        .selected_text(RichText::new(handoff_label).size(10.8))
                        .width(114.0)
                        .show_ui(ui, |ui| {
                            for (code, lbl) in [
                                ("", "Tất cả"),
                                ("HUMAN_ACTIVE", "Sale trực"),
                                ("AI_DRAFT", "AI nháp"),
                                ("AI_AUTO", "AI tự động"),
                                ("WAITING_HUMAN", "Chờ xử lý"),
                            ] {
                                if ui
                                    .selectable_value(&mut self.handoff_filter, code.to_string(), lbl)
                                    .changed()
                                {
                                    query_changed = true;
                                }
                            }
                        });

                    let outcome_label = match self.outcome_filter.as_str() {
                        "QUALIFIED" => "Đơn: Khách nét",
                        "WON" => "Đơn: WON",
                        "LOST" => "Đơn: Chưa chốt",
                        _ => "Đơn: Tất cả",
                    };
                    egui::ComboBox::from_id_salt("citilap_desk_filter_outcome")
                        .selected_text(RichText::new(outcome_label).size(10.8))
                        .width(106.0)
                        .show_ui(ui, |ui| {
                            for (code, lbl) in [
                                ("", "Tất cả"),
                                ("QUALIFIED", "Khách nét"),
                                ("WON", "WON"),
                                ("LOST", "Chưa chốt"),
                            ] {
                                if ui
                                    .selectable_value(&mut self.outcome_filter, code.to_string(), lbl)
                                    .changed()
                                {
                                    query_changed = true;
                                }
                            }
                        });
                });
                ui.separator();
                ui.label(
                    RichText::new("Hàng đợi")
                        .strong()
                        .color(pal.text_muted)
                        .size(10.8),
                );
                ui.add_space(4.0);
                let buckets: [(&str, &str, usize); 9] = [
                    ("", "Tất cả", self.filter_counts.all),
                    ("mine", "Của tôi", self.filter_counts.mine),
                    ("unassigned", "Chưa nhận", self.filter_counts.unassigned),
                    ("unread", "Chưa đọc", self.filter_counts.unread),
                    ("waiting_sale", "Chờ Sale", self.filter_counts.waiting_sale),
                    ("overdue", "Quá SLA", self.filter_counts.overdue),
                    ("ai", "AI", self.filter_counts.ai),
                    ("failed", "Lỗi gửi", self.filter_counts.failed),
                    (
                        "needs_reconciliation",
                        "Cần đối soát",
                        self.filter_counts.needs_reconciliation,
                    ),
                ];
                for (bkey, blabel, count) in buckets {
                    let active = self.bucket_filter == bkey;
                    let text = format!("{blabel} ({count})");
                    let accent = if matches!(bkey, "overdue" | "failed" | "needs_reconciliation") && count > 0 {
                        pal.danger_text
                    } else {
                        pal.primary
                    };
                    if filter_pill_button(ui, &text, active, accent, pal, None).clicked() {
                        self.bucket_filter = if active && !bkey.is_empty() {
                            String::new()
                        } else {
                            bkey.to_string()
                        };
                        query_changed = true;
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Kênh & Nick")
                        .strong()
                        .color(pal.text_muted)
                        .size(10.8),
                );
                ui.add_space(4.0);
                for (ckey, clabel) in [
                    ("", "Mọi kênh"),
                    ("ZALO", "Zalo"),
                    ("FANPAGE", "Fanpage"),
                    ("PANCAKE", "Pancake"),
                    ("PERSONAL", "FB cá nhân"),
                    ("TIKTOK", "TikTok"),
                    ("WEBSITE", "Website"),
                ] {
                    let c_count = self
                        .channel_counts
                        .get(if ckey.is_empty() { "ALL" } else { ckey })
                        .copied()
                        .unwrap_or(0);
                    let active = self.channel_filter == ckey && self.account_filter.is_empty();
                    let text = format!("{clabel} ({c_count})");
                    if filter_pill_button(ui, &text, active, pal.primary, pal, None).clicked() {
                        self.channel_filter = ckey.to_string();
                        self.account_filter.clear();
                        query_changed = true;
                    }
                }
                if !self.accounts.is_empty() {
                    ui.add_space(4.0);
                    let accounts_snap = self.accounts.clone();
                    for acc in &accounts_snap {
                        let a_count = self.account_counts.get(&acc.id).copied().unwrap_or(0);
                        let active = self.account_filter == acc.id;
                        let label = format!("{} ({a_count})", acc.name);
                        if filter_pill_button(ui, &label, active, pal.accent_online, pal, None)
                            .clicked()
                        {
                            self.account_filter = if active {
                                String::new()
                            } else {
                                acc.id.clone()
                            };
                            query_changed = true;
                        }
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Bộ lọc đã lưu")
                        .strong()
                        .color(pal.text_muted)
                        .size(10.8),
                );
                ui.add_space(4.0);
                let saved_views_snap: Vec<DeskSavedView> =
                    self.saved_views_cache.views().to_vec();
                if saved_views_snap.is_empty() {
                    ui.label(
                        RichText::new("Chưa có bộ lọc đã lưu.")
                            .color(pal.text_muted)
                            .size(10.8),
                    );
                } else {
                    for sv in &saved_views_snap {
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&sv.name)
                                            .color(pal.text_primary)
                                            .size(11.0),
                                    )
                                    .fill(pal.bg_sidebar)
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                self.apply_saved_view_filters(&sv.filters);
                                query_changed = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").color(pal.text_muted).size(11.5),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Xóa bộ lọc đã lưu")
                                .clicked()
                            {
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::DeleteSavedView {
                                        view_id: sv.id.clone(),
                                    });
                                }
                            }
                        });
                    }
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let w_inp = (ui.available_width() - 48.0).max(80.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.save_view_name_input)
                            .hint_text("Tên bộ lọc...")
                            .desired_width(w_inp),
                    );
                    if ui.button("Lưu").clicked() && !self.save_view_name_input.trim().is_empty() {
                        let name = self.save_view_name_input.trim().to_string();
                        self.save_view_name_input.clear();
                        if let Some(h) = &self.handle {
                            let _ = h.cmd_tx.send(DeskCmd::SaveView {
                                name,
                                filters: DeskSavedViewFilters {
                                    channel: self.channel_filter.clone(),
                                    account_id: self.account_filter.clone(),
                                    bucket: self.bucket_filter.clone(),
                                    who: self.who_filter.clone(),
                                    peer: self.peer_filter.clone(),
                                    handoff: self.handoff_filter.clone(),
                                    outcome: self.outcome_filter.clone(),
                                    tag: String::new(),
                                    unread_only: self.unread_only,
                                    q: self.search_query.clone(),
                                },
                            });
                        }
                    }
                });
            });
        if query_changed {
            self.dispatch_fetch_threads(true);
        }
    }

    fn render_inbox_shortcuts(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if !self.accounts.is_empty() {
                let name = self.accounts.iter().find(|a| a.id == self.account_filter)
                    .map(|a| a.name.as_str()).unwrap_or("Mọi nick");
                egui::ComboBox::from_id_salt("desk_quick_account")
                    .width(88.0)
                    .selected_text(RichText::new(truncate_chars(name, 10).into_owned()).size(11.5))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(self.account_filter.is_empty(), "Mọi tài khoản").clicked() {
                            self.account_filter.clear();
                            changed = true;
                        }
                        for acc in &self.accounts {
                            let count = self.account_counts.get(&acc.id).copied().unwrap_or(0);
                            let label = format!("{} ({count})", truncate_chars(&acc.name, 24));
                            if ui.selectable_label(self.account_filter == acc.id, label)
                                .on_hover_text(format!("{} · {}", acc.name, acc.id)).clicked()
                            {
                                self.account_filter.clone_from(&acc.id);
                                self.channel_filter.clear();
                                changed = true;
                            }
                        }
                    });
            }
            for (key, label, count, color) in [
                ("mine", "Của tôi", self.filter_counts.mine, pal.primary),
                ("unassigned", "Chưa nhận", self.filter_counts.unassigned, pal.accent_online),
                ("overdue", "Quá SLA", self.filter_counts.overdue, pal.danger_text),
            ] {
                let active = self.bucket_filter == key;
                if filter_pill_button(ui, label, active, color, pal, None)
                    .on_hover_text(format!("{label} · {count} trên Bridge. Bấm lại để bỏ lọc."))
                    .clicked()
                {
                    self.bucket_filter = if active { String::new() } else { key.to_owned() };
                    changed = true;
                }
            }
        });
        if self.channel_filter.is_empty() && self.peer_filter.is_empty()
            && self.handoff_filter.is_empty() && self.outcome_filter.is_empty()
            && matches!(self.bucket_filter.as_str(), "" | "mine" | "unassigned" | "overdue")
        {
            return changed;
        }
        ui.horizontal_wrapped(|ui| {
            for field in [
                &mut self.channel_filter, &mut self.peer_filter, &mut self.handoff_filter,
                &mut self.outcome_filter, &mut self.bucket_filter,
            ] {
                let label = match field.as_str() {
                    "" | "mine" | "unassigned" | "overdue" => continue,
                    "PERSON" => "Cá nhân",
                    "GROUP" => "Nhóm",
                    "COMMENT" => "Bình luận",
                    "HUMAN_ACTIVE" => "Sale trực",
                    "AI_DRAFT" => "AI nháp",
                    "AI_AUTO" => "AI tự động",
                    "WAITING_HUMAN" => "Chờ xử lý",
                    "QUALIFIED" => "Khách nét",
                    "WON" => "Đã chốt",
                    "LOST" => "Chưa chốt",
                    "unread" => "Chưa đọc",
                    "waiting_sale" => "Chờ Sale",
                    "ai" => "Hàng AI",
                    "failed" => "Lỗi gửi",
                    "needs_reconciliation" => "Cần đối soát",
                    other => other,
                };
                if filter_pill_button(ui, &format!("{label} ×"), true, pal.primary, pal, None)
                    .on_hover_text("Bỏ riêng điều kiện này").clicked()
                {
                    field.clear();
                    changed = true;
                }
            }
        });
        changed
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, wide: bool) {
        if self.cfg.api_token.trim().is_empty() {
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(self.settings_error.unwrap_or("Chưa cấu hình API Token."))
                                .color(pal.warning)
                                .strong()
                                .size(11.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Mở Cấu hình")
                                            .color(pal.primary_fg)
                                            .size(11.0),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                self.open_settings();
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }

        let mut query_changed = false;

        let mut open_phone_lookup_query: Option<String> = None;
        let query_phone_candidate = looks_like_zalo_phone(&self.search_query);
        let search_phone_trim = self.search_query.trim().to_string();

        ui.horizontal(|ui| {
            let unread_w = 72.0;
            let phone_btn_w =
                if ui.available_width() >= 270.0 {
                    46.0
                } else {
                    0.0
                };
            let gap = 6.0;
            let extra_gap = if phone_btn_w > 0.0 { gap } else { 0.0 };
            let search_box_w = (ui.available_width() - unread_w - phone_btn_w - gap - extra_gap).max(100.0);
            let search_resp = egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width((search_box_w - 18.0).max(80.0));
                    ui.horizontal(|ui| {
                        let has_q = !self.search_query.is_empty();
                        let edit_w = if has_q {
                            (ui.available_width() - 20.0).max(44.0)
                        } else {
                            ui.available_width().max(44.0)
                        };
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .frame(egui::Frame::NONE)
                                .hint_text("Tìm khách, SĐT, tin nhắn...")
                                .desired_width(edit_w),
                        );
                        if has_q {
                            let clr = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").color(pal.text_muted).size(13.0),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Xóa từ khóa");
                            if clr.clicked() {
                                self.search_query.clear();
                                self.pending_search_debounce_at = None;
                                query_changed = true;
                            }
                        }
                        resp
                    })
                    .inner
                })
                .inner;
            if search_resp.changed() {
                let now_t = ui.ctx().input(|i| i.time);
                self.pending_search_debounce_at = Some(now_t + 0.30);
                ui.ctx().request_repaint_after(Duration::from_millis(300));
            }
            if search_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.pending_search_debounce_at = None;
                query_changed = true;
            }
            if self
                .pending_search_debounce_at
                .is_some_and(|due| ui.ctx().input(|i| i.time) >= due)
            {
                self.pending_search_debounce_at = None;
                query_changed = true;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if filter_pill_button(ui, "Chưa đọc", self.unread_only, pal.primary, pal, None)
                    .clicked()
                {
                    self.unread_only = !self.unread_only;
                    query_changed = true;
                }
                if phone_btn_w > 0.0
                    && filter_pill_button(ui, "SĐT", false, pal.accent_online, pal, None)
                        .on_hover_text("Tra SĐT qua Bridge")
                        .clicked()
                {
                    open_phone_lookup_query = Some(search_phone_trim.clone());
                }
            });
        });

        if query_phone_candidate {
            ui.add_space(5.0);
            let btn_lbl = "🔍 Tra SĐT Zalo qua Bridge";
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(btn_lbl)
                            .strong()
                            .color(pal.accent_online)
                            .size(11.3),
                    )
                    .fill(pal.soft_tint(pal.accent_online))
                    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.accent_online)))
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(ui.available_width(), 26.0)),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                open_phone_lookup_query = Some(search_phone_trim.clone());
            }
        }
        if let Some(q_phone) = open_phone_lookup_query {
            self.start_phone_lookup(q_phone);
        }

        ui.add_space(4.0);

        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        query_changed |= self.render_inbox_shortcuts(ui, pal);
        let extra = [
            &self.channel_filter, &self.account_filter, &self.peer_filter,
            &self.handoff_filter, &self.outcome_filter, &self.bucket_filter,
        ].iter().filter(|value| !value.is_empty()).count();
        ui.horizontal_wrapped(|ui| {
            let filter = match (self.channel_filter.as_str(), extra) {
                ("", 0) => "Bộ lọc".to_string(),
                ("", n) => format!("Lọc ({n})"),
                (code, 1) => truncate_chars(code, 10).into_owned(),
                (code, n) => format!("{} +{}", truncate_chars(code, 10), n - 1),
            };
            if filter_pill_button(ui, &filter, self.show_channel_rail || extra > 0, pal.primary, pal, None)
                .on_hover_text("Kênh, tài khoản, hàng đợi và bộ lọc đã lưu")
                .clicked()
            {
                self.show_channel_rail = !self.show_channel_rail;
                self.show_details = false;
            }
            for (code, label, count, color) in [
                ("you", "Cần bạn", self.who_counts.you, pal.danger_text),
                ("owner", "Sale", self.who_counts.owner, pal.accent_online),
                ("ai", "AI", self.who_counts.ai, pal.primary),
            ] {
                let active = self.who_filter == code;
                let scope_hint = if self.has_active_filters() {
                    "Số hội thoại theo bộ lọc hiện tại trên Bridge. Bấm lại để bỏ lọc."
                } else {
                    "Số hội thoại theo phân công trên Bridge. Bấm lại để bỏ lọc."
                };
                if filter_pill_button(ui, &format!("{label} {count}"), active, color, pal, None)
                    .on_hover_text(scope_hint)
                    .clicked()
                {
                    self.who_filter = if active { String::new() } else { code.to_string() };
                    query_changed = true;
                }
            }
        });

        if query_changed {
            self.dispatch_fetch_threads(true);
        }

        ui.add_space(6.0);

        let has_filters = self.has_active_filters();
        ui.horizontal_wrapped(|ui| {
            let visible = self.threads.len();
            let count = match self.bridge_total {
                Some(total) if self.safety.connected && self.bridge_threads_match_current_query
                    && self.runtime_mode.is_client() && total >= visible =>
                    format!("Đã tải {visible}/{total}"),
                _ => format!("Hiển thị {visible}"),
            };
            ui.label(RichText::new(count).color(pal.text_muted).size(11.0))
                .on_hover_text("Danh sách hiện tại. Tổng trên Bridge phụ thuộc quyền và bộ lọc.");
            if wide {
                let label = if self.crm_collapsed { "Mở CRM" } else { "Thu CRM" };
                if ui.small_button(label).on_hover_text("Khách hàng · Kho · Ảnh").clicked() {
                    self.crm_collapsed = !self.crm_collapsed;
                }
            } else if self.narrow_list && self.safety.selected_conv_id.is_some() {
                if ui.small_button("Trở lại chat").clicked() {
                    self.narrow_list = false;
                    self.show_channel_rail = false;
                }
            } else if self.safety.selected_conv_id.is_some() {
                if ui.small_button("CRM · Kho · Ảnh").clicked() {
                    self.show_details = !self.show_details;
                    self.show_channel_rail = false;
                }
            }
            if has_filters {
                ui.scope(|ui| {
                    let clr = ui
                        .add(
                            egui::Button::new(
                                RichText::new("Xóa lọc").color(pal.primary_hover).size(11.0),
                            )
                            .frame(false),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if clr.clicked() {
                        self.clear_filters();
                    }
                });
            }
        });

        ui.add_space(4.0);
        let can_assign = self
            .current_user
            .as_ref()
            .is_some_and(|u| u.has_permission("assign"));
        if can_assign && (!self.bulk_selected_ids.is_empty() || !self.bulk_conflicts.is_empty()) {
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Đã chọn {} hội thoại", self.bulk_selected_ids.len()))
                                .strong()
                                .color(pal.primary)
                                .size(11.0),
                        );
                        let target_lbl = if self.bulk_target_user_id == "__owner__" {
                            "Chủ shop".to_string()
                        } else if self.bulk_target_user_id == "__unassigned__" {
                            "Bỏ gán".to_string()
                        } else {
                            self.assignable_users
                                .iter()
                                .find(|u| u.id == self.bulk_target_user_id)
                                .map(|u| u.display_name.clone())
                                .unwrap_or_else(|| "Chọn Sale".to_string())
                        };
                        egui::ComboBox::from_id_salt("desk_bulk_assign_target")
                            .selected_text(RichText::new(target_lbl).size(10.8))
                            .width(105.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.bulk_target_user_id,
                                    "__owner__".to_string(),
                                    "Chủ shop",
                                );
                                ui.selectable_value(
                                    &mut self.bulk_target_user_id,
                                    "__unassigned__".to_string(),
                                    "Bỏ gán",
                                );
                                for u in &self.assignable_users {
                                    ui.selectable_value(
                                        &mut self.bulk_target_user_id,
                                        u.id.clone(),
                                        format!("{} ({})", u.display_name, u.availability_status),
                                    );
                                }
                            });
                        if ui
                            .add_enabled(
                                !self.bulk_in_flight && !self.bulk_selected_ids.is_empty(),
                                egui::Button::new(RichText::new("Giao…").size(10.8)),
                            )
                            .clicked()
                        {
                            self.bulk_confirm_open = true;
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("Bỏ chọn").size(10.5)))
                            .clicked()
                        {
                            self.bulk_selected_ids.clear();
                            self.bulk_confirm_open = false;
                            self.bulk_conflicts.clear();
                        }
                    });
                    if self.bulk_confirm_open && !self.bulk_selected_ids.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Xác nhận giao {} hội thoại? Không gửi tin nhắn tới khách.",
                                self.bulk_selected_ids.len()
                            ))
                            .color(pal.warning)
                            .size(10.8),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Hủy").clicked() {
                                self.bulk_confirm_open = false;
                            }
                            if ui
                                .add_enabled(
                                    !self.bulk_in_flight,
                                    egui::Button::new(
                                        RichText::new("Xác nhận giao")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(10.8),
                                    )
                                    .fill(pal.primary),
                                )
                                .clicked()
                            {
                                let items: Vec<DeskBulkAssignItem> = self
                                    .bulk_selected_ids
                                    .iter()
                                    .filter_map(|cid| {
                                        self.bridge_threads.iter().find(|t| &t.id == cid).map(|t| {
                                            DeskBulkAssignItem {
                                                conversation_id: t.id.clone(),
                                                expected_handoff_version: t.handoff_version.unwrap_or(0),
                                            }
                                        })
                                    })
                                    .collect();
                                if !items.is_empty() {
                                    self.bulk_in_flight = true;
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::BulkAssign {
                                            items,
                                            target_user_id: self.bulk_target_user_id.clone(),
                                            confirmed: true,
                                        });
                                    }
                                }
                            }
                        });
                    }
                    if !self.bulk_conflicts.is_empty() {
                        ui.add_space(4.0);
                        for cf in &self.bulk_conflicts {
                            ui.label(
                                RichText::new(format!(
                                    "⚠ {}: {} (giữ chọn & bản nháp)",
                                    cf.conversation_id, cf.message
                                ))
                                .color(pal.danger_text)
                                .size(10.5),
                            );
                        }
                    }
                });
            ui.add_space(4.0);
        }
        ui.separator();
        ui.add_space(2.0);

        let mut select_conv: Option<String> = None;
        let mut do_clear_filters = false;
        let mut open_settings = false;
        let mut load_more_threads = false;
        let is_connected = self.safety.connected;
        let selected_id = self.safety.selected_conv_id.clone();
        let can_load_more_threads =
            self.safety.threads_has_more && self.safety.threads_next_cursor.is_some();
        let threads_loading = self.safety.threads_loading;
        let threads_loading_more = self.safety.threads_loading_more;

        if threads_loading && is_connected && !self.threads.is_empty() {
            ui.label(
                RichText::new("Đang tải danh sách theo bộ lọc mới...")
                    .color(pal.primary_hover)
                    .size(10.8),
            );
            ui.add_space(2.0);
        }

        egui::ScrollArea::vertical()
            .id_salt("citilap_desk_threads_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add_space(4.0);

                if self.threads.is_empty() {
                    ui.add_space(16.0);
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(160.0));
                            ui.vertical_centered(|ui| {
                                if !is_connected {
                                    ui.label(
                                        RichText::new("Chưa kết nối Bridge")
                                            .strong()
                                            .color(pal.warning)
                                            .size(12.5),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "Kiểm tra URL và API Token trong phần Cấu hình để tải hội thoại.",
                                        )
                                        .color(pal.text_secondary)
                                        .size(11.5),
                                    );
                                    ui.add_space(8.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Mở Cấu hình")
                                                    .strong()
                                                    .color(pal.primary_fg)
                                                    .size(11.5),
                                            )
                                            .fill(pal.primary)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        open_settings = true;
                                    }
                                } else if threads_loading {
                                    ui.label(
                                        RichText::new("Đang tải danh sách hội thoại...")
                                            .strong()
                                            .color(pal.text_primary)
                                            .size(12.2),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "Đang đồng bộ theo bộ lọc vừa chọn từ Bridge.",
                                        )
                                        .color(pal.text_secondary)
                                        .size(11.3),
                                    );
                                } else if !self.bucket_filter.is_empty() && !self.bridge_threads_match_current_query {
                                    ui.label(RichText::new("Chưa có dữ liệu hàng đợi từ Bridge")
                                        .color(pal.text_secondary).size(11.5));
                                } else if has_filters {
                                    ui.label(
                                        RichText::new("Không tìm thấy hội thoại khớp bộ lọc")
                                            .strong()
                                            .color(pal.text_primary)
                                            .size(12.5),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Thử đổi kênh, vai xử lý hoặc xóa từ khóa tìm kiếm.")
                                            .color(pal.text_secondary)
                                            .size(11.5),
                                    );
                                    ui.add_space(8.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Xóa bộ lọc")
                                                    .color(pal.primary_hover)
                                                    .size(11.5),
                                            )
                                            .fill(pal.bg_hover)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                pal.primary.gamma_multiply(0.5),
                                            ))
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        do_clear_filters = true;
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("Chưa có hội thoại nào")
                                            .strong()
                                            .color(pal.text_primary)
                                            .size(12.5),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "Tin nhắn mới từ các kênh sẽ hiển thị tự động tại đây.",
                                        )
                                        .color(pal.text_secondary)
                                        .size(11.5),
                                    );
                                }
                            });
                        });
                    return;
                }

                let row_w = (ui.available_width() - 4.0).max(160.0);
                let row_h = 74.0;
                ui.spacing_mut().item_spacing.y = 5.0;

                let mut bulk_toggle_id: Option<String> = None;
                for t in &self.threads {
                    let is_sel = selected_id.as_deref() == Some(t.id.as_str());
                    let is_bulk_checked = self.bulk_selected_ids.contains(&t.id);
                    let (row_rect, raw_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                    let row_resp = raw_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let chk_rect = Rect::from_min_size(
                        egui::pos2(row_rect.left() + 4.0, row_rect.top() + 4.0),
                        Vec2::splat(16.0),
                    );
                    let chk_clicked = can_assign
                        && !is_native_zalo_conv_id(&t.id)
                        && ui
                            .interact(chk_rect, ui.id().with(("desk_bulk_chk", &t.id)), Sense::click())
                            .clicked();
                    if chk_clicked {
                        bulk_toggle_id = Some(t.id.clone());
                    }

                    if !ui.is_rect_visible(row_rect) {
                        continue;
                    }

                    let painter = ui.painter().with_clip_rect(row_rect);
                    let ch_color = channel_badge_color(&t.channel_short, pal);

                    let bg = if is_sel {
                        pal.bg_selected
                    } else if row_resp.hovered() {
                        pal.bg_hover
                    } else {
                        pal.bg_elevated
                    };
                    let border_stroke = if is_sel {
                        Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.9))
                    } else if is_bulk_checked {
                        Stroke::new(1.2_f32, pal.primary)
                    } else if row_resp.hovered() {
                        Stroke::new(1.0_f32, pal.border)
                    } else {
                        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.45))
                    };
                    painter.rect(row_rect, CornerRadius::same(8), bg, border_stroke, egui::StrokeKind::Middle);
                    if can_assign && !is_native_zalo_conv_id(&t.id) {
                        let chk_fill = if is_bulk_checked { pal.primary } else { pal.bg_input };
                        painter.rect(
                            chk_rect,
                            CornerRadius::same(4),
                            chk_fill,
                            Stroke::new(1.0_f32, pal.border),
                            egui::StrokeKind::Middle,
                        );
                        if is_bulk_checked {
                            painter.text(
                                chk_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "✓",
                                FontId::proportional(10.5),
                                pal.primary_fg,
                            );
                        }
                    }

                    if is_sel {
                        let bar = Rect::from_min_size(
                            row_rect.min + Vec2::new(0.0, 8.0),
                            Vec2::new(3.0, row_h - 16.0),
                        );
                        painter.rect_filled(bar, CornerRadius::same(2), pal.primary);
                    }

                    let avatar_center =
                        egui::pos2(row_rect.left() + 28.0, row_rect.top() + row_h * 0.5);
                    let avatar_rect = Rect::from_center_size(avatar_center, Vec2::splat(38.0));
                    let mut avatar_ctx = DeskAvatarCtx {
                        avatars: &mut self.avatars,
                        loading_avatars: &mut self.loading_avatars,
                        handle: self.handle.as_ref(),
                        avatar_gen: &self.avatar_gen,
                    };
                    paint_desk_avatar_at(
                        ui,
                        avatar_rect,
                        &t.avatar_url,
                        &t.customer_name,
                        ch_color,
                        &mut avatar_ctx,
                    );
                    let dot_center = avatar_center + Vec2::new(13.0, 13.0);
                    painter.circle_filled(dot_center, 5.5, bg);
                    painter.circle_filled(dot_center, 4.0, ch_color);

                    let text_left = row_rect.left() + 56.0;
                    let text_right = row_rect.right() - 10.0;
                    let text_w = (text_right - text_left).max(40.0);

                    let line1_y = row_rect.top() + 18.0;
                    let mut right_cursor = text_right;

                    if t.is_unread {
                        let cnt = t.unread_count.max(1);
                        let badge_txt = if cnt > 99 {
                            "99+".to_string()
                        } else {
                            cnt.to_string()
                        };
                        let galley = painter.layout_no_wrap(
                            badge_txt.clone(),
                            FontId::proportional(10.0),
                            pal.primary_fg,
                        );
                        let bw = (galley.size().x + 10.0).max(18.0);
                        let bh = 16.0;
                        let brect = Rect::from_min_size(
                            egui::pos2(right_cursor - bw, line1_y - bh * 0.5),
                            Vec2::new(bw, bh),
                        );
                        painter.rect_filled(brect, CornerRadius::same(8), pal.primary);
                        painter.galley(
                            egui::pos2(
                                brect.center().x - galley.size().x * 0.5,
                                brect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            pal.primary_fg,
                        );
                        right_cursor -= bw + 5.0;
                    }

                    if !t.last_message_at.is_empty() {
                        let ts_galley = painter.layout_no_wrap(
                            t.last_message_at.clone(),
                            FontId::proportional(10.2),
                            if t.is_unread {
                                pal.primary_hover
                            } else {
                                pal.text_muted
                            },
                        );
                        let ts_w = ts_galley.size().x;
                        painter.galley(
                            egui::pos2(right_cursor - ts_w, line1_y - ts_galley.size().y * 0.5),
                            ts_galley,
                            if t.is_unread {
                                pal.primary_hover
                            } else {
                                pal.text_muted
                            },
                        );
                        right_cursor -= ts_w + 6.0;
                    }

                    let name_max_w = (right_cursor - text_left).max(20.0);
                    let name_color = if t.is_unread || is_sel {
                        pal.text_primary
                    } else {
                        pal.text_primary.gamma_multiply(0.92)
                    };
                    let name_galley = layout_ellipsized_text(
                        &painter,
                        &t.customer_name,
                        FontId::proportional(13.0),
                        name_color,
                        name_max_w,
                    );
                    painter.galley(
                        egui::pos2(text_left, line1_y - name_galley.size().y * 0.5),
                        name_galley,
                        name_color,
                    );

                    let line2_y = row_rect.top() + 38.0;
                    let preview_one_line = format_desk_thread_preview(t);
                    let preview_color = if t.is_unread {
                        pal.text_primary.gamma_multiply(0.85)
                    } else {
                        pal.text_secondary
                    };
                    let preview_galley = layout_ellipsized_text(
                        &painter,
                        &preview_one_line,
                        FontId::proportional(11.3),
                        preview_color,
                        text_w,
                    );
                    painter.galley(
                        egui::pos2(text_left, line2_y - preview_galley.size().y * 0.5),
                        preview_galley,
                        preview_color,
                    );

                    let line3_y = row_rect.top() + 58.0;
                    let mut bx = text_left;
                    if t.is_pinned {
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            "Ghim",
                            pal.warning,
                            pal,
                        );
                    }
                    if t.previous_send_uncertain || t.has_unresolved_send {
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            "Cần đối soát",
                            pal.danger_text,
                            pal,
                        );
                    }
                    bx = paint_inline_tag_badge(
                        &painter,
                        bx,
                        line3_y,
                        text_right,
                        &t.channel_short,
                        ch_color,
                        pal,
                    );
                    let peer = match t.peer_kind.as_str() {
                        "COMMENT" => "Bình luận · ", "GROUP" => "Nhóm · ", _ => "",
                    };
                    let source = format!("{}{}", peer, t.account_name);
                    bx = paint_inline_tag_badge(&painter, bx, line3_y, text_right,
                        &truncate_chars(&source, 18), pal.text_secondary, pal);
                    if !t.ai_draft_text.is_empty() {
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            "AI nháp",
                            pal.warning,
                            pal,
                        );
                    }
                    if t.lead_outcome == "WON" {
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            "WON",
                            pal.accent_online,
                            pal,
                        );
                    } else if t.lead_outcome == "QUALIFIED" {
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            "Khách nét",
                            pal.primary_hover,
                            pal,
                        );
                    }
                    for tag in t.tags.iter().take(2) {
                        let tc = parse_hex_color(&tag.color).unwrap_or(pal.text_muted);
                        bx = paint_inline_tag_badge(
                            &painter,
                            bx,
                            line3_y,
                            text_right,
                            &truncate_chars(&tag.label, 12),
                            tc,
                            pal,
                        );
                    }

                    if row_resp.clicked() && !chk_clicked {
                        select_conv = Some(t.id.clone());
                    }
                }
                if let Some(tid) = bulk_toggle_id {
                    if !self.bulk_selected_ids.remove(&tid) {
                        self.bulk_selected_ids.insert(tid);
                    }
                }

                if can_load_more_threads {
                    ui.add_space(6.0);
                    let lbl = if threads_loading_more {
                        "Đang tải thêm..."
                    } else {
                        "Tải thêm hội thoại"
                    };
                    if ui
                        .add_enabled(
                            !threads_loading_more,
                            egui::Button::new(RichText::new(lbl).color(pal.primary_hover).size(11.5))
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(row_w, 28.0)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        load_more_threads = true;
                    }
                    ui.add_space(4.0);
                }
            });

        if open_settings {
            self.open_settings();
        }
        if do_clear_filters {
            self.clear_filters();
        }
        if load_more_threads {
            self.dispatch_load_more_threads();
        }
        if let Some(cid) = select_conv {
            let resume = self.narrow_list && self.safety.selected_conv_id.as_ref() == Some(&cid)
                && self.safety.active_conv.as_ref().is_some_and(|c| c.id == cid);
            self.narrow_list = false;
            self.show_channel_rail = false;
            if !resume {
                self.select_thread(cid);
            }
        }
    }

    fn can_tag_conversation(&self, conv: &DeskThread) -> bool {
        self.safety.connected
            && self.safety.bootstrap_loaded
            && self.safety.selected_conv_id.as_deref() == Some(conv.id.as_str())
            && can_mutate_crm(&conv.id)
            && self.current_user.as_ref().is_some_and(|u| {
                u.is_master_token || (u.permissions.get("send") == Some(&true)
                    && match u.account_scope_mode.as_str() {
                        "EXPLICIT" => !conv.account_id.is_empty() && u.allowed_account_ids.contains(&conv.account_id),
                        "LEGACY_UNRESTRICTED" => true,
                        _ => false,
                    })
            })
    }

    fn toggle_preset_tag(&self, conv: &DeskThread, preset: &DeskTag, active: bool) -> bool {
        self.can_tag_conversation(conv) && self.handle.as_ref().is_some_and(|h| {
            h.cmd_tx.send(DeskCmd::ToggleTag {
                conv_id: conv.id.clone(),
                action: if active { "remove" } else { "add" }.to_owned(),
                tag_key: preset.key.clone(),
                tag_label: preset.label.clone(),
                tag_color: preset.color.clone(),
            }).is_ok()
        })
    }

    fn render_pinned_messages(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, cid: &str) {
        let Some(conv) = self.safety.active_conv.as_ref().filter(|c| c.id == cid) else { return };
        let marks = self.private_marks.get(&(conv.account_id.clone(), cid.to_owned()));
        let pins: Vec<_> = self.safety.active_messages.iter().rev()
            .filter(|m| !m.is_recalled && !m.id.is_empty())
            .filter(|m| match marks.and_then(|map| map.get(&m.id)) {
                Some(MessageIntent::Hide) => false,
                Some(MessageIntent::Save) => true,
                _ => m.is_pinned,
            }).collect();
        let Some(first) = pins.first() else { return };
        let preview = |m: &crate::citilap_bridge::DeskMessage| {
            let text = if m.caption_text.trim().is_empty() { &m.content_text } else { &m.caption_text };
            let clean = crate::citilap_bridge::sanitize_desk_preview_text(text, &m.content_kind, false);
            let label = if clean.is_empty() { "Tin nhắn" } else { &clean };
            if m.sender_name.trim().is_empty() || is_generic_sender_name(&m.sender_name) {
                label.to_owned()
            } else {
                format!("{} · {label}", truncate_chars(m.sender_name.trim(), 22))
            }
        };
        let mut target = None;
        ui.horizontal(|ui| {
            let title = if pins.iter().all(|m| m.is_pinned) { "Ghim" }
                else if pins.iter().all(|m| !m.is_pinned) { "Lưu riêng" } else { "Ghim và lưu" };
            ui.menu_button(RichText::new(format!("{title} ({})", pins.len())).color(pal.warning).strong(), |ui| {
                ui.set_width(260.0);
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for msg in &pins {
                        let scope = if msg.is_pinned { "Ghim trên kênh" } else { "Lưu trong phiên" };
                        let label = format!("{scope} · {}", preview(msg));
                        if ui.selectable_label(false, truncate_chars(&label, 70).into_owned()).clicked() {
                            target = Some(msg.id.clone());
                            ui.close();
                        }
                    }
                });
            }).response.on_hover_text("Tin ghim trên kênh và tin lưu riêng trong phiên Desk");
            if ui.add(egui::Label::new(RichText::new(preview(first)).size(12.0)
                .color(pal.primary_hover)).truncate().sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Tới tin đã chọn").clicked()
            {
                target = Some(first.id.clone());
            }
        });
        if let Some(id) = target {
            self.older_scroll_anchor = None;
            self.quote_jump_return = None;
            self.quote_jump = Some(DeskQuoteJump {
                conv_id: cid.to_owned(), target_msg_id: Some(id), target_ref: None,
                highlight_until_secs: ui.input(|i| i.time) + 1.8, scroll_pending: true, pages_loaded: 0,
            });
        }
    }

    fn render_composer_modes(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, cid: &str) {
        ui.horizontal(|ui| {
            if filter_pill_button(
                ui,
                "💬 Trả lời khách",
                !self.composer_internal_note_mode,
                pal.primary,
                pal,
                None,
            )
            .clicked()
            {
                self.save_current_note_draft();
                self.composer_internal_note_mode = false;
            }
            if filter_pill_button(
                ui,
                "📝 Ghi chú nội bộ (Không gửi khách)",
                self.composer_internal_note_mode,
                pal.warning,
                pal,
                None,
            )
            .clicked()
            {
                self.composer_internal_note_mode = true;
                self.load_note_draft(cid);
            }
        });
    }

    fn render_chat_search(&mut self, ui: &mut egui::Ui, cid: &str) {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F) || i.consume_key(egui::Modifiers::CTRL, Key::F)) {
            let search = self.chat_search.get_or_insert_with(Default::default);
            if search.conversation != cid {
                *search = DeskChatSearch { conversation: cid.to_owned(), ..Default::default() };
            }
            search.focus = true;
        }
        let Some(search) = self.chat_search.as_mut() else { return; };
        if search.conversation != cid || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.chat_search = None;
            return;
        }
        let mut close = false;
        let mut older = false;
        ui.horizontal_wrapped(|ui| {
            let response = ui.add(egui::TextEdit::singleline(&mut search.query)
                .hint_text("Tìm trong hội thoại").desired_width(190.0).id_salt(("chat_find", cid)));
            if std::mem::take(&mut search.focus) { response.request_focus(); }
            let query = search.query.trim().to_lowercase();
            let folded = fold_vn_search(&query);
            let hits: Vec<_> = self.safety.active_messages.iter().rev().filter(|m| {
                let matches = |s: &str| matches_vn_query(s, &query, &folded);
                !query.is_empty() && !m.is_recalled && !m.id.is_empty()
                    && (matches(&m.content_text) || matches(&m.caption_text) || matches(&m.sender_name)
                        || m.attachments.iter().any(|a| matches(&a.file_name)))
            }).collect();
            let current = hits.iter().position(|m| m.id == search.selected);
            let count = hits.len();
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let prev = ui.add_enabled(count > 0, egui::Button::new("↑")).on_hover_text("Tin cũ hơn").clicked()
                || (enter && !ui.input(|i| i.modifiers.shift));
            let next = ui.add_enabled(count > 0, egui::Button::new("↓")).on_hover_text("Tin mới hơn").clicked()
                || (enter && ui.input(|i| i.modifiers.shift));
            if enter { response.request_focus(); }
            if count > 0 {
                let index = match current {
                    _ if response.changed() => 0,
                    Some(i) if prev => (i + 1) % count,
                    Some(i) if next => (i + count - 1) % count,
                    _ => current.unwrap_or(0),
                };
                if current.is_none() || response.changed() || prev || next {
                    search.selected = hits[index].id.clone();
                    self.snap_chat_bottom_conv = None;
                    self.older_scroll_anchor = None;
                    self.quote_jump = Some(DeskQuoteJump {
                        conv_id: cid.to_owned(), target_msg_id: Some(search.selected.clone()),
                        target_ref: None, scroll_pending: true, pages_loaded: 0,
                        highlight_until_secs: ui.input(|i| i.time) + 1.8,
                    });
                }
                ui.label(format!("{}/{count} · tin đã tải", index + 1));
            } else {
                search.selected.clear();
                ui.label(if query.is_empty() { "Trong tin đã tải" } else { "Không có trong tin đã tải" });
            }
            if self.safety.messages_has_more_older && self.safety.messages_older_cursor.is_some() {
                older = ui.small_button("Tải thêm tin cũ").clicked();
            }
            close = ui.small_button("Đóng tìm kiếm").clicked();
        });
        if close { self.chat_search = None; }
        if older { self.dispatch_load_older_messages(); }
    }

    pub(super) fn can_use_native_workspace(&self) -> bool {
        self.runtime_mode.is_host() && self.safety.connected && self.safety.bootstrap_loaded
            && !self.auth_revoked
            && self.current_user.as_ref().is_some_and(|u| u.is_master_token)
    }

    pub(super) fn translation_session(&self) -> Option<RequestGeneration> {
        (self.can_use_native_workspace() && self.mode == DeskWorkspaceMode::ZaloNative
            && !self.safety.stop_all && !self.composer_internal_note_mode)
            .then(|| self.translation_gen.clone())
    }

    fn close_native_workspace(&mut self) {
        self.translation_gen.cancel();
        self.mode = DeskWorkspaceMode::Omnichannel;
        self.embedded_conv = None;
        self.embedded_rect = None;
        // Leased Bridge work has its own authorization and completion protocol.
        self.pending_zalo_actions.retain(|action| {
            matches!(action, DeskNativeZaloAction::ExecuteRelayedSend(_))
        });
    }

    pub(super) fn enforce_native_access(&mut self) {
        if !self.can_use_native_workspace() {
            self.close_native_workspace();
        }
    }

    pub(super) fn take_native_actions(&mut self) -> Vec<DeskNativeZaloAction> {
        self.enforce_native_access();
        std::mem::take(&mut self.pending_zalo_actions)
    }

    fn can_embed_native(&self) -> bool {
        self.can_use_native_workspace() && self.native_zalo.logged_in
            && !self.composer_internal_note_mode && !self.safety.stop_all
            && self.safety.active_conv.as_ref().is_some_and(|c| c.channel_type == "ZALO"
                && self.safety.selected_conv_id.as_deref() == Some(&c.id)
                && !self.safety.is_sending(&c.id) && !self.uploads.contains_key(&c.id)
                && !self.safety.is_uncertain_blocked(&c.id))
    }

    fn render_chat_action(&mut self, ui: &mut egui::Ui, conv: &DeskThread) {
        let Some(mut d) = self.chat_dialog.take() else { return };
        if d.cid != conv.id || d.account != conv.account_id || self.auth_revoked
            || self.safety.selected_conv_id.as_ref() != Some(&conv.id)
            || !self.safety.connected || (self.safety.stop_all && d.intent != MessageIntent::Copy) { return; }
        let mut rows = self.safety.active_messages.iter().filter(|m| m.id == d.mid);
        let Some(m) = rows.next() else { return };
        if rows.next().is_some() || m.is_recalled || m.content_text != d.source { return; }
        if d.intent != MessageIntent::Forward {
            ui.label("Đang chờ Bridge kiểm tra thao tác…");
            self.chat_dialog = Some(d);
            return;
        }
        if !m.can_forward_text { return; }
        let mut request = None;
        let mut open = true;
        egui::Window::new("Chuyển tiếp văn bản").id(Id::unique("desk-forward"))
            .collapsible(false).open(&mut open).show(ui.ctx(), |ui| {
                if d.busy {
                    ui.label("Đang chờ Bridge…");
                } else if let Some((preview, ticket)) = &d.preview {
                    let kind = if preview.group { "Nhóm" } else { "Người nhận" };
                    ui.label(format!("Nick gửi · {}", preview.account));
                    ui.strong(format!("{kind} · {}", preview.recipient));
                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| { ui.label(&preview.text); });
                    if ui.button("Xác nhận chuyển tiếp").clicked() {
                        request = Some(ticket.clone());
                    }
                } else {
                    ui.label("Chọn đích để kiểm tra nội dung trước khi gửi");
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for target in self.threads.iter().filter(|t| t.id != conv.id && t.channel_type == "ZALO"
                            && !is_native_zalo_conv_id(&t.id) && t.capabilities.send_text) {
                            if ui.button(format!("{} · {}", target.account_name, target.customer_name)).clicked() {
                                d.target = target.id.clone();
                                request = Some(String::new());
                            }
                        }
                    });
                }
            });
        if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.chat_seq = self.chat_seq.wrapping_add(1);
            if d.busy && d.preview.is_some() {
                self.set_notice("Đã yêu cầu chuyển tiếp. Kiểm tra đích trước khi thao tác lại.".into());
            }
            return;
        }
        if let Some(ticket) = request {
            let action = ChatAction::Forward {cid:d.cid.clone(), mid:d.mid.clone(), target:d.target.clone(), ticket};
            d.busy = self.submit_chat_action(action);
            if !d.busy { return; }
        }
        self.chat_dialog = Some(d);
    }

    fn submit_chat_action(&mut self, action: ChatAction) -> bool {
        self.chat_seq = self.chat_seq.wrapping_add(1);
        let cmd = DeskCmd::ChatAction(self.config_gen.capture(), self.chat_seq, action);
        if self.handle.as_ref().is_some_and(|h| h.cmd_tx.send(cmd).is_ok()) { return true; }
        self.set_error("Chưa kết nối Bridge.".into());
        false
    }

    fn render_chat_center(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if self.safety.stop_all {
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.danger_text))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger_text)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "STOP_ALL đang bật — mọi lệnh gửi tin ra ngoài tạm dừng.",
                            )
                            .color(pal.danger_text)
                            .strong()
                            .size(12.0),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(6.0);
        }

        if !self.status_banner.is_empty() {
            let banner_color = if self.status_is_error {
                pal.danger_text
            } else {
                pal.accent_online
            };
            let mut dismiss = false;
            egui::Frame::NONE
                .fill(pal.soft_tint(banner_color))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(banner_color)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").color(banner_color).size(13.0),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            dismiss = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.status_banner)
                                        .color(banner_color)
                                        .size(12.0),
                                )
                                .wrap(),
                            );
                        });
                    });
                });
            if dismiss {
                self.clear_banner();
            }
            ui.add_space(6.0);
        }

        let Some(mut conv) = self.safety.active_conv.clone() else {
            if self.safety.selected_conv_id.is_some() {
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    if self.messages_initial_load_failed {
                        ui.label(
                            RichText::new("Không tải được nội dung hội thoại.")
                                .strong()
                                .color(pal.danger_text)
                                .size(13.0),
                        );
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Thử tải lại")
                                        .strong()
                                        .color(pal.primary_fg)
                                        .size(12.0),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.messages_initial_load_failed = false;
                            self.dispatch_refresh_active_messages();
                        }
                    } else {
                        ui.label(
                            RichText::new("Đang tải hội thoại...")
                                .color(pal.text_muted)
                                .size(13.0),
                        );
                    }
                });
            } else {
                self.render_center_empty_state(ui, pal);
            }
            return;
        };

        if self.safety.is_uncertain_blocked(&conv.id) {
            let mut do_refresh = false;
            let mut do_unlock = false;
            let mut open_reconcile_url: Option<String> = None;
            let mut do_request_cancel_confirm: Option<String> = None;
            let mut do_confirm_cancel: Option<crate::citilap_bridge::DeskUnresolvedSendTask> =
                None;
            let mut do_dismiss_cancel = false;
            let server_blocked = conv.has_unresolved_send
                || conv.previous_send_uncertain
                || conv.unresolved_send_task.is_some();
            let local_only = !server_blocked && self.safety.uncertain_record(&conv.id).is_some();
            let banner_msg = if conv.previous_send_uncertain {
                "Có lệnh gửi UNCERTAIN trên Bridge — tạm khóa gửi để tránh gửi trùng. Hãy kiểm tra lịch sử và đối soát trong Hệ thống của Bridge."
            } else if conv.has_unresolved_send {
                "Có lệnh gửi đang xử lý hoặc bị cách ly trên Bridge — tạm khóa gửi để tránh gửi trùng."
            } else {
                "Phiên gửi vừa rồi chưa nhận được phản hồi (UNCERTAIN cục bộ) — bấm Làm mới kiểm tra biên nhận hoặc đối soát thủ công."
            };
            let task_summary = conv
                .unresolved_send_task
                .as_ref()
                .map(format_unresolved_task_summary)
                .unwrap_or_default();
            let reconcile_action = if server_blocked {
                build_bridge_reconcile_action(
                    &self.cfg.base_url,
                    conv.unresolved_send_task.as_ref(),
                )
                .ok()
            } else {
                None
            };
            let task_has_receipt = conv
                .unresolved_send_task
                .as_ref()
                .is_some_and(|t| t.has_provider_receipt);
            let cancel_task_opt = if server_blocked {
                conv.unresolved_send_task.as_ref().filter(|t| {
                    !t.has_provider_receipt
                        && !t.task_id.trim().is_empty()
                        && matches!(
                            t.status.as_str(),
                            "UNCERTAIN" | "QUARANTINED_RESTORE" | "PENDING" | "LEASED"
                        )
                })
            } else {
                None
            };
            let cancel_ready = self.safety.connected && self.safety.bootstrap_loaded;
            let resolving_now = conv
                .unresolved_send_task
                .as_ref()
                .is_some_and(|t| self.resolving_uncertain.contains(&t.task_id));
            let confirming_this_task = cancel_task_opt.is_some_and(|t| {
                self.pending_cancel_task_confirm
                    .as_ref()
                    .is_some_and(|(c, tid)| c == &conv.id && tid == &t.task_id)
            });

            egui::Frame::NONE
                .fill(pal.soft_tint(pal.danger_text))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger_text)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(banner_msg)
                                    .color(pal.danger_text)
                                    .strong()
                                    .size(11.5),
                            )
                            .wrap(),
                        );
                        if !task_summary.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(task_summary)
                                        .color(pal.text_secondary)
                                        .size(11.0),
                                )
                                .wrap(),
                            );
                        }
                        if task_has_receipt {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Tác vụ đã có biên nhận trên kênh gốc — không thể hủy; hãy đối soát xác nhận Đã gửi trên Bridge.",
                                    )
                                    .color(pal.warning)
                                    .size(11.0),
                                )
                                .wrap(),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Làm mới kiểm tra")
                                            .color(pal.text_primary)
                                            .size(11.0),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                do_refresh = true;
                            }
                            if let Some(cancel_task) = cancel_task_opt {
                                let lbl = if resolving_now {
                                    "Đang xử lý..."
                                } else if matches!(cancel_task.status.as_str(), "PENDING" | "LEASED") {
                                    "Bỏ lệnh chờ"
                                } else {
                                    "Bỏ lệnh kẹt"
                                };
                                let btn_resp = ui
                                    .add_enabled(
                                        !resolving_now && cancel_ready,
                                        egui::Button::new(
                                            RichText::new(lbl)
                                                .color(pal.warning)
                                                .strong()
                                                .size(11.0),
                                        )
                                        .fill(pal.soft_tint(pal.warning))
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .on_hover_text(
                                        "Mở bước xác nhận hủy tác vụ (CANCELLED_STALE, không tự gửi lại)",
                                    )
                                    .on_disabled_hover_text(
                                        "Cần kết nối Bridge sẵn sàng trước khi hủy lệnh gửi.",
                                    );
                                if btn_resp.clicked() {
                                    do_request_cancel_confirm = Some(cancel_task.task_id.clone());
                                }
                            }
                            if let Some((lbl, url)) = reconcile_action {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(lbl)
                                                .color(pal.primary_hover)
                                                .strong()
                                                .size(11.0),
                                        )
                                        .fill(pal.bg_elevated)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.primary.gamma_multiply(0.6),
                                        ))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    open_reconcile_url = Some(url);
                                }
                            }
                            if local_only
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Đã kiểm tra · Mở khóa")
                                                .color(pal.warning)
                                                .strong()
                                                .size(11.0),
                                        )
                                        .fill(pal.soft_tint(pal.warning))
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                            {
                                do_unlock = true;
                            }
                        });
                        if confirming_this_task {
                            if let Some(cancel_task) = cancel_task_opt {
                                egui::Frame::NONE
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.warning))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(
                                                    "Cảnh báo nguy cơ gửi trùng tin nhắn: nếu kênh gốc đã nhận hoặc tiến trình gửi đang xử lý lệnh trước đó, hủy lệnh (CANCELLED_STALE) rồi gửi lại có thể khiến khách nhận 2 tin giống nhau. Chỉ xác nhận sau khi đã kiểm tra lịch sử trên kênh gốc hoặc Bridge.",
                                                )
                                                .color(pal.warning)
                                                .size(11.0),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                            if ui
                                                .add_enabled(
                                                    !resolving_now && cancel_ready,
                                                    egui::Button::new(
                                                        RichText::new("Xác nhận hủy lệnh (đã kiểm tra)")
                                                            .color(pal.danger_text)
                                                            .strong()
                                                            .size(11.0),
                                                    )
                                                    .fill(pal.soft_tint(pal.danger_text))
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        pal.soft_stroke(pal.danger_text),
                                                    ))
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                do_confirm_cancel = Some(cancel_task.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Giữ nguyên")
                                                            .color(pal.text_primary)
                                                            .size(11.0),
                                                    )
                                                    .fill(pal.bg_input)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                do_dismiss_cancel = true;
                                            }
                                        });
                                    });
                            }
                        }
                    });
                });
            if do_refresh {
                self.dispatch_refresh_active_messages();
            }
            if let Some(url) = open_reconcile_url {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            if let Some(tid) = do_request_cancel_confirm {
                self.pending_cancel_task_confirm = Some((conv.id.clone(), tid));
            }
            if do_dismiss_cancel {
                self.pending_cancel_task_confirm = None;
            }
            if let Some(task) = do_confirm_cancel {
                self.pending_cancel_task_confirm = None;
                self.dispatch_cancel_stale_task(&conv.id, task);
            }
            if do_unlock && self.safety.acknowledge_local_uncertain(&conv.id) {
                self.set_notice("Đã mở khóa gửi sau khi xác nhận thủ công.".to_string());
            }
            ui.add_space(6.0);
        }

        let has_pending_task = conv
            .unresolved_send_task
            .as_ref()
            .is_some_and(|t| matches!(t.status.as_str(), "PENDING" | "LEASED"));
        if !self.safety.is_uncertain_blocked(&conv.id)
            && (!conv.send_block_reason.trim().is_empty() || has_pending_task)
        {
            let mut do_refresh = false;
            let mut open_pending_url: Option<String> = None;
            let mut do_request_cancel_confirm: Option<String> = None;
            let mut do_confirm_cancel: Option<crate::citilap_bridge::DeskUnresolvedSendTask> =
                None;
            let mut do_dismiss_cancel = false;
            let pending_headline = if !conv.send_block_reason.trim().is_empty() {
                conv.send_block_reason.trim()
            } else {
                "Tin trước vẫn đang trong hàng đợi gửi trên Bridge — bạn có thể theo dõi hoặc hủy lệnh chờ nếu chưa có biên nhận."
            };
            let pending_summary = conv
                .unresolved_send_task
                .as_ref()
                .map(format_unresolved_task_summary)
                .unwrap_or_default();
            let pending_action = conv.unresolved_send_task.as_ref().and_then(|t| {
                build_bridge_reconcile_action(&self.cfg.base_url, Some(t)).ok()
            });
            let pending_has_receipt = conv
                .unresolved_send_task
                .as_ref()
                .is_some_and(|t| t.has_provider_receipt);
            let pending_task_opt = conv.unresolved_send_task.as_ref().filter(|t| {
                !t.has_provider_receipt
                    && !t.task_id.trim().is_empty()
                    && matches!(t.status.as_str(), "PENDING" | "LEASED")
            });
            let cancel_ready = self.safety.connected && self.safety.bootstrap_loaded;
            let resolving_now = conv
                .unresolved_send_task
                .as_ref()
                .is_some_and(|t| self.resolving_uncertain.contains(&t.task_id));
            let confirming_this_task = pending_task_opt.is_some_and(|t| {
                self.pending_cancel_task_confirm
                    .as_ref()
                    .is_some_and(|(c, tid)| c == &conv.id && tid == &t.task_id)
            });

            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(pending_headline)
                                    .color(pal.warning)
                                    .size(11.5),
                            )
                            .wrap(),
                        );
                        if !pending_summary.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(pending_summary)
                                        .color(pal.text_secondary)
                                        .size(11.0),
                                )
                                .wrap(),
                            );
                        }
                        if pending_has_receipt {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Tác vụ đã có biên nhận trên kênh gốc — không thể hủy; hãy đối soát xác nhận Đã gửi trên Bridge.",
                                    )
                                    .color(pal.warning)
                                    .size(11.0),
                                )
                                .wrap(),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Làm mới kiểm tra")
                                            .color(pal.text_primary)
                                            .size(11.0),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                do_refresh = true;
                            }
                            if let Some(pending_task) = pending_task_opt {
                                let lbl = if resolving_now {
                                    "Đang xử lý..."
                                } else {
                                    "Bỏ lệnh chờ"
                                };
                                let btn_resp = ui
                                    .add_enabled(
                                        !resolving_now && cancel_ready,
                                        egui::Button::new(
                                            RichText::new(lbl)
                                                .color(pal.warning)
                                                .strong()
                                                .size(11.0),
                                        )
                                        .fill(pal.bg_elevated)
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .on_disabled_hover_text(
                                        "Cần kết nối Bridge sẵn sàng trước khi hủy lệnh gửi.",
                                    );
                                if btn_resp.clicked() {
                                    do_request_cancel_confirm = Some(pending_task.task_id.clone());
                                }
                            }
                            if let Some((lbl, url)) = pending_action {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(lbl)
                                                .color(pal.primary_hover)
                                                .strong()
                                                .size(11.0),
                                        )
                                        .fill(pal.bg_elevated)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.primary.gamma_multiply(0.6),
                                        ))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    open_pending_url = Some(url);
                                }
                            }
                        });
                        if confirming_this_task {
                            if let Some(pending_task) = pending_task_opt {
                                egui::Frame::NONE
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.warning))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(
                                                    "Cảnh báo nguy cơ gửi trùng tin nhắn: nếu kênh gốc đã nhận hoặc tiến trình gửi đang xử lý lệnh trước đó, hủy lệnh (CANCELLED_STALE) rồi gửi lại có thể khiến khách nhận 2 tin giống nhau. Chỉ xác nhận sau khi đã kiểm tra lịch sử trên kênh gốc hoặc Bridge.",
                                                )
                                                .color(pal.warning)
                                                .size(11.0),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                            if ui
                                                .add_enabled(
                                                    !resolving_now && cancel_ready,
                                                    egui::Button::new(
                                                        RichText::new("Xác nhận hủy lệnh (đã kiểm tra)")
                                                            .color(pal.danger_text)
                                                            .strong()
                                                            .size(11.0),
                                                    )
                                                    .fill(pal.soft_tint(pal.danger_text))
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        pal.soft_stroke(pal.danger_text),
                                                    ))
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                do_confirm_cancel = Some(pending_task.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Giữ nguyên")
                                                            .color(pal.text_primary)
                                                            .size(11.0),
                                                    )
                                                    .fill(pal.bg_input)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                do_dismiss_cancel = true;
                                            }
                                        });
                                    });
                            }
                        }
                    });
                });
            if do_refresh {
                self.dispatch_refresh_active_messages();
            }
            if let Some(url) = open_pending_url {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            if let Some(tid) = do_request_cancel_confirm {
                self.pending_cancel_task_confirm = Some((conv.id.clone(), tid));
            }
            if do_dismiss_cancel {
                self.pending_cancel_task_confirm = None;
            }
            if let Some(task) = do_confirm_cancel {
                self.pending_cancel_task_confirm = None;
                self.dispatch_cancel_stale_task(&conv.id, task);
            }
            ui.add_space(6.0);
        }

        let ch_color = channel_badge_color(&conv.channel_short, pal);
        let zalo_call_check =
            if self.runtime_mode.is_host() && conv.channel_type == "ZALO" && conv.peer_kind != "GROUP" {
                Some(self.resolve_selected_zalo_call_target(
                    self.native_zalo.logged_in,
                    &self.native_zalo.user_uin,
                    self.native_account_switch_in_flight,
                    self.native_has_active_call,
                    &self.native_zalo.hidden_ids,
                ))
            } else {
                None
            };

        let compact_group = conv.peer_kind == "GROUP" && conv.channel_type == "ZALO";
        let native_group = if compact_group && self.runtime_mode.is_host()
            && self.current_user.as_ref().is_some_and(|u| u.is_master_token) {
            matched_group(&conv, &self.native_zalo, &self.connections)
        } else { None };
        if let Some(group) = native_group { apply_group_title(&mut conv, group); }
        let member_count = conv.member_count.filter(|n| compact_group && *n > 0)
            .or_else(|| native_group.and_then(|g| g.presentation.member_count).filter(|n| *n > 0));
        let native_albums = native_group.map(|g| native_album_positions(g, &self.safety.active_messages))
            .unwrap_or_default();
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.75)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                let inline = compact_group && ui.available_width() >= 720.0;
                let mut render_header_main = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| {
                    let mut avatar_ctx = DeskAvatarCtx {
                        avatars: &mut self.avatars,
                        loading_avatars: &mut self.loading_avatars,
                        handle: self.handle.as_ref(),
                        avatar_gen: &self.avatar_gen,
                    };
                    paint_avatar_circle(
                        ui,
                        &conv.avatar_url,
                        &conv.customer_name,
                        ch_color,
                        34.0,
                        &mut avatar_ctx,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(if inline { 238.0 } else { ui.available_width().max(110.0) });
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(truncate_chars(&conv.customer_name, 24))
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(14.5),
                            );
                            let alias = conv.crm_alias.trim();
                            if !alias.is_empty() && alias != conv.customer_name.trim() {
                                paint_mini_badge(
                                    ui,
                                    &format!("CRM: {}", truncate_chars(alias, 18)),
                                    pal.text_muted,
                                    pal,
                                );
                            }
                            paint_mini_badge(ui, &conv.channel_short, ch_color, pal);
                        });
                        let account_name = conv.account_name.trim();
                        ui.label(
                            RichText::new(if let Some(n) = member_count {
                                if account_name.is_empty() {
                                    format!("{n} thành viên")
                                } else {
                                    format!("{n} thành viên · {account_name}")
                                }
                            } else if compact_group {
                                if account_name.is_empty() {
                                    "Chưa đồng bộ số thành viên".to_string()
                                } else {
                                    format!("Chưa đồng bộ số thành viên · {account_name}")
                                }
                            } else if account_name.is_empty() {
                                "Tài khoản gửi: Chưa rõ".to_string()
                            } else {
                                format!("Tài khoản gửi: {account_name}")
                            })
                            .color(pal.text_muted)
                            .size(11.0),
                        );
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    if ui.small_button(format!("{} Tìm tin", lucide::SEARCH))
                        .on_hover_text("Tìm trong hội thoại (Ctrl+F)").clicked() {
                        self.chat_search = Some(DeskChatSearch {
                            conversation: conv.id.clone(), focus: true, ..Default::default()
                        });
                    }
                    if self.can_embed_native() && ui.small_button("Chat Zalo gốc")
                        .on_hover_text("Mở khung Zalo tại đây · Gửi trực tiếp từ Host").clicked() {
                        self.embedded_conv = Some(conv.id.clone());
                        ui.ctx().request_repaint();
                    }
                    if let Some(ref call_check) = zalo_call_check {
                        let call_ok = call_check.is_ok();
                        let voice_resp = ui
                            .add_enabled(
                                call_ok,
                                egui::Button::new(
                                    RichText::new("Gọi")
                                        .color(if call_ok {
                                            pal.accent_online
                                        } else {
                                            pal.text_muted
                                        })
                                        .strong()
                                        .size(11.0),
                                )
                                .fill(if call_ok {
                                    pal.soft_tint(pal.accent_online)
                                } else {
                                    pal.bg_input
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if call_ok {
                                        pal.soft_stroke(pal.accent_online)
                                    } else {
                                        pal.border
                                    },
                                ))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(44.0, 24.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Gọi thoại Zalo");
                        let voice_resp = if let Err(ref reason) = call_check {
                            voice_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            voice_resp
                        };
                        if voice_resp.clicked() {
                            if let Ok(ref target) = call_check {
                                self.pending_zalo_actions
                                    .push(DeskNativeZaloAction::StartCall {
                                        partner_id: target.partner_id.clone(),
                                        partner_name: target.partner_name.clone(),
                                        is_video: false,
                                    });
                            }
                        }

                        let video_resp = ui
                            .add_enabled(
                                call_ok,
                                egui::Button::new(
                                    RichText::new("Video")
                                        .color(if call_ok {
                                            pal.primary_hover
                                        } else {
                                            pal.text_muted
                                        })
                                        .strong()
                                        .size(11.0),
                                )
                                .fill(if call_ok {
                                    pal.soft_tint(pal.primary)
                                } else {
                                    pal.bg_input
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if call_ok {
                                        pal.soft_stroke(pal.primary)
                                    } else {
                                        pal.border
                                    },
                                ))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(50.0, 24.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Gọi video Zalo");
                        let video_resp = if let Err(ref reason) = call_check {
                            video_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            video_resp
                        };
                        if video_resp.clicked() {
                            if let Ok(ref target) = call_check {
                                self.pending_zalo_actions
                                    .push(DeskNativeZaloAction::StartCall {
                                        partner_id: target.partner_id.clone(),
                                        partner_name: target.partner_name.clone(),
                                        is_video: true,
                                    });
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if is_native_zalo_conv_id(&conv.id) {
                            let badge = if conv.handoff_label.trim().is_empty() {
                                "Zalo native · Chỉ đọc"
                            } else {
                                conv.handoff_label.trim()
                            };
                            paint_mini_badge(ui, badge, pal.warning, pal);
                            return;
                        }
                        let self_uid = self.current_user.as_ref().map(|u| u.user_id.as_str()).unwrap_or("");
                        let needs_claim = conv.handoff_state == "WAITING_HUMAN"
                            || conv.assignment.as_ref().is_some_and(|a| !a.assigned_user_id.is_empty() && !self_uid.is_empty() && a.assigned_user_id != self_uid);
                        if needs_claim {
                            if ui.add(egui::Button::new(RichText::new("Tiếp nhận").color(pal.primary_fg).strong().size(11.0)).fill(pal.primary).corner_radius(CornerRadius::same(6)).min_size(Vec2::new(66.0, 24.0))).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Nhận quyền phụ trách và chuyển sang Sale trực").clicked() {
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::ClaimThread {
                                        conv_id: conv.id.clone(),
                                        expected_handoff_version: conv.handoff_version,
                                    });
                                }
                            }
                        }
                        if let Some(ref asgn) = conv.assignment {
                            if asgn.is_night_shift_queued {
                                paint_mini_badge(ui, "Hàng đợi ca đêm", pal.warning, pal);
                            } else if asgn.assignment_reason == "waiting_capacity" {
                                paint_mini_badge(ui, "Chờ Sale đủ điều kiện", pal.warning, pal);
                            } else if !asgn.assigned_display_name.trim().is_empty() {
                                paint_mini_badge(ui, &format!("Phụ trách: {}", truncate_chars(asgn.assigned_display_name.trim(), 16)), pal.accent_online, pal);
                            } else {
                                paint_mini_badge(ui, "Phụ trách: Chưa gán", pal.text_muted, pal);
                            }
                        } else {
                            paint_mini_badge(ui, "Phụ trách: Chưa gán", pal.text_muted, pal);
                        }
                        egui::Frame::NONE
                            .fill(pal.bg_input_track)
                            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(2))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                for (st, lbl, accent) in [
                                    ("HUMAN_ACTIVE", "Sale trực", pal.accent_online),
                                    ("AI_DRAFT", "AI nháp", pal.warning),
                                    ("AI_AUTO", "AI tự động", pal.primary_hover),
                                ] {
                                    let active = conv.handoff_state == st;
                                    let handoff_check = self.safety.check_set_handoff(&conv.id, st);
                                    let fill = if active {
                                        pal.soft_tint(accent).linear_multiply(1.45)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let stroke = if active {
                                        Stroke::new(1.0_f32, accent.gamma_multiply(0.7))
                                    } else {
                                        Stroke::NONE
                                    };
                                    let fg = if active { accent } else { pal.text_secondary };
                                    let resp = ui
                                        .add_enabled(
                                            handoff_check.is_ok(),
                                            egui::Button::new(
                                                RichText::new(lbl).color(fg).strong().size(11.0),
                                            )
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::new(66.0, 24.0)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let resp = if let Err(ref reason) = handoff_check {
                                        resp.on_disabled_hover_text(reason.vietnamese_message())
                                    } else {
                                        resp
                                    };
                                    if resp.clicked() {
                                        match self.safety.prepare_set_handoff(&conv.id, st) {
                                            Ok(req) => {
                                                let sent = self.handle.as_ref().is_some_and(|h| {
                                                    h.cmd_tx.send(DeskCmd::SetHandoff(req)).is_ok()
                                                });
                                                if !sent {
                                                    self.safety.apply_handoff_result(
                                                        &crate::citilap_bridge::DeskHandoffOutcome {
                                                            conv_id: conv.id.clone(),
                                                            ok: false,
                                                            conflict: false,
                                                            handoff_state: None,
                                                            handoff_version: None,
                                                            detail: "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                                                        },
                                                    );
                                                    self.set_error(
                                                        "Đã mất kết nối tới tác vụ nền Bridge."
                                                            .to_string(),
                                                    );
                                                }
                                            }
                                            Err(reason) => {
                                                self.set_error(
                                                    reason.vietnamese_message().to_string(),
                                                );
                                            }
                                        }
                                    }
                                }
                            });
                    });
                });
                };
                if inline {
                    ui.horizontal(render_header_main);
                } else {
                    render_header_main(ui);
                }
                if !is_native_zalo_conv_id(&conv.id) {
                    let mut quick_toggle_tag: Option<(DeskTag, bool)> = None;
                    let mut quick_mark_read = false;
                    let mut quick_refresh = false;
                    let can_tag = self.can_tag_conversation(&conv);
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                        for tag in self.tags.iter().take(4) {
                            let tc = parse_hex_color(&tag.color).unwrap_or(pal.primary_hover);
                            paint_mini_badge(ui, &truncate_chars(&tag.label, 14), tc, pal);
                        }
                        if can_tag && !self.preset_tags.is_empty() {
                            ui.menu_button(
                                RichText::new("+ Tag").color(pal.primary_hover).size(10.8),
                                |ui| {
                                    ui.set_min_width(140.0);
                                    for pt in &self.preset_tags {
                                        let has_tag = self.tags.iter().any(|t| t.key == pt.key);
                                        let lbl = if has_tag {
                                            format!("✓ {}", pt.label)
                                        } else {
                                            pt.label.clone()
                                        };
                                        if ui.button(lbl).clicked() {
                                            quick_toggle_tag = Some((pt.clone(), has_tag));
                                            ui.close();
                                        }
                                    }
                                },
                            );
                        }
                        if conv.is_unread
                            && self.safety.connected
                            && ui
                                .small_button(
                                    RichText::new("Đã đọc").color(pal.accent_online).size(10.8),
                                )
                                .on_hover_text("Đánh dấu hội thoại đã đọc")
                                .clicked()
                        {
                            quick_mark_read = true;
                        }
                        if self.safety.connected
                            && ui
                                .small_button(
                                    RichText::new("Làm mới").color(pal.text_muted).size(10.8),
                                )
                                .on_hover_text("Đồng bộ lại tin nhắn từ Bridge")
                                .clicked()
                        {
                            quick_refresh = true;
                        }
                    });
                    if let Some((pt, has_tag)) = quick_toggle_tag {
                        if !self.toggle_preset_tag(&conv, &pt, has_tag) {
                            self.set_error("Không thể cập nhật nhãn hội thoại.".to_owned());
                        }
                    }
                    if quick_mark_read {
                        if let (Some(h), Some(req)) =
                            (&self.handle, build_read_request_for_conversation(&conv))
                        {
                            self.last_visible_mark_read_key =
                                Some((conv.id.clone(), conv.last_message_id.clone()));
                            let _ = h.cmd_tx.send(DeskCmd::MarkRead(req));
                        }
                    }
                    if quick_refresh {
                        self.dispatch_refresh_active_messages();
                    }
                }
            });

        if !conv.ai_draft_text.is_empty() {
            ui.add_space(6.0);
            let approve_check = self.safety.check_approve_draft(&conv.id);
            let is_sending = self.safety.is_sending(&conv.id);
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning).linear_multiply(0.9))
                .corner_radius(CornerRadius::same(9))
                .stroke(Stroke::new(1.0_f32, pal.warning.gamma_multiply(0.65)))
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        paint_mini_badge(ui, "AI NHÁP", pal.warning, pal);
                        let hint = if conv.handoff_state == "HUMAN_ACTIVE" {
                            "Sale đang trực — bản nháp AI bị khóa gửi trực tiếp"
                        } else {
                            "Bản nháp chờ Sale duyệt trước khi gửi"
                        };
                        ui.label(RichText::new(hint).strong().color(pal.warning).size(11.5));
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&conv.ai_draft_text)
                                .color(pal.text_primary)
                                .size(12.5),
                        )
                        .wrap()
                        .selectable(true),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let send_btn = egui::Button::new(
                            RichText::new("Duyệt & Gửi ngay")
                                .strong()
                                .color(pal.primary_fg)
                                .size(12.0),
                        )
                        .fill(if approve_check.is_ok() {
                            pal.primary
                        } else {
                            pal.primary.gamma_multiply(0.45)
                        })
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 26.0));
                        let approve_resp = ui
                            .add_enabled(approve_check.is_ok(), send_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let approve_resp = if let Err(ref reason) = approve_check {
                            approve_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            approve_resp
                        };
                        if approve_resp.clicked() {
                            match self
                                .safety
                                .prepare_approve_draft(&conv.id, &self.sender_name)
                            {
                                Ok(req) => {
                                    let req_id = req.client_request_id.clone();
                                    self.dispatch_send_cmd_or_rollback(
                                        &conv.id,
                                        DeskCmd::SendMessage(req),
                                        OutboundActionKind::ApproveDraft,
                                        &req_id,
                                    );
                                }
                                Err(reason) => {
                                    self.set_error(reason.vietnamese_message().to_string());
                                }
                            }
                        }
                        if ui
                            .add_enabled(
                                !is_sending,
                                egui::Button::new(
                                    RichText::new("Đưa xuống khung sửa")
                                        .color(pal.text_primary)
                                        .size(12.0),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(0.0, 26.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.safety.draft_mut(&conv.id).text = conv.ai_draft_text.clone();
                        }
                    });
                });
        }

        self.render_chat_action(ui, &conv);
        self.render_chat_search(ui, &conv.id);
        self.render_pinned_messages(ui, pal, &conv.id);
        let show_quick_tags = self.can_tag_conversation(&conv) && !self.preset_tags.is_empty();
        let has_quote = !self.safety.draft(&conv.id).reply_to_id.is_empty();
        let has_media = !self.safety.draft(&conv.id).media_asset_ids.is_empty();
        let has_local_pending = self.has_unsupported_local_attachments(&conv.id);
        let uploading_count = self.uploads.get(&conv.id).copied().unwrap_or(0);
        let send_gate = self.evaluate_composer_send_gate(&conv);
        let self_uid_for_reserve = self
            .current_user
            .as_ref()
            .map(|u| u.user_id.as_str())
            .unwrap_or("");
        let has_soft_lock_banner =
            format_colleague_typing_banner(&conv.presence, self_uid_for_reserve).is_some()
                || check_colleague_composer_soft_lock(&conv, self.current_user.as_ref()).is_some();
        let base_composer_reserve: f32 = (if compact_group && !self.composer_internal_note_mode { 112.0 } else { 178.0 })
            + if show_quick_tags { 32.0 } else { 0.0 }
            + if has_soft_lock_banner { 30.0 } else { 0.0 }
            + if has_quote { 28.0 } else { 0.0 }
            + if has_media || has_local_pending || uploading_count > 0 {
                68.0
            } else {
                0.0
            }
            + if has_local_pending { 22.0 } else { 0.0 }
            + if send_gate.show_inline_hint { 20.0 } else { 0.0 };
        let measured_composer_h: f32 = self
            .last_composer_rects
            .0
            .map(|r| r.height() + 8.0)
            .unwrap_or(0.0_f32)
            .clamp(0.0_f32, 340.0_f32);
        let outside_account_filter = !self.account_filter.is_empty()
            && !conv.account_id.is_empty()
            && conv.account_id != self.account_filter;
        let outside_channel_filter = !self.channel_filter.is_empty()
            && !conv.channel_type.is_empty()
            && !conv.channel_type.eq_ignore_ascii_case(&self.channel_filter);
        let filter_banner_h = if outside_account_filter || outside_channel_filter { 76.0 } else { 0.0 };
        let composer_reserve = base_composer_reserve.max(measured_composer_h) + filter_banner_h;
        let stream_h = (ui.available_height() - composer_reserve - 10.0).max(1.0);

        let now_secs = ui.ctx().input(|i| i.time);
        if self.quote_jump.as_ref().is_some_and(|j| {
            j.conv_id != conv.id
                || (j.target_msg_id.is_some()
                    && !j.scroll_pending
                    && now_secs >= j.highlight_until_secs)
        }) {
            self.quote_jump = None;
        }
        let user_scroll_delta_y = ui
            .ctx()
            .input(|i| i.smooth_scroll_delta.y);
        if user_scroll_delta_y > 0.5 {
            self.snap_chat_bottom_conv = None;
            self.snap_chat_bottom_frames = 0;
            self.pending_chat_scroll_offset = None;
        }
        let scroll_offset_override_y = self
            .pending_chat_scroll_offset
            .take()
            .and_then(|(cid, y)| (cid == conv.id).then_some(y));
        let force_snap = self.snap_chat_bottom_conv.as_deref() == Some(conv.id.as_str());
        let was_at_bottom = self.chat_at_bottom.get(&conv.id).copied().unwrap_or(true);
        let preserve_scroll = !force_snap && !was_at_bottom;
        let older_anchor_id = self
            .older_scroll_anchor
            .as_ref()
            .filter(|(cid, _)| cid == &conv.id)
            .map(|(_, mid)| mid.clone());
        let jump_active = self
            .quote_jump
            .as_ref()
            .is_some_and(|j| j.conv_id == conv.id)
            || older_anchor_id.is_some()
            || preserve_scroll;
        let active_jump_target = self
            .quote_jump
            .as_ref()
            .filter(|j| j.conv_id == conv.id)
            .and_then(|j| {
                j.target_msg_id
                    .as_ref()
                    .map(|tid| (tid.clone(), j.highlight_until_secs, j.scroll_pending))
            });
        let tracked_anchor_id: Option<String> = active_jump_target
            .as_ref()
            .map(|(tid, _, _)| tid.clone())
            .or_else(|| {
                self.chat_scroll_anchor
                    .as_ref()
                    .filter(|(cid, _, _)| cid == &conv.id)
                    .map(|(_, mid, _)| mid.clone())
            });
        let mut tracked_anchor_rel_top: Option<f32> = None;
        let mut visible_anchor_rel_top: Option<f32> = None;

        let mut load_older_clicked = false;
        let scope = (conv.account_id.clone(), conv.id.clone());
        let marks = self.private_marks.entry(scope).or_default();
        let mut chat_request = None;
        for row in self.safety.active_messages.iter().filter(|m| m.is_recalled) {
            marks.remove(&row.id);
        }
        let mut quote = None;
        let mut quote_jump_req: Option<(Option<String>, Option<serde_json::Value>, String)> = None;
        let mut scrolled_jump_target = false;
        let mut scrolled_older_anchor = false;
        let mut visible_anchor_candidate: Option<String> = None;
        let can_load_older_for_quote =
            self.safety.messages_has_more_older && self.safety.messages_older_cursor.is_some();
        let mut open_album_req: Option<(Vec<String>, usize, String, String)> = None;
        let mut copy_image_req: Option<String> = None;
        let mut save_image_req: Option<String> = None;
        let mut save_album_req: Option<Vec<String>> = None;
        let mut expand_album_toggle: Option<(String, bool)> = None;
        let mut open_doc_req: Option<(String, String, String)> = None;
        let mut call_again_req: Option<(String, String, bool)> = None;

        ui.add_space(6.0);
        let allow_member_avatar = conv.channel_type == "ZALO" && self.current_user.as_ref().is_some_and(|u| {
            u.is_master_token || (u.permissions.get("view") == Some(&true)
                && u.permissions.get("read_attachments") == Some(&true)
                && match u.account_scope_mode.as_str() {
                    "EXPLICIT" => !conv.account_id.is_empty() && u.allowed_account_ids.contains(&conv.account_id),
                    "LEGACY_UNRESTRICTED" => true,
                    _ => false,
                })
        });
        let (_, _, chat_scroll_out) = workspace::render_chat_stream_frame_with_offset(
            ui,
            workspace::ChatStreamFrameOpts {
                central_rect: ui.available_rect_before_wrap(),
                thread_id: &conv.id,
                msg_area_height: stream_h,
                force_snap,
                jump_active,
            },
            scroll_offset_override_y,
            |_, _| {},
            |ui| {
                if self.safety.messages_has_more_older
                    && self.safety.messages_older_cursor.is_some()
                {
                    ui.vertical_centered(|ui| {
                        let lbl = if self.safety.loading_older_messages {
                            "Đang tải tin cũ hơn..."
                        } else {
                            "Tải tin cũ hơn"
                        };
                        if ui
                            .add_enabled(
                                !self.safety.loading_older_messages,
                                egui::Button::new(
                                    RichText::new(lbl).color(pal.primary_hover).size(11.5),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            load_older_clicked = true;
                        }
                    });
                    ui.add_space(6.0);
                }

                if self.safety.active_messages.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Chưa có tin nhắn nào trong hội thoại này.")
                                .color(pal.text_muted)
                                .size(12.5),
                        );
                    });
                    return;
                }

                let avail_w = ui.available_width().max(120.0);
                let max_bubble_w = (avail_w * 0.72).clamp(140.0_f32.min(avail_w), if compact_group { 546.0 } else { 520.0 }).min(avail_w);
                let is_group_thread = conv.peer_kind == "GROUP";
                let msg_slice = &self.safety.active_messages;
                let mut album_runs = desk_photo_album_run_lengths_for_peer(msg_slice, is_group_thread);
                for (&start, order) in &native_albums {
                    let end = start + order.len();
                    if album_runs[start..end].iter().all(|n| *n == 1) {
                        album_runs[start] = order.len();
                        album_runs[start + 1..end].fill(0);
                    }
                }
                for start in 0..album_runs.len() {
                    let end = start + album_runs[start];
                    if end > start + 1 && msg_slice[start..end].iter().any(|m| marks.get(&m.id) == Some(&MessageIntent::Hide)) {
                        album_runs[start..end].fill(1);
                    }
                }
                let mut last_day = None;
                for msg_idx in 0..msg_slice.len() {
                    if album_runs.get(msg_idx).copied() == Some(0) {
                        continue;
                    }
                    let run_len = album_runs.get(msg_idx).copied().unwrap_or(1).max(1);
                    let run_end = (msg_idx + run_len).min(msg_slice.len());
                    let run_slice = &msg_slice[msg_idx..run_end];
                    let show_pin = run_slice.iter().any(|item| item.is_pinned && !item.is_recalled);
                    let m = &msg_slice[msg_idx];
                    if !m.is_recalled && marks.get(&m.id) == Some(&MessageIntent::Hide) {
                        if ui.small_button("Đã ẩn trong phiên Desk · Hiện lại").clicked() {
                            marks.remove(&m.id);
                        }
                        continue;
                    }
                    let last_in_run = &msg_slice[run_end - 1];
                    let day = desk_vn_day(m.created_at_ms);
                    let prev_day = if msg_idx > 0 { last_day } else { None };
                    if day != last_day {
                        if let Some(d) = day {
                            ui.vertical_centered(|ui| {
                                egui::Frame::NONE
                                    .fill(pal.bg_elevated.gamma_multiply(0.85))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(10, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(d.format("%d/%m/%Y").to_string())
                                                .small()
                                                .color(pal.text_muted),
                                        );
                                    });
                            });
                            ui.add_space(6.0);
                        }
                        last_day = day;
                    }
                    let call_card = if run_slice.len() == 1 && !m.is_recalled {
                        extract_desk_call_card_view(m)
                    } else {
                        None
                    };
                    let prev_is_call = msg_idx > 0
                        && !msg_slice[msg_idx - 1].is_recalled
                        && extract_desk_call_card_view(&msg_slice[msg_idx - 1]).is_some();
                    let next_is_call = msg_slice.get(run_end).is_some_and(|nm| {
                        !nm.is_recalled && extract_desk_call_card_view(nm).is_some()
                    });
                    let clustered_with_prev = msg_idx > 0
                        && call_card.is_none()
                        && !prev_is_call
                        && day == prev_day
                        && desk_messages_cluster_together(
                            &msg_slice[msg_idx - 1],
                            m,
                            is_group_thread,
                        );
                    let next_day = msg_slice
                        .get(run_end)
                        .and_then(|nm| desk_vn_day(nm.created_at_ms));
                    let clustered_with_next = msg_slice.get(run_end).is_some_and(|nm| {
                        call_card.is_none()
                            && !next_is_call
                            && next_day == day
                            && desk_messages_cluster_together(last_in_run, nm, is_group_thread)
                    });
                    let mut tile_owners = Vec::new();
                    let album_urls: Vec<String> = if m.is_recalled {
                        Vec::new()
                    } else if run_slice.len() >= 2 {
                        let mut ordered: Vec<_> = run_slice.iter().collect();
                        if let Some(order) = native_albums.get(&msg_idx).filter(|order| order.len() == run_len) {
                            ordered = order.iter().map(|&idx| &msg_slice[idx]).collect();
                        } else {
                            ordered.sort_by_key(|item| item.media_metadata.as_ref()
                                .and_then(|mm| mm.album_layout.as_ref()).map(|g| g.index));
                        }
                        ordered.into_iter().flat_map(|item| {
                                let urls = item.resolved_image_urls();
                                tile_owners.extend(std::iter::repeat_n(item, urls.len()));
                                urls
                            })
                            .collect()
                    } else if call_card.is_none()
                        && matches!(m.content_kind.as_str(), "IMAGE" | "IMAGE_LIST" | "PHOTO")
                    {
                        let imgs = m.resolved_image_urls();
                        if imgs.len() >= 2 { imgs } else { Vec::new() }
                    } else {
                        Vec::new()
                    };
                    let is_out = m.sender_origin != "CUSTOMER";
                    let is_bare_sticker = run_slice.len() == 1
                        && !m.is_recalled
                        && call_card.is_none()
                        && is_sticker_message(m)
                        && !m.resolved_image_urls().is_empty()
                        && m.delivery_error.trim().is_empty()
                        && m.reply_to.is_none()
                        && !m.is_pinned
                        && m.reactions.is_empty();
                    let (is_highlighted, scroll_here, fade_alpha) = match &active_jump_target {
                        Some((tid, until, pending))
                            if run_slice.iter().any(|item| item.id == *tid) =>
                        {
                            let rem = (*until - now_secs).max(0.0);
                            let alpha = ((rem / 1.8) as f32).clamp(0.0, 1.0);
                            (*until > now_secs || *pending, *pending, alpha)
                        }
                        _ => (false, false, 0.0),
                    };
                    if is_highlighted {
                        ui.ctx().request_repaint();
                    }
                    let display_sender_owned: String = if !is_out && is_group_thread {
                        let raw_name = m.sender_name.trim();
                        if !raw_name.is_empty() && !is_generic_sender_name(raw_name) {
                            raw_name.to_string()
                        } else if !m.sender_id.trim().is_empty() {
                            let sid = m.sender_id.trim();
                            let tail: String = sid
                                .chars()
                                .rev()
                                .take(4)
                                .collect::<String>()
                                .chars()
                                .rev()
                                .collect();
                            format!("Thành viên #{tail}")
                        } else {
                            "Chưa xác định người gửi".to_string()
                        }
                    } else if !m.sender_name.trim().is_empty() {
                        m.sender_name.trim().to_string()
                    } else if !is_out {
                        conv.customer_name.trim().to_string()
                    } else {
                        String::new()
                    };
                    let display_sender = display_sender_owned.as_str();
                    let accent_key = if is_group_thread && !m.sender_id.trim().is_empty() {
                        m.sender_id.trim()
                    } else {
                        display_sender
                    };
                    let sender_accent = theme::avatar_color_for(accent_key, is_group_thread);
                    let bare_album = compact_group && !album_urls.is_empty() && !is_out;
                    let bg = if is_bare_sticker || bare_album {
                        Color32::TRANSPARENT
                    } else if call_card.is_some() {
                        pal.bg_elevated
                    } else if is_out {
                        pal.bubble_out_bg
                    } else {
                        pal.bubble_in_bg
                    };
                    let fg = if is_out {
                        pal.bubble_out_text
                    } else {
                        pal.bubble_in_text
                    };
                    let meta = if is_out {
                        pal.bubble_out_meta
                    } else {
                        pal.bubble_in_meta
                    };
                    let stroke = if is_highlighted {
                        Stroke::new(
                            2.2_f32,
                            pal.primary_hover.gamma_multiply(fade_alpha.clamp(0.35, 1.0)),
                        )
                    } else if is_bare_sticker || bare_album {
                        Stroke::NONE
                    } else if let Some(ref card) = call_card {
                        let call_accent = if card.is_missed_or_failed {
                            messages::CALL_CARD_MISSED_COLOR
                        } else {
                            messages::CALL_CARD_CONNECTED_COLOR
                        };
                        Stroke::new(1.2_f32, pal.soft_stroke(call_accent))
                    } else if is_out {
                        if !pal.is_dark {
                            Stroke::new(1.0_f32, Color32::from_rgb(199, 224, 255))
                        } else {
                            Stroke::NONE
                        }
                    } else {
                        Stroke::new(1.0_f32, pal.bubble_in_border)
                    };
                    let inner_margin = if is_bare_sticker || bare_album {
                        Margin::symmetric(2, 2)
                    } else {
                        Margin::symmetric(12, 6)
                    };
                    let inner_max_w = (max_bubble_w - 24.0).max(96.0);
                    let status = match last_in_run.delivery_status.as_str() {
                        "queued" => "Đang chờ",
                        "sending" => "Đang gửi",
                        "sent"
                            if clustered_with_next
                                && last_in_run.delivery_error.trim().is_empty() =>
                        {
                            ""
                        }
                        "sent" => "Đã gửi",
                        "delivered" => "Đã nhận",
                        "failed" => "Không gửi được",
                        "uncertain" => "Chưa xác nhận · cần đối soát",
                        "blocked" => "Đã chặn",
                        _ => "",
                    };
                    let safe_delivery_err =
                        sanitize_desk_error_text(&last_in_run.delivery_error, 180);
                    let show_ts = !last_in_run.created_at_vn.trim().is_empty()
                        && (!clustered_with_next
                            || call_card.is_some()
                            || !album_urls.is_empty()
                            || !status.is_empty()
                            || !safe_delivery_err.is_empty());
                    let show_quote_btn = m.can_quote
                        && !m.is_recalled
                        && conv.capabilities.quote
                        && !self.safety.is_sending(&conv.id)
                        && call_card.is_none();
                    let mut action_req = None;
                    let mut actions = |ui: &mut egui::Ui, rect: Rect, item: &crate::citilap_bridge::DeskMessage, tile: bool| {
                        if conv.channel_type != "ZALO" || item.is_recalled || item.id.trim().is_empty() { return; }
                        let can_quote = item.can_quote && conv.capabilities.quote && !self.safety.is_sending(&conv.id) && call_card.is_none();
                        let text = if item.caption_text.is_empty() { &item.content_text } else { &item.caption_text };
                        let saved = marks.get(&item.id) == Some(&MessageIntent::Save);
                        let online = self.safety.connected && !self.safety.stop_all && !self.auth_revoked
                            && self.chat_dialog.is_none() && !is_native_zalo_conv_id(&conv.id);
                        if let Some(intent) = message_toolbar(ui, rect, is_out, tile,
                            Id::unique(("desk-actions", &conv.account_id, &conv.id, &item.id)), saved, can_quote, text, online, item) {
                            action_req = Some((item.id.clone(), intent));
                        }
                    };
                    let mut render_bubble_contents =
                        |ui: &mut egui::Ui,
                         images: &mut DeskBoundedLru<DeskImage>,
                         expanded_albums: &HashSet<String>,
                         active_messages: &[crate::citilap_bridge::DeskMessage],
                         handle: Option<&DeskBridgeHandle>,
                         media_gen: &RequestGeneration,
                         quote_jump_req: &mut Option<(Option<String>, Option<serde_json::Value>, String)>,
                         expand_album_toggle: &mut Option<(String, bool)>,
                         open_album_req: &mut Option<(Vec<String>, usize, String, String)>,
                         copy_image_req: &mut Option<String>,
                         save_image_req: &mut Option<String>,
                         save_album_req: &mut Option<Vec<String>>,
                         open_doc_req: &mut Option<(String, String, String)>,
                         call_again_req: &mut Option<(String, String, bool)>,
                         quote: &mut Option<String>| {
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ui.set_max_width(inner_max_w);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                // Surface delivery problems before tall media can push the footer off screen.
                                let alert_first = matches!(
                                    last_in_run.delivery_status.as_str(),
                                    "failed" | "uncertain" | "blocked"
                                ) && !m.media_urls.is_empty();
                                if alert_first {
                                    ui.label(RichText::new(status).small().color(pal.danger_text))
                                        .on_hover_text(&safe_delivery_err);
                                }
                                if !clustered_with_prev && !is_bare_sticker {
                                    if !is_out
                                        && conv.peer_kind == "GROUP"
                                        && !display_sender.is_empty()
                                    {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            ui.label(
                                                RichText::new(truncate_chars(display_sender, 26))
                                                    .color(sender_accent)
                                                    .strong()
                                                    .size(11.0),
                                            );
                                            if show_pin {
                                                ui.label(
                                                    RichText::new("📌 Đã ghim")
                                                        .color(pal.warning)
                                                        .size(10.0),
                                                );
                                            }
                                        });
                                    } else if is_out && m.sender_origin == "AI" {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            ui.label(RichText::new("AI").color(meta).size(10.5));
                                            if show_pin {
                                                ui.label(
                                                    RichText::new("📌 Đã ghim")
                                                        .color(pal.warning)
                                                        .size(10.0),
                                                );
                                            }
                                        });
                                    } else if show_pin {
                                        ui.label(
                                            RichText::new("📌 Đã ghim")
                                                .color(pal.warning)
                                                .size(10.0),
                                        );
                                    }
                                } else if show_pin && !is_bare_sticker {
                                    ui.label(
                                        RichText::new("📌 Đã ghim")
                                            .color(pal.warning)
                                            .size(10.0),
                                    );
                                }
                                if let Some(reference) = m.reply_to.as_ref().filter(|_| !m.is_recalled) {
                                    let preview =
                                        resolve_desk_quote_preview(active_messages, reference);
                                    let can_jump = !preview.preview_only
                                        && (preview.target_msg_id.is_some()
                                            || (preview.target_ref.is_some()
                                                && can_load_older_for_quote));
                                    let quote_resp = egui::Frame::NONE
                                        .fill(pal.soft_tint(pal.primary))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.soft_stroke(pal.primary),
                                        ))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(7, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if let Some(ref thumb_url) = preview.thumbnail_url {
                                                    let _ = desk_picture_with_menu(
                                                        ui,
                                                        thumb_url,
                                                        30.0,
                                                        false,
                                                        images,
                                                        handle,
                                                        media_gen,
                                                    );
                                                }
                                                if preview.sender_name.is_empty() {
                                                    let lbl = egui::Label::new(
                                                        RichText::new(format!(
                                                            "Trả lời · {}",
                                                            truncate_chars(&preview.snippet, 84)
                                                        ))
                                                        .italics()
                                                        .small()
                                                        .color(if can_jump {
                                                            pal.primary_hover
                                                        } else {
                                                            meta
                                                        }),
                                                    );
                                                    if can_jump {
                                                        ui.add(lbl.sense(Sense::click()))
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text("Bấm để nhảy tới tin gốc")
                                                    } else if preview.preview_only {
                                                        ui.add(lbl).on_hover_text(
                                                            "Bản xem trước tin gốc (chỉ xem)",
                                                        )
                                                    } else {
                                                        ui.add(lbl)
                                                    }
                                                } else {
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 1.0;
                                                        let l1 = egui::Label::new(
                                                            RichText::new(format!(
                                                                "Trả lời · {}",
                                                                truncate_chars(
                                                                    &preview.sender_name,
                                                                    30
                                                                )
                                                            ))
                                                            .strong()
                                                            .size(10.5)
                                                            .color(if can_jump {
                                                                pal.primary_hover
                                                            } else {
                                                                meta
                                                            }),
                                                        );
                                                        let l2 = egui::Label::new(
                                                            RichText::new(truncate_chars(
                                                                &preview.snippet,
                                                                84,
                                                            ))
                                                            .italics()
                                                            .small()
                                                            .color(meta),
                                                        );
                                                        if can_jump {
                                                            let r1 = ui
                                                                .add(l1.sense(Sense::click()))
                                                                .on_hover_cursor(
                                                                    egui::CursorIcon::PointingHand,
                                                                )
                                                                .on_hover_text(
                                                                    "Bấm để nhảy tới tin gốc",
                                                                );
                                                            let r2 = ui
                                                                .add(l2.sense(Sense::click()))
                                                                .on_hover_cursor(
                                                                    egui::CursorIcon::PointingHand,
                                                                )
                                                                .on_hover_text(
                                                                    "Bấm để nhảy tới tin gốc",
                                                                );
                                                            r1.union(r2)
                                                        } else if preview.preview_only {
                                                            let r1 = ui.add(l1).on_hover_text(
                                                                "Bản xem trước tin gốc (chỉ xem)",
                                                            );
                                                            let r2 = ui.add(l2).on_hover_text(
                                                                "Bản xem trước tin gốc (chỉ xem)",
                                                            );
                                                            r1.union(r2)
                                                        } else {
                                                            let r1 = ui.add(l1);
                                                            let r2 = ui.add(l2);
                                                            r1.union(r2)
                                                        }
                                                    })
                                                    .inner
                                                }
                                            })
                                            .inner
                                        })
                                        .inner;
                                    if can_jump && quote_resp.clicked() {
                                        *quote_jump_req = Some((
                                            preview.target_msg_id,
                                            preview.target_ref,
                                            m.id.clone(),
                                        ));
                                    }
                                }
                                if m.is_recalled {
                                    ui.label(
                                        RichText::new("Tin nhắn đã được thu hồi")
                                            .italics()
                                            .color(meta)
                                            .size(12.0),
                                    );
                                } else if let Some(ref card) = call_card {
                                    let call_w = inner_max_w.min(256.0);
                                    let action_mode = match zalo_call_check.as_ref() {
                                        Some(Ok(_)) => messages::CallCardActionMode::Enabled,
                                        Some(Err(reason)) => {
                                            messages::CallCardActionMode::Disabled(
                                                reason.vietnamese_message(),
                                            )
                                        }
                                        None => messages::CallCardActionMode::Disabled(
                                            "Kênh này chưa hỗ trợ gọi trực tiếp từ Desk.",
                                        ),
                                    };
                                    if let Some(messages::BubbleAction::CallAgain { is_video }) =
                                        messages::render_call_card_widget_with_action(
                                            ui,
                                            card,
                                            pal,
                                            call_w,
                                            action_mode,
                                        )
                                    {
                                        if let Some(Ok(target)) = zalo_call_check.as_ref() {
                                            *call_again_req = Some((
                                                target.partner_id.clone(),
                                                target.partner_name.clone(),
                                                is_video,
                                            ));
                                        }
                                    }
                                } else if !album_urls.is_empty() {
                                    let expanded = expanded_albums.contains(&m.id);
                                    let total = album_urls.len();
                                    let grid_w = album_grid_width(total, inner_max_w);
                                    let (shown, hidden) = visible_tiles(total, expanded);
                                    let collapsible = collapse_limit(total).is_some();
                                    ui.horizontal(|ui| {
                                        ui.set_width(grid_w);
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let (icon_r, _) = ui.allocate_exact_size(
                                            Vec2::splat(13.0),
                                            Sense::hover(),
                                        );
                                        draw_lucide_icon(
                                            ui.painter(),
                                            icon_r.center(),
                                            lucide::IMAGE,
                                            13.0,
                                            meta,
                                        );
                                        ui.label(
                                            RichText::new(format!("{total} ảnh"))
                                                .color(meta)
                                                .strong()
                                                .size(11.5),
                                        );
                                        if allow_member_avatar && grid_w >= 180.0 {
                                            let ready = album_urls.iter().all(|url| matches!(
                                                images.get(url), Some(DeskImage::Ready(img)) if !img.raw_bytes.is_empty()
                                            ));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui.add_enabled(ready, egui::Button::new("↓ Tải tất cả").small())
                                                    .on_disabled_hover_text("Mở rộng và đợi tải đủ ảnh trong album")
                                                    .clicked()
                                                {
                                                    *save_album_req = Some(album_urls.clone());
                                                }
                                            });
                                        } else if expanded && collapsible {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("Thu gọn")
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .clicked()
                                                    {
                                                        *expand_album_toggle =
                                                            Some((m.id.clone(), false));
                                                    }
                                                },
                                            );
                                        }
                                    });
                                    let old_spacing = ui.spacing().item_spacing;
                                    ui.spacing_mut().item_spacing = Vec2::splat(ALBUM_GAP);
                                    let mut next_idx = 0usize;
                                    let rows = album_row_plan(shown, album_columns(total));
                                    for cols in rows {
                                        let h = row_height(cols, grid_w);
                                        let widths = row_tile_widths(cols, grid_w);
                                        ui.horizontal(|ui| {
                                            for w in widths {
                                                if let Some(url) = album_urls.get(next_idx) {
                                                    let overflow = (next_idx + 1 == shown
                                                        && hidden > 0)
                                                        .then_some(hidden);
                                                    let tile_idx = next_idx;
                                                    let size =
                                                        Vec2::new(w.max(24.0), h.max(24.0));
                                                    let mut tile_ctx = DeskAlbumTileCtx {
                                                        rect: None,
                                                        images,
                                                        handle,
                                                        media_gen,
                                                        pal,
                                                    };
                                                    match render_desk_album_tile(
                                                        ui,
                                                        url,
                                                        size,
                                                        overflow,
                                                        &mut tile_ctx,
                                                    ) {
                                                        DeskAlbumTileAction::Expand => {
                                                            *expand_album_toggle =
                                                                Some((m.id.clone(), true));
                                                        }
                                                        DeskAlbumTileAction::Open => {
                                                            *open_album_req = Some((
                                                                album_urls.clone(),
                                                                tile_idx,
                                                                m.sender_name.clone(),
                                                                m.created_at_vn.clone(),
                                                            ));
                                                        }
                                                        DeskAlbumTileAction::Copy => {
                                                            *copy_image_req = Some(url.clone());
                                                        }
                                                        DeskAlbumTileAction::Save => {
                                                            *save_image_req = Some(url.clone());
                                                        }
                                                        DeskAlbumTileAction::None => {}
                                                    }
                                                    if run_slice.len() > 1 && overflow.is_none() {
                                                        if let Some(rect) = tile_ctx.rect {
                                                            if let Some(item) = tile_owners.get(tile_idx) {
                                                                actions(ui, rect, item, true);
                                                            }
                                                        }
                                                    }
                                                }
                                                next_idx += 1;
                                            }
                                        });
                                    }
                                    ui.spacing_mut().item_spacing = old_spacing;
                                    if expanded && collapsible {
                                        ui.vertical_centered(|ui| {
                                            if ui
                                                .small_button(format!(
                                                    "{} Thu gọn",
                                                    lucide::CHEVRON_UP
                                                ))
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                *expand_album_toggle = Some((m.id.clone(), false));
                                            }
                                        });
                                    }
                                    if let Some(cap) = run_slice
                                        .iter()
                                        .map(desk_photo_caption)
                                        .find(|s| !s.is_empty())
                                    {
                                        ui.add_space(3.0);
                                        let display_cap = normalize_emoji_display_spacing(cap);
                                        messages::render_chat_markdown_block_opts(
                                            ui,
                                            &display_cap,
                                            fg,
                                            pal,
                                            true,
                                            conv.channel_type == "ZALO",
                                        );
                                    }
                                } else {
                                    let resolved_urls = m.resolved_media_urls();
                                    for status in m.attachments.iter().filter(|a| a.kind == "MEDIA_STATUS") {
                                        ui.label(egui::RichText::new(&status.title).small().color(pal.warning));
                                    }
                                    let kind_upper = m.content_kind.trim().to_ascii_uppercase();
                                    let is_voice_msg = matches!(
                                        kind_upper.as_str(),
                                        "AUDIO" | "VOICE" | "VOICE_NOTE"
                                    ) || m.attachments.iter().any(|a| {
                                        let ak = a.kind.trim().to_ascii_uppercase();
                                        matches!(ak.as_str(), "AUDIO" | "VOICE" | "VOICE_NOTE")
                                            || a.mime_type
                                                .trim()
                                                .to_ascii_lowercase()
                                                .starts_with("audio/")
                                    });
                                    let text = if resolved_urls.is_empty() && !is_voice_msg && m.caption_text.is_empty() {
                                        &m.content_text
                                    } else if matches!(m.content_kind.as_str(), "IMAGE" | "IMAGE_LIST" | "PHOTO")
                                        && !m.resolved_image_urls().is_empty()
                                    {
                                        desk_photo_caption(m)
                                    } else {
                                        &m.caption_text
                                    };
                                    if !text.trim().is_empty() {
                                        let display_text = normalize_emoji_display_spacing(text);
                                        render_desk_message_text_with_mentions(
                                            ui,
                                            &display_text,
                                            &m.mentions,
                                            fg,
                                            pal,
                                            conv.channel_type == "ZALO",
                                        );
                                    }
                                    let single_edge = if let Some(slot) = m.media_metadata.as_ref()
                                        .and_then(|mm| mm.album_layout.as_ref())
                                        .filter(|slot| slot.total > 1 && slot.index < slot.total
                                            && kind_upper == "IMAGE" && resolved_urls.len() == 1)
                                    {
                                        ui.small(format!("Ảnh {} / {}", slot.index + 1, slot.total));
                                        176.0
                                    } else { 280.0 };
                                    if kind_upper == "VIDEO" {
                                        let thumb_url = m
                                            .media_metadata
                                            .as_ref()
                                            .map(|mm| mm.thumbnail_url.trim())
                                            .filter(|u| !u.is_empty())
                                            .or_else(|| {
                                                m.attachments
                                                    .iter()
                                                    .map(|a| a.thumb_url.trim())
                                                    .find(|u| !u.is_empty())
                                            })
                                            .or_else(|| {
                                                resolved_urls
                                                    .iter()
                                                    .find(|u| is_video_thumbnail_url(u))
                                                    .map(String::as_str)
                                            });
                                        let video_link = resolved_urls
                                            .iter()
                                            .find(|u| {
                                                !is_video_thumbnail_url(u)
                                                    && is_safe_https_external_url(u)
                                            })
                                            .map(String::as_str)
                                            .or_else(|| {
                                                thumb_url.filter(|u| is_safe_https_external_url(u))
                                            });
                                        if let Some(t_url) = thumb_url {
                                            match render_desk_video_thumb(
                                                ui,
                                                t_url,
                                                inner_max_w.min(280.0),
                                                images,
                                                handle,
                                                media_gen,
                                                pal,
                                            ) {
                                                DeskPictureAction::Open { url: u } => {
                                                    *open_album_req = Some((
                                                        vec![u],
                                                        0,
                                                        m.sender_name.clone(),
                                                        m.created_at_vn.clone(),
                                                    ));
                                                }
                                                DeskPictureAction::Copy { url: u } => {
                                                    *copy_image_req = Some(u);
                                                }
                                                DeskPictureAction::Save { url: u } => {
                                                    *save_image_req = Some(u);
                                                }
                                                DeskPictureAction::None => {}
                                            }
                                        }
                                        let duration_hint = m
                                            .media_metadata
                                            .as_ref()
                                            .and_then(|mm| mm.duration_seconds)
                                            .map(format_desk_duration_short);
                                        if let Some(v_url) = video_link {
                                            let lbl = match duration_hint {
                                                Some(d) => format!("▶ Mở video ({d})"),
                                                None => "▶ Mở video".to_string(),
                                            };
                                            ui.hyperlink_to(lbl, v_url);
                                        } else if thumb_url.is_none() {
                                            let lbl = match duration_hint {
                                                Some(d) => format!("🎬 Video ({d})"),
                                                None => "🎬 Video".to_string(),
                                            };
                                            ui.label(RichText::new(lbl).color(meta).size(11.5));
                                        }
                                    } else if is_voice_msg {
                                        let voice_url = m
                                            .attachments
                                            .iter()
                                            .map(|a| a.preferred_fetch_url())
                                            .find(|u| !u.is_empty())
                                            .or_else(|| {
                                                resolved_urls.first().map(String::as_str)
                                            });
                                        let dur_secs = m
                                            .media_metadata
                                            .as_ref()
                                            .and_then(|mm| mm.duration_seconds);
                                        let size_bytes = m
                                            .media_metadata
                                            .as_ref()
                                            .and_then(|mm| mm.size_bytes)
                                            .or_else(|| {
                                                m.attachments
                                                    .first()
                                                    .map(|a| a.size_bytes)
                                                    .filter(|&s| s > 0)
                                            });
                                        render_desk_voice_card(
                                            ui,
                                            dur_secs,
                                            size_bytes,
                                            voice_url,
                                            inner_max_w.min(260.0),
                                            pal,
                                        );
                                    } else if !m.attachments.is_empty() {
                                        for att in &m.attachments {
                                            let url = att.preferred_fetch_url();
                                            if url.is_empty() {
                                                continue;
                                            }
                                            if att.is_file() || m.content_kind == "FILE" {
                                                let (fname, ext) = resolve_desk_file_name(m, url);
                                                let size_hint = format_attachment_size(att.size_bytes);
                                                let display_name = if size_hint.is_empty() {
                                                    fname.clone()
                                                } else {
                                                    format!("{fname} · {size_hint}")
                                                };
                                                if render_desk_file_card(
                                                    ui,
                                                    &display_name,
                                                    &ext,
                                                    url,
                                                    max_bubble_w,
                                                    pal,
                                                ) {
                                                    *open_doc_req =
                                                        Some((url.to_string(), fname, ext));
                                                }
                                            } else if att.is_image()
                                                || matches!(
                                                    m.content_kind.as_str(),
                                                    "IMAGE" | "IMAGE_LIST" | "STICKER" | "PHOTO"
                                                )
                                            {
                                                let pic_is_sticker = is_sticker_message(m);
                                                let pic_edge = if pic_is_sticker {
                                                    132.0
                                                } else {
                                                    inner_max_w.min(single_edge)
                                                };
                                                let thumb_url = att.preferred_thumb_url();
                                                match desk_picture_with_menu(
                                                    ui,
                                                    thumb_url,
                                                    pic_edge,
                                                    pic_is_sticker,
                                                    images,
                                                    handle,
                                                    media_gen,
                                                ) {
                                                    DeskPictureAction::Open { .. } => {
                                                        *open_album_req = Some((
                                                            vec![url.to_string()],
                                                            0,
                                                            m.sender_name.clone(),
                                                            m.created_at_vn.clone(),
                                                        ));
                                                    }
                                                    DeskPictureAction::Copy { url: u } => {
                                                        *copy_image_req = Some(u);
                                                    }
                                                    DeskPictureAction::Save { url: u } => {
                                                        *save_image_req = Some(u);
                                                    }
                                                    DeskPictureAction::None => {}
                                                }
                                            } else if is_safe_https_external_url(url) {
                                                let label = match m.content_kind.as_str() {
                                                    "VIDEO" => "Mở video",
                                                    "AUDIO" => "Nghe âm thanh",
                                                    "LOCATION" => "Xem vị trí",
                                                    "LINK" => "Mở liên kết",
                                                    _ => "Xem bản gốc",
                                                };
                                                ui.hyperlink_to(label, url);
                                            }
                                        }
                                    } else if !resolved_urls.is_empty() {
                                        for url in &resolved_urls {
                                            if m.content_kind == "FILE" {
                                                let (fname, ext) = resolve_desk_file_name(m, url);
                                                if render_desk_file_card(
                                                    ui,
                                                    &fname,
                                                    &ext,
                                                    url,
                                                    max_bubble_w,
                                                    pal,
                                                ) {
                                                    *open_doc_req =
                                                        Some((url.clone(), fname, ext));
                                                }
                                            } else if matches!(
                                                m.content_kind.as_str(),
                                                "IMAGE" | "IMAGE_LIST" | "STICKER" | "PHOTO"
                                            ) {
                                                let pic_is_sticker = is_sticker_message(m);
                                                let pic_edge = if pic_is_sticker {
                                                    132.0
                                                } else {
                                                    inner_max_w.min(single_edge)
                                                };
                                                match desk_picture_with_menu(
                                                    ui,
                                                    url,
                                                    pic_edge,
                                                    pic_is_sticker,
                                                    images,
                                                    handle,
                                                    media_gen,
                                                ) {
                                                    DeskPictureAction::Open { url: u } => {
                                                        *open_album_req = Some((
                                                            vec![u],
                                                            0,
                                                            m.sender_name.clone(),
                                                            m.created_at_vn.clone(),
                                                        ));
                                                    }
                                                    DeskPictureAction::Copy { url: u } => {
                                                        *copy_image_req = Some(u);
                                                    }
                                                    DeskPictureAction::Save { url: u } => {
                                                        *save_image_req = Some(u);
                                                    }
                                                    DeskPictureAction::None => {}
                                                }
                                            } else if is_safe_https_external_url(url) {
                                                let label = match m.content_kind.as_str() {
                                                    "VIDEO" => "Mở video",
                                                    "AUDIO" => "Nghe âm thanh",
                                                    "LOCATION" => "Xem vị trí",
                                                    "LINK" => "Mở liên kết",
                                                    _ => "Xem bản gốc",
                                                };
                                                ui.hyperlink_to(label, url);
                                            }
                                        }
                                    } else if text.trim().is_empty() {
                                        let fallback_lbl = match kind_upper.as_str() {
                                            "STICKER" => Some("[Sticker]"),
                                            "IMAGE" | "PHOTO" | "IMAGE_LIST" => Some("[Hình ảnh]"),
                                            "FILE" => Some("[Tệp đính kèm]"),
                                            _ => None,
                                        };
                                        if let Some(lbl) = fallback_lbl {
                                            ui.label(RichText::new(lbl).italics().color(meta).size(11.5));
                                        }
                                    }
                                }
                                if run_slice.iter().any(|item| !item.is_recalled && !item.reactions.is_empty()) {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                                        let reactions = run_slice.iter().enumerate()
                                            .filter(|(_, item)| !item.is_recalled)
                                            .flat_map(|(index, item)| item.reactions.iter().take(8).map(move |r| (index, r)));
                                        for (index, r) in reactions {
                                            let icon = r.icon.trim();
                                            if icon.is_empty() {
                                                continue;
                                            }
                                            let cnt = r.count.max(r.sender_ids.len()).max(1);
                                            let label = match icon.trim_end_matches('️') {
                                                "👍" => "Thích",
                                                "❤" => "Yêu thích",
                                                "😂" | "😆" => "Haha",
                                                "😮" => "Ngạc nhiên",
                                                "😢" | "😭" => "Buồn",
                                                "😡" => "Phẫn nộ",
                                                _ => "Cảm xúc",
                                            };
                                            let chip_txt = if run_slice.len() > 1 {
                                                format!("Ảnh {} · {icon} {label} {cnt}", index + 1)
                                            } else {
                                                format!("{icon} {label} {cnt}")
                                            };
                                            let chip_resp = egui::Frame::NONE
                                                .fill(pal.bg_elevated.gamma_multiply(0.92))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    pal.border.gamma_multiply(0.75),
                                                ))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::symmetric(6, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(chip_txt)
                                                            .color(pal.text_primary)
                                                            .size(11.0),
                                                    )
                                                })
                                                .inner;
                                            if !r.sender_name.trim().is_empty() {
                                                chip_resp.on_hover_text(r.sender_name.trim());
                                            }
                                        }
                                    });
                                }
                                if !is_bare_sticker
                                    && (show_ts
                                        || m.is_edited
                                        || !status.is_empty()
                                        || show_quote_btn)
                                {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                        if show_ts {
                                            ui.label(
                                                RichText::new(&last_in_run.created_at_vn)
                                                    .color(meta)
                                                    .size(10.5),
                                            );
                                        }
                                        if m.is_edited && !m.is_recalled {
                                            ui.label(
                                                RichText::new("(đã chỉnh sửa)")
                                                    .italics()
                                                    .color(meta)
                                                    .size(10.0),
                                            );
                                        }
                                        if !status.is_empty() && !alert_first {
                                            ui.label(RichText::new(status).small().color(
                                                if matches!(
                                                    last_in_run.delivery_status.as_str(),
                                                    "failed" | "uncertain" | "blocked"
                                                ) || !safe_delivery_err.is_empty()
                                                {
                                                    pal.danger_text
                                                } else {
                                                    meta
                                                },
                                            ))
                                            .on_hover_text(&safe_delivery_err);
                                        }
                                        if show_quote_btn && ui.small_button("Trả lời").clicked() {
                                            *quote = Some(m.id.clone());
                                        }
                                    });
                                }
                                if !safe_delivery_err.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&safe_delivery_err)
                                                .small()
                                                .color(pal.danger_text),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        };

                    let row_anchor_hit = older_anchor_id
                        .as_deref()
                        .is_some_and(|aid| run_slice.iter().any(|item| item.id == aid));
                    let bubble_response = if is_out {
                        let width_cache_id = ui.make_persistent_id((
                            "desk_out_bubble_w",
                            &conv.id,
                            &m.id,
                            run_len,
                            last_in_run.delivery_status.as_str(),
                            last_in_run.delivery_error.len(),
                            m.content_text.len(),
                        ));
                        let cached_w = ui.ctx().data(|d| d.get_temp::<f32>(width_cache_id));
                        let estimated_w = cached_w
                            .unwrap_or(max_bubble_w)
                            .clamp(48.0_f32.min(max_bubble_w), max_bubble_w);
                        let left_pad = (avail_w - estimated_w - 10.0).max(0.0);
                        let resp = ui
                            .horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                if left_pad > 0.0 {
                                    ui.add_space(left_pad);
                                }
                                egui::Frame::NONE
                                    .fill(bg)
                                    .stroke(stroke)
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(inner_margin)
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing =
                                            ui.ctx().global_style().spacing.item_spacing;
                                        render_bubble_contents(
                                            ui,
                                            &mut self.images,
                                            &self.expanded_albums,
                                            &self.safety.active_messages,
                                            self.handle.as_ref(),
                                            &self.media_gen,
                                            &mut quote_jump_req,
                                            &mut expand_album_toggle,
                                            &mut open_album_req,
                                            &mut copy_image_req,
                                            &mut save_image_req,
                                            &mut save_album_req,
                                            &mut open_doc_req,
                                            &mut call_again_req,
                                            &mut quote,
                                        );
                                    })
                                    .response
                            })
                            .inner;
                        let actual_w = resp
                            .rect
                            .width()
                            .clamp(48.0_f32.min(max_bubble_w), max_bubble_w);
                        if cached_w.is_none_or(|prev| (prev - actual_w).abs() > 1.0) {
                            ui.ctx().data_mut(|d| d.insert_temp(width_cache_id, actual_w));
                            ui.ctx().request_repaint();
                        }
                        resp
                    } else {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if !clustered_with_prev {
                                let member_avatar = crate::citilap_bridge::member_avatar_for_push(
                                    is_group_thread && allow_member_avatar && !m.is_recalled,
                                    Some(&m.sender_id), Some(&m.sender_avatar_url),
                                );
                                let av_url = if is_group_thread {
                                    member_avatar.as_deref().unwrap_or_default()
                                } else {
                                    conv.avatar_url.as_str()
                                };
                                let mut avatar_ctx = DeskAvatarCtx {
                                    avatars: &mut self.avatars,
                                    loading_avatars: &mut self.loading_avatars,
                                    handle: self.handle.as_ref(),
                                    avatar_gen: &self.avatar_gen,
                                };
                                paint_avatar_circle(
                                    ui,
                                    av_url,
                                    display_sender,
                                    sender_accent,
                                    28.0,
                                    &mut avatar_ctx,
                                );
                            } else {
                                let _ = ui.allocate_exact_size(Vec2::new(28.0, 1.0), Sense::hover());
                            }
                            egui::Frame::NONE
                                .fill(bg)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(inner_margin)
                                .show(ui, |ui| {
                                    render_bubble_contents(
                                        ui,
                                        &mut self.images,
                                        &self.expanded_albums,
                                        &self.safety.active_messages,
                                        self.handle.as_ref(),
                                        &self.media_gen,
                                        &mut quote_jump_req,
                                        &mut expand_album_toggle,
                                        &mut open_album_req,
                                        &mut copy_image_req,
                                        &mut save_image_req,
                                        &mut save_album_req,
                                        &mut open_doc_req,
                                        &mut call_again_req,
                                        &mut quote,
                                    );
                                })
                                .response
                        })
                        .inner
                    };
                    if run_slice.len() == 1 {
                        actions(ui, bubble_response.rect, m, false);
                    }
                    if let Some((message, intent)) = action_req {
                        match intent {
                            MessageIntent::Reply => quote = Some(message),
                            MessageIntent::Copy | MessageIntent::Forward | MessageIntent::React(_) => chat_request = Some((message, intent)),
                            MessageIntent::Save if marks.get(&message) == Some(&intent) => { marks.remove(&message); }
                            _ => { marks.insert(message, intent); }
                        }
                    }
                    if visible_anchor_candidate.is_none()
                        && bubble_response.rect.bottom() >= ui.clip_rect().top()
                    {
                        visible_anchor_candidate = Some(m.id.clone());
                        visible_anchor_rel_top =
                            Some(bubble_response.rect.top() - ui.clip_rect().top());
                    }
                    if tracked_anchor_rel_top.is_none()
                        && tracked_anchor_id
                            .as_deref()
                            .is_some_and(|aid| run_slice.iter().any(|item| item.id == aid))
                    {
                        tracked_anchor_rel_top =
                            Some(bubble_response.rect.top() - ui.clip_rect().top());
                    }
                    if scroll_here {
                        bubble_response.scroll_to_me_animation(
                            Some(egui::Align::Center), egui::style::ScrollAnimation::none(),
                        );
                        scrolled_jump_target = true;
                    } else if row_anchor_hit {
                        bubble_response.scroll_to_me(Some(egui::Align::TOP));
                        scrolled_older_anchor = true;
                    }
                    ui.add_space(if clustered_with_next { 2.5 } else { 5.5 });
                }
                ui.add_space(6.0);
            },
        );

        let offset_y = chat_scroll_out.state.offset().y;
        let max_scroll_y =
            (chat_scroll_out.content_size.y - chat_scroll_out.inner_rect.height()).max(0.0);
        let prev_metrics = self
            .chat_prev_scroll_metrics
            .as_ref()
            .filter(|(cid, _, _)| cid == &conv.id)
            .map(|(_, prev_oy, prev_my)| (*prev_oy, *prev_my));
        let actually_at_bottom = max_scroll_y <= 8.0 || offset_y >= max_scroll_y - 48.0;
        let content_grew_without_user_scroll = prev_metrics.is_some_and(|(prev_oy, prev_my)| {
            max_scroll_y > prev_my + 1.0
                && (offset_y - prev_oy).abs() <= 4.0
                && user_scroll_delta_y.abs() <= 0.5
        });
        let async_growth_while_at_bottom =
            was_at_bottom && !force_snap && !actually_at_bottom && content_grew_without_user_scroll;
        if async_growth_while_at_bottom {
            self.pending_chat_scroll_offset = Some((conv.id.clone(), max_scroll_y));
            ui.ctx().request_repaint();
        }
        let now_at_bottom = force_snap || actually_at_bottom || async_growth_while_at_bottom;
        self.chat_at_bottom.insert(conv.id.clone(), now_at_bottom);
        if now_at_bottom {
            self.first_visible_msg_id = None;
            self.chat_scroll_anchor = None;
            self.unseen_while_scrolled_up.remove(&conv.id);
            let window_focused = ui.ctx().input(|i| i.focused);
            if self.safety.connected && self.safety.bootstrap_loaded {
                if let Some(req) = build_visible_read_request(
                    &conv,
                    &self.safety.active_messages,
                    window_focused,
                    now_at_bottom,
                ) {
                    let key = (conv.id.clone(), req.last_seen_message_id.clone());
                    if self.last_visible_mark_read_key.as_ref() != Some(&key) {
                        if let Some(h) = &self.handle {
                            self.last_visible_mark_read_key = Some(key);
                            let _ = h.cmd_tx.send(DeskCmd::MarkRead(req));
                        }
                    }
                }
            }
        } else {
            let content_changed_without_user_scroll =
                prev_metrics.is_some_and(|(prev_oy, prev_my)| {
                    (max_scroll_y - prev_my).abs() > 0.5
                        && (offset_y - prev_oy).abs() <= 4.0
                        && user_scroll_delta_y.abs() <= 0.5
                });
            let mut compensated_anchor = false;
            if !scrolled_jump_target
                && !scrolled_older_anchor
                && content_changed_without_user_scroll
            {
                if let (Some((prev_cid, prev_mid, prev_rel)), Some(cur_rel)) =
                    (self.chat_scroll_anchor.clone(), tracked_anchor_rel_top)
                {
                    if prev_cid == conv.id
                        && tracked_anchor_id.as_deref() == Some(prev_mid.as_str())
                    {
                        let drift = cur_rel - prev_rel;
                        if drift.abs() > 0.5 {
                            self.pending_chat_scroll_offset =
                                Some((conv.id.clone(), (offset_y + drift).clamp(0.0, max_scroll_y)));
                            ui.ctx().request_repaint();
                            compensated_anchor = true;
                        }
                    }
                }
            }
            if !compensated_anchor {
                if let (Some((tid, _, pending)), Some(cur_rel)) =
                    (&active_jump_target, tracked_anchor_rel_top)
                {
                    if !pending {
                        self.chat_scroll_anchor = Some((conv.id.clone(), tid.clone(), cur_rel));
                    }
                } else if let (Some(anchor_mid), Some(rel_top)) =
                    (visible_anchor_candidate.as_ref(), visible_anchor_rel_top)
                {
                    self.chat_scroll_anchor =
                        Some((conv.id.clone(), anchor_mid.clone(), rel_top));
                }
            }
            if let Some(anchor_mid) = visible_anchor_candidate {
                self.first_visible_msg_id = Some((conv.id.clone(), anchor_mid));
            }
        }
        self.chat_prev_scroll_metrics = Some((conv.id.clone(), offset_y, max_scroll_y));

        let unseen_cnt = self
            .unseen_while_scrolled_up
            .get(&conv.id)
            .copied()
            .unwrap_or(0);
        let return_origin = self
            .quote_jump_return
            .as_ref()
            .filter(|(cid, _)| cid == &conv.id)
            .map(|(_, mid)| mid.clone());
        if (!now_at_bottom && max_scroll_y > 8.0) || return_origin.is_some() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if let Some(origin_id) = return_origin {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("↩ Quay lại vị trí cũ")
                                    .color(pal.text_primary)
                                    .strong()
                                    .size(11.0),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(12)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.quote_jump = Some(DeskQuoteJump {
                            conv_id: conv.id.clone(),
                            target_msg_id: Some(origin_id),
                            target_ref: None,
                            highlight_until_secs: now_secs + 1.8,
                            scroll_pending: true,
                            pages_loaded: 0,
                        });
                        self.quote_jump_return = None;
                        ui.ctx().request_repaint();
                    }
                }
                if !now_at_bottom && max_scroll_y > 8.0 {
                    let lbl = if unseen_cnt > 0 {
                        format!("↓ {unseen_cnt} tin nhắn mới")
                    } else {
                        "↓ Tin nhắn mới nhất".to_string()
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lbl).color(pal.primary_fg).strong().size(11.0),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(12)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.quote_jump = None;
                        self.older_scroll_anchor = None;
                        self.chat_scroll_anchor = None;
                        self.snap_chat_bottom_conv = Some(conv.id.clone());
                        self.snap_chat_bottom_frames = 2;
                        self.pending_chat_scroll_offset = Some((conv.id.clone(), max_scroll_y));
                        self.chat_at_bottom.insert(conv.id.clone(), true);
                        self.unseen_while_scrolled_up.remove(&conv.id);
                        self.quote_jump_return = None;
                        ui.ctx().request_repaint();
                    }
                }
            });
        }

        if force_snap && !self.safety.active_messages.is_empty() {
            if actually_at_bottom {
                self.snap_chat_bottom_conv = None;
                self.snap_chat_bottom_frames = 0;
            } else if self.snap_chat_bottom_frames > 0 {
                self.snap_chat_bottom_frames -= 1;
                self.pending_chat_scroll_offset = Some((conv.id.clone(), max_scroll_y));
                ui.ctx().request_repaint();
            } else {
                self.snap_chat_bottom_conv = None;
            }
        }
        if scrolled_older_anchor {
            self.older_scroll_anchor = None;
        }

        if scrolled_jump_target {
            if let Some(j) = self.quote_jump.as_mut() {
                j.scroll_pending = false;
            }
        }
        if let Some((target_msg_id, target_ref, origin_msg_id)) = quote_jump_req {
            let need_older_page = target_msg_id.is_none()
                && target_ref.is_some()
                && can_load_older_for_quote;
            self.quote_jump = Some(DeskQuoteJump {
                conv_id: conv.id.clone(),
                target_msg_id,
                target_ref,
                highlight_until_secs: now_secs + 1.8,
                scroll_pending: true,
                pages_loaded: if need_older_page { 1 } else { 0 },
            });
            self.quote_jump_return = Some((conv.id.clone(), origin_msg_id));
            if need_older_page && !self.safety.loading_older_messages {
                self.dispatch_load_older_messages();
            }
            ui.ctx().request_repaint();
        }
        if let Some((mid, expand)) = expand_album_toggle {
            if expand {
                self.expanded_albums.insert(mid);
            } else {
                self.expanded_albums.remove(&mid);
            }
        }
        if let Some((urls, idx, sender, ts)) = open_album_req {
            self.image_viewer = DeskImageViewerState::open(urls, idx, sender, ts);
        }
        if let Some(url) = copy_image_req {
            self.trigger_copy_image(ui.ctx(), &url);
        }
        if let Some(urls) = save_album_req {
            self.save_ready_album(ui.ctx(), &urls);
        }
        if let Some(url) = save_image_req {
            self.trigger_save_image(ui.ctx(), &url);
        }
        if let Some((url, fname, ext)) = open_doc_req {
            self.open_document_preview(url, fname, ext);
        }
        if let Some((partner_id, partner_name, is_video)) = call_again_req {
            self.pending_zalo_actions
                .push(DeskNativeZaloAction::StartCall {
                    partner_id,
                    partner_name,
                    is_video,
                });
        }
        if let Some((mid, intent)) = chat_request {
            let mut rows = self.safety.active_messages.iter().filter(|m| m.id == mid);
            if let Some(m) = rows.next().filter(|m| !m.is_recalled && rows.next().is_none()) {
                let d = ChatDialog {intent, cid:conv.id.clone(), account:conv.account_id.clone(), mid:mid.clone(),
                    source:m.content_text.clone(), target:String::new(), preview:None, busy:false};
                if intent == MessageIntent::Copy {
                    if self.chat_dialog.is_none() && self.submit_chat_action(ChatAction::Copy {cid:conv.id.clone(), mid}) {
                        self.chat_dialog = Some(ChatDialog {busy:true, ..d});
                    }
                } else if let MessageIntent::React(icon) = intent {
                    if let (Some(handoff), Some(context)) = (conv.handoff_version, conv.context_version) {
                        let previous = m.reaction_action.as_ref().map(|r| r.task_id.clone()).unwrap_or_default();
                        if self.submit_chat_action(ChatAction::Reaction {cid:conv.id.clone(), mid, icon:icon.into(),
                                previous, handoff, context}) {
                            self.chat_dialog = Some(ChatDialog {busy:true, ..d});
                        }
                    }
                } else { self.chat_dialog = Some(d); }
            }
        }
        if let Some(id) = quote {
            if let Err(reason) = self.safety.set_draft_reply_to(&conv.id, &id) {
                self.set_error(reason.vietnamese_message().to_string());
            }
        }
        if load_older_clicked {
            self.dispatch_load_older_messages();
        }

        ui.add_space(6.0);

        let is_sending = self.safety.is_sending(&conv.id) || self.uploads.contains_key(&conv.id);
        if is_sending {
            self.emoji_popover_open = false;
            self.attach_menu_open = false;
        }
        let mut send_requested = false;
        let mut emoji_anchor = Rect::NOTHING;
        let mut attach_anchor = Rect::NOTHING;

        let mut private_requested = false;
        let bridge_url_safe = validate_bridge_base_url(&self.cfg.base_url).is_ok();
        let attach_check = self.safety.check_attach_media(&conv.id);
        let file_attach_check = self.safety.check_attach_file(&conv.id);
        let attach_block_reason = if !bridge_url_safe {
            Some(unsafe_bridge_url_vietnamese_error().to_string())
        } else {
            attach_check
                .as_ref()
                .err()
                .map(|r| r.vietnamese_message().to_string())
        };
        let attach = bridge_url_safe && attach_check.is_ok();
        let attach_any = bridge_url_safe && (attach_check.is_ok() || file_attach_check.is_ok());
        if attach_any {
            let paths: Vec<std::path::PathBuf> = ui.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            });
            if !paths.is_empty() {
                self.queue_picked_attachments(&conv.id, paths);
            }
        }
        let mut close_outside_filter_conv = false;
        if outside_account_filter || outside_channel_filter {
            let filter_scope_lbl = if outside_account_filter {
                let target_acc = self
                    .accounts
                    .iter()
                    .find(|a| a.id == self.account_filter)
                    .map(|a| a.name.as_str())
                    .unwrap_or(self.account_filter.as_str());
                format!("tài khoản {target_acc}")
            } else {
                format!("kênh {}", self.channel_filter)
            };
            let active_acc_lbl = if !conv.account_name.trim().is_empty() {
                conv.account_name.trim()
            } else if !conv.account_id.trim().is_empty() {
                conv.account_id.trim()
            } else {
                "không rõ tài khoản"
            };
            let recipient_lbl = if !conv.customer_name.trim().is_empty() {
                conv.customer_name.trim()
            } else {
                conv.id.as_str()
            };
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "⚠ Hội thoại đang mở ({recipient_lbl} · {active_acc_lbl}) nằm ngoài bộ lọc {filter_scope_lbl}. Kiểm tra nguồn/người nhận trước khi gửi."
                            ))
                            .color(pal.warning)
                            .strong()
                            .size(10.8),
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Đóng hội thoại")
                                        .color(pal.text_primary)
                                        .size(10.5),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            close_outside_filter_conv = true;
                        }
                    });
                });
            ui.add_space(4.0);
        }

        let media_snapshot = self.safety.draft(&conv.id).media_asset_ids;
        let local_pending_snapshot = self
            .pending_local_attachments
            .get(&conv.id)
            .cloned()
            .unwrap_or_default();
        let mut pick_action: Option<attachments::PickMode> = None;
        let mut measured_input_rect: Option<Rect> = None;
        let mut measured_action_rect: Option<Rect> = None;
        let mut measured_badge_rect: Option<Rect> = None;
        let composer_frame_resp = egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.85)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                if show_quick_tags {
                    egui::ScrollArea::horizontal()
                        .id_salt(("desk_quick_tags", &conv.id))
                        .max_height(30.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for preset in &self.preset_tags {
                                    let active = self.tags.iter().any(|t| t.key == preset.key);
                                    let color = parse_hex_color(&preset.color).unwrap_or(pal.primary_hover);
                                    let action = if active { "Gỡ" } else { "Gắn" };
                                    if filter_pill_button(ui, &truncate_chars(&preset.label, 20), active,
                                            color, pal, Some(color))
                                        .on_hover_text(format!("{action} nhãn hội thoại · {}", preset.label))
                                        .clicked()
                                    {
                                        if !self.toggle_preset_tag(&conv, preset, active) {
                                            self.set_error("Đã mất kết nối tới Bridge.".to_owned());
                                        }
                                        break;
                                    }
                                }
                            });
                        });
                }
                let inline_modes = compact_group && ui.available_width() >= 680.0;
                ui.horizontal(|ui| {
                    let img_btn = ui
                        .add_enabled(
                            attach && !is_sending,
                            egui::Button::new(format!("{} Ảnh", lucide::IMAGE))
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Chọn ảnh PNG/JPG/WebP, kéo thả hoặc dán bằng Ctrl+V");
                    let img_btn = if let Some(ref reason) = attach_block_reason {
                        img_btn.on_disabled_hover_text(reason.as_str())
                    } else {
                        img_btn
                    };
                    if img_btn.clicked() {
                        pick_action = Some(attachments::PickMode::Images);
                    }
                    let attach_btn = ui
                        .add_enabled(
                            !is_sending,
                            egui::Button::new(format!("{} Đính kèm", lucide::PAPERCLIP))
                                .fill(if self.attach_menu_open {
                                    pal.soft_tint(pal.primary)
                                } else {
                                    pal.bg_input
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if self.attach_menu_open {
                                        pal.primary
                                    } else {
                                        pal.border
                                    },
                                ))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Mở menu đính kèm ảnh / tệp / thư mục");
                    attach_anchor = attach_btn.rect;
                    if attach_btn.clicked() {
                        self.attach_menu_open = !self.attach_menu_open;
                        if self.attach_menu_open {
                            self.emoji_popover_open = false;
                        }
                    }
                    let emoji_btn = ui
                        .add_enabled(
                            !is_sending,
                            egui::Button::new("😊")
                                .fill(if self.emoji_popover_open {
                                    pal.soft_tint(pal.primary)
                                } else {
                                    pal.bg_input
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if self.emoji_popover_open {
                                        pal.primary
                                    } else {
                                        pal.border
                                    },
                                ))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Chèn biểu tượng cảm xúc");
                    emoji_anchor = emoji_btn.rect;
                    if emoji_btn.clicked() {
                        self.emoji_popover_open = !self.emoji_popover_open;
                        if self.emoji_popover_open {
                            self.attach_menu_open = false;
                        }
                    }
                    if inline_modes {
                        self.render_composer_modes(ui, pal, &conv.id);
                    }
                    let current = self.safety.draft(&conv.id);
                    let shortcut = current.text.trim().strip_prefix('/');
                    egui::ScrollArea::horizontal().id_salt("desk_shortcuts").max_height(24.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some((_, query)) = emoji_suggest::extract_active_emoji_query(&current.text) {
                                for emoji in emoji_suggest::filter_emoji_shortcodes(query).into_iter().take(12) {
                                    if ui.add_enabled(!is_sending, egui::Button::new(&emoji.glyph)).on_hover_text(&emoji.shortcode).clicked() {
                                        if let Some((new_text, _)) = emoji_suggest::replace_active_emoji_in_text(&current.text, None, &emoji.glyph) {
                                            self.safety.draft_mut(&conv.id).text = new_text;
                                        }
                                    }
                                }
                            } else {
                                for qr in &self.quick_replies {
                                    if !qr.shortcut.starts_with(shortcut.unwrap_or_default()) { continue; }
                                    let btn = egui::Button::new(RichText::new(format!("/{}", qr.shortcut)).small().color(pal.primary_hover))
                                        .fill(pal.soft_tint(pal.primary)).corner_radius(CornerRadius::same(9));
                                    if ui.add_enabled(!is_sending, btn).on_hover_text(&qr.title).clicked() {
                                        let value = qr.body_text.replace("{ten_khach}", &conv.customer_name).replace("{ten_sale}", &self.sender_name);
                                        let draft = self.safety.draft_mut(&conv.id);
                                        if shortcut.is_some() { draft.text.clear(); }
                                        if !draft.text.is_empty() { draft.text.push(' '); }
                                        draft.text.push_str(&value);
                                    }
                                }
                            }
                        });
                    });
                });
                if has_quote {
                    let key = self.safety.draft(&conv.id).reply_to_id;
                    let preview = self.safety.quote_target(&key).filter(|_| conv.capabilities.quote)
                        .map(|m| m.content_text.clone())
                        .unwrap_or_else(|| "Tin gốc không còn khả dụng. Bỏ trích dẫn để tiếp tục.".to_owned());
                    ui.horizontal(|ui| {
                        if ui.small_button("Bỏ trích dẫn").clicked() {
                            self.safety.clear_draft_reply_to(&conv.id);
                        }
                        ui.add(egui::Label::new(preview.clone()).truncate());
                    });
                }
                ui.add_space(4.0);
                if !media_snapshot.is_empty()
                    || !local_pending_snapshot.is_empty()
                    || uploading_count > 0
                {
                    let mut remove_media_idx: Option<usize> = None;
                    let mut remove_local_idx: Option<usize> = None;
                    let mut clear_all_attachments = false;
                    let mut open_draft_img: Option<usize> = None;
                    let mut copy_draft_img: Option<String> = None;
                    let mut save_draft_img: Option<String> = None;
                    let draft_urls: Vec<String> = media_snapshot
                        .iter()
                        .map(|mid| {
                            self.media_assets
                                .iter()
                                .find(|a| a.id == *mid)
                                .map(DeskMediaAsset::preferred_fetch_url)
                                .unwrap_or_else(|| format!("/api/media/files/{mid}"))
                        })
                        .collect();
                    let file_cnt = media_snapshot
                        .iter()
                        .filter(|mid| self.safety.is_file_asset(mid))
                        .count();
                    let img_cnt = media_snapshot.len().saturating_sub(file_cnt);
                    let mut summary = if file_cnt > 0 {
                        format!("{} {} ảnh · {} tệp", lucide::PAPERCLIP, img_cnt, file_cnt)
                    } else {
                        format!("{} {} / 4 ảnh", lucide::PAPERCLIP, media_snapshot.len())
                    };
                    if uploading_count > 0 {
                        summary.push_str(&format!(" · {uploading_count} đang tải"));
                    }
                    if !local_pending_snapshot.is_empty() {
                        summary.push_str(&format!(
                            " · {} tệp chưa hỗ trợ",
                            local_pending_snapshot.len()
                        ));
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(summary)
                                .size(11.0)
                                .color(if local_pending_snapshot.is_empty() {
                                    pal.primary_hover
                                } else {
                                    pal.warning
                                })
                                .strong(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !is_sending,
                                    egui::Button::new(
                                        RichText::new(format!("{} Hủy tất cả", lucide::X))
                                            .size(11.0)
                                            .color(pal.text_secondary),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                clear_all_attachments = true;
                            }
                        });
                    });
                    egui::ScrollArea::horizontal()
                        .id_salt(("desk_pending_strip", &conv.id))
                        .max_height(56.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (idx, url) in draft_urls.iter().enumerate() {
                                    let mid = media_snapshot.get(idx).map(String::as_str).unwrap_or("");
                                    if self.safety.is_file_asset(mid) {
                                        let title = self
                                            .media_assets
                                            .iter()
                                            .find(|a| a.id == mid)
                                            .map(|a| {
                                                if !a.title.trim().is_empty() {
                                                    a.title.clone()
                                                } else {
                                                    a.file_name.clone()
                                                }
                                            })
                                            .unwrap_or_else(|| "Tệp đính kèm".to_string());
                                        let ext = crate::chat::attachment_file_extension(&title);
                                        let (bcol, bfb) = desk_file_badge_colors(&ext);
                                        let btxt = if !ext.is_empty() && ext.len() <= 4 {
                                            ext.to_ascii_uppercase()
                                        } else {
                                            bfb.to_string()
                                        };
                                        egui::Frame::NONE
                                            .fill(pal.bg_input)
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(6, 4))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    let (brect, _) = ui.allocate_exact_size(
                                                        Vec2::new(28.0, 26.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().rect_filled(
                                                        brect,
                                                        CornerRadius::same(4),
                                                        bcol,
                                                    );
                                                    ui.painter().text(
                                                        brect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        btxt,
                                                        FontId::proportional(8.8),
                                                        Color32::WHITE,
                                                    );
                                                    ui.label(
                                                        RichText::new(truncate_chars(&title, 18))
                                                            .color(pal.text_primary)
                                                            .size(11.0),
                                                    );
                                                });
                                            });
                                    } else {
                                        match desk_picture_with_menu(
                                            ui,
                                            url,
                                            44.0,
                                            false,
                                            &mut self.images,
                                            self.handle.as_ref(),
                                            &self.media_gen,
                                        ) {
                                            DeskPictureAction::Open { .. } => {
                                                open_draft_img = Some(idx)
                                            }
                                            DeskPictureAction::Copy { url: u } => {
                                                copy_draft_img = Some(u)
                                            }
                                            DeskPictureAction::Save { url: u } => {
                                                save_draft_img = Some(u)
                                            }
                                            DeskPictureAction::None => {}
                                        }
                                    }
                                    if ui
                                        .add_enabled(!is_sending, egui::Button::new("×"))
                                        .on_hover_text("Bỏ đính kèm")
                                        .clicked()
                                    {
                                        remove_media_idx = Some(idx);
                                    }
                                }
                                for (idx, att) in local_pending_snapshot.iter().enumerate() {
                                    let (badge_col, badge_fallback) =
                                        desk_file_badge_colors(&att.ext);
                                    let badge_txt = match att.kind {
                                        DeskPendingAttachmentKind::Video => "VIDEO".to_string(),
                                        DeskPendingAttachmentKind::Image
                                        | DeskPendingAttachmentKind::Document => {
                                            if !att.ext.is_empty() && att.ext.len() <= 4 {
                                                att.ext.to_ascii_uppercase()
                                            } else {
                                                badge_fallback.to_string()
                                            }
                                        }
                                    };
                                    egui::Frame::NONE
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                                        .corner_radius(CornerRadius::same(7))
                                        .inner_margin(Margin::symmetric(6, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let (brect, _) = ui.allocate_exact_size(
                                                    Vec2::new(30.0, 28.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    brect,
                                                    CornerRadius::same(4),
                                                    badge_col,
                                                );
                                                ui.painter().text(
                                                    brect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    badge_txt,
                                                    FontId::proportional(8.8),
                                                    Color32::WHITE,
                                                );
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 1.0;
                                                    ui.label(
                                                        RichText::new(truncate_chars(
                                                            &att.file_name,
                                                            20,
                                                        ))
                                                        .color(pal.text_primary)
                                                        .size(11.0),
                                                    );
                                                    paint_mini_badge(
                                                        ui,
                                                        "Chưa hỗ trợ",
                                                        pal.warning,
                                                        pal,
                                                    );
                                                });
                                                if ui
                                                    .add_enabled(
                                                        !is_sending,
                                                        egui::Button::new("×"),
                                                    )
                                                    .on_hover_text("Bỏ tệp")
                                                    .clicked()
                                                {
                                                    remove_local_idx = Some(idx);
                                                }
                                            });
                                        });
                                }
                            });
                        });
                    if !local_pending_snapshot.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Bridge hiện chưa hỗ trợ gửi tệp đính kèm (chỉ hỗ trợ ảnh PNG, JPEG, WebP). Hãy bấm × để bỏ tệp trước khi gửi.",
                                )
                                .color(pal.warning)
                                .size(10.8),
                            )
                            .wrap(),
                        );
                    }
                    if let Some(idx) = open_draft_img {
                        self.image_viewer = DeskImageViewerState::open(
                            draft_urls,
                            idx,
                            self.sender_name.clone(),
                            String::new(),
                        );
                    }
                    if let Some(u) = copy_draft_img {
                        self.trigger_copy_image(ui.ctx(), &u);
                    }
                    if let Some(u) = save_draft_img {
                        self.trigger_save_image(ui.ctx(), &u);
                    }
                    if clear_all_attachments {
                        self.safety.draft_mut(&conv.id).media_asset_ids.clear();
                        self.pending_local_attachments.remove(&conv.id);
                        self.safety.prune_empty_draft(&conv.id);
                    } else {
                        if let Some(i) = remove_media_idx {
                            let d = self.safety.draft_mut(&conv.id);
                            if i < d.media_asset_ids.len() {
                                d.media_asset_ids.remove(i);
                            }
                            self.safety.prune_empty_draft(&conv.id);
                        }
                        if let Some(i) = remove_local_idx {
                            if let Some(list) = self.pending_local_attachments.get_mut(&conv.id) {
                                if i < list.len() {
                                    list.remove(i);
                                }
                                if list.is_empty() {
                                    self.pending_local_attachments.remove(&conv.id);
                                }
                            }
                        }
                    }
                    ui.add_space(5.0);
                }

                let show_private_reply = conv.capabilities.private_reply;
                let (now, focused) = ui.input(|i| (i.time, i.focused));
                if self.last_view_presence_at.as_ref().is_none_or(|(cid, _)| cid != &conv.id) {
                    self.last_view_presence_at = Some((conv.id.clone(), now));
                }
                if focused && !is_native_zalo_conv_id(&conv.id)
                    && self.last_view_presence_at.as_ref().is_some_and(|(_, t)| now - *t >= 15.0)
                    && self.last_typing_presence_at.as_ref().is_none_or(|(cid, t)| cid != &conv.id || now - *t >= 5.0)
                {
                    if let Some(h) = &self.handle {
                        self.last_view_presence_at = Some((conv.id.clone(), now));
                        let _ = h.cmd_tx.send(DeskCmd::PostPresence {
                            conv_id: conv.id.clone(), state: "viewing".to_string(),
                        });
                    }
                }
                let mut send_block_hint: Option<String> = None;
                let self_uid = self.current_user.as_ref().map(|u| u.user_id.as_str()).unwrap_or("");
                let soft_lock_banner = format_colleague_typing_banner(&conv.presence, self_uid)
                    .or_else(|| check_colleague_composer_soft_lock(&conv, self.current_user.as_ref()));
                if let Some(typing_banner) = soft_lock_banner {
                    egui::Frame::NONE.fill(pal.soft_tint(pal.warning)).stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning))).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(typing_banner).color(pal.warning).strong().size(11.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(egui::Button::new(RichText::new("Tiếp quản").color(pal.text_primary).size(10.5)).fill(pal.bg_elevated).stroke(Stroke::new(1.0_f32, pal.border)).corner_radius(CornerRadius::same(5))).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::ClaimThread {
                                            conv_id: conv.id.clone(),
                                            expected_handoff_version: conv.handoff_version,
                                        });
                                    }
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
                if !inline_modes {
                    self.render_composer_modes(ui, pal, &conv.id);
                    ui.add_space(3.0);
                }
                if self.composer_internal_note_mode {
                    let crm_ready = self.can_tag_conversation(&conv);
                    let (note_ime_active, next_note_ime) = ui.input(|i| {
                        let mut active_frame = false;
                        let mut composing = self.composer_ime_composing;
                        for ev in &i.events {
                            if let egui::Event::Ime(ime) = ev {
                                match ime {
                                    egui::ImeEvent::Preedit { text, .. } => {
                                        composing = !text.is_empty();
                                        active_frame = true;
                                    }
                                    egui::ImeEvent::Commit(_) => {
                                        composing = false;
                                        active_frame = true;
                                    }
                                    _ => {
                                        composing = false;
                                    }
                                }
                            }
                        }
                        (active_frame, composing)
                    });
                    let note_ime_suppresses_enter =
                        self.composer_ime_composing || note_ime_active || next_note_ime;
                    self.composer_ime_composing = next_note_ime;
                    egui::Frame::NONE
                        .fill(pal.soft_tint(pal.warning))
                        .stroke(Stroke::new(1.0_f32, pal.warning))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let w_note = (ui.available_width() - 124.0).max(100.0);
                                let resp = ui.add_enabled(
                                    crm_ready,
                                    egui::TextEdit::singleline(&mut self.note_input)
                                        .id_salt(("desk_composer_note", self.config_gen.capture(), &conv.id))
                                        .hint_text("Ghi chú nội bộ chỉ Sale thấy (KHÔNG gửi tới khách)...")
                                        .desired_width(w_note),
                                );
                                if resp.changed() {
                                    self.save_current_note_draft();
                                }
                                measured_input_rect = Some(resp.rect);
                                let enter_save = crm_ready
                                    && !note_ime_suppresses_enter
                                    && resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter));
                                let note_fg = if theme::contrast_ratio(Color32::BLACK, pal.warning)
                                    > theme::contrast_ratio(Color32::WHITE, pal.warning)
                                {
                                    Color32::BLACK
                                } else {
                                    Color32::WHITE
                                };
                                let save_btn_resp = ui
                                    .add_enabled(
                                        crm_ready && !self.note_input.trim().is_empty(),
                                        egui::Button::new(
                                            RichText::new("Lưu ghi chú")
                                                .strong()
                                                .color(note_fg)
                                                .size(11.2),
                                        )
                                        .fill(pal.warning)
                                        .corner_radius(CornerRadius::same(6)),
                                    );
                                measured_action_rect = Some(save_btn_resp.rect);
                                let save_btn = save_btn_resp.clicked();
                                if crm_ready && (enter_save || save_btn) && !self.note_input.trim().is_empty() {
                                    let txt = self.note_input.trim().to_string();
                                    self.note_input.clear();
                                    self.note_drafts.remove(&conv.id);
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::AddNote {
                                            conv_id: conv.id.clone(),
                                            note_text: txt,
                                            author: self.sender_name.clone(),
                                        });
                                    }
                                }
                            });
                        });
                } else {
                ui.horizontal(|ui| {
                    let btn_reserve = if show_private_reply { 184.0 } else { 88.0 };
                    let input_w = (ui.available_width() - btn_reserve).max(120.0);
                    let input_frame_resp = egui::Frame::NONE
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            let draft = self.safety.draft_mut(&conv.id);
                            ui.set_width((input_w - 16.0).max(96.0));
                        egui::ScrollArea::vertical().id_salt(("desk_input",&conv.id))
                            .min_scrolled_height(if compact_group { 22.0 } else { 64.0 }).max_height(48.0).auto_shrink([false, true]).show(ui, |ui| ui.add_enabled(
                                !is_sending,
                                egui::TextEdit::multiline(&mut draft.text)
                                    .frame(egui::Frame::NONE)
                                    .desired_rows(if compact_group { 1 } else { 2 })
                                    .desired_width(f32::INFINITY)
                                    .id_salt(("desk_draft", self.config_gen.capture(), &conv.id))
                                    .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)))
                                    .hint_text(
                                        "Nhập tin nhắn... (Enter để gửi, Shift+Enter xuống dòng)",
                                    ),
                            )).inner
                        });
                    measured_input_rect = Some(input_frame_resp.response.rect);
                    let resp = input_frame_resp.inner;
                    if resp.changed() && !is_native_zalo_conv_id(&conv.id) && !self.safety.draft(&conv.id).text.trim().is_empty() {
                        let now_t = ui.input(|i| i.time);
                        let should_ping = self.last_typing_presence_at.as_ref().is_none_or(|(cid, t)| cid != &conv.id || (now_t - *t) >= 3.5);
                        if should_ping {
                            self.last_typing_presence_at = Some((conv.id.clone(), now_t));
                            if let Some(h) = &self.handle {
                                let _ = h.cmd_tx.send(DeskCmd::PostPresence { conv_id: conv.id.clone(), state: "typing".to_string() });
                            }
                        }
                    }
                    self.safety.prune_empty_draft(&conv.id);

                    let has_text_paste = ui.input(|i| {
                        i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::Paste(s) if !s.is_empty()))
                    });
                    if attach
                        && !has_text_paste
                        && resp.has_focus()
                        && messages::is_clipboard_paste_triggered(ui.ctx())
                    {
                        let mut paths = attachments::read_clipboard_file_list();
                        if paths.is_empty() {
                            if let Some((path, ..)) = messages::read_clipboard_image_to_png() {
                                paths.push(path);
                            }
                        }
                        if !paths.is_empty() {
                            self.queue_picked_attachments(&conv.id, paths);
                        }
                    }
                    let (ime_active_frame, next_ime_composing) = ui.input(|i| {
                        let mut active_frame = false;
                        let mut composing = self.composer_ime_composing;
                        for ev in &i.events {
                            if let egui::Event::Ime(ime_ev) = ev {
                                match ime_ev {
                                    egui::ImeEvent::Preedit { text, .. } => {
                                        composing = !text.is_empty();
                                        active_frame = true;
                                    }
                                    egui::ImeEvent::Commit(_) => {
                                        composing = false;
                                        active_frame = true;
                                    }
                                    _ => {
                                        composing = false;
                                    }
                                }
                            }
                        }
                        (active_frame, composing)
                    });
                    let ime_suppresses_enter =
                        self.composer_ime_composing || ime_active_frame || next_ime_composing;
                    self.composer_ime_composing = next_ime_composing;
                    let gate = self.evaluate_composer_send_gate(&conv);
                    let can_click_send = gate.can_click_send;
                    let is_waiting_ensure =
                        self.pending_send_after_ensure.as_deref() == Some(conv.id.as_str());
                    let enter_send = !is_sending
                        && !is_waiting_ensure
                        && !ime_suppresses_enter
                        && can_click_send
                        && resp.has_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                    let send_label = if self.uploads.contains_key(&conv.id) {
                        "Tải ảnh…"
                    } else if is_sending || is_waiting_ensure {
                        "Đang gửi"
                    } else {
                        "Gửi"
                    };
                    let send_btn = egui::Button::new(
                        RichText::new(send_label)
                            .strong()
                            .color(pal.primary_fg)
                            .size(13.0),
                    )
                    .fill(if can_click_send {
                        pal.primary
                    } else {
                        pal.primary.gamma_multiply(0.45)
                    })
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(72.0, 44.0));
                    let btn_resp = ui
                        .add_enabled(!is_sending && !is_waiting_ensure && can_click_send, send_btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let btn_resp = if !can_click_send {
                        if let Some(ref reason) = gate.block_reason {
                            btn_resp.on_disabled_hover_text(reason.as_str())
                        } else {
                            btn_resp
                        }
                    } else {
                        btn_resp
                    };
                    measured_action_rect = Some(btn_resp.rect);
                    if btn_resp.clicked() || enter_send {
                        send_requested = true;
                    }

                    if show_private_reply {
                        let priv_check = self.safety.check_private_reply(&conv.id);
                        let can_private = !is_sending
                            && bridge_url_safe
                            && !has_local_pending
                            && priv_check.is_ok();
                        let priv_btn = egui::Button::new(
                            RichText::new("Nhắn riêng")
                                .strong()
                                .color(pal.warning)
                                .size(12.0),
                        )
                        .fill(pal.soft_tint(pal.warning))
                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(84.0, 44.0));
                        let priv_resp = ui
                            .add_enabled(can_private, priv_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let priv_resp = if !bridge_url_safe {
                            priv_resp.on_disabled_hover_text(unsafe_bridge_url_vietnamese_error())
                        } else if has_local_pending {
                            priv_resp.on_disabled_hover_text(
                                "Đang có tệp chưa được Bridge hỗ trợ gửi — hãy bỏ tệp trước.",
                            )
                        } else if let Err(ref reason) = priv_check {
                            priv_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            priv_resp
                        };
                        if priv_resp.clicked() {
                            private_requested = true;
                        }
                    }
                    if gate.show_inline_hint {
                        send_block_hint = gate.block_reason;
                    }
                });
                }
                ui.add_space(2.0);
                if self.composer_internal_note_mode {
                    let badge_resp = ui.add(
                        egui::Label::new(
                            RichText::new("🔒 Chế độ ghi chú nội bộ · Chỉ Sale thấy · Không gửi ra kênh ngoài")
                                .color(pal.warning)
                                .strong()
                                .size(10.5),
                        )
                        .wrap(),
                    );
                    measured_badge_rect = Some(badge_resp.rect);
                } else {
                    let (source_badge_text, source_verified) =
                        crate::citilap_bridge::format_verified_source_badge(&conv);
                    let recipient_name = if !conv.customer_name.trim().is_empty() {
                        conv.customer_name.trim()
                    } else if !conv.external_thread_id.trim().is_empty() {
                        conv.external_thread_id.trim()
                    } else {
                        conv.id.as_str()
                    };
                    let target_kind = if conv.peer_kind == "GROUP" {
                        "Nhóm"
                    } else {
                        "Người nhận"
                    };
                    let full_source_target_text =
                        format!("{source_badge_text} → {target_kind}: {recipient_name}");
                    let badge_resp = ui.add(
                        egui::Label::new(
                            RichText::new(full_source_target_text)
                                .color(if source_verified {
                                    pal.text_secondary
                                } else {
                                    pal.warning
                                })
                                .size(10.5),
                        )
                        .wrap(),
                    );
                    measured_badge_rect = Some(badge_resp.rect);
                }
                if let Some(hint) = send_block_hint {
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(hint)
                                .color(pal.warning)
                                .size(10.8),
                        )
                        .wrap(),
                    );
                }
            });
        self.last_composer_rects = (
            Some(composer_frame_resp.response.rect),
            measured_input_rect,
            measured_action_rect,
            measured_badge_rect,
        );
        if close_outside_filter_conv {
            self.deselect_active_thread();
            return;
        }

        if self.attach_menu_open && !is_sending {
            let ctx = ui.ctx().clone();
            let screen = ctx.content_rect();
            let pop_w = (screen.width() - 16.0).max(200.0).min(276.0);
            let pop_h = 152.0;
            let min_x = screen.left() + 8.0;
            let max_x = (screen.right() - pop_w - 8.0).max(min_x);
            let min_y = screen.top() + 8.0;
            let max_y = (screen.bottom() - pop_h - 8.0).max(min_y);
            let anchor_x = if attach_anchor == Rect::NOTHING {
                min_x
            } else {
                attach_anchor.left()
            };
            let anchor_y = if attach_anchor == Rect::NOTHING {
                max_y
            } else {
                attach_anchor.top() - pop_h - 8.0
            };
            let pos = egui::pos2(
                anchor_x.clamp(min_x.min(max_x), max_x),
                anchor_y.clamp(min_y.min(max_y), max_y),
            );
            let mut close_menu = ctx.input(|i| i.key_pressed(Key::Escape));
            let area_resp = egui::Area::new(egui::Id::unique("citilap_desk_attach_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width((pop_w - 16.0).max(168.0));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Đính kèm")
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(11.5),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").clicked() {
                                        close_menu = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            let row_w = ui.available_width().max(120.0);
                            for (label, mode, tip) in [
                                (
                                    format!("{}  Chọn ảnh (PNG, JPG, WebP)", lucide::IMAGE),
                                    attachments::PickMode::Images,
                                    "Tải tối đa 4 ảnh PNG, JPEG hoặc WebP lên Bridge",
                                ),
                                (
                                    format!("{}  Chọn tệp đính kèm", lucide::FILE_TEXT),
                                    attachments::PickMode::Files,
                                    "Tải ảnh hoặc tệp được hỗ trợ lên Bridge (khi kênh bật send_file)",
                                ),
                                (
                                    format!("{}  Chọn thư mục", lucide::FOLDER_OPEN),
                                    attachments::PickMode::Folder,
                                    "Quét tệp cấp 1 trong thư mục (chỉ ảnh PNG/JPG/WebP được tải lên)",
                                ),
                            ] {
                                let resp = ui
                                    .add_enabled(
                                        if mode == attachments::PickMode::Files {
                                            attach_any
                                        } else {
                                            attach
                                        },
                                        egui::Button::new(
                                            RichText::new(label)
                                                .color(if (mode == attachments::PickMode::Files && attach_any) || attach {
                                                    pal.text_primary
                                                } else {
                                                    pal.text_muted
                                                })
                                                .size(11.5),
                                        )
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(row_w, 26.0)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tip);
                                let resp = if let Some(ref reason) = attach_block_reason {
                                    resp.on_disabled_hover_text(reason.as_str())
                                } else {
                                    resp
                                };
                                if resp.clicked() {
                                    pick_action = Some(mode);
                                    close_menu = true;
                                }
                            }
                            ui.add_space(3.0);
                            let (note, note_col) = if let Some(ref reason) = attach_block_reason {
                                (reason.as_str(), pal.warning)
                            } else {
                                (
                                    "Tối đa 4 ảnh/tin (PNG, JPEG, WebP) · Tệp khác chưa hỗ trợ gửi qua Bridge.",
                                    pal.text_muted,
                                )
                            };
                            ui.add(
                                egui::Label::new(RichText::new(note).color(note_col).size(10.3))
                                    .wrap(),
                            );
                        });
                });
            if ctx.input(|i| i.pointer.any_click())
                && !area_resp.response.hovered()
                && ctx
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| !attach_anchor.contains(p) && !area_resp.response.rect.contains(p))
            {
                close_menu = true;
            }
            if close_menu {
                self.attach_menu_open = false;
            }
        }

        if let Some(mode) = pick_action {
            if let Some(paths) = attachments::pick_attachments(mode) {
                self.queue_picked_attachments(&conv.id, paths);
            }
        }

        if self.emoji_popover_open && !is_sending {
            let ctx = ui.ctx().clone();
            let screen = ctx.content_rect();
            let cols = if screen.width() < 520.0 { 6 } else { 8 };
            let pop_w = if cols == 6 { 228.0 } else { 296.0 };
            let pop_h = if cols == 6 { 220.0 } else { 176.0 };
            let min_x = screen.left() + 8.0;
            let max_x = (screen.right() - pop_w - 8.0).max(min_x);
            let min_y = screen.top() + 8.0;
            let max_y = (screen.bottom() - pop_h - 8.0).max(min_y);
            let anchor_x = if emoji_anchor == Rect::NOTHING {
                min_x
            } else {
                emoji_anchor.left()
            };
            let anchor_y = if emoji_anchor == Rect::NOTHING {
                max_y
            } else {
                emoji_anchor.top() - pop_h - 8.0
            };
            let pos = egui::pos2(
                anchor_x.clamp(min_x.min(max_x), max_x),
                anchor_y.clamp(min_y.min(max_y), max_y),
            );
            let mut close_emoji = ctx.input(|i| i.key_pressed(Key::Escape));
            let mut picked_emoji: Option<&'static str> = None;
            let area_resp = egui::Area::new(egui::Id::unique("citilap_desk_emoji_popover"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width((pop_w - 16.0).max(160.0));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Biểu tượng nhanh")
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(11.5),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").clicked() {
                                        close_emoji = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            egui::Grid::new("citilap_desk_emoji_grid")
                                .spacing([4.0, 4.0])
                                .show(ui, |ui| {
                                    for (idx, (glyph, tip)) in DESK_QUICK_EMOJIS.iter().enumerate()
                                    {
                                        if ui
                                            .add(
                                                egui::Button::new(RichText::new(*glyph).size(15.0))
                                                    .fill(pal.bg_input)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .min_size(Vec2::new(28.0, 28.0)),
                                            )
                                            .on_hover_text(*tip)
                                            .clicked()
                                        {
                                            picked_emoji = Some(*glyph);
                                        }
                                        if (idx + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                        });
                });
            if let Some(glyph) = picked_emoji {
                self.safety.insert_draft_emoji(&conv.id, glyph);
                close_emoji = true;
            } else if ctx.input(|i| i.pointer.any_click())
                && !area_resp.response.hovered()
                && ctx
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| !emoji_anchor.contains(p) && !area_resp.response.rect.contains(p))
            {
                close_emoji = true;
            }
            if close_emoji {
                self.emoji_popover_open = false;
            }
        }

        if !self.composer_internal_note_mode
            && send_requested
            && !self.uploads.contains_key(&conv.id)
            && !self.has_unsupported_local_attachments(&conv.id)
            && bridge_url_safe
        {
            if is_native_zalo_conv_id(&conv.id)
                && self.safety.connected
                && self.safety.bootstrap_loaded
                && !self.safety.stop_all
            {
                let d = self.safety.draft(&conv.id);
                if !d.text.trim().is_empty() && d.media_asset_ids.is_empty() {
                    if let Some((conv_uin, _)) = parse_native_zalo_conv_id(&conv.id) {
                        let routing = native_zalo_routing_state(
                            conv_uin,
                            &self.connections,
                            &self.accounts,
                            self.safety.stop_all,
                        );
                        if !self.native_zalo.logged_in
                            || self.native_zalo.user_uin.trim() != conv_uin
                        {
                            self.set_error("Phiên Zalo hiện tại không khớp hội thoại.".to_string());
                        } else if routing == NativeZaloRoutingState::AccountPaused {
                            self.set_error(
                                "Tài khoản Zalo đang tạm dừng — chưa thể gửi tin.".to_string(),
                            );
                        } else if routing == NativeZaloRoutingState::StopAll {
                            self.set_error(
                                DeskSendBlockReason::StopAllActive
                                    .vietnamese_message()
                                    .to_string(),
                            );
                        } else if let Some(err) = self.auto_bind_conflict_errors.get(conv_uin) {
                            self.pending_send_after_ensure = None;
                            self.set_error(err.clone());
                        } else {
                            self.maybe_dispatch_auto_bind_zalo();
                            self.maybe_dispatch_ensure_zalo_thread(&conv.id);
                            if self.ensuring_native_zalo.contains(&conv.id)
                                || self.auto_bind_in_flight_uins.contains(conv_uin)
                            {
                                self.pending_send_after_ensure = Some(conv.id.clone());
                            } else {
                                self.pending_send_after_ensure = None;
                                self.set_error(
                                    "Chưa thể đồng bộ kết nối Zalo với Bridge — hãy kiểm tra cấu hình hoặc bấm Làm mới."
                                        .to_string(),
                                );
                            }
                        }
                    }
                }
            } else {
                match self
                    .safety
                    .prepare_send_message(&conv.id, &self.sender_name)
                {
                    Ok(req) => {
                        let req_id = req.client_request_id.clone();
                        self.dispatch_send_cmd_or_rollback(
                            &conv.id,
                            DeskCmd::SendMessage(req),
                            OutboundActionKind::SendMessage,
                            &req_id,
                        );
                    }
                    Err(DeskSendBlockReason::EmptyPayload) => {}
                    Err(reason) => {
                        self.set_error(reason.vietnamese_message().to_string());
                    }
                }
            }
        }

        if private_requested
            && !self.uploads.contains_key(&conv.id)
            && !self.has_unsupported_local_attachments(&conv.id)
            && bridge_url_safe
        {
            match self
                .safety
                .prepare_private_reply(&conv.id, &self.sender_name)
            {
                Ok(req) => {
                    let req_id = req.client_request_id.clone();
                    self.dispatch_send_cmd_or_rollback(
                        &conv.id,
                        DeskCmd::SendPrivateReply(req),
                        OutboundActionKind::PrivateReply,
                        &req_id,
                    );
                }
                Err(reason) => {
                    self.set_error(reason.vietnamese_message().to_string());
                }
            }
        }
    }

    fn render_center_empty_state(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let mut set_who: Option<&'static str> = None;
        let mut open_first_thread = false;
        let mut open_settings = false;

        let card_w = ui.available_width().clamp(280.0, 460.0);
        let top_pad = ((ui.available_height() - 290.0) * 0.42).max(24.0);
        ui.add_space(top_pad);

        ui.vertical_centered(|ui| {
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.set_max_width(card_w - 48.0);
                    ui.vertical_centered(|ui| {
                        let (mark_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                        ui.painter().circle_filled(
                            mark_rect.center(),
                            24.0,
                            pal.soft_tint(pal.primary).linear_multiply(1.4),
                        );
                        ui.painter().circle_stroke(
                            mark_rect.center(),
                            24.0,
                            Stroke::new(1.5_f32, pal.primary.gamma_multiply(0.65)),
                        );
                        ui.painter().text(
                            mark_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "CL",
                            FontId::proportional(16.0),
                            pal.primary_hover,
                        );

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("CitiLap Omnichannel Desk")
                                .strong()
                                .color(pal.text_primary)
                                .size(17.0),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Hộp thư hợp nhất Zalo · Fanpage · FB cá nhân · Pancake · TikTok",
                            )
                            .color(pal.text_secondary)
                            .size(12.0),
                        );

                        ui.add_space(16.0);

                        let tile_gap = 8.0;
                        let tile_w = ((card_w - 48.0 - tile_gap * 2.0) / 3.0).max(88.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = tile_gap;
                            for (code, title, count, accent) in [
                                ("you", "Cần bạn", self.who_counts.you, pal.danger_text),
                                (
                                    "ai",
                                    "AI đang trực",
                                    self.who_counts.ai,
                                    Color32::from_rgb(56, 189, 248),
                                ),
                                (
                                    "owner",
                                    "Sale đang trực",
                                    self.who_counts.owner,
                                    pal.accent_online,
                                ),
                            ] {
                                if kpi_stat_tile(ui, tile_w, title, count, accent, pal).clicked() {
                                    set_who = Some(code);
                                }
                            }
                        });

                        ui.add_space(16.0);

                        if !self.safety.connected {
                            let cta = egui::Button::new(
                                RichText::new("Mở Cấu hình Bridge")
                                    .strong()
                                    .color(pal.primary_fg)
                                    .size(13.0),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(200.0, 34.0));
                            if ui
                                .add(cta)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                open_settings = true;
                            }
                        } else if !self.threads.is_empty() {
                            let cta = egui::Button::new(
                                RichText::new("Mở hội thoại mới nhất")
                                    .strong()
                                    .color(pal.primary_fg)
                                    .size(13.0),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(200.0, 34.0));
                            if ui
                                .add(cta)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                open_first_thread = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("Chọn một hội thoại bên trái khi có tin nhắn mới.")
                                    .color(pal.text_muted)
                                    .size(12.0),
                            );
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Phím tắt: Enter để gửi · Shift+Enter xuống dòng")
                                .color(pal.text_muted)
                                .size(11.0),
                        );
                    });
                });
        });

        if open_settings {
            self.open_settings();
        }
        if let Some(code) = set_who {
            self.who_filter = code.to_string();
            self.dispatch_fetch_threads(true);
        }
        if open_first_thread {
            if let Some(first_id) = self.threads.first().map(|t| t.id.clone()) {
                self.select_thread(first_id);
            }
        }
    }

    fn render_group_summary(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, conv: &DeskThread) {
        if conv.channel_type != "ZALO" || self.safety.selected_conv_id.as_deref() != Some(&conv.id)
            || !self.safety.connected || !self.safety.bootstrap_loaded {
            return;
        }
        let Some(user) = self.current_user.as_ref() else { return };
        if !user.is_master_token && (user.permissions.get("view") != Some(&true)
            || !(user.account_scope_mode == "LEGACY_UNRESTRICTED"
                || (user.account_scope_mode == "EXPLICIT" && !conv.account_id.is_empty()
                    && user.allowed_account_ids.contains(&conv.account_id)))) {
            return;
        }
        egui::CollapsingHeader::new("Thông tin nhóm · Đã tải")
            .id_salt(("group_info", &conv.id)).default_open(true).show(ui, |ui| {
                self.render_pinned_messages(ui, pal, &conv.id);
                if !self.current_user.as_ref().is_some_and(|u| u.is_master_token
                    || u.permissions.get("read_attachments") == Some(&true)) {
                    return;
                }
                let loaded = || self.safety.active_messages.iter().rev()
                    .filter(|m| !m.is_recalled && !m.id.is_empty());
                let mut target = None;
                let side = ((ui.available_width() - 14.0) / 4.0).floor().clamp(32.0, 90.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                    for (id, ready) in loaded()
                        .filter(|m| {
                            matches!(m.content_kind.as_str(), "IMAGE" | "PHOTO" | "IMAGE_LIST")
                                && !is_sticker_message(m)
                                && m.delivery_error.trim().is_empty()
                                && !matches!(m.delivery_status.as_str(), "failed" | "uncertain" | "blocked")
                        })
                        .flat_map(|m| m.resolved_image_urls().into_iter().map(move |url| (&m.id, url)))
                        .filter_map(|(id, url)| match self.images.get(&url) {
                            Some(DeskImage::Ready(image)) => Some((id, image)),
                            _ => None,
                        }).take(8) {
                        let [w, h] = ready.texture.resolution();
                        if ui.add(egui::Image::new(&ready.texture)
                            .uv(cover_uv_for(w as f32, h as f32, 1.0))
                            .fit_to_exact_size(Vec2::splat(side)).maintain_aspect_ratio(false)
                            .corner_radius(5).sense(Sense::click()))
                            .on_hover_text("Tới ảnh trong hội thoại").clicked() {
                            target = Some(id.clone());
                        }
                    }
                });
                for (id, file) in loaded()
                    .filter(|m| {
                        m.delivery_error.trim().is_empty()
                            && !matches!(m.delivery_status.as_str(), "failed" | "uncertain" | "blocked")
                    })
                    .flat_map(|m| m.attachments.iter().map(move |a| (&m.id, a)))
                    .filter(|(_, a)| {
                        a.is_file()
                            && !a.file_name.trim().is_empty()
                            && (!a.preferred_fetch_url().is_empty() || !a.asset_id.trim().is_empty())
                    })
                    .take(3) {
                    if ui.link(format!("Tệp · {}", truncate_chars(&file.file_name, 32))).clicked() {
                        target = Some(id.clone());
                    }
                }
                if let Some(id) = target {
                    self.older_scroll_anchor = None;
                    self.quote_jump_return = None;
                    self.quote_jump = Some(DeskQuoteJump {
                        conv_id: conv.id.clone(), target_msg_id: Some(id), target_ref: None,
                        highlight_until_secs: ui.input(|i| i.time) + 1.8, scroll_pending: true, pages_loaded: 0,
                    });
                }
            });
    }

    fn render_right_panel(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        egui::Frame::NONE
            .fill(pal.bg_input_track)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65)))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                let total_w = ui.available_width();
                let gap = 2.0;
                let seg_w = ((total_w - gap * 2.0) / 3.0).max(70.0);
                ui.spacing_mut().item_spacing.x = gap;
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (RightPanelTab::Crm, "CRM & Đơn"),
                        (RightPanelTab::Catalog, "Kho máy"),
                        (RightPanelTab::Media, "Ảnh mẫu"),
                    ] {
                        let active = self.right_tab == tab;
                        let fill = if active {
                            pal.soft_tint(pal.primary).linear_multiply(1.5)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if active {
                            Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.75))
                        } else {
                            Stroke::NONE
                        };
                        let fg = if active {
                            pal.primary_hover
                        } else {
                            pal.text_secondary
                        };
                        if ui
                            .add_sized(
                                Vec2::new(seg_w, 27.0),
                                egui::Button::new(
                                    RichText::new(label).color(fg).strong().size(11.8),
                                )
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.right_tab = tab;
                        }
                    }
                });
            });

        ui.add_space(8.0);

        match self.right_tab {
            RightPanelTab::Crm => self.render_right_crm(ui, pal),
            RightPanelTab::Catalog => self.render_right_catalog(ui, pal),
            RightPanelTab::Media => self.render_right_media(ui, pal),
        }
    }

    fn render_ai_autonomy_status(
        &self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        conv: &DeskThread,
    ) {
        if !self.safety.connected || !self.safety.bootstrap_loaded || self.auth_revoked {
            return;
        }
        let user_allowed = self
            .current_user
            .as_ref()
            .is_some_and(|u| u.permits_ai_visibility_for_account(&conv.account_id));
        if !user_allowed {
            return;
        }
        let Some(sctx) = self.safety.active_sales_context.as_ref() else {
            return;
        };
        if sctx.conversation_id != conv.id || sctx.account_id != conv.account_id {
            return;
        }
        let Some(ai) = sctx.ai_autonomy.as_ref() else {
            return;
        };
        if !ai.visible || !ai.read_only || ai.approval_route_exposed
            || ai.conversation_id != conv.id || ai.account_id != conv.account_id {
            return;
        }
        // Live consistency guards: never render stale AI visibility after STOP_ALL,
        // handoff/version, or account status/stop_flag changes.
        if ai.stop_all != self.safety.stop_all {
            return;
        }
        if !ai.handoff_state.is_empty()
            && !conv.handoff_state.is_empty()
            && ai.handoff_state != conv.handoff_state
        {
            return;
        }
        if let Some(ver) = conv.handoff_version {
            if (sctx.assignment_version > 0 && sctx.assignment_version != ver)
                || (ai.handoff_version > 0 && ai.handoff_version != ver)
            {
                return;
            }
        }
        if let Some(acc) = self.accounts.iter().find(|a| a.id == conv.account_id) {
            if acc.stop_flag != ai.account_stop_flag {
                return;
            }
            if !acc.status.is_empty()
                && !ai.account_status.is_empty()
                && acc.status != ai.account_status
            {
                return;
            }
        }

        let accent = if ai.effective_status == "BLOCKED" {
            pal.warning
        } else {
            pal.primary_hover
        };
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.soft_stroke(accent)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Trạng thái tự chủ AI (chỉ xem)")
                            .strong()
                            .color(pal.text_primary)
                            .size(12.0),
                    );
                    let badge_txt = if ai.effective_status_label.trim().is_empty() {
                        ai.effective_status.as_str()
                    } else {
                        ai.effective_status_label.as_str()
                    };
                    paint_mini_badge(ui, badge_txt, accent, pal);
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Tài khoản: {} · Cấp AI: {} · Kênh: {} · Bàn giao: {} · Đề xuất chờ duyệt: {}",
                            ai.account_id,
                            if ai.autonomy_level.is_empty() { "ADVISORY" } else { ai.autonomy_level.as_str() },
                            if ai.account_messenger_mode.is_empty() { "—" } else { ai.account_messenger_mode.as_str() },
                            if ai.handoff_state.is_empty() { "—" } else { ai.handoff_state.as_str() },
                            ai.pending_decisions_count,
                        ))
                        .color(pal.text_secondary)
                        .size(11.0),
                    )
                    .wrap(),
                );
                if !ai.blocked_reasons.is_empty() {
                    ui.add_space(4.0);
                    for reason in &ai.blocked_reasons {
                        let txt = if reason.label.trim().is_empty() {
                            reason.code.as_str()
                        } else {
                            reason.label.as_str()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("• {txt}"))
                                    .color(pal.warning)
                                    .size(10.8),
                            )
                            .wrap(),
                        );
                    }
                }
                if !ai.unsupported_note.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ai.unsupported_note)
                                .color(pal.text_muted)
                                .size(10.2),
                        )
                        .wrap(),
                    );
                }
            });
        ui.add_space(8.0);
    }

    fn render_right_crm(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let Some(conv) = self.safety.active_conv.clone() else {
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Thông tin CRM & Chốt đơn")
                                .strong()
                                .color(pal.text_primary)
                                .size(13.0),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Chọn một hội thoại để xem trạng thái đơn, gắn nhãn khách hàng và thêm ghi chú nội bộ.",
                            )
                            .color(pal.text_muted)
                            .size(11.5),
                        );
                    });
                });
            return;
        };

        egui::ScrollArea::vertical()
            .id_salt("citilap_desk_crm_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let ch_color = channel_badge_color(&conv.channel_short, pal);

                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut avatar_ctx = DeskAvatarCtx {
                                avatars: &mut self.avatars,
                                loading_avatars: &mut self.loading_avatars,
                                handle: self.handle.as_ref(),
                                avatar_gen: &self.avatar_gen,
                            };
                            paint_avatar_circle(
                                ui,
                                &conv.avatar_url,
                                &conv.customer_name,
                                ch_color,
                                36.0,
                                &mut avatar_ctx,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(
                                    RichText::new(truncate_chars(&conv.customer_name, 26))
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(13.0),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    paint_mini_badge(ui, &conv.channel_short, ch_color, pal);
                                    let (h_lbl, h_col) = if !can_mutate_crm(&conv.id) {
                                        let lbl = if conv.handoff_label.trim().is_empty() {
                                            "Zalo · Chờ đồng bộ"
                                        } else {
                                            conv.handoff_label.trim()
                                        };
                                        (lbl, pal.warning)
                                    } else {
                                        match conv.handoff_state.as_str() {
                                            "HUMAN_ACTIVE" => ("Sale trực", pal.accent_online),
                                            "AI_DRAFT" => ("AI nháp", pal.warning),
                                            "AI_AUTO" => ("AI tự động", pal.primary_hover),
                                            _ => ("Chờ xử lý", pal.text_muted),
                                        }
                                    };
                                    paint_mini_badge(ui, h_lbl, h_col, pal);
                                });
                            });
                        });
                    });

                ui.add_space(8.0);

                if !can_mutate_crm(&conv.id) {
                    let mut sync_zalo_clicked = false;
                    egui::Frame::NONE
                        .fill(pal.soft_tint(pal.warning))
                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("CRM đang chờ đồng bộ Bridge")
                                    .strong()
                                    .color(pal.warning)
                                    .size(12.5),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Hội thoại Zalo đang tự liên kết với CitiLap Bridge để mở chốt đơn, nhãn CRM và ghi chú nội bộ.",
                                    )
                                    .color(pal.text_secondary)
                                    .size(11.5),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Đồng bộ hội thoại Zalo ngay")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(11.5),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                sync_zalo_clicked = true;
                            }
                        });
                    if sync_zalo_clicked {
                        self.maybe_dispatch_auto_bind_zalo();
                        self.maybe_dispatch_ensure_zalo_thread(&conv.id);
                    }
                    return;
                }

                let crm_online = self.safety.connected && self.safety.bootstrap_loaded;
                let crm_ready = self.can_tag_conversation(&conv);
                self.render_ai_autonomy_status(ui, pal, &conv);
                let crm_disabled_msg = if crm_online {
                    "Bạn không có quyền cập nhật hội thoại này."
                } else {
                    "Bridge chưa kết nối — tạm khóa cập nhật CRM."
                };
                let group = conv.peer_kind == "GROUP";
                if group {
                    self.render_group_summary(ui, pal, &conv);
                    ui.label("Hội thoại nhóm · Mở chat riêng đã xác minh để tạo đơn.");
                } else {
                    self.render_order_history(ui, pal, &conv);
                    self.render_order_drafts(ui, pal, &conv.id, true);
                    ui.separator();
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Chốt đơn & Trạng thái khách")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(12.5),
                            );
                            ui.add_space(6.0);
                            ui.add_enabled(
                                crm_ready,
                                egui::TextEdit::singleline(&mut self.order_code_input)
                                    .hint_text("Mã đơn (VD: CL-2026-01)...")
                                    .desired_width(ui.available_width()),
                            )
                            .on_disabled_hover_text(crm_disabled_msg);
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                for (code, lbl, accent) in [
                                    ("QUALIFIED", "Khách nét", pal.primary_hover),
                                    ("WON", "Chốt WON", pal.accent_online),
                                    ("LOST", "Chưa chốt", pal.danger_text),
                                ] {
                                    let active = conv.lead_outcome == code;
                                    let resp = ui
                                        .add_enabled_ui(crm_ready, |ui| {
                                            filter_pill_button(ui, lbl, active, accent, pal, None)
                                        })
                                        .inner
                                        .on_disabled_hover_text(crm_disabled_msg);
                                    if resp.clicked() {
                                        let sent = self.handle.as_ref().is_some_and(|h| {
                                            h.cmd_tx
                                                .send(DeskCmd::SetOutcome {
                                                    conv_id: conv.id.clone(),
                                                    outcome: code.to_string(),
                                                    order_code: self
                                                        .order_code_input
                                                        .trim()
                                                        .to_string(),
                                                })
                                                .is_ok()
                                        });
                                        if !sent {
                                            self.set_error(
                                                "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                                            );
                                        }
                                    }
                                }
                            });
                        });

                }
                ui.add_space(8.0);

                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Nhãn hội thoại (CRM)")
                                .strong()
                                .color(pal.text_primary)
                                .size(12.5),
                        );
                        ui.add_space(6.0);
                        let crm_ready = self.can_tag_conversation(&conv);
                        let crm_disabled_msg = "Cần kết nối Bridge và quyền gửi trên tài khoản này để đổi nhãn.";
                        if self.preset_tags.is_empty() {
                            ui.label(
                                RichText::new("Chưa có bộ nhãn CRM.")
                                    .color(pal.text_muted)
                                    .size(11.5),
                            );
                        } else {
                            let mut toggle_channel_lost = false;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                for preset in &self.preset_tags {
                                    let active = self.tags.iter().any(|t| t.key == preset.key);
                                    let tag_color =
                                        parse_hex_color(&preset.color).unwrap_or(pal.primary_hover);
                                    let resp = ui
                                        .add_enabled_ui(crm_ready, |ui| {
                                            filter_pill_button(
                                                ui,
                                                &preset.label,
                                                active,
                                                tag_color,
                                                pal,
                                                Some(tag_color),
                                            )
                                        })
                                        .inner
                                        .on_disabled_hover_text(crm_disabled_msg);
                                    if resp.clicked() && !self.toggle_preset_tag(&conv, preset, active) {
                                        toggle_channel_lost = true;
                                    }
                                }
                            });
                            if toggle_channel_lost {
                                self.set_error(
                                    "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                                );
                            }
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let tag_w = (ui.available_width() - 62.0).max(90.0);
                            let resp = ui
                                .add_enabled(
                                    crm_ready,
                                    egui::TextEdit::singleline(&mut self.custom_tag_input)
                                        .id_salt(("desk_custom_tag", self.config_gen.capture(), &conv.id))
                                        .hint_text("+ Thêm nhãn tùy chỉnh...")
                                        .desired_width(tag_w),
                                )
                                .on_disabled_hover_text(crm_disabled_msg);
                            let enter_add = crm_ready
                                && resp.lost_focus()
                                && ui.input(|i| i.key_pressed(Key::Enter));
                            let btn_add = ui
                                .add_enabled(
                                    crm_ready && !self.custom_tag_input.trim().is_empty(),
                                    egui::Button::new(RichText::new("Thêm").size(11.0)),
                                )
                                .clicked();
                            if crm_ready && (enter_add || btn_add) && !self.custom_tag_input.trim().is_empty() {
                                let label = self.custom_tag_input.trim().to_string();
                                let key: String = label
                                    .to_lowercase()
                                    .chars()
                                    .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
                                    .collect::<String>()
                                    .trim_matches('-')
                                    .chars()
                                    .take(40)
                                    .collect();
                                let tag_key = if key.len() >= 2 { key } else { "nhan-tuy-chinh".to_string() };
                                self.custom_tag_input.clear();
                                if let Some(h) = &self.handle {
                                    let _ = h.cmd_tx.send(DeskCmd::ToggleTag {
                                        conv_id: conv.id.clone(),
                                        action: "add".to_string(),
                                        tag_key,
                                        tag_label: label,
                                        tag_color: "#f59e0b".to_string(),
                                    });
                                }
                            }
                        });
                    });

                ui.add_space(8.0);

                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Ghi chú nội bộ (không gửi khách)")
                                .strong()
                                .color(pal.text_primary)
                                .size(12.5),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let resp = ui
                                .add_enabled(
                                    crm_ready,
                                    egui::TextEdit::singleline(&mut self.note_input)
                                        .id_salt(("desk_note", self.config_gen.capture(), &conv.id))
                                        .hint_text("Thêm ghi chú bàn giao...")
                                        .desired_width((ui.available_width() - 56.0).max(100.0)),
                                )
                                .on_disabled_hover_text(crm_disabled_msg);
                            let enter_save = crm_ready
                                && resp.lost_focus()
                                && ui.input(|i| i.key_pressed(Key::Enter));
                            let btn_save = ui
                                .add_enabled(
                                    crm_ready,
                                    egui::Button::new(
                                        RichText::new("Lưu")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(11.5),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_disabled_hover_text(crm_disabled_msg)
                                .clicked();
                            if crm_ready && (enter_save || btn_save) && !self.note_input.trim().is_empty()
                            {
                                let txt = self.note_input.trim().to_string();
                                self.note_input.clear();
                                self.note_drafts.remove(&conv.id);
                                let sent = self.handle.as_ref().is_some_and(|h| {
                                    h.cmd_tx
                                        .send(DeskCmd::AddNote {
                                            conv_id: conv.id.clone(),
                                            note_text: txt.clone(),
                                            author: self.sender_name.clone(),
                                        })
                                        .is_ok()
                                });
                                if !sent {
                                    self.note_input = txt;
                                    self.set_error(
                                        "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                                    );
                                }
                            }
                        });
                        ui.add_space(6.0);
                        if self.notes.is_empty() {
                            ui.label(
                                RichText::new("Chưa có ghi chú nội bộ.")
                                    .color(pal.text_muted)
                                    .size(11.5),
                            );
                        } else {
                            for n in self.notes.iter().take(12) {
                                egui::Frame::NONE
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.45)))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.set_width((ui.available_width() - 4.0).max(100.0));
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {}",
                                                n.author, n.created_at_vn
                                            ))
                                            .color(pal.text_muted)
                                            .size(10.2),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&n.note_text)
                                                    .color(pal.text_secondary)
                                                    .size(11.5),
                                            )
                                            .wrap(),
                                        );
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    });

                ui.add_space(8.0);

                if group {
                    return;
                }
                // Authorized Customer 360 panel (VERIFIED links only, scoped to principal)
                let can_assign_360 = self
                    .current_user
                    .as_ref()
                    .is_some_and(|u| u.has_permission("assign"));
                let can_mutate_360 = crm_online && can_assign_360;
                let disabled_360_msg = if !crm_online {
                    crm_disabled_msg
                } else {
                    "Tài khoản không có quyền liên kết hồ sơ."
                };
                let c360_opt = self.safety.active_customer_360.clone().filter(|c| c.conversation_id == conv.id);
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Hồ sơ Khách 360 (Đã xác minh)")
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(12.5),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        can_mutate_360,
                                        egui::Button::new(RichText::new("Quét bằng chứng").size(10.8)),
                                    )
                                    .on_disabled_hover_text(disabled_360_msg)
                                    .clicked()
                                {
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::ProposeIdentityLinks {
                                            conv_id: conv.id.clone(),
                                            target_conv_id: String::new(),
                                            evidence_note: String::new(),
                                            verified: false,
                                        });
                                    }
                                }
                            });
                        });
                        ui.add_space(5.0);
                        if let Some(c360) = c360_opt {
                            let needs_txt = if c360.current_needs.is_empty() {
                                "Chưa có".to_string()
                            } else {
                                c360.current_needs.join(", ")
                            };
                            let budget_txt = c360
                                .budget
                                .as_ref()
                                .map(|b| b.display.trim())
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Chưa có");
                            let owner_txt = c360
                                .owner
                                .as_ref()
                                .map(|o| o.assigned_display_name.trim())
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Chưa có");
                            ui.label(
                                RichText::new(format!("Nhu cầu: {needs_txt}"))
                                    .color(pal.text_secondary)
                                    .size(11.3),
                            );
                            ui.label(
                                RichText::new(format!("Ngân sách: {budget_txt}"))
                                    .color(pal.text_secondary)
                                    .size(11.3),
                            );
                            ui.label(
                                RichText::new(format!("Phụ trách: {owner_txt}"))
                                    .color(pal.text_secondary)
                                    .size(11.3),
                            );
                            if !c360.phones.is_empty() {
                                ui.label(
                                    RichText::new(format!("SĐT: {}", c360.phones.join(", ")))
                                        .color(pal.accent_online)
                                        .size(11.2),
                                );
                            }
                            if !c360.linked_conversations.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Kênh liên kết đã xác minh ({})",
                                        c360.linked_conversations.len()
                                    ))
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(11.5),
                                );
                                for lc in c360.linked_conversations.iter().take(6) {
                                    let badge = if lc.source_badge.trim().is_empty() {
                                        format!("{} · {}", lc.channel_short, lc.customer_name)
                                    } else {
                                        format!("{}: {}", lc.source_badge, lc.customer_name)
                                    };
                                    ui.label(
                                        RichText::new(badge)
                                            .color(pal.primary_hover)
                                            .size(11.0),
                                    );
                                }
                            }
                            if !c360.links.is_empty() {
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new(format!("Duyệt liên kết ({})", c360.links.len()))
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(11.5),
                                );
                                for lnk in c360.links.iter().take(6) {
                                    let st_lbl = match lnk.status.as_str() {
                                        "VERIFIED" => "Đã xác minh",
                                        "PROPOSED" => "Đề xuất",
                                        "REJECTED" => "Đã gỡ",
                                        other => other,
                                    };
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {} ({st_lbl})",
                                                lnk.peer_channel_short, lnk.peer_customer_name
                                            ))
                                            .color(pal.text_secondary)
                                            .size(11.0),
                                        );
                                        if lnk.status == "PROPOSED" {
                                            if ui
                                                .add_enabled(can_mutate_360, egui::Button::new(RichText::new("Xác nhận").size(10.5)))
                                                .on_disabled_hover_text(disabled_360_msg)
                                                .clicked()
                                            {
                                                if let Some(h) = &self.handle {
                                                    let _ = h.cmd_tx.send(DeskCmd::UpdateIdentityLinkStatus {
                                                        link_id: lnk.id.clone(),
                                                        status: "VERIFIED".to_string(),
                                                        expected_status: Some(lnk.status.clone()),
                                                        expected_updated_at: lnk.updated_at.clone(),
                                                        conv_id: conv.id.clone(),
                                                    });
                                                }
                                            }
                                            if ui
                                                .add_enabled(can_mutate_360, egui::Button::new(RichText::new("Từ chối").size(10.5)))
                                                .on_disabled_hover_text(disabled_360_msg)
                                                .clicked()
                                            {
                                                if let Some(h) = &self.handle {
                                                    let _ = h.cmd_tx.send(DeskCmd::UpdateIdentityLinkStatus {
                                                        link_id: lnk.id.clone(),
                                                        status: "REJECTED".to_string(),
                                                        expected_status: Some(lnk.status.clone()),
                                                        expected_updated_at: lnk.updated_at.clone(),
                                                        conv_id: conv.id.clone(),
                                                    });
                                                }
                                            }
                                        } else if lnk.status == "VERIFIED" {
                                            if ui
                                                .add_enabled(can_mutate_360, egui::Button::new(RichText::new("Gỡ liên kết").size(10.5)))
                                                .on_disabled_hover_text(disabled_360_msg)
                                                .clicked()
                                            {
                                                if let Some(h) = &self.handle {
                                                    let _ = h.cmd_tx.send(DeskCmd::UpdateIdentityLinkStatus {
                                                        link_id: lnk.id.clone(),
                                                        status: "REJECTED".to_string(),
                                                        expected_status: Some(lnk.status.clone()),
                                                        expected_updated_at: lnk.updated_at.clone(),
                                                        conv_id: conv.id.clone(),
                                                    });
                                                }
                                            }
                                        } else if lnk.status == "REJECTED" {
                                            if ui
                                                .add_enabled(can_mutate_360, egui::Button::new(RichText::new("Liên kết lại").size(10.5)))
                                                .on_disabled_hover_text(disabled_360_msg)
                                                .clicked()
                                            {
                                                if let Some(h) = &self.handle {
                                                    let _ = h.cmd_tx.send(DeskCmd::UpdateIdentityLinkStatus {
                                                        link_id: lnk.id.clone(),
                                                        status: "VERIFIED".to_string(),
                                                        expected_status: Some(lnk.status.clone()),
                                                        expected_updated_at: lnk.updated_at.clone(),
                                                        conv_id: conv.id.clone(),
                                                    });
                                                }
                                            }
                                        }
                                    });
                                }
                            }
                        } else {
                            ui.label(
                                RichText::new("Chưa có dữ liệu hồ sơ 360.")
                                    .color(pal.text_muted)
                                    .size(11.3),
                            );
                        }
                        if can_assign_360 {
                            ui.add_space(6.0);
                            egui::CollapsingHeader::new(
                                RichText::new("Liên kết thủ công hội thoại khác")
                                    .color(pal.text_secondary)
                                    .size(11.2),
                            )
                            .id_salt(("desk_manual_link_hdr", &conv.id))
                            .show(ui, |ui| {
                                ui.add_enabled(
                                    can_mutate_360,
                                    egui::TextEdit::singleline(&mut self.manual_link_target_input)
                                        .hint_text("Mã hội thoại đích (VD: conv_...)")
                                        .desired_width(ui.available_width()),
                                )
                                .on_disabled_hover_text(disabled_360_msg);
                                ui.add_space(4.0);
                                ui.add_enabled(
                                    can_mutate_360,
                                    egui::TextEdit::singleline(&mut self.manual_link_note_input)
                                        .hint_text("Ghi chú bằng chứng xác minh...")
                                        .desired_width(ui.available_width()),
                                )
                                .on_disabled_hover_text(disabled_360_msg);
                                ui.add_space(4.0);
                                let can_submit_manual = can_mutate_360
                                    && !self.manual_link_target_input.trim().is_empty()
                                    && !self.manual_link_note_input.trim().is_empty();
                                if ui
                                    .add_enabled(
                                        can_submit_manual,
                                        egui::Button::new(RichText::new("Xác nhận liên kết").size(10.8)),
                                    )
                                    .on_disabled_hover_text(disabled_360_msg)
                                    .clicked()
                                {
                                    let target_id = self.manual_link_target_input.trim().to_string();
                                    let ev_note = self.manual_link_note_input.trim().to_string();
                                    self.manual_link_target_input.clear();
                                    self.manual_link_note_input.clear();
                                    if let Some(h) = &self.handle {
                                        let _ = h.cmd_tx.send(DeskCmd::ProposeIdentityLinks {
                                            conv_id: conv.id.clone(),
                                            target_conv_id: target_id,
                                            evidence_note: ev_note,
                                            verified: true,
                                        });
                                    }
                                }
                            });
                        }
                    });
            });
    }

    fn render_right_catalog(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        ui.horizontal(|ui| {
            let search_w = (ui.available_width() - 54.0).max(100.0);
            let mut trigger = false;
            egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    ui.set_width((search_w - 16.0).max(80.0));
                    ui.horizontal(|ui| {
                        let has_q = !self.catalog_query.is_empty();
                        let edit_w = if has_q {
                            (ui.available_width() - 18.0).max(60.0)
                        } else {
                            ui.available_width().max(60.0)
                        };
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.catalog_query)
                                .frame(egui::Frame::NONE)
                                .hint_text("ThinkPad, XPS, Legion, SKU...")
                                .desired_width(edit_w),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            trigger = true;
                        }
                        if has_q
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").color(pal.text_muted).size(12.5),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                        {
                            self.catalog_query.clear();
                            trigger = true;
                        }
                    });
                });
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Tìm")
                            .strong()
                            .color(pal.primary_fg)
                            .size(11.5),
                    )
                    .fill(pal.primary)
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(44.0, 26.0)),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                trigger = true;
            }
            if trigger {
                if let Some(h) = &self.handle {
                    let _ = h.cmd_tx.send(DeskCmd::SearchCatalog {
                        q: self.catalog_query.clone(),
                    });
                }
            }
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "{} mẫu sẵn hàng (giá chuẩn từ Catalog)",
                self.catalog_items.len()
            ))
            .color(pal.text_muted)
            .size(10.8),
        );
        ui.add_space(5.0);

        let active_cid = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| self.safety.selected_conv_id.as_deref() == Some(c.id.as_str()))
            .map(|c| c.id.clone());
        let can_mutate_sales = self.safety.active_conv.as_ref()
            .is_some_and(|conv| conv.peer_kind != "GROUP" && self.can_tag_conversation(conv));
        let mut insert_quote: Option<(String, String)> = None;
        let mut send_spec_sku: Option<(String, String, Option<i64>, Option<String>)> = None;
        let mut pick_cmp_a: Option<String> = None;
        let mut pick_cmp_b: Option<String> = None;
        let mut pick_ins_sku: Option<String> = None;
        let mut pick_draft_sku: Option<String> = None;
        let mut preview_img_url: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("citilap_desk_catalog_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if self.catalog_items.is_empty() {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Không có mẫu máy phù hợp.")
                                        .color(pal.text_muted)
                                        .size(12.0),
                                );
                            });
                        });
                } else {
                for item in &self.catalog_items {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65)))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(160.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&item.model_name)
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(12.2),
                                );
                                paint_mini_badge(ui, &item.sku, pal.primary_hover, pal);
                            });
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.specs_summary)
                                        .color(pal.text_secondary)
                                        .size(11.0),
                                )
                                .wrap(),
                            );
                            if !item.warranty_note.trim().is_empty() {
                                ui.label(
                                    RichText::new(format!("BH: {}", item.warranty_note.trim()))
                                        .color(pal.text_muted)
                                        .size(10.5),
                                );
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&item.price_display)
                                    .strong()
                                    .color(pal.accent_online)
                                    .size(13.2),
                            );
                            if let Some(cid) = &active_cid {
                                ui.add_space(4.0);
                                let spec_check =
                                    self.safety.check_send_spec_card(cid, &item.sku);
                                let is_sending = self.safety.is_sending(cid);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                    let quote_btn = egui::Button::new(
                                        RichText::new("Chèn giá")
                                            .color(pal.text_primary)
                                            .size(11.0),
                                    )
                                    .fill(pal.bg_hover)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6));
                                    if ui
                                        .add_enabled(!is_sending, quote_btn)
                                        .on_hover_text(
                                            "Chèn báo giá chuẩn từ kho vào khung soạn tin",
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        let mut q = format!(
                                            "{} ({}) — {}\n{}",
                                            item.model_name,
                                            item.sku,
                                            item.price_display,
                                            item.specs_summary
                                        );
                                        if !item.warranty_note.trim().is_empty() {
                                            q.push_str(&format!(
                                                "\nBH: {}",
                                                item.warranty_note.trim()
                                            ));
                                        }
                                        insert_quote = Some((cid.clone(), q));
                                    }
                                    let card_btn = egui::Button::new(
                                        RichText::new("Gửi Spec-Card")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(11.0),
                                    )
                                    .fill(if spec_check.is_ok() {
                                        pal.primary
                                    } else {
                                        pal.primary.gamma_multiply(0.45)
                                    })
                                    .corner_radius(CornerRadius::same(6));
                                    let card_resp = ui
                                        .add_enabled(spec_check.is_ok(), card_btn)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let card_resp = if let Err(ref reason) = spec_check {
                                        card_resp
                                            .on_disabled_hover_text(reason.vietnamese_message())
                                    } else {
                                        card_resp
                                    };
                                    if card_resp.clicked() {
                                        send_spec_sku = Some((
                                            cid.clone(),
                                            item.sku.clone(),
                                            if item.price_vnd > 0 {
                                                Some(item.price_vnd)
                                            } else {
                                                None
                                            },
                                            if item.item_version.trim().is_empty() {
                                                None
                                            } else {
                                                Some(item.item_version.clone())
                                            },
                                        ));
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("SS A")
                                                    .color(pal.text_secondary)
                                                    .size(10.5),
                                            )
                                            .fill(pal.bg_hover)
                                            .corner_radius(CornerRadius::same(5)),
                                        )
                                        .on_hover_text("Chọn làm máy A để so sánh")
                                        .clicked()
                                    {
                                        pick_cmp_a = Some(item.sku.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("SS B")
                                                    .color(pal.text_secondary)
                                                    .size(10.5),
                                            )
                                            .fill(pal.bg_hover)
                                            .corner_radius(CornerRadius::same(5)),
                                        )
                                        .on_hover_text("Chọn làm máy B để so sánh")
                                        .clicked()
                                    {
                                        pick_cmp_b = Some(item.sku.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Trả góp")
                                                    .color(pal.text_secondary)
                                                    .size(10.5),
                                            )
                                            .fill(pal.bg_hover)
                                            .corner_radius(CornerRadius::same(5)),
                                        )
                                        .on_hover_text("Tính trả góp theo hàm nghiệp vụ kho")
                                        .clicked()
                                    {
                                        pick_ins_sku = Some(item.sku.clone());
                                    }
                                    if can_mutate_sales
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Lập đơn nháp")
                                                        .color(pal.text_primary)
                                                        .size(10.5),
                                                )
                                                .fill(pal.bg_hover)
                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                .corner_radius(CornerRadius::same(5)),
                                            )
                                            .on_hover_text("Chọn mã này lập đơn nháp cục bộ")
                                            .clicked()
                                    {
                                        pick_draft_sku = Some(item.sku.clone());
                                    }
                                    let safe_img = item
                                        .image_urls
                                        .iter()
                                        .find(|u| is_safe_https_external_url(u))
                                        .cloned();
                                    if let Some(img_url) = safe_img {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Xem ảnh")
                                                        .color(pal.primary_hover)
                                                        .size(10.5),
                                                )
                                                .fill(pal.bg_hover)
                                                .corner_radius(CornerRadius::same(5)),
                                            )
                                            .on_hover_text("Xem ảnh máy đã kiểm tra HTTPS")
                                            .clicked()
                                        {
                                            preview_img_url = Some(img_url);
                                        }
                                    }
                                });
                            }
                        });
                    ui.add_space(6.0);
                }
                }

                self.render_sales_tools_sections(
                    ui,
                    pal,
                    active_cid.as_deref(),
                    can_mutate_sales,
                    &mut insert_quote,
                );
            });

        if let Some(sku) = pick_cmp_a {
            self.sales_compare_sku_a = sku;
        }
        if let Some(sku) = pick_cmp_b {
            self.sales_compare_sku_b = sku;
        }
        if let Some(sku) = pick_ins_sku {
            self.sales_installment_sku = sku;
        }
        if let Some(sku) = pick_draft_sku {
            self.pick_order_sku(sku);
        }
        if let Some(img_url) = preview_img_url {
            self.open_image_viewer_url(&img_url);
        }

        if let Some((cid, sku, exp_price, exp_ver)) = send_spec_sku {
            match self.safety.prepare_send_spec_card_verified(
                &cid,
                &sku,
                &self.sender_name,
                exp_price,
                exp_ver,
            ) {
                Ok(req) => {
                    let req_id = req.client_request_id.clone();
                    self.dispatch_send_cmd_or_rollback(
                        &cid,
                        DeskCmd::SendSpecCard(req),
                        OutboundActionKind::SpecCard,
                        &req_id,
                    );
                }
                Err(reason) => {
                    self.set_error(reason.vietnamese_message().to_string());
                }
            }
        }

        if let Some((cid, q)) = insert_quote {
            let draft = self.safety.draft_mut(&cid);
            if !draft.text.trim().is_empty() {
                draft.text.push('\n');
            }
            draft.text.push_str(&q);
            self.set_notice("Đã chèn nội dung chuẩn kho vào khung soạn tin (chưa gửi).".to_string());
        }
    }

    fn current_sales_principal_id(&self) -> String {
        self.current_user
            .as_ref()
            .map(|u| u.user_id.clone())
            .unwrap_or_default()
    }

    fn dispatch_refresh_sales_context(&mut self, conv_id: &str) {
        if conv_id.trim().is_empty() || is_native_zalo_conv_id(conv_id) {
            return;
        }
        let req_seq = self.safety.begin_fetch_sales_context();
        let principal_uid = self.current_sales_principal_id();
        if let Some(h) = &self.handle {
            let _ = h.cmd_tx.send(DeskCmd::FetchSalesContext {
                conv_id: conv_id.to_string(),
                request_seq: req_seq,
                principal_user_id: principal_uid,
            });
        }
    }

    fn dispatch_sales_mutation_cmd(&mut self, mut_key: &str, cmd: DeskCmd) -> bool {
        let Some(h) = &self.handle else {
            self.set_error("Chưa kết nối tới tác vụ nền Bridge.".to_string());
            return false;
        };
        if !self.safety.begin_sales_mutation(mut_key) {
            return false;
        }
        if h.cmd_tx.send(cmd).is_err() {
            self.safety.finish_sales_mutation(mut_key);
            self.set_error("Đã mất kết nối tới tác vụ nền Bridge.".to_string());
            return false;
        }
        true
    }

    fn open_image_viewer_url(&mut self, url: &str) {
        if !self.media_access_allowed() { return; }
        if !is_safe_https_external_url(url) {
            self.set_error("URL ảnh không hợp lệ hoặc không an toàn (chặn SSRF).".to_string());
            return;
        }
        let gen_id = self.media_gen.capture();
        if !self.images.contains_key(url) {
            self.images.insert(
                url.to_string(),
                DeskImage::Loading {
                    generation: gen_id,
                },
            );
            if let Some(h) = &self.handle {
                let _ = h.cmd_tx.send(DeskCmd::FetchImage {
                    url: url.to_string(),
                    generation: gen_id,
                });
            }
        }
        self.image_viewer = DeskImageViewerState::open(
            vec![url.to_string()],
            0,
            "Catalog".to_string(),
            String::new(),
        );
    }

    fn render_sales_tools_sections(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        active_cid: Option<&str>,
        can_mutate_sales: bool,
        insert_quote: &mut Option<(String, String)>,
    ) {
        let warn_color = Color32::from_rgb(245, 158, 11);
        if self.catalog_stale {
            egui::Frame::NONE
                .fill(warn_color.gamma_multiply(0.18))
                .stroke(Stroke::new(1.0_f32, warn_color))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Kho máy đang cũ (CATALOG_STALE) — tạm khóa báo giá & xác nhận đơn.")
                            .color(warn_color)
                            .strong()
                            .size(11.0),
                    );
                });
            ui.add_space(6.0);
        }

        if let Some(notice) = self.sales_draft_reconfirm_notice.clone() {
            egui::Frame::NONE
                .fill(warn_color.gamma_multiply(0.18))
                .stroke(Stroke::new(1.0_f32, warn_color))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Cần xác nhận lại giá kho: {}", notice.message))
                            .color(warn_color)
                            .strong()
                            .size(11.0),
                    );
                });
            ui.add_space(6.0);
        }

        egui::CollapsingHeader::new(RichText::new("So sánh 2 máy chuẩn kho").strong().size(11.5))
            .id_salt("desk_p15_compare")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Máy A:").size(11.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_compare_sku_a)
                            .desired_width(110.0)
                            .hint_text("SKU A"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Máy B:").size(11.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_compare_sku_b)
                            .desired_width(110.0)
                            .hint_text("SKU B"),
                    );
                });
                let cmp_ready = !self.catalog_stale
                    && !self.sales_compare_sku_a.trim().is_empty()
                    && !self.sales_compare_sku_b.trim().is_empty();
                if ui
                    .add_enabled(
                        cmp_ready,
                        egui::Button::new(RichText::new("So sánh chuẩn kho").size(11.0))
                            .fill(pal.primary),
                    )
                    .clicked()
                {
                    let seq = self.safety.next_sales_tool_seq();
                    let pa = self
                        .catalog_items
                        .iter()
                        .find(|i| i.sku == self.sales_compare_sku_a.trim())
                        .map(|i| i.price_vnd);
                    let pb = self
                        .catalog_items
                        .iter()
                        .find(|i| i.sku == self.sales_compare_sku_b.trim())
                        .map(|i| i.price_vnd);
                    if let Some(h) = &self.handle {
                        let _ = h.cmd_tx.send(DeskCmd::CompareCatalog {
                            request_seq: seq,
                            sku_a: self.sales_compare_sku_a.trim().to_string(),
                            sku_b: self.sales_compare_sku_b.trim().to_string(),
                            expected_price_a_vnd: pa,
                            expected_price_b_vnd: pb,
                        });
                    }
                }
                if let Some(cmp) = self.sales_compare_result.clone() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&cmp.copy_text)
                                .color(pal.text_secondary)
                                .size(10.8),
                        )
                        .wrap(),
                    );
                    if let Some(cid) = active_cid {
                        if ui
                            .button(RichText::new("Chèn so sánh (Không tự gửi)").size(10.8))
                            .clicked()
                        {
                            *insert_quote = Some((cid.to_string(), cmp.copy_text));
                        }
                    }
                }
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new(RichText::new("Tính trả góp (Hàm nghiệp vụ)").strong().size(11.5))
            .id_salt("desk_p15_installment")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SKU:").size(11.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_installment_sku)
                            .desired_width(110.0)
                            .hint_text("Mã SKU"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Trả trước (%):").size(11.0));
                    ui.add(
                        egui::DragValue::new(&mut self.sales_installment_down_pct)
                            .range(0..=80)
                            .suffix("%"),
                    );
                });
                let ins_ready = !self.catalog_stale && !self.sales_installment_sku.trim().is_empty();
                if ui
                    .add_enabled(
                        ins_ready,
                        egui::Button::new(RichText::new("Tính trả góp").size(11.0))
                            .fill(pal.primary),
                    )
                    .clicked()
                {
                    let seq = self.safety.next_sales_tool_seq();
                    let matched = self
                        .catalog_items
                        .iter()
                        .find(|i| i.sku == self.sales_installment_sku.trim());
                    let exp_price = matched.map(|i| i.price_vnd);
                    let exp_ver = matched
                        .map(|i| i.item_version.clone())
                        .filter(|s| !s.is_empty());
                    if let Some(h) = &self.handle {
                        let _ = h.cmd_tx.send(DeskCmd::CalculateInstallment {
                            request_seq: seq,
                            sku: self.sales_installment_sku.trim().to_string(),
                            down_payment_pct: self.sales_installment_down_pct,
                            terms: vec![3, 6, 9, 12],
                            expected_price_vnd: exp_price,
                            expected_item_version: exp_ver,
                        });
                    }
                }
                if let Some(ins) = self.sales_installment_result.clone() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ins.copy_text)
                                .color(pal.text_secondary)
                                .size(10.8),
                        )
                        .wrap(),
                    );
                    if let Some(cid) = active_cid {
                        if ui
                            .button(RichText::new("Chèn bảng trả góp (Không tự gửi)").size(10.8))
                            .clicked()
                        {
                            *insert_quote = Some((cid.to_string(), ins.copy_text));
                        }
                    }
                }
            });

        ui.add_space(4.0);

        let Some(cid) = active_cid else {
            return;
        };
        if self.safety.active_conv.as_ref().is_some_and(|c| c.id == cid && c.peer_kind == "GROUP") {
            ui.weak("Hội thoại nhóm · Mở chat riêng đã xác minh để tạo đơn.");
            return;
        }
        let active_account_id = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| c.id == cid)
            .map(|c| c.account_id.clone())
            .filter(|s| !s.is_empty());
        let active_handoff_ver = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| c.id == cid)
            .and_then(|c| c.handoff_version);
        let sales_ctx = self.safety.active_sales_context.clone();

        self.render_order_drafts(ui, pal, cid, false);

        ui.add_space(4.0);

        egui::CollapsingHeader::new(
            RichText::new("Bảo hành đã xác minh & Lịch hẹn nội bộ")
                .strong()
                .size(11.5),
        )
        .id_salt("desk_p15_warranty_appt")
        .default_open(true)
        .show(ui, |ui| {
            let warranty_recs = sales_ctx
                .as_ref()
                .map(|c| c.warranty_records.clone())
                .unwrap_or_default();
            let care_recs = sales_ctx
                .as_ref()
                .map(|c| c.post_purchase_care.clone())
                .unwrap_or_default();
            if warranty_recs.is_empty() && care_recs.is_empty() {
                ui.label(
                    RichText::new("Chưa có dữ liệu bảo hành đã xác minh cho khách này.")
                        .color(pal.text_muted)
                        .size(10.5),
                );
            } else {
                for w in &warranty_recs {
                    ui.label(
                        RichText::new(format!(
                            "BH xác minh · Đơn {} {}",
                            if w.order_code.is_empty() {
                                &w.record_id
                            } else {
                                &w.order_code
                            },
                            if w.sku.is_empty() {
                                String::new()
                            } else {
                                format!("({})", w.sku)
                            }
                        ))
                        .strong()
                        .color(pal.accent_online)
                        .size(10.8),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&w.warranty_policy_summary)
                                .color(pal.text_secondary)
                                .size(10.2),
                        )
                        .wrap(),
                    );
                }
                for care in &care_recs {
                    ui.label(
                        RichText::new(format!(
                            "Chăm sóc {}: {} ({})",
                            care.milestone_type, care.status, care.sku
                        ))
                        .color(pal.text_muted)
                        .size(10.2),
                    );
                }
            }

            ui.add_space(6.0);
            let can_manage_appointments = can_mutate_sales
                && sales_ctx.as_ref().is_some_and(|c| c.can_manage_appointments != Some(false));
            if can_manage_appointments {
                ui.label(RichText::new("Đặt lịch hẹn nội bộ (không gửi khách)").strong().size(10.8));
                ui.add(
                    egui::TextEdit::singleline(&mut self.sales_appt_time)
                        .desired_width(ui.available_width())
                        .hint_text("Giờ VN · YYYY-MM-DDTHH:MM"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.sales_appt_location)
                        .desired_width(ui.available_width())
                        .hint_text("Địa điểm / Showroom"),
                );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("desk_p15_appt_purpose")
                        .selected_text(&self.sales_appt_purpose)
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for p in [
                                "TEST_MACHINE",
                                "PICKUP",
                                "WARRANTY_CHECK",
                                "TRADE_IN",
                                "CONSULT",
                            ] {
                                ui.selectable_value(
                                    &mut self.sales_appt_purpose,
                                    p.to_string(),
                                    p,
                                );
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_appt_sku)
                            .desired_width(80.0)
                            .hint_text("SKU"),
                    );
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.sales_appt_note)
                        .desired_width(ui.available_width())
                        .hint_text("Ghi chú lịch hẹn nội bộ..."),
                );
                let appt_key = format!("appt_create:{cid}");
                let appt_busy = self.safety.is_sales_mutation_in_flight(&appt_key);
                let scheduled = crate::citilap_bridge::DeskSalesAppointment::parse_input(&self.sales_appt_time);
                if scheduled.is_none() && !self.sales_appt_time.trim().is_empty() {
                    ui.label("Nhập giờ Việt Nam theo mẫu YYYY-MM-DDTHH:MM.");
                }
                if ui
                    .add_enabled(
                        !appt_busy
                            && self.handle.is_some()
                            && scheduled.is_some()
                            && !self.sales_appt_location.trim().is_empty(),
                        egui::Button::new(RichText::new("Lưu lịch hẹn nội bộ").size(10.8)),
                    )
                    .clicked()
                {
                    let req_seq = self.safety.next_sales_tool_seq();
                    let principal_uid = self.current_sales_principal_id();
                    let req = DeskAppointmentCreateRequest {
                        scheduled_at: scheduled.unwrap_or_default(),
                        location: self.sales_appt_location.trim().to_string(),
                        purpose: self.sales_appt_purpose.clone(),
                        sku: if self.sales_appt_sku.trim().is_empty() {
                            None
                        } else {
                            Some(self.sales_appt_sku.trim().to_string())
                        },
                        note: self.sales_appt_note.clone(),
                        expected_account_id: active_account_id.clone(),
                        expected_assignment_version: active_handoff_ver,
                    };
                    let _ = self.dispatch_sales_mutation_cmd(
                        &appt_key,
                        DeskCmd::CreateAppointment {
                            conv_id: cid.to_string(),
                            request_seq: req_seq,
                            principal_user_id: principal_uid,
                            req: Box::new(req),
                        },
                    );
                }
            }

            let appts = sales_ctx
                .as_ref()
                .map(|c| c.appointments.clone())
                .unwrap_or_default();
            ui.add_space(4.0);
            if appts.is_empty() {
                ui.label(
                    RichText::new("Chưa có lịch hẹn nội bộ.")
                        .color(pal.text_muted)
                        .size(10.5),
                );
            } else {
                for a in appts {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(7))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} · {}", a.purpose_label, a.location))
                                    .strong()
                                    .size(10.8),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    a.vietnam_time(), a.status_label
                                ))
                                .color(pal.text_muted)
                                .size(10.2),
                            );
                            if a.status == "SCHEDULED" && a.internal_only {
                                ui.ctx().request_repaint_after(std::time::Duration::from_secs(15));
                                if let Some(label) = a.local_reminder(chrono::Utc::now().timestamp()) {
                                    ui.label(RichText::new(label).strong().color(pal.primary));
                                }
                            }
                            if can_manage_appointments
                                && a.status == "SCHEDULED"
                                && a.conversation_id == cid
                            {
                                ui.horizontal(|ui| {
                                    let ukey = format!("appt:{cid}:{}", a.id);
                                    let ubusy = self.safety.is_sales_mutation_in_flight(&ukey);
                                    if ui
                                        .add_enabled(!ubusy && self.handle.is_some(), egui::Button::new("Hoàn tất").small())
                                        .clicked()
                                    {
                                        let seq = self.safety.next_sales_tool_seq();
                                        let uid = self.current_sales_principal_id();
                                        let _ = self.dispatch_sales_mutation_cmd(
                                            &ukey,
                                            DeskCmd::UpdateAppointment {
                                                conv_id: cid.to_string(),
                                                appointment_id: a.id.clone(),
                                                request_seq: seq,
                                                principal_user_id: uid,
                                                expected_version: a.version,
                                                status: "COMPLETED".to_string(),
                                                expected_account_id: Some(a.account_id.clone()),
                                            },
                                        );
                                    }
                                    if ui
                                        .add_enabled(!ubusy && self.handle.is_some(), egui::Button::new("Hủy lịch").small())
                                        .clicked()
                                    {
                                        let seq = self.safety.next_sales_tool_seq();
                                        let uid = self.current_sales_principal_id();
                                        let _ = self.dispatch_sales_mutation_cmd(
                                            &ukey,
                                            DeskCmd::UpdateAppointment {
                                                conv_id: cid.to_string(),
                                                appointment_id: a.id.clone(),
                                                request_seq: seq,
                                                principal_user_id: uid,
                                                expected_version: a.version,
                                                status: "CANCELLED".to_string(),
                                                expected_account_id: Some(a.account_id.clone()),
                                            },
                                        );
                                    }
                                });
                            }
                        });
                    ui.add_space(4.0);
                }
            }
        });
    }

    fn render_order_history(&self, ui: &mut egui::Ui, pal: &ThemePalette, conv: &DeskThread) {
        ui.label(RichText::new("Lịch sử đơn · Chỉ xem").strong().color(pal.text_primary));
        let Some(customer) = self.safety.active_customer_360.as_ref().filter(|c| c.conversation_id == conv.id) else {
            ui.weak("Chưa có dữ liệu lịch sử cho hội thoại này.");
            return;
        };
        for linked in [false, true] {
            let rows = customer.order_history(conv, linked);
            if rows.is_empty() {
                if !linked {
                    ui.weak("Chưa có đơn hoặc cơ hội trên kênh này.");
                }
                continue;
            }
            let source = if linked { "Liên kết đã xác minh" } else { "Hội thoại này" };
            egui::CollapsingHeader::new(format!("{source} · {} mục", rows.len()))
                .id_salt(("order_history", &conv.id, linked))
                .default_open(!linked)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(145.0).show(ui, |ui| {
                        for row in rows {
                            let kind = match row.kind.as_str() {
                                "WON_ORDER" => "Đơn đã chốt",
                                "ORDER_CODE" => "Mã đơn",
                                "DEAL" => "Cơ hội",
                                _ => "Khác",
                            };
                            let title = [kind, &row.order_code, &row.sku, &row.stage_key]
                                .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                            ui.label(RichText::new(title).strong().size(11.5));
                            let mut source = format!("{} · {}", row.channel_short, row.account_name);
                            if row.kind != "ORDER_CODE" {
                                if let Ok(ts) = chrono::DateTime::parse_from_rfc3339(&row.updated_at) {
                                    source.push_str(&ts.with_timezone(&chrono::Local).format(" · %d/%m/%Y").to_string());
                                }
                            }
                            ui.weak(source);
                        }
                    });
                });
        }
    }

    fn render_order_drafts(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, cid: &str, in_crm: bool) {
        let warn_color = Color32::from_rgb(245, 158, 11);
        let can_mutate_sales = self.safety.active_conv.as_ref()
            .is_some_and(|c| c.id == cid && self.can_tag_conversation(c));
        let active_account_id = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| c.id == cid)
            .map(|c| c.account_id.clone())
            .filter(|s| !s.is_empty());
        let active_handoff_ver = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| c.id == cid)
            .and_then(|c| c.handoff_version);
        let sales_ctx = self.safety.active_sales_context.clone();

        egui::CollapsingHeader::new(
            RichText::new("Đơn nháp cục bộ (Chưa kết nối ngoài)")
                .strong()
                .size(11.5),
        )
        .id_salt(("desk_p15_order_drafts", cid, in_crm))
        .default_open(!in_crm)
        .show(ui, |ui| {
            ui.label(
                RichText::new("Lưu cục bộ tại Bridge · Không tự đặt hàng, giữ máy hay gửi tin cho khách.")
                    .color(pal.text_muted)
                    .size(10.2),
            );
            if !can_mutate_sales {
                ui.label(
                    RichText::new("Tài khoản chỉ có quyền xem — không thể tạo hoặc xác nhận đơn nháp.")
                        .color(warn_color)
                        .size(10.5),
                );
            } else {
                let editing_id = self.sales_draft_editing_id.clone();
                if let Some(eid) = &editing_id {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Đang sửa đơn nháp: {eid}"))
                                .color(pal.primary_hover)
                                .size(10.5),
                        );
                    });
                }
                if (editing_id.is_some() || self.sales_create_key.is_some())
                    && ui.add_enabled(!self.safety.is_sales_mutation_in_flight(&format!("draft_create:{cid}")),
                        egui::Button::new("Tạo đơn mới").small()).clicked()
                {
                    self.reset_order_form();
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SKU:").size(10.8));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_draft_sku)
                            .desired_width(115.0)
                            .hint_text("Mã CON_HANG"),
                    );
                    ui.label(RichText::new("SL:").size(10.8));
                    ui.add(egui::DragValue::new(&mut self.sales_draft_qty).range(1..=20));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Cọc (đ):").size(10.8));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sales_draft_deposit_input)
                            .desired_width(90.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("desk_p15_pm")
                        .selected_text(&self.sales_draft_payment)
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            for pm in ["COD", "TRANSFER", "CASH", "INSTALLMENT"] {
                                ui.selectable_value(
                                    &mut self.sales_draft_payment,
                                    pm.to_string(),
                                    pm,
                                );
                            }
                        });
                    egui::ComboBox::from_id_salt("desk_p15_dm")
                        .selected_text(&self.sales_draft_delivery)
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            for dm in ["SHOWROOM", "COD", "INNER_CITY"] {
                                ui.selectable_value(
                                    &mut self.sales_draft_delivery,
                                    dm.to_string(),
                                    dm,
                                );
                            }
                        });
                });
                if self.sales_draft_payment == "INSTALLMENT" {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Trả trước:").size(10.5));
                        ui.add(
                            egui::DragValue::new(&mut self.sales_draft_down_pct)
                                .range(0..=80)
                                .suffix("%"),
                        );
                        egui::ComboBox::from_id_salt("desk_p15_ins_m")
                            .selected_text(format!("{}T", self.sales_draft_months))
                            .width(58.0)
                            .show_ui(ui, |ui| {
                                for m in [3_i64, 6, 9, 12] {
                                    ui.selectable_value(
                                        &mut self.sales_draft_months,
                                        m,
                                        format!("{m} tháng"),
                                    );
                                }
                            });
                    });
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.sales_draft_address)
                        .desired_width(ui.available_width())
                        .hint_text("Địa chỉ giao (bắt buộc nếu COD/nội thành)"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.sales_draft_note)
                        .desired_width(ui.available_width())
                        .hint_text("Ghi chú đơn nháp..."),
                );

                let mut_key = match &editing_id {
                    Some(eid) => format!("draft:{cid}:{eid}"),
                    None => format!("draft_create:{cid}"),
                };
                let busy = self.safety.is_sales_mutation_in_flight(&mut_key);
                let matched = self.catalog_items.iter().find(|i| {
                    i.sku == self.sales_draft_sku.trim() && i.status == "CON_HANG"
                        && i.price_vnd > 0 && !i.item_version.is_empty()
                });
                let deposit = matched.and_then(|item| crate::citilap_bridge::checked_draft_deposit(
                    &self.sales_draft_deposit_input, item.price_vnd, self.sales_draft_qty));
                if self.catalog_stale {
                    ui.label(RichText::new("Kho đã cũ. Hãy tải lại kho trước khi lưu.").color(warn_color));
                } else if let Some(item) = matched {
                    ui.label(RichText::new(format!("{} · {}", item.model_name, item.price_display)).strong());
                    if deposit.is_none() {
                        ui.label(RichText::new("Cọc phải là số đồng từ 0 đến tổng đơn.").color(warn_color));
                    }
                } else {
                    ui.label(RichText::new("Chọn mã máy còn hàng trong Kho để kiểm tra giá.").size(11.0));
                    if in_crm && ui.small_button("Chọn máy trong Kho").clicked() {
                        self.right_tab = RightPanelTab::Catalog;
                    }
                }
                let submit_label = if editing_id.is_some() {
                    "Lưu cập nhật nháp"
                } else {
                    "Tạo đơn nháp cục bộ"
                };
                if ui
                    .add_enabled(
                        !busy && !self.catalog_stale && deposit.is_some() && active_account_id.is_some(),
                        egui::Button::new(RichText::new(submit_label).size(11.0))
                            .fill(pal.primary),
                    )
                    .clicked()
                {
                    let Some(deposit_vnd) = deposit else { return };
                    let exp_price = matched.map(|i| i.price_vnd);
                    let exp_ver = matched
                        .map(|i| i.item_version.clone())
                        .filter(|s| !s.is_empty());
                    let (ins_pct, ins_m) = if self.sales_draft_payment == "INSTALLMENT" {
                        (Some(self.sales_draft_down_pct), Some(self.sales_draft_months))
                    } else {
                        (None, None)
                    };
                    if self.handle.is_some() && !self.safety.is_sales_mutation_in_flight(&mut_key) {
                        let req_seq = self.safety.next_sales_tool_seq();
                        let principal_uid = self.current_sales_principal_id();
                        let cmd = if let Some(eid) = editing_id {
                            let Some(current) = sales_ctx
                                .as_ref()
                                .and_then(|c| c.order_drafts.iter().find(|d| d.id == eid
                                    && d.conversation_id == cid && d.status == "DRAFT"
                                    && Some(&d.account_id) == active_account_id.as_ref()))
                                .filter(|d| Some(d.version) == self.sales_edit_version)
                            else {
                                self.set_error("Đơn đã thay đổi hoặc chưa tải xong. Chọn Sửa nháp để xem lại.".into());
                                return;
                            };
                            let req = DeskOrderDraftUpdateRequest {
                                expected_version: current.version,
                                sku: Some(self.sales_draft_sku.trim().to_string()),
                                quantity: Some(self.sales_draft_qty),
                                deposit_vnd: Some(deposit_vnd),
                                payment_method: Some(self.sales_draft_payment.clone()),
                                installment_down_payment_pct: ins_pct,
                                installment_months: ins_m,
                                delivery_mode: Some(self.sales_draft_delivery.clone()),
                                delivery_address: (current.delivery_address != self.sales_draft_address)
                                    .then(|| self.sales_draft_address.clone()),
                                note: (current.note != self.sales_draft_note)
                                    .then(|| self.sales_draft_note.clone()),
                                accept_updated_quote: false,
                                expected_price_vnd: exp_price,
                                expected_account_id: active_account_id.clone(),
                                expected_assignment_version: active_handoff_ver,
                            };
                            DeskCmd::UpdateOrderDraft {
                                conv_id: cid.to_string(),
                                draft_id: eid,
                                request_seq: req_seq,
                                principal_user_id: principal_uid,
                                req: Box::new(req),
                            }
                        } else {
                            if self.sales_create_key.is_none() {
                                let mut bytes = [0u8; 16];
                                if getrandom::fill(&mut bytes).is_err() {
                                    self.set_error("Không tạo được mã chống trùng. Chưa lưu đơn.".into());
                                    return;
                                }
                                self.sales_create_key = Some(format!("desk_{:032x}", u128::from_le_bytes(bytes)));
                            }
                            let Some(key) = self.sales_create_key.clone() else { return };
                            let req = DeskOrderDraftCreateRequest {
                                idempotency_key: key,
                                sku: self.sales_draft_sku.trim().to_string(),
                                quantity: self.sales_draft_qty,
                                deposit_vnd,
                                payment_method: self.sales_draft_payment.clone(),
                                installment_down_payment_pct: ins_pct,
                                installment_months: ins_m,
                                delivery_mode: self.sales_draft_delivery.clone(),
                                delivery_address: self.sales_draft_address.clone(),
                                customer_name: self
                                    .safety
                                    .active_conv
                                    .as_ref()
                                    .map(|c| c.customer_name.clone())
                                    .unwrap_or_default(),
                                customer_phone: String::new(),
                                note: self.sales_draft_note.clone(),
                                expected_price_vnd: exp_price,
                                expected_item_version: exp_ver,
                                expected_account_id: active_account_id.clone(),
                                expected_assignment_version: active_handoff_ver,
                            };
                            DeskCmd::CreateOrderDraft {
                                conv_id: cid.to_string(),
                                request_seq: req_seq,
                                principal_user_id: principal_uid,
                                req: Box::new(req),
                            }
                        };
                        let _ = self.dispatch_sales_mutation_cmd(&mut_key, cmd);
                    }
                }
            }

            ui.add_space(4.0);
            let mut drafts = sales_ctx
                .as_ref()
                .map(|c| c.order_drafts.clone())
                .unwrap_or_default();
            drafts.retain(|d| d.conversation_id == cid && Some(&d.account_id) == active_account_id.as_ref());
            if drafts.is_empty() {
                ui.label(
                    RichText::new("Chưa có đơn nháp cục bộ cho hội thoại này.")
                        .color(pal.text_muted)
                        .size(10.5),
                );
            } else {
                for d in drafts {
                    self.render_single_order_draft_card(
                        ui,
                        pal,
                        cid,
                        &d,
                        can_mutate_sales,
                        active_handoff_ver,
                    );
                    ui.add_space(4.0);
                }
            }
        });

    }

    fn render_single_order_draft_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        cid: &str,
        d: &DeskSalesOrderDraft,
        can_mutate_sales: bool,
        active_handoff_ver: Option<i64>,
    ) {
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.7)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{} · {}", d.sku, d.model_name))
                            .strong()
                            .size(11.2),
                    );
                    let warn_color = Color32::from_rgb(245, 158, 11);
                    let badge_col = match d.status.as_str() {
                        "CONFIRMED_LOCAL" => pal.accent_online,
                        "CANCELLED" => pal.text_muted,
                        _ => warn_color,
                    };
                    paint_mini_badge(ui, &d.status_label, badge_col, pal);
                });
                ui.label(
                    RichText::new(format!(
                        "SL: {} · Giá: {} · Tổng: {} · Cọc: {}đ",
                        d.quantity, d.quoted_price_display, d.total_display, d.deposit_vnd
                    ))
                    .size(10.5),
                );
                ui.label(
                    RichText::new(format!(
                        "Thanh toán: {} · Nhận: {} · Đồng bộ: Chưa kết nối ngoài ({})",
                        d.payment_method, d.delivery_mode, d.remote_sync_status
                    ))
                    .color(pal.text_muted)
                    .size(10.0),
                );
                if d.requires_reconfirmation && d.status == "DRAFT" {
                    let warn_txt = if d.live_quote_status == "QUOTE_CHANGED" {
                        format!(
                            "Giá kho đã thay đổi ({} → {}đ). Cần cập nhật giá mới trước khi xác nhận.",
                            d.quoted_price_display,
                            d.live_price_vnd.unwrap_or(d.quoted_price_vnd)
                        )
                    } else {
                        format!(
                            "Kho đã thay đổi trạng thái ({}). Cần kiểm tra lại.",
                            d.live_quote_status
                        )
                    };
                    ui.label(
                        RichText::new(warn_txt)
                            .color(Color32::from_rgb(245, 158, 11))
                            .strong()
                            .size(10.5),
                    );
                }

                if can_mutate_sales && d.status == "DRAFT" && d.conversation_id == cid {
                    let dkey = format!("draft:{cid}:{}", d.id);
                    let dbusy = self.safety.is_sales_mutation_in_flight(&dkey);
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Sửa nháp").clicked() {
                            self.sales_draft_editing_id = Some(d.id.clone());
                            self.sales_edit_version = Some(d.version);
                            self.sales_draft_sku = d.sku.clone();
                            self.sales_draft_qty = d.quantity;
                            self.sales_draft_deposit_input = d.deposit_vnd.to_string();
                            self.sales_draft_payment = d.payment_method.clone();
                            self.sales_draft_down_pct = d.installment_down_payment_pct.unwrap_or(20);
                            self.sales_draft_months = d.installment_months.unwrap_or(6);
                            self.sales_draft_delivery = d.delivery_mode.clone();
                            self.sales_draft_address = d.delivery_address.clone();
                            self.sales_draft_note = d.note.clone();
                        }
                        if d.requires_reconfirmation
                            && d.live_quote_status == "QUOTE_CHANGED"
                            && d.live_price_vnd.is_some_and(|price| price > 0)
                            && ui
                                .add_enabled(
                                    !dbusy && self.handle.is_some(),
                                    egui::Button::new("Cập nhật giá mới từ kho").small(),
                                )
                                .clicked()
                        {
                            let seq = self.safety.next_sales_tool_seq();
                            let uid = self.current_sales_principal_id();
                            let req = DeskOrderDraftUpdateRequest {
                                expected_version: d.version,
                                accept_updated_quote: true,
                                expected_price_vnd: d.live_price_vnd,
                                expected_account_id: Some(d.account_id.clone()),
                                expected_assignment_version: active_handoff_ver,
                                ..DeskOrderDraftUpdateRequest::default()
                            };
                            let _ = self.dispatch_sales_mutation_cmd(
                                &dkey,
                                DeskCmd::UpdateOrderDraft {
                                    conv_id: cid.to_string(),
                                    draft_id: d.id.clone(),
                                    request_seq: seq,
                                    principal_user_id: uid,
                                    req: Box::new(req),
                                },
                            );
                        }
                        if ui
                            .add_enabled(!dbusy && self.handle.is_some(), egui::Button::new("Hủy nháp").small())
                            .clicked()
                        {
                            let seq = self.safety.next_sales_tool_seq();
                            let uid = self.current_sales_principal_id();
                            let _ = self.dispatch_sales_mutation_cmd(
                                &dkey,
                                DeskCmd::CancelOrderDraft {
                                    conv_id: cid.to_string(),
                                    draft_id: d.id.clone(),
                                    request_seq: seq,
                                    principal_user_id: uid,
                                    expected_version: d.version,
                                    expected_account_id: Some(d.account_id.clone()),
                                },
                            );
                        }
                    });
                    let checked = self
                        .sales_draft_confirm_checked
                        .entry(d.id.clone())
                        .or_insert((d.version, false));
                    if checked.0 != d.version {
                        *checked = (d.version, false);
                    }
                    ui.checkbox(&mut checked.1, "Xác nhận lưu đơn nháp cục bộ");
                    let is_checked = checked.1;
                    if ui
                        .add_enabled(
                            !dbusy
                                && self.handle.is_some()
                                && is_checked
                                && !d.requires_reconfirmation
                                && !self.safety.stop_all
                                && !self.catalog_stale,
                            egui::Button::new(
                                RichText::new("Xác nhận cục bộ")
                                    .strong()
                                    .color(pal.primary_fg)
                                    .size(10.8),
                            )
                            .fill(pal.accent_online),
                        )
                        .clicked()
                    {
                        let idem_key = self.safety.stable_draft_confirm_key(
                            cid,
                            &d.id,
                            d.version,
                            d.quoted_price_vnd,
                        );
                        let seq = self.safety.next_sales_tool_seq();
                        let uid = self.current_sales_principal_id();
                        let req = DeskOrderDraftConfirmRequest {
                            confirm_explicit: true,
                            idempotency_key: idem_key,
                            expected_version: d.version,
                            expected_price_vnd: d.quoted_price_vnd,
                            expected_item_version: if d.catalog_item_version.is_empty() {
                                None
                            } else {
                                Some(d.catalog_item_version.clone())
                            },
                            expected_account_id: Some(d.account_id.clone()),
                            expected_assignment_version: active_handoff_ver,
                        };
                        let _ = self.dispatch_sales_mutation_cmd(
                            &dkey,
                            DeskCmd::ConfirmOrderDraft {
                                conv_id: cid.to_string(),
                                draft_id: d.id.clone(),
                                request_seq: seq,
                                principal_user_id: uid,
                                req: Box::new(req),
                            },
                        );
                    }
                }
            });
    }

    fn render_right_media(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let active_cid = self
            .safety
            .active_conv
            .as_ref()
            .filter(|c| self.safety.selected_conv_id.as_deref() == Some(c.id.as_str()))
            .map(|c| c.id.clone());
        let attach_check = match &active_cid {
            Some(cid) => self.safety.check_attach_media(cid),
            None => Err(DeskSendBlockReason::ActiveThreadMismatch),
        };
        let attached = active_cid
            .as_deref()
            .map(|cid| self.safety.draft(cid).media_asset_ids)
            .unwrap_or_default();
        let is_sending = active_cid
            .as_deref()
            .is_some_and(|cid| self.safety.is_sending(cid));

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Đã chọn: {}/4 ảnh", attached.len()))
                    .color(if attached.is_empty() {
                        pal.text_muted
                    } else {
                        pal.primary_hover
                    })
                    .strong()
                    .size(11.5),
            );
            if !attached.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !is_sending,
                            egui::Button::new(
                                RichText::new("Bỏ chọn hết")
                                    .color(pal.danger_text)
                                    .size(11.0),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        if let Some(cid) = &active_cid {
                            self.safety.draft_mut(cid).media_asset_ids.clear();
                            self.safety.prune_empty_draft(cid);
                        }
                    }
                });
            }
        });
        if let Err(ref reason) = attach_check {
            ui.add_space(3.0);
            ui.label(
                RichText::new(reason.vietnamese_message())
                    .color(pal.text_muted)
                    .size(10.5),
            );
        }
        ui.add_space(5.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            if filter_pill_button(
                ui,
                "Tất cả",
                self.active_media_folder.is_empty(),
                pal.primary,
                pal,
                None,
            )
            .clicked()
            {
                self.active_media_folder.clear();
                if let Some(h) = &self.handle {
                    let _ = h.cmd_tx.send(DeskCmd::FetchMedia {
                        folder_id: String::new(),
                        q: String::new(),
                    });
                }
            }
            let folders = self.media_folders.clone();
            for f in folders {
                let active = self.active_media_folder == f.id;
                if filter_pill_button(ui, &f.name, active, pal.primary, pal, None).clicked() {
                    self.active_media_folder = f.id.clone();
                    if let Some(h) = &self.handle {
                        let _ = h.cmd_tx.send(DeskCmd::FetchMedia {
                            folder_id: f.id,
                            q: String::new(),
                        });
                    }
                }
            }
        });

        ui.add_space(6.0);
        let mut copy_media_img: Option<String> = None;
        let mut save_media_img: Option<String> = None;
        let mut toggle_asset: Option<(String, bool)> = None;
        egui::ScrollArea::vertical()
            .id_salt("citilap_desk_media_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if self.media_assets.is_empty() {
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Chưa có ảnh trong thư mục này")
                                        .strong()
                                        .color(pal.text_primary)
                                        .size(12.0),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Bấm Ảnh trong khung chat để chọn ảnh trên máy.")
                                        .color(pal.text_muted)
                                        .size(11.2),
                                );
                            });
                        });
                    return;
                }

                for asset in &self.media_assets {
                    let already = attached.iter().any(|x| x == &asset.id);
                    let can_toggle = if already {
                        !is_sending
                    } else {
                        attach_check.is_ok()
                    };
                    let stroke = if already {
                        Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.8))
                    } else {
                        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6))
                    };
                    egui::Frame::NONE
                        .fill(if already {
                            pal.bg_selected
                        } else {
                            pal.bg_elevated
                        })
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(160.0));
                            ui.horizontal(|ui| {
                                let url = asset.preferred_fetch_url();
                                let thumb = if !asset.thumb_url.trim().is_empty() { asset.thumb_url.trim().to_string() } else { url.clone() };
                                match desk_picture_with_menu(
                                    ui,
                                    &thumb,
                                    42.0,
                                    false,
                                    &mut self.images,
                                    self.handle.as_ref(),
                                    &self.media_gen,
                                ) {
                                    DeskPictureAction::Open { .. } => {
                                        self.image_viewer = DeskImageViewerState::open(
                                            vec![url],
                                            0,
                                            asset.title.clone(),
                                            String::new(),
                                        );
                                    }
                                    DeskPictureAction::Copy { url: u } => {
                                        copy_media_img = Some(u);
                                    }
                                    DeskPictureAction::Save { url: u } => {
                                        save_media_img = Some(u);
                                    }
                                    DeskPictureAction::None => {}
                                }
                                ui.label(
                                    RichText::new(truncate_chars(&asset.title, 14))
                                        .color(pal.text_primary)
                                        .size(12.0),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let btn_lbl = if already {
                                        "✓ Đã chọn"
                                    } else {
                                        "+ Đính kèm"
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(btn_lbl)
                                            .color(if already {
                                                pal.primary_fg
                                            } else {
                                                pal.text_primary
                                            })
                                            .size(11.0),
                                    )
                                    .fill(if already { pal.primary } else { pal.bg_hover })
                                    .stroke(if already {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, pal.border)
                                    })
                                    .corner_radius(CornerRadius::same(6));
                                    let resp = ui
                                        .add_enabled(can_toggle, btn)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let resp = if !can_toggle {
                                        if let Err(ref reason) = attach_check {
                                            resp.on_disabled_hover_text(reason.vietnamese_message())
                                        } else {
                                            resp
                                        }
                                    } else {
                                        resp
                                    };
                                    if resp.clicked() {
                                        toggle_asset = Some((asset.id.clone(), already));
                                    }
                                });
                            });
                        });
                    ui.add_space(5.0);
                }
            });

        if let Some(u) = copy_media_img {
            self.trigger_copy_image(ui.ctx(), &u);
        }
        if let Some(u) = save_media_img {
            self.trigger_save_image(ui.ctx(), &u);
        }
        if let (Some(cid), Some((asset_id, already))) = (active_cid, toggle_asset) {
            if already {
                self.safety
                    .draft_mut(&cid)
                    .media_asset_ids
                    .retain(|x| x != &asset_id);
                self.safety.prune_empty_draft(&cid);
            } else if let Err(reason) = self.safety.check_attach_media(&cid) {
                self.set_error(reason.vietnamese_message().to_string());
            } else {
                let d = self.safety.draft_mut(&cid);
                if d.media_asset_ids.len() < 4 {
                    if !d.media_asset_ids.iter().any(|x| x == &asset_id) {
                        d.media_asset_ids.push(asset_id);
                    }
                } else {
                    self.set_error("Chỉ đính kèm tối đa 4 ảnh mỗi tin nhắn.".to_string());
                }
            }
        }
    }
}

#[derive(Default)]
struct DeskChatSearch {
    conversation: String,
    query: String,
    selected: String,
    focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MessageIntent { Save, Hide, Reply, Copy, Forward, React(&'static str) }

fn message_toolbar(
    ui: &mut egui::Ui, rect: Rect, outgoing: bool, tile: bool,
    key: Id, saved: bool, quote: bool, text: &str, online: bool, item: &crate::citilap_bridge::DeskMessage,
) -> Option<MessageIntent> {
    let menu = key.with("private");
    let mut picked = None;
    if egui::Popup::is_id_open(ui.ctx(), menu) {
        let copy_allowed = crate::citilap_bridge::message_copy_allowed(text);
        egui::Popup::new(menu, ui.ctx().clone(), rect, ui.layer_id()).open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_max_width(250.0);
                if quote && ui.button("Trả lời").clicked() { picked = Some(MessageIntent::Reply); }
                if online && item.can_forward_text && ui.button("Chuyển tiếp…").clicked() {
                    picked = Some(MessageIntent::Forward);
                }
                if item.can_react && online {
                    ui.small("Thả cảm xúc");
                    let blocked = item.reaction_action.as_ref().is_some_and(|r| matches!(r.status.as_str(),
                        "PENDING" | "LEASED" | "SENDING" | "UNCERTAIN" | "QUARANTINED_RESTORE"));
                    if let Some(r) = &item.reaction_action {
                        let status = match r.status.as_str() {
                            "SUCCEEDED" => "Đã xác nhận",
                            "UNCERTAIN" | "QUARANTINED_RESTORE" => "Chưa rõ kết quả",
                            _ if blocked => "Đang chờ",
                            _ => "Thất bại",
                        };
                        ui.small(format!("Cảm xúc · {status}"));
                    }
                    if !blocked {
                        ui.horizontal_wrapped(|ui| {
                            for icon in ["👍","❤️","😆","😮","😢","😠","clear"] {
                                if ui.button(if icon == "clear" { "Bỏ cảm xúc" } else { icon }).clicked() {
                                    picked = Some(MessageIntent::React(icon));
                                }
                            }
                        });
                    }
                }
                if !item.can_react && matches!(item.content_kind.as_str(), "TEXT" | "IMAGE") {
                    ui.add_enabled(false, egui::Button::new("♡ Thả cảm xúc"))
                        .on_disabled_hover_text("Cần Host hỗ trợ cảm xúc, quyền gửi và tin có đủ mã nguồn Zalo.");
                }
                if copy_allowed && ui.button("Sao chép nội dung").clicked() {
                    picked = Some(MessageIntent::Copy);
                }
                if copy_allowed {
                    ui.add_enabled(false, egui::Button::new("Dịch"))
                        .on_disabled_hover_text("Bridge chưa có dịch vụ dịch được phê duyệt.");
                }
                if ui.button(if saved { "Bỏ lưu riêng" } else { "Lưu riêng trong phiên Desk" }).clicked() {
                    picked = Some(MessageIntent::Save);
                }
                let confirm = menu.with("confirm");
                if ui.data(|d| d.get_temp::<bool>(confirm)).unwrap_or(false) {
                    if ui.button("Xác nhận ẩn và bỏ lưu riêng").clicked() { picked = Some(MessageIntent::Hide); }
                } else if ui.button("Ẩn trong phiên Desk…").clicked() {
                    ui.data_mut(|d| d.insert_temp(confirm, true));
                }
                ui.small("Chỉ áp dụng cho cửa sổ chat này. Không xóa, ghim hay thu hồi trên Zalo.");
                if picked.is_some() { ui.close(); }
            });
        return picked;
    }
    let bounds = ui.clip_rect().intersect(rect);
    if !bounds.is_positive() { return None; }
    let pointer = ui.ctx().pointer_hover_pos()?;
    let width = if quote { 68.0 } else { 38.0 };
    let x = if tile { rect.right() - width - 3.0 }
        else if outgoing { rect.left() - width - 4.0 } else { rect.right() + 4.0 };
    let y = if tile { bounds.top() + 2.0 } else { bounds.center().y - 15.0 };
    let clip = ui.clip_rect();
    let pos = egui::pos2(x.clamp(clip.left(), (clip.right() - width).max(clip.left())),
        y.clamp(clip.top(), (clip.bottom() - 32.0).max(clip.top())));
    let bar = Rect::from_min_size(pos, Vec2::new(width, 32.0));
    let over = bounds.contains(pointer);
    if !over && !(bar.expand(5.0).contains(pointer)
        && ui.ctx().data(|d| d.get_temp::<u64>(key)) == Some(ui.ctx().cumulative_frame_nr().saturating_sub(1))) {
        return None;
    }
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|d| d.insert_temp(key, frame));
    if egui::Popup::is_any_open(ui.ctx()) { return None; }
    let open_menu = |ctx: &egui::Context| {
        ctx.data_mut(|d| d.remove::<bool>(menu.with("confirm")));
        egui::Popup::open_id(ctx, menu);
    };
    if over && ui.input(|i| i.pointer.secondary_clicked()) {
        open_menu(ui.ctx());
        return None;
    }
    egui::Area::new(key.with("actions")).order(egui::Order::Foreground)
        .fixed_pos(pos).movable(false).fade_in(false).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(3).corner_radius(8).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.horizontal(|ui| {
                    let mut icon = |glyph: &str, label: &str| {
                        ui.add_sized([27.0,24.0], egui::Button::new(glyph).frame(false))
                            .on_hover_text(label).clicked()
                    };
                    if quote && icon(lucide::QUOTE, "Trả lời") { picked = Some(MessageIntent::Reply); }
                    if icon("•••", "Thao tác tin nhắn") { open_menu(ui.ctx()); }
                });
            });
        });
    picked
}

enum DeskAlbumTileAction {
    None,
    Expand,
    Open,
    Copy,
    Save,
}

fn request_desk_image_fetch(
    url: &str,
    images: &mut DeskBoundedLru<DeskImage>,
    handle: Option<&DeskBridgeHandle>,
    media_gen: &RequestGeneration,
    retry_failed: bool,
) {
    let should_send = match images.get(url) {
        None => true,
        Some(DeskImage::Failed) => retry_failed,
        Some(DeskImage::Loading { generation }) => !media_gen.is_current(*generation),
        Some(DeskImage::Ready(_)) => false,
    };
    if !should_send {
        return;
    }
    let Some(h) = handle else {
        return;
    };
    let ticket = media_gen.capture();
    if h.cmd_tx
        .send(DeskCmd::FetchImage {
            url: url.to_owned(),
            generation: ticket,
        })
        .is_ok()
    {
        images.insert_preferring_evict(
            url.to_owned(),
            DeskImage::Loading { generation: ticket },
            |v| !matches!(v, DeskImage::Loading { .. }),
        );
    }
}

fn attach_desk_image_context_menu(
    resp: &egui::Response,
    url: &str,
    is_ready: bool,
    out: &mut DeskPictureAction,
) {
    resp.context_menu(|ui| {
        if ui.button("Xem ảnh lớn").clicked() {
            *out = DeskPictureAction::Open {
                url: url.to_owned(),
            };
            ui.close();
        }
        if ui
            .add_enabled(is_ready, egui::Button::new("Sao chép ảnh"))
            .clicked()
        {
            *out = DeskPictureAction::Copy {
                url: url.to_owned(),
            };
            ui.close();
        }
        if ui
            .add_enabled(is_ready, egui::Button::new("Lưu ảnh..."))
            .clicked()
        {
            *out = DeskPictureAction::Save {
                url: url.to_owned(),
            };
            ui.close();
        }
        if is_safe_https_external_url(url) {
            ui.separator();
            ui.hyperlink_to("Mở liên kết gốc", url);
        }
    });
}

fn looks_like_zalo_phone(raw: &str) -> bool {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')'))
        .collect();
    if cleaned.is_empty() {
        return false;
    }
    let digits = cleaned.strip_prefix('+').unwrap_or(&cleaned);
    (8..=15).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}

fn desk_vn_day(ts_ms: i64) -> Option<chrono::NaiveDate> {
    chrono::DateTime::from_timestamp_millis(ts_ms)
        .filter(|_| ts_ms > 0)
        .and_then(|d| d.checked_add_signed(chrono::Duration::hours(7)))
        .map(|d| d.date_naive())
}

pub(crate) fn is_bridge_supported_image_path(path: &std::path::Path) -> bool {
    if !attachments::is_image_path(path) {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

fn is_bridge_supported_file_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| {
            matches!(
                e.as_str(),
                "pdf"
                    | "zip"
                    | "docx"
                    | "xlsx"
                    | "pptx"
                    | "txt"
                    | "csv"
                    | "mp3"
                    | "ogg"
                    | "wav"
                    | "m4a"
                    | "mp4"
                    | "webm"
                    | "gif"
            )
        })
}

fn format_attachment_size(size_bytes: u64) -> String {
    if size_bytes == 0 {
        String::new()
    } else if size_bytes >= 1024 * 1024 {
        format!("{:.1} MB", size_bytes as f64 / (1024.0 * 1024.0))
    } else if size_bytes >= 1024 {
        format!("{} KB", (size_bytes + 512) / 1024)
    } else {
        format!("{size_bytes} B")
    }
}

fn classify_desk_attachment_path(path: &std::path::Path) -> DeskAttachmentSupport {
    if is_bridge_supported_image_path(path) {
        DeskAttachmentSupport::SupportedImage
    } else if is_bridge_supported_file_path(path) {
        DeskAttachmentSupport::SupportedFile
    } else if attachments::is_image_path(path) {
        DeskAttachmentSupport::Unsupported {
            kind: DeskPendingAttachmentKind::Image,
            reason: "Bridge hiện chỉ hỗ trợ ảnh PNG, JPEG hoặc WebP.",
        }
    } else if attachments::is_video_path(path) {
        DeskAttachmentSupport::Unsupported {
            kind: DeskPendingAttachmentKind::Video,
            reason: "Bridge hiện chưa hỗ trợ gửi video trực tiếp.",
        }
    } else {
        DeskAttachmentSupport::Unsupported {
            kind: DeskPendingAttachmentKind::Document,
            reason: "Bridge hiện chưa hỗ trợ gửi tệp đính kèm (chỉ hỗ trợ ảnh PNG, JPEG, WebP).",
        }
    }
}

fn matched_group<'a>(
    conv: &DeskThread, snapshot: &'a NativeZaloSnapshot, connections: &[DeskConnectionInfo],
) -> Option<&'a crate::chat::Thread> {
    if conv.channel_type != "ZALO" || conv.peer_kind != "GROUP" || !snapshot.logged_in { return None; }
    let uin = snapshot.user_uin.trim();
    let id = if let Some((owner, tid)) = parse_native_zalo_conv_id(&conv.id) {
        if owner != uin { return None; }
        tid
    } else {
        let tid = conv.external_thread_id.splitn(3, ':').nth(2)?;
        if !exact_bridge_zalo_match(conv, uin, tid, connections) { return None; }
        tid
    };
    if id.is_empty() || id == "0" || snapshot.hidden_ids.contains(id) { return None; }
    let mut candidates = snapshot.threads.iter().filter(|t| t.id == id);
    let group = candidates.next()?;
    (group.is_group && !group.presentation.hidden && candidates.next().is_none()).then_some(group)
}

fn apply_group_title(row: &mut DeskThread, group: &crate::chat::Thread) {
    let name = group.name.trim();
    if !name.is_empty() && name != group.id && name != format!("Nhóm {}", group.id) {
        row.customer_name = name.to_owned();
    }
}

fn native_album_positions(
    group: &crate::chat::Thread, rows: &[crate::citilap_bridge::DeskMessage],
) -> HashMap<usize, Vec<usize>> {
    let mut result = HashMap::new();
    if rows.len() < 2 || group.messages.len() < 2
        || !rows.windows(2).any(|pair| pair.iter().all(|m| matches!(m.content_kind.as_str(), "IMAGE" | "PHOTO"))) {
        return result;
    }
    let mut ids = HashMap::new();
    for (idx, row) in rows.iter().enumerate() {
        if !row.external_msg_id.is_empty() {
            ids.entry(row.external_msg_id.as_str()).and_modify(|v| *v = None).or_insert(Some(idx));
        }
    }
    let Some(first) = group.messages.iter().position(|m| ids.contains_key(m.id.as_str())) else { return result; };
    let Some(last) = group.messages.iter().rposition(|m| ids.contains_key(m.id.as_str())) else { return result; };
    let photos: Vec<_> = group.messages[first..=last].iter().collect();
    let mut seen = HashSet::new();
    let duplicate: HashSet<_> = photos.iter().filter(|m| !seen.insert(m.id.as_str())).map(|m| m.id.as_str()).collect();
    for (start, len) in messages::album_run_lengths(&photos).into_iter().enumerate() {
        if len < 2 { continue; }
        let album = &photos[start..start + len];
        let mapped: Option<Vec<_>> = album.iter().map(|m| {
            let idx = ids.get(m.id.as_str()).copied().flatten()?;
            let row = &rows[idx];
            (!duplicate.contains(m.id.as_str()) && is_desk_single_photo_for_group(row)
                && row.reply_to.is_none() && m.is_outgoing == (row.sender_origin != "CUSTOMER")
                && !crate::chat::is_vanished_message(m)).then_some((idx, *m))
        }).collect();
        let Some(mapped) = mapped else { continue; };
        let Some(lo) = mapped.iter().map(|(i, _)| *i).min() else { continue; };
        if mapped.iter().any(|(i, _)| *i >= lo + len) { continue; }
        if !rows[lo..lo + len].iter().all(|m| same_desk_message_sender_identity(&rows[lo], m, true)) {
            continue;
        }
        result.insert(lo, messages::album_display_order(&mapped).into_iter().map(|(i, _)| i).collect());
    }
    result
}

fn desk_photo_caption(m: &crate::citilap_bridge::DeskMessage) -> &str {
    let caption = m.caption_text.trim();
    for marker in ["[Hình ảnh]", "[Photo]"] {
        if let Some(rest) = caption.strip_prefix(marker) {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return rest.trim_start();
            }
        }
    }
    caption
}

fn is_desk_single_photo_for_group(m: &crate::citilap_bridge::DeskMessage) -> bool {
    !m.is_recalled
        && matches!(m.content_kind.as_str(), "IMAGE" | "PHOTO")
        && !is_sticker_message(m)
        && m.resolved_image_urls().len() == 1
        && m.delivery_error.trim().is_empty()
        && !matches!(m.delivery_status.as_str(), "failed" | "uncertain" | "blocked")
}

fn desk_photo_album_run_lengths(msgs: &[crate::citilap_bridge::DeskMessage]) -> Vec<usize> {
    desk_photo_album_run_lengths_for_peer(msgs, false)
}

pub fn desk_photo_album_run_lengths_for_peer(
    msgs: &[crate::citilap_bridge::DeskMessage],
    is_group: bool,
) -> Vec<usize> {
    let mut out = vec![1usize; msgs.len()];
    let mut i = 0;
    while i < msgs.len() {
        let first = &msgs[i];
        let Some(group) = first.media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref()) else {
            i += 1;
            continue;
        };
        let len = group.total as usize;
        if len > msgs.len() - i
            || crate::citilap_bridge::DeskMediaMetadata::from_album(Some(group)).is_none()
        {
            i += 1;
            continue;
        }
        let mut captions = 0;
        let mut ids = std::collections::HashSet::new();
        let mut external_ids = std::collections::HashSet::new();
        let mut slots = HashSet::new();
        let complete = msgs[i..i + len].iter().all(|m| {
            captions += usize::from(!desk_photo_caption(m).is_empty());
            let ext_id = m.external_msg_id.trim();
            captions <= 1 && !m.id.is_empty() && ids.insert(m.id.as_str())
                && (ext_id.is_empty() || external_ids.insert(ext_id))
                && is_desk_single_photo_for_group(m) && m.reply_to.is_none()
                && same_desk_message_sender_identity(first, m, is_group)
                && desk_vn_day(first.created_at_ms) == desk_vn_day(m.created_at_ms)
                && m.media_metadata.as_ref().and_then(|mm| mm.album_layout.as_ref())
                    .is_some_and(|g| g.id == group.id && g.total == group.total && g.index < group.total && slots.insert(g.index))
        });
        if complete {
            out[i] = len;
            out[i + 1..i + len].fill(0);
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

fn parse_desk_call_duration_secs(raw: &str) -> Option<u64> {
    if let Some(secs) = raw.find('(').and_then(|open| {
        let rest = &raw[open + 1..];
        let close = rest.find("s)")?;
        rest[..close].trim().parse::<u64>().ok()
    }) {
        return Some(secs);
    }
    for token in raw.split(|c: char| c.is_whitespace() || matches!(c, '·' | ',' | ';' | '(' | ')' | '—' | '-'))
    {
        let clean = token.trim();
        if let Some(secs) = crate::history_sync::parse_colon_duration_secs(clean) {
            return Some(secs);
        }
        if let Some(num) = clean.strip_suffix('s') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(secs) = num.parse::<u64>() {
                    return Some(secs);
                }
            }
        }
    }
    None
}

fn extract_desk_call_card_view(
    msg: &crate::citilap_bridge::DeskMessage,
) -> Option<messages::CallCardView> {
    let primary_text = if !msg.content_text.trim().is_empty() {
        msg.content_text.trim()
    } else {
        msg.caption_text.trim()
    };
    let kind_upper = msg.content_kind.trim().to_ascii_uppercase();
    if let Some(ref call_meta) = msg.call_metadata {
        let lower_status = call_meta.status.trim().to_ascii_lowercase();
        let lower_type = call_meta.call_type.trim().to_ascii_lowercase();
        let lower_dir = call_meta.direction.trim().to_ascii_lowercase();
        let lower_text = primary_text.to_lowercase();
        let is_video = lower_type.contains("video")
            || kind_upper.contains("VIDEO")
            || lower_text.contains("video")
            || primary_text.starts_with("📹");
        let is_incoming = if lower_dir.contains("in") {
            true
        } else if lower_dir.contains("out") {
            false
        } else {
            msg.sender_origin == "CUSTOMER"
        };
        let is_missed_or_failed = matches!(
            lower_status.as_str(),
            "missed" | "declined" | "rejected" | "failed" | "cancelled" | "canceled" | "busy"
                | "no_answer"
        ) || (lower_status.is_empty() && call_meta.duration_seconds == Some(0));
        let title = if is_video {
            if is_incoming {
                if is_missed_or_failed {
                    "Cuộc gọi video nhỡ"
                } else {
                    "Cuộc gọi video đến"
                }
            } else if is_missed_or_failed {
                "Bạn đã hủy"
            } else {
                "Cuộc gọi video đi"
            }
        } else if is_incoming {
            if is_missed_or_failed {
                "Cuộc gọi thoại nhỡ"
            } else {
                "Cuộc gọi thoại đến"
            }
        } else if is_missed_or_failed {
            "Bạn đã hủy"
        } else {
            "Cuộc gọi thoại đi"
        }
        .to_string();
        let dir_prefix = if is_incoming { "Đến ·" } else { "Đi ·" };
        let status_badge = if is_missed_or_failed {
            match lower_status.as_str() {
                "declined" | "rejected" => format!("{dir_prefix} Đã từ chối cuộc gọi"),
                "failed" => format!("{dir_prefix} Cuộc gọi thất bại"),
                "busy" => format!("{dir_prefix} Người nhận đang bận"),
                "cancelled" | "canceled" => format!("{dir_prefix} Đã hủy cuộc gọi"),
                _ if is_incoming => format!("{dir_prefix} Bạn đã bỏ lỡ cuộc gọi này"),
                _ => format!("{dir_prefix} Người nhận không nghe máy"),
            }
        } else {
            match call_meta
                .duration_seconds
                .filter(|&s| s > 0)
                .or_else(|| parse_desk_call_duration_secs(primary_text))
            {
                Some(s) if s >= 3600 => format!(
                    "{dir_prefix} {} giờ {} phút {} giây",
                    s / 3600,
                    (s % 3600) / 60,
                    s % 60
                ),
                Some(s) => format!("{dir_prefix} {} phút {} giây", s / 60, s % 60),
                None if matches!(lower_status.as_str(), "ringing") => {
                    format!("{dir_prefix} Đang đổ chuông")
                }
                None if matches!(lower_status.as_str(), "answered" | "ongoing" | "connected") => {
                    format!("{dir_prefix} Đã kết nối")
                }
                None => format!("{dir_prefix} Đã kết thúc"),
            }
        };
        return Some(messages::CallCardView {
            title,
            status_badge,
            reason: None,
            is_video,
            is_missed_or_failed,
        });
    }
    let explicit_call_kind = matches!(
        kind_upper.as_str(),
        "CALL"
            | "VOICE_CALL"
            | "AUDIO_CALL"
            | "VIDEO_CALL"
            | "CALL_VOICE"
            | "CALL_VIDEO"
            | "CALL_LOG"
            | "MISSED_CALL"
    );
    let proxy = ChatMessage {
        id: if !msg.external_msg_id.trim().is_empty() {
            msg.external_msg_id.trim().to_string()
        } else {
            msg.id.clone()
        },
        is_outgoing: msg.sender_origin != "CUSTOMER",
        text: primary_text.to_string(),
        link_desc: explicit_call_kind.then(|| {
            if kind_upper.contains("VIDEO") {
                "Cuộc gọi video".to_string()
            } else {
                "Cuộc gọi thoại".to_string()
            }
        }),
        ..Default::default()
    };
    if let Some(mut card) = messages::extract_call_card_view(&proxy) {
        if kind_upper.contains("VIDEO") {
            card.is_video = true;
        }
        if kind_upper == "MISSED_CALL" {
            card.is_missed_or_failed = true;
        }
        return Some(card);
    }
    if !explicit_call_kind {
        return None;
    }
    let lower = primary_text.to_lowercase();
    let is_video = kind_upper.contains("VIDEO")
        || lower.contains("video")
        || primary_text.starts_with("📹");
    let is_incoming = msg.sender_origin == "CUSTOMER";
    let secs_opt = parse_desk_call_duration_secs(primary_text);
    let has_missed_keyword = [
        "nhỡ",
        "missed",
        "hủy",
        "cancel",
        "từ chối",
        "declined",
        "rejected",
        "thất bại",
        "failed",
        "không nghe",
        "no answer",
        "bận",
        "busy",
        "gián đoạn",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let is_missed_or_failed =
        kind_upper == "MISSED_CALL" || secs_opt == Some(0) || has_missed_keyword;
    let title = if is_video {
        if is_incoming {
            if is_missed_or_failed {
                "Cuộc gọi video nhỡ"
            } else {
                "Cuộc gọi video đến"
            }
        } else if is_missed_or_failed {
            "Bạn đã hủy"
        } else {
            "Cuộc gọi video đi"
        }
    } else if is_incoming {
        if is_missed_or_failed {
            "Cuộc gọi thoại nhỡ"
        } else {
            "Cuộc gọi thoại đến"
        }
    } else if is_missed_or_failed {
        "Bạn đã hủy"
    } else {
        "Cuộc gọi thoại đi"
    }
    .to_string();
    let dir_prefix = if is_incoming { "Đến ·" } else { "Đi ·" };
    let status_badge = if is_missed_or_failed {
        if lower.contains("declined") || lower.contains("rejected") || lower.contains("từ chối") {
            format!("{dir_prefix} Đã từ chối cuộc gọi")
        } else if lower.contains("failed") || lower.contains("thất bại") {
            format!("{dir_prefix} Cuộc gọi thất bại")
        } else if lower.contains("busy") || lower.contains("bận") {
            format!("{dir_prefix} Người nhận đang bận")
        } else if is_incoming {
            format!("{dir_prefix} Bạn đã bỏ lỡ cuộc gọi này")
        } else {
            format!("{dir_prefix} Người nhận không nghe máy")
        }
    } else {
        match secs_opt {
            Some(s) if s >= 3600 => format!(
                "{dir_prefix} {} giờ {} phút {} giây",
                s / 3600,
                (s % 3600) / 60,
                s % 60
            ),
            Some(s) => format!("{dir_prefix} {} phút {} giây", s / 60, s % 60),
            None => format!("{dir_prefix} Đã kết thúc"),
        }
    };
    Some(messages::CallCardView {
        title,
        status_badge,
        reason: None,
        is_video,
        is_missed_or_failed,
    })
}

fn is_sticker_message(m: &crate::citilap_bridge::DeskMessage) -> bool {
    if m.content_kind.eq_ignore_ascii_case("STICKER") {
        return true;
    }
    if m.attachments
        .iter()
        .any(|a| a.kind.trim().eq_ignore_ascii_case("STICKER"))
    {
        return true;
    }
    m.media_urls.len() == 1
        && m.caption_text.trim().is_empty()
        && m.media_urls[0].contains("/t39.1997-6/")
}

pub fn desk_messages_cluster_together(
    prev: &crate::citilap_bridge::DeskMessage,
    curr: &crate::citilap_bridge::DeskMessage,
    is_group: bool,
) -> bool {
    if !same_desk_message_sender_identity(prev, curr, is_group)
        || prev.is_recalled
        || curr.is_recalled
        || prev.is_pinned
        || curr.is_pinned
        || curr.reply_to.is_some()
        || !prev.delivery_error.trim().is_empty()
        || !curr.delivery_error.trim().is_empty()
    {
        return false;
    }
    if !prev.created_at_vn.is_empty() && prev.created_at_vn == curr.created_at_vn {
        return true;
    }
    prev.created_at_ms > 0
        && curr.created_at_ms > 0
        && (curr.created_at_ms - prev.created_at_ms).abs() <= 90_000
}

fn format_desk_duration_short(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn render_desk_voice_card(
    ui: &mut egui::Ui,
    duration_seconds: Option<u64>,
    size_bytes: Option<u64>,
    url: Option<&str>,
    max_w: f32,
    pal: &ThemePalette,
) {
    let card_w = max_w.clamp(150.0, 260.0);
    egui::Frame::NONE
        .fill(pal.bg_elevated.gamma_multiply(0.92))
        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_max_width(card_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("🎙").size(14.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut meta_parts = Vec::new();
                    if let Some(secs) = duration_seconds.filter(|&s| s > 0) {
                        meta_parts.push(format_desk_duration_short(secs));
                    }
                    if let Some(sz) = size_bytes.filter(|&s| s > 0) {
                        let s = format_attachment_size(sz);
                        if !s.is_empty() {
                            meta_parts.push(s);
                        }
                    }
                    let title = if meta_parts.is_empty() {
                        "Tin nhắn thoại".to_string()
                    } else {
                        format!("Tin nhắn thoại · {}", meta_parts.join(" · "))
                    };
                    ui.label(
                        RichText::new(title)
                            .strong()
                            .color(pal.text_primary)
                            .size(11.5),
                    );
                    if let Some(u) = url.filter(|u| is_safe_https_external_url(u)) {
                        ui.hyperlink_to("▶ Nghe âm thanh", u);
                    }
                });
            });
        });
}

fn utf16_mention(text: &str, pos: usize, len: usize) -> Option<(usize, usize)> {
    fn boundary(text: &str, units: usize) -> Option<usize> {
        let mut remaining = units;
        for (idx, ch) in text.char_indices() {
            if remaining == 0 {
                return Some(idx);
            }
            remaining = remaining.checked_sub(ch.len_utf16())?;
        }
        (remaining == 0).then_some(text.len())
    }
    if !(2..=128).contains(&len) {
        return None;
    }
    let start = boundary(text, pos)?;
    let end = start + boundary(&text[start..], len)?;
    let token = &text[start..end];
    (token.starts_with('@') && !token.contains(['\n', '\r'])
        && !token[1..].contains('@') && token.trim_end() == token
        && !text[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.'))
        .then_some((start, end))
}

fn extract_mention_spans(
    text: &str,
    mentions: &[crate::citilap_bridge::DeskMessageMention],
) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let bytes = text.as_bytes();
    for m in mentions {
        let name = m.name.trim();
        if let Some((start, end)) = utf16_mention(text, m.pos, m.len) {
            if name.is_empty() || text[start..end].trim_start_matches('@') == name.trim_start_matches('@') {
                spans.push((start, end));
                continue;
            }
        }
        if name.is_empty() {
            continue;
        }
        let needle = if name.starts_with('@') {
            name.to_string()
        } else {
            format!("@{name}")
        };
        let mut search_from = 0;
        while let Some(pos) = text[search_from..].find(&needle) {
            let start = search_from + pos;
            let end = start + needle.len();
            let prev_ok = start == 0
                || text[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_' && c != '.');
            if prev_ok {
                spans.push((start, end));
            }
            search_from = end;
        }
    }
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let prev_ok = i == 0
                || text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_' && c != '.');
            if prev_ok && i + 1 < bytes.len() {
                let mut end = i + 1;
                for ch in text[i + 1..].chars() {
                    if ch.is_alphanumeric() || matches!(ch, '_' | '-') {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > i + 1 {
                    spans.push((i, end));
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    if spans.is_empty() {
        return spans;
    }
    spans.sort_by_key(|&(s, e)| (s, std::cmp::Reverse(e)));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in spans {
        if let Some(last) = merged.last_mut() {
            if s < last.1 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

fn render_desk_message_text_with_mentions(
    ui: &mut egui::Ui,
    text: &str,
    mentions: &[crate::citilap_bridge::DeskMessageMention],
    fg: Color32,
    pal: &ThemePalette,
    is_zalo: bool,
) {
    let spans = extract_mention_spans(text, mentions);
    if spans.is_empty() {
        messages::render_chat_markdown_block_opts(ui, text, fg, pal, true, is_zalo);
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    let normal_fmt = egui::TextFormat {
        font_id: FontId::proportional(13.0),
        color: fg,
        ..Default::default()
    };
    let mention_fmt = egui::TextFormat {
        font_id: FontId::proportional(13.0),
        color: pal.primary_hover,
        background: pal.soft_tint(pal.primary),
        ..Default::default()
    };
    let mut cursor = 0;
    for (s, e) in spans {
        if s > cursor {
            job.append(&text[cursor..s], 0.0, normal_fmt.clone());
        }
        job.append(&text[s..e], 0.0, mention_fmt.clone());
        cursor = e;
    }
    if cursor < text.len() {
        job.append(&text[cursor..], 0.0, normal_fmt);
    }
    ui.add(egui::Label::new(job).wrap());
}

fn is_emoji_cluster_lead(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1FAFF}').contains(&c)
        || ('\u{2600}'..='\u{27BF}').contains(&c)
        || matches!(c, '\u{231A}'..='\u{231B}' | '\u{23E9}'..='\u{23F3}' | '\u{23F8}'..='\u{23FA}')
}

fn normalize_emoji_display_spacing(raw: &str) -> std::borrow::Cow<'_, str> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() < 2 {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if let Some(buf) = out.as_mut() {
            buf.push(ch);
        }
        if is_emoji_cluster_lead(ch) {
            let mut j = i + 1;
            while j < chars.len() {
                let nxt = chars[j];
                if matches!(nxt, '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}')
                    || ('\u{1F3FB}'..='\u{1F3FF}').contains(&nxt)
                {
                    if let Some(buf) = out.as_mut() {
                        buf.push(nxt);
                    }
                    j += 1;
                } else if nxt == '\u{200D}' && j + 1 < chars.len() {
                    if let Some(buf) = out.as_mut() {
                        buf.push(nxt);
                        buf.push(chars[j + 1]);
                    }
                    j += 2;
                } else {
                    break;
                }
            }
            if j < chars.len() {
                let after = chars[j];
                if !after.is_whitespace()
                    && !is_emoji_cluster_lead(after)
                    && (after.is_alphanumeric() || matches!(after, '(' | '[' | '"'))
                {
                    let buf = out.get_or_insert_with(|| chars[..j].iter().collect());
                    buf.push(' ');
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    match out {
        Some(s) => std::borrow::Cow::Owned(s),
        None => std::borrow::Cow::Borrowed(raw),
    }
}

fn desk_picture_with_menu(
    ui: &mut egui::Ui,
    url: &str,
    edge: f32,
    is_sticker: bool,
    images: &mut DeskBoundedLru<DeskImage>,
    handle: Option<&DeskBridgeHandle>,
    media_gen: &RequestGeneration,
) -> DeskPictureAction {
    let rounding = CornerRadius::same(if is_sticker { 4 } else { 8 });
    if images.get(url).is_some_and(|v| matches!(v, DeskImage::Ready(_))) {
        images.touch(url);
        if let Some(DeskImage::Ready(ready)) = images.get(url) {
            let [tw, th] = ready.texture.resolution();
            let max_w = edge.max(24.0);
            let max_h = if is_sticker {
                edge.max(24.0)
            } else if edge <= 64.0 {
                edge.max(24.0)
            } else {
                320.0
            };
            let scale = (max_w / (tw.max(1) as f32)).min(max_h / (th.max(1) as f32));
            let fit_size = Vec2::new(
                ((tw.max(1) as f32) * scale).max(24.0).min(max_w),
                ((th.max(1) as f32) * scale).max(24.0).min(max_h),
            );
            let resp = ui
                .add(
                    egui::Image::new(&ready.texture)
                        .fit_to_exact_size(fit_size)
                        .corner_radius(rounding)
                        .sense(Sense::click()),
                )
                .on_hover_text("Phóng to ảnh");
            let mut act = if resp.clicked() {
                DeskPictureAction::Open {
                    url: url.to_owned(),
                }
            } else {
                DeskPictureAction::None
            };
            attach_desk_image_context_menu(&resp, url, true, &mut act);
            return act;
        }
    }
    let size = if edge <= 64.0 {
        Vec2::splat(edge.max(24.0))
    } else if is_sticker {
        Vec2::splat(112.0)
    } else {
        Vec2::new(160.0, 120.0)
    };
    let failed = matches!(images.get(url), Some(DeskImage::Failed));
    let (rect, response) = ui.allocate_exact_size(
        size,
        if failed {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        request_desk_image_fetch(url, images, handle, media_gen, failed && response.clicked());
    }
    ui.painter().rect_filled(rect, rounding, ui.visuals().faint_bg_color);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        if failed { "Thử lại" } else { "Ảnh" },
        FontId::proportional(11.0),
        ui.visuals().weak_text_color(),
    );
    DeskPictureAction::None
}

struct DeskAlbumTileCtx<'a> {
    rect: Option<Rect>,
    images: &'a mut DeskBoundedLru<DeskImage>,
    handle: Option<&'a DeskBridgeHandle>,
    media_gen: &'a RequestGeneration,
    pal: &'a ThemePalette,
}

fn render_desk_album_tile(
    ui: &mut egui::Ui,
    url: &str,
    size: Vec2,
    overflow: Option<usize>,
    tile_ctx: &mut DeskAlbumTileCtx<'_>,
) -> DeskAlbumTileAction {
    let images = &mut *tile_ctx.images;
    let handle = tile_ctx.handle;
    let media_gen = tile_ctx.media_gen;
    let pal = tile_ctx.pal;
    let rounding = CornerRadius::same(6);
    let ready_hit = images.get(url).is_some_and(|v| matches!(v, DeskImage::Ready(_)));
    let (resp, is_ready) = if ready_hit {
        images.touch(url);
        if let Some(DeskImage::Ready(ready)) = images.get(url) {
            let [tw, th] = ready.texture.resolution();
            let uv = cover_uv_for(tw as f32, th as f32, size.x / size.y.max(1.0));
            let r = ui.add(
                egui::Image::new(&ready.texture)
                    .uv(uv)
                    .fit_to_exact_size(size)
                    .maintain_aspect_ratio(false)
                    .corner_radius(rounding)
                    .sense(Sense::click()),
            );
            (r, true)
        } else {
            let (rect, r) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(rect, rounding, pal.bg_input);
            (r, false)
        }
    } else {
        let failed = matches!(images.get(url), Some(DeskImage::Failed));
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        ui.painter().rect_filled(rect, rounding, pal.bg_input);
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0_f32, pal.border.gamma_multiply(0.55)),
            egui::StrokeKind::Middle,
        );
        if overflow.is_none() {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if failed { "Thử lại" } else { "Ảnh" },
                FontId::proportional(11.0),
                pal.text_muted,
            );
        }
        if failed && overflow.is_none() {
            if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Thử tải lại ảnh")
                .clicked()
            {
                request_desk_image_fetch(url, images, handle, media_gen, true);
            }
            return DeskAlbumTileAction::None;
        }
        if ui.is_rect_visible(rect) {
            request_desk_image_fetch(url, images, handle, media_gen, false);
        }
        (r, false)
    };

    tile_ctx.rect = Some(resp.rect);
    if let Some(more) = overflow {
        let alpha = if resp.hovered() { 130 } else { 160 };
        ui.painter().rect_filled(
            resp.rect,
            rounding,
            Color32::from_rgba_unmultiplied(8, 12, 20, alpha),
        );
        ui.painter().text(
            resp.rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("+{more}"),
            FontId::proportional((size.y * 0.28).clamp(16.0, 26.0)),
            Color32::WHITE,
        );
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("Xem thêm {more} ảnh"))
            .clicked()
        {
            return DeskAlbumTileAction::Expand;
        }
        return DeskAlbumTileAction::None;
    }

    if resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            rounding,
            Stroke::new(1.6_f32, pal.primary),
            egui::StrokeKind::Middle,
        );
    }

    let mut menu_act = DeskPictureAction::None;
    attach_desk_image_context_menu(&resp, url, is_ready, &mut menu_act);
    match menu_act {
        DeskPictureAction::Open { .. } => return DeskAlbumTileAction::Open,
        DeskPictureAction::Copy { .. } => return DeskAlbumTileAction::Copy,
        DeskPictureAction::Save { .. } => return DeskAlbumTileAction::Save,
        DeskPictureAction::None => {}
    }

    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Phóng to ảnh")
        .clicked()
    {
        DeskAlbumTileAction::Open
    } else {
        DeskAlbumTileAction::None
    }
}

fn desk_file_badge_colors(ext: &str) -> (Color32, &'static str) {
    match ext {
        "pdf" => (Color32::from_rgb(224, 67, 67), "PDF"),
        "doc" | "docx" | "odt" | "rtf" => (Color32::from_rgb(43, 121, 247), "DOC"),
        "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "csv" | "tsv" => {
            (Color32::from_rgb(33, 163, 102), "XLS")
        }
        "ppt" | "pptx" | "odp" => (Color32::from_rgb(229, 91, 52), "PPT"),
        "zip" | "tar" | "tgz" | "gz" | "zst" => (Color32::from_rgb(217, 155, 38), "ZIP"),
        "svg" | "svgz" => (Color32::from_rgb(139, 92, 246), "SVG"),
        _ => (Color32::from_rgb(100, 116, 139), "FILE"),
    }
}

fn render_desk_file_card(
    ui: &mut egui::Ui,
    filename: &str,
    ext: &str,
    url: &str,
    max_w: f32,
    pal: &ThemePalette,
) -> bool {
    let mut preview_clicked = false;
    let (badge_col, badge_fallback) = desk_file_badge_colors(ext);
    let badge_text = if !ext.is_empty() && ext.len() <= 4 {
        ext.to_ascii_uppercase()
    } else {
        badge_fallback.to_string()
    };
    let can_preview = is_desk_document_previewable(filename, url);
    let card_w = (max_w - 24.0).clamp(180.0_f32.min((max_w - 24.0).max(120.0)), 340.0);
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(card_w);
            ui.horizontal(|ui| {
                let (brect, _) = ui.allocate_exact_size(Vec2::new(38.0, 40.0), Sense::hover());
                ui.painter()
                    .rect_filled(brect, CornerRadius::same(6), badge_col);
                ui.painter().text(
                    brect.center(),
                    egui::Align2::CENTER_CENTER,
                    badge_text,
                    FontId::proportional(10.0),
                    Color32::WHITE,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(truncate_chars(filename, 38))
                                .strong()
                                .color(pal.text_primary)
                                .size(12.0),
                        )
                        .wrap(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if can_preview
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Xem trước")
                                            .strong()
                                            .color(pal.primary_fg)
                                            .size(11.0),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                        {
                            preview_clicked = true;
                        }
                        if is_safe_https_external_url(url) {
                            ui.hyperlink_to("Mở bản gốc", url);
                        }
                    });
                });
            });
        });
    preview_clicked
}

fn toolbar_button(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let fill = if active {
        pal.soft_tint(pal.primary).linear_multiply(1.4)
    } else {
        pal.bg_input_track
    };
    let stroke = if active {
        Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.8))
    } else {
        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8))
    };
    let fg = if active {
        pal.primary_hover
    } else {
        pal.text_primary
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(fg).size(11.5))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 26.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn filter_pill_button(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    accent: Color32,
    pal: &ThemePalette,
    dot_color: Option<Color32>,
) -> egui::Response {
    let fill = if active {
        pal.soft_tint(accent).linear_multiply(1.45)
    } else {
        pal.bg_elevated
    };
    let stroke = if active {
        Stroke::new(1.0_f32, accent.gamma_multiply(0.9))
    } else {
        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.75))
    };
    let text_color = if active { accent } else { pal.text_secondary };

    let font = FontId::proportional(11.3);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, text_color);
    let dot_space = if dot_color.is_some() { 10.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + dot_space + 18.0, 23.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.hovered() && !active {
        pal.bg_hover
    } else {
        fill
    };
    ui.painter().rect(rect, CornerRadius::same(12), bg, stroke, egui::StrokeKind::Middle);
    let mut tx = rect.left() + 9.0;
    if let Some(dc) = dot_color {
        ui.painter()
            .circle_filled(egui::pos2(tx + 3.0, rect.center().y), 3.0, dc);
        tx += 10.0;
    }
    ui.painter().galley(
        egui::pos2(tx, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );
    resp
}

fn kpi_stat_tile(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    count: usize,
    accent: Color32,
    pal: &ThemePalette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if resp.hovered() {
        pal.soft_tint(accent).linear_multiply(1.4)
    } else {
        pal.bg_input
    };
    let stroke = if resp.hovered() {
        Stroke::new(1.0_f32, accent.gamma_multiply(0.8))
    } else {
        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65))
    };
    ui.painter().rect(rect, CornerRadius::same(9), bg, stroke, egui::StrokeKind::Middle);
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 24.0),
        egui::Align2::CENTER_CENTER,
        count.to_string(),
        FontId::proportional(20.0),
        accent,
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 47.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        pal.text_secondary,
    );
    resp
}

fn paint_status_pill(ui: &mut egui::Ui, label: &str, color: Color32, pal: &ThemePalette) {
    egui::Frame::NONE
        .fill(pal.soft_tint(color))
        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(color)))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.0, color);
                ui.label(RichText::new(label).color(color).strong().size(11.0));
            });
        });
}

fn paint_mini_badge(ui: &mut egui::Ui, label: &str, color: Color32, pal: &ThemePalette) {
    egui::Frame::NONE
        .fill(pal.soft_tint(color))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(color).strong().size(10.0));
        });
}

fn paint_inline_tag_badge(
    painter: &egui::Painter,
    x: f32,
    center_y: f32,
    max_x: f32,
    label: &str,
    color: Color32,
    pal: &ThemePalette,
) -> f32 {
    if x >= max_x - 24.0 || label.is_empty() {
        return x;
    }
    let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(9.8), color);
    let bw = galley.size().x + 10.0;
    if x + bw > max_x {
        return x;
    }
    let bh = 16.0;
    let rect = Rect::from_min_size(egui::pos2(x, center_y - bh * 0.5), Vec2::new(bw, bh));
    painter.rect_filled(rect, CornerRadius::same(4), pal.soft_tint(color));
    painter.galley(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
    x + bw + 4.0
}

fn request_desk_avatar_fetch(
    url: &str,
    avatars: &DeskBoundedLru<DeskImage>,
    loading_avatars: &mut HashMap<String, u64>,
    handle: Option<&DeskBridgeHandle>,
    avatar_gen: &RequestGeneration,
) {
    if matches!(avatars.get(url), Some(DeskImage::Ready(_)) | Some(DeskImage::Failed)) {
        return;
    }
    if loading_avatars
        .get(url)
        .is_some_and(|gen_id| avatar_gen.is_current(*gen_id))
    {
        return;
    }
    if loading_avatars.len() >= 24 {
        return;
    }
    let Some(h) = handle else {
        return;
    };
    let ticket = avatar_gen.capture();
    if h.cmd_tx
        .send(DeskCmd::FetchAvatar {
            url: url.to_owned(),
            generation: ticket,
        })
        .is_ok()
    {
        loading_avatars.insert(url.to_owned(), ticket);
    }
}

struct DeskAvatarCtx<'a> {
    avatars: &'a mut DeskBoundedLru<DeskImage>,
    loading_avatars: &'a mut HashMap<String, u64>,
    handle: Option<&'a DeskBridgeHandle>,
    avatar_gen: &'a RequestGeneration,
}

fn paint_desk_avatar_at(
    ui: &mut egui::Ui,
    rect: Rect,
    avatar_url: &str,
    name: &str,
    accent: Color32,
    ctx: &mut DeskAvatarCtx<'_>,
) {
    let radius = rect.width().min(rect.height()) * 0.5;
    let rounding = CornerRadius::same(radius.ceil().clamp(1.0, 255.0) as u8);
    let url = avatar_url.trim();
    if !url.is_empty() && !url.starts_with("multi:") && !url.ends_with("/default") {
        if ctx
            .avatars
            .get(url)
            .is_some_and(|v| matches!(v, DeskImage::Ready(_)))
        {
            ctx.avatars.touch(url);
            if let Some(DeskImage::Ready(ready)) = ctx.avatars.get(url) {
                let [tw, th] = ready.texture.resolution();
                let uv = cover_uv_for(tw as f32, th as f32, 1.0);
                egui::Image::new(&ready.texture)
                    .uv(uv)
                    .fit_to_exact_size(rect.size())
                    .maintain_aspect_ratio(false)
                    .corner_radius(rounding)
                    .paint_at(ui, rect);
                ui.painter().circle_stroke(
                    rect.center(),
                    radius,
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.55)),
                );
                return;
            }
        } else if ui.is_rect_visible(rect) {
            request_desk_avatar_fetch(
                url,
                ctx.avatars,
                ctx.loading_avatars,
                ctx.handle,
                ctx.avatar_gen,
            );
        }
    }
    let painter = ui.painter();
    painter.circle_filled(rect.center(), radius, accent.gamma_multiply(0.24));
    painter.circle_stroke(
        rect.center(),
        radius,
        Stroke::new(1.0_f32, accent.gamma_multiply(0.65)),
    );
    let label = theme::avatar_initials(name);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional((rect.width() * 0.34).clamp(10.0, 14.0)),
        accent,
    );
}

fn render_desk_video_thumb(
    ui: &mut egui::Ui,
    url: &str,
    max_w: f32,
    images: &mut DeskBoundedLru<DeskImage>,
    handle: Option<&DeskBridgeHandle>,
    media_gen: &RequestGeneration,
    pal: &ThemePalette,
) -> DeskPictureAction {
    let rounding = CornerRadius::same(8);
    if images.get(url).is_some_and(|v| matches!(v, DeskImage::Ready(_))) {
        images.touch(url);
        if let Some(DeskImage::Ready(ready)) = images.get(url) {
            let [tw, th] = ready.texture.resolution();
            let aspect = (th.max(1) as f32) / (tw.max(1) as f32);
            let target_w = max_w.clamp(120.0_f32.min(max_w.max(60.0)), 280.0);
            let target_h = (target_w * aspect).clamp(90.0, 220.0);
            let size = Vec2::new(target_w, target_h);
            let uv = cover_uv_for(tw as f32, th as f32, target_w / target_h.max(1.0));
            let resp = ui
                .add(
                    egui::Image::new(&ready.texture)
                        .uv(uv)
                        .fit_to_exact_size(size)
                        .maintain_aspect_ratio(false)
                        .corner_radius(rounding)
                        .sense(Sense::click()),
                )
                .on_hover_text("Xem ảnh xem trước video");
            ui.painter()
                .circle_filled(resp.rect.center(), 18.0, Color32::from_black_alpha(150));
            ui.painter().text(
                resp.rect.center() + Vec2::new(1.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "▶",
                FontId::proportional(14.0),
                Color32::WHITE,
            );
            let mut act = if resp.clicked() {
                DeskPictureAction::Open {
                    url: url.to_owned(),
                }
            } else {
                DeskPictureAction::None
            };
            attach_desk_image_context_menu(&resp, url, true, &mut act);
            return act;
        }
    }
    let failed = matches!(images.get(url), Some(DeskImage::Failed));
    let box_w = max_w.clamp(140.0_f32.min(max_w.max(80.0)), 220.0);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(box_w, 96.0),
        if failed {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    ui.painter().rect_filled(rect, rounding, pal.bg_input);
    ui.painter().rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.65)),
        egui::StrokeKind::Middle,
    );
    if ui.is_rect_visible(rect) {
        request_desk_image_fetch(url, images, handle, media_gen, failed && response.clicked());
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        if failed {
            "Thử lại xem trước video"
        } else {
            "▶ Video"
        },
        FontId::proportional(11.5),
        pal.text_muted,
    );
    DeskPictureAction::None
}

fn paint_avatar_circle(
    ui: &mut egui::Ui,
    avatar_url: &str,
    name: &str,
    accent: Color32,
    diameter: f32,
    ctx: &mut DeskAvatarCtx<'_>,
) {
    let size = Vec2::splat(diameter);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_desk_avatar_at(ui, rect, avatar_url, name, accent, ctx);
}

fn layout_ellipsized_text(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap.max_width = max_w.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

fn format_health_rate(rate: Option<f64>) -> String {
    match rate {
        Some(v) => format!("{:.1}%", v * 100.0),
        None => "—".to_string(),
    }
}

fn format_health_ms(ms: Option<i64>) -> String {
    match ms {
        Some(v) => format!("{v}ms"),
        None => "—".to_string(),
    }
}

fn format_health_seconds(secs: Option<i64>) -> String {
    match secs {
        Some(v) if v >= 3600 => format!("{}h{}m", v / 3600, (v % 3600) / 60),
        Some(v) if v >= 60 => format!("{}m{}s", v / 60, v % 60),
        Some(v) => format!("{v}s"),
        None => "—".to_string(),
    }
}

fn health_state_color(state: &str, pal: &ThemePalette) -> Color32 {
    match state {
        "OK" => pal.accent_online,
        "STALE" | "PARTIAL" | "OFFLINE" => pal.warning,
        "ERROR" | "NEEDS_AUTH" => pal.danger_text,
        "DISABLED" => pal.text_muted,
        _ => pal.text_secondary,
    }
}

fn channel_badge_color(channel_short: &str, pal: &ThemePalette) -> Color32 {
    match channel_short {
        "Zalo" => Color32::from_rgb(0, 132, 255),
        "Fanpage" => Color32::from_rgb(56, 189, 248),
        "Pancake" => Color32::from_rgb(245, 158, 11),
        "Messenger" => Color32::from_rgb(167, 139, 250),
        "TikTok" => Color32::from_rgb(251, 113, 133),
        _ => pal.text_secondary,
    }
}

const MAX_CLIPBOARD_PASTE_BYTES: usize = 64 * 1024;

fn normalize_and_cap_clipboard_text(raw: &str, max_bytes: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_bytes));
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        let mapped = match ch {
            '\0' => continue,
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                }
                '\n'
            }
            other => other,
        };
        if out.len().saturating_add(mapped.len_utf8()) > max_bytes {
            break;
        }
        out.push(mapped);
    }
    out
}

trait DeskTextClipboardBackend {
    fn read_text(&self) -> Option<String>;
    fn write_text(&self, text: &str) -> bool;
}

struct SystemTextClipboard;

impl DeskTextClipboardBackend for SystemTextClipboard {
    fn read_text(&self) -> Option<String> {
        os_text_clipboard::read_text()
    }

    fn write_text(&self, text: &str) -> bool {
        os_text_clipboard::write_text(text)
    }
}

fn win32_paste_chord_down(ctx: &egui::Context) -> Option<bool> {
    #[cfg(target_os = "windows")]
    {
        if !ctx.input(|i| i.focused) {
            return None;
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetAsyncKeyState(v_key: i32) -> i16;
        }
        let (down, modifier_held) = unsafe {
            let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
            let v_key = (GetAsyncKeyState(0x56) as u16 & 0x8000) != 0;
            let shift = (GetAsyncKeyState(0x10) as u16 & 0x8000) != 0;
            let ins = (GetAsyncKeyState(0x2D) as u16 & 0x8000) != 0;
            ((ctrl && v_key) || (shift && ins), ctrl || shift)
        };
        if modifier_held {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        Some(down)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = ctx;
        None
    }
}

#[cfg(target_os = "windows")]
mod os_text_clipboard {
    use std::ffi::c_void;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const MAX_READ_UTF16_UNITS: usize = 512 * 1024;

    #[link(name = "user32")]
    extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *const u8;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalSize(h_mem: *mut c_void) -> usize;
    }

    struct ClipboardOpenGuard;

    impl ClipboardOpenGuard {
        fn open() -> Option<Self> {
            for _ in 0..32 {
                let opened = unsafe { OpenClipboard(std::ptr::null_mut()) };
                if opened != 0 {
                    return Some(Self);
                }
                std::thread::yield_now();
            }
            None
        }
    }

    impl Drop for ClipboardOpenGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    struct GlobalLockGuard {
        handle: *mut c_void,
        ptr: *const u8,
    }

    impl GlobalLockGuard {
        fn lock(handle: *mut c_void) -> Option<Self> {
            let ptr = unsafe { GlobalLock(handle) };
            if ptr.is_null() {
                None
            } else {
                Some(Self { handle, ptr })
            }
        }

        fn ptr(&self) -> *const u8 {
            self.ptr
        }
    }

    impl Drop for GlobalLockGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = GlobalUnlock(self.handle);
            }
        }
    }

    struct GlobalAllocGuard {
        handle: *mut c_void,
    }

    impl GlobalAllocGuard {
        fn alloc(bytes: usize) -> Option<Self> {
            let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) };
            if handle.is_null() {
                None
            } else {
                Some(Self { handle })
            }
        }

        fn handle(&self) -> *mut c_void {
            self.handle
        }

        fn into_transferred(mut self) {
            self.handle = std::ptr::null_mut();
        }
    }

    impl Drop for GlobalAllocGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    let _ = GlobalFree(self.handle);
                }
            }
        }
    }

    pub(super) fn read_text() -> Option<String> {
        let available = unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) };
        if available == 0 {
            return None;
        }
        let _clip = ClipboardOpenGuard::open()?;
        let handle = unsafe { GetClipboardData(CF_UNICODETEXT) };
        if handle.is_null() {
            return None;
        }
        let byte_size = unsafe { GlobalSize(handle) };
        let max_units = (byte_size / std::mem::size_of::<u16>()).min(MAX_READ_UTF16_UNITS);
        if max_units == 0 {
            return None;
        }
        let lock = GlobalLockGuard::lock(handle)?;
        let base = lock.ptr().cast::<u16>();
        let mut units = Vec::with_capacity(max_units.min(1024));
        for idx in 0..max_units {
            let unit = unsafe { std::ptr::read_unaligned(base.add(idx)) };
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        if units.is_empty() {
            None
        } else {
            Some(String::from_utf16_lossy(&units))
        }
    }

    pub(super) fn write_text(text: &str) -> bool {
        let crlf = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\r\n");
        let mut utf16: Vec<u16> = crlf.encode_utf16().collect();
        utf16.push(0);
        let Some(byte_len) = utf16.len().checked_mul(std::mem::size_of::<u16>()) else {
            return false;
        };
        let Some(_clip) = ClipboardOpenGuard::open() else {
            return false;
        };
        if unsafe { EmptyClipboard() } == 0 {
            return false;
        }
        let Some(alloc) = GlobalAllocGuard::alloc(byte_len) else {
            return false;
        };
        {
            let Some(lock) = GlobalLockGuard::lock(alloc.handle()) else {
                return false;
            };
            unsafe {
                std::ptr::copy_nonoverlapping(
                    utf16.as_ptr(),
                    lock.ptr().cast_mut().cast::<u16>(),
                    utf16.len(),
                );
            }
        }
        let transferred = unsafe { SetClipboardData(CF_UNICODETEXT, alloc.handle()) };
        if transferred.is_null() {
            return false;
        }
        alloc.into_transferred();
        true
    }
}

#[cfg(not(target_os = "windows"))]
mod os_text_clipboard {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    const CLIPBOARD_READ_TIMEOUT: Duration = Duration::from_millis(350);
    const MAX_CLIPBOARD_WRITE_BYTES: usize = 512 * 1024;

    fn cap_utf8_prefix(s: &str, max_bytes: usize) -> &str {
        if s.len() <= max_bytes {
            return s;
        }
        let mut end = max_bytes;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        &s[..end]
    }

    fn run_read(program: &str, args: &[&str]) -> Option<String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        };
        let read_limit = (super::MAX_CLIPBOARD_PASTE_BYTES * 2) as u64;
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("desk-clip-read".into())
            .spawn(move || {
                let mut buf = Vec::new();
                let res = stdout.take(read_limit).read_to_end(&mut buf);
                let _ = tx.send(res.map(|_| buf));
            });
        if spawned.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        let bytes = match rx.recv_timeout(CLIPBOARD_READ_TIMEOUT) {
            Ok(Ok(buf)) => buf,
            Ok(Err(_)) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        };
        if (bytes.len() as u64) >= read_limit {
            let _ = child.kill();
            let _ = child.wait();
        } else if !child.wait().is_ok_and(|s| s.success()) {
            return None;
        }
        if bytes.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
    }

    struct ChildKillOnDrop(Option<std::process::Child>);

    impl ChildKillOnDrop {
        fn new(child: std::process::Child) -> Self {
            Self(Some(child))
        }

        fn take_stdin(&mut self) -> Option<std::process::ChildStdin> {
            self.0.as_mut().and_then(|child| child.stdin.take())
        }

        fn finish_after_write(mut self, write_ok: bool) {
            if let Some(mut child) = self.0.take() {
                if !write_ok {
                    let _ = child.kill();
                }
                let _ = child.wait();
            }
        }
    }

    impl Drop for ChildKillOnDrop {
        fn drop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn build_write_task(
        child: ChildKillOnDrop,
        mut stdin: std::process::ChildStdin,
        payload: Vec<u8>,
    ) -> impl FnOnce() {
        move || {
            let write_ok = stdin.write_all(&payload).is_ok();
            drop(stdin);
            child.finish_after_write(write_ok);
        }
    }

    fn run_write(program: &str, args: &[&str], text: &str) -> bool {
        let Ok(child) = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let mut child = ChildKillOnDrop::new(child);
        let payload = cap_utf8_prefix(text, MAX_CLIPBOARD_WRITE_BYTES)
            .as_bytes()
            .to_vec();
        let Some(stdin) = child.take_stdin() else {
            return false;
        };
        let task = build_write_task(child, stdin, payload);
        std::thread::Builder::new()
            .name("desk-clip-write".into())
            .spawn(task)
            .is_ok()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn read_text() -> Option<String> {
        run_read("pbpaste", &[])
    }

    #[cfg(target_os = "macos")]
    pub(super) fn write_text(text: &str) -> bool {
        run_write("pbcopy", &[], text)
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn read_text() -> Option<String> {
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if has_wayland {
            if let Some(text) =
                run_read("wl-paste", &["--no-newline", "--type", "text/plain;charset=utf-8"])
                    .or_else(|| run_read("wl-paste", &["--no-newline", "--type", "text/plain"]))
            {
                return Some(text);
            }
        }
        run_read(
            "xclip",
            &["-selection", "clipboard", "-target", "UTF8_STRING", "-o"],
        )
        .or_else(|| run_read("xclip", &["-selection", "clipboard", "-o"]))
        .or_else(|| run_read("xsel", &["--clipboard", "--output"]))
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn write_text(text: &str) -> bool {
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if has_wayland && run_write("wl-copy", &[], text) {
            return true;
        }
        run_write("xclip", &["-selection", "clipboard", "-i"], text)
            || run_write("xsel", &["--clipboard", "--input"], text)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[cfg(unix)]
        fn assert_reaped(pid: u32) {
            // SAFETY: only query our own helper PID, with no status pointer or blocking wait.
            let result = unsafe { libc::waitpid(pid as libc::pid_t, std::ptr::null_mut(), libc::WNOHANG) };
            let error = std::io::Error::last_os_error();
            assert_eq!(result, -1, "helper was still running or had not been reaped");
            assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
        }

        #[test]
        fn child_guard_kills_and_reaps_when_unstarted_write_task_drops() {
            let mut raw = Command::new("cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn disposable cat helper");
            let mut stdout = raw.stdout.take().expect("piped stdout");
            #[cfg(unix)]
            let pid = raw.id();
            let mut guard = ChildKillOnDrop::new(raw);
            let stdin = guard.take_stdin().expect("piped stdin");
            let task = build_write_task(guard, stdin, b"never-written".to_vec());
            drop(task);
            #[cfg(unix)]
            assert_reaped(pid);
            let mut out = Vec::new();
            stdout.read_to_end(&mut out).expect("read stdout to EOF");
            assert!(out.is_empty(), "unstarted write task must kill child without writing");
        }

        #[test]
        fn write_task_writes_payload_closes_stdin_and_waits_cleanly() {
            let mut raw = Command::new("cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn disposable cat helper");
            let mut stdout = raw.stdout.take().expect("piped stdout");
            #[cfg(unix)]
            let pid = raw.id();
            let mut guard = ChildKillOnDrop::new(raw);
            let stdin = guard.take_stdin().expect("piped stdin");
            let task = build_write_task(guard, stdin, b"xin chao".to_vec());
            task();
            #[cfg(unix)]
            assert_reaped(pid);
            let mut out = Vec::new();
            stdout.read_to_end(&mut out).expect("read echoed bytes");
            assert_eq!(out, b"xin chao");
        }

        #[test]
        fn cap_utf8_prefix_preserves_utf8_boundary() {
            assert_eq!(cap_utf8_prefix("xin chào", 6), "xin ch");
            assert_eq!(cap_utf8_prefix("xin chào", 7), "xin ch");
            assert_eq!(cap_utf8_prefix("xin chào", 8), "xin chà");
        }
    }
}
