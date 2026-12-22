//! CitiLap Omnichannel Desk UI (egui) — unified 1-screen desktop workspace for
//! Zalo, Fanpage Messenger, Pancake, Personal Messenger, and TikTok inside ctdozlite.

use super::*;
use crate::citilap_bridge::{
    build_bridge_reconcile_action, build_bridge_web_root_url,
    build_native_zalo_thread_and_messages, build_unified_threads_with_server_filter,
    can_mutate_crm, collect_live_zalo_push_messages_filtered, collect_recent_zalo_ensure_messages,
    count_unmatched_native_zalo_unread, exact_bridge_zalo_match, format_unresolved_task_summary,
    has_enabled_zalo_ctdozlite_connection, is_desk_document_previewable, is_native_zalo_conv_id,
    is_safe_https_external_url, is_video_thumbnail_url, load_persisted_desk_settings_with_source,
    make_native_zalo_conv_id, mark_known_zalo_messages, merge_desk_threads,
    native_zalo_routing_state, normalize_native_zalo_avatar_url, normalize_sender_name,
    parse_desk_document_preview_if_current, parse_native_zalo_conv_id, resolve_desk_file_name,
    resolve_desk_quote_target_index, resolve_zalo_call_target, sanitize_desk_error_text,
    sanitize_desk_image_filename, same_bridge_origin,
    save_persisted_desk_settings_to_path, LoadedDeskSettings,
    unsafe_bridge_url_vietnamese_error, validate_bridge_base_url, BridgeConfig, DeskAccount,
    DeskBootstrap, DeskBoundedLru, DeskBridgeHandle, DeskCatalogItem, DeskCmd, DeskConnectionInfo,
    DeskDeliveryOutcome, DeskEvent, DeskEventEnvelope, DeskHealthResponse, DeskImageViewerState,
    DeskMediaAsset, DeskMediaFolder, DeskMessagesFetchMode, DeskNote, DeskParsedDocument,
    DeskPostOutcome, DeskSafetyState, DeskSendBlockReason, DeskSseAction, DeskSseFrame, DeskTag,
    DeskThread, DeskEnsuredThreadPage, DeskWhoCounts, DeskZaloCallBlockReason,
    DeskZaloCallContext, DeskZaloCallTarget, DeskZaloDedupCache, DeskZaloPushMessage,
    MessagesLoadedEffect, NativeZaloRoutingState, NativeZaloSnapshot, OutboundActionKind,
    SendResultEffect, ThreadQuery, UncertainReconcileEffect, DEFAULT_DELTA_OVERLAP,
    DESK_QUICK_EMOJIS, DESK_RUNTIME_AVATAR_CACHE_ENTRIES, MAX_AVATAR_CACHE_RAW_BYTES,
    MAX_BRIDGE_THREAD_CACHE_ENTRIES, MAX_DELTA_CATCHUP_STEPS, MAX_IMAGE_CACHE_ENTRIES,
    MAX_IMAGE_CACHE_RAW_BYTES, MAX_PENDING_ZALO_PUSH_MESSAGES, next_fallback_poll_secs,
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

pub(super) struct CitiLapDeskState {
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
    search_query: String,
    unread_only: bool,

    accounts: Vec<DeskAccount>,
    connections: Vec<DeskConnectionInfo>,
    health: Option<DeskHealthResponse>,
    health_loading: bool,
    health_error: String,
    who_counts: DeskWhoCounts,
    bridge_threads: Vec<DeskThread>,
    bridge_thread_cache: DeskBoundedLru<DeskThread>,
    bridge_threads_match_current_query: bool,
    threads: Vec<DeskThread>,
    native_zalo: NativeZaloSnapshot,
    show_more_filters: bool,
    tags: Vec<DeskTag>,
    notes: Vec<DeskNote>,
    preset_tags: Vec<DeskTag>,
    quick_replies: Vec<crate::citilap_bridge::DeskQuickReply>,

    sender_name: String,
    note_input: String,
    note_drafts: HashMap<String, String>,
    order_code_input: String,
    right_tab: RightPanelTab,
    catalog_query: String,
    catalog_items: Vec<DeskCatalogItem>,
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
    media_gen: RequestGeneration,
    avatar_gen: RequestGeneration,
    ensure_zalo_gen: RequestGeneration,
    images: DeskBoundedLru<DeskImage>,
    avatars: DeskBoundedLru<DeskImage>,
    loading_avatars: HashMap<String, u64>,
    pending_threads_refresh: bool,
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
    sse_connected: bool,
    fallback_poll_in_flight: bool,
    fallback_poll_fail_streak: u32,
    next_fallback_poll_at: Option<f64>,
    fallback_recovery_refresh_needed: bool,
    pending_zalo_pushes: std::collections::VecDeque<(String, DeskZaloPushMessage)>,
    zalo_push_retry_attempts: u8,
    next_zalo_push_retry_at: Option<f64>,
    messages_initial_load_failed: bool,
    snap_chat_bottom_conv: Option<String>,
    older_scroll_anchor: Option<(String, String)>,
    image_viewer: Option<DeskImageViewerState>,
    expanded_albums: HashSet<String>,
    doc_viewer: Option<DeskDocViewerState>,
    quote_jump: Option<DeskQuoteJump>,
    emoji_popover_open: bool,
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
    target_msg_id: String,
    highlight_until_secs: f64,
    scroll_pending: bool,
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
pub struct DeskNativeZaloTestHarness {
    state: CitiLapDeskState,
}

#[doc(hidden)]
impl DeskNativeZaloTestHarness {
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
        self.state.safety.stop_all = stop_all;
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

    pub fn render_full_desk_with_zalo_for_test(
        &mut self,
        ui: &mut egui::Ui,
        zalo_logged_in: bool,
        zalo_user_name: &str,
    ) {
        let pal = ThemePalette::dark();
        self.state
            .render_mode_strip(ui, &pal, zalo_logged_in, zalo_user_name);
        self.state.render_panels(ui, &pal);
    }

    pub fn set_who_counts_for_test(&mut self, counts: DeskWhoCounts) {
        self.state.who_counts = counts;
    }

    pub fn seed_catalog_for_test(&mut self, items: Vec<DeskCatalogItem>) {
        self.state.catalog_items = items;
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
        self.state.pending_zalo_pushes.len()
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

impl CitiLapDeskState {
    pub fn new() -> Self {
        Self::with_settings(load_persisted_desk_settings_with_source())
    }

    fn with_settings(loaded: LoadedDeskSettings) -> Self {
        let LoadedDeskSettings {
            cfg,
            sender_name,
            token_from_ambient,
            error,
            path,
            preserve_file,
        } = loaded;
        let (local_evt_tx, local_evt_rx) = channel();
        Self {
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
            search_query: String::new(),
            unread_only: false,
            accounts: Vec::new(),
            connections: Vec::new(),
            health: None,
            health_loading: false,
            health_error: String::new(),
            who_counts: DeskWhoCounts::default(),
            bridge_threads: Vec::new(),
            bridge_thread_cache: DeskBoundedLru::new(MAX_BRIDGE_THREAD_CACHE_ENTRIES),
            bridge_threads_match_current_query: false,
            threads: Vec::new(),
            native_zalo: NativeZaloSnapshot::default(),
            show_more_filters: false,
            tags: Vec::new(),
            notes: Vec::new(),
            preset_tags: Vec::new(),
            quick_replies: Vec::new(),
            sender_name,
            note_input: String::new(),
            note_drafts: HashMap::new(),
            order_code_input: String::new(),
            right_tab: RightPanelTab::Crm,
            catalog_query: String::new(),
            catalog_items: Vec::new(),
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
            media_gen: RequestGeneration::default(),
            avatar_gen: RequestGeneration::default(),
            ensure_zalo_gen: RequestGeneration::default(),
            images: DeskBoundedLru::new(MAX_IMAGE_CACHE_ENTRIES),
            avatars: DeskBoundedLru::new(DESK_RUNTIME_AVATAR_CACHE_ENTRIES),
            loading_avatars: HashMap::new(),
            pending_threads_refresh: false,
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
            sse_connected: false,
            fallback_poll_in_flight: false,
            fallback_poll_fail_streak: 0,
            next_fallback_poll_at: None,
            fallback_recovery_refresh_needed: false,
            pending_zalo_pushes: std::collections::VecDeque::new(),
            zalo_push_retry_attempts: 0,
            next_zalo_push_retry_at: None,
            messages_initial_load_failed: false,
            snap_chat_bottom_conv: None,
            older_scroll_anchor: None,
            image_viewer: None,
            expanded_albums: HashSet::new(),
            doc_viewer: None,
            quote_jump: None,
            emoji_popover_open: false,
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
        }
    }

    fn set_notice(&mut self, msg: String) {
        self.status_banner = msg;
        self.status_banner_expires_at = None;
        self.status_banner_pending_ttl = Some(5.0);
        self.status_is_error = false;
    }

    pub(super) fn set_error(&mut self, msg: String) {
        self.status_banner = msg;
        self.status_banner_expires_at = None;
        self.status_banner_pending_ttl = Some(9.0);
        self.status_is_error = true;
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
            || !self.search_query.trim().is_empty()
            || self.unread_only
    }

    fn rebuild_unified_threads(&mut self) {
        let q = self.current_query(None);
        self.threads = build_unified_threads_with_server_filter(
            &self.bridge_threads,
            &self.native_zalo,
            &self.connections,
            &self.accounts,
            self.safety.stop_all,
            &q,
            self.bridge_threads_match_current_query,
        );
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
        if !conv.avatar_url.trim().is_empty()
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
        if !self.safety.connected || !self.safety.bootstrap_loaded || !self.native_zalo.logged_in {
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
                })
                .is_ok()
            {
                self.auto_bound_uins.insert(clean_uin.clone());
                self.auto_bind_in_flight_uins.insert(clean_uin);
            }
        }
    }

    fn maybe_dispatch_ensure_zalo_thread(&mut self, cid: &str) {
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
        let prev_uin = self.native_zalo.user_uin.trim().to_string();
        let next_uin = snapshot.user_uin.trim().to_string();
        let logged_out_or_switched =
            !snapshot.logged_in || next_uin.is_empty() || (!prev_uin.is_empty() && prev_uin != next_uin);
        if logged_out_or_switched {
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
            self.pending_zalo_pushes.clear();
            self.zalo_push_retry_attempts = 0;
            self.next_zalo_push_retry_at = None;
            self.native_zalo = if snapshot.logged_in && !next_uin.is_empty() {
                snapshot
            } else {
                NativeZaloSnapshot::default()
            };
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
            return;
        }
        self.native_zalo = snapshot;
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
            self.bridge_threads_match_current_query = false;
        }
        self.rebuild_unified_threads();
        let request_seq = self.safety.begin_fetch_threads(filters_changed);
        let query = self.current_query(None);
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

    fn dispatch_full_resync(&mut self) {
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

    fn queue_pending_zalo_pushes(&mut self, uin: &str, messages: Vec<DeskZaloPushMessage>) {
        let clean_uin = uin.trim();
        if clean_uin.is_empty() || messages.is_empty() {
            return;
        }
        let mut seen: HashSet<(String, String, String)> = self
            .pending_zalo_pushes
            .iter()
            .map(|(u, m)| (u.clone(), m.thread_id.clone(), m.msg_id.clone()))
            .collect();
        for msg in messages {
            let key = (clean_uin.to_string(), msg.thread_id.clone(), msg.msg_id.clone());
            if seen.insert(key) {
                self.pending_zalo_pushes.push_back((clean_uin.to_string(), msg));
            }
        }
        while self.pending_zalo_pushes.len() > MAX_PENDING_ZALO_PUSH_MESSAGES {
            if let Some((u, m)) = self.pending_zalo_pushes.pop_front() {
                seen.remove(&(u, m.thread_id, m.msg_id));
            }
        }
    }

    fn flush_pending_zalo_pushes(&mut self) {
        if !self.safety.connected
            || !self.safety.bootstrap_loaded
            || self.cfg.api_token.trim().is_empty()
            || self.pending_zalo_pushes.is_empty()
        {
            return;
        }
        let Some(h) = &self.handle else {
            return;
        };
        let drained: Vec<(String, DeskZaloPushMessage)> =
            self.pending_zalo_pushes.drain(..).collect();
        let mut order: Vec<String> = Vec::new();
        let mut by_uin: HashMap<String, Vec<DeskZaloPushMessage>> = HashMap::new();
        for (uin, msg) in drained {
            if !by_uin.contains_key(&uin) {
                order.push(uin.clone());
            }
            by_uin.entry(uin).or_default().push(msg);
        }
        let mut requeue: Vec<(String, Vec<DeskZaloPushMessage>)> = Vec::new();
        for uin in order {
            if let Some(messages) = by_uin.remove(&uin) {
                if h.cmd_tx
                    .send(DeskCmd::PushZaloEvents {
                        uin: uin.clone(),
                        messages: messages.clone(),
                    })
                    .is_err()
                {
                    requeue.push((uin, messages));
                }
            }
        }
        for (uin, messages) in requeue {
            self.queue_pending_zalo_pushes(&uin, messages);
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
        self.save_current_note_draft();
        self.safety.clear_selection();
        self.media_gen.cancel();
        self.images
            .retain(|_, v| !matches!(v, DeskImage::Loading { .. }));
        self.quote_jump = None;
        self.older_scroll_anchor = None;
        self.snap_chat_bottom_conv = None;
        self.emoji_popover_open = false;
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
        self.note_input.clear();
    }

    fn select_thread(&mut self, cid: String) {
        let switched = self.safety.selected_conv_id.as_deref() != Some(cid.as_str());
        if switched {
            self.save_current_note_draft();
            self.media_gen.cancel();
            self.images
                .retain(|_, v| !matches!(v, DeskImage::Loading { .. }));
            self.quote_jump = None;
            self.older_scroll_anchor = None;
            self.snap_chat_bottom_conv = Some(cid.clone());
            self.emoji_popover_open = false;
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
        let client_request_id = self.safety.pending_uncertain_request_id(&cid);
        if let Some(h) = &self.handle {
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
        if same_origin {
            self.save_current_note_draft();
        } else {
            self.note_drafts.clear();
            self.account_filter.clear();
            self.search_query.clear();
            self.catalog_query.clear();
            self.catalog_items.clear();
            self.media_folders.clear();
            self.media_assets.clear();
            self.active_media_folder.clear();
            self.preset_tags.clear();
            self.quick_replies.clear();
            self.who_counts = DeskWhoCounts::default();
            self.clear_banner();
        }
        self.safety.on_reconfigure_for_origin(&self.cfg.base_url, &next_cfg.base_url);
        self.cfg = next_cfg;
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
        self.sse_connected = false;
        self.fallback_poll_in_flight = false;
        self.fallback_poll_fail_streak = 0;
        self.next_fallback_poll_at = None;
        self.fallback_recovery_refresh_needed = false;
        self.pending_zalo_pushes.clear();
        self.zalo_push_retry_attempts = 0;
        self.next_zalo_push_retry_at = None;
        self.messages_initial_load_failed = false;
        self.snap_chat_bottom_conv = None;
        self.older_scroll_anchor = None;
        self.bridge_threads_match_current_query = false;
        self.note_input.clear();
        self.order_code_input.clear();
        self.config_gen.cancel();
        let next_config_gen = self.config_gen.capture();
        self.media_gen.cancel();
        self.avatar_gen.cancel();
        self.ensure_zalo_gen.cancel();
        self.images.clear();
        self.avatars.clear();
        self.loading_avatars.clear();
        self.pending_threads_refresh = false;
        self.ensuring_native_zalo.clear();
        self.image_viewer = None;
        self.doc_viewer = None;
        self.expanded_albums.clear();
        self.quote_jump = None;
        self.emoji_popover_open = false;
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
            channel: self.channel_filter.clone(),
            peer: self.peer_filter.clone(),
            account_id: self.account_filter.clone(),
            who: self.who_filter.clone(),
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
        if uin.trim().is_empty() {
            return;
        }
        let messages = collect_live_zalo_push_messages_filtered(
            &mut self.zalo_dedup,
            uin,
            updates,
            existing_threads,
            hidden_ids,
        );
        if messages.is_empty() {
            return;
        }
        if self.cfg.api_token.trim().is_empty() {
            self.queue_pending_zalo_pushes(uin, messages);
            return;
        }
        self.ensure_started(ctx);
        if !self.safety.connected || !self.safety.bootstrap_loaded {
            self.queue_pending_zalo_pushes(uin, messages);
            return;
        }
        let sent = self.handle.as_ref().is_some_and(|h| {
            h.cmd_tx
                .send(DeskCmd::PushZaloEvents {
                    uin: uin.trim().to_string(),
                    messages: messages.clone(),
                })
                .is_ok()
        });
        if !sent {
            self.queue_pending_zalo_pushes(uin, messages);
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context, now_secs: f64) {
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
        if !self.pending_zalo_pushes.is_empty()
            && self.safety.connected
            && self.safety.bootstrap_loaded
            && !self.cfg.api_token.trim().is_empty()
        {
            if let Some(due) = self.next_zalo_push_retry_at {
                if now_secs >= due {
                    self.next_zalo_push_retry_at = None;
                    self.flush_pending_zalo_pushes();
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                        (due - now_secs).clamp(0.25, 30.0),
                    ));
                }
            }
        }
        if self.handle.is_some()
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
                    self.images.insert_with_limits(
                        url,
                        next_entry,
                        MAX_IMAGE_CACHE_RAW_BYTES,
                        |v| !matches!(v, DeskImage::Loading { .. }),
                        desk_image_raw_bytes,
                    );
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
                    if thread.avatar_url.trim().is_empty() {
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
                    self.zalo_push_retry_attempts = 0;
                    self.next_zalo_push_retry_at = None;
                    self.flush_pending_zalo_pushes();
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
                DeskEvent::ZaloEventsPushed { uin, .. } => {
                    if self.native_zalo.logged_in
                        && self.native_zalo.user_uin.trim() == uin.trim()
                    {
                        self.zalo_push_retry_attempts = 0;
                        self.next_zalo_push_retry_at = None;
                    }
                }
                DeskEvent::ZaloEventsPushFailed {
                    uin,
                    messages,
                    retryable,
                } => {
                    if !self.native_zalo.logged_in
                        || self.native_zalo.user_uin.trim() != uin.trim()
                    {
                        return;
                    }
                    if retryable && self.zalo_push_retry_attempts < 5 {
                        let attempt = self.zalo_push_retry_attempts;
                        self.zalo_push_retry_attempts =
                            self.zalo_push_retry_attempts.saturating_add(1);
                        self.queue_pending_zalo_pushes(&uin, messages);
                        let delay = next_fallback_poll_secs(false, u32::from(attempt));
                        self.next_zalo_push_retry_at = Some(ctx.input(|i| i.time) + delay);
                    } else if !retryable {
                        self.set_error(
                            "Bridge từ chối gói tin đồng bộ Zalo không hợp lệ.".to_string(),
                        );
                    } else {
                        self.set_error(
                            "Chưa đẩy được tin nhắn Zalo trực tiếp lên Bridge sau nhiều lần thử."
                                .to_string(),
                        );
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
                    };
                    if self.safety.on_sse_frame(&frame) == DeskSseAction::ResyncAll
                        || !self.safety.bootstrap_loaded
                    {
                        self.dispatch_full_resync();
                    }
                    self.zalo_push_retry_attempts = 0;
                    self.next_zalo_push_retry_at = None;
                    self.flush_pending_zalo_pushes();
                }
                DeskEvent::SseDisconnected => {
                    self.sse_connected = false;
                }
                DeskEvent::BootstrapLoaded(boot) => {
                    self.safety.on_bootstrap_loaded(&boot);
                    self.fallback_poll_in_flight = false;
                    if !boot.ok {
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
                        let DeskBootstrap {
                            accounts,
                            connections,
                            preset_tags,
                            quick_replies,
                            ..
                        } = boot;
                        self.accounts = accounts;
                        self.connections = connections;
                        self.preset_tags = preset_tags;
                        self.quick_replies = quick_replies;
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
                        self.zalo_push_retry_attempts = 0;
                        self.next_zalo_push_retry_at = None;
                        self.flush_pending_zalo_pushes();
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
                        self.bridge_threads_match_current_query = true;
                        self.who_counts = response.who_counts;
                        for th in &response.threads {
                            self.bridge_thread_cache.insert(th.id.clone(), th.clone());
                        }
                        merge_desk_threads(&mut self.bridge_threads, response.threads, append);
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
                        if self.pending_threads_refresh {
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
                    if let MessagesLoadedEffect::Applied {
                        detail,
                        mark_read,
                        reconciled,
                    } = self
                        .safety
                        .apply_messages_loaded_with_mode(request_seq, &mode, *detail)
                    {
                        self.messages_initial_load_failed = false;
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
                        if let Some(read_req) = mark_read {
                            if let Some(h) = &self.handle {
                                let _ = h.cmd_tx.send(DeskCmd::MarkRead(read_req));
                            }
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
                            row.is_unread = res.is_unread.unwrap_or(false);
                            row.unread_count = res.unread_count.unwrap_or(0);
                            if res.unread_version.is_some() {
                                row.unread_version = res.unread_version.clone();
                            }
                        }
                        if let Some(mut cached) =
                            self.bridge_thread_cache.get(&res.conv_id).cloned()
                        {
                            cached.is_unread = res.is_unread.unwrap_or(false);
                            cached.unread_count = res.unread_count.unwrap_or(0);
                            if res.unread_version.is_some() {
                                cached.unread_version = res.unread_version.clone();
                            }
                            self.bridge_thread_cache.insert(cached.id.clone(), cached);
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
                            self.dispatch_refresh_active_messages();
                        }
                    } else if res.conflict {
                        self.set_error(
                            "Quyền trả lời đã thay đổi (HTTP 409) — đang tải lại hội thoại."
                                .to_string(),
                        );
                        self.dispatch_fetch_threads(false);
                        if self.safety.selected_conv_id.as_deref() == Some(res.conv_id.as_str()) {
                            self.dispatch_refresh_active_messages();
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
                DeskEvent::CatalogLoaded(items) => {
                    self.catalog_items = items;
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
        let ctx = ui.ctx().clone();
        let now_secs = ctx.input(|i| i.time);
        self.poll_events(&ctx, now_secs);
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
                                RichText::new("CitiLap Desk")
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
                            if validate_bridge_base_url(&self.cfg.base_url).is_err() {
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

                        if self.who_counts.unread > 0
                            && (width >= 1360.0
                                || (!zalo_logged_in && width >= 1040.0)
                                || (zalo_logged_in && (1060.0..1240.0).contains(&width)))
                        {
                            paint_status_pill(
                                ui,
                                &format!("Chưa đọc: {}", self.who_counts.unread),
                                pal.primary_hover,
                                pal,
                            );
                        }

                        if self.who_counts.you > 0
                            && (width >= 1480.0 || (!zalo_logged_in && width >= 1180.0))
                        {
                            paint_status_pill(
                                ui,
                                &format!("Cần bạn: {}", self.who_counts.you),
                                pal.danger_text,
                                pal,
                            );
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
                                    .on_hover_text("Tìm kiếm số điện thoại Zalo & Kết bạn")
                                    .clicked()
                                {
                                    self.pending_zalo_actions.push(
                                        DeskNativeZaloAction::OpenPhoneLookup {
                                            initial_phone: self.search_query.trim().to_string(),
                                            auto_submit: looks_like_zalo_phone(&self.search_query),
                                        },
                                    );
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
                            if width >= 760.0 {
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
        resolve_zalo_call_target(&DeskZaloCallContext {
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
        })
    }

    pub(super) fn total_unread(&self) -> Option<usize> {
        if self.mode != DeskWorkspaceMode::Omnichannel {
            return None;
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

    fn trigger_copy_image(&mut self, ctx: &egui::Context, url: &str) {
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
                match attachments::write_image_bytes_to_clipboard(&raw) {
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

    fn trigger_save_image(&mut self, ctx: &egui::Context, url: &str) {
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

    fn queue_images(&mut self, cid: &str, paths: Vec<std::path::PathBuf>) {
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
            if !attachments::is_image_path(&path) {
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

    pub fn render_workspace(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        self.ensure_started(ui.ctx());
        let ctx = ui.ctx().clone();
        let backend = SystemTextClipboard;
        let win32_down = win32_paste_chord_down(&ctx);
        self.sync_os_clipboard_paste_input_with(&ctx, win32_down, &backend);
        self.render_panels(ui, pal);
        self.mirror_copy_text_output_with(&ctx, &backend);
    }

    fn render_panels(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = ui.ctx().clone();
        let w = ui.available_rect_before_wrap().width();
        let narrow = w < 800.0;
        let wide = w >= 1120.0;
        if !narrow {
            egui::Panel::left("citilap_desk_sidebar")
                .resizable(true)
                .default_size(320.0)
                .size_range(280.0..=(w * 0.34).clamp(280.0, 400.0))
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin::same(10)),
                )
                .show(ui, |ui| self.render_sidebar(ui, pal));
        }
        if wide {
            egui::Panel::right("citilap_desk_crm")
                .resizable(true)
                .default_size(300.0)
                .size_range(270.0..=(w * 0.27).clamp(270.0, 380.0))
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
                if narrow && self.safety.selected_conv_id.is_none() {
                    self.render_sidebar(ui, pal);
                    return;
                }
                if !wide {
                    ui.horizontal(|ui| {
                        if narrow && ui.button("‹ Hội thoại").clicked() {
                            self.deselect_active_thread();
                        }
                        if ui.button("Khách hàng · Kho · Ảnh").clicked() {
                            self.show_details = !self.show_details;
                        }
                    });
                }
                self.render_chat_center(ui, pal);
            });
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
        if self.show_health {
            self.render_health_window(&ctx, pal);
        }
    }

    fn render_image_viewer_window(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.image_viewer.take() else {
            return;
        };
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
                                        "SSE: Kết nối {} · Kết nối lại {} · Đồng bộ lại {} · Tràn {}",
                                        h.sse.active_subscribers,
                                        h.sse.reconnect_count,
                                        h.sse.resync_count,
                                        h.sse.overflow_count,
                                    ))
                                    .color(pal.text_secondary)
                                    .size(11.2),
                                );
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
        egui::Window::new("Cấu hình CitiLap Desk")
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
                        .hint_text("http://127.0.0.1:8080")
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
                ui.label(
                    RichText::new("API Token (ADMIN_API_TOKEN)")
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

    fn render_sidebar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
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
        let query_phone_candidate = self.native_zalo.logged_in
            && looks_like_zalo_phone(&self.search_query);
        let search_phone_trim = self.search_query.trim().to_string();

        ui.horizontal(|ui| {
            let unread_w = 72.0;
            let phone_btn_w = if self.native_zalo.logged_in && ui.available_width() >= 270.0 {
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
                                query_changed = true;
                            }
                        }
                        resp
                    })
                    .inner
                })
                .inner;
            if search_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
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
                        .on_hover_text("Tìm kiếm số điện thoại Zalo & Kết bạn")
                        .clicked()
                {
                    open_phone_lookup_query = Some(search_phone_trim.clone());
                }
            });
        });

        if query_phone_candidate {
            ui.add_space(5.0);
            let btn_lbl = format!("🔍 Tra cứu SĐT Zalo & Kết bạn: {search_phone_trim}");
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
            let auto = looks_like_zalo_phone(&q_phone);
            self.pending_zalo_actions
                .push(DeskNativeZaloAction::OpenPhoneLookup {
                    initial_phone: q_phone,
                    auto_submit: auto,
                });
        }

        ui.add_space(7.0);

        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        ui.horizontal_wrapped(|ui| {
            for (code, label, dot) in [
                ("", "Tất cả", None),
                ("ZALO", "Zalo", Some(channel_badge_color("Zalo", pal))),
                (
                    "FANPAGE",
                    "Fanpage",
                    Some(channel_badge_color("Fanpage", pal)),
                ),
                (
                    "PERSONAL",
                    "FB cá nhân",
                    Some(channel_badge_color("Messenger", pal)),
                ),
                (
                    "PANCAKE",
                    "Pancake",
                    Some(channel_badge_color("Pancake", pal)),
                ),
                ("TIKTOK", "TikTok", Some(channel_badge_color("TikTok", pal))),
            ] {
                let active = self.channel_filter == code;
                let accent = dot.unwrap_or(pal.primary);
                if filter_pill_button(ui, label, active, accent, pal, dot).clicked() {
                    self.channel_filter = code.to_string();
                    query_changed = true;
                }
            }
        });

        ui.add_space(7.0);

        let queue_items: [(&str, String, Color32); 4] = [
            ("", "Tất cả".to_string(), pal.primary),
            (
                "you",
                format!("Cần bạn ({})", self.who_counts.you),
                pal.danger_text,
            ),
            (
                "ai",
                format!("AI ({})", self.who_counts.ai),
                Color32::from_rgb(56, 189, 248),
            ),
            (
                "owner",
                format!("Sale ({})", self.who_counts.owner),
                pal.accent_online,
            ),
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (code, label, accent) in &queue_items {
                let active = self.who_filter == *code;
                if filter_pill_button(ui, label, active, *accent, pal, None).clicked() {
                    self.who_filter = (*code).to_string();
                    query_changed = true;
                }
            }
            let has_secondary = !self.account_filter.is_empty()
                || !self.peer_filter.is_empty()
                || !self.handoff_filter.is_empty()
                || !self.outcome_filter.is_empty();
            if ui.available_width() < 520.0 {
                let toggle_lbl = if self.show_more_filters {
                    "Ẩn lọc"
                } else if has_secondary {
                    "Lọc thêm •"
                } else {
                    "Lọc thêm"
                };
                if filter_pill_button(
                    ui,
                    toggle_lbl,
                    self.show_more_filters || has_secondary,
                    pal.primary,
                    pal,
                    None,
                )
                .clicked()
                {
                    self.show_more_filters = !self.show_more_filters;
                }
            }
        });

        let show_secondary_filters = ui.available_width() >= 520.0
            || self.show_more_filters
            || !self.account_filter.is_empty()
            || !self.peer_filter.is_empty()
            || !self.handoff_filter.is_empty()
            || !self.outcome_filter.is_empty();

        if show_secondary_filters {
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let acc_label = if self.account_filter.is_empty() {
                    "Tài khoản: Tất cả".to_string()
                } else {
                    let name = self
                        .accounts
                        .iter()
                        .find(|a| a.id == self.account_filter)
                        .map(|a| a.name.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&self.account_filter);
                    format!("TK: {}", truncate_chars(name, 14))
                };
                egui::ComboBox::from_id_salt("citilap_desk_filter_account")
                    .selected_text(RichText::new(acc_label).size(10.8))
                    .width(126.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.account_filter, String::new(), "Tất cả")
                            .changed()
                        {
                            query_changed = true;
                        }
                        for acc in &self.accounts {
                            let lbl = if acc.name.is_empty() {
                                acc.id.as_str()
                            } else {
                                acc.name.as_str()
                            };
                            if ui
                                .selectable_value(&mut self.account_filter, acc.id.clone(), lbl)
                                .changed()
                            {
                                query_changed = true;
                            }
                        }
                    });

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
        }

        if query_changed {
            self.dispatch_fetch_threads(true);
        }

        ui.add_space(6.0);

        let has_filters = self.has_active_filters();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} hội thoại", self.threads.len()))
                    .color(pal.text_muted)
                    .size(11.0),
            );
            if has_filters {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
        let threads_loading_more = self.safety.threads_loading_more;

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

                for t in &self.threads {
                    let is_sel = selected_id.as_deref() == Some(t.id.as_str());
                    let (row_rect, raw_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                    let row_resp = raw_resp.on_hover_cursor(egui::CursorIcon::PointingHand);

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
                    } else if row_resp.hovered() {
                        Stroke::new(1.0_f32, pal.border)
                    } else {
                        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.45))
                    };
                    painter.rect(row_rect, CornerRadius::same(8), bg, border_stroke, egui::StrokeKind::Middle);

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
                    let preview_raw = if t.last_message_text.trim().is_empty() {
                        "(Chưa có nội dung)"
                    } else {
                        t.last_message_text.trim()
                    };
                    let origin = match t.last_sender_origin.as_str() {
                        "CUSTOMER" | "" => "", "AI" => "AI · ", _ => "Sale · ",
                    };
                    let preview_one_line = format!("{origin}{}", preview_raw.replace(['\r', '\n'], " "));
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

                    if row_resp.clicked() {
                        select_conv = Some(t.id.clone());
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
            self.select_thread(cid);
        }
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

        let Some(conv) = self.safety.active_conv.clone() else {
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

        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.75)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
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
                        34.0,
                        &mut avatar_ctx,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width().max(110.0));
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(truncate_chars(&conv.customer_name, 24))
                                    .strong()
                                    .color(pal.text_primary)
                                    .size(14.5),
                            );
                            paint_mini_badge(ui, &conv.channel_short, ch_color, pal);
                        });
                        ui.label(
                            RichText::new(if conv.account_name.is_empty() {
                                "Chưa rõ tài khoản".to_string()
                            } else {
                                format!("Tài khoản: {}", conv.account_name)
                            })
                            .color(pal.text_muted)
                            .size(11.0),
                        );
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    if conv.channel_type == "ZALO" && conv.peer_kind != "GROUP" {
                        let call_check = self.resolve_selected_zalo_call_target(
                            self.native_zalo.logged_in,
                            &self.native_zalo.user_uin,
                            self.native_account_switch_in_flight,
                            self.native_has_active_call,
                            &self.native_zalo.hidden_ids,
                        );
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
                            if let Ok(target) = call_check {
                                self.pending_zalo_actions
                                    .push(DeskNativeZaloAction::StartCall {
                                        partner_id: target.partner_id,
                                        partner_name: target.partner_name,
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

        let has_quote = !self.safety.draft(&conv.id).reply_to_id.is_empty();
        let has_media = !self.safety.draft(&conv.id).media_asset_ids.is_empty();
        let composer_reserve =
            118.0 + if has_quote { 28.0 } else { 0.0 } + if has_media { 46.0 } else { 0.0 };
        let stream_h = (ui.available_height() - composer_reserve - 10.0).max(1.0);

        let now_secs = ui.ctx().input(|i| i.time);
        if self
            .quote_jump
            .as_ref()
            .is_some_and(|j| j.conv_id != conv.id || (!j.scroll_pending && now_secs >= j.highlight_until_secs))
        {
            self.quote_jump = None;
        }
        let force_snap = self.snap_chat_bottom_conv.as_deref() == Some(conv.id.as_str());
        let older_anchor_id = self
            .older_scroll_anchor
            .as_ref()
            .filter(|(cid, _)| cid == &conv.id)
            .map(|(_, mid)| mid.clone());
        let jump_active = self
            .quote_jump
            .as_ref()
            .is_some_and(|j| j.conv_id == conv.id)
            || older_anchor_id.is_some();
        let active_jump_target = self
            .quote_jump
            .as_ref()
            .filter(|j| j.conv_id == conv.id)
            .map(|j| (j.target_msg_id.clone(), j.highlight_until_secs, j.scroll_pending));

        let mut load_older_clicked = false;
        let mut quote = None;
        let mut quote_jump_req: Option<String> = None;
        let mut quote_missing_notice = false;
        let mut scrolled_jump_target = false;
        let mut scrolled_older_anchor = false;
        let mut open_album_req: Option<(Vec<String>, usize, String, String)> = None;
        let mut copy_image_req: Option<String> = None;
        let mut save_image_req: Option<String> = None;
        let mut expand_album_toggle: Option<(String, bool)> = None;
        let mut open_doc_req: Option<(String, String, String)> = None;

        ui.add_space(6.0);
        workspace::render_chat_stream_frame(
            ui,
            workspace::ChatStreamFrameOpts {
                central_rect: ui.available_rect_before_wrap(),
                thread_id: &conv.id,
                msg_area_height: stream_h,
                force_snap,
                jump_active,
            },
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

                let max_bubble_w = (ui.available_width() * 0.76).min(560.0);
                let msg_slice = &self.safety.active_messages;
                let mut last_day = None;
                for (msg_idx, m) in msg_slice.iter().enumerate() {
                    let day = chrono::DateTime::from_timestamp_millis(m.created_at_ms)
                        .filter(|_| m.created_at_ms > 0)
                        .and_then(|d| d.checked_add_signed(chrono::Duration::hours(7)))
                        .map(|d| d.date_naive());
                    let prev_day = if msg_idx > 0 { last_day } else { None };
                    if day != last_day {
                        if let Some(d) = day {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(d.format("%d/%m/%Y").to_string())
                                        .small()
                                        .color(pal.text_muted),
                                );
                            });
                            ui.add_space(6.0);
                        }
                        last_day = day;
                    }
                    let clustered_with_prev = msg_idx > 0
                        && day == prev_day
                        && messages_cluster_together(&msg_slice[msg_idx - 1], m);
                    let next_day = msg_slice.get(msg_idx + 1).and_then(|nm| {
                        chrono::DateTime::from_timestamp_millis(nm.created_at_ms)
                            .filter(|_| nm.created_at_ms > 0)
                            .and_then(|d| d.checked_add_signed(chrono::Duration::hours(7)))
                            .map(|d| d.date_naive())
                    });
                    let clustered_with_next = msg_slice
                        .get(msg_idx + 1)
                        .is_some_and(|nm| next_day == day && messages_cluster_together(m, nm));
                    let is_out = m.sender_origin != "CUSTOMER";
                    let is_bare_sticker = is_sticker_message(m)
                        && m.delivery_error.trim().is_empty()
                        && m.reply_to.is_none();
                    let layout = if is_out {
                        Layout::right_to_left(Align::TOP)
                    } else {
                        Layout::left_to_right(Align::TOP)
                    };
                    let (is_highlighted, scroll_here, fade_alpha) = match &active_jump_target {
                        Some((tid, until, pending)) if tid == &m.id => {
                            let rem = (*until - now_secs).max(0.0);
                            let alpha = ((rem / 1.8) as f32).clamp(0.0, 1.0);
                            (*until > now_secs || *pending, *pending, alpha)
                        }
                        _ => (false, false, 0.0),
                    };
                    if is_highlighted {
                        ui.ctx().request_repaint();
                    }
                    ui.with_layout(layout, |ui| {
                        let bg = if is_bare_sticker {
                            Color32::TRANSPARENT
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
                        } else if is_bare_sticker {
                            Stroke::NONE
                        } else if is_out {
                            Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.25))
                        } else {
                            Stroke::new(1.0_f32, pal.bubble_in_border)
                        };
                        let inner_margin = if is_bare_sticker {
                            Margin::symmetric(2, 2)
                        } else {
                            Margin::symmetric(12, 8)
                        };
                        let bubble_resp = egui::Frame::NONE
                            .fill(bg)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(inner_margin)
                            .show(ui, |ui| {
                                ui.set_max_width(max_bubble_w);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    if !clustered_with_prev {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {}",
                                                m.sender_name, m.created_at_vn
                                            ))
                                            .color(meta)
                                            .size(10.5),
                                        );
                                    }
                                    if let Some(reference) = &m.reply_to {
                                        let target_idx = resolve_desk_quote_target_index(
                                            &self.safety.active_messages,
                                            reference,
                                        );
                                        let original = target_idx
                                            .and_then(|idx| self.safety.active_messages.get(idx))
                                            .map(|p| p.content_text.as_str())
                                            .unwrap_or("Tin trước đó");
                                        let quote_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "Trả lời · {}",
                                                        truncate_chars(original, 72)
                                                    ))
                                                    .italics()
                                                    .small()
                                                    .color(if target_idx.is_some() {
                                                        pal.primary_hover
                                                    } else {
                                                        meta
                                                    }),
                                                )
                                                .sense(Sense::click()),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .on_hover_text("Bấm để nhảy tới tin gốc");
                                        if quote_resp.clicked() {
                                            if let Some(idx) = target_idx {
                                                if let Some(target_msg) =
                                                    self.safety.active_messages.get(idx)
                                                {
                                                    quote_jump_req = Some(target_msg.id.clone());
                                                }
                                            } else {
                                                quote_missing_notice = true;
                                            }
                                        }
                                    }
                                    let text = if m.media_urls.is_empty() {
                                        &m.content_text
                                    } else {
                                        &m.caption_text
                                    };
                                    if !text.trim().is_empty() {
                                        let display_text = normalize_emoji_display_spacing(text);
                                        messages::render_chat_markdown_block_opts(
                                            ui,
                                            &display_text,
                                            fg,
                                            pal,
                                            true,
                                            conv.channel_type == "ZALO",
                                        );
                                    }
                                    let is_album = m.media_urls.len() >= 2
                                        && matches!(
                                            m.content_kind.as_str(),
                                            "IMAGE" | "IMAGE_LIST" | "PHOTO"
                                        );
                                    if is_album {
                                        let expanded = self.expanded_albums.contains(&m.id);
                                        let max_grid_w = (max_bubble_w - 24.0).max(120.0);
                                        let total = m.media_urls.len();
                                        let grid_w = album_grid_width(total, max_grid_w);
                                        let (shown, hidden) = visible_tiles(total, expanded);
                                        let collapsible = collapse_limit(total).is_some();
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("{total} ảnh"))
                                                    .color(meta)
                                                    .strong()
                                                    .size(11.0),
                                            );
                                            if expanded
                                                && collapsible
                                                && ui.small_button("Thu gọn").clicked()
                                            {
                                                expand_album_toggle = Some((m.id.clone(), false));
                                            }
                                        });
                                        let old_spacing = ui.spacing().item_spacing;
                                        ui.spacing_mut().item_spacing = Vec2::splat(ALBUM_GAP);
                                        let mut next_idx = 0usize;
                                        for cols in album_row_plan(shown, album_columns(total)) {
                                            let h = row_height(cols, grid_w);
                                            let widths = row_tile_widths(cols, grid_w);
                                            ui.horizontal(|ui| {
                                                for w in widths {
                                                    if let Some(url) = m.media_urls.get(next_idx) {
                                                        let overflow = (next_idx + 1 == shown
                                                            && hidden > 0)
                                                            .then_some(hidden);
                                                        let tile_idx = next_idx;
                                                        let size = Vec2::new(w.max(24.0), h.max(24.0));
                                                        let mut tile_ctx = DeskAlbumTileCtx {
                                                            images: &mut self.images,
                                                            handle: self.handle.as_ref(),
                                                            media_gen: &self.media_gen,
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
                                                                expand_album_toggle =
                                                                    Some((m.id.clone(), true));
                                                            }
                                                            DeskAlbumTileAction::Open => {
                                                                open_album_req = Some((
                                                                    m.media_urls.clone(),
                                                                    tile_idx,
                                                                    m.sender_name.clone(),
                                                                    m.created_at_vn.clone(),
                                                                ));
                                                            }
                                                            DeskAlbumTileAction::Copy => {
                                                                copy_image_req = Some(url.clone());
                                                            }
                                                            DeskAlbumTileAction::Save => {
                                                                save_image_req = Some(url.clone());
                                                            }
                                                            DeskAlbumTileAction::None => {}
                                                        }
                                                    }
                                                    next_idx += 1;
                                                }
                                            });
                                        }
                                        ui.spacing_mut().item_spacing = old_spacing;
                                    } else if m.content_kind == "VIDEO" {
                                        let thumb_url = m
                                            .media_urls
                                            .iter()
                                            .find(|u| is_video_thumbnail_url(u))
                                            .map(String::as_str);
                                        let video_link = m
                                            .media_urls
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
                                                max_bubble_w.min(280.0),
                                                &mut self.images,
                                                self.handle.as_ref(),
                                                &self.media_gen,
                                                pal,
                                            ) {
                                                DeskPictureAction::Open { url: u } => {
                                                    open_album_req = Some((
                                                        vec![u],
                                                        0,
                                                        m.sender_name.clone(),
                                                        m.created_at_vn.clone(),
                                                    ));
                                                }
                                                DeskPictureAction::Copy { url: u } => {
                                                    copy_image_req = Some(u);
                                                }
                                                DeskPictureAction::Save { url: u } => {
                                                    save_image_req = Some(u);
                                                }
                                                DeskPictureAction::None => {}
                                            }
                                        }
                                        if let Some(v_url) = video_link {
                                            ui.hyperlink_to("Mở video", v_url);
                                        }
                                    } else {
                                        for url in &m.media_urls {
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
                                                    open_doc_req =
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
                                                    max_bubble_w.min(280.0)
                                                };
                                                match desk_picture_with_menu(
                                                    ui,
                                                    url,
                                                    pic_edge,
                                                    pic_is_sticker,
                                                    &mut self.images,
                                                    self.handle.as_ref(),
                                                    &self.media_gen,
                                                ) {
                                                    DeskPictureAction::Open { url: u } => {
                                                        open_album_req = Some((
                                                            vec![u],
                                                            0,
                                                            m.sender_name.clone(),
                                                            m.created_at_vn.clone(),
                                                        ));
                                                    }
                                                    DeskPictureAction::Copy { url: u } => {
                                                        copy_image_req = Some(u);
                                                    }
                                                    DeskPictureAction::Save { url: u } => {
                                                        save_image_req = Some(u);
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
                                    }
                                    if m.can_quote
                                        && conv.capabilities.quote
                                        && !self.safety.is_sending(&conv.id)
                                        && ui.small_button("Trả lời").clicked()
                                    {
                                        quote = Some(m.id.clone());
                                    }
                                    let status = match m.delivery_status.as_str() {
                                        "queued" => "Đang chờ",
                                        "sending" => "Đang gửi",
                                        "sent" if clustered_with_next
                                            && m.delivery_error.trim().is_empty() =>
                                        {
                                            ""
                                        }
                                        "sent" => "Đã gửi",
                                        "failed" => "Không gửi được",
                                        "uncertain" => "Chưa xác nhận · cần đối soát",
                                        "blocked" => "Đã chặn",
                                        _ => "",
                                    };
                                    let safe_delivery_err =
                                        sanitize_desk_error_text(&m.delivery_error, 180);
                                    if !status.is_empty() {
                                        ui.label(RichText::new(status).small().color(
                                            if matches!(
                                                m.delivery_status.as_str(),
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
                            });
                        if scroll_here {
                            bubble_resp.response.scroll_to_me(Some(egui::Align::Center));
                            scrolled_jump_target = true;
                        } else if older_anchor_id.as_deref() == Some(m.id.as_str()) {
                            bubble_resp.response.scroll_to_me(Some(egui::Align::TOP));
                            scrolled_older_anchor = true;
                        }
                    });
                    ui.add_space(if clustered_with_next { 2.5 } else { 7.5 });
                }
                ui.add_space(6.0);
            },
        );

        if force_snap && !self.safety.active_messages.is_empty() {
            self.snap_chat_bottom_conv = None;
        }
        if scrolled_older_anchor {
            self.older_scroll_anchor = None;
        }

        if scrolled_jump_target {
            if let Some(j) = self.quote_jump.as_mut() {
                j.scroll_pending = false;
            }
        }
        if let Some(target_msg_id) = quote_jump_req {
            self.quote_jump = Some(DeskQuoteJump {
                conv_id: conv.id.clone(),
                target_msg_id,
                highlight_until_secs: now_secs + 1.8,
                scroll_pending: true,
            });
            ui.ctx().request_repaint();
        }
        if quote_missing_notice {
            self.set_notice(
                "Tin gốc ở trang cũ hơn — bấm 'Tải tin cũ hơn' để xem.".to_string(),
            );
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
        if let Some(url) = save_image_req {
            self.trigger_save_image(ui.ctx(), &url);
        }
        if let Some((url, fname, ext)) = open_doc_req {
            self.open_document_preview(url, fname, ext);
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
        }
        let mut send_requested = false;
        let mut emoji_anchor = Rect::NOTHING;

        let mut private_requested = false;
        let attach = self.safety.check_attach_media(&conv.id).is_ok();
        if attach {
            let paths: Vec<std::path::PathBuf> = ui.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            });
            if !paths.is_empty() {
                self.queue_images(&conv.id, paths);
            }
        }
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.85)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(attach && !is_sending, egui::Button::new("Ảnh")).on_hover_text("Chọn ảnh, kéo thả hoặc dán bằng Ctrl+V").clicked() {
                        if let Some(paths) = attachments::pick_attachments(attachments::PickMode::Images) {
                            self.queue_images(&conv.id, paths);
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
                    let preview = self.safety.active_messages.iter().find(|m| m.id == key)
                        .map(|m| m.content_text.clone()).unwrap_or_else(|| "Tin trước đó".to_owned());
                    ui.horizontal(|ui| {
                        if ui.small_button("Bỏ trích dẫn").clicked() {
                            self.safety.clear_draft_reply_to(&conv.id);
                        }
                        ui.add(egui::Label::new(preview.clone()).truncate());
                    });
                }
                ui.add_space(4.0);
                let media_snapshot = self.safety.draft(&conv.id).media_asset_ids;
                if !media_snapshot.is_empty() {
                    let mut remove_idx: Option<usize> = None;
                    let mut open_draft_img: Option<usize> = None;
                    let mut copy_draft_img: Option<String> = None;
                    let mut save_draft_img: Option<String> = None;
                    let draft_urls: Vec<String> = media_snapshot
                        .iter()
                        .map(|mid| format!("/api/media/files/{mid}"))
                        .collect();
                    ui.horizontal(|ui| {
                        for (idx, url) in draft_urls.iter().enumerate() {
                            match desk_picture_with_menu(
                                ui,
                                url,
                                36.0,
                                false,
                                &mut self.images,
                                self.handle.as_ref(),
                                &self.media_gen,
                            ) {
                                DeskPictureAction::Open { .. } => open_draft_img = Some(idx),
                                DeskPictureAction::Copy { url: u } => copy_draft_img = Some(u),
                                DeskPictureAction::Save { url: u } => save_draft_img = Some(u),
                                DeskPictureAction::None => {}
                            }
                            if ui.add_enabled(!is_sending, egui::Button::new("×")).on_hover_text("Bỏ ảnh").clicked() {
                                remove_idx = Some(idx);
                            }
                        }
                    });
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
                    if let Some(i) = remove_idx {
                        let d = self.safety.draft_mut(&conv.id);
                        if i < d.media_asset_ids.len() {
                            d.media_asset_ids.remove(i);
                        }
                        self.safety.prune_empty_draft(&conv.id);
                    }
                    ui.add_space(5.0);
                }

                let show_private_reply = conv.capabilities.private_reply;
                let mut send_block_hint: Option<String> = None;
                ui.horizontal(|ui| {
                    let btn_reserve = if show_private_reply { 184.0 } else { 88.0 };
                    let input_w = (ui.available_width() - btn_reserve).max(120.0);
                    let resp = egui::Frame::NONE
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            let draft = self.safety.draft_mut(&conv.id);
                            ui.set_width((input_w - 16.0).max(96.0));
                        egui::ScrollArea::vertical().id_salt(("desk_input",&conv.id))
                            .max_height(48.0).auto_shrink([false, true]).show(ui, |ui| ui.add_enabled(
                                !is_sending,
                                egui::TextEdit::multiline(&mut draft.text)
                                    .frame(egui::Frame::NONE)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY)
                                    .id_salt(("desk_draft", self.config_gen.capture(), &conv.id))
                                    .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)))
                                    .hint_text(
                                        "Nhập tin nhắn... (Enter để gửi, Shift+Enter xuống dòng)",
                                    ),
                            )).inner
                        })
                        .inner;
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
                            self.queue_images(&conv.id, paths);
                        }
                    }
                    let send_check = self.safety.check_send_message(&conv.id);
                    let draft_snap = self.safety.draft(&conv.id);
                    let draft_non_empty =
                        !draft_snap.text.trim().is_empty() || !draft_snap.media_asset_ids.is_empty();
                    let auto_bind_conflict_msg = parse_native_zalo_conv_id(&conv.id)
                        .and_then(|(conv_uin, _)| self.auto_bind_conflict_errors.get(conv_uin))
                        .cloned();
                    let can_queue_native_zalo_send = parse_native_zalo_conv_id(&conv.id)
                        .is_some_and(|(conv_uin, _)| {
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
                                    NativeZaloRoutingState::AccountPaused
                                        | NativeZaloRoutingState::StopAll
                                )
                        })
                        && self.safety.connected
                        && self.safety.bootstrap_loaded
                        && !self.safety.stop_all
                        && draft_non_empty
                        && draft_snap.media_asset_ids.is_empty();
                    let can_click_send = send_check.is_ok() || can_queue_native_zalo_send;
                    let is_waiting_ensure =
                        self.pending_send_after_ensure.as_deref() == Some(conv.id.as_str());
                    let enter_send = !is_sending
                        && !is_waiting_ensure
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
                        if let Some(ref msg) = auto_bind_conflict_msg {
                            btn_resp.on_disabled_hover_text(msg.as_str())
                        } else if let Err(ref reason) = send_check {
                            btn_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            btn_resp
                        }
                    } else {
                        btn_resp
                    };
                    if btn_resp.clicked() || enter_send {
                        send_requested = true;
                    }

                    if show_private_reply {
                        let priv_check = self.safety.check_private_reply(&conv.id);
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
                            .add_enabled(!is_sending && priv_check.is_ok(), priv_btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let priv_resp = if let Err(ref reason) = priv_check {
                            priv_resp.on_disabled_hover_text(reason.vietnamese_message())
                        } else {
                            priv_resp
                        };
                        if priv_resp.clicked() {
                            private_requested = true;
                        }
                    }
                    if !can_click_send && conv.send_block_reason.trim().is_empty() {
                        if let Some(msg) = auto_bind_conflict_msg.clone() {
                            send_block_hint = Some(msg);
                        } else if let Err(ref reason) = send_check {
                            if !matches!(
                                reason,
                                DeskSendBlockReason::EmptyPayload
                                    | DeskSendBlockReason::UncertainPending
                                    | DeskSendBlockReason::StopAllActive
                            ) {
                                send_block_hint = Some(reason.vietnamese_message().to_string());
                            }
                        }
                    }
                });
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

        if send_requested && !self.uploads.contains_key(&conv.id) {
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

        if private_requested && !self.uploads.contains_key(&conv.id) {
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

                let crm_ready = self.safety.connected && self.safety.bootstrap_loaded;
                let crm_disabled_msg = "Bridge chưa kết nối — tạm khóa cập nhật CRM.";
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
                                    if resp.clicked() {
                                        let sent = self.handle.as_ref().is_some_and(|h| {
                                            h.cmd_tx
                                                .send(DeskCmd::ToggleTag {
                                                    conv_id: conv.id.clone(),
                                                    action: if active { "remove" } else { "add" }
                                                        .to_string(),
                                                    tag_key: preset.key.clone(),
                                                    tag_label: preset.label.clone(),
                                                    tag_color: preset.color.clone(),
                                                })
                                                .is_ok()
                                        });
                                        if !sent {
                                            toggle_channel_lost = true;
                                        }
                                    }
                                }
                            });
                            if toggle_channel_lost {
                                self.set_error(
                                    "Đã mất kết nối tới tác vụ nền Bridge.".to_string(),
                                );
                            }
                        }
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
        let mut insert_quote: Option<(String, String)> = None;
        let mut send_spec_sku: Option<(String, String)> = None;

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
                    return;
                }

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
                                        send_spec_sku = Some((cid.clone(), item.sku.clone()));
                                    }
                                });
                            }
                        });
                    ui.add_space(6.0);
                }
            });

        if let Some((cid, sku)) = send_spec_sku {
            match self
                .safety
                .prepare_send_spec_card(&cid, &sku, &self.sender_name)
            {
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
            self.set_notice("Đã chèn báo giá chuẩn vào khung soạn tin.".to_string());
        }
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
                                let url = format!("/api/media/files/{}", asset.id);
                                match desk_picture_with_menu(
                                    ui,
                                    &url,
                                    42.0,
                                    false,
                                    &mut self.images,
                                    self.handle.as_ref(),
                                    &self.media_gen,
                                ) {
                                    DeskPictureAction::Open { url: u } => {
                                        self.image_viewer = DeskImageViewerState::open(
                                            vec![u],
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

fn is_sticker_message(m: &crate::citilap_bridge::DeskMessage) -> bool {
    if m.content_kind.eq_ignore_ascii_case("STICKER") {
        return true;
    }
    m.media_urls.len() == 1
        && m.caption_text.trim().is_empty()
        && m.media_urls[0].contains("/t39.1997-6/")
}

fn messages_cluster_together(
    prev: &crate::citilap_bridge::DeskMessage,
    curr: &crate::citilap_bridge::DeskMessage,
) -> bool {
    if prev.sender_origin != curr.sender_origin
        || prev.sender_name != curr.sender_name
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
        if ui.is_rect_visible(rect) {
            request_desk_image_fetch(url, images, handle, media_gen, failed && r.clicked());
        }
        (r, false)
    };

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

    fn run_write(program: &str, args: &[&str], text: &str) -> bool {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let payload = cap_utf8_prefix(text, MAX_CLIPBOARD_WRITE_BYTES)
            .as_bytes()
            .to_vec();
        let Some(mut stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        };
        let spawned = std::thread::Builder::new()
            .name("desk-clip-write".into())
            .spawn(move || {
                let write_err = stdin.write_all(&payload).is_err();
                drop(stdin);
                if write_err {
                    let _ = child.kill();
                }
                let _ = child.wait();
            });
        if spawned.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        true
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
}
