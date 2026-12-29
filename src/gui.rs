//! Complete native desktop GUI powered by `eframe` and `egui`.
//!
//! Designed with the UI/UX Pro Max Minimalism & Swiss Style system:
//! - Zero-idle-CPU reactive architecture (event-driven repaint, zero per-frame Thread cloning)
//! - Custom vector icons rendered via `egui::Painter` (zero texture/SVG bloat)
//! - High-contrast Light & Dark semantic color tokens (`#0068FF` / `#2563EB` primary, `#059669` online accent)
//! - Filterable conversation sidebar (`Tất cả`, `Cá nhân`, `Nhóm`), avatar badges, and grouped chat bubbles
//! - Built-in Zalo Sticker rendering & picker (`[Nhãn dán]`)

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    CornerRadius, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};

use crate::chat::{ChatMessage, Thread};
use crate::logger::{self, FindingLevel, LogEntry, ScanFinding};
use crate::qr::QrLogin;
use crate::session::Session;

mod app_lock_ui;
pub(crate) mod attachments;
mod citilap_desk;
pub use citilap_desk::{
    render_desk_for_test, render_desk_health_for_test, render_desk_with_base_url_for_test,
    DeskNativeZaloTestHarness, DeskRuntimeModeTestHarness,
};
mod color_emoji;
mod extension_ui;
pub mod i18n;
pub mod emoji_suggest;
pub(crate) mod messages;
mod modals;
mod poll_card;
mod reactions_dialog;
mod screenshot_helper;
mod screenshot_overlay;
mod stickers;
mod theme;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(windows)]
mod windows_tray;
pub(crate) mod worker;
pub(crate) mod workspace;

pub use attachments::{decode_full_preview_image, MAX_PREVIEW_EDGE};
pub use worker::decode_image_with_fallback;
pub use workspace::{
    compute_chat_folder_entry_layout, extract_active_mention_query,
    filter_quick_message_candidates, format_sidebar_time, insert_newline_replacing_selection,
    insert_text_replacing_selection, is_active_mention_already_committed,
    is_quick_messages_composer_enabled, is_row_near_viewport,
    is_rtf_toggle_hotkey_pressed, is_screenshot_hotkey_pressed, merge_sidebar_search_hits,
    message_matches_raw_query, message_matches_search_query, render_chat_stream_frame,
    render_clamped_centered_banner, replace_active_mention_in_text, resolve_avatar_wallpaper_key,
    sanitize_sidebar_preview_text, sanitize_sidebar_preview_text_for_lang,
    ChatFolderEntryLayout, ChatStreamFrameOpts, SidebarSearchHit, CHAT_MEDIA_PREFETCH_MARGIN_PX,
};
pub use stickers::{
    is_gif_search_tab_visible, resolve_picker_gif_tab_active, search_gif_catalog,
};
pub use messages::{
    clamp_context_menu_pos, classify_oa_banner_state, compute_oa_banner_size,
    compute_oa_card_width,
    compute_video_thumb_size, cover_uv_for, extract_oa_card_view, image_file_preview_size,
    is_displayable_sender_name, media_source_size, normalize_oa_card_copy, oa_card_has_banner,
    parse_inline_md_runs, parse_inline_md_runs_for_message, photo_display_size,
    render_oa_card_for_test, resolve_excel_paste_action, resolve_oa_card_header,
    resolve_oa_card_primary_url, voice_duration_secs, ExcelPasteAction, InlineMdRun,
    OaBannerState,
};
use messages::*;
use poll_card::*;
use stickers::*;
use theme::*;
pub use crate::media::run_bounded_pipe_command;
pub use modals::{
    call_bottom_panel_height, clamp_progress_fraction, compute_call_incoming_columns,
    compute_call_top_bar_layout, image_viewer_display_size, image_viewer_fetch_exhausted,
    image_viewer_fit_base_size, image_viewer_wheel_zoom, parse_saved_due_edit,
    resolve_schedule_modal_target, toast_has_leading_icon, IMAGE_VIEWER_WHEEL_ZOOM_STEP,
};
pub use i18n::UiLang;
pub use theme::{
    clickable_row_with_bg, emoji_to_tex_key, load_app_icon, load_app_icon_with_badge, lucide,
    render_tray_icon_with_badge, REACTION_LIST,
};
pub use worker::{decode_jxl_image, execute_edit_commit, EditCommitOutcome, WorkerCmd};
#[cfg(windows)]
pub use worker::{
    flush_app_settings_with, save_app_settings_with, start_settings_writer_with,
    write_app_settings, SettingsRequest,
};
use worker::*;

fn merge_sent_message(thread: &mut Thread, message: ChatMessage) -> ChatMessage {
    crate::chat::merge_sent_message(thread, message)
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl WinRect {
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Geometry and border thresholds for frameless Win32 `WM_NCHITTEST` hit-testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramelessHitTestParams {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub border_px: i32,
    pub corner_px: i32,
    pub reserve_top_right_px: i32,
    pub title_reserve_h_px: i32,
}

/// Hit-test a frameless window rectangle against screen coordinates `(cursor_x, cursor_y)`
/// and return the Win32 `HT*` code (`HTCLIENT`, `HTLEFT`..`HTBOTTOMRIGHT`), preserving the
/// top-right title-bar button area as `HTCLIENT`.
pub fn compute_win32_frameless_hit_test(
    params: &FramelessHitTestParams,
    cursor_x: i32,
    cursor_y: i32,
) -> isize {
    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;

    let left = params.left;
    let top = params.top;
    let right = params.right;
    let bottom = params.bottom;

    if cursor_x < left || cursor_x >= right || cursor_y < top || cursor_y >= bottom {
        return HTCLIENT;
    }

    let border = params.border_px.max(1);
    let corner = params.corner_px.max(border);
    if params.title_reserve_h_px > 0
        && params.reserve_top_right_px > 0
        && cursor_y < top.saturating_add(params.title_reserve_h_px)
        && cursor_x >= right.saturating_sub(params.reserve_top_right_px)
    {
        return HTCLIENT;
    }

    let dist_left = cursor_x.saturating_sub(left);
    let dist_right = right.saturating_sub(1).saturating_sub(cursor_x);
    let dist_top = cursor_y.saturating_sub(top);
    let dist_bottom = bottom.saturating_sub(1).saturating_sub(cursor_y);

    let on_left = dist_left < border;
    let on_right = dist_right < border;
    let on_top = dist_top < border;
    let on_bottom = dist_bottom < border;

    let near_left = dist_left < corner;
    let near_right = dist_right < corner;
    let near_top = dist_top < corner;
    let near_bottom = dist_bottom < corner;

    let horiz_corner_is_left = near_left && (!near_right || dist_left <= dist_right);
    let horiz_corner_is_right = near_right && (!near_left || dist_right < dist_left);
    let vert_corner_is_top = near_top && (!near_bottom || dist_top <= dist_bottom);
    let vert_corner_is_bottom = near_bottom && (!near_top || dist_bottom < dist_top);

    if vert_corner_is_top && horiz_corner_is_left && (on_top || on_left) {
        HTTOPLEFT
    } else if vert_corner_is_top && horiz_corner_is_right && (on_top || on_right) {
        HTTOPRIGHT
    } else if vert_corner_is_bottom && horiz_corner_is_left && (on_bottom || on_left) {
        HTBOTTOMLEFT
    } else if vert_corner_is_bottom && horiz_corner_is_right && (on_bottom || on_right) {
        HTBOTTOMRIGHT
    } else if on_left && (!on_right || dist_left <= dist_right) {
        HTLEFT
    } else if on_right {
        HTRIGHT
    } else if on_top && (!on_bottom || dist_top <= dist_bottom) {
        HTTOP
    } else if on_bottom {
        HTBOTTOM
    } else {
        HTCLIENT
    }
}

/// Dispatch-level `WM_NCHITTEST` classifier for the Win32 frameless subclass.
///
/// Preserves non-`HTCLIENT` results from the underlying window proc and non-main windows,
/// returns `HTMAXBUTTON` over `max_button_rect` (both restored and maximized), and suppresses
/// edge resizing when `is_zoomed` is true.
pub fn dispatch_win32_frameless_nchittest(
    orig_hit: isize,
    is_main_window: bool,
    is_zoomed: bool,
    params: &FramelessHitTestParams,
    max_button_rect: Option<(i32, i32, i32, i32)>,
    cursor_x: i32,
    cursor_y: i32,
) -> isize {
    const HTCLIENT: isize = 1;
    const HTMAXBUTTON: isize = 9;

    if orig_hit != HTCLIENT || !is_main_window {
        return orig_hit;
    }
    if cursor_x < params.left
        || cursor_x >= params.right
        || cursor_y < params.top
        || cursor_y >= params.bottom
    {
        return HTCLIENT;
    }
    if let Some((ml, mt, mr, mb)) = max_button_rect {
        if cursor_x >= ml && cursor_x < mr && cursor_y >= mt && cursor_y < mb {
            return HTMAXBUTTON;
        }
    }
    if is_zoomed {
        return HTCLIENT;
    }
    compute_win32_frameless_hit_test(params, cursor_x, cursor_y)
}

/// State transition for non-client `HTMAXBUTTON` clicks (`WM_NCLBUTTONDOWN` / `WM_NCLBUTTONUP`).
///
/// Returns `(handled, toggle_maximize)` so a single press-and-release over `HTMAXBUTTON` toggles
/// maximize/restore exactly once without invoking `DefWindowProcW`'s classic caption button draw.
pub fn step_win32_nc_max_button(pressed: &mut bool, msg: u32, w_param: usize) -> (bool, bool) {
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const WM_NCLBUTTONUP: u32 = 0x00A2;
    const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_CAPTURECHANGED: u32 = 0x0215;
    const HTMAXBUTTON: usize = 9;

    match msg {
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w_param == HTMAXBUTTON => {
            *pressed = true;
            (true, false)
        }
        WM_NCLBUTTONUP if w_param == HTMAXBUTTON => {
            let toggle = std::mem::take(pressed);
            (true, toggle)
        }
        WM_NCLBUTTONUP | WM_LBUTTONUP | WM_CAPTURECHANGED => {
            *pressed = false;
            (false, false)
        }
        _ => (false, false),
    }
}

/// State transition for non-client `HTMAXBUTTON` hover (`WM_NCMOUSEMOVE` / `WM_NCMOUSELEAVE`).
///
/// Returns `(changed, arm_nc_leave_track)` so the UI repaints only on transitions and
/// `TrackMouseEvent(TME_NONCLIENT | TME_LEAVE)` is armed when entering `HTMAXBUTTON`.
pub fn step_win32_nc_max_hover(hovered: &mut bool, msg: u32, w_param: usize) -> (bool, bool) {
    const WM_NCMOUSEMOVE: u32 = 0x00A0;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_NCMOUSELEAVE: u32 = 0x02A2;
    const HTMAXBUTTON: usize = 9;

    match msg {
        WM_NCMOUSEMOVE if w_param == HTMAXBUTTON => {
            let entered = !*hovered;
            *hovered = true;
            (entered, entered)
        }
        WM_NCMOUSEMOVE | WM_MOUSEMOVE | WM_NCMOUSELEAVE => {
            let left = std::mem::take(hovered);
            (left, false)
        }
        _ => (false, false),
    }
}

#[cfg(target_os = "windows")]
mod win32_frameless {
    use super::{
        dispatch_win32_frameless_nchittest, step_win32_nc_max_button, step_win32_nc_max_hover,
        FramelessHitTestParams, WinRect,
    };
    use std::sync::{Mutex, OnceLock};

    const GWL_STYLE: i32 = -16;
    const GWL_EXSTYLE: i32 = -20;
    const GWLP_WNDPROC: i32 = -4;

    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_STYLECHANGING: u32 = 0x007C;
    const WM_NCDESTROY: u32 = 0x0082;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_NCACTIVATE: u32 = 0x0086;
    const WM_DWMCOMPOSITIONCHANGED: u32 = 0x031E;

    const WS_BORDER: u32 = 0x0080_0000;
    const WS_DLGFRAME: u32 = 0x0040_0000;
    const WS_CAPTION: u32 = WS_BORDER | WS_DLGFRAME;
    const WS_THICKFRAME: u32 = 0x0004_0000;
    const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const MAIN_REQUIRED_STYLE_MASK: u32 =
        WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
    const POPUP_STRIP_STYLE_MASK: u32 = WS_CAPTION | WS_THICKFRAME;

    const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
    const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
    const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
    const STRIP_EX_STYLE_MASK: u32 = WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    const SW_MAXIMIZE: i32 = 3;
    const SW_RESTORE: i32 = 9;

    const RDW_INTERNALPAINT: u32 = 0x0002;
    const TME_LEAVE: u32 = 0x0000_0002;
    const TME_NONCLIENT: u32 = 0x0000_0010;
    const HOVER_DEFAULT: u32 = 0xFFFF_FFFF;

    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;

    const IDC_ARROW: usize = 32512;
    const IDC_SIZENWSE: usize = 32642;
    const IDC_SIZENESW: usize = 32643;
    const IDC_SIZEWE: usize = 32644;
    const IDC_SIZENS: usize = 32645;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;

    const GW_OWNER: u32 = 4;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const SPI_GETWORKAREA: u32 = 0x0030;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SubclassKind {
        Main,
        Popup,
    }

    #[derive(Clone, Copy)]
    struct SubclassEntry {
        hwnd: usize,
        orig_wndproc: usize,
        kind: SubclassKind,
        reserve_top_right_px: i32,
        title_reserve_h_px: i32,
        border_px: i32,
        corner_px: i32,
        dark_mode: Option<bool>,
        max_btn_rel_rect: Option<(i32, i32, i32, i32)>,
        max_btn_pressed: bool,
        max_btn_hovered: bool,
    }

    static ORIG_WNDPROCS: OnceLock<Mutex<Vec<SubclassEntry>>> = OnceLock::new();

    #[repr(C)]
    struct StyleStruct {
        style_old: u32,
        style_new: u32,
    }

    #[repr(C)]
    struct RawPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: WinRect,
        rc_work: WinRect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct DwmMargins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[repr(C)]
    struct TrackMouseEventStruct {
        cb_size: u32,
        dw_flags: u32,
        hwnd_track: usize,
        dw_hover_time: u32,
    }

    struct EnumSearchState {
        visible_match: usize,
        any_match: usize,
    }

    struct EnumTitleState<'a> {
        target_title: &'a str,
        matched: usize,
    }

    #[link(name = "opengl32")]
    extern "system" {
        fn wglGetCurrentDC() -> usize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: usize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: usize, p_mar_inset: *const DwmMargins) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn WindowFromDC(hdc: usize) -> usize;
        fn GetActiveWindow() -> usize;
        fn GetForegroundWindow() -> usize;
        fn IsIconic(hwnd: usize) -> i32;
        fn EnumThreadWindows(
            dw_thread_id: u32,
            lpfn: unsafe extern "system" fn(usize, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindow(hwnd: usize, u_cmd: u32) -> usize;
        fn GetWindowTextW(hwnd: usize, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn IsWindow(hwnd: usize) -> i32;
        fn IsWindowVisible(hwnd: usize) -> i32;
        fn IsZoomed(hwnd: usize) -> i32;
        fn ShowWindow(hwnd: usize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: usize) -> i32;
        fn GetWindowLongW(hwnd: usize, n_index: i32) -> i32;
        fn SetWindowLongW(hwnd: usize, n_index: i32, dw_new_long: i32) -> i32;
        #[cfg(target_pointer_width = "64")]
        fn SetWindowLongPtrW(hwnd: usize, n_index: i32, dw_new_long: isize) -> isize;
        fn CallWindowProcW(
            lp_prev_wnd_func: usize,
            hwnd: usize,
            msg: u32,
            w_param: usize,
            l_param: isize,
        ) -> isize;
        fn SetWindowPos(
            hwnd: usize,
            hwnd_insert_after: usize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn GetWindowRect(hwnd: usize, lp_rect: *mut WinRect) -> i32;
        fn ClientToScreen(hwnd: usize, lp_point: *mut RawPoint) -> i32;
        fn GetCursorPos(lp_point: *mut RawPoint) -> i32;
        fn LoadCursorW(h_instance: usize, lp_cursor_name: usize) -> usize;
        fn SetCursor(h_cursor: usize) -> usize;
        fn GetCursor() -> usize;
        fn TrackMouseEvent(lp_event_track: *mut TrackMouseEventStruct) -> i32;
        fn RedrawWindow(
            hwnd: usize,
            lprc_update: *const WinRect,
            hrgn_update: usize,
            flags: u32,
        ) -> i32;
        fn MonitorFromWindow(hwnd: usize, dw_flags: u32) -> usize;
        fn GetMonitorInfoW(h_monitor: usize, lpmi: *mut MonitorInfo) -> i32;
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut WinRect,
            f_win_ini: u32,
        ) -> i32;
    }

    #[inline]
    fn strip_popup_style_bits(style: u32) -> u32 {
        style & !POPUP_STRIP_STYLE_MASK
    }

    #[inline]
    fn strip_ex_style_bits(ex_style: u32) -> u32 {
        ex_style & !STRIP_EX_STYLE_MASK
    }

    /// Extended style the frameless subclass wants for `kind`. Windows re-adds
    /// `WS_EX_WINDOWEDGE` to any window with a caption or sizing frame, so stripping it from the
    /// main window would never stick and re-applying it every frame kept the GUI repainting (#379).
    #[inline]
    fn desired_ex_style_bits(kind: SubclassKind, ex_style: u32) -> u32 {
        match kind {
            SubclassKind::Main => ex_style & !(STRIP_EX_STYLE_MASK & !WS_EX_WINDOWEDGE),
            SubclassKind::Popup => strip_ex_style_bits(ex_style),
        }
    }

    #[cfg(test)]
    mod ex_style_tests {
        use super::*;

        #[test]
        fn main_window_keeps_the_edge_windows_forces_back() {
            let ex = WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | 0x0004_0000;
            let main = desired_ex_style_bits(SubclassKind::Main, ex);
            assert_eq!(main, WS_EX_WINDOWEDGE | 0x0004_0000);
            assert_eq!(desired_ex_style_bits(SubclassKind::Main, main), main, "stable");
            assert_eq!(desired_ex_style_bits(SubclassKind::Popup, ex), 0x0004_0000);
        }
    }

    unsafe fn set_window_long_ptr(hwnd: usize, index: i32, new_val: isize) -> isize {
        #[cfg(target_pointer_width = "64")]
        // SAFETY: Caller passes a valid Win32 `HWND` and pointer-sized index/value on 64-bit Windows.
        unsafe {
            SetWindowLongPtrW(hwnd, index, new_val)
        }
        #[cfg(not(target_pointer_width = "64"))]
        // SAFETY: On 32-bit Windows `SetWindowLongW` accepts pointer-width values.
        unsafe {
            SetWindowLongW(hwnd, index, new_val as i32) as isize
        }
    }

    fn wndproc_map() -> &'static Mutex<Vec<SubclassEntry>> {
        ORIG_WNDPROCS.get_or_init(|| Mutex::new(Vec::new()))
    }

    fn lookup_entry(hwnd: usize) -> Option<SubclassEntry> {
        let guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().find(|e| e.hwnd == hwnd).copied()
    }

    fn store_entry(entry: SubclassEntry) {
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.iter_mut().find(|e| e.hwnd == entry.hwnd) {
            *existing = entry;
        } else {
            guard.push(entry);
        }
    }

    fn remove_entry(hwnd: usize) -> Option<SubclassEntry> {
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .position(|e| e.hwnd == hwnd)
            .map(|idx| guard.swap_remove(idx))
    }

    /// Extends the DWM frame 1px into the client area and enables Windows 11 rounded corners.
    fn apply_dwm_frame_and_corners(hwnd: usize) {
        let pref = DWMWCP_ROUND;
        let margins = DwmMargins {
            cx_left_width: 1,
            cx_right_width: 1,
            cy_top_height: 1,
            cy_bottom_height: 1,
        };
        // SAFETY: `hwnd` is a valid top-level window handle and pointers reference stack values.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        }
    }

    fn apply_dwm_dark_mode(hwnd: usize, dark_mode: bool) {
        let val: u32 = u32::from(dark_mode);
        // SAFETY: `hwnd` is a valid top-level window handle and `val` is a 4-byte DWORD.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &val,
                std::mem::size_of::<u32>() as u32,
            )
        };
    }

    fn resize_cursor_id_for_hit(hit: isize) -> usize {
        match hit {
            HTLEFT | HTRIGHT => IDC_SIZEWE,
            HTTOP | HTBOTTOM => IDC_SIZENS,
            HTTOPLEFT | HTBOTTOMRIGHT => IDC_SIZENWSE,
            HTTOPRIGHT | HTBOTTOMLEFT => IDC_SIZENESW,
            _ => IDC_ARROW,
        }
    }

    fn get_client_origin_screen(hwnd: usize) -> Option<(i32, i32)> {
        if !is_valid_window(hwnd) {
            return None;
        }
        let mut pt = RawPoint { x: 0, y: 0 };
        // SAFETY: `hwnd` was verified by `IsWindow` and `pt` is a stack-allocated `POINT`.
        let ok = unsafe { ClientToScreen(hwnd, &mut pt) != 0 };
        ok.then_some((pt.x, pt.y))
    }

    /// Win32 subclass procedure that preserves DWM window animations, prevents focus black
    /// flicker (`WM_ERASEBKGND` -> 1, `WM_NCACTIVATE` lParam = -1), ensures `WM_SETCURSOR`
    /// returns `TRUE` with a non-null cursor, and bridges `HTMAXBUTTON` hover/clicks.
    unsafe extern "system" fn frameless_subclass_wndproc(
        hwnd: usize,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        let entry = lookup_entry(hwnd);
        let orig = entry.map_or(0, |e| e.orig_wndproc);

        if msg == WM_ERASEBKGND {
            return 1;
        }

        if msg == WM_DWMCOMPOSITIONCHANGED && entry.is_some_and(|e| e.kind == SubclassKind::Main) {
            apply_dwm_frame_and_corners(hwnd);
        }
        if msg == WM_STYLECHANGING && l_param != 0 {
            let style_kind = w_param as i32;
            // SAFETY: For `WM_STYLECHANGING` with non-null `l_param`, Win32 guarantees `l_param`
            // points to a live mutable `STYLESTRUCT` for the duration of the message.
            let style_struct = unsafe { &mut *(l_param as *mut StyleStruct) };
            let is_popup = entry.is_some_and(|e| e.kind == SubclassKind::Popup);
            if style_kind == GWL_STYLE && is_popup {
                style_struct.style_new = strip_popup_style_bits(style_struct.style_new);
            } else if style_kind == GWL_EXSTYLE {
                style_struct.style_new = strip_ex_style_bits(style_struct.style_new);
            }
        }

        if msg == WM_NCACTIVATE {
            if orig != 0 {
                // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
                return unsafe { CallWindowProcW(orig, hwnd, msg, w_param, -1) };
            }
            return 1;
        }

        if msg == WM_SETCURSOR {
            let hit = (l_param as u32 & 0xFFFF) as u16 as i16 as isize;
            // SAFETY: `orig` (when non-zero) is the saved `WndProc` and cursor APIs run on the GUI thread.
            unsafe {
                if hit == HTCLIENT || (HTLEFT..=HTBOTTOMRIGHT).contains(&hit) {
                    let fallback_id = if hit == HTCLIENT {
                        IDC_ARROW
                    } else {
                        resize_cursor_id_for_hit(hit)
                    };
                    if orig != 0 {
                        let _ = CallWindowProcW(orig, hwnd, msg, w_param, l_param);
                    }
                    if GetCursor() == 0 {
                        let cur = LoadCursorW(0, fallback_id);
                        if cur != 0 {
                            SetCursor(cur);
                        }
                    }
                } else {
                    let arrow = LoadCursorW(0, IDC_ARROW);
                    if arrow != 0 {
                        SetCursor(arrow);
                    }
                }
            }
            return 1;
        }

        if msg == WM_NCHITTEST {
            let hit = if orig != 0 {
                // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
                unsafe { CallWindowProcW(orig, hwnd, msg, w_param, l_param) }
            } else {
                HTCLIENT
            };
            if hit == HTCLIENT {
                if let Some(e) = entry {
                    if let Some(rect) = get_window_rect(hwnd) {
                        let is_zoomed = is_window_maximized(hwnd);
                        let cx = (l_param as u32 & 0xFFFF) as u16 as i16 as i32;
                        let cy = ((l_param as u32 >> 16) & 0xFFFF) as u16 as i16 as i32;
                        let client_origin =
                            get_client_origin_screen(hwnd).unwrap_or((rect.left, rect.top));
                        let max_btn_screen_rect = e.max_btn_rel_rect.map(|(ml, mt, mr, mb)| {
                            (
                                client_origin.0.saturating_add(ml),
                                client_origin.1.saturating_add(mt),
                                client_origin.0.saturating_add(mr),
                                client_origin.1.saturating_add(mb),
                            )
                        });
                        return dispatch_win32_frameless_nchittest(
                            hit,
                            e.kind == SubclassKind::Main,
                            is_zoomed,
                            &FramelessHitTestParams {
                                left: rect.left,
                                top: rect.top,
                                right: rect.right,
                                bottom: rect.bottom,
                                border_px: e.border_px,
                                corner_px: e.corner_px,
                                reserve_top_right_px: e.reserve_top_right_px,
                                title_reserve_h_px: e.title_reserve_h_px,
                            },
                            max_btn_screen_rect,
                            cx,
                            cy,
                        );
                    }
                }
            }
            return hit;
        }

        if entry.is_some_and(|e| e.kind == SubclassKind::Main) {
            let (hover_changed, arm_nc_leave, handled, toggle_max) = {
                let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
                if let Some(e) = guard.iter_mut().find(|e| e.hwnd == hwnd) {
                    let (hover_changed, arm_nc_leave) =
                        step_win32_nc_max_hover(&mut e.max_btn_hovered, msg, w_param);
                    let (handled, toggle_max) =
                        step_win32_nc_max_button(&mut e.max_btn_pressed, msg, w_param);
                    (hover_changed, arm_nc_leave, handled, toggle_max)
                } else {
                    (false, false, false, false)
                }
            };
            if arm_nc_leave || hover_changed {
                // SAFETY: `hwnd` is a valid window handle and `tme` is stack-allocated with `cb_size`.
                unsafe {
                    if arm_nc_leave {
                        let mut tme = TrackMouseEventStruct {
                            cb_size: std::mem::size_of::<TrackMouseEventStruct>() as u32,
                            dw_flags: TME_NONCLIENT | TME_LEAVE,
                            hwnd_track: hwnd,
                            dw_hover_time: HOVER_DEFAULT,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    if hover_changed {
                        let _ = RedrawWindow(hwnd, std::ptr::null(), 0, RDW_INTERNALPAINT);
                    }
                }
            }
            if toggle_max {
                let _ = set_window_maximized(hwnd, !is_window_maximized(hwnd));
            }
            if handled {
                return 0;
            }
        }

        let orig = if msg == WM_NCDESTROY {
            let removed = remove_entry(hwnd).map_or(orig, |e| e.orig_wndproc);
            if removed != 0 {
                // SAFETY: Restoring original `WndProc` on `WM_NCDESTROY` detaches subclass cleanly.
                let _ = unsafe { set_window_long_ptr(hwnd, GWLP_WNDPROC, removed as isize) };
            }
            removed
        } else {
            orig
        };

        if orig != 0 {
            let forwarded_lparam = if msg == WM_NCACTIVATE { -1 } else { l_param };
            // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
            unsafe { CallWindowProcW(orig, hwnd, msg, w_param, forwarded_lparam) }
        } else {
            0
        }
    }

    unsafe extern "system" fn enum_thread_window_cb(hwnd: usize, l_param: isize) -> i32 {
        // SAFETY: `l_param` points to stack-allocated `EnumSearchState` and `hwnd` is a valid thread `HWND`.
        let (state, is_top_level) = unsafe {
            (
                &mut *(l_param as *mut EnumSearchState),
                GetWindow(hwnd, GW_OWNER) == 0,
            )
        };
        if !is_top_level {
            return 1;
        }
        let Some(rect) = get_window_rect(hwnd) else {
            return 1;
        };
        if rect.width() < 400 || rect.height() < 300 {
            return 1;
        }
        // SAFETY: `hwnd` was enumerated by Win32 and verified non-null above.
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            state.visible_match = hwnd;
            return 0;
        }
        if state.any_match == 0 {
            state.any_match = hwnd;
        }
        1
    }

    unsafe extern "system" fn enum_title_window_cb(hwnd: usize, l_param: isize) -> i32 {
        let mut buf = [0u16; 128];
        // SAFETY: `l_param` points to stack-allocated `EnumTitleState` and `buf` is a 128-unit stack buffer.
        let (state, len) = unsafe {
            (
                &mut *(l_param as *mut EnumTitleState<'_>),
                GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32),
            )
        };
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]);
            if title.ends_with(state.target_title) {
                state.matched = hwnd;
                return 0;
            }
        }
        1
    }

    fn find_thread_window_by_title(title: &str) -> usize {
        let mut state = EnumTitleState {
            target_title: title,
            matched: 0,
        };
        // SAFETY: `state` outlives the synchronous `EnumThreadWindows` call on this thread.
        unsafe {
            let tid = GetCurrentThreadId();
            let _ = EnumThreadWindows(
                tid,
                enum_title_window_cb,
                (&mut state as *mut EnumTitleState<'_>) as isize,
            );
        }
        state.matched
    }

    pub(super) fn is_window_truly_foreground(hwnd: usize) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe {
            IsWindow(hwnd) != 0
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && GetForegroundWindow() == hwnd
        }
    }

    pub(super) fn is_valid_window(hwnd: usize) -> bool {
        if hwnd == 0 {
            return false;
        }
        // SAFETY: `IsWindow` safely validates arbitrary handle integers without dereferencing.
        unsafe { IsWindow(hwnd) != 0 }
    }

    pub(super) fn find_window_hwnd() -> usize {
        // SAFETY: `wglGetCurrentDC` and `WindowFromDC` operate on thread-local GL state.
        let dc_hwnd = unsafe {
            let hdc = wglGetCurrentDC();
            if hdc == 0 {
                0
            } else {
                WindowFromDC(hdc)
            }
        };
        if dc_hwnd != 0
            && get_window_rect(dc_hwnd).is_some_and(|r| r.width() >= 400 && r.height() >= 300)
        {
            return dc_hwnd;
        }

        let by_title = find_thread_window_by_title("CitiLap Desk Host");
        let by_title = if by_title == 0 {
            find_thread_window_by_title("CitiLap Desk Sale")
        } else {
            by_title
        };
        if by_title != 0 {
            return by_title;
        }

        // SAFETY: `GetActiveWindow`/`GetWindow` inspect calling thread windows and `state` outlives `EnumThreadWindows`.
        let (active, is_top_level) = unsafe {
            let active = GetActiveWindow();
            let is_top_level = active != 0 && GetWindow(active, GW_OWNER) == 0;
            (active, is_top_level)
        };
        if active != 0
            && is_top_level
            && get_window_rect(active).is_some_and(|r| r.width() >= 400 && r.height() >= 300)
        {
            return active;
        }

        let mut state = EnumSearchState {
            visible_match: 0,
            any_match: 0,
        };
        // SAFETY: `state` outlives the synchronous `EnumThreadWindows` call on this thread.
        unsafe {
            let tid = GetCurrentThreadId();
            let _ = EnumThreadWindows(
                tid,
                enum_thread_window_cb,
                (&mut state as *mut EnumSearchState) as isize,
            );
        }
        if state.visible_match != 0 {
            state.visible_match
        } else {
            state.any_match
        }
    }

    fn sync_window_styles(hwnd: usize, kind: SubclassKind) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        // SAFETY: `hwnd` was just verified by `IsWindow` on the GUI thread.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let desired_style = match kind {
                SubclassKind::Main => style | MAIN_REQUIRED_STYLE_MASK,
                SubclassKind::Popup => strip_popup_style_bits(style),
            };
            let desired_ex_style = desired_ex_style_bits(kind, ex_style);
            if desired_style == style && desired_ex_style == ex_style {
                return false;
            }
            if desired_style != style {
                let _ = SetWindowLongW(hwnd, GWL_STYLE, desired_style as i32);
            }
            if desired_ex_style != ex_style {
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, desired_ex_style as i32);
            }
            let _ = SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            true
        }
    }

    fn install_subclass_if_missing(entry: SubclassEntry) -> bool {
        if lookup_entry(entry.hwnd).is_some() {
            return false;
        }
        let sub_ptr = frameless_subclass_wndproc as *const () as usize;
        // SAFETY: `entry.hwnd` is a valid Win32 window created on this GUI thread.
        let prev =
            unsafe { set_window_long_ptr(entry.hwnd, GWLP_WNDPROC, sub_ptr as isize) } as usize;
        if prev != 0 && prev != sub_ptr {
            store_entry(SubclassEntry {
                orig_wndproc: prev,
                ..entry
            });
            return true;
        }
        false
    }

    /// Attaches the DWM-aware frameless subclass once for the main window and syncs
    /// Windows 11 corner rounding, dark mode, and hit-test bounds.
    pub(super) fn sync_main_window_state(
        hwnd: usize,
        dark_mode: bool,
        reserve_top_right_px: i32,
        title_reserve_h_px: i32,
        border_px: i32,
        corner_px: i32,
    ) -> (bool, bool) {
        if !is_valid_window(hwnd) {
            return (false, false);
        }
        let newly_subclassed = install_subclass_if_missing(SubclassEntry {
            hwnd,
            orig_wndproc: 0,
            kind: SubclassKind::Main,
            reserve_top_right_px,
            title_reserve_h_px,
            border_px,
            corner_px,
            dark_mode: Some(dark_mode),
            max_btn_rel_rect: None,
            max_btn_pressed: false,
            max_btn_hovered: false,
        });
        if newly_subclassed {
            apply_dwm_frame_and_corners(hwnd);
            apply_dwm_dark_mode(hwnd, dark_mode);
        } else if let Some(mut entry) = lookup_entry(hwnd) {
            let dark_changed = entry.dark_mode != Some(dark_mode);
            if dark_changed {
                apply_dwm_dark_mode(hwnd, dark_mode);
            }
            if dark_changed
                || entry.reserve_top_right_px != reserve_top_right_px
                || entry.title_reserve_h_px != title_reserve_h_px
                || entry.border_px != border_px
                || entry.corner_px != corner_px
            {
                entry.reserve_top_right_px = reserve_top_right_px;
                entry.title_reserve_h_px = title_reserve_h_px;
                entry.border_px = border_px;
                entry.corner_px = corner_px;
                entry.dark_mode = Some(dark_mode);
                store_entry(entry);
            }
        }
        let style_changed = sync_window_styles(hwnd, SubclassKind::Main);
        if style_changed {
            apply_dwm_frame_and_corners(hwnd);
        }
        (newly_subclassed, style_changed)
    }

    pub(super) fn is_main_max_button_hovered(hwnd: usize) -> bool {
        lookup_entry(hwnd).is_some_and(|e| e.kind == SubclassKind::Main && e.max_btn_hovered)
    }

    pub(super) fn sync_main_max_button_rect(
        hwnd: usize,
        rel_rect: Option<(i32, i32, i32, i32)>,
    ) {
        if !is_valid_window(hwnd) {
            return;
        }
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = guard.iter_mut().find(|e| e.hwnd == hwnd) {
            entry.max_btn_rel_rect = rel_rect;
        }
    }

    pub(super) fn install_main_dwm_subclass(hwnd: usize, dark_mode: bool) -> (bool, bool) {
        sync_main_window_state(hwnd, dark_mode, 180, 34, 6, 10)
    }

    /// Protects secondary frameless viewports (such as the corner notification popup) identified by
    /// their exact title on the GUI thread, returning `true` when style/subclass was just applied.
    pub(super) fn sync_frameless_window_by_title(title: &str, rounded_corners: bool) -> bool {
        let matched = find_thread_window_by_title(title);
        if matched == 0 {
            return false;
        }
        let newly_subclassed = install_subclass_if_missing(SubclassEntry {
            hwnd: matched,
            orig_wndproc: 0,
            kind: SubclassKind::Popup,
            reserve_top_right_px: 0,
            title_reserve_h_px: 0,
            border_px: 0,
            corner_px: 0,
            dark_mode: None,
            max_btn_rel_rect: None,
            max_btn_pressed: false,
            max_btn_hovered: false,
        });
        let style_changed = sync_window_styles(matched, SubclassKind::Popup);
        if rounded_corners && (newly_subclassed || style_changed) {
            let pref = DWMWCP_ROUND;
            // SAFETY: `matched` is a valid HWND and `pref` is a stack 4-byte DWORD.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    matched,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref,
                    std::mem::size_of::<u32>() as u32,
                )
            };
        }
        newly_subclassed || style_changed
    }

    pub(super) fn is_window_maximized(hwnd: usize) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        // SAFETY: `IsZoomed` safely queries maximize state for a valid `HWND`.
        unsafe { IsZoomed(hwnd) != 0 }
    }

    pub(super) fn set_window_maximized(hwnd: usize, maximized: bool) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        let cmd = if maximized { SW_MAXIMIZE } else { SW_RESTORE };
        // SAFETY: `ShowWindow` on the owning GUI thread plays native Windows 11 DWM animations.
        unsafe {
            let _ = ShowWindow(hwnd, cmd);
        }
        true
    }

    pub(super) fn restore_and_focus_window(hwnd: usize) {
        if !is_valid_window(hwnd) {
            return;
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub(super) fn get_window_rect(hwnd: usize) -> Option<WinRect> {
        if !is_valid_window(hwnd) {
            return None;
        }
        let mut raw = WinRect::default();
        // SAFETY: `hwnd` is a valid Win32 window and `raw` is a properly aligned output struct.
        let ok = unsafe { GetWindowRect(hwnd, &mut raw) != 0 };
        ok.then_some(raw)
    }

    pub(super) fn set_window_rect(hwnd: usize, rect: WinRect, frame_changed: bool) {
        if !is_valid_window(hwnd) {
            return;
        }
        let mut flags = SWP_NOZORDER | SWP_NOACTIVATE;
        if frame_changed {
            flags |= SWP_FRAMECHANGED;
        }
        // SAFETY: `hwnd` was verified by `IsWindow` and width/height are clamped positive.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                0,
                rect.left,
                rect.top,
                rect.width().max(1),
                rect.height().max(1),
                flags,
            );
        }
    }

    pub(super) fn get_cursor_pos() -> Option<(i32, i32)> {
        let mut pt = RawPoint { x: 0, y: 0 };
        // SAFETY: `pt` is a stack-allocated Win32 `POINT` initialized to zero.
        let ok = unsafe { GetCursorPos(&mut pt) != 0 };
        ok.then_some((pt.x, pt.y))
    }

    pub(super) fn get_monitor_work_area(hwnd: usize) -> Option<WinRect> {
        if !is_valid_window(hwnd) {
            return None;
        }
        // SAFETY: `MonitorFromWindow` accepts valid `HWND` and `MonitorInfo` sets `cb_size` first.
        unsafe {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if mon == 0 {
                return None;
            }
            let mut info = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                rc_monitor: WinRect::default(),
                rc_work: WinRect::default(),
                dw_flags: 0,
            };
            if GetMonitorInfoW(mon, &mut info) == 0 {
                return None;
            }
            (info.rc_work.width() > 0 && info.rc_work.height() > 0).then_some(info.rc_work)
        }
    }

    pub(super) fn active_window_work_area() -> Option<WinRect> {
        // SAFETY: `GetActiveWindow` returns the thread's active `HWND` or zero.
        let active = unsafe { GetActiveWindow() };
        if let Some(work) = get_monitor_work_area(active) {
            return Some(work);
        }
        let hwnd = find_window_hwnd();
        if let Some(work) = get_monitor_work_area(hwnd) {
            return Some(work);
        }
        let mut primary_work = WinRect::default();
        // SAFETY: `primary_work` is a stack-allocated `RECT` passed to `SPI_GETWORKAREA`.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut primary_work as *mut WinRect, 0) != 0
        };
        (ok && primary_work.width() > 0 && primary_work.height() > 0).then_some(primary_work)
    }
}

/// Display name for a reaction sender inside a thread: group member name when
/// resolved, the sender id as-is when numeric/unknown, thread name otherwise.
fn resolve_reactor_name(thread: &Thread, sender_id: &str) -> String {
    if sender_id.trim().is_empty() {
        return thread.name.clone();
    }
    if let Some(member) = thread
        .presentation
        .members
        .iter()
        .find(|m| m.id == sender_id && !m.name.trim().is_empty())
    {
        return member.name.clone();
    }
    // 1-1 threads carry the peer name on the thread itself.
    if !thread.is_group && !thread.name.trim().is_empty() {
        return thread.name.clone();
    }
    sender_id.to_string()
}
/// Find the message a reaction targets: ID match first (`message_id`, then
/// `client_message_id`), timestamp only as fallback (#1745). Timestamp-first
/// could attribute a reaction to an outgoing message in an earlier thread
/// when two threads share a timestamp.
fn find_reaction_target<'a>(
    messages: &'a [ChatMessage],
    ev: &crate::reactions::ReactionEvent,
) -> Option<&'a ChatMessage> {
    if !ev.message_id.is_empty() {
        if let Some(m) = messages.iter().find(|m| m.id == ev.message_id) {
            return Some(m);
        }
    }
    if !ev.client_message_id.is_empty() {
        if let Some(m) = messages
            .iter()
            .find(|m| m.client_message_id == ev.client_message_id)
        {
            return Some(m);
        }
    }
    if ev.ts > 0 {
        return messages.iter().find(|m| m.ts == ev.ts);
    }
    None
}
/// One backup request and its cancellation state shared with the worker.
pub struct BackupOperation {
    account_id: String,
    cancelled: std::sync::atomic::AtomicBool,
}

impl BackupOperation {
    fn cancel(&self) {
        self.cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Identifies the account and cache generation for a restored-media request.
pub struct BackupMediaScope {
    account_id: String,
    generation: u64,
    retired: std::sync::atomic::AtomicBool,
}

impl BackupMediaScope {
    fn is_current(&self) -> bool {
        !self.retired.load(std::sync::atomic::Ordering::SeqCst)
            && self.account_id == crate::account_manager::active_uin()
    }
}

struct PendingTextureUpload {
    image: egui::ColorImage,
    backup: Option<(std::sync::Arc<BackupMediaScope>, tokio::sync::OwnedSemaphorePermit)>,
}

/// Classifies a restored image fetch for the UI's existing retry policy.
pub enum BackupImageError {
    Stale,
    Transient,
    Permanent,
}

/// Request token tying an in-flight local SQLite page load to the selected account, conversation, and epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalHistoryRequest {
    account: String,
    thread_id: String,
    epoch: u64,
    sequence: u64,
}

impl LocalHistoryRequest {
    pub fn new(account: &str, thread_id: &str, epoch: u64, sequence: u64) -> Self {
        Self {
            account: account.into(),
            thread_id: thread_id.into(),
            epoch,
            sequence,
        }
    }

    pub fn is_current(
        &self,
        pending: Option<&Self>,
        account: &str,
        thread_id: &str,
        epoch: u64,
    ) -> bool {
        pending == Some(self) && self.targets(account, thread_id, epoch)
    }

    pub(super) fn targets(&self, account: &str, thread_id: &str, epoch: u64) -> bool {
        self.account == account && self.thread_id == thread_id && self.epoch == epoch
    }

    pub(super) fn account(&self) -> &str {
        &self.account
    }

    pub(super) fn thread_id(&self) -> &str {
        &self.thread_id
    }

    pub(super) fn epoch(&self) -> u64 {
        self.epoch
    }
}

/// Select the most recent non-hidden conversation when startup loads sidebar summaries without message bodies.
pub fn startup_selected_thread_index(threads: &[Thread], hidden: &HashSet<String>) -> Option<usize> {
    let newest = |thread: &Thread| {
        crate::clock::normalize_ts_ms(
            thread
                .messages
                .last()
                .map_or(thread.presentation.last_message_ts, |m| m.ts),
        )
    };
    threads
        .iter()
        .enumerate()
        .filter(|(_, thread)| !thread.presentation.hidden && !hidden.contains(&thread.id))
        .max_by_key(|(_, thread)| newest(thread))
        .or_else(|| threads.iter().enumerate().max_by_key(|(_, thread)| newest(thread)))
        .map(|(index, _)| index)
}

pub enum GuiEvent {
    /// Result of a Settings folder/file picker run on a background thread.
    SettingsPathPicked {
        uin: String,
        epoch: u64,
        purpose: PickPurpose,
        pick: FolderPick,
    },
    /// Terminal response for a Settings authorization action.
    NotificationAuthorization {
        request_id: u64,
        result: Result<
            crate::native_notifications::AuthorizationStatus,
            crate::native_notifications::NotificationError,
        >,
    },
    /// Result of a user-initiated backup file selection.
    BackupFileSelected {
        operation: std::sync::Arc<BackupOperation>,
        path: Option<std::path::PathBuf>,
    },
    /// Result of temporary local backup-key recovery.
    BackupKeyRecovered {
        operation: std::sync::Arc<BackupOperation>,
        result: Result<zeroize::Zeroizing<String>, String>,
    },
    /// Non-sensitive phase update from the importer.
    BackupProgress {
        operation: std::sync::Arc<BackupOperation>,
        phase: String,
    },
    /// Terminal response for the local backup import.
    BackupImportFinished {
        operation: std::sync::Arc<BackupOperation>,
        result: Result<(crate::backup::BackupImportSummary, Vec<Thread>, bool), String>,
    },
    QrReady {
        qr_login: QrLogin,
        qr_image: egui::ColorImage,
    },
    QrScanned {
        name: String,
    },
    QrFailed(String),
    LoginSuccess {
        name: String,
        uin: String,
        avatar: Option<String>,
    },
    LoginFailed(crate::login_error::LoginFailure),
    FriendsLoaded {
        account: String,
        epoch: u64,
        ids: HashSet<String>,
    },
    ThreadsUpdated {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
    },
    /// Account- and epoch-scoped thread update emitted by Phone Sync V1/V2 importers.
    SyncThreadsUpdated {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
    },
    StartupThreadsLoaded {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
    },
    LocalHistoryLoaded {
        request: LocalHistoryRequest,
        thread: Option<Thread>,
    },
    /// A batch received directly from a live message transport.
    LiveThreadsUpdated {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
    },
    /// Hydrated historical messages loaded from SQLite/cloud; merged for display without firing live triggers.
    HistoryThreadsLoaded {
        threads: Vec<Thread>,
        account_uin: String,
        epoch: u64,
        /// From a "Tải thêm" click: draw the rows it adds above the open chat's window.
        user_initiated: bool,
        /// Trim the thread below this (`history_sync::history_window_edge`); `None` keeps all.
        window_edge_ts: Option<i64>,
    },
    /// The Windows settings worker completed the queued write.
    #[cfg(windows)]
    SettingsSaveFailed,
    /// The Windows settings worker finished processing queued writes before exit.
    #[cfg(windows)]
    SettingsFlushed,
    MessageSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
        mentions: Vec<crate::chat::OutgoingMention>,
    },
    StyledMessageSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
        text_effect: crate::chat::TextEffect,
        mentions: Vec<crate::chat::OutgoingMention>,
    },
    StickerSent {
        client_message_id: String,
        thread_id: String,
        msg_id: String,
        sticker_id: u64,
        cate_id: u64,
        sticker_type: u32,
    },
    AttachmentSent {
        thread_id: String,
        msg: ChatMessage,
    },
    VoicePlaybackStarted {
        handle: crate::audio::VoicePlaybackHandle,
    },
    VoicePlaybackFallback {
        msg_id: String,
        notice: String,
    },
    VoicePlaybackFailed {
        msg_id: String,
        error: String,
    },
    /// Files resolved by a picker, paste or drop, ready to join the composer queue
    /// of the thread that started the pick (`thread_id`), even if the user has
    /// switched conversations before the preview finished.
    AttachmentsPrepared {
        thread_id: String,
        batch: attachments::PreparedBatch,
    },
    StickerImageReady {
        key: String,
        image: egui::ColorImage,
    },
    /// Wake the GUI to drain the latest call video frames.
    VideoFramesReady(std::sync::Arc<VideoFrameMailbox>),
    /// Camera capture failed for a call's video generation.
    CallCameraFailed { generation: u64, error: String },
    StickerImageFailed {
        key: String,
        permanent: bool,
    },
    /// A restored image and the permit covering its decoded pixels until the UI consumes them.
    BackupImageFetched {
        scope: std::sync::Arc<BackupMediaScope>,
        key: String,
        result: Result<(egui::ColorImage, tokio::sync::OwnedSemaphorePermit), BackupImageError>,
    },
    ZInstantCardLoaded {
        msg_id: String,
        card: crate::chat::OaRichCard,
    },
    /// Stitched map preview image is ready for GPU texture upload.
    MapImageReady {
        key: String,
        image: egui::ColorImage,
    },
    /// Map preview fetch or decode failed; UI should transition out of loading state.
    MapImageFailed {
        key: String,
        error: String,
    },
    StickerStoreLoaded(Vec<crate::chat::StickerPackInfo>),
    StickerPackItemsLoaded {
        cate_id: u64,
        name: String,
        items: Vec<crate::chat::StickerItem>,
    },
    StickerSearchResults {
        keyword: String,
        items: Vec<crate::chat::StickerItem>,
    },
    StickerSuggestKeywordsLoaded(Vec<String>),
    ComposerStickerSuggestions {
        keyword: String,
        items: Vec<crate::chat::StickerItem>,
    },
    LinkPreviewReady(crate::chat::LinkMetadata),
    MessageTranslated {
        thread_id: String,
        msg_id: String,
        text: String,
        /// Generation lúc request được gửi; stale completion bị bỏ qua.
        generation: u64,
    },
    GroupMembersLoaded {
        group_id: String,
        members: Vec<crate::chat::SidebarMember>,
    },
    PhoneLookupSuccess(crate::chat::PhoneLookupResult),
    PhoneLookupFailed(String),
    FriendStatusChecked {
        user_id: String,
        status: crate::chat::FriendshipStatus,
        online: Option<(bool, String)>,
        is_oa: bool,
    },
    QuoteSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
        quoted: ChatMessage,
        mentions: Vec<crate::chat::OutgoingMention>,
    },
    Reacted {
        thread_id: String,
        msg_id: String,
        ts: i64,
        reaction: String,
    },
    ReactionEventsReceived(Vec<crate::reactions::ReactionEvent>),
    MessageDeleted {
        thread_id: String,
        msg_id: String,
        ts: i64,
    },
    SavedItemsUpdated {
        account: String,
        epoch: u64,
        items: Vec<crate::store::SavedItem>,
    },
    MessageRecalled {
        thread_id: String,
        msg_id: String,
        ts: i64,
    },
    /// Sửa tin xong (WaveA3): tin cũ đã recall + tin mới đã gửi.
    /// GUI: thay text cũ = text mới, gắn `edited`, lưu bản cũ vào SQLite.
    MessageEdited {
        thread_id: String,
        old_msg_id: String,
        old_text: String,
        new_text: String,
        new_msg_id: String,
        new_ts: i64,
    },
    /// Thu hồi tin cũ thất bại khi sửa tin (#389): giữ nguyên tin cũ, trả lại nội dung đang sửa.
    MessageEditFailed {
        thread_id: String,
        is_group: bool,
        old_msg_id: String,
        old_msg_ts: i64,
        old_text: String,
        new_text: String,
        reason: String,
    },
    /// Tin nhắn tự xoá đã hết hạn (worker sweep 2s) — apply text biến mất vào GUI.
    VanishExpired {
        thread_id: String,
        expired_ids: Vec<String>,
    },
    /// Worker đã persist vanish xong — apply `VanishSetting` vào thread RAM.
    VanishSettingChanged {
        thread_id: String,
        duration_sec: i64,
        started_at_sec: i64,
    },
    ForwardFinished {
        target_name: String,
        error: Option<String>,
    },
    ScreenshotCaptured {
        thread_id: String,
        generation: u64,
        path: std::path::PathBuf,
        width: u32,
        height: u32,
        image: egui::ColorImage,
    },
    TypingEventsReceived(Vec<crate::chat::TypingEvent>),
    SeenEventsReceived(Vec<crate::chat::SeenEvent>),
    ReadPointsSynced {
        account: String,
        epoch: u64,
        points: Vec<crate::unread::ClearUnreadEvent>,
    },
    SendFailed {
        thread_id: String,
        text: String,
        error: String,
        mentions: Vec<crate::chat::ComposerMention>,
    },
    SessionExpired(String),
    /// The server could not be reached: the session is intact, show it and retry (#21).
    SessionUnreachable(String),
    /// `zalo_history.db` + `threads_cache.json` were removed on request (#21).
    LocalDataWiped {
        wipe_gen: u64,
    },
    CallStateChanged(String),
    IncomingCall {
        call_id: i64,
        caller_id: String,
        caller_name: String,
        is_video: bool,
        is_group: bool,
    },
    CallRejected {
        code: i64,
        reason: String,
    },
    StatusUpdate(String),
    RefreshFinished {
        threads: usize,
        messages: usize,
        errors: Vec<String>,
        manual: bool,
    },
    ScheduledListUpdated,
    SyncFinished {
        added: usize,
        errors: Vec<String>,
        cancelled: bool,
    },
    UpdateCheckFinished {
        result: Result<UpdateCheckResult, String>,
        silent: bool,
    },
    UpdateDownloadStatus {
        downloading: bool,
        message: String,
    },
    UpdateDownloadProgress {
        downloaded: u64,
        total: u64,
    },
    UpdateAppliedAndRestarting(String),
    SocialProfileLoaded(Result<crate::feed::SocialUserProfile, String>),
    SocialAvatarsLoaded(Result<Vec<crate::feed::FeedMedia>, String>),
    SocialTimelineLoaded(
        Result<
            (
                Vec<crate::feed::SocialUserProfile>,
                Vec<crate::feed::FeedItem>,
            ),
            String,
        >,
    ),
    MuteSnapshotSynced {
        account: String,
        epoch: u64,
        mute_map: HashMap<String, i64>,
    },
    PinnedSnapshotSynced {
        account: String,
        epoch: u64,
        pinned_ids: Vec<String>,
    },
    MuteEventsReceived {
        account: String,
        epoch: u64,
        events: Vec<crate::chat::MuteControlEvent>,
    },
    /// Real-time or polled group membership/metadata control events (`act_type == "group"`).
    GroupEventsReceived {
        account: String,
        epoch: u64,
        events: Vec<crate::chat::GroupControlEvent>,
    },
    /// Server-synced `archived_chat_status` setting for the active account.
    ArchivedChatStatusSynced {
        uin: String,
        activation_gen: u64,
        enabled: bool,
    },
    /// Completion event for toggling `split_priority_inbox` (`archivedChatStatus`).
    ArchivedChatStatusUpdated {
        uin: String,
        activation_gen: u64,
        enabled: bool,
        previous: bool,
        op_seq: u64,
        error: Option<String>,
    },
    /// Server-synced archived conversation list snapshot (`/api/archivedchat/list`).
    ArchivedChatListSynced {
        uin: String,
        activation_gen: u64,
        items: Option<Vec<crate::chat::ArchivedChatItem>>,
        version: i64,
    },
    /// Completion event for moving a conversation between "Ưu tiên" and "Khác".
    ArchivedThreadUpdated {
        uin: String,
        activation_gen: u64,
        thread_id: String,
        is_group: bool,
        archived: bool,
        previous_archived: bool,
        op_seq: u64,
        version: i64,
        synced_snapshot: Option<(Vec<crate::chat::ArchivedChatItem>, i64)>,
        error: Option<String>,
    },
    PhoneSyncProgress {
        uin: String,
        progress: f32,
        status: String,
    },
    PhoneSyncFinished {
        uin: String,
        threads: Vec<Thread>,
        protocol: crate::history_sync::PhoneSyncProtocol,
        added: usize,
        phone_added: usize,
        cloud_added: usize,
        active_threads: usize,
        conversations_discovered: usize,
        cancelled: bool,
        failure_reason: Option<crate::sync_state::SyncFailureReason>,
        error: Option<String>,
        /// Why the phone (Sync V2) step could not start, captured by the worker for this run.
        phone_error: Option<String>,
        warnings: Vec<String>,
    },
    /// Result of pinning/unpinning a single chat message through the board API.
    MessagePinResult {
        epoch: u64,
        thread_id: String,
        msg_id: String,
        pin: bool,
        topic_id: String,
        error: Option<String>,
    },
    /// Detail of one group poll, or why it could not be read.
    PollDetailLoaded {
        poll_id: String,
        result: Result<crate::poll::PollDetail, String>,
    },
    /// Outcome of `WorkerCmd::VotePoll`: the reply's options, or the error.
    PollVoted {
        poll_id: String,
        result: Result<Vec<crate::poll::PollOption>, String>,
    },
    /// Outcome of `WorkerCmd::CreatePoll`.
    PollCreated {
        epoch: u64,
        group_id: String,
        result: Result<crate::poll::PollDetail, String>,
    },
    /// Outcome of `WorkerCmd::AddPollOption`.
    PollOptionAdded {
        poll_id: String,
        result: Result<Vec<crate::poll::PollOption>, String>,
    },
    /// Outcome of `WorkerCmd::LockPoll`.
    PollLocked {
        poll_id: String,
        result: Result<(), String>,
    },
    /// Polls fetched from a group's board (`/api/board/list`).
    GroupPollsLoaded {
        epoch: u64,
        group_id: String,
        result: Result<Vec<crate::poll::PollDetail>, String>,
    },
    /// Outcome of `WorkerCmd::SendSeen` when both attempts failed, so `last_sent_seen` can retry (#433).
    SendSeenFailed {
        thread_id: String,
        gmi: String,
    },
    /// Server-side pinned board items for one conversation.
    BoardPinsUpdated {
        epoch: u64,
        thread_id: String,
        topics: Vec<crate::chat::BoardTopic>,
        error: Option<String>,
    },
    ProxyUpdated(Result<Option<String>, String>),
    FileDownloaded(Result<(String, String), String>),
    /// An attachment download for account `origin` started; `id` cancels it with
    /// `WorkerCmd::CancelDownload`.
    DownloadStarted {
        id: u64,
        origin: crate::download::DownloadOrigin,
        file_name: String,
    },
    /// Bytes received so far of download `id`; `total` when the server sent a length.
    DownloadProgress {
        id: u64,
        origin: crate::download::DownloadOrigin,
        received: u64,
        total: Option<u64>,
    },
    /// Download `id` ended: `result` is `(file_name, full_path)` or the error, `None` when the
    /// task was dropped before it finished.
    DownloadFinished {
        id: u64,
        origin: crate::download::DownloadOrigin,
        result: Option<Result<(String, String), String>>,
    },
    /// Answer to `WorkerCmd::SaveMedia`; `result` is `(file_name, full_path)`.
    MediaSaved {
        url: String,
        result: Result<(String, String), String>,
    },
    /// Answer from background clipboard image encoding/writing (#306).
    ImageCopyFinished(Result<(), String>),
    /// Decoded preview texture + original image payload + OS printer list for print dialog.
    PrintImageReady {
        request_id: u64,
        printers: Vec<crate::image_print::PrinterInfo>,
        image_bytes: std::sync::Arc<Vec<u8>>,
        image_dims: (u32, u32),
        preview: egui::ColorImage,
    },
    /// Failed to fetch/decode image for printing; still surfaces detected OS printers.
    PrintImageFailed {
        request_id: u64,
        printers: Vec<crate::image_print::PrinterInfo>,
        error: String,
    },
    /// Completion of `WorkerCmd::ExecuteImagePrint`.
    ImagePrintFinished {
        request_id: u64,
        result: Result<String, String>,
    },
    /// Completion of `WorkerCmd::ExportPrintPagePng`; `result` is `(file_name, full_path)`.
    PrintPageExported {
        request_id: u64,
        result: Result<(String, String), String>,
    },
    /// Answer to `WorkerCmd::SaveAlbum`; `result` is `(saved, failed, folder_path)`.
    AlbumSaved {
        album_key: String,
        result: Result<(usize, usize, String), String>,
    },
    /// Worker đã tải + trích text xem trước tài liệu (session-only).
    DocPreviewReady {
        msg_id: String,
        text: String,
        thumb: Option<egui::ColorImage>,
        pages_png: Vec<Box<[u8]>>,
    },
    /// Worker báo lỗi xem trước tài liệu (quá lớn / định dạng cũ / lỗi mạng).
    DocPreviewFailed {
        msg_id: String,
        err: String,
    },
    LoggedOut,
    HistoryReachedStart {
        thread_id: String,
        account_uin: String,
    },
    /// Worker finished a `LoadGroupHistory` request; `completed` is false on retryable error/drop.
    HistoryLoadFinished {
        thread_id: String,
        account_uin: String,
        completed: bool,
    },
    /// Account-scoped status bar update emitted by history loading tasks.
    HistoryStatusUpdate {
        text: String,
        account_uin: String,
    },
    /// An account that is signed in but not shown received new messages.
    BackgroundAccountActivity(crate::background_accounts::BackgroundActivity),
    AccountSwitched {
        uin: String,
        epoch: u64,
        name: String,
        avatar: Option<String>,
        send2me_id: String,
        threads: Vec<Thread>,
    },
    AccountSwitchFailed(String),
    /// Worker thread đã nạp xong note + watch của 1 nhóm (DB off UI thread).
    /// `note: None` = DB lỗi → disable editor, hiện retry.
    GroupNoteLoaded {
        thread_id: String,
        uin: String,
        note: Option<String>,
        watch: Vec<String>,
        error: Option<String>,
    },
    /// Kết quả auto-save note (debounce) từ worker thread.
    GroupNoteSaved {
        thread_id: String,
        saved_at_label: String,
        error: Option<String>,
    },
    /// Worker thread đã tính xong stats nhóm (DB + RAM snapshot).
    GroupStatsReady {
        thread_id: String,
        uin: String,
        stats: crate::group_stats::GroupStats,
    },
    /// 1..n reminder tới giờ (worker tick claim) → toast + click nhảy tới tin (WaveA1).
    ReminderDue(Vec<crate::store::ReminderItem>),
    /// Danh sách reminder thay đổi (thêm/xoá) → refresh modal (WaveA1).

    ReminderListUpdated,
    /// Script per-thread chạy xong → toast output (worker tick / on_message / chạy thử).
    ScriptToast { thread_id: String, message: String },
    /// Kết quả rời nhóm gửi từ worker thread
    GroupLeft {
        uin: String,
        activation_gen: u64,
        group_id: String,
        success: bool,
        error: Option<String>,
    },
    /// Log script của thread đang mở thay đổi → drawer Scripts refresh.
    ScriptLogsUpdated { thread_id: String },
    /// Kết quả tóm tắt nhóm chạy off-UI-thread (`INV-3`).
    GroupSummaryReady { message: String },
    /// Danh sách script của thread đã nạp từ SQLite off-UI-thread (`INV-3`).
    ThreadScriptsLoaded {
        thread_id: String,
        scripts: Vec<crate::thread_script::ThreadScript>,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
    /// Kết quả lưu / xoá / bật-tắt script trong SQLite off-UI-thread (`INV-3`).
    ThreadScriptSaved {
        thread_id: String,
        close_editor: bool,
        ok: bool,
        toast: Option<String>,
        logs: Option<Vec<crate::thread_script::ScriptLog>>,
    },
    /// Kết quả chạy thử script Rhai off-UI-thread (`INV-3`).
    ThreadScriptRunResult {
        thread_id: String,
        output: String,
        outbox: Vec<crate::thread_script::OutboxMsg>,
        toasts: Vec<String>,
        is_group: bool,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
    /// Worker detected an OS sleep/hibernate wall-clock jump exceeding the threshold.
    SystemWakeDetected { jump_secs: i64 },
    /// Periodic 5-second watchdog heartbeat emitted only when idle auto-lock is active.
    LockWatchdogTick,
    BridgeRelayedSendDone {
        task: crate::citilap_bridge::DeskZaloRelayedTask,
        outcome: String,
        external_msg_id: String,
        error_message: String,
    },
    /// Worker completed credential wipe and session teardown after forgot-passcode sign-out.
    ForgotLockSignedOut,
}

/// Returns `(has_error, has_warning)` from the latest completed phone sync report.
pub fn sync_report_has_issue(report: Option<&crate::history_sync::PhoneSyncReport>) -> (bool, bool) {
    match report {
        Some(rep) if rep.failure_reason.is_some() || rep.error.is_some() => (true, false),
        Some(rep) if !rep.warnings.is_empty() => (false, true),
        _ => (false, false),
    }
}

/// Builds a concise, live hover tooltip for the sidebar Sync Center button.
pub fn sync_sidebar_tooltip(
    phone_busy: bool,
    history_busy: bool,
    phone_progress: f32,
    phone_status: &str,
    snapshot: Option<&crate::sync_state::SyncProgressSnapshot>,
    report: Option<&crate::history_sync::PhoneSyncReport>,
) -> String {
    if phone_busy {
        let safe_prog = clamp_progress_fraction(phone_progress);
        let pct = (safe_prog * 100.0).round() as u32;
        if let Some(snap) = snapshot {
            let batches = match snap.total_batches {
                Some(total) if total > 0 => format!("Gói {}/{}", snap.received_batches, total),
                _ if snap.received_batches > 0 => format!("{} gói", snap.received_batches),
                _ => "Đang chờ gói".to_string(),
            };
            let state = match &snap.step {
                crate::sync_state::SyncSessionStep::WaitingConfirm => {
                    "Đang chờ xác nhận trên điện thoại"
                }
                crate::sync_state::SyncSessionStep::Preparing => {
                    "Điện thoại đang chuẩn bị dữ liệu"
                }
                crate::sync_state::SyncSessionStep::ReceivingBackup => "Đang nhận dữ liệu",
                crate::sync_state::SyncSessionStep::Fulfilled => "Đang lưu vào cơ sở dữ liệu",
                crate::sync_state::SyncSessionStep::FallbackV1 => "Đang dùng Sync V1 dự phòng",
                _ => "Đang đồng bộ từ điện thoại",
            };
            if snap.imported_messages > 0 {
                return format!(
                    "Trung tâm đồng bộ · {pct}% · {state} ({batches} · +{} tin)",
                    snap.imported_messages
                );
            }
            return format!("Trung tâm đồng bộ · {pct}% · {state} ({batches})");
        }
        if !phone_status.trim().is_empty() {
            return format!("Trung tâm đồng bộ · {pct}% · {}", phone_status.trim());
        }
        return format!("Trung tâm đồng bộ · Đang đồng bộ điện thoại ({pct}%)");
    }
    if history_busy {
        return "Trung tâm đồng bộ · Đang đồng bộ lịch sử Nhóm & Cloud…".to_string();
    }
    let (has_err, has_warn) = sync_report_has_issue(report);
    if !phone_status.trim().is_empty() {
        let prefix = if has_err {
            "Đồng bộ gần nhất gặp lỗi"
        } else if has_warn {
            "Đồng bộ gần nhất có cảnh báo"
        } else {
            "Trung tâm đồng bộ"
        };
        return format!("{prefix} · {} (Bấm để mở)", phone_status.trim());
    }
    "Trung tâm đồng bộ (Điện thoại, Nhóm & Cloud)".to_string()
}

/// Maps a typed [`crate::sync_state::SyncFailureReason`] to a concise Vietnamese diagnostic string.
pub fn sync_failure_reason_label(reason: &crate::sync_state::SyncFailureReason) -> String {
    use crate::sync_state::SyncFailureReason;
    match reason {
        SyncFailureReason::ConnectTimeout => {
            "Hết thời gian chờ điện thoại kết nối và xác nhận yêu cầu đồng bộ.".to_string()
        }
        SyncFailureReason::BatchTimeout => {
            "Hết thời gian chờ điện thoại gửi gói dữ liệu đồng bộ.".to_string()
        }
        SyncFailureReason::WakeupTimeout => {
            "Hết thời gian chờ điện thoại thức dậy và tiếp tục đồng bộ.".to_string()
        }
        SyncFailureReason::SessionRecordTimeout => {
            "Hết thời gian chờ khóa phiên giải mã từ điện thoại.".to_string()
        }
        SyncFailureReason::UserRejected => {
            "Điện thoại đã từ chối yêu cầu đồng bộ.".to_string()
        }
        SyncFailureReason::UserCancelled => {
            "Người dùng đã hủy yêu cầu đồng bộ.".to_string()
        }
        SyncFailureReason::MobileBusy => {
            "Điện thoại đang bận đồng bộ hoặc khôi phục dữ liệu.".to_string()
        }
        SyncFailureReason::MobileLowStorage => {
            "Điện thoại không đủ dung lượng trống để chuẩn bị dữ liệu đồng bộ.".to_string()
        }
        SyncFailureReason::MobileLogout => {
            "Zalo trên điện thoại đã đăng xuất.".to_string()
        }
        SyncFailureReason::SocketClosed => {
            "Kết nối WebSocket bị ngắt trong quá trình đồng bộ.".to_string()
        }
        SyncFailureReason::ProtocolError(code) => {
            format!("Lỗi giao thức đồng bộ từ máy chủ Zalo (mã {code}).")
        }
        SyncFailureReason::CryptoError => {
            "Lỗi giải mã hoặc xác thực gói dữ liệu đồng bộ.".to_string()
        }
    }
}

/// Formats an accurate Vietnamese completion summary for a finished phone sync run.
pub fn phone_sync_completion_message(
    report: &crate::history_sync::PhoneSyncReport,
    cancelled: bool,
    phone_error: Option<&str>,
) -> String {
    use crate::history_sync::PhoneSyncProtocol;
    use crate::sync_state::SyncFailureReason;

    let discover_note = if report.conversations_discovered > 0 {
        format!(", phát hiện {} hội thoại", report.conversations_discovered)
    } else {
        String::new()
    };
    let warning_note = report
        .warnings
        .first()
        .map(|first| {
            format!(
                " · {} cảnh báo (vd. {})",
                report.warnings.len(),
                crate::history_sync::sanitize_sync_warning(first)
            )
        })
        .unwrap_or_default();

    if cancelled || matches!(report.failure_reason, Some(SyncFailureReason::UserCancelled)) {
        if report.phone_added > 0 || report.cloud_added > 0 || report.added > 0 {
            let mut parts = Vec::new();
            if report.phone_added > 0 {
                parts.push(format!("{} tin từ điện thoại", report.phone_added));
            }
            if report.cloud_added > 0 {
                parts.push(format!("{} tin từ Cloud/Nhóm", report.cloud_added));
            }
            if parts.is_empty() {
                parts.push(format!("{} tin mới", report.added));
            }
            return format!(
                "Đã dừng đồng bộ (đã lưu {}; {} hội thoại{discover_note}).{warning_note}",
                parts.join(" và "),
                report.active_threads
            );
        }
        return "Đã hủy đồng bộ tin nhắn từ điện thoại.".to_string();
    }

    if let Some(reason) = report.failure_reason.as_ref() {
        let reason_text = sync_failure_reason_label(reason);
        if report.phone_added > 0 || report.cloud_added > 0 || report.added > 0 {
            let mut parts = Vec::new();
            if report.phone_added > 0 {
                parts.push(format!("{} tin từ điện thoại", report.phone_added));
            }
            if report.cloud_added > 0 {
                parts.push(format!("{} tin từ Cloud/Nhóm", report.cloud_added));
            }
            if parts.is_empty() {
                parts.push(format!("{} tin mới", report.added));
            }
            return format!(
                "⚠️ Đồng bộ chưa hoàn tất ({reason_text}) Đã lưu {} ({} hội thoại{discover_note}).{warning_note}",
                parts.join(" và "),
                report.active_threads
            );
        }
        return format!("⚠️ Đồng bộ điện thoại không thành công: {reason_text}{warning_note}");
    }

    match report.protocol {
        PhoneSyncProtocol::V2 | PhoneSyncProtocol::V1 => {
            let proto_label = match report.protocol {
                PhoneSyncProtocol::V2 => "Sync V2",
                PhoneSyncProtocol::V1 => "Sync V1",
                PhoneSyncProtocol::CloudOnly => "Cloud/Nhóm",
            };
            let prefix = if !report.warnings.is_empty() {
                "Đồng bộ chưa đầy đủ"
            } else {
                "Đã hoàn tất đồng bộ"
            };
            if report.phone_added > 0 {
                if report.cloud_added > 0 {
                    format!(
                        "{prefix} ({proto_label}): {} tin mới từ điện thoại và {} tin từ Cloud/Nhóm ({} hội thoại{discover_note}).{warning_note}",
                        report.phone_added, report.cloud_added, report.active_threads
                    )
                } else {
                    format!(
                        "{prefix} ({proto_label}): {} tin mới từ điện thoại ({} hội thoại{discover_note}).{warning_note}",
                        report.phone_added, report.active_threads
                    )
                }
            } else if report.cloud_added > 0 {
                format!(
                    "{prefix} ({proto_label}): điện thoại đã xác nhận, không có tin mới (đã cập nhật mới nhất) · {} tin mới từ Cloud/Nhóm ({} hội thoại{discover_note}).{warning_note}",
                    report.cloud_added, report.active_threads
                )
            } else {
                format!(
                    "{prefix} ({proto_label}): điện thoại đã xác nhận, không có tin nhắn mới (dữ liệu đã cập nhật mới nhất, {} hội thoại{discover_note}).{warning_note}",
                    report.active_threads
                )
            }
        }
        PhoneSyncProtocol::CloudOnly => {
            let err_detail = report.error.as_deref().or(phone_error);
            let cloud_count = report.cloud_added.max(report.added);
            if let Some(err) = err_detail {
                if cloud_count > 0 {
                    let prefix = if !report.warnings.is_empty() {
                        "Đồng bộ chưa đầy đủ"
                    } else {
                        "Đã hoàn tất Cloud/Nhóm"
                    };
                    format!(
                        "{prefix}: {cloud_count} tin mới từ Cloud/Nhóm ({} hội thoại{discover_note}). Không đồng bộ được từ điện thoại: {err}{warning_note}",
                        report.active_threads
                    )
                } else {
                    format!("⚠️ Đồng bộ thất bại: {err}{warning_note}")
                }
            } else {
                let prefix = if !report.warnings.is_empty() {
                    "Đồng bộ chưa đầy đủ"
                } else {
                    "Đã hoàn tất"
                };
                format!(
                    "{prefix} đồng bộ Cloud/Nhóm: {cloud_count} tin mới ({} hội thoại{discover_note}).{warning_note}",
                    report.active_threads
                )
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_title: String,
    pub release_notes: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub expected_sha256: Option<String>,
    pub published_at: String,
}

/// Compare semantic versions (`"v0.0.2"` > `"0.0.1"`).
pub(crate) fn default_quick_reply_items() -> Vec<String> {
    vec![
        "Anh/em đang bận chút, lát gọi lại nhé!".into(),
        "Đang trong cuộc họp, nhắn tin giúp mình nhé.".into(),
        "Hiện không tiện nghe máy, có việc gì gấp không ạ?".into(),
        "Đang ngoài đường ồn quá, lát về mình gọi lại nha.".into(),
    ]
}

/// Compare semantic versions (`"v0.0.2"` > `"0.0.1"`).
pub fn is_newer_semver(remote: &str, current: &str) -> bool {
    crate::updater::is_newer_semver(remote, current)
}

/// Query GitHub Releases API (`/repos/ctdoteam1110/ctdozlite/releases/latest`) for updates.
pub async fn check_github_release_cli() -> Result<UpdateCheckResult, String> {
    worker::fetch_github_latest_release(AppSettings::read_receive_beta_from_disk()).await
}

#[derive(Debug, Clone)]
struct ActiveCallOverlay {
    partner_id: String,
    partner_name: String,
    is_video: bool,
    is_group: bool,
    state_label: String,
    started_at: std::time::Instant,
    mic_muted: bool,
    cam_enabled: bool,
    is_incoming_ringing: bool,
    error_code: Option<i64>,
    error_reason: Option<String>,
    speaker_view: bool,
    pinned_tile_idx: usize,
    call_page: usize,
    members_popover_open: bool,
    invite_search_query: String,
    quick_reply_popover_open: bool,
}

impl ActiveCallOverlay {
    /// Creates an active call overlay state with consistent defaults across call entry points.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        partner_id: String,
        partner_name: String,
        is_video: bool,
        is_group: bool,
        state_label: String,
        cam_enabled: bool,
        is_incoming_ringing: bool,
    ) -> Self {
        Self {
            partner_id,
            partner_name,
            is_video,
            is_group,
            state_label,
            started_at: std::time::Instant::now(),
            mic_muted: false,
            cam_enabled,
            is_incoming_ringing,
            error_code: None,
            error_reason: None,
            speaker_view: false,
            pinned_tile_idx: 0,
            call_page: 0,
            members_popover_open: false,
            invite_search_query: String::new(),
            quick_reply_popover_open: false,
        }
    }
}

#[derive(Debug, Clone)]
struct ImageViewerModal {
    tex_key: String,
    hd_tex_key: Option<String>,
    full_url: String,
    title: String,
    sender: String,
    time: String,
    zoom: f32,
    pan: Vec2,
    /// Every photo of the open conversation, oldest first, for prev/next browsing.
    /// Filled lazily by the viewer on its first frame (empty = not built yet).
    gallery: Vec<GalleryPhoto>,
    /// Position of the shown photo in `gallery`.
    gallery_index: usize,
}

struct ImagePrintModal {
    request_id: u64,
    needs_focus: bool,
    url: String,
    fallback_url: Option<String>,
    title: String,
    loading: bool,
    printing: bool,
    exporting: bool,
    show_margin_guide: bool,
    show_advanced: bool,
    error: Option<String>,
    printers: Vec<crate::image_print::PrinterInfo>,
    options: crate::image_print::PrintOptions,
    image_bytes: Option<std::sync::Arc<Vec<u8>>>,
    image_dims: Option<(u32, u32)>,
    preview_source: Option<std::sync::Arc<egui::ColorImage>>,
    preview_key: Option<(u8, bool, bool, crate::image_print::PrintColorMode)>,
    preview_tex: Option<TextureHandle>,
}

/// One photo the image viewer can step to.
#[derive(Debug, Clone)]
struct GalleryPhoto {
    tex_key: String,
    thumb_url: String,
    full_url: String,
    title: String,
    sender: String,
    time: String,
}

#[derive(Debug, Clone)]
struct MapViewerModal {
    /// Target pin latitude.
    lat: f64,
    /// Target pin longitude.
    lon: f64,
    /// Current viewport center latitude (changes when panning).
    center_lat: f64,
    /// Current viewport center longitude (changes when panning).
    center_lon: f64,
    /// Current Slippy Map zoom level (`3..=18`).
    zoom: u8,
    /// Visual drag offset while panning before releasing the pointer.
    drag_offset: Vec2,
    title: Option<String>,
    address: Option<String>,
    sender: String,
    time: String,
}

#[derive(Debug, Clone)]
pub(crate) struct VideoPlayerModal {
    pub url: String,
    pub title: String,
    pub sender: String,
    pub time: String,
    pub thumb_key: Option<String>,
    pub is_downloaded: bool,
    pub is_downloading: bool,
    pub play_on_download: bool,
    pub cached_path: Option<std::path::PathBuf>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FeedModalTab {
    Profile,
    Avatars,
    Packet50001,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContactsSubTab {
    Friends,
    Groups,
    FriendRequests,
    GroupInvites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    Account,
    Privacy,
    Sync,
    DataStorage,
    Appearance,
    Notifications,
    Messages,
    Utilities,
    Update,
}
fn settings_default_true() -> bool {
    true
}

/// Rule lọc của 1 Chat Folder (WaveA3, Telegram-style).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct ChatFolder {
    /// Tên hiển thị (duy nhất, trim).
    pub name: String,
    /// Lọc theo nhãn phân loại (thread_labels). Rỗng = mọi nhãn.
    pub labels: Vec<String>,
    /// Chỉ thread 1-1 (cá nhân).
    pub only_direct: bool,
    /// Chỉ nhóm.
    pub only_groups: bool,
    /// Chỉ thread có tin chưa đọc.
    pub only_unread: bool,
    /// Gán tay theo thread id (chuột phải → thêm/bỏ).
    pub thread_ids: Vec<String>,
}

impl ChatFolder {
    /// `true` khi folder không có rule nào (hiện tất cả như tab Tất cả).
    pub fn is_empty_rule(&self) -> bool {
        self.labels.is_empty()
            && self.thread_ids.is_empty()
            && !self.only_direct
            && !self.only_groups
            && !self.only_unread
    }

    pub(crate) fn matches_label(
        &self,
        thread_id: &str,
        labels: &HashMap<String, String>,
    ) -> bool {
        if self.labels.is_empty() {
            return true;
        }
        labels
            .get(thread_id)
            .is_some_and(|l| self.labels.iter().any(|x| x == l))
    }
}

/// Tin đang sửa (WaveA3): editor mở với text cũ; Enter = recall cũ + gửi mới.
#[derive(Debug, Clone)]
pub(crate) struct EditingMessage {
    pub thread_id: String,
    pub is_group: bool,
    pub msg_id: String,
    pub msg_ts: i64,
    pub old_text: String,
    pub draft: String,
}
/// Display mode for the floating notification bubble near the system tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayBubbleMode {
    /// Rich corner chat bubble with sender name, message preview, and quick reply.
    #[default]
    Full,
    /// Compact single-line count notice ("Có n tin nhắn mới") without message content.
    Simple,
    /// Disable the tray notification bubble completely so it never overlaps other windows.
    Off,
}

impl TrayBubbleMode {
    /// Vietnamese option title shown in the Notifications settings panel.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Full => "Bong bóng chat đầy đủ",
            Self::Simple => "Thông báo đơn giản (Có n tin nhắn mới)",
            Self::Off => "Tắt bong bóng ở khay hệ thống",
        }
    }

    /// Vietnamese description explaining how the mode behaves.
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Full => {
                "Hiển thị bong bóng xem trước người gửi, nội dung tin nhắn và trả lời nhanh"
            }
            Self::Simple => {
                "Chỉ hiển thị thông báo gọn nhẹ dạng \"Có n tin nhắn mới\", ẩn nội dung tin nhắn"
            }
            Self::Off => {
                "Không hiển thị bong bóng nổi ở khay hệ thống để tránh đè lên các màn hình khác"
            }
        }
    }
}

/// Format the simple count-only tray notification text ("Có n tin nhắn mới").
pub(crate) fn format_simple_tray_notification(unread_total: usize) -> String {
    let count = unread_total.max(1);
    format!("Có {count} tin nhắn mới")
}

/// Compute the `(title, body)` pair for a Windows tray balloon respecting
/// `TrayBubbleMode` (`Off` / `Simple` / `Full`) and PIN/hidden masking.
pub fn format_windows_tray_notification(
    mode: TrayBubbleMode,
    mask_notifications: bool,
    unread_count: usize,
    latest_banner: Option<(&str, &str)>,
    fallback_body: &str,
) -> Option<(String, String)> {
    match mode {
        TrayBubbleMode::Off => None,
        TrayBubbleMode::Simple => Some((
            "ctdozlite".to_string(),
            format_simple_tray_notification(unread_count),
        )),
        TrayBubbleMode::Full => {
            if mask_notifications {
                Some((
                    "ctdozlite".to_string(),
                    tray_notification_body(true, fallback_body).to_string(),
                ))
            } else if let Some((title, body)) = latest_banner {
                let clean_title = if title.trim().is_empty() {
                    "ctdozlite"
                } else {
                    title.trim()
                };
                let clean_body = if body.trim().is_empty() {
                    fallback_body
                } else {
                    body.trim()
                };
                Some((clean_title.to_string(), clean_body.to_string()))
            } else {
                Some(("ctdozlite".to_string(), fallback_body.to_string()))
            }
        }
    }
}

fn default_theme_plugin_id() -> String {
    crate::theme_plugin::DEFAULT_THEME_ID.to_string()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct AppSettings {
    show_all_contacts: bool,
    language: String,
    autostart_on_boot: bool,
    close_to_tray: bool,
    remember_login: bool,
    download_dir: String,
    #[serde(default)]
    pub(crate) storage_root: String,
    /// Mã ngôn ngữ đích cho dịch tin nhắn (vi/en/zh/ja/ko...). Mặc định vi.
    translate_target: String,
    show_birthday: String,
    show_online_status: bool,
    show_seen_status: bool,
    allow_message_from: String,
    block_typing: bool,
    block_delivered: bool,
    block_seen: bool,
    allow_call_from: String,
    allow_search_by_phone: bool,
    friend_src_qr: bool,
    friend_src_group: bool,
    friend_src_card: bool,
    pub(crate) theme_mode: String, // "light" | "dark" | "system"
    #[serde(default = "default_theme_plugin_id")]
    pub(crate) active_theme_id: String,
    #[serde(default = "settings_default_true")]
    pub(crate) theme_effects_enabled: bool,
    pub(crate) use_avatar_as_wallpaper: bool,
    pub(crate) font_family: String,
    pub(crate) font_scale: f32,
    #[serde(default = "default_scroll_speed")]
    pub(crate) scroll_speed: f32,
    #[serde(default = "settings_default_true")]
    pub(crate) animations_enabled: bool,
    #[serde(default = "settings_default_animation_speed")]
    pub(crate) animation_speed: f32,
    pub(crate) custom_primary_color: Option<String>,
    pub(crate) custom_accent_color: Option<String>,
    pub(crate) custom_bubble_out_bg: Option<String>,
    pub(crate) custom_bubble_in_bg: Option<String>,
    enable_notifications: bool,
    play_notification_sound: bool,
    #[serde(default = "settings_default_true")]
    pub(crate) use_windows_native_toast: bool,
    #[serde(default)]
    pub(crate) tray_bubble_mode: TrayBubbleMode,
    quick_messages_enabled: bool,
    quick_reply_enabled: bool,
    quick_reply_items: Vec<String>,
    #[serde(skip)]
    quick_reply_draft: String,
    hidden_chat_pin_enabled: bool,
    #[serde(default)]
    pub(super) hidden_chat_pin_salt: String,
    #[serde(default)]
    pub(super) hidden_chat_pin_hash: String,
    split_priority_inbox: bool,
    #[serde(default)]
    split_priority_inbox_by_uin: HashMap<String, bool>,
    excel_paste_mode: String, // "image" | "text" | "ask"
    #[serde(default = "settings_default_true")]
    render_markdown: bool,
    #[serde(default = "settings_default_true")]
    zalo_single_star_bold: bool,
    double_click_to_reply: bool,
    show_typing_indicator: bool,
    send_message_key: String, // "enter" | "cmd_enter"
    #[serde(default = "settings_default_true")]
    pub(crate) screenshot_hotkey_enabled: bool,
    suggest_stickers_while_typing: bool,
    suggest_mentions: bool,
    enable_gif_search: bool,
    enable_sticker_keyword_search: bool,
    selected_mic_device: String,
    selected_camera_device: String,
    mic_gain_percent: u32,
    // 8. Quản lý hội thoại (Context menu: Ghim, Phân loại, Tắt thông báo, Ẩn)
    pinned_threads: Vec<String>,
    muted_threads: HashMap<String, i64>,
    hidden_threads: HashSet<String>,
    /// Nhãn phân loại thread (WaveA3 gán tay chuột phải). Sibling đang dùng nhưng thiếu khai báo.
    #[serde(default)]
    thread_labels: HashMap<String, String>,
    #[serde(default)]
    chat_folders: Vec<ChatFolder>,
    /// Folder đang active ("" = Tất cả). Lưu cùng settings.
    #[serde(default)]
    active_chat_folder: String,
    #[serde(default)]
    pinned_threads_by_uin: HashMap<String, Vec<String>>,
    #[serde(default)]
    muted_threads_by_uin: HashMap<String, HashMap<String, i64>>,
    #[serde(default)]
    hidden_threads_by_uin: HashMap<String, HashSet<String>>,
    #[serde(default)]
    thread_labels_by_uin: HashMap<String, HashMap<String, String>>,
    #[serde(default)]
    chat_folders_by_uin: HashMap<String, Vec<ChatFolder>>,
    #[serde(default)]
    active_chat_folder_by_uin: HashMap<String, String>,
    auto_check_updates: bool,
    #[serde(default)]
    receive_beta_updates: bool,
    skipped_update_version: String,
    proxy_url: String,
    multi_profile_name: String,
    /// LLM endpoint (OpenAI-compatible). Trống = resolve từ opencode.json / Ollama local.
    #[serde(default)]
    llm_base_url: String,
    #[serde(default)]
    llm_api_key: String,
    #[serde(default)]
    llm_model: String,
    #[serde(default)]
    pub(crate) print_options: crate::image_print::PrintOptions,
    info_drawer_open: bool,
    #[serde(skip)]
    preferences_owner_uin: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_dl = std::env::var("USERPROFILE")
            .ok()
            .map(|p| format!(r"{p}\Downloads\Zalo Received Files"))
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| format!("{h}/Downloads/Zalo Received Files"))
            })
            .unwrap_or_else(|| "Downloads/Zalo Received Files".into());
        Self {
            show_all_contacts: false,
            language: "Tiếng Việt".into(),
            autostart_on_boot: true,
            close_to_tray: true,
            remember_login: true,
            download_dir: default_dl,
            storage_root: String::new(),
            translate_target: "vi".into(),
            show_birthday: "Không hiện".into(),
            show_online_status: true,
            show_seen_status: true,
            block_typing: false,
            block_delivered: false,
            block_seen: false,
            allow_message_from: "Tất cả mọi người".into(),
            allow_call_from: "Bạn bè và người lạ từng liên hệ".into(),
            allow_search_by_phone: true,
            friend_src_qr: true,
            friend_src_group: true,
            friend_src_card: true,
            theme_mode: "dark".into(),
            active_theme_id: default_theme_plugin_id(),
            theme_effects_enabled: true,
            use_avatar_as_wallpaper: false,
            font_family: "default".into(),
            font_scale: 1.0,
            scroll_speed: default_scroll_speed(),
            animations_enabled: true,
            animation_speed: 1.0,
            custom_primary_color: None,
            custom_accent_color: None,
            custom_bubble_out_bg: None,
            custom_bubble_in_bg: None,
            enable_notifications: true,
            play_notification_sound: true,
            use_windows_native_toast: true,
            tray_bubble_mode: TrayBubbleMode::Full,
            quick_messages_enabled: true,
            quick_reply_enabled: true,
            quick_reply_items: default_quick_reply_items(),
            quick_reply_draft: String::new(),
            hidden_chat_pin_enabled: false,
            hidden_chat_pin_salt: String::new(),
            hidden_chat_pin_hash: String::new(),
            split_priority_inbox: false,
            split_priority_inbox_by_uin: HashMap::new(),
            excel_paste_mode: "ask".into(),
            render_markdown: true,
            zalo_single_star_bold: true,
            double_click_to_reply: true,
            show_typing_indicator: true,
            send_message_key: "enter".into(),
            screenshot_hotkey_enabled: true,
            suggest_stickers_while_typing: true,
            suggest_mentions: true,
            enable_gif_search: true,
            enable_sticker_keyword_search: true,
            selected_mic_device: String::new(),
            selected_camera_device: String::new(),
            mic_gain_percent: 100,
            pinned_threads: Vec::new(),
            muted_threads: HashMap::new(),
            hidden_threads: HashSet::new(),
            thread_labels: HashMap::new(),
            chat_folders: Vec::new(),
            active_chat_folder: String::new(),
            pinned_threads_by_uin: HashMap::new(),
            muted_threads_by_uin: HashMap::new(),
            hidden_threads_by_uin: HashMap::new(),
            thread_labels_by_uin: HashMap::new(),
            chat_folders_by_uin: HashMap::new(),
            active_chat_folder_by_uin: HashMap::new(),
            auto_check_updates: true,
            receive_beta_updates: false,
            skipped_update_version: String::new(),
            proxy_url: String::new(),
            multi_profile_name: "acc2".into(),
            llm_base_url: String::new(),
            llm_api_key: String::new(),
            llm_model: String::new(),
            print_options: crate::image_print::PrintOptions::default(),
            info_drawer_open: false,
            preferences_owner_uin: String::new(),
        }
    }
}

impl AppSettings {
    pub(crate) fn normalized_font_scale(&self) -> f32 {
        if self.font_scale.is_nan() || self.font_scale.is_infinite() || self.font_scale <= 0.0 {
            1.0
        } else {
            self.font_scale.clamp(0.5, 3.0)
        }
    }

    pub(crate) fn normalized_animation_speed(&self) -> f32 {
        if !self.animation_speed.is_finite() || self.animation_speed <= 0.0 {
            1.0
        } else {
            self.animation_speed.clamp(0.5, 2.0)
        }
    }

    pub(crate) fn normalized_scroll_speed(&self) -> f32 {
        if !self.scroll_speed.is_finite() || self.scroll_speed <= 0.0 {
            default_scroll_speed()
        } else {
            self.scroll_speed.clamp(0.5, 4.0)
        }
    }

    pub(super) fn has_hidden_chat_pin(&self) -> bool {
        crate::app_lock::hidden_chat_requires_pin(
            self.hidden_chat_pin_enabled,
            &self.hidden_chat_pin_salt,
            &self.hidden_chat_pin_hash,
        )
    }

    pub(crate) fn normalize_muted_threads_at(&mut self, now_unix: i64) {
        crate::unread::normalize_muted_threads(&mut self.muted_threads, now_unix);
    }

    fn load() -> Self {
        let mut settings = std::fs::read_to_string("app_settings.json")
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default();
        settings.language = UiLang::from_setting(&settings.language)
            .canonical_setting()
            .to_owned();
        settings.pinned_threads =
            crate::chat::sanitize_pinned_thread_ids(&settings.pinned_threads);
        settings.normalize_muted_threads_at(crate::login::unix_now() as i64);
        crate::storage_manager::set_storage_root(&settings.storage_root);
        settings
    }
    fn read_receive_beta_from_disk() -> bool {
        std::fs::read_to_string("app_settings.json")
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v.get("receive_beta_updates").and_then(|b| b.as_bool()))
            .unwrap_or(false)
    }


    pub(crate) fn save_account_preferences(&mut self, uin: &str) {
        if !crate::account_manager::is_safe_uin(uin) {
            return;
        }
        let uin_key = uin.to_owned();
        self.pinned_threads = crate::chat::sanitize_pinned_thread_ids(&self.pinned_threads);
        self.pinned_threads_by_uin
            .insert(uin_key.clone(), self.pinned_threads.clone());
        self.muted_threads_by_uin
            .insert(uin_key.clone(), self.muted_threads.clone());
        self.hidden_threads_by_uin
            .insert(uin_key.clone(), self.hidden_threads.clone());
        self.thread_labels_by_uin
            .insert(uin_key.clone(), self.thread_labels.clone());
        self.chat_folders_by_uin
            .insert(uin_key.clone(), self.chat_folders.clone());
        self.active_chat_folder_by_uin
            .insert(uin_key, self.active_chat_folder.clone());
    }

    pub(crate) fn switch_account_preferences(
        &mut self,
        prev_uin: Option<&str>,
        next_uin: &str,
        now_unix: i64,
    ) {
        if let Some(prev) = prev_uin.filter(|u| crate::account_manager::is_safe_uin(u) && *u != next_uin) {
            self.save_account_preferences(prev);
        }
        if crate::account_manager::is_safe_uin(next_uin) {
            let has_saved = self.pinned_threads_by_uin.contains_key(next_uin)
                || self.muted_threads_by_uin.contains_key(next_uin)
                || self.hidden_threads_by_uin.contains_key(next_uin)
                || self.thread_labels_by_uin.contains_key(next_uin)
                || self.chat_folders_by_uin.contains_key(next_uin)
                || self.active_chat_folder_by_uin.contains_key(next_uin);
            let all_maps_empty = self.pinned_threads_by_uin.is_empty()
                && self.muted_threads_by_uin.is_empty()
                && self.hidden_threads_by_uin.is_empty()
                && self.thread_labels_by_uin.is_empty()
                && self.chat_folders_by_uin.is_empty()
                && self.active_chat_folder_by_uin.is_empty();
            if has_saved {
                self.pinned_threads = self
                    .pinned_threads_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
                self.muted_threads = self
                    .muted_threads_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
                self.hidden_threads = self
                    .hidden_threads_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
                self.thread_labels = self
                    .thread_labels_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
                self.chat_folders = self
                    .chat_folders_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
                self.active_chat_folder = self
                    .active_chat_folder_by_uin
                    .get(next_uin)
                    .cloned()
                    .unwrap_or_default();
            } else if prev_uin.is_none() && all_maps_empty {
                self.save_account_preferences(next_uin);
            } else {
                self.pinned_threads.clear();
                self.muted_threads.clear();
                self.hidden_threads.clear();
                self.thread_labels.clear();
                self.chat_folders.clear();
                self.active_chat_folder.clear();
                self.save_account_preferences(next_uin);
            }
        } else {
            self.pinned_threads.clear();
            self.muted_threads.clear();
            self.hidden_threads.clear();
            self.thread_labels.clear();
            self.chat_folders.clear();
            self.active_chat_folder.clear();
        }
        self.pinned_threads = crate::chat::sanitize_pinned_thread_ids(&self.pinned_threads);
        self.normalize_muted_threads_at(now_unix);
        self.preferences_owner_uin = if crate::account_manager::is_safe_uin(next_uin) {
            next_uin.to_owned()
        } else {
            String::new()
        };
    }

    fn serialized_for_save(&self) -> serde_json::Result<String> {
        let mut to_save = self.clone();
        if crate::account_manager::is_safe_uin(&self.preferences_owner_uin) {
            to_save.save_account_preferences(&self.preferences_owner_uin);
        }
        serde_json::to_string_pretty(&to_save)
    }

    fn save(&self) {
        if let Ok(json) = self.serialized_for_save() {
            #[cfg(windows)]
            worker::save_app_settings(json);
            #[cfg(not(windows))]
            let _ = std::fs::write("app_settings.json", json);
        }
    }
}

/// Apply an account preference switch on serialized `AppSettings` JSON and return the updated JSON.
pub fn switch_account_settings_json(
    settings_json: &str,
    prev_uin: Option<&str>,
    next_uin: &str,
    now_unix: i64,
) -> serde_json::Result<String> {
    let mut settings: AppSettings = serde_json::from_str(settings_json)?;
    settings.switch_account_preferences(prev_uin, next_uin, now_unix);
    settings.serialized_for_save()
}

/// Round-trips serialized `AppSettings` JSON and returns the resolved [`UiLang`] plus canonical label.
pub fn roundtrip_settings_language_json(settings_json: &str) -> serde_json::Result<(UiLang, String)> {
    let mut settings: AppSettings = serde_json::from_str(settings_json)?;
    let lang = UiLang::from_setting(&settings.language);
    settings.language = lang.canonical_setting().to_owned();
    let encoded = serde_json::to_string(&settings)?;
    let reloaded: AppSettings = serde_json::from_str(&encoded)?;
    Ok((UiLang::from_setting(&reloaded.language), reloaded.language))
}

/// A loaded-message jump stays bound to its conversation and exact reference.
struct QuoteJump {
    thread_id: String,
    reference: String,
    highlight_until: std::time::Instant,
    scroll_pending: bool,
}

impl QuoteJump {
    pub(super) fn new(thread_id: String, reference: String, duration: Duration) -> Self {
        Self {
            thread_id,
            reference,
            highlight_until: std::time::Instant::now() + duration,
            scroll_pending: true,
        }
    }

    fn target_index(&self, thread_id: &str, messages: &[ChatMessage]) -> Option<usize> {
        if self.thread_id != thread_id || std::time::Instant::now() >= self.highlight_until {
            return None;
        }
        crate::message_navigation::unique_reference_index(messages, &self.reference)
    }
}

/// Bubbles rendered per step in the chat view; "Tải thêm tin nhắn cũ" adds another step.
const CHAT_RENDER_STEP: usize = 150;

/// An attachment download the GUI shows a progress notice for.
pub(crate) struct ActiveDownload {
    pub(crate) origin: crate::download::DownloadOrigin,
    pub(crate) file_name: String,
    pub(crate) received: u64,
    pub(crate) total: Option<u64>,
}

/// Worker → GUI channel that wakes the UI on every send. The GUI no longer repaints on a
/// 1.2 s timer, so an event sent without a repaint would sit unseen until the next mouse move.
#[derive(Clone)]
pub struct GuiTx {
    tx: Sender<GuiEvent>,
    ctx: egui::Context,
    video_frames: std::sync::Arc<VideoFrameMailbox>,
}

/// Bounded latest-frame storage shared by video producers and the GUI.
#[derive(Default)]
pub struct VideoFrameMailbox {
    state: std::sync::Mutex<VideoFrameState>,
}

#[derive(Default)]
struct VideoFrameState {
    generation: u64,
    active: bool,
    notification_pending: bool,
    clear_textures: bool,
    frames: HashMap<String, egui::ColorImage>,
    removed: HashSet<String>,
}

fn is_call_video_key(key: &str) -> bool {
    matches!(
        key,
        "call_local_video"
            | "call_remote_video"
            | "call_remote_video_1"
            | "call_remote_video_2"
            | "call_remote_video_3"
            | "call_remote_video_4"
            | "call_remote_video_5"
    )
}

impl GuiTx {
    pub fn new(tx: Sender<GuiEvent>, ctx: egui::Context) -> Self {
        Self {
            tx,
            ctx,
            video_frames: Default::default(),
        }
    }

    /// Starts a new call's frame lifetime.
    pub(crate) fn begin_video_generation(&self) -> u64 {
        let mut state = self
            .video_frames
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        state.generation = state.generation.wrapping_add(1).max(1);
        state.active = true;
        state.frames.clear();
        state.removed.clear();
        state.clear_textures = true;
        let generation = state.generation;
        self.notify_video_frames(&mut state);
        generation
    }

    /// Replaces the latest frame for an active call.
    pub(crate) fn send_video_frame(
        &self,
        generation: u64,
        key: &str,
        image: egui::ColorImage,
    ) -> bool {
        if !is_call_video_key(key) {
            return false;
        }
        let mut state = self
            .video_frames
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !state.active || generation != state.generation {
            return false;
        }
        state.removed.remove(key);
        state.frames.insert(key.to_owned(), image);
        self.notify_video_frames(&mut state)
    }

    /// Removes an active call's video texture.
    pub(crate) fn clear_video_frame(&self, generation: u64, key: &str) -> bool {
        if !is_call_video_key(key) {
            return false;
        }
        let mut state = self
            .video_frames
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !state.active || generation != state.generation {
            return false;
        }
        state.frames.remove(key);
        state.removed.insert(key.to_owned());
        self.notify_video_frames(&mut state)
    }

    /// Ends a call's frame lifetime without affecting a newer call.
    pub(crate) fn end_video_generation(&self, generation: u64) {
        let mut state = self
            .video_frames
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !state.active || generation != state.generation {
            return;
        }
        state.active = false;
        state.frames.clear();
        state.removed.clear();
        state.clear_textures = true;
        self.notify_video_frames(&mut state);
    }

    fn notify_video_frames(&self, state: &mut VideoFrameState) -> bool {
        if state.notification_pending {
            return true;
        }
        if self
            .tx
            .send(GuiEvent::VideoFramesReady(self.video_frames.clone()))
            .is_err()
        {
            state.frames.clear();
            state.removed.clear();
            return false;
        }
        state.notification_pending = true;
        self.ctx.request_repaint();
        true
    }

    /// Same contract as `Sender::send` (callers already `let _ =` it), plus the wake-up.
    #[allow(clippy::result_large_err)]
    pub fn send(&self, ev: GuiEvent) -> Result<(), std::sync::mpsc::SendError<GuiEvent>> {
        let res = self.tx.send(ev);
        self.ctx.request_repaint();
        res
    }
}

/// Thread-safe bridge from the native camera supervisor to the GUI event queue.
pub(crate) struct GuiVideoSink {
    tx: std::sync::Mutex<GuiTx>,
}

impl GuiVideoSink {
    pub(crate) fn new(tx: GuiTx) -> Self {
        Self {
            tx: std::sync::Mutex::new(tx),
        }
    }

    fn with_tx<T>(&self, f: impl FnOnce(&GuiTx) -> T) -> T {
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        f(&tx)
    }
}

impl crate::native_video_session::VideoCallSink for GuiVideoSink {
    fn begin_generation(&self) -> u64 {
        self.with_tx(GuiTx::begin_video_generation)
    }

    fn end_generation(&self, generation: u64) {
        self.with_tx(|tx| tx.end_video_generation(generation));
    }

    fn send_frame(&self, generation: u64, key: &str, image: egui::ColorImage) -> bool {
        self.with_tx(|tx| tx.send_video_frame(generation, key, image))
    }

    fn clear_frame(&self, generation: u64, key: &str) -> bool {
        self.with_tx(|tx| tx.clear_video_frame(generation, key))
    }

    fn camera_failed(&self, generation: u64, error: String) {
        let _ = self.with_tx(|tx| {
            tx.send(GuiEvent::CallCameraFailed { generation, error })
        });
    }
}

#[derive(Clone)]
pub(crate) struct IncomingPopupState {
    pub(crate) thread_id: String,
    pub(crate) sender_name: String,
    pub(crate) preview_text: String,
    pub(crate) avatar_url: Option<String>,
    pub(crate) is_group: bool,
    pub(crate) unread_total: usize,
    pub(crate) created_at: std::time::Instant,
    pub(crate) reply_draft: String,
}

impl IncomingPopupState {
    pub(crate) fn new(
        thread_id: String,
        sender_name: String,
        preview_text: String,
        avatar_url: Option<String>,
        is_group: bool,
        unread_total: usize,
    ) -> Self {
        Self {
            thread_id,
            sender_name,
            preview_text,
            avatar_url,
            is_group,
            unread_total: unread_total.max(1),
            created_at: std::time::Instant::now(),
            reply_draft: String::new(),
        }
    }
}

/// Message search hits for the sidebar.
pub(crate) type MsgHits = Vec<SidebarSearchHit>;

/// Active passcode management workflow inside the Settings -> Security panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AppLockSettingsAction {
    #[default]
    Idle,
    Enabling,
    Changing,
    Disabling,
}

/// Ephemeral UI state for the passcode lock screen, activity tracking, and settings drafts.
pub(super) struct AppLockUiState {
    pub(super) unlock_input: String,
    pub(super) unlock_error: Option<String>,
    pub(super) focus_requested: bool,
    pub(super) confirm_forgot_open: bool,
    pub(super) corrupted_config: bool,
    pub(super) settings_action: AppLockSettingsAction,
    pub(super) draft_mode: crate::app_lock::PasscodeMode,
    pub(super) draft_current: String,
    pub(super) draft_new: String,
    pub(super) draft_confirm: String,
    pub(super) settings_error: Option<String>,
    pub(super) last_activity_ui_time: f64,
    pub(super) last_frame_wall_unix: i64,
    pub(super) last_frame_ui_time: f64,
}

impl Default for AppLockUiState {
    fn default() -> Self {
        Self {
            unlock_input: String::new(),
            unlock_error: None,
            focus_requested: false,
            confirm_forgot_open: false,
            corrupted_config: false,
            settings_action: AppLockSettingsAction::Idle,
            draft_mode: crate::app_lock::PasscodeMode::Pin4,
            draft_current: String::new(),
            draft_new: String::new(),
            draft_confirm: String::new(),
            settings_error: None,
            last_activity_ui_time: 0.0,
            last_frame_wall_unix: crate::login::unix_now(),
            last_frame_ui_time: 0.0,
        }
    }
}

impl AppLockUiState {
    /// Reset Settings -> Privacy passcode form drafts and inline validation error.
    pub(super) fn reset_settings_drafts(&mut self) {
        self.settings_action = AppLockSettingsAction::Idle;
        self.draft_current.clear();
        self.draft_new.clear();
        self.draft_confirm.clear();
        self.settings_error = None;
    }

    /// Scrub ephemeral unlock inputs, forgot-passcode confirmation, and plaintext settings drafts on lock.
    pub(super) fn clear_sensitive_on_lock(&mut self) {
        self.unlock_input.clear();
        self.unlock_error = None;
        self.confirm_forgot_open = false;
        self.focus_requested = true;
        self.reset_settings_drafts();
    }
}

/// Compute effective window focus, always treating a locked window as unfocused.
fn combine_effective_focus(os_focused: bool, app_locked: bool) -> bool {
    os_focused && !app_locked
}

/// Decide whether a lock trigger may lock the app given persisted config, lock state, and credentials.
fn should_trigger_lock_with_creds(
    cfg: &crate::app_lock::AppLockConfig,
    app_locked: bool,
    has_creds: bool,
) -> bool {
    !app_locked && cfg.enabled && has_creds
}

/// Refresh `last_activity_ui_time` when user input is observed in the current frame.
fn record_activity_if_input(last_activity_ui_time: &mut f64, now_ui: f64, has_user_input: bool) {
    if has_user_input {
        *last_activity_ui_time = now_ui;
    }
}

/// Format sender title and truncated 96-char preview for an incoming chat alert.
fn format_incoming_notification_text(
    thread_name: &str,
    is_group: bool,
    sender_raw: &str,
    text_raw: &str,
) -> (String, String) {
    let sender_label = if is_group && !sender_raw.is_empty() {
        format!("{sender_raw} · {thread_name}")
    } else {
        thread_name.to_string()
    };
    let preview_raw = text_raw.trim();
    let preview_short = if preview_raw.chars().count() > 96 {
        let s: String = preview_raw.chars().take(96).collect();
        format!("{s}…")
    } else if preview_raw.is_empty() {
        "[ Đính kèm / Nhãn dán ]".to_string()
    } else {
        preview_raw.to_string()
    };
    (sender_label, preview_short)
}

/// Apply lock-screen notification masking to `(title, body, avatar_url)` when active.
fn mask_chat_notification_payload(
    should_mask: bool,
    title: &str,
    body: &str,
    avt_url: Option<String>,
    unread_count: usize,
) -> (String, String, Option<String>) {
    let (masked_title, masked_body) = crate::app_lock::mask_notification_content(
        should_mask,
        should_mask,
        title,
        body,
        unread_count,
    );
    let masked_avt = if should_mask { None } else { avt_url };
    (masked_title, masked_body, masked_avt)
}

/// Format `status_msg` for an incoming VoIP call, hiding caller identity while locked.
fn incoming_call_status_text(app_locked: bool, resolved_name: &str, is_video: bool) -> String {
    if app_locked {
        "📲 Cuộc gọi đến — mở khoá để xem & trả lời".to_string()
    } else {
        format!(
            "📲 Cuộc gọi {} đến từ {resolved_name}…",
            if is_video { "video" } else { "thoại" }
        )
    }
}

/// Decide whether the signed-in display name may appear in the custom title bar.
fn title_bar_shows_user_name(
    compact_title_bar: bool,
    is_logged_in: bool,
    app_locked: bool,
    user_name: &str,
) -> bool {
    !compact_title_bar && is_logged_in && !app_locked && !user_name.is_empty()
}

/// Decide whether the "Xem lịch sử đã lưu" button may appear in the custom title bar.
fn title_bar_shows_saved_history_btn(
    app_locked: bool,
    is_logged_in: bool,
    has_threads: bool,
) -> bool {
    !app_locked && !is_logged_in && has_threads
}

/// Decide whether the update status pill may appear in the custom title bar.
fn title_bar_shows_update_pill(
    app_locked: bool,
    has_update: bool,
    compact_title_bar: bool,
) -> bool {
    !app_locked && has_update && !compact_title_bar
}

/// Decide whether the Quick-Lock button appears in the custom title bar.
fn title_bar_shows_lock_button(
    app_locked: bool,
    has_session_or_saved_creds: bool,
    _enabled: bool,
) -> bool {
    !app_locked && has_session_or_saved_creds
}

/// Return whether standard floating toast overlays may render (suppressed while locked).
pub(super) fn toast_overlay_allows_standard_toast(app_locked: bool) -> bool {
    !app_locked
}

/// Mask toast text and scrub file-reveal metadata while lock-screen notification hiding is active.
fn prepare_toast_payload(
    app_locked: bool,
    hide_notifications_when_locked: bool,
    raw: String,
    reveal_path: Option<String>,
) -> (String, Option<String>) {
    let masked = crate::app_lock::mask_toast_text(
        app_locked,
        hide_notifications_when_locked,
        "Thông báo mới",
        raw,
    );
    let safe_reveal = if app_locked && hide_notifications_when_locked {
        None
    } else {
        reveal_path
    };
    (masked, safe_reveal)
}

/// Return true only when an active call overlay represents a live call (not a closed error dialog).
fn is_live_active_call(call: Option<&ActiveCallOverlay>) -> bool {
    call.is_some_and(|c| c.error_reason.is_none())
}

/// Build OS reaction notification `(title, body, icon)` payloads, collapsing into one masked
/// banner when lock-screen notification hiding is active. Icon is a cached avatar path when
/// present and unmasked.
#[cfg(any(not(target_os = "windows"), test))]
fn reaction_os_notify_payloads(
    mask_notifications: bool,
    masked_reactions: &[(String, String, Option<String>, bool, String)],
) -> Vec<(String, String, Option<String>)> {
    if masked_reactions.is_empty() {
        return Vec::new();
    }
    if mask_notifications {
        let (title, body) = crate::app_lock::mask_notification_content(
            true,
            true,
            "",
            "",
            masked_reactions.len(),
        );
        vec![(title, body, None)]
    } else {
        masked_reactions
            .iter()
            .map(|(_, title, avt, _, body)| {
                (
                    title.clone(),
                    body.clone(),
                    cached_avatar_notify_icon(avt.as_deref()),
                )
            })
            .collect()
    }
}

/// Right-side top-edge width reserved for title-bar control buttons in frameless resize hit-testing.
fn title_bar_controls_reserve_width(shows_lock_btn: bool) -> f32 {
    if shows_lock_btn {
        216.0
    } else {
        180.0
    }
}

#[derive(Clone, Debug)]
pub(super) struct MentionProfileSheet {
    pub uid: String,
    pub name: String,
    pub avatar: Option<String>,
    pub role_label: String,
    pub role_kind: String,
    pub thread_id: String,
    pub is_group_context: bool,
}

/// Optimistic 5-second undo window for delete-for-me and recall-for-everyone actions.
pub(super) struct PendingMessageAction {
    pub is_recall: bool,
    pub thread_id: String,
    pub is_group: bool,
    pub msg: crate::chat::ChatMessage,
    pub original_index: usize,
    pub original_preview: String,
    pub expires_at_ui_time: f64,
}

/// Pending confirmation payload before unpinning a message in a 1-1 or group chat (#434).
pub(super) struct PendingUnpinAction {
    pub thread_id: String,
    pub is_group: bool,
    pub msg: crate::chat::ChatMessage,
    pub topic_id: String,
    pub preview: String,
}

pub struct ZaloGuiApp {
    runtime_mode: crate::citilap_bridge::DeskRuntimeMode,
    citilap_desk: citilap_desk::CitiLapDeskState,
    last_native_zalo_sync_sig: Option<u64>,
    dark_mode: bool,
    theme_dirty: bool,
    cached_palette: ThemePalette,
    theme_registry: crate::theme_plugin::ThemeRegistry,
    extension_state: crate::extension_manifest::ExtensionStateStore,
    extension_registry: crate::extension_manifest::ExtensionRegistry,
    extension_host: Option<crate::extension_host::ExtensionHostManager>,
    extension_events_rx: Receiver<crate::extension_host::HostInboundEvent>,
    extension_statuses: HashMap<String, crate::extension_host::ExtensionRuntimeStatus>,
    extension_ui_trees: HashMap<(String, String), crate::extension_host::UiNode>,
    extension_fields: HashMap<String, HashMap<String, String>>,
    extension_tab_badges: HashMap<(String, String), u32>,
    extension_active_tab: Option<(String, String)>,
    extension_consent_pending: Option<String>,
    extension_store_index: Option<crate::extension_store::StoreIndex>,
    extension_store_loading: bool,
    extension_store_tx: Sender<Result<crate::extension_store::StoreIndex, String>>,
    extension_store_rx: Receiver<Result<crate::extension_store::StoreIndex, String>>,
    extension_install_tx: Sender<Result<String, String>>,
    extension_install_rx: Receiver<Result<String, String>>,

    is_logged_in: bool,
    user_name: String,
    user_uin: String,
    active_account_epoch: u64,
    local_wipe_gen: u64,
    settings_pick_in_flight: bool,
    account_switch_in_flight: bool,
    user_avatar: Option<String>,
    /// UIN tài khoản đang dùng trước khi bấm "Thêm tài khoản mới" (#103):
    /// login screen hiện nút quay lại, Hủy → SwitchAccount về uin này.
    pub(crate) pending_add_account_uin: Option<String>,
    /// New incoming messages per inactive account, shown as badges in the account menu.
    pub(crate) background_unread: HashMap<String, usize>,
    /// Saved accounts listed in the account menu; refreshed when the menu opens so the
    /// directory scan stays off the per-frame path.
    pub(crate) account_menu_accounts: Vec<crate::account_manager::AccountProfile>,
    /// Cached flag indicating saved session credentials exist on disk, avoiding per-frame scans.
    has_saved_credentials_cached: bool,

    login_tab: LoginTab,
    phone_input: String,
    password_input: String,
    login_in_progress: bool,
    login_status_msg: String,
    /// Last classified password-login failure; its copy button shows only while
    /// `login_status_msg` still holds its message.
    login_failure: Option<crate::login_error::LoginFailure>,

    qr_texture: Option<TextureHandle>,
    qr_blurred_texture: Option<TextureHandle>,
    qr_state: QrVisualState,
    qr_scanned_name: String,
    qr_expires_at_ui_time: Option<f64>,
    qr_timeout_secs: u64,
    qr_status: String,

    threads: Vec<Thread>,
    friend_ids: HashSet<String>,
    send2me_id: String,
    /// Event ledger for reaction counts (see `reactions::ReactionInbox`).
    reaction_inbox: crate::reactions::ReactionInbox,
    selected_thread_index: usize,
    thread_filter: ThreadFilter,
    search_query: String,
    input_message: String,
    screenshot_overlay: Option<screenshot_overlay::ScreenshotOverlay>,
    screenshot_helper: Option<screenshot_helper::ScreenshotHelper>,
    screenshot_helper_busy: bool,
    screenshot_hotkey_error_shown: bool,
    status_msg: String,
    pub(crate) voice_recorder: Option<crate::audio::VoiceRecorder>,
    /// Thread that owns the in-progress voice note. Send uses this id, not the thread open later.
    voice_record_thread: Option<String>,
    voice_record_is_group: bool,
    /// Thread id to open after the user cancels the recording, or `None` while the prompt is closed.
    pending_voice_switch: Option<String>,
    pub(crate) voice_player: Option<crate::audio::VoicePlaybackHandle>,
    pub(crate) voice_loading_msg_id: Option<String>,

    replying_to: Option<ChatMessage>,
    forward_msg: Option<ChatMessage>,
    forward_filter: String,
    forward_tab: u8,
    forward_category: Option<String>,
    forward_selected_ids: Vec<String>,
    forward_note: String,
    mention_profile_sheet: Option<MentionProfileSheet>,
    /// (thread id, message id) whose reaction list is open.
    reactions_dialog: Option<(String, String)>,
    /// Selected reaction type tab in that dialog (None = all).
    reactions_tab: Option<i32>,
    filter_starred_only: bool,
    pub(crate) send_hd_original: bool,
    pub(crate) typing_map: HashMap<String, (String, std::time::Instant)>,
    active_call: Option<ActiveCallOverlay>,
    image_viewer: Option<ImageViewerModal>,
    image_print_modal: Option<ImagePrintModal>,
    next_print_request_id: u64,
    map_viewer: Option<MapViewerModal>,
    pub(crate) video_player: Option<VideoPlayerModal>,

    info_drawer_open: bool,
    sidebar_collapsed: bool,
    last_sidebar_rail: bool,
    /// Sidebar list cache (query, filter, len, fingerprint, selected, indices, at).
    /// Avoids re-filter+sort (~1300 threads) every repaint (#135).
    thread_list_cache: crate::gui::workspace::ThreadListCache,
    /// LLM connection test result (transient, not persisted).
    llm_test_result: Option<String>,
    llm_test_pending: bool,
    profile_menu_open: bool,
    account_profile_modal_open: bool,
    account_profile_loading: bool,
    sync_popover_open: bool,
    sync_btn_rect: Option<Rect>,
    /// "Xoá dữ liệu tin nhắn cục bộ" is pending confirmation (#21).
    wipe_confirm_open: bool,
    /// "Đăng xuất" is pending confirmation (#130).
    pub(crate) logout_confirm_open: bool,
    toast_notice: Option<(String, std::time::Instant)>,
    /// Saved file shown by the current toast's "Mở thư mục" button, if any.
    toast_reveal_path: Option<String>,
    /// Pending 5-second undoable delete/recall action.
    pending_message_action: Option<PendingMessageAction>,
    /// Rich corner notification popup for incoming messages
    incoming_popup: Option<IncomingPopupState>,
    phone_modal_open: bool,
    phone_modal_input: String,
    phone_lookup_loading: bool,
    phone_lookup_result: Option<crate::chat::PhoneLookupResult>,
    phone_lookup_error: Option<String>,
    in_chat_search_open: bool,
    in_chat_search_query: String,
    in_chat_search_focus_pending: bool,
    /// Picker chọn thời gian tin nhắn tự xoá ở thread header (local-only).
    vanish_picker_open: bool,
    // Sticker picker & image cache state
    sticker_picker_open: bool,
    sticker_tab: StickerTab,
    sticker_picker_expanded: bool,
    sticker_emoji_category: usize,
    sticker_dock_scroll_delta: f32,
    sticker_picker_last_rect: Option<Rect>,
    sticker_textures: HashMap<String, TextureHandle>,
    texture_lru: crate::media_resources::ResourceLru,
    last_frame_textures: HashSet<String>,
    loading_stickers: HashSet<String>,
    /// Tracks sticker/avatar/thumb URLs that failed to download: `(attempts, last_failed_at)`.
    failed_stickers: HashMap<String, (u8, std::time::Instant)>,
    map_textures: HashMap<String, TextureHandle>,
    loading_maps: HashSet<String>,
    failed_maps: HashMap<String, String>,
    /// Decoded non-call textures queued for bounded per-frame GPU upload.
    pending_texture_uploads: VecDeque<(String, PendingTextureUpload)>,
    emoji_textures: HashMap<String, TextureHandle>,
    app_logo_texture: Option<TextureHandle>,
    sticker_store_packs: Vec<crate::chat::StickerPackInfo>,
    sticker_store_loading: bool,
    sticker_store_attempted: bool,
    sticker_store_filter: String,
    sticker_pack_items: HashMap<u64, Vec<crate::chat::StickerItem>>,
    loading_sticker_packs: HashSet<u64>,
    failed_sticker_packs: HashSet<u64>,
    pinned_sticker_packs: Vec<(u64, String)>,
    sticker_search_query: String,
    gif_search_query: String,
    sticker_search_results: Vec<crate::chat::StickerItem>,
    sticker_search_loading: bool,
    last_sticker_search_dispatched: String,
    last_sticker_search_edit_at: std::time::Instant,
    sticker_suggest_keywords: HashSet<String>,
    composer_sticker_cache: HashMap<String, Vec<crate::chat::StickerItem>>,
    composer_sticker_loading: HashSet<String>,
    dismissed_sticker_suggest_for: String,
    last_composer_text: String,
    last_composer_edit_at: std::time::Instant,
    composer_sticker_selected: Option<usize>,
    composer_mention_selected: usize,
    composer_mention_follow_selection: bool,
    composer_mention_last_query: String,
    dismissed_mention_suggest_for: Option<String>,
    composer_emoji_selected: usize,
    composer_emoji_follow_selection: bool,
    composer_emoji_last_query: String,
    dismissed_emoji_suggest_for: String,
    composer_focus_pending: bool,
    /// Composer attachment queue (paste, drop, pickers, screenshots), capped at
    /// [`attachments::MAX_PENDING_ATTACHMENTS`].
    pending_attachments: Vec<attachments::PendingAttachment>,
    /// Attachment queues parked while another conversation is open, keyed by thread id.
    parked_attachments: HashMap<String, Vec<attachments::PendingAttachment>>,
    /// Old thread id to the id that replaced it, so a finish that started before the change still finds the chat.
    thread_id_renames: HashMap<String, String>,
    /// Thread that should receive a screenshot still being captured.
    screenshot_attach_thread: Option<String>,
    /// Bumped on lock, logout, and account changes so a capture that finishes later is dropped.
    screenshot_capture_gen: u64,
    /// Dual-format clipboard payload waiting for user choice when `excel_paste_mode == "ask"` (#401).
    pending_excel_paste: Option<PendingExcelPaste>,
    /// Confirmation modal state before unpinning a pinned message (#434).
    pending_unpin_confirm: Option<PendingUnpinAction>,
    unread_counts: HashMap<String, usize>,
    reaction_unread_counts: HashMap<String, usize>,
    /// Message IDs that have already triggered an unread bump/notification in this session (#146).
    notified_msg_ids: crate::mem_compact::BoundedIdSet,
    /// Last message ID (`gmi`) sent via `seenv2` per thread to avoid duplicate read-receipt calls.
    last_sent_seen: HashMap<String, String>,
    /// True only after the user explicitly interacts with the active chat while the window is foreground.
    user_engaged_active_thread: bool,
    /// Last foreground state reported to `zpw_ws` via `CMD_PING`/`SUB_KEEP_ACTIVE`.
    was_foreground_for_active_ping: bool,
    /// Unix timestamp (seconds) of the last `CMD_PING`/`SUB_KEEP_ACTIVE` foreground heartbeat.
    last_active_ping_unix: i64,
    /// `(uin, banner progress)`: persisted so replayed reactions do not re-banner.
    reaction_banner_mark: (String, crate::reactions::BannerMark),
    link_metadata_cache: HashMap<String, crate::chat::LinkMetadata>,
    loading_link_previews: HashSet<String>,
    /// Tin đang chờ dịch (translate_request_key) → disable menu Dịch.
    translate_pending: HashSet<String>,
    /// Generation mới nhất của mỗi request dịch → bỏ stale completion.
    translate_generation: HashMap<String, u64>,
    dismissed_link_preview_for: String,
    friend_status_map: HashMap<String, crate::chat::FriendshipStatus>,
    checking_friend_status: HashSet<String>,
    group_members_map: HashMap<String, Vec<crate::chat::SidebarMember>>,
    fetching_group_members: HashSet<String>,
    group_member_search: String,
    /// Group Workspace: ghi chú đang sửa theo thread (thread_id → text).
    group_note_drafts: HashMap<String, String>,
    /// Thread đã nạp ghi chú từ SQLite (tránh đọc lại mỗi frame).
    group_note_loaded: HashSet<String>,
    /// Lần sửa ghi chú cuối (thread_id → instant) để auto-save debounce ~1s.
    /// Giữ pending khi save fail → tick sau thử lại (không mất draft).
    group_note_edited_at: HashMap<String, std::time::Instant>,
    /// Mốc save fail gần nhất (thread_id → instant): debounce retry, tránh spam DB.
    group_note_save_retry_at: HashMap<String, std::time::Instant>,
    /// Trạng thái lưu ghi chú hiển thị dưới editor ("Đã lưu HH:MM" / "Đang lưu…").
    group_note_saved_label: HashMap<String, String>,
    /// Từ khóa mới đang nhập trong ô theo dõi (theo thread).
    group_watch_inputs: HashMap<String, String>,
    /// Cache keyword DB để render list (thread_id → keywords).
    group_watch_cache: HashMap<String, Vec<String>>,
    /// Stats nhóm đang hiển thị (thread_id → (fetched_at, stats)).
    group_stats_cache: HashMap<String, (std::time::Instant, crate::group_stats::GroupStats)>,
    /// Nhóm đang nạp note/watch async (tránh spawn trùng mỗi frame).
    group_note_loading: HashSet<String>,
    /// Nhóm nạp note/watch lỗi DB (thread_id → message): editor disable + nút thử lại.
    group_note_load_error: HashMap<String, String>,
    /// Nhóm đang tính stats async (tránh spawn trùng mỗi frame).
    group_stats_loading: HashSet<String>,
    /// Toast tóm tắt nhóm chờ hiển thị sau khi vẽ xong workspace (tránh borrow ui).
    group_summary_pending: Option<String>,
    /// Nhảy tới tin khớp chờ thực hiện sau khi vẽ xong workspace.
    group_jump_pending: Option<(String, String)>,
    /// Scripts per-thread: tab drawer (0 = list, 1 = editor), script đang sửa, draft code.
    script_tab: usize,
    script_list_cache: HashMap<String, Vec<crate::thread_script::ThreadScript>>,
    script_logs_cache: HashMap<String, Vec<crate::thread_script::ScriptLog>>,
    script_loading_threads: HashSet<String>,
    script_editing_id: Option<i64>,
    script_name_draft: String,
    script_trigger_draft: String,
    script_arg_draft: String,
    script_code_draft: String,
    script_output: String,
    /// Pending confirmation before permanently deleting a thread (`(idx, tid, name, is_group, last_msg_id)`).
    pending_delete_thread: Option<(usize, String, String, bool, String)>,
    /// Pending confirmation before leaving a group (`(idx, group_id, group_name)`).
    pub(crate) pending_leave_group: Option<(usize, String, String)>,
    /// Group poll cards (session-only), keyed by poll id.
    polls: HashMap<String, PollCardState>,
    /// Ordered poll ids loaded from `/api/board/list` per group thread id.
    group_polls_by_thread: HashMap<String, Vec<String>>,
    /// Unix timestamp (seconds) of the last group poll list refresh per thread id.
    group_polls_fetched_at: HashMap<String, i64>,
    /// Open poll detail & voters modal: `(thread_id, poll_id)`.
    poll_detail_modal: Option<(String, String)>,
    /// Open create-poll dialog state for the active group.
    create_poll_modal: Option<CreatePollModalState>,
    /// Server-side pinned board topics cached per thread id.
    board_pins_by_thread: HashMap<String, Vec<crate::chat::BoardTopic>>,
    /// Unix timestamp (seconds) of the last board pin refresh per thread id.
    board_pins_fetched_at: HashMap<String, i64>,
    /// Active composer text effect (`Aa` size / color / font style) for outgoing messages.
    composer_text_effect: crate::chat::TextEffect,
    /// Last non-empty char selection `(start, end)` in the composer `TextEdit` for per-range RTF buttons.
    composer_last_selection: Option<(usize, usize)>,
    /// Previous frame's `input_message` snapshot for tracking RTF span offsets on edits.
    composer_prev_text: String,
    /// Xem trước tài liệu (session-only): msg_id → text đã trích.
    doc_previews: crate::mem_compact::CompressedTextCache,
    memory_compact_ticks: u32,
    doc_preview_blobs: crate::mem_compact::BoundedCache<String, Vec<Box<[u8]>>>,
    doc_preview_thumbs: crate::mem_compact::BoundedCache<String, (TextureHandle, usize)>,
    doc_viewer_textures: Option<(String, Vec<TextureHandle>)>,
    /// msg_id đang tải xem trước (tránh gửi trùng mỗi frame).
    doc_preview_loading: HashSet<String>,
    /// Media URLs being saved to Downloads, so repeated clicks do not save duplicates.
    saving_media: HashSet<String>,
    /// Attachment downloads in flight, by worker id.
    active_downloads: std::collections::BTreeMap<u64, ActiveDownload>,
    /// msg_id xem trước lỗi (msg_id → message): hiện lỗi + cho thử lại.
    doc_preview_errors: HashMap<String, String>,
    /// Popup xem đầy đủ text tài liệu (msg_id, file_name, text).
    doc_viewer: Option<(String, String, String)>,
    /// Pending `(msg_id, file_name)` to open automatically in `doc_viewer` once `DocPreviewReady` arrives.
    doc_preview_auto_open: Option<(String, String)>,
    user_online_map: HashMap<String, (bool, String)>,
    allow_quit: bool,
    #[cfg(windows)]
    windows_tray: Option<windows_tray::Tray>,
    #[cfg(windows)]
    windows_quit_deadline: Option<std::time::Instant>,
    #[cfg(windows)]
    windows_quit_ready: bool,
    settings_modal_open: bool,
    backup_file: Option<std::path::PathBuf>,
    backup_key: zeroize::Zeroizing<String>,
    backup_operation: Option<std::sync::Arc<BackupOperation>>,
    backup_status: String,
    settings_tab: SettingsTab,
    storage_media_expanded: bool,
    notification_authorization: crate::native_notifications::AuthorizationState,
    settings: AppSettings,
    update_checking: bool,
    update_downloading: bool,
    update_progress: Option<(u64, u64)>,
    update_status: String,
    update_info: Option<UpdateCheckResult>,
    update_modal_open: bool,
    update_banner_dismissed: bool,
    last_notified_update_version: Option<String>,
    dev_mode: bool,
    dev_panel_open: bool,
    dev_tab: DevTab,
    selected_log: Option<LogEntry>,
    scanner_findings: Vec<ScanFinding>,
    feed_modal_open: bool,
    feed_modal_tab: FeedModalTab,
    feed_target_uid: String,
    feed_loading_profile: bool,
    feed_profile: Option<crate::feed::SocialUserProfile>,
    feed_profile_error: Option<String>,
    feed_loading_avatars: bool,
    feed_avatars: Vec<crate::feed::FeedMedia>,
    feed_avatars_error: Option<String>,
    feed_loading_timeline: bool,
    feed_items: Vec<crate::feed::FeedItem>,
    feed_friend_profiles: Vec<crate::feed::SocialUserProfile>,
    feed_search_query: String,
    feed_pkt_owner_id: String,
    feed_pkt_viewer_id: String,
    feed_pkt_tab: u32,
    feed_pkt_page: u32,
    feed_pkt_count: u32,
    contacts_view_open: bool,
    contacts_sub_tab: ContactsSubTab,
    contacts_search_query: String,
    schedule_modal_open: bool,
    schedule_custom_input: String,
    schedule_draft_text: String,
    schedule_draft_seeded: bool,
    schedule_editing_id: Option<i64>,
    scheduled_items: Vec<crate::scheduler::ScheduledMessage>,
    phone_sync_progress: f32,
    phone_sync_status: String,
    phone_sync_last_report: Option<crate::history_sync::PhoneSyncReport>,
    /// Hộp "Đã lưu" toàn cục (WaveA2): modal + cache + draft ghi chú/hạn.
    pub(crate) saved_modal_open: bool,
    pub(crate) saved_items: Vec<crate::store::SavedItem>,
    pub(crate) saved_note_drafts: std::collections::HashMap<String, String>,
    pub(crate) saved_due_drafts: std::collections::HashMap<String, String>,
    /// Nháp composer theo hội thoại (WaveA1): thread_id → text. Persist SQLite bảng `drafts`.
    draft_map: HashMap<String, String>,
    /// reply_to đang treo theo hội thoại (WaveA1): thread_id → msg_id được trả lời.
    draft_reply_map: HashMap<String, String>,
    /// Quoted message kept with the draft so compaction cannot drop the reply banner.
    draft_reply_msgs: HashMap<String, ChatMessage>,
    /// Selected `@mention` entries attached to the active composer text before send.
    pub(super) composer_mentions: Vec<crate::chat::ComposerMention>,
    /// Pending `@mention` entries saved per thread draft when switching conversations.
    draft_mentions_map: HashMap<String, Vec<crate::chat::ComposerMention>>,
    /// Thread đang có nháp (cache từ `list_draft_threads`, để vẽ badge "nháp") (WaveA1).
    draft_threads: HashSet<String>,
    /// Modal quản lý reminder + cache list (WaveA1).
    reminder_modal_open: bool,
    reminder_items: Vec<crate::store::ReminderItem>,
    /// Reminder tới giờ chờ click nhảy tới tin (toast click → QuoteJump) (WaveA1).
    reminder_due_pending: Vec<crate::store::ReminderItem>,
    /// Tin đang chọn nhắc (picker nhanh: thread_id, msg_id, preview) (WaveA1).
    remind_pick_msg: Option<(String, String, String)>,
    remind_custom_open: bool,
    remind_custom_input: String,
    remind_custom_error: Option<String>,
    /// Tin đang sửa (WaveA3): None = không sửa; Some = editor mở với text cũ.
    pub(crate) editing_message: Option<EditingMessage>,
    /// Lịch sử bản cũ đã nạp (msg_id → records) để vẽ modal (WaveA3).
    pub(crate) edit_history_cache: HashMap<String, Vec<crate::store::MessageEditRecord>>,
    /// Modal lịch sử sửa đang mở (msg_id, text hiện tại) (WaveA3).
    pub(crate) edit_history_open: Option<(String, String)>,
    /// Modal quản lý Chat Folders (WaveA3).
    pub(crate) folder_modal_open: bool,
    last_typing_sent_at: Option<(String, std::time::Instant)>,
    last_synced_icon_unread: Option<usize>,
    /// System-tray icon with an unread dot; `None` when the tray thread could not start.
    #[cfg(target_os = "linux")]
    tray: Option<tray::TrayHandle>,
    event_rx: Receiver<GuiEvent>,
    video_frames: std::sync::Arc<VideoFrameMailbox>,
    event_tx: Sender<GuiEvent>,
    egui_ctx: egui::Context,
    /// (thread id, number of newest bubbles rendered) — see `CHAT_RENDER_STEP`.
    chat_render_window: (String, usize),
    local_history_request: Option<LocalHistoryRequest>,
    local_history_sequence: u64,
    local_history_failed: bool,
    quote_jump: Option<QuoteJump>,
    /// Twemoji textures painted over emoji glyphs at the end of each frame.
    color_emoji: color_emoji::ColorEmoji,
    /// Input time of the last UI pass.
    ui_clock_secs: f64,
    hidden_pass_asked: bool,
    ime_active: bool,
    ime_preedit_active: bool,
    ime_just_committed: bool,
    ime_is_cjk: bool,
    history_reached_start: HashSet<String>,
    /// Threads whose initial auto-hydration completed successfully; prevents repeated SQLite/HTTP work on 1-1 DMs.
    hydrated_threads: HashSet<String>,
    /// Threads with an in-flight auto-hydration request awaiting worker completion.
    hydrating_threads: HashSet<String>,
    /// Threads whose vanish timer was explicitly disabled by the user in this session;
    /// prevents stale in-flight history snapshots from re-enabling the timer during merge.
    vanish_user_disabled: HashSet<String>,
    force_scroll_to_bottom: bool,
    #[cfg(target_os = "windows")]
    win_hwnd: usize,
    /// Persisted application lock configuration loaded from `app_lock.json`.
    pub(super) app_lock_config: crate::app_lock::AppLockConfig,
    /// Whether the lock screen gate currently hides workspace and login content.
    pub(super) app_locked: bool,
    /// Ephemeral UI state for passcode entry, activity tracking, and settings drafts.
    pub(super) app_lock_ui: AppLockUiState,
    pub(super) unlocked_hidden_threads: HashSet<String>,
    pub(super) hidden_pin_modal: Option<HiddenPinModalState>,
    pub(super) hidden_pin_search_cache: (String, bool),
    /// Per-account archived ("Khác") membership, version, and optimistic rollback baselines.
    pub(super) archived_state: crate::chat::ArchivedMembershipState,
    /// Monotonic local revision bumped on every archived-set mutation to bust sidebar cache.
    pub(super) archived_ui_rev: u64,
    /// Optimistic toggle state for `split_priority_inbox` with separate server-confirmed baseline.
    pub(super) split_priority_state: crate::chat::SplitPriorityOptimisticState,
}

#[derive(Clone, Debug)]
pub(super) enum HiddenPinAction {
    Setup,
    Change,
    Disable,
    ResetAll,
    UnlockThread {
        idx: usize,
        thread_id: String,
        is_group: bool,
    },
    UnhideThread {
        thread_id: String,
        is_group: bool,
    },
}

#[derive(Clone, Debug)]
pub(super) struct HiddenPinModalState {
    pub(super) action: HiddenPinAction,
    pub(super) current_pin: String,
    pub(super) new_pin: String,
    pub(super) confirm_pin: String,
    pub(super) error: Option<String>,
    pub(super) focus_pending: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum LoginTab {
    QrCode,
    Password,
}

#[derive(Debug, PartialEq, Eq)]
enum DevTab {
    Logs,
    Scanner,
    CryptoState,
}

/// Restore a draft reply from the in-memory window, or from the saved quote if compaction dropped it.
pub fn draft_reply_from_window(
    messages: &[ChatMessage],
    reply_id: &str,
    saved: Option<&ChatMessage>,
) -> Option<ChatMessage> {
    if reply_id.is_empty() {
        return None;
    }
    messages
        .iter()
        .find(|message| message.id == reply_id)
        .cloned()
        .or_else(|| saved.filter(|message| message.id == reply_id).cloned())
}

/// Match a saved quote the way delete and recall identify a message.
pub fn draft_reply_matches_id(message: &ChatMessage, msg_id: &str, ts: i64) -> bool {
    (!msg_id.is_empty()
        && (message.id == msg_id || message.storage_message_id() == msg_id))
        || (msg_id.is_empty() && message.ts == ts)
}

/// Match a saved quote the way an edit identifies the previous message.
pub fn draft_reply_matches_edit(message: &ChatMessage, old_msg_id: &str, new_ts: i64) -> bool {
    (!old_msg_id.is_empty() && message.id == old_msg_id)
        || (old_msg_id.is_empty() && message.ts == new_ts)
}

/// Apply the same in-place edit the thread window stores on the quoted message.
pub fn apply_draft_reply_edit(
    message: &mut ChatMessage,
    new_text: &str,
    new_msg_id: &str,
    new_ts: i64,
) {
    message.text = new_text.to_string();
    message.edited = true;
    message.id = new_msg_id.to_string();
    message.ts = new_ts;
}

/// True when the saved draft still equals the message that was just sent.
pub fn draft_still_matches_sent(
    draft_text: Option<&str>,
    reply_ref: Option<&str>,
    sent_text: &str,
    sent_reply_ref: Option<&str>,
) -> bool {
    draft_text.unwrap_or("") == sent_text
        && reply_ref.unwrap_or("") == sent_reply_ref.unwrap_or("")
}

/// Removes the targeted due reminder from `pending` only when the message is loaded and
/// reachable (`has_msg == true`). When `has_msg == false`, keeps the item so the user can
/// load older history and retry (#394).
pub fn apply_reminder_jump_outcome(
    pending: &mut Vec<crate::store::ReminderItem>,
    thread_id: &str,
    msg_id: &str,
    has_msg: bool,
) -> bool {
    if !has_msg {
        return false;
    }
    pending.retain(|r| !(r.thread_id == thread_id && r.msg_id == msg_id));
    true
}

/// What saving the composer in edit mode does with the message being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditSaveAction {
    /// Text is empty or still matches the original: leave edit mode, send and recall nothing.
    Unchanged,
    /// Recall the original and send the new text (`WorkerCmd::EditMessageCommit`).
    Commit,
    /// The edit was opened in another thread: send the text as a new message.
    SendNew,
}

/// Decides how a Save/Enter in edit mode is handled; `text` is the composer text.
pub fn edit_save_action(
    edit_thread_id: &str,
    old_text: &str,
    thread_id: &str,
    text: &str,
) -> EditSaveAction {
    let text = text.trim();
    if text.is_empty() {
        EditSaveAction::Unchanged
    } else if edit_thread_id != thread_id {
        EditSaveAction::SendNew
    } else if text == old_text.trim() {
        EditSaveAction::Unchanged
    } else {
        EditSaveAction::Commit
    }
}

/// Header label for one entry in the edit-history modal (`Bản N · HH:MM`).
pub fn edit_history_entry_label(index: usize, edited_at: i64) -> String {
    let when = crate::clock::message_time(crate::clock::normalize_ts_ms(edited_at));
    format!("Bản {} · {}", index + 1, when)
}

/// Timezone-explicit variant of [`edit_history_entry_label`] for deterministic tests.
pub fn edit_history_entry_label_in<T: chrono::TimeZone>(
    index: usize,
    edited_at: i64,
    timezone: &T,
) -> String
where
    T::Offset: std::fmt::Display,
{
    let when =
        crate::clock::message_time_in(crate::clock::normalize_ts_ms(edited_at), timezone);
    format!("Bản {} · {}", index + 1, when)
}

/// Migrate cached edit-history entries when an edit replaces `old_msg_id` with `new_msg_id`,
/// appending the replaced text under the active message id.
pub fn record_edit_history_cache_entry(
    cache: &mut HashMap<String, Vec<crate::store::MessageEditRecord>>,
    old_msg_id: &str,
    new_msg_id: &str,
    thread_id: &str,
    old_text: &str,
    edited_at: i64,
) {
    let target_id = if !new_msg_id.is_empty() {
        new_msg_id
    } else {
        old_msg_id
    };
    if target_id.is_empty() {
        return;
    }
    let mut entries = if !old_msg_id.is_empty() && old_msg_id != target_id {
        cache.remove(old_msg_id).unwrap_or_default()
    } else {
        Vec::new()
    };
    if let Some(existing) = cache.remove(target_id) {
        entries.extend(existing);
    }
    for entry in &mut entries {
        entry.msg_id = target_id.to_string();
    }
    let mut ts_ms = crate::clock::normalize_ts_ms(edited_at);
    let already_exact = entries.iter().any(|e| {
        e.old_text == old_text && crate::clock::normalize_ts_ms(e.edited_at) == ts_ms
    });
    if !already_exact {
        if let Some(prev_max) = entries
            .iter()
            .map(|e| crate::clock::normalize_ts_ms(e.edited_at))
            .max()
        {
            if ts_ms > 0 && ts_ms <= prev_max {
                ts_ms = prev_max.saturating_add(1);
            }
        }
        entries.push(crate::store::MessageEditRecord {
            msg_id: target_id.to_string(),
            thread_id: thread_id.to_string(),
            old_text: old_text.to_string(),
            edited_at: ts_ms,
        });
    }
    entries.sort_by_key(|e| crate::clock::normalize_ts_ms(e.edited_at));
    cache.insert(target_id.to_string(), entries);
}

/// True when a quote can no longer show the text it had when the reply was saved.
pub fn draft_reply_unavailable(message: &ChatMessage) -> bool {
    let text = message.text.trim();
    crate::chat::is_vanished_message(message)
        || text == "[Tin nhắn đã thu hồi]"
        || text.starts_with("[Đã thu hồi]")
        || text == "[Tin nhắn đã bị xóa]"
}

/// Move the open composer queue aside so another thread can be shown.
/// An empty queue drops any stale parked entry for `thread_id`.
pub fn park_thread_attachments<T>(
    parked: &mut HashMap<String, Vec<T>>,
    thread_id: &str,
    active: &mut Vec<T>,
) {
    if thread_id.is_empty() {
        active.clear();
        return;
    }
    if active.is_empty() {
        parked.remove(thread_id);
    } else {
        parked.insert(thread_id.to_string(), std::mem::take(active));
    }
}

/// Restore the queue parked for `thread_id`, or an empty queue when that thread has none.
pub fn restore_thread_attachments<T>(
    parked: &mut HashMap<String, Vec<T>>,
    thread_id: &str,
) -> Vec<T> {
    if thread_id.is_empty() {
        return Vec::new();
    }
    parked.remove(thread_id).unwrap_or_default()
}

/// True when a finished attachment batch belongs on the composer that is open now.
pub fn attachment_batch_targets_open_thread(origin_thread: &str, open_thread: &str) -> bool {
    !origin_thread.is_empty() && origin_thread == open_thread
}

/// Whether leaving the open thread is allowed while a voice note is being recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceThreadSwitch {
    /// No recording is bound to another thread.
    Proceed,
    /// Ask before leaving the thread that owns the recording.
    Confirm,
}

/// A recording stays on `recording_thread`. Switching to any other thread asks first.
pub fn voice_thread_switch(
    recording: bool,
    recording_thread: &str,
    target_thread: &str,
) -> VoiceThreadSwitch {
    if recording && !recording_thread.is_empty() && recording_thread != target_thread {
        VoiceThreadSwitch::Confirm
    } else {
        VoiceThreadSwitch::Proceed
    }
}

/// Recipient of a voice note: the thread captured when recording started, not the thread open at send.
pub fn voice_send_thread<'a>(recording_thread: Option<&'a str>, open_thread: &'a str) -> &'a str {
    match recording_thread {
        Some(thread) if !thread.is_empty() => thread,
        _ => open_thread,
    }
}

/// Every user-visible string in `threads` (names + message bodies), for font coverage checks.
fn thread_texts(threads: &[Thread]) -> impl Iterator<Item = &str> {
    threads.iter().flat_map(|t| {
        std::iter::once(t.name.as_str()).chain(t.messages.iter().map(|m| m.text.as_str()))
    })
}

/// True when a finished attachment or screenshot may still join a composer.
/// Logout, lock, an account switch, or a thread that is no longer known drops the batch.
pub fn attachment_batch_still_acceptable(
    logged_in: bool,
    app_locked: bool,
    account_switch_in_flight: bool,
    thread_id: &str,
    thread_known: bool,
) -> bool {
    logged_in && !app_locked && !account_switch_in_flight && !thread_id.is_empty() && thread_known
}

/// Screenshot destination remembered when the capture started.
/// `None` means the capture was invalidated and must not fall back to the open chat.
pub fn screenshot_attach_origin(remembered: Option<&str>) -> Option<&str> {
    remembered.filter(|thread_id| !thread_id.is_empty())
}

/// Keep the selected chat selected after another thread is removed.
/// If the selected chat itself was removed, keep the old index, clamped to the list.
pub fn selected_index_after_removal(
    thread_ids: &[String],
    selected_id: &str,
    previous_index: usize,
) -> usize {
    if !selected_id.is_empty() {
        if let Some(index) = thread_ids.iter().position(|thread_id| thread_id == selected_id) {
            return index;
        }
    }
    if thread_ids.is_empty() {
        0
    } else {
        previous_index.min(thread_ids.len() - 1)
    }
}

/// Follow a thread-id rename when the old id is no longer in the list.
/// An id that is still listed stays as it is, so a later chat cannot inherit the rename.
pub fn resolve_renamed_thread_id(
    thread_ids: &[String],
    renames: &HashMap<String, String>,
    thread_id: &str,
) -> String {
    if thread_id.is_empty() || thread_ids.iter().any(|known| known == thread_id) {
        return thread_id.to_string();
    }
    let mut current = thread_id.to_string();
    for _ in 0..8 {
        match renames.get(&current) {
            Some(next) if next != &current => current = next.clone(),
            _ => break,
        }
    }
    current
}

/// Move a parked attachment queue when a contact's thread id changes.
pub fn migrate_parked_thread_key<T>(
    parked: &mut HashMap<String, Vec<T>>,
    old_id: &str,
    new_id: &str,
) {
    if old_id.is_empty() || new_id.is_empty() || old_id == new_id {
        return;
    }
    let Some(mut queue) = parked.remove(old_id) else {
        return;
    };
    if queue.is_empty() {
        return;
    }
    parked.entry(new_id.to_string()).or_default().append(&mut queue);
}

/// Current index of the thread a voice-switch prompt named, if that thread is still listed.
pub fn voice_switch_index(thread_ids: &[String], pending_id: &str) -> Option<usize> {
    if pending_id.is_empty() {
        return None;
    }
    thread_ids
        .iter()
        .position(|thread_id| thread_id == pending_id)
}

impl ZaloGuiApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        session: Session,
        dev_mode: bool,
        initial_threads: Vec<Thread>,
    ) -> Self {
        Self::new_with_mode(
            cc,
            session,
            dev_mode,
            initial_threads,
            crate::citilap_bridge::DeskRuntimeMode::Host,
        )
    }

    pub fn new_with_mode(
        cc: &eframe::CreationContext<'_>,
        mut session: Session,
        dev_mode: bool,
        initial_threads: Vec<Thread>,
        runtime_mode: crate::citilap_bridge::DeskRuntimeMode,
    ) -> Self {
        let mut loaded_settings = AppSettings::load();
        setup_custom_fonts_with_choice(&cc.egui_ctx, &loaded_settings.font_family);
        let safe_scale = loaded_settings.normalized_font_scale();
        cc.egui_ctx.set_zoom_factor(safe_scale);
        if session.proxy_url.is_none() && !loaded_settings.proxy_url.trim().is_empty() {
            let _ = session.restore_proxy(&loaded_settings.proxy_url);
        } else if let Some(ref p) = session.proxy_url {
            if loaded_settings.proxy_url.trim().is_empty() {
                loaded_settings.proxy_url = p.clone();
            }
        }
        crate::media::set_selected_mic_device(&loaded_settings.selected_mic_device);
        crate::media::set_selected_camera_device(&loaded_settings.selected_camera_device);
        crate::media::set_mic_gain_percent(loaded_settings.mic_gain_percent);
        crate::session::set_privacy_blocker(
            loaded_settings.block_typing,
            loaded_settings.block_delivered,
            loaded_settings.block_seen,
        );
        let repaint_ctx = cc.egui_ctx.clone();
        crate::os_theme::set_change_callback(Box::new(move || repaint_ctx.request_repaint()));
        crate::os_theme::set_system_active(loaded_settings.theme_mode == "system");
        let dark_mode = resolve_dark_mode(&loaded_settings.theme_mode, &cc.egui_ctx);
        crate::data_dir::ensure_plugin_dirs();
        let plugin_theme_dir = crate::data_dir::plugin_theme_dir();
        let plugin_ext_dir = crate::data_dir::plugin_extension_dir();
        let theme_registry = crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
            &plugin_theme_dir,
            &plugin_ext_dir,
        ]);
        let mut extension_state =
            crate::extension_manifest::ExtensionStateStore::load(std::path::Path::new("extensions_state.json"));
        let extension_registry = crate::extension_manifest::ExtensionRegistry::discover(
            &plugin_ext_dir,
            &plugin_theme_dir,
            &mut extension_state,
        );
        let (ext_ev_tx, extension_events_rx) = channel();
        let extension_host = crate::extension_host::ExtensionHostManager::new(ext_ev_tx).ok();
        let (extension_store_tx, extension_store_rx) = channel();
        let (extension_install_tx, extension_install_rx) = channel();
        let active_manifest = theme_registry
            .find_or_default(&loaded_settings.active_theme_id)
            .map(|e| &e.manifest);
        let mut initial_palette = ThemePalette::load_for_plugin(dark_mode, active_manifest);
        initial_palette.apply_custom_colors(
            loaded_settings.custom_primary_color.as_deref(),
            loaded_settings.custom_accent_color.as_deref(),
            loaded_settings.custom_bubble_out_bg.as_deref(),
            loaded_settings.custom_bubble_in_bg.as_deref(),
        );
        initial_palette.apply_to_ctx_with_anim(
            &cc.egui_ctx,
            loaded_settings.animations_enabled,
            loaded_settings.normalized_animation_speed(),
        );

        let (tx, rx) = channel();
        let gui_tx = GuiTx::new(tx.clone(), cc.egui_ctx.clone());

        let is_client = runtime_mode.is_client();
        let is_logged_in = !is_client && session.login.is_some() && !session.is_expired_marked();
        let (user_name, user_uin, user_avatar) = if is_client {
            (String::new(), String::new(), None)
        } else {
            session
                .login
                .as_ref()
                .map(|l| {
                    (
                        l.display_name.clone(),
                        l.uin.clone(),
                        if l.avatar.is_empty() {
                            None
                        } else {
                            Some(l.avatar.clone())
                        },
                    )
                })
                .unwrap_or_default()
        };

        let active_account_epoch = if is_client {
            0
        } else {
            crate::account_manager::set_active_uin(&user_uin);
            crate::account_manager::account_epoch()
        };
        loaded_settings.split_priority_inbox = crate::chat::resolve_split_priority_inbox_for_uin(
            is_logged_in.then_some(user_uin.as_str()),
            &loaded_settings.split_priority_inbox_by_uin,
        );
        let now_ts = crate::login::unix_now() as i64;
        if !is_client {
            loaded_settings.switch_account_preferences(None, &user_uin, now_ts);
            set_backup_media_scope(&user_uin);
        }

        let mut send2me_id = String::new();
        let mut threads = initial_threads;
        if let Some(li) = session.login.as_ref() {
            send2me_id = li.send2me_id.clone();
            if !li.send2me_id.is_empty() {
                for t in threads.iter_mut() {
                    if !t.is_group && t.name.contains("Cloud của tôi") {
                        t.id = li.send2me_id.clone();
                    }
                }
            }
        }
        let friend_ids: HashSet<String> = threads
            .iter()
            .filter(|t| !t.is_group && t.presentation.is_friend == Some(true))
            .map(|t| t.id.clone())
            .collect();
        crate::unread::reconcile_muted_threads_with_threads(
            &mut loaded_settings.muted_threads,
            &threads,
            now_ts,
        );
        crate::chat::apply_pinned_threads(&mut threads, &loaded_settings.pinned_threads);
        for t in threads.iter_mut() {
            crate::unread::apply_muted_settings_to_thread(
                &loaded_settings.muted_threads,
                t,
                now_ts,
            );
        }
        crate::chat::deduplicate_threads(&mut threads, None);
        if let Ok(mut watch) = VANISH_THREADS.lock() {
            *watch = (
                user_uin.clone(),
                active_account_epoch,
                threads
                    .iter()
                    .filter(|t| t.vanish.as_ref().is_some_and(|v| v.enabled()))
                    .map(|t| t.id.clone())
                    .collect(),
            );
        }
        let selected_thread_index =
            startup_selected_thread_index(&threads, &loaded_settings.hidden_threads).unwrap_or(0);
        let startup_sched_db = if is_client {
            String::new()
        } else {
            crate::store::db_path_for_account(&user_uin)
        };
        let cfg_res = if is_client {
            Ok(None)
        } else {
            crate::app_lock::AppLockConfig::load_default()
        };
        let has_creds = if is_client {
            false
        } else {
            crate::account_manager::has_any_saved_credentials()
        };
        let (start_locked, corrupted) =
            crate::app_lock::should_lock_on_startup(&cfg_res, has_creds);
        let app_lock_config = cfg_res.ok().flatten().unwrap_or_default();
        worker::set_idle_lock_timeout_secs(if app_lock_config.enabled {
            app_lock_config.idle_timeout_secs
        } else {
            0
        });

        let app = Self {
            runtime_mode,
            citilap_desk: citilap_desk::CitiLapDeskState::new_with_mode(runtime_mode),
            last_native_zalo_sync_sig: None,
            dark_mode,
            theme_dirty: false,
            cached_palette: initial_palette,
            theme_registry,
            extension_state,
            extension_registry,
            extension_host,
            extension_events_rx,
            extension_statuses: HashMap::new(),
            extension_ui_trees: HashMap::new(),
            extension_fields: HashMap::new(),
            extension_tab_badges: HashMap::new(),
            extension_active_tab: None,
            extension_consent_pending: None,
            extension_store_index: None,
            extension_store_loading: false,
            extension_store_tx,
            extension_store_rx,
            extension_install_tx,
            extension_install_rx,
            is_logged_in,
            user_name,
            user_uin,
            active_account_epoch,
            local_wipe_gen: worker::storage_wipe_gen(),
            settings_pick_in_flight: false,
            account_switch_in_flight: false,
            user_avatar,
            pending_add_account_uin: None,
            background_unread: HashMap::new(),
            account_menu_accounts: Vec::new(),
            has_saved_credentials_cached: has_creds,
            login_tab: LoginTab::QrCode,
            phone_input: String::new(),
            password_input: String::new(),
            login_in_progress: false,
            login_status_msg: String::new(),
            login_failure: None,
            qr_texture: None,
            qr_blurred_texture: None,
            qr_state: QrVisualState::Loading,
            qr_scanned_name: String::new(),
            qr_expires_at_ui_time: None,
            qr_timeout_secs: 180,
            qr_status: "Đang tạo mã QR đăng nhập…".into(),
            threads,
            friend_ids,
            send2me_id,
            reaction_inbox: crate::reactions::ReactionInbox::default(),

            selected_thread_index,            thread_filter: ThreadFilter::All,
            search_query: String::new(),
            input_message: String::new(),
            screenshot_overlay: None,
            screenshot_helper: None,
            screenshot_helper_busy: false,
            screenshot_hotkey_error_shown: false,
            voice_recorder: None,
            voice_record_thread: None,
            voice_record_is_group: false,
            pending_voice_switch: None,
            voice_player: None,
            voice_loading_msg_id: None,
            replying_to: None,
            forward_msg: None,
            forward_filter: String::new(),
            forward_tab: 0,
            forward_category: None,
            forward_selected_ids: Vec::new(),
            forward_note: String::new(),
            mention_profile_sheet: None,
            reactions_dialog: None,
            reactions_tab: None,
            filter_starred_only: false,
            send_hd_original: true,
            typing_map: HashMap::new(),
            active_call: None,
            image_viewer: None,
            image_print_modal: None,
            next_print_request_id: 0,
            map_viewer: None,
            video_player: None,
            status_msg: "Trực tuyến · Sẵn sàng".into(),
            info_drawer_open: loaded_settings.info_drawer_open,
            sidebar_collapsed: false,
            last_sidebar_rail: false,
            thread_list_cache: None,
            llm_test_result: None,
            llm_test_pending: false,
            profile_menu_open: false,
            account_profile_modal_open: false,
            account_profile_loading: false,
            sync_popover_open: false,
            sync_btn_rect: None,
            wipe_confirm_open: false,
            logout_confirm_open: false,
            toast_notice: None,
            toast_reveal_path: None,
            pending_message_action: None,
            incoming_popup: None,
            phone_modal_open: false,
            phone_modal_input: String::new(),
            phone_lookup_loading: false,
            phone_lookup_result: None,
            phone_lookup_error: None,
            in_chat_search_open: false,
            in_chat_search_query: String::new(),
            in_chat_search_focus_pending: false,
            vanish_picker_open: false,
            sticker_picker_open: false,
            sticker_tab: StickerTab::Popular,
            sticker_picker_expanded: false,
            sticker_emoji_category: 0,
            sticker_dock_scroll_delta: 0.0,
            sticker_picker_last_rect: None,
            sticker_textures: HashMap::new(),
            texture_lru: crate::media_resources::ResourceLru::new(TEXTURE_LRU_BUDGET_BYTES),
            last_frame_textures: HashSet::new(),
            loading_stickers: HashSet::new(),
            failed_stickers: HashMap::new(),
            map_textures: HashMap::new(),
            loading_maps: HashSet::new(),
            failed_maps: HashMap::new(),
            pending_texture_uploads: VecDeque::new(),
            emoji_textures: load_default_emoji_textures(&cc.egui_ctx),
            app_logo_texture: load_app_logo_texture(&cc.egui_ctx),
            sticker_store_packs: Vec::new(),
            sticker_store_loading: false,
            sticker_store_attempted: false,
            sticker_store_filter: String::new(),
            sticker_pack_items: FEATURED_PACK_TABS
                .iter()
                .filter_map(|&(cid, _)| builtin_pack_stickers(cid).map(|items| (cid, items)))
                .collect(),
            loading_sticker_packs: HashSet::new(),
            failed_sticker_packs: HashSet::new(),
            pinned_sticker_packs: FEATURED_PACK_TABS
                .iter()
                .map(|&(cid, title)| (cid, title.to_string()))
                .collect(),
            sticker_search_query: String::new(),
            gif_search_query: String::new(),
            sticker_search_results: Vec::new(),
            sticker_search_loading: false,
            last_sticker_search_dispatched: String::new(),
            last_sticker_search_edit_at: std::time::Instant::now(),
            sticker_suggest_keywords: HashSet::new(),
            composer_sticker_cache: HashMap::new(),
            composer_sticker_loading: HashSet::new(),
            dismissed_sticker_suggest_for: String::new(),
            last_composer_text: String::new(),
            last_composer_edit_at: std::time::Instant::now(),
            composer_sticker_selected: None,
            composer_mention_selected: 0,
            composer_mention_follow_selection: false,
            composer_mention_last_query: String::new(),
            dismissed_mention_suggest_for: None,
            composer_emoji_selected: 0,
            composer_emoji_follow_selection: false,
            composer_emoji_last_query: String::new(),
            dismissed_emoji_suggest_for: String::new(),
            composer_focus_pending: false,
            pending_attachments: Vec::new(),
            parked_attachments: HashMap::new(),
            thread_id_renames: HashMap::new(),
            screenshot_attach_thread: None,
            screenshot_capture_gen: 0,
            pending_excel_paste: None,
            pending_unpin_confirm: None,
            unread_counts: HashMap::new(),
            reaction_unread_counts: HashMap::new(),
            notified_msg_ids: crate::mem_compact::BoundedIdSet::new(8192),
            last_sent_seen: HashMap::new(),
            user_engaged_active_thread: false,
            was_foreground_for_active_ping: false,
            last_active_ping_unix: 0,
            reaction_banner_mark: (String::new(), Default::default()),
            link_metadata_cache: HashMap::new(),
            loading_link_previews: HashSet::new(),
            translate_pending: HashSet::new(),
            translate_generation: HashMap::new(),
            dismissed_link_preview_for: String::new(),
            friend_status_map: HashMap::new(),
            checking_friend_status: HashSet::new(),
            group_members_map: HashMap::new(),
            fetching_group_members: HashSet::new(),
            group_member_search: String::new(),
            group_note_drafts: HashMap::new(),
            group_note_loaded: HashSet::new(),
            group_note_edited_at: HashMap::new(),
            group_note_save_retry_at: HashMap::new(),
            group_note_saved_label: HashMap::new(),
            group_watch_inputs: HashMap::new(),
            group_watch_cache: HashMap::new(),
            group_stats_cache: HashMap::new(),
            group_note_loading: HashSet::new(),
            group_note_load_error: HashMap::new(),
            group_stats_loading: HashSet::new(),
            group_summary_pending: None,
            group_jump_pending: None,
            script_tab: 0,
            script_list_cache: HashMap::new(),
            script_logs_cache: HashMap::new(),
            script_loading_threads: HashSet::new(),
            script_editing_id: None,
            script_name_draft: String::new(),
            script_trigger_draft: "manual".to_string(),
            script_arg_draft: String::new(),
            script_code_draft: String::new(),
            script_output: String::new(),
            pending_delete_thread: None,
            pending_leave_group: None,
            polls: HashMap::new(),
            group_polls_by_thread: HashMap::new(),
            group_polls_fetched_at: HashMap::new(),
            poll_detail_modal: None,
            create_poll_modal: None,
            board_pins_by_thread: HashMap::new(),
            board_pins_fetched_at: HashMap::new(),
            composer_text_effect: crate::chat::TextEffect::default(),
            composer_last_selection: None,
            composer_prev_text: String::new(),
            doc_previews: crate::mem_compact::CompressedTextCache::new(32, 1024 * 1024),
            memory_compact_ticks: 0,
            doc_preview_blobs: crate::mem_compact::BoundedCache::new(4, 4 * 1024 * 1024),
            doc_preview_thumbs: crate::mem_compact::BoundedCache::new(6, 3 * 1024 * 1024),
            doc_viewer_textures: None,
            doc_preview_loading: HashSet::new(),
            saving_media: HashSet::new(),
            active_downloads: std::collections::BTreeMap::new(),
            doc_preview_errors: HashMap::new(),
            doc_viewer: None,
            doc_preview_auto_open: None,
            user_online_map: HashMap::new(),
            allow_quit: false,
            #[cfg(windows)]
            windows_tray: None,
            #[cfg(windows)]
            windows_quit_deadline: None,
            #[cfg(windows)]
            windows_quit_ready: false,
            settings_modal_open: false,
            backup_file: None,
            backup_key: zeroize::Zeroizing::new(String::new()),
            backup_operation: None,
            backup_status: String::new(),
            settings_tab: SettingsTab::General,
            storage_media_expanded: false,
            notification_authorization: Default::default(),
            settings: loaded_settings,
            update_checking: false,
            update_downloading: false,
            update_progress: None,
            update_status: String::new(),
            update_info: None,
            update_modal_open: false,
            update_banner_dismissed: false,
            last_notified_update_version: None,
            dev_mode,
            dev_panel_open: false,
            dev_tab: DevTab::Logs,
            selected_log: None,
            scanner_findings: Vec::new(),
            feed_modal_open: false,
            feed_modal_tab: FeedModalTab::Profile,
            feed_target_uid: String::new(),
            feed_loading_profile: false,
            feed_profile: None,
            feed_profile_error: None,
            feed_loading_avatars: false,
            feed_avatars: Vec::new(),
            feed_avatars_error: None,
            feed_loading_timeline: false,
            feed_items: Vec::new(),
            feed_friend_profiles: Vec::new(),
            feed_search_query: String::new(),
            feed_pkt_owner_id: String::new(),
            feed_pkt_viewer_id: String::new(),
            feed_pkt_tab: 0,
            feed_pkt_page: 1,
            feed_pkt_count: 20,
            contacts_view_open: false,
            contacts_sub_tab: ContactsSubTab::Friends,
            contacts_search_query: String::new(),
            schedule_modal_open: false,
            schedule_custom_input: String::new(),
            schedule_draft_text: String::new(),
            schedule_draft_seeded: false,
            schedule_editing_id: None,
            scheduled_items: crate::scheduler::list_pending_scheduled(&startup_sched_db, None)
                .unwrap_or_default(),
            phone_sync_progress: 0.0,
            phone_sync_status: String::new(),
            phone_sync_last_report: None,
            saved_modal_open: false,
            saved_items: Vec::new(),
            saved_note_drafts: std::collections::HashMap::new(),
            saved_due_drafts: std::collections::HashMap::new(),
            draft_map: HashMap::new(),
            draft_reply_map: HashMap::new(),
            draft_reply_msgs: HashMap::new(),
            composer_mentions: Vec::new(),
            draft_mentions_map: HashMap::new(),
            draft_threads: HashSet::new(),
            reminder_modal_open: false,
            reminder_items: Vec::new(),
            reminder_due_pending: Vec::new(),
            remind_pick_msg: None,
            remind_custom_open: false,
            remind_custom_input: String::new(),
            remind_custom_error: None,
            editing_message: None,
            edit_history_cache: HashMap::new(),
            edit_history_open: None,
            folder_modal_open: false,
            last_typing_sent_at: None,
            last_synced_icon_unread: None,
            #[cfg(target_os = "linux")]
            tray: tray::spawn(cc.egui_ctx.clone()),
            event_rx: rx,
            video_frames: gui_tx.video_frames.clone(),
            event_tx: tx.clone(),
            egui_ctx: cc.egui_ctx.clone(),
            chat_render_window: (String::new(), CHAT_RENDER_STEP),
            local_history_request: None,
            local_history_sequence: 0,
            local_history_failed: false,
            quote_jump: None,
            color_emoji: Default::default(),
            ui_clock_secs: 0.0,
            hidden_pass_asked: false,
            ime_active: false,
            ime_preedit_active: false,
            ime_just_committed: false,
            ime_is_cjk: false,
            history_reached_start: HashSet::new(),
            hydrated_threads: HashSet::new(),
            hydrating_threads: HashSet::new(),
            vanish_user_disabled: HashSet::new(),
            force_scroll_to_bottom: false,
            #[cfg(target_os = "windows")]
            win_hwnd: {
                let hwnd = win32_frameless::find_window_hwnd();
                let _ = win32_frameless::install_main_dwm_subclass(hwnd, dark_mode);
                hwnd
            },
            app_lock_config,
            app_locked: start_locked,
            app_lock_ui: AppLockUiState {
                focus_requested: start_locked,
                corrupted_config: corrupted,
                ..Default::default()
            },
            unlocked_hidden_threads: HashSet::new(),
            hidden_pin_modal: None,
            hidden_pin_search_cache: (String::new(), false),
            archived_state: crate::chat::ArchivedMembershipState::default(),
            archived_ui_rev: 0,
            split_priority_state: crate::chat::SplitPriorityOptimisticState::default(),
        };
        let mut app = app;
        if session.proxy_blocked() {
            app.show_toast(format!("⚠️ Lỗi cấu hình Proxy: {}", crate::session::PROXY_BLOCKED_NOTICE));
        }
        let _ = app.reload_custom_sticker_packs();

        // Clean up any leftover `.old` executable from a previous in-place self-update
        if let Ok(exe_path) = std::env::current_exe() {
            let old_path = exe_path.with_extension("exe.old");
            let _ = std::fs::remove_file(&old_path);
            let old_unix = exe_path.with_extension("old");
            let _ = std::fs::remove_file(&old_unix);
        }

        app.publish_known_threads();
        #[cfg(windows)]
        if !is_client {
            worker::start_settings_writer(&gui_tx);
        }
        worker::set_receive_beta_updates(app.settings.receive_beta_updates);
        if !is_client {
            spawn_session_worker(session, gui_tx, cc.egui_ctx.clone());
        }
        ensure_cjk_font(&cc.egui_ctx, thread_texts(&app.threads));
        screenshot_overlay::install_global_hotkey(cc.egui_ctx.clone());

        if !is_client {
            if let Some(wtx) = WORKER_TX.get() {
                if is_logged_in {
                    let _ = wtx.send(WorkerCmd::RefreshThreads);
                } else {
                    let _ = wtx.send(WorkerCmd::RequestQr);
                }
                let _ = wtx.send(WorkerCmd::CheckForUpdates { silent: true });
            }
        }
        app
    }
}

/// Apply an authoritative server mute snapshot to `muted_threads` and all open threads,
/// matching group and DM ID prefixes consistently.
pub(crate) fn apply_mute_snapshot_to_state(
    muted_threads: &mut HashMap<String, i64>,
    threads: &mut [Thread],
    mut mute_map: HashMap<String, i64>,
    now_ts: i64,
) {
    crate::unread::normalize_muted_threads(&mut mute_map, now_ts);
    *muted_threads = mute_map;
    for t in threads {
        if let Some(until) =
            crate::unread::active_mute_until(muted_threads, &t.id, t.is_group, now_ts)
        {
            t.presentation.muted = true;
            t.unread.muted = true;
            t.unread.muted_until = (until > 0).then_some(until);
        } else {
            t.presentation.muted = false;
            t.unread.muted = false;
            t.unread.muted_until = None;
        }
        t.unread.settings_fresh = true;
        t.unread.fresh = true;
    }
}

/// Live-sync a cached member list from a group membership/admin control event.
/// Returns the signed member-count delta applied to `members`.
fn apply_group_event_to_member_list(
    members: &mut Vec<crate::chat::SidebarMember>,
    ev: &crate::chat::GroupControlEvent,
    names: &HashMap<String, String>,
) -> i64 {
    match ev.act.as_str() {
        "join" => {
            let mut added = 0_i64;
            for m in &ev.update_members {
                if m.id.is_empty() || members.iter().any(|cur| cur.id == m.id) {
                    continue;
                }
                let display_name = if !m.d_name.trim().is_empty() {
                    m.d_name.clone()
                } else {
                    names.get(&m.id).cloned().unwrap_or_default()
                };
                members.push(crate::chat::SidebarMember {
                    id: m.id.clone(),
                    name: display_name,
                    avatar: (!m.avatar.is_empty()).then(|| m.avatar.clone()),
                    role: String::new(),
                });
                added += 1;
            }
            added
        }
        "leave" | "remove_member" | "block_member" => {
            let mut removed_ids: Vec<&str> = ev
                .update_members
                .iter()
                .filter(|m| !m.id.is_empty())
                .map(|m| m.id.as_str())
                .collect();
            if ev.act == "leave" && removed_ids.is_empty() && !ev.source_id.is_empty() {
                removed_ids.push(ev.source_id.as_str());
            }
            if removed_ids.is_empty() {
                return 0;
            }
            let before = members.len();
            members.retain(|cur| !removed_ids.contains(&cur.id.as_str()));
            -((before.saturating_sub(members.len())) as i64)
        }
        "add_admin" => {
            for m in &ev.update_members {
                if let Some(cur) = members.iter_mut().find(|cur| !m.id.is_empty() && cur.id == m.id) {
                    cur.role = "admin".to_string();
                }
            }
            0
        }
        "remove_admin" => {
            for m in &ev.update_members {
                if let Some(cur) = members.iter_mut().find(|cur| !m.id.is_empty() && cur.id == m.id) {
                    if cur.role == "admin" {
                        cur.role.clear();
                    }
                }
            }
            0
        }
        _ => 0,
    }
}

/// Apply real-time mute/unmute control events to `muted_threads` and matching threads.
pub(crate) fn apply_mute_events_to_state(
    muted_threads: &mut HashMap<String, i64>,
    threads: &mut [Thread],
    events: Vec<crate::chat::MuteControlEvent>,
) -> bool {
    let mut changed = false;
    for ev in events {
        if ev.muted {
            let until_val = ev
                .settings_until
                .unwrap_or_else(|| ev.muted_until.unwrap_or(-1));
            crate::unread::set_muted_thread(muted_threads, &ev.thread_id, ev.is_group, until_val);
        } else {
            crate::unread::clear_muted_thread(muted_threads, &ev.thread_id, ev.is_group);
        }
        for t in threads.iter_mut().filter(|t| {
            t.is_group == ev.is_group
                && crate::unread::mute_key_matches(&ev.thread_id, &t.id, t.is_group)
        }) {
            t.presentation.muted = ev.muted;
            t.unread.muted = ev.muted;
            t.unread.muted_until = ev.muted_until;
            t.unread.settings_fresh = true;
            t.unread.fresh = true;
        }
        changed = true;
    }
    changed
}

/// Maximum retries after an initial sticker/image download failure (1 initial + 2 retries = 3 attempts).
const MAX_STICKER_FETCH_ATTEMPTS: u8 = 3;
/// Cooldown window before retrying a failed sticker/image download.
const STICKER_RETRY_COOLDOWN: Duration = Duration::from_secs(30);

/// Returns `true` when `key` has not exceeded retry limits and its cooldown elapsed.
pub(crate) fn can_attempt_sticker_fetch(
    failures: &HashMap<String, (u8, std::time::Instant)>,
    key: &str,
    now: std::time::Instant,
) -> bool {
    match failures.get(key) {
        None => true,
        Some(&(attempts, last_fail)) => {
            attempts < MAX_STICKER_FETCH_ATTEMPTS
                && now.saturating_duration_since(last_fail) >= STICKER_RETRY_COOLDOWN
        }
    }
}

/// Canonical cache key for photo/link thumbnails so `.jxl` and `.jpg` variants share one texture and cache file.
pub fn thumb_cache_key(url: &str) -> String {
    let canonical = crate::store::jxl_to_jpg_url(url);
    media_texture_key("thumb_", &canonical)
}

/// Canonical cache key for full-resolution image viewer textures so `.jxl` and `.jpg` share one cache entry.
pub fn hd_cache_key(url: &str) -> String {
    let canonical = crate::store::jxl_to_jpg_url(url);
    media_texture_key("hd_", &canonical)
}

/// Canonical cache key (`avt_<md5>`) for HTTP(S) user/group avatar URLs, shared across
/// sidebar, chat header, group members, and notification popups.
pub fn avatar_cache_key(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty()
        || u.ends_with("/default")
        || u.contains("default_avatar")
        || u.contains("avatar_default")
        || !(u.starts_with("http://") || u.starts_with("https://"))
    {
        return None;
    }
    let file_or_base = crate::chat::avatar_file_key(Some(u))
        .unwrap_or_else(|| u.split('?').next().unwrap_or(u).to_string());
    let hash = crate::crypto::md5_hex(&file_or_base);
    Some(format!("avt_{hash}"))
}

/// Local avatar file suitable for `notify-send -i`, if already cached under `cache_dir`.
///
/// Prefers `avt_<hash>.png`, then legacy `ava_<hash>.png`. Returns `None` for
/// placeholder / non-HTTP URLs, or when the file has not been downloaded yet
/// (callers still queue a fetch so the next banner can use it).
pub fn cached_avatar_notify_icon_in(
    cache_dir: &std::path::Path,
    url: Option<&str>,
) -> Option<String> {
    let url = url.map(str::trim).filter(|u| !u.is_empty())?;
    let key = avatar_cache_key(url)?;
    let hash = key.strip_prefix("avt_").unwrap_or(key.as_str());
    for name in [format!("avt_{hash}.png"), format!("ava_{hash}.png")] {
        let path = cache_dir.join(&name);
        if path.is_file() {
            // notify-send / the notification daemon resolve relative -i paths against
            // their own cwd, not ours — always hand them an absolute path.
            let absolute = path
                .canonicalize()
                .or_else(|_| std::path::absolute(&path))
                .unwrap_or(path);
            return Some(absolute.to_string_lossy().into_owned());
        }
    }
    None
}

/// [`cached_avatar_notify_icon_in`] using the active account media cache.
pub fn cached_avatar_notify_icon(url: Option<&str>) -> Option<String> {
    cached_avatar_notify_icon_in(&crate::account_manager::media_cache_dir(), url)
}

/// Resolve an unmasked notification popup's avatar URL, falling back to the matching
/// thread's current avatar if `popup_avatar_url` is absent or empty.
pub fn resolve_popup_avatar_url(
    masked: bool,
    popup_avatar_url: Option<&str>,
    thread_id: &str,
    threads: &[Thread],
) -> Option<String> {
    if masked {
        return None;
    }
    popup_avatar_url
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            if thread_id.is_empty() {
                return None;
            }
            threads
                .iter()
                .find(|t| t.id == thread_id)
                .and_then(|t| t.avatar.as_deref())
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_owned)
        })
}

fn media_texture_key(prefix: &str, url: &str) -> String {
    let hash = crate::crypto::md5_hex(url);
    if url.starts_with("backup-media:") {
        BACKUP_MEDIA_SCOPE.with(|scope| format!("{prefix}backup_{}_{hash}", scope.borrow().generation))
    } else {
        format!("{prefix}{hash}")
    }
}

fn retire_backup_media_scope() {
    backup_media_scope()
        .retired
        .store(true, std::sync::atomic::Ordering::SeqCst);
}

fn backup_media_scope() -> std::sync::Arc<BackupMediaScope> {
    BACKUP_MEDIA_SCOPE.with(|scope| scope.borrow().clone())
}

fn set_backup_media_scope(account_id: &str) {
    retire_backup_media_scope();
    BACKUP_MEDIA_SCOPE.with(|scope| {
        let generation = scope.borrow().generation.wrapping_add(1);
        scope.replace(std::sync::Arc::new(BackupMediaScope {
            account_id: account_id.to_owned(),
            generation,
            retired: Default::default(),
        }));
    });
}

/// Returns `true` when `key` has reached `MAX_STICKER_FETCH_ATTEMPTS`.
pub(crate) fn is_sticker_fetch_exhausted(
    failures: &HashMap<String, (u8, std::time::Instant)>,
    key: &str,
) -> bool {
    failures
        .get(key)
        .is_some_and(|&(attempts, _)| attempts >= MAX_STICKER_FETCH_ATTEMPTS)
}

pub fn sticker_fetch_failed_once(
    failures: &HashMap<String, (u8, std::time::Instant)>,
    key: &str,
) -> bool {
    failures.get(key).is_some_and(|&(attempts, _)| attempts >= 1)
}

/// Records a sticker/image fetch failure with timestamp and capped attempt count.
pub(crate) fn record_sticker_fetch_failure(
    failures: &mut HashMap<String, (u8, std::time::Instant)>,
    key: &str,
    now: std::time::Instant,
) {
    let entry = failures.entry(key.to_string()).or_insert((0, now));
    entry.0 = entry.0.saturating_add(1);
    entry.1 = now;
}

/// Maximum decoded non-call textures uploaded per frame so bulk arrivals never hitch the UI thread.
pub(crate) const MAX_TEXTURE_UPLOADS_PER_FRAME: usize = 12;

/// Returns `true` when `key` belongs to live call video/audio-overlay frames uploaded immediately.
pub(crate) fn is_call_texture_key(key: &str) -> bool {
    key.starts_with("call_")
}

/// Handles a failed download, marking `permanent` failures exhausted immediately.
pub(crate) fn handle_sticker_fetch_failure_ex(
    loading: &mut HashSet<String>,
    failures: &mut HashMap<String, (u8, std::time::Instant)>,
    key: &str,
    now: std::time::Instant,
    permanent: bool,
) -> bool {
    if is_call_texture_key(key) {
        loading.remove(key);
        return key.starts_with("call_remote_video");
    }
    if permanent {
        failures.insert(key.to_string(), (MAX_STICKER_FETCH_ATTEMPTS, now));
        return false;
    }
    record_sticker_fetch_failure(failures, key, now);
    false
}

/// Handles a failed download while keeping failed non-call keys inside `loading` until cooldown/cap.
/// Returns `true` when `key` is a remote call video texture whose cached handle should be removed.
pub(crate) fn handle_sticker_fetch_failure(
    loading: &mut HashSet<String>,
    failures: &mut HashMap<String, (u8, std::time::Instant)>,
    key: &str,
    now: std::time::Instant,
) -> bool {
    if is_call_texture_key(key) {
        loading.remove(key);
        return key.starts_with("call_remote_video");
    }
    record_sticker_fetch_failure(failures, key, now);
    false
}

/// Releases cooled non-call failed keys from `loading` when retries remain, leaving exhausted keys blocked.
pub(crate) fn release_cooled_failed_stickers_with_elapsed<F>(
    loading: &mut HashSet<String>,
    failures: &HashMap<String, (u8, std::time::Instant)>,
    mut elapsed_fn: F,
) where
    F: FnMut(std::time::Instant) -> Duration,
{
    loading.retain(|key| match failures.get(key.as_str()) {
        None => true,
        Some(&(attempts, last_fail)) => {
            attempts >= MAX_STICKER_FETCH_ATTEMPTS || elapsed_fn(last_fail) < STICKER_RETRY_COOLDOWN
        }
    });
}

const MAX_PENDING_TEXTURE_UPLOADS: usize = 32;

/// Enqueues a decoded texture upload, replacing any stale queued payload for the same `key`,
/// and evicting the oldest queued payload if the queue exceeds [`MAX_PENDING_TEXTURE_UPLOADS`].
pub(crate) fn push_pending_texture_upload<T>(
    queue: &mut VecDeque<(String, T)>,
    key: String,
    payload: T,
) -> Option<String> {
    if let Some((_, existing)) = queue.iter_mut().find(|(k, _)| k == &key) {
        *existing = payload;
        return None;
    }
    let evicted = if queue.len() >= MAX_PENDING_TEXTURE_UPLOADS {
        queue.pop_front().map(|(k, _)| k)
    } else {
        None
    };
    queue.push_back((key, payload));
    evicted
}

/// Drains at most `limit` queued uploads and returns whether additional items remain queued.
pub(crate) fn take_pending_upload_batch<T>(
    queue: &mut VecDeque<(String, T)>,
    limit: usize,
) -> (Vec<(String, T)>, bool) {
    let take_n = queue.len().min(limit);
    let mut batch = Vec::with_capacity(take_n);
    for _ in 0..take_n {
        if let Some(item) = queue.pop_front() {
            batch.push(item);
        }
    }
    (batch, !queue.is_empty())
}

/// Stores an uploaded texture in the cache and marks it live for the current frame before LRU eviction.
pub(super) fn install_uploaded_texture<T>(
    textures: &mut HashMap<String, T>,
    texture_lru: &mut crate::media_resources::ResourceLru,
    last_frame_textures: &mut HashSet<String>,
    loading_stickers: &mut HashSet<String>,
    key: String,
    tex: T,
    bytes: u64,
    protect_call_frame: bool,
) {
    loading_stickers.remove(&key);
    last_frame_textures.insert(key.clone());
    insert_texture_with_lru(
        textures,
        texture_lru,
        last_frame_textures,
        key,
        tex,
        bytes,
        protect_call_frame,
    );
}

/// GPU texture LRU budget in bytes (64 MB) so viewing a single HD image (~16 MB RGBA)
/// does not evict nearby group thumbnails (#432).
pub const TEXTURE_LRU_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

thread_local! {
    static FRAME_TOUCHED_TEXTURES: std::cell::RefCell<HashSet<String>> =
        std::cell::RefCell::new(HashSet::new());
    static MEDIA_FETCH_SUPPRESSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static BACKUP_MEDIA_SCOPE: std::cell::RefCell<std::sync::Arc<BackupMediaScope>> =
        std::cell::RefCell::new(std::sync::Arc::new(BackupMediaScope {
            account_id: String::new(),
            generation: 0,
            retired: Default::default(),
        }));
}

/// Temporarily allow or suppress background media fetch queueing for the current UI thread
/// scope (used to skip off-screen rows in long chat streams, #432).
pub(crate) fn with_media_fetch_allowed<R>(allowed: bool, f: impl FnOnce() -> R) -> R {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            MEDIA_FETCH_SUPPRESSED.with(|c| c.set(self.0));
        }
    }
    let prev = MEDIA_FETCH_SUPPRESSED.with(|c| c.replace(!allowed));
    let _guard = Reset(prev);
    f()
}

fn is_media_fetch_allowed() -> bool {
    MEDIA_FETCH_SUPPRESSED.with(|c| !c.get())
}

pub(crate) fn mark_texture_used(key: &str) {
    FRAME_TOUCHED_TEXTURES.with(|cell| {
        if let Ok(mut set) = cell.try_borrow_mut() {
            set.insert(key.to_owned());
        }
    });
}

fn drain_frame_touched_textures() -> HashSet<String> {
    FRAME_TOUCHED_TEXTURES.with(|cell| {
        cell.try_borrow_mut()
            .map(|mut set| std::mem::take(&mut *set))
            .unwrap_or_default()
    })
}

pub(super) const CALL_REMOTE_VIDEO_KEYS: [&str; 6] = [
    "call_remote_video",
    "call_remote_video_1",
    "call_remote_video_2",
    "call_remote_video_3",
    "call_remote_video_4",
    "call_remote_video_5",
];

/// Inserts or replaces a texture in both `textures` and `texture_lru`, protected until its first
/// paint (see [`crate::media_resources::ResourceLru::insert_until_painted`]); otherwise a viewer
/// flips between its HD image and the thumbnail. Active call video frames are also marked used.
pub(super) fn insert_texture_with_lru<T>(
    textures: &mut HashMap<String, T>,
    texture_lru: &mut crate::media_resources::ResourceLru,
    last_frame_textures: &mut HashSet<String>,
    key: String,
    tex: T,
    bytes: u64,
    protect_call_frame: bool,
) {
    textures.insert(key.clone(), tex);
    if protect_call_frame && key.starts_with("call_") {
        mark_texture_used(&key);
    }
    for evicted_key in texture_lru.insert_until_painted(key, bytes, last_frame_textures) {
        textures.remove(&evicted_key);
    }
}

/// Removes a cached texture from `textures`, `texture_lru`, and `last_frame_textures`.
pub(super) fn remove_cached_texture<T>(
    textures: &mut HashMap<String, T>,
    texture_lru: &mut crate::media_resources::ResourceLru,
    last_frame_textures: &mut HashSet<String>,
    key: &str,
) {
    textures.remove(key);
    texture_lru.remove(key);
    last_frame_textures.remove(key);
}

/// Clears remote call video textures (and local preview when `include_local` is true) from
/// both `textures` and `texture_lru` so stale frame byte counts do not leak across calls.
pub(super) fn clear_call_video_textures<T>(
    textures: &mut HashMap<String, T>,
    texture_lru: &mut crate::media_resources::ResourceLru,
    last_frame_textures: &mut HashSet<String>,
    include_local: bool,
) {
    for key in CALL_REMOTE_VIDEO_KEYS {
        remove_cached_texture(textures, texture_lru, last_frame_textures, key);
    }
    if include_local {
        remove_cached_texture(textures, texture_lru, last_frame_textures, "call_local_video");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CameraReadiness {
    Ready,
    NoCameraDevice,
}

/// Evaluates camera readiness from the cached devices and ongoing scan.
pub(super) fn evaluate_camera_readiness(cams: &[String], scanning: bool) -> CameraReadiness {
    if cams.is_empty() && !scanning {
        CameraReadiness::NoCameraDevice
    } else {
        CameraReadiness::Ready
    }
}

/// Computes the next `cam_enabled` state on camera toggle and returns the failure reason when
/// enabling is blocked locally so callers skip redundant `SetCallMediaState(false)` signaling.
pub(super) fn next_camera_toggle_state(
    current_enabled: bool,
    readiness: CameraReadiness,
) -> (bool, Option<CameraReadiness>) {
    if current_enabled {
        (false, None)
    } else if readiness == CameraReadiness::Ready {
        (true, None)
    } else {
        (false, Some(readiness))
    }
}

/// Computes initial `cam_enabled` for an incoming call without blocking the UI event loop.
pub(super) fn incoming_initial_cam_enabled(
    is_video: bool,
    cams: &[String],
    scanning: bool,
) -> bool {
    is_video && (scanning || !cams.is_empty())
}

/// Formats the call toolbar camera label without masking an empty camera list as an active default.
pub(super) fn format_call_camera_label<'a>(
    selected_camera: &'a str,
    cams: &'a [String],
    scanning: bool,
) -> &'a str {
    if !selected_camera.is_empty() {
        selected_camera
    } else if let Some(first) = cams.first() {
        first.as_str()
    } else if scanning {
        "Đang quét…"
    } else {
        "Không có camera"
    }
}

fn enqueue_fetch_cmd(
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
    key: String,
    cmd: WorkerCmd,
) {
    if loading_stickers.contains(&key)
        || !can_attempt_sticker_fetch(failed_stickers, &key, std::time::Instant::now())
    {
        return;
    }
    if WORKER_TX.get().is_some_and(|tx| tx.send(cmd).is_ok()) {
        loading_stickers.insert(key);
    }
}

/// Queues a worker download for a sticker/avatar/thumbnail without borrowing the full `ZaloGuiApp`.
pub(crate) fn queue_sticker_fetch(
    sticker_textures: &HashMap<String, TextureHandle>,
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
    key: String,
    url: String,
) {
    if sticker_textures.contains_key(&key) {
        mark_texture_used(&key);
        return;
    }
    if url.is_empty() || !is_media_fetch_allowed() {
        return;
    }
    let cmd = if let Some(media_id) = url.strip_prefix("backup-media:") {
        let scope = backup_media_scope();
        if !scope.is_current() || scope.account_id.is_empty() {
            return;
        }
        WorkerCmd::FetchBackupImage {
            scope,
            key: key.clone(),
            media_id: media_id.to_owned(),
        }
    } else {
        WorkerCmd::FetchStickerImage { key: key.clone(), url }
    };
    enqueue_fetch_cmd(loading_stickers, failed_stickers, key, cmd);
}

/// Queues background hydration of a ZInstant PC HTML OA card without borrowing `ZaloGuiApp`.
pub(crate) fn queue_zinstant_fetch(
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
    msg_id: String,
    url: String,
    base_card: crate::chat::OaRichCard,
) {
    if msg_id.is_empty() || url.is_empty() {
        return;
    }
    let key = format!("zinst_{msg_id}");
    enqueue_fetch_cmd(
        loading_stickers,
        failed_stickers,
        key,
        WorkerCmd::FetchZInstantCard {
            msg_id,
            url,
            base_card,
        },
    );
}

/// Emit a masked or unmasked corner popup and OS banner without borrowing `self.threads`.
#[allow(clippy::too_many_arguments)]
fn push_thread_chat_notification(
    thread: &Thread,
    sender_raw: &str,
    text_raw: &str,
    unread_count: usize,
    should_mask: bool,
    tray_bubble_mode: TrayBubbleMode,
    sticker_textures: &HashMap<String, TextureHandle>,
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
    incoming_popup: &mut Option<IncomingPopupState>,
    chat_banners: &mut Vec<(String, String, Option<String>)>,
) {
    match tray_bubble_mode {
        TrayBubbleMode::Off => {
            *incoming_popup = None;
        }
        TrayBubbleMode::Simple => {
            let simple_body = format_simple_tray_notification(unread_count);
            *incoming_popup = Some(IncomingPopupState::new(
                thread.id.clone(),
                "ctdozlite".to_string(),
                simple_body.clone(),
                None,
                thread.is_group,
                unread_count,
            ));
            chat_banners.push(("ctdozlite".to_string(), simple_body, None));
        }
        TrayBubbleMode::Full => {
            let (sender_label, preview_short) = format_incoming_notification_text(
                &thread.name,
                thread.is_group,
                sender_raw,
                text_raw,
            );
            let raw_avt = thread.avatar.clone().filter(|u| !u.trim().is_empty());
            let (title, body, avt_url) = mask_chat_notification_payload(
                should_mask,
                &sender_label,
                &preview_short,
                raw_avt,
                unread_count,
            );
            if let Some(ref url) = avt_url {
                if let Some(tex_key) = avatar_cache_key(url) {
                    queue_sticker_fetch(
                        sticker_textures,
                        loading_stickers,
                        failed_stickers,
                        tex_key,
                        url.clone(),
                    );
                }
            }
            let icon = cached_avatar_notify_icon(avt_url.as_deref());
            *incoming_popup = Some(IncomingPopupState::new(
                thread.id.clone(),
                title.clone(),
                body.clone(),
                avt_url,
                thread.is_group,
                unread_count,
            ));
            chat_banners.push((title, body, icon));
        }
    }
}

impl ZaloGuiApp {
    /// Queue a delete-for-me or recall action with a 5-second undo window before sending to server.
    pub(super) fn queue_undoable_message_action(
        &mut self,
        ctx: &egui::Context,
        is_recall: bool,
        thread_id: String,
        is_group: bool,
        msg: crate::chat::ChatMessage,
    ) {
        self.commit_pending_message_action();
        let mut original_index = 0usize;
        let mut original_preview = String::new();
        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
            original_preview = t.preview.clone();
            if let Some(idx) = t.messages.iter().position(|m| {
                (!msg.id.is_empty() && m.id == msg.id)
                    || (!msg.client_message_id.is_empty()
                        && m.client_message_id == msg.client_message_id)
                    || (msg.id.is_empty() && msg.ts > 0 && m.ts == msg.ts)
            }) {
                original_index = idx;
                if is_recall {
                    if let Some(m) = t.messages.get_mut(idx) {
                        crate::chat::apply_recall_merge(m, "[Tin nhắn đã thu hồi]");
                    }
                    if idx + 1 == t.messages.len() {
                        t.preview = "[Tin nhắn đã thu hồi]".to_string();
                    }
                } else {
                    t.messages.remove(idx);
                    t.preview = t
                        .messages
                        .iter()
                        .rev()
                        .find(|m| !crate::chat::is_hidden_deleted_or_empty_message(m))
                        .map(|last| last.text.clone())
                        .unwrap_or_default();
                }
            } else {
                original_index = t.messages.len();
            }
        }
        let now_ui = ctx.input(|i| i.time);
        self.pending_message_action = Some(PendingMessageAction {
            is_recall,
            thread_id,
            is_group,
            msg,
            original_index,
            original_preview,
            expires_at_ui_time: now_ui + 5.0,
        });
        ctx.request_repaint();
    }

    /// Commit any pending delete/recall action to the worker immediately.
    pub(super) fn commit_pending_message_action(&mut self) {
        let Some(pending) = self.pending_message_action.take() else {
            return;
        };
        if let Some(tx) = WORKER_TX.get() {
            if pending.is_recall {
                let _ = tx.send(WorkerCmd::RecallMessage {
                    to_id: pending.thread_id,
                    is_group: pending.is_group,
                    msg: pending.msg,
                });
            } else {
                let _ = tx.send(WorkerCmd::DeleteForMe {
                    to_id: pending.thread_id,
                    is_group: pending.is_group,
                    msg: pending.msg,
                });
            }
        }
    }

    /// Cancel the pending delete/recall action and restore the message in place.
    pub(super) fn restore_pending_message_action(&mut self) {
        let Some(pending) = self.pending_message_action.take() else {
            return;
        };
        if let Some(t) = self.threads.iter_mut().find(|t| t.id == pending.thread_id) {
            if pending.is_recall {
                if let Some(slot) = t.messages.iter_mut().find(|m| {
                    (!pending.msg.id.is_empty() && m.id == pending.msg.id)
                        || (!pending.msg.client_message_id.is_empty()
                            && m.client_message_id == pending.msg.client_message_id)
                        || (pending.msg.id.is_empty()
                            && pending.msg.ts > 0
                            && m.ts == pending.msg.ts)
                }) {
                    *slot = pending.msg;
                } else {
                    let pos = pending.original_index.min(t.messages.len());
                    t.messages.insert(pos, pending.msg);
                }
            } else {
                let pos = pending.original_index.min(t.messages.len());
                t.messages.insert(pos, pending.msg);
            }
            t.preview = pending.original_preview;
        }
        self.show_toast("Đã khôi phục tin nhắn");
    }

    /// Open the centered "Thông tin tài khoản" popup modal and refresh the logged-in profile.
    pub(super) fn open_account_profile_modal(&mut self, force_refresh: bool) {
        self.account_profile_modal_open = true;
        self.profile_menu_open = false;
        let matches_self = self
            .feed_profile
            .as_ref()
            .is_some_and(|p| p.uid == self.user_uin && !self.user_uin.is_empty());
        if force_refresh || !matches_self {
            self.account_profile_loading = true;
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::FetchSocialProfile {
                    target_uid: self.user_uin.clone(),
                });
            }
        }
    }

    /// Active UI localization resolved from persisted [`AppSettings::language`].
    pub(super) fn ui_lang(&self) -> UiLang {
        UiLang::from_setting(&self.settings.language)
    }

    /// Checks cached camera devices without blocking the UI thread.
    pub(super) fn probe_local_camera_readiness(&mut self, call_start: bool) -> CameraReadiness {
        let (_, cams, scanning) = crate::media::list_media_devices_nonblocking(false);
        let readiness = evaluate_camera_readiness(&cams, scanning);
        if readiness == CameraReadiness::NoCameraDevice {
            let _ = crate::media::list_media_devices_nonblocking(true);
            let msg = if call_start {
                "⚠️ Không phát hiện thiết bị Camera trên máy — đang gọi không hình"
            } else {
                "⚠️ Không tìm thấy thiết bị Camera nào trên máy (kiểm tra kết nối hoặc bấm Quét lại)"
            };
            self.show_toast(msg);
        }
        readiness
    }

    /// Initializes the call overlay and dispatches `WorkerCmd::StartCall` with consistent
    /// camera readiness checks across header buttons and call-again bubble actions.
    pub(super) fn start_outgoing_call(
        &mut self,
        partner_id: String,
        partner_name: String,
        is_video: bool,
        is_group: bool,
        state_label: String,
    ) {
        let can_cam = if is_video {
            self.probe_local_camera_readiness(true) == CameraReadiness::Ready
        } else {
            false
        };
        self.active_call = Some(ActiveCallOverlay::new(
            partner_id.clone(),
            partner_name.clone(),
            is_video,
            is_group,
            state_label,
            can_cam,
            false,
        ));
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::StartCall {
                partner_id,
                partner_name,
                partner_avatar: None,
                is_video,
                cam_enabled: can_cam,
                is_group,
            });
        }
    }

    /// Opens the direct image print modal and starts loading the full-resolution photo off-thread.
    pub(super) fn open_image_print_modal(
        &mut self,
        url: String,
        fallback_url: Option<String>,
        title: String,
    ) {
        self.next_print_request_id = self.next_print_request_id.wrapping_add(1).max(1);
        let request_id = self.next_print_request_id;
        let clean_title = if title.trim().is_empty() {
            "Hình ảnh".to_string()
        } else {
            title.trim().to_string()
        };
        let mut options = self.settings.print_options.clone();
        options.reset_per_photo_transforms();
        options.copies = options.clamped_copies();
        options.scale_percent = options.clamped_scale_percent();
        self.image_print_modal = Some(ImagePrintModal {
            request_id,
            needs_focus: true,
            url: url.clone(),
            fallback_url: fallback_url.clone(),
            title: clean_title,
            loading: true,
            printing: false,
            exporting: false,
            show_margin_guide: false,
            show_advanced: false,
            error: None,
            printers: Vec::new(),
            options,
            image_bytes: None,
            image_dims: None,
            preview_source: None,
            preview_key: None,
            preview_tex: None,
        });

        let dispatched = WORKER_TX.get().is_some_and(|tx| {
            tx.send(WorkerCmd::LoadPrintPreview {
                request_id,
                url,
                fallback_url,
                backup_scope: backup_media_scope(),
            })
            .is_ok()
        });
        if !dispatched {
            if let Some(modal) = self.image_print_modal.as_mut() {
                modal.loading = false;
                modal.error = Some("Không thể khởi động tác vụ nạp ảnh để in".to_string());
            }
        }
    }

    /// Ask the worker to save a photo/video into the configured download directory, ignoring
    /// repeat clicks while the same URL is still being saved.
    pub(super) fn save_media(&mut self, url: String, file_name: String) {
        self.save_media_with_cache(url, file_name, None);
    }

    /// Ask the worker to save a photo/video into the configured download directory, reusing
    /// `cached_path` when available so playback caches are copied off the UI thread.
    pub(super) fn save_media_with_cache(
        &mut self,
        url: String,
        file_name: String,
        cached_path: Option<std::path::PathBuf>,
    ) {
        let track_key = if url.is_empty() {
            cached_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        } else {
            url.clone()
        };
        if !track_key.is_empty() && self.saving_media.contains(&track_key) {
            self.show_toast("Đang tải, vui lòng chờ…");
            return;
        }
        if WORKER_TX.get().is_some_and(|tx| {
            tx.send(WorkerCmd::SaveMedia {
                url: track_key.clone(),
                file_name,
                download_dir: self.settings.download_dir.clone(),
                cached_path,
                backup_scope: backup_media_scope(),
            })
            .is_ok()
        }) {
            if !track_key.is_empty() {
                self.saving_media.insert(track_key);
            }
            self.show_toast("Đang lưu tập tin về máy…");
        } else {
            self.show_toast("Không thể khởi động tác vụ lưu tập tin");
        }
    }

    /// Ask the worker to save every photo of an album into a new subfolder of the configured
    /// download directory, named after the chat and the download time; repeat clicks are
    /// ignored while it is still saving.
    pub(super) fn save_album(
        &mut self,
        album_key: String,
        chat_name: String,
        items: Vec<(String, String)>,
    ) {
        if self.saving_media.contains(&album_key) {
            self.show_toast("Album đang được tải, vui lòng chờ…");
            return;
        }
        let count = items.len();
        if WORKER_TX.get().is_some_and(|tx| {
            tx.send(WorkerCmd::SaveAlbum {
                album_key: album_key.clone(),
                chat_name,
                download_dir: self.settings.download_dir.clone(),
                items,
                backup_scope: backup_media_scope(),
            })
            .is_ok()
        }) {
            self.saving_media.insert(album_key);
            self.show_toast(format!("Đang tải {count} ảnh…"));
        } else {
            self.show_toast("Không thể khởi động tác vụ lưu tập tin");
        }
    }

    /// Resolve an image source off the UI thread and write both PNG and 32-bit DIB data to the OS clipboard.
    pub(super) fn copy_image_to_clipboard(&mut self, url: String) {
        let trimmed = url.trim().to_string();
        if trimmed.is_empty() {
            self.show_toast("⚠️ Không thể sao chép hình ảnh: Thiếu đường dẫn ảnh");
            return;
        }
        let tx = self.event_tx.clone();
        let ctx = self.egui_ctx.clone();
        let uin = self.user_uin.clone();
        let proxy_url = self.settings.proxy_url.clone();
        let scope = backup_media_scope();
        if let Err(err) = std::thread::Builder::new()
            .name("copy-image".into())
            .spawn(move || {
                let result = copy_image_source_to_clipboard(&trimmed, &uin, &proxy_url, &scope);
                let _ = tx.send(GuiEvent::ImageCopyFinished(result));
                ctx.request_repaint();
            })
        {
            self.show_toast(format!("⚠️ Không thể sao chép hình ảnh: {err}"));
        }
    }

    /// Queues a worker download for a sticker/avatar/thumbnail once retry backoff allows it.
    pub(super) fn request_sticker_image(&mut self, key: String, url: String) {
        queue_sticker_fetch(
            &self.sticker_textures,
            &mut self.loading_stickers,
            &self.failed_stickers,
            key,
            url,
        );
    }

    pub(super) fn refresh_cached_palette(&mut self) {
        let active_manifest = self
            .theme_registry
            .find_or_default(&self.settings.active_theme_id)
            .map(|e| &e.manifest);
        let mut pal = ThemePalette::load_for_plugin(self.dark_mode, active_manifest);
        pal.apply_custom_colors(
            self.settings.custom_primary_color.as_deref(),
            self.settings.custom_accent_color.as_deref(),
            self.settings.custom_bubble_out_bg.as_deref(),
            self.settings.custom_bubble_in_bg.as_deref(),
        );
        self.cached_palette = pal;
    }

    /// Return the active plugin's ambient spec and decorative scene elements when effects are enabled.
    pub(super) fn active_theme_scene(
        &self,
    ) -> Option<(
        &crate::theme_plugin::AmbientSpec,
        &[crate::theme_plugin::DecorationSpec],
    )> {
        if !self.settings.theme_effects_enabled {
            return None;
        }
        let m = &self
            .theme_registry
            .find_or_default(&self.settings.active_theme_id)?
            .manifest;
        let has_ambient = m.ambient.kind != crate::theme_plugin::AmbientKind::None && m.ambient.density > 0;
        let has_decor = !m.decorations.is_empty();
        (has_ambient || has_decor).then_some((&m.ambient, m.decorations.as_slice()))
    }

    fn palette(&self) -> ThemePalette {
        self.cached_palette
    }

    pub(super) fn anim_value(&self, ctx: &egui::Context, id: egui::Id, target: f32, base_secs: f32) -> f32 {
        crate::gui::theme::animate_value_scaled(
            ctx,
            id,
            target,
            base_secs,
            self.settings.animations_enabled,
            self.settings.normalized_animation_speed(),
        )
    }

    pub(super) fn anim_bool(&self, ctx: &egui::Context, id: egui::Id, value: bool, base_secs: f32) -> f32 {
        crate::gui::theme::animate_bool_scaled(
            ctx,
            id,
            value,
            base_secs,
            self.settings.animations_enabled,
            self.settings.normalized_animation_speed(),
        )
    }

    pub(super) fn reload_custom_sticker_packs(&mut self) -> usize {
        let packs = load_custom_sticker_packs();
        let count = packs.len();
        for p in packs {
            if !self
                .pinned_sticker_packs
                .iter()
                .any(|(cid, _)| *cid == p.cate_id)
            {
                self.pinned_sticker_packs.push((p.cate_id, p.name.clone()));
            }
            if let Some(items) = builtin_pack_stickers(p.cate_id) {
                self.sticker_pack_items.insert(p.cate_id, items);
            }
        }
        count
    }

    pub(super) fn refresh_scheduled_items(&mut self) {
        let db = crate::store::db_path_for_account(&self.user_uin);
        self.scheduled_items =
            crate::scheduler::list_pending_scheduled(&db, None).unwrap_or_default();
    }

    /// Atomically claim a scheduled message as `'sending'` and dispatch immediate delivery
    /// without deleting the row up front; reverts to `'failed'` if the worker is unavailable.
    pub(super) fn trigger_send_scheduled_now(&mut self, item_id: i64) {
        let sched_db = crate::store::db_path_for_account(&self.user_uin);
        match crate::scheduler::claim_scheduled_message_now(&sched_db, item_id) {
            Ok(Some(claimed)) => {
                let dispatched = WORKER_TX
                    .get()
                    .map(|tx| {
                        tx.send(WorkerCmd::SendScheduledNow {
                            db_path: sched_db.clone(),
                            item: claimed.clone(),
                        })
                        .is_ok()
                    })
                    .unwrap_or(false);
                if dispatched {
                    self.refresh_scheduled_items();
                    self.show_toast("Đang gửi ngay tin nhắn hẹn giờ…");
                } else {
                    let _ = crate::scheduler::mark_scheduled_failed(
                        &sched_db,
                        claimed.id,
                        "Không thể gửi khi ngoại tuyến hoặc tiến trình gửi chưa sẵn sàng",
                    );
                    self.refresh_scheduled_items();
                    self.show_toast(
                        "⚠ Không gửi được ngay: tiến trình gửi chưa sẵn sàng (đã giữ lại để thử lại)",
                    );
                }
            }
            Ok(None) => {
                self.refresh_scheduled_items();
                self.show_toast(
                    "Tin nhắn hẹn giờ đang được gửi hoặc không còn trong hàng đợi",
                );
            }
            Err(e) => {
                self.refresh_scheduled_items();
                self.show_toast(format!("⚠ Lỗi chuẩn bị gửi ngay: {e}"));
            }
        }
    }
    /// Tải lại hộp Đã lưu từ DB acc hiện tại (WaveA2).
    pub(super) fn refresh_saved_items(&mut self) {
        let db = crate::store::db_path_for_account(&self.user_uin);
        self.saved_items = crate::store::MessageStore::open(&db)
            .map(|st| st.list_saved_items())
            .unwrap_or_default();
    }

    /// Bật/tắt lưu tin + đồng bộ star 2 chiều (WaveA2).
    pub(super) fn toggle_saved_for(&mut self, thread_id: &str, msg_id: &str, starred: bool) {
        let db = crate::store::db_path_for_account(&self.user_uin);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        if let Ok(mut st) = crate::store::MessageStore::open(&db) {
            if starred {
                let _ = st.save_message_item(msg_id, thread_id, now);
            } else {
                let _ = st.unsave_message_item(msg_id);
            }
        }
        self.refresh_saved_items();
    }
    /// Toast các tin đã lưu tới hạn (WaveA2). Gọi mỗi lần mở hộp Đã lưu / tick 2s.
    /// `due_at` nối scheduler: dùng format_schedule_time + toast, không gửi tin.
    pub(super) fn toast_due_saved(&mut self) {
        let now = chrono::Local::now().timestamp();
        let db = crate::store::db_path_for_account(&self.user_uin);
        let due = crate::store::MessageStore::open(&db)
            .map(|st| st.due_saved_items(now))
            .unwrap_or_default();
        for s in due {
            self.show_toast(format!("⏰ Đã lưu tới hạn ({}): {}", crate::scheduler::format_schedule_time(s.due_at), s.text.chars().take(60).collect::<String>()));
        }
    }
    fn draft_reply_on_thread(&self, thread_id: &str) -> bool {
        self.threads
            .get(self.selected_thread_index)
            .is_some_and(|thread| thread.id == thread_id)
    }

    fn draft_text_for(&self, thread_id: &str) -> String {
        if let Some(em) = self.editing_message.as_ref() {
            if em.thread_id == thread_id {
                return em.draft.clone();
            }
        }
        if self.draft_reply_on_thread(thread_id) {
            self.input_message.clone()
        } else {
            self.draft_map
                .get(thread_id)
                .cloned()
                .unwrap_or_default()
        }
    }

    fn draft_matches_sent(&self, thread_id: &str, text: &str, reply_ref: Option<&str>) -> bool {
        draft_still_matches_sent(
            self.draft_map.get(thread_id).map(String::as_str),
            self.draft_reply_map.get(thread_id).map(String::as_str),
            text,
            reply_ref,
        )
    }

    /// Point the saved draft at the text and reply target just dispatched.
    /// The send ack compares these maps, and the composer is already cleared.
    pub(super) fn sync_draft_maps_for_send(
        &mut self,
        thread_id: &str,
        text: &str,
        reply_ref: Option<&str>,
    ) {
        if thread_id.is_empty() {
            return;
        }
        if text.is_empty() {
            self.draft_map.remove(thread_id);
            self.draft_mentions_map.remove(thread_id);
        } else {
            self.draft_map
                .insert(thread_id.to_string(), text.to_string());
        }
        match reply_ref.filter(|id| !id.is_empty()) {
            Some(id) => {
                self.draft_reply_map
                    .insert(thread_id.to_string(), id.to_string());
            }
            None => {
                self.draft_reply_map.remove(thread_id);
            }
        }
    }

    fn persist_draft_reply_ref(&self, thread_id: &str, reply_ref: &str) {
        if thread_id.is_empty() {
            return;
        }
        let text = self.draft_text_for(thread_id);
        let mentions_json = if text.trim().is_empty() {
            String::new()
        } else {
            let active_tid = self
                .threads
                .get(self.selected_thread_index)
                .map(|t| t.id.as_str());
            let slice = if active_tid == Some(thread_id) {
                self.composer_mentions.as_slice()
            } else {
                self.draft_mentions_map
                    .get(thread_id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
            };
            if slice.is_empty() {
                String::new()
            } else {
                serde_json::to_string(slice).unwrap_or_default()
            }
        };
        let now = crate::login::unix_now() as i64;
        self.persist_gui_db_write_async(worker::GuiDbWrite::SetDraft {
            thread_id: thread_id.to_owned(),
            text,
            reply_ref: reply_ref.to_owned(),
            mentions_json,
            updated_at: now,
        });
    }

    fn clear_draft_reply_maps(&mut self, thread_id: &str) {
        self.draft_reply_map.remove(thread_id);
        self.draft_reply_msgs.remove(thread_id);
        if self.draft_text_for(thread_id).trim().is_empty() {
            self.draft_map.remove(thread_id);
            self.draft_mentions_map.remove(thread_id);
            self.draft_threads.remove(thread_id);
        } else {
            self.draft_threads.insert(thread_id.to_string());
        }
        self.persist_draft_reply_ref(thread_id, "");
    }

    /// Drop a saved quote after the target expires, is deleted, or is recalled.
    fn drop_draft_reply_quote(
        &mut self,
        thread_id: &str,
        msg_id: &str,
        matches: impl Fn(&ChatMessage) -> bool,
    ) {
        let saved_hit = self
            .draft_reply_msgs
            .get(thread_id)
            .is_some_and(|message| matches(message));
        let map_hit = !msg_id.is_empty()
            && self
                .draft_reply_map
                .get(thread_id)
                .is_some_and(|reply_id| reply_id == msg_id);
        let banner_hit = self.draft_reply_on_thread(thread_id)
            && self
                .replying_to
                .as_ref()
                .is_some_and(|message| matches(message));
        if banner_hit {
            self.replying_to = None;
        }
        if saved_hit || map_hit || banner_hit {
            self.clear_draft_reply_maps(thread_id);
        }
    }

    /// Keep a saved quote on the edited text and the replacement message id.
    fn rewrite_draft_reply_edit(
        &mut self,
        thread_id: &str,
        old_msg_id: &str,
        new_text: &str,
        new_msg_id: &str,
        new_ts: i64,
    ) {
        let matches =
            |message: &ChatMessage| draft_reply_matches_edit(message, old_msg_id, new_ts);
        let saved_hit = self
            .draft_reply_msgs
            .get(thread_id)
            .is_some_and(|message| matches(message));
        if saved_hit {
            if let Some(saved) = self.draft_reply_msgs.get_mut(thread_id) {
                apply_draft_reply_edit(saved, new_text, new_msg_id, new_ts);
            }
        }
        let banner_hit = self.draft_reply_on_thread(thread_id)
            && self
                .replying_to
                .as_ref()
                .is_some_and(|message| matches(message));
        if banner_hit {
            if let Some(quoted) = self.replying_to.as_mut() {
                apply_draft_reply_edit(quoted, new_text, new_msg_id, new_ts);
            }
        }
        let stored_names_edited = self
            .draft_reply_map
            .get(thread_id)
            .is_some_and(|reply_id| reply_id == old_msg_id);
        if self.draft_reply_on_thread(thread_id) {
            if banner_hit || stored_names_edited {
                let current_ref = self
                    .replying_to
                    .as_ref()
                    .map(|message| message.id.clone())
                    .unwrap_or_default();
                if current_ref.is_empty() {
                    self.draft_reply_map.remove(thread_id);
                } else {
                    self.draft_reply_map
                        .insert(thread_id.to_string(), current_ref.clone());
                }
                self.persist_draft_reply_ref(thread_id, &current_ref);
            }
        } else if stored_names_edited {
            if !new_msg_id.is_empty() {
                self.draft_reply_map
                    .insert(thread_id.to_string(), new_msg_id.to_string());
            }
            self.persist_draft_reply_ref(thread_id, new_msg_id);
        }
    }

    /// Follow quotes that a thread merge recalled, vanished, or otherwise replaced.
    fn reconcile_draft_reply_quotes(&mut self) {
        let saved: Vec<(String, ChatMessage)> = self
            .draft_reply_msgs
            .iter()
            .map(|(thread_id, message)| (thread_id.clone(), message.clone()))
            .collect();
        for (thread_id, quote) in saved {
            let live = self
                .threads
                .iter()
                .find(|thread| thread.id == thread_id)
                .and_then(|thread| {
                    thread.messages.iter().find(|message| {
                        message.id == quote.id || message.storage_message_id() == quote.id
                    })
                })
                .cloned();
            let Some(live) = live else {
                continue;
            };
            if draft_reply_unavailable(&live) && !draft_reply_unavailable(&quote) {
                self.clear_draft_reply_maps(&thread_id);
                if self.draft_reply_on_thread(&thread_id)
                    && self
                        .replying_to
                        .as_ref()
                        .is_some_and(|message| message.id == quote.id)
                {
                    self.replying_to = None;
                }
            } else {
                let id_changed = live.id != quote.id;
                self.draft_reply_msgs.insert(thread_id.clone(), live.clone());
                if id_changed
                    && self
                        .draft_reply_map
                        .get(&thread_id)
                        .is_some_and(|reply_id| reply_id == &quote.id)
                {
                    self.draft_reply_map
                        .insert(thread_id.clone(), live.id.clone());
                    self.persist_draft_reply_ref(&thread_id, &live.id);
                }
                if self.draft_reply_on_thread(&thread_id)
                    && self
                        .replying_to
                        .as_ref()
                        .is_some_and(|message| message.id == quote.id)
                {
                    self.replying_to = Some(live);
                }
            }
        }
        let Some(thread_id) = self
            .threads
            .get(self.selected_thread_index)
            .map(|thread| thread.id.clone())
        else {
            return;
        };
        let Some(quoted) = self.replying_to.clone() else {
            return;
        };
        let live = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| {
                thread.messages.iter().find(|message| {
                    message.id == quoted.id || message.storage_message_id() == quoted.id
                })
            })
            .cloned();
        let Some(live) = live else {
            return;
        };
        if draft_reply_unavailable(&live) && !draft_reply_unavailable(&quoted) {
            self.replying_to = None;
            self.clear_draft_reply_maps(&thread_id);
        } else {
            if live.id != quoted.id
                && self
                    .draft_reply_map
                    .get(&thread_id)
                    .is_some_and(|reply_id| reply_id == &quoted.id)
            {
                self.draft_reply_map
                    .insert(thread_id.clone(), live.id.clone());
                self.persist_draft_reply_ref(&thread_id, &live.id);
            }
            self.replying_to = Some(live);
        }
    }

    /// Lưu nháp composer hiện tại của thread cũ vào RAM + SQLite (WaveA1).
    /// Gọi trước mọi đổi thread. Text rỗng + không reply → xoá row.
    pub(super) fn save_current_draft(&mut self) {
        let old_tid = match self.threads.get(self.selected_thread_index) {
            Some(t) => t.id.clone(),
            None => return,
        };
        let text = self.input_message.clone();
        let reply_ref = self
            .replying_to
            .as_ref()
            .map(|m| m.id.clone())
            .unwrap_or_default();
        if text.trim().is_empty() && reply_ref.trim().is_empty() {
            self.draft_map.remove(&old_tid);
            self.draft_reply_map.remove(&old_tid);
            self.draft_reply_msgs.remove(&old_tid);
            self.draft_mentions_map.remove(&old_tid);
            self.draft_threads.remove(&old_tid);
        } else {
            if !text.trim().is_empty() {
                self.draft_map.insert(old_tid.clone(), text.clone());
                if !self.composer_mentions.is_empty() {
                    self.draft_mentions_map
                        .insert(old_tid.clone(), self.composer_mentions.clone());
                } else {
                    self.draft_mentions_map.remove(&old_tid);
                }
            } else {
                self.draft_map.remove(&old_tid);
                self.draft_mentions_map.remove(&old_tid);
            }
            if !reply_ref.trim().is_empty() {
                self.draft_reply_map.insert(old_tid.clone(), reply_ref.clone());
                if let Some(quoted) = self.replying_to.clone() {
                    self.draft_reply_msgs.insert(old_tid.clone(), quoted);
                }
            } else {
                self.draft_reply_map.remove(&old_tid);
                self.draft_reply_msgs.remove(&old_tid);
            }
            self.draft_threads.insert(old_tid.clone());
        }
        let mentions_json = if text.trim().is_empty() || self.composer_mentions.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&self.composer_mentions).unwrap_or_default()
        };
        let now = crate::login::unix_now() as i64;
        self.persist_gui_db_write_async(worker::GuiDbWrite::SetDraft {
            thread_id: old_tid,
            text,
            reply_ref,
            mentions_json,
            updated_at: now,
        });
    }

    /// Nạp nháp của thread mới vào composer + reply banner (WaveA1).
    pub(super) fn load_draft_for(&mut self, thread_id: &str) {
        if let Some(text) = self.draft_map.get(thread_id).cloned() {
            self.input_message = text;
            self.composer_mentions = self
                .draft_mentions_map
                .get(thread_id)
                .cloned()
                .unwrap_or_default();
        } else {
            self.input_message.clear();
            self.composer_mentions.clear();
        }
        self.composer_prev_text = self.input_message.clone();
        if let Some(ref_id) = self.draft_reply_map.get(thread_id).cloned() {
            let found = {
                let messages = self
                    .threads
                    .iter()
                    .find(|t| t.id == thread_id)
                    .map(|t| t.messages.as_slice())
                    .unwrap_or(&[]);
                draft_reply_from_window(
                    messages,
                    &ref_id,
                    self.draft_reply_msgs.get(thread_id),
                )
            };
            self.replying_to = found;
            if self.replying_to.is_none() {
                self.draft_reply_map.remove(thread_id);
                self.draft_reply_msgs.remove(thread_id);
            }
        } else {
            self.replying_to = None;
        }
        self.dismissed_sticker_suggest_for.clear();
        self.composer_sticker_selected = None;
        self.dismissed_mention_suggest_for = None;
        self.composer_mention_selected = 0;
        self.composer_mention_follow_selection = false;
        self.composer_mention_last_query.clear();
        self.dismissed_emoji_suggest_for.clear();
        self.composer_emoji_selected = 0;
        self.composer_emoji_follow_selection = false;
        self.composer_emoji_last_query.clear();
        self.composer_focus_pending = false;
    }

    /// Background `LoadGroupHistory` for the selected thread unless one is already running.
    ///
    /// Called after `RefreshThreadsDone` delivers messages because a refresh can merge a stale
    /// `get-last-msgs` block into a thread already hydrated in this session, hiding stored rows.
    fn reload_selected_history(&mut self) {
        let Some(t) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        if t.id.is_empty()
            || self.hydrating_threads.contains(&t.id)
            || self.history_reached_start.contains(&t.id)
        {
            return;
        }
        let Some(tx) = WORKER_TX.get() else {
            return;
        };
        let sent = tx.send(WorkerCmd::LoadGroupHistory {
            group_id: t.id.clone(),
            is_group: t.is_group,
            have: t.messages.len(),
            user_initiated: false,
        });
        if sent.is_ok() {
            self.hydrating_threads.insert(t.id.clone());
        }
    }

    /// Đổi thread có giữ nháp: lưu cũ → đổi index → nạp mới (WaveA1).
    /// Returns false when a recording keeps the current chat open and asks first.
    /// Callers must not clear badges or set up a jump for the other chat in that case.
    pub(super) fn switch_thread_with_draft(&mut self, new_index: usize) -> bool {
        if new_index >= self.threads.len() {
            return false;
        }
        let old_tid = self
            .threads
            .get(self.selected_thread_index)
            .map(|t| t.id.clone())
            .unwrap_or_default();
        let new_tid = self.threads[new_index].id.clone();
        if old_tid == new_tid {
            self.selected_thread_index = new_index;
            if self.local_history_failed {
                self.local_history_request = None;
            }
            return true;
        }
        self.local_history_request = None;
        let recording_thread = self
            .voice_record_thread
            .as_deref()
            .unwrap_or(old_tid.as_str());
        if voice_thread_switch(self.voice_recorder.is_some(), recording_thread, &new_tid)
            == VoiceThreadSwitch::Confirm
        {
            self.pending_voice_switch = Some(new_tid);
            return false;
        }
        if let Some(em) = self.editing_message.take() {
            self.input_message = em.draft;
        }
        self.save_current_draft();
        park_thread_attachments(
            &mut self.parked_attachments,
            &old_tid,
            &mut self.pending_attachments,
        );
        self.selected_thread_index = new_index;
        self.pending_attachments =
            restore_thread_attachments(&mut self.parked_attachments, &new_tid);
        self.load_draft_for(&new_tid);
        self.filter_starred_only = false;
        self.force_scroll_to_bottom = true;
        self.chat_render_window = (new_tid, CHAT_RENDER_STEP);
        self.compact_session_memory();
        true
    }

    /// Keep long-running GUI heap usage flat by trimming inactive thread windows and capping caches.
    pub(crate) fn compact_session_memory(&mut self) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static DISK_PRUNED_ONCE: AtomicBool = AtomicBool::new(false);
        if !DISK_PRUNED_ONCE.swap(true, Ordering::Relaxed) {
            std::thread::spawn(|| {
                let _ = crate::storage_manager::prune_cache_to_budget(
                    crate::storage_manager::DEFAULT_CACHE_DISK_BUDGET,
                );
            });
        }
        let active_tid = self
            .threads
            .get(self.selected_thread_index)
            .map(|thread| thread.id.clone());
        for thread_id in crate::mem_compact::trim_inactive_threads(
            &mut self.threads,
            active_tid.as_deref(),
            80,
        ) {
            self.history_reached_start.remove(&thread_id);
        }
        crate::mem_compact::cap_hash_map(&mut self.link_metadata_cache, 192, None);
        crate::mem_compact::cap_hash_map(&mut self.composer_sticker_cache, 48, None);
        crate::mem_compact::cap_hash_map(&mut self.sticker_pack_items, 16, None);
        crate::mem_compact::cap_hash_map(&mut self.group_members_map, 48, active_tid.as_ref());
        crate::mem_compact::cap_hash_map(&mut self.group_stats_cache, 24, active_tid.as_ref());
        crate::mem_compact::cap_hash_map(&mut self.edit_history_cache, 48, None);
        crate::mem_compact::cap_hash_map(&mut self.failed_stickers, 384, None);
        crate::mem_compact::cap_hash_map(&mut self.map_textures, 16, None);
        crate::mem_compact::cap_hash_map(&mut self.failed_maps, 96, None);
        crate::mem_compact::cap_hash_map(&mut self.polls, 96, None);
        crate::mem_compact::cap_hash_map(&mut self.user_online_map, 384, None);
        crate::mem_compact::cap_hash_map(&mut self.doc_preview_errors, 96, None);
        if self.doc_viewer.is_none() {
            self.doc_viewer_textures = None;
        }
        self.notified_msg_ids.trim_to(2048);
        crate::zproto_host::release_compiled_cache();
        crate::mem_compact::trim_process_memory(false);
    }

    /// Evict unprotected cached textures down to `target_budget` bytes when idle or locked.
    pub(crate) fn shrink_idle_textures(&mut self, target_budget: u64) {
        let evicted = self
            .texture_lru
            .shrink_to_budget(target_budget, &self.last_frame_textures);
        for key in evicted {
            self.sticker_textures.remove(&key);
        }
        if self.sticker_textures.capacity() > 64
            && self.sticker_textures.capacity() > self.sticker_textures.len() * 4
        {
            self.sticker_textures.shrink_to_fit();
        }
    }

    pub(super) fn load_selected_local_history(&mut self) {
        if !self.is_logged_in {
            return;
        }
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        let Some(worker) = WORKER_TX.get() else {
            return;
        };
        let epoch = crate::account_manager::account_epoch();
        if self
            .local_history_request
            .as_ref()
            .is_some_and(|r| r.targets(&self.user_uin, &thread.id, epoch))
        {
            return;
        }
        self.local_history_sequence = self.local_history_sequence.wrapping_add(1);
        let request = LocalHistoryRequest::new(
            &self.user_uin,
            &thread.id,
            epoch,
            self.local_history_sequence,
        );
        if worker.send(WorkerCmd::LoadLocalHistory(request.clone())).is_ok() {
            self.local_history_request = Some(request);
            self.local_history_failed = false;
        }
    }

    /// Tải lại badge nháp + list reminder từ DB acc hiện tại (WaveA1).
    pub(super) fn refresh_draft_reminder_cache(&mut self) {
        let db = crate::store::db_path_for_account(&self.user_uin);
        if let Ok(store) = crate::store::MessageStore::open(&db) {
            self.draft_threads = store.list_draft_threads().into_iter().collect();
            self.reminder_items = store.list_reminders();
            for tid in self.draft_threads.clone() {
                if !self.draft_map.contains_key(&tid) {
                    if let Some(d) = store.get_draft(&tid) {
                        if !d.text.is_empty() {
                            self.draft_map.insert(tid.clone(), d.text);
                            if !d.mentions_json.trim().is_empty() {
                                if let Ok(ms) = serde_json::from_str::<
                                    Vec<crate::chat::ComposerMention>,
                                >(&d.mentions_json)
                                {
                                    if !ms.is_empty() {
                                        self.draft_mentions_map.insert(tid.clone(), ms);
                                    }
                                }
                            }
                        }
                        if !d.reply_ref.is_empty() {
                            self.draft_reply_map.insert(tid, d.reply_ref);
                        }
                    }
                }
            }
        } else {
            self.draft_threads.clear();
            self.reminder_items.clear();
        }
    }

    fn open_desk_message(
        &mut self, ctx: &egui::Context, cid: &str, mid: &str, intent: citilap_desk::MessageIntent,
    ) -> Result<(), &'static str> {
        use citilap_desk::MessageIntent;
        let missing = "Không xác định được đúng tin trong Zalo gốc. Hãy tải thêm lịch sử rồi thử lại.";
        let reference = self.citilap_desk.native_message_reference(cid, mid).ok_or(missing)?;
        let peer = self.citilap_desk.resolve_peer(self.is_logged_in, &self.user_uin,
            self.account_switch_in_flight, self.active_call.is_some(), &self.settings.hidden_threads, true)
            .map_err(|reason| reason.vietnamese_message())?;
        let mut candidates = self.threads.iter().enumerate().filter(|(_, t)| t.id == peer.partner_id);
        let (index, thread) = candidates.next().ok_or(missing)?;
        if candidates.next().is_some() || thread.is_group != peer.is_group || thread.presentation.hidden {
            return Err(missing);
        }
        let idx = crate::message_navigation::unique_reference_index(&thread.messages, &reference).ok_or(missing)?;
        let msg = thread.messages[idx].clone();
        if crate::chat::is_vanished_message(&msg) || msg.id.is_empty() { return Err(missing); }
        if self.editing_message.is_some() || self.forward_msg.is_some() {
            return Err("Hãy hoàn tất thao tác đang mở trong Zalo gốc trước.");
        }
        if !self.switch_thread_with_draft(index) {
            return Err("Hãy hoàn tất ghi âm trước khi chuyển hội thoại.");
        }
        self.citilap_desk.mode = citilap_desk::DeskWorkspaceMode::ZaloNative;
        self.focus_loaded_message(&peer.partner_id, reference);
        match intent {
            MessageIntent::Reply => {
                self.replying_to = Some(msg);
                self.composer_focus_pending = true;
            }
            MessageIntent::Forward => {
                self.forward_msg = Some(msg);
                self.forward_filter.clear();
                self.forward_tab = 0;
                self.forward_category = None;
                self.forward_selected_ids.clear();
                self.forward_note.clear();
            }
            MessageIntent::Menu => {
                messages::open_bubble_context_menu(ctx, format!("{}_{}", msg.id, msg.ts),
                    ctx.pointer_hover_pos().unwrap_or(ctx.content_rect().center()), idx, ctx.input(|i| i.time));
            }
        }
        ctx.request_repaint();
        Ok(())
    }

    fn focus_loaded_message(&mut self, thread_id: &str, reference: String) {
        self.force_scroll_to_bottom = false;
        self.filter_starred_only = false;
        self.in_chat_search_open = false;
        self.in_chat_search_query.clear();
        self.quote_jump = Some(QuoteJump {
            thread_id: thread_id.to_string(),
            reference,
            highlight_until: std::time::Instant::now() + std::time::Duration::from_secs(5),
            scroll_pending: true,
        });
    }

    /// Nhảy tới tin của reminder (đổi thread giữ nháp + QuoteJump highlight) (WaveA1).
    pub(super) fn jump_to_reminder(&mut self, thread_id: &str, msg_id: &str) {
        let idx = match self.threads.iter().position(|t| t.id == thread_id) {
            Some(i) => i,
            None => {
                self.show_toast("Hội thoại của tin nhắc không còn trong danh sách");
                return;
            }
        };
        let reference = msg_id.to_string();
        let has_msg = self.threads[idx]
            .messages
            .iter()
            .any(|m| crate::message_navigation::message_matches_reference(m, &reference));
        if !self.switch_thread_with_draft(idx) {
            return;
        }
        if apply_reminder_jump_outcome(&mut self.reminder_due_pending, thread_id, msg_id, has_msg) {
            let db = crate::store::db_path_for_account(&self.user_uin);
            if let Ok(mut st) = crate::store::MessageStore::open(&db) {
                let _ = st.complete_due_reminder_target(thread_id, msg_id);
            }
            self.refresh_draft_reminder_cache();
            self.focus_loaded_message(thread_id, reference);
        } else {
            self.load_selected_local_history();
            self.show_toast("Chưa tải tin nhắn gốc — hãy tải thêm lịch sử rồi thử lại.");
        }
    }

    /// Hand the worker's poll timer the thread ids/names it maps incoming messages onto.
    fn publish_known_threads(&self) {
        if let Ok(mut known) = KNOWN_THREADS.lock() {
            *known = (
                self.user_uin.clone(),
                self.active_account_epoch,
                self.threads
                    .iter()
                    .map(|t| (t.id.clone(), t.name.clone(), t.is_group))
                    .collect(),
            );
        }
    }
    /// Rebuild `VANISH_THREADS` from the current RAM threads (gui.rs:875).
    /// Called after account switch / hydrate / ThreadsUpdated replace, and to
    /// clear on logout / wipe. Keep in `gui.rs` (not worker) so GUI and sweep
    /// always agree on the watched set.
    fn refresh_vanish_watch(&self) {
        if let Ok(mut watch) = VANISH_THREADS.lock() {
            *watch = (
                self.user_uin.clone(),
                self.active_account_epoch,
                self.threads
                    .iter()
                    .filter(|t| t.vanish.as_ref().is_some_and(|v| v.enabled()))
                    .map(|t| t.id.clone())
                    .collect(),
            );
        }
    }

    /// Build a `uid -> display_name` lookup for resolving actor/target names in group control events.
    fn build_group_event_name_map(&self, thread_id: &str) -> HashMap<String, String> {
        let mut names: HashMap<String, String> = HashMap::new();
        if let Some(members) = self.group_members_map.get(thread_id) {
            for m in members {
                if !m.id.is_empty() && !m.name.trim().is_empty() && m.name != m.id {
                    names.insert(m.id.clone(), m.name.clone());
                }
            }
        }
        if let Some(t) = self.threads.iter().find(|t| t.id == thread_id) {
            for m in &t.presentation.members {
                if !m.id.is_empty() && !m.name.trim().is_empty() && m.name != m.id {
                    names.entry(m.id.clone()).or_insert_with(|| m.name.clone());
                }
            }
            for m in &t.messages {
                if let Some(uid) = crate::chat::sidebar_sender_id(m) {
                    if !m.sender.trim().is_empty() && m.sender != uid {
                        names.entry(uid).or_insert_with(|| m.sender.clone());
                    }
                }
            }
        }
        for t in &self.threads {
            if !t.is_group && !t.id.is_empty() && !t.name.trim().is_empty() && t.name != t.id {
                names.entry(t.id.clone()).or_insert_with(|| t.name.clone());
            }
        }
        if !self.user_uin.is_empty() && !self.user_name.trim().is_empty() {
            names
                .entry(self.user_uin.clone())
                .or_insert_with(|| self.user_name.clone());
        }
        names
    }

    /// Apply a batch of `act_type == "group"` control events: append deduplicated system notices
    /// to matching group timelines, persist them to SQLite without bumping unread counts, and
    /// live-sync cached group members, titles, and board pins.
    fn apply_group_control_events(&mut self, events: Vec<crate::chat::GroupControlEvent>) {
        let my_uid = self.user_uin.clone();
        let fallback_ts_ms = (crate::login::unix_now() * 1000) as i64;
        let selected_tid = self
            .threads
            .get(self.selected_thread_index)
            .map(|t| t.id.clone());
        let mut delta_threads: Vec<Thread> = Vec::new();
        let mut members_to_refresh: Vec<String> = Vec::new();
        let mut threads_changed = false;
        let mut refresh_active_board = false;

        for ev in events {
            let Some(tidx) = self.threads.iter().position(|t| {
                t.is_group && crate::chat::canonical_group_id(&t.id) == ev.group_id
            }) else {
                continue;
            };
            let tid = self.threads[tidx].id.clone();
            let names = self.build_group_event_name_map(&tid);

            if ev.act == "update"
                && !ev.group_name.is_empty()
                && self.threads[tidx].name != ev.group_name
            {
                self.threads[tidx].name = ev.group_name.clone();
                threads_changed = true;
            }

            if matches!(
                ev.act.as_str(),
                "join" | "leave" | "remove_member" | "block_member" | "add_admin" | "remove_admin"
            ) {
                let delta = apply_group_event_to_member_list(
                    &mut self.threads[tidx].presentation.members,
                    &ev,
                    &names,
                );
                if let Some(cached) = self.group_members_map.get_mut(&tid) {
                    apply_group_event_to_member_list(cached, &ev, &names);
                }
                if let Some(count) = self.threads[tidx].presentation.member_count {
                    let next = if delta >= 0 {
                        count.saturating_add(delta as u64)
                    } else {
                        count.saturating_sub(delta.unsigned_abs())
                    };
                    self.threads[tidx].presentation.member_count = Some(next);
                }
                if !members_to_refresh.contains(&tid) {
                    members_to_refresh.push(tid.clone());
                }
                threads_changed = true;
            }

            if matches!(
                ev.act.as_str(),
                "new_pin_topic" | "unpin_topic" | "update_board" | "update_topic"
            ) && selected_tid.as_deref() == Some(tid.as_str())
            {
                refresh_active_board = true;
            }

            let was_disbanded = self.threads[tidx].presentation.group_exit_reason
                == Some(crate::chat::GroupExitReason::Disbanded);
            if crate::chat::apply_group_exit_reason_for_event(
                &mut self.threads[tidx].presentation,
                &ev,
                &my_uid,
            ) {
                threads_changed = true;
            }
            if was_disbanded
                && crate::chat::classify_self_group_exit_reason(&ev, &my_uid).is_some()
            {
                continue;
            }

            let Some(notice_text) =
                crate::chat::format_group_control_event_notice(&ev, &my_uid, &names)
            else {
                continue;
            };
            let ts_ms = if ev.ts_ms > 0 {
                ev.ts_ms
            } else {
                fallback_ts_ms
            };
            let mut ev_for_id = ev.clone();
            ev_for_id.ts_ms = ts_ms;
            let msg_id = crate::chat::group_control_event_msg_id(&ev_for_id);

            let t = &mut self.threads[tidx];
            let is_disband = crate::chat::is_group_disband_event(&ev);
            if t.messages.iter().any(|m| {
                m.id == msg_id
                    || (is_disband
                        && m.kind == crate::message_model::MessageKind::System
                        && m.text == notice_text)
            }) {
                continue;
            }
            let mut msg = ChatMessage {
                id: msg_id,
                kind: crate::message_model::MessageKind::System,
                sender: String::new(),
                text: notice_text.clone(),
                time: crate::clock::message_time(ts_ms),
                is_outgoing: false,
                ts: ts_ms,
                ..Default::default()
            };
            msg.wire_ref.original_type =
                Some(serde_json::Value::String("chat.system".into()));
            let insert_pos = t
                .messages
                .iter()
                .rposition(|m| crate::clock::normalize_ts_ms(m.ts) <= ts_ms)
                .map(|idx| idx + 1)
                .unwrap_or(0);
            t.messages.insert(insert_pos, msg.clone());
            if ts_ms >= crate::clock::normalize_ts_ms(t.presentation.last_message_ts) {
                t.preview = notice_text;
                t.time = msg.time.clone();
                t.refresh_sidebar_presentation();
            }
            delta_threads.push(t.delta_clone(vec![msg]));
            threads_changed = true;
        }

        if !delta_threads.is_empty() {
            self.persist_message_delta_async(delta_threads);
        }
        if threads_changed {
            self.thread_list_cache = None;
            self.persist_threads_async();
        }
        if refresh_active_board {
            self.maybe_refresh_board_pins(true);
        }
        if let Some(wtx) = WORKER_TX.get() {
            for group_id in members_to_refresh {
                self.fetching_group_members.insert(group_id.clone());
                let _ = wtx.send(WorkerCmd::FetchGroupMembers { group_id });
            }
        }
    }

    /// Re-read the pinned board of the open thread, throttled to once per 30s unless `force`.
    fn maybe_refresh_board_pins(&mut self, force: bool) {
        if !self.is_logged_in || self.account_switch_in_flight {
            return;
        }
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        let thread_id = thread.id.clone();
        let is_group = thread.is_group;
        if thread_id.is_empty() {
            return;
        }
        let now = crate::login::unix_now();
        if !force {
            if let Some(&last) = self.board_pins_fetched_at.get(&thread_id) {
                if now.saturating_sub(last) < 30 {
                    return;
                }
            }
        }
        self.board_pins_fetched_at.insert(thread_id.clone(), now);
        if let Some(wtx) = WORKER_TX.get() {
            let _ = wtx.send(WorkerCmd::RefreshBoardPins {
                epoch: self.active_account_epoch,
                thread_id: thread_id.clone(),
                is_group,
            });
        }
        if is_group {
            self.maybe_refresh_group_polls(force);
        }
    }

    /// Re-read group polls from `/api/board/list`, throttled to once per 30s unless `force`.
    pub(super) fn maybe_refresh_group_polls(&mut self, force: bool) {
        if !self.is_logged_in || self.account_switch_in_flight {
            return;
        }
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        if !thread.is_group || thread.id.is_empty() {
            return;
        }
        let group_id = thread.id.clone();
        let now = crate::login::unix_now();
        if !force {
            if let Some(&last) = self.group_polls_fetched_at.get(&group_id) {
                if now.saturating_sub(last) < 30 {
                    return;
                }
            }
        }
        self.group_polls_fetched_at.insert(group_id.clone(), now);
        if let Some(wtx) = WORKER_TX.get() {
            let _ = wtx.send(WorkerCmd::FetchGroupPolls {
                epoch: self.active_account_epoch,
                group_id,
            });
        }
    }

    fn persist_threads_async(&self) {
        self.publish_known_threads();
        if self.account_switch_in_flight || !crate::account_manager::is_safe_uin(&self.user_uin) {
            return;
        }
        let summaries: Vec<Thread> = self.threads.iter().map(Thread::summary_clone).collect();
        if let Some(wtx) = WORKER_TX.get() {
            let _ = wtx.send(WorkerCmd::PersistThreadSummaries {
                uin: self.user_uin.clone(),
                epoch: self.active_account_epoch,
                wipe_gen: self.local_wipe_gen,
                summaries,
            });
        }
    }

    pub(super) fn persist_message_delta_async(&self, threads: Vec<Thread>) {
        if threads.is_empty()
            || self.account_switch_in_flight
            || !crate::account_manager::is_safe_uin(&self.user_uin)
        {
            return;
        }
        if let Some(wtx) = WORKER_TX.get() {
            let _ = wtx.send(WorkerCmd::PersistMessageDelta {
                uin: self.user_uin.clone(),
                epoch: self.active_account_epoch,
                wipe_gen: self.local_wipe_gen,
                threads,
                with_user_state: true,
            });
        }
    }

    pub(super) fn delete_local_thread_async(&self, thread_id: &str) {
        if thread_id.is_empty()
            || self.account_switch_in_flight
            || !crate::account_manager::is_safe_uin(&self.user_uin)
        {
            return;
        }
        if let Some(wtx) = WORKER_TX.get() {
            let _ = wtx.send(WorkerCmd::DeleteLocalThread {
                uin: self.user_uin.clone(),
                epoch: self.active_account_epoch,
                wipe_gen: self.local_wipe_gen,
                thread_id: thread_id.to_owned(),
            });
        }
    }

    pub(super) fn persist_gui_db_write_async(&self, op: worker::GuiDbWrite) {
        enqueue_gui_db_write(
            &self.user_uin,
            self.active_account_epoch,
            self.local_wipe_gen,
            self.account_switch_in_flight,
            op,
        );
    }
    /// Chạy script on_message/on_keyword cho các tin mới (worker thread, không block UI).
    /// Chỉ script đúng thread + đúng trigger mới chạy; outbox drain qua WorkerCmd::SendMessage.
    fn run_message_scripts(
        db: &str,
        _uin: &str,
        thread_id: &str,
        snapshot: &[Thread],
        fresh: &[ChatMessage],
        tx: &std::sync::mpsc::Sender<GuiEvent>,
    ) {
        let store = match crate::store::MessageStore::open(db) {
            Ok(s) => s,
            Err(_) => return,
        };
        let scripts = store.list_thread_scripts(thread_id);
        if scripts.is_empty() {
            return;
        }
        for s in scripts.iter().filter(|s| s.enabled) {
            let kind = crate::thread_script::parse_trigger(&s.trigger, &s.trigger_arg);
            for m in fresh {
                if !crate::thread_script::trigger_fires_on_message(&kind, &m.text) {
                    continue;
                }
                let ev = crate::thread_script::ScriptEvent::message(&m.text, &m.sender);
                match crate::thread_script::run_script(db, snapshot, thread_id, s, &ev) {
                    Ok(out) => {
                        for o in out.outbox {
                            if let Some(wtx) = WORKER_TX.get() {
                                // Tái dùng SendMessage có sẵn; is_group suy từ snapshot.
                                let is_group = snapshot
                                    .iter()
                                    .find(|t| t.id == o.thread_id)
                                    .map(|t| t.is_group)
                                    .unwrap_or(false);
                                let _ = wtx.send(WorkerCmd::SendMessage {
                                    to_id: o.thread_id.clone(),
                                    text: o.text.clone(),
                                    is_group,
                                    mentions: Vec::new(),
                                });
                            }
                        }
                        for t in out.toasts {
                            let _ = tx.send(GuiEvent::ScriptToast {
                                thread_id: thread_id.to_string(),
                                message: t,
                            });
                        }
                        if !out.output.is_empty() {
                            let _ = tx.send(GuiEvent::ScriptToast {
                                thread_id: thread_id.to_string(),
                                message: format!("⚙️ {}: {}", s.name, out.output),
                            });
                        }
                        let _ = tx.send(GuiEvent::ScriptLogsUpdated {
                            thread_id: thread_id.to_string(),
                        });
                    }
                    Err(e) => {
                        crate::thread_script::persist_error_log(db, thread_id, &s.name, &e.to_string());
                        let _ = tx.send(GuiEvent::ScriptLogsUpdated {
                            thread_id: thread_id.to_string(),
                        });
                    }
                }
            }
        }
    }


    /// Lưu ngay mọi ghi chú nhóm đang treo debounce (không chờ đủ ~1s).
    /// Gọi khi đổi nhóm / nhận merge / đóng drawer, để không mất chữ đã gõ.
    /// Chạy đồng bộ trên UI thread: 1 UPDATE SQLite nhỏ, rẻ như autosave.
    fn flush_group_note_pending(&mut self) {
        if self.group_note_edited_at.is_empty() {
            return;
        }
        let ids: Vec<String> = self.group_note_edited_at.keys().cloned().collect();
        for tid in ids {
            let draft = self.group_note_drafts.get(&tid).cloned().unwrap_or_default();
            let db = crate::store::db_path_for_account(&self.user_uin);
            if let Ok(mut st) = crate::store::MessageStore::open(&db) {
                if st.set_group_note(&tid, &draft, chrono::Local::now().timestamp()).is_ok() {
                    let saved_at =
                        crate::clock::message_time(chrono::Local::now().timestamp_millis());
                    self.group_note_saved_label.insert(tid.clone(), format!("Đã lưu {saved_at}"));
                    self.group_note_edited_at.remove(&tid);
                }
            }
        }
    }

    /// Activate the application lock screen and close transient modals, popovers, and viewers.
    ///
    /// Publishes the lock state so banners queued before the transition are
    /// masked before they are sent.
    pub(super) fn lock_now(&mut self, ctx: &egui::Context) {
        self.app_locked = true;
        self.invalidate_screenshot_capture();
        self.clear_pending_attachments();
        self.pending_unpin_confirm = None;
        crate::os_notify::set_app_lock_state(
            true,
            self.app_lock_config.hide_notifications_when_locked,
        );
        self.incoming_popup = None;
        self.toast_notice = None;
        self.toast_reveal_path = None;
        self.settings_modal_open = false;
        self.contacts_view_open = false;
        self.feed_modal_open = false;
        self.saved_modal_open = false;
        self.profile_menu_open = false;
        self.account_profile_modal_open = false;
        self.account_profile_loading = false;
        self.sync_popover_open = false;
        self.sync_btn_rect = None;
        self.wipe_confirm_open = false;
        self.logout_confirm_open = false;
        self.phone_modal_open = false;
        self.schedule_modal_open = false;
        self.reminder_modal_open = false;
        self.remind_custom_open = false;
        self.folder_modal_open = false;
        self.update_modal_open = false;
        self.dev_panel_open = false;
        self.image_viewer = None;
        self.image_print_modal = None;
        self.map_viewer = None;
        self.video_player = None;
        self.doc_viewer = None;
        self.doc_viewer_textures = None;
        self.forward_msg = None;
        self.forward_selected_ids.clear();
        self.forward_note.clear();
        self.reactions_dialog = None;
        self.pending_delete_thread = None;
        self.pending_leave_group = None;
        self.editing_message = None;
        self.edit_history_open = None;
        self.remind_pick_msg = None;
        self.remind_custom_error = None;
        self.vanish_picker_open = false;
        self.sticker_picker_open = false;
        self.sticker_picker_last_rect = None;
        self.in_chat_search_open = false;
        self.unlocked_hidden_threads.clear();
        self.hidden_pin_modal = None;
        self.hidden_pin_search_cache = (String::new(), false);
        self.app_lock_ui.clear_sensitive_on_lock();
        self.compact_session_memory();
        self.shrink_idle_textures(4 * 1024 * 1024);
        crate::mem_compact::trim_process_memory(true);
        ctx.request_repaint();
    }

    pub(super) fn is_thread_hidden(&self, tid: &str, presentation_hidden: bool) -> bool {
        self.settings.hidden_threads.contains(tid) || presentation_hidden
    }

    pub(super) fn is_thread_archived(&self, tid: &str, is_group: bool) -> bool {
        self.archived_state.is_archived(tid, is_group)
    }

    pub(super) fn begin_archived_thread_toggle(
        &mut self,
        tid: &str,
        is_group: bool,
        archive: bool,
    ) -> (bool, u64) {
        let res = self.archived_state.begin_toggle(tid, is_group, archive);
        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
        self.thread_list_cache = None;
        res
    }

    pub(super) fn restore_split_priority_inbox_for_uin(&mut self, uin: Option<&str>) {
        let effective = crate::chat::resolve_split_priority_inbox_for_uin(
            uin,
            &self.settings.split_priority_inbox_by_uin,
        );
        if self.settings.split_priority_inbox != effective {
            self.settings.split_priority_inbox = effective;
            if !effective && self.thread_filter == ThreadFilter::Other {
                self.thread_filter = ThreadFilter::All;
            }
            self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
            self.thread_list_cache = None;
        }
    }

    pub(super) fn is_thread_stranger(&self, t: &Thread) -> bool {
        crate::chat::is_stranger_thread(t, &self.friend_ids, &self.send2me_id, &self.user_uin)
    }

    pub(super) fn reset_archived_chat_state(&mut self, next_uin: Option<&str>) {
        self.archived_state.reset();
        self.split_priority_state.reset();
        self.settings.split_priority_inbox = crate::chat::resolve_split_priority_inbox_for_uin(
            next_uin,
            &self.settings.split_priority_inbox_by_uin,
        );
        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
        if self.thread_filter == ThreadFilter::Other {
            self.thread_filter = ThreadFilter::All;
        }
        self.thread_list_cache = None;
    }

    pub(super) fn on_split_priority_inbox_toggled(&mut self, enabled: bool, previous: bool) {
        if !enabled && self.thread_filter == ThreadFilter::Other {
            self.thread_filter = ThreadFilter::All;
        }
        if !self.user_uin.is_empty() {
            self.settings
                .split_priority_inbox_by_uin
                .insert(self.user_uin.clone(), enabled);
        }
        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
        self.thread_list_cache = None;
        self.settings.save();
        if self.is_logged_in && !self.user_uin.is_empty() {
            let (rollback_target, op_seq) = self.split_priority_state.begin_toggle(previous);
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SetSplitPriorityInbox {
                    uin: self.user_uin.clone(),
                    activation_gen: crate::account_manager::account_epoch(),
                    enabled,
                    previous: rollback_target,
                    op_seq,
                });
            }
        }
    }

    pub(super) fn is_thread_hidden_locked(
        &self,
        tid: &str,
        presentation_hidden: bool,
    ) -> bool {
        self.settings.has_hidden_chat_pin()
            && self.is_thread_hidden(tid, presentation_hidden)
            && !self.unlocked_hidden_threads.contains(tid)
    }

    pub(super) fn open_hidden_pin_modal(&mut self, action: HiddenPinAction) {
        self.hidden_pin_modal = Some(HiddenPinModalState {
            action,
            current_pin: String::new(),
            new_pin: String::new(),
            confirm_pin: String::new(),
            error: None,
            focus_pending: true,
        });
    }

    pub(super) fn apply_hide_thread(&mut self, tid: String, is_group: bool, hide: bool) {
        if hide {
            self.settings.hidden_threads.insert(tid.clone());
            self.unlocked_hidden_threads.remove(&tid);
            if self.settings.has_hidden_chat_pin() {
                self.show_toast("🙈 Đã ẩn trò chuyện (nhập mã PIN vào ô Tìm kiếm để mở lại)");
            } else {
                self.show_toast("🙈 Đã ẩn trò chuyện (gõ tên vào ô Tìm kiếm để mở lại)");
            }
        } else {
            self.settings.hidden_threads.remove(&tid);
            self.unlocked_hidden_threads.remove(&tid);
            self.show_toast("Đã bỏ ẩn trò chuyện");
        }
        if let Some(th) = self.threads.iter_mut().find(|t| t.id == tid) {
            th.presentation.hidden = hide;
        }
        if hide {
            let cur_is_tid = self
                .threads
                .get(self.selected_thread_index)
                .is_some_and(|t| t.id == tid);
            if cur_is_tid {
                if let Some(next_idx) = self.threads.iter().position(|t| {
                    t.id != tid && !self.settings.hidden_threads.contains(&t.id) && !t.presentation.hidden
                }) {
                    self.switch_thread_with_draft(next_idx);
                }
            }
        }
        self.thread_list_cache = None;
        self.settings.save();
        self.persist_threads_async();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::HideThread {
                thread_id: tid,
                is_group,
                hide,
            });
        }
    }

    pub(super) fn check_search_query_matches_hidden_pin(&mut self, query: &str) -> bool {
        if !self.settings.has_hidden_chat_pin() {
            return false;
        }
        if query.len() != 4 || !query.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        if self.hidden_pin_search_cache.0 != query {
            let matched = crate::app_lock::verify_hidden_pin_digest(
                query,
                &self.settings.hidden_chat_pin_salt,
                &self.settings.hidden_chat_pin_hash,
            );
            self.hidden_pin_search_cache = (query.to_string(), matched);
        }
        self.hidden_pin_search_cache.1
    }

    /// Evaluate in-memory lock preconditions before checking saved credentials on disk.
    fn try_trigger_lock(&mut self, ctx: &egui::Context) -> bool {
        if self.app_locked || !self.app_lock_config.enabled {
            return false;
        }
        let has_creds = crate::account_manager::has_any_saved_credentials();
        if should_trigger_lock_with_creds(&self.app_lock_config, self.app_locked, has_creds) {
            self.lock_now(ctx);
            true
        } else {
            false
        }
    }

    /// Return whether the window is effectively focused (always false while locked or backgrounded).
    pub(super) fn effective_window_focused(&self, ctx: &egui::Context) -> bool {
        if !combine_effective_focus(ctx.input(|i| i.focused), self.app_locked) {
            return false;
        }
        #[cfg(target_os = "windows")]
        if self.win_hwnd != 0 && !win32_frameless::is_window_truly_foreground(self.win_hwnd) {
            return false;
        }
        true
    }

    /// Return whether notification previews and toast text must be masked while locked.
    pub(super) fn should_mask_notifications(&self) -> bool {
        self.app_locked && self.app_lock_config.hide_notifications_when_locked
    }

    /// Return `(title, body, avatar_url)` masked according to `self.should_mask_notifications()`.
    fn mask_notification_payload(
        &self,
        title: &str,
        body: &str,
        avt_url: Option<String>,
        unread_count: usize,
    ) -> (String, String, Option<String>) {
        mask_chat_notification_payload(
            self.should_mask_notifications(),
            title,
            body,
            avt_url,
            unread_count,
        )
    }

    /// Mask a transient toast message when lock-screen notification hiding is active.
    fn mask_toast_if_locked(&self, fallback: &str, text: String) -> String {
        crate::app_lock::mask_toast_text(
            self.app_locked,
            self.app_lock_config.hide_notifications_when_locked,
            fallback,
            text,
        )
    }

    /// Clear the open map viewer modal and all cached map preview textures/states.
    pub(super) fn clear_map_cache_and_viewer(&mut self) {
        self.map_viewer = None;
        self.map_textures.clear();
        self.loading_maps.clear();
        self.failed_maps.clear();
    }

    fn start_backup_operation(
        &mut self,
        status: &str,
        command: impl FnOnce(std::sync::Arc<BackupOperation>) -> WorkerCmd,
    ) {
        let operation = std::sync::Arc::new(BackupOperation {
            account_id: self.user_uin.clone(),
            cancelled: Default::default(),
        });
        if WORKER_TX
            .get()
            .is_some_and(|tx| tx.send(command(operation.clone())).is_ok())
        {
            self.backup_operation = Some(operation);
            self.backup_status = status.into();
        } else {
            self.backup_status = "Không thể khởi động tác vụ sao lưu".into();
        }
    }

    fn matches_backup_operation(&self, operation: &std::sync::Arc<BackupOperation>) -> bool {
        self.is_logged_in
            && self.user_uin == operation.account_id
            && self.user_uin == crate::account_manager::active_uin()
            && self
                .backup_operation
                .as_ref()
                .is_some_and(|pending| std::sync::Arc::ptr_eq(pending, operation))
    }

    fn reset_backup_ui(&mut self) {
        if let Some(operation) = self.backup_operation.take() {
            operation.cancel();
        }
        self.backup_key = zeroize::Zeroizing::new(String::new());
        self.backup_file = None;
        self.backup_status.clear();
    }

    /// Reset UI session state shared across normal logout and forgot-passcode sign-out.
    fn reset_session_ui_after_logout(&mut self) {
        let prev_uin = self.user_uin.clone();
        self.invalidate_screenshot_capture();
        self.clear_pending_attachments();
        self.pending_unpin_confirm = None;
        self.reset_backup_ui();
        self.phone_sync_progress = 0.0;
        self.phone_sync_status.clear();
        self.phone_sync_last_report = None;
        set_backup_media_scope("");
        self.image_viewer = None;
        self.image_print_modal = None;
        self.is_logged_in = false;
        self.account_switch_in_flight = false;
        self.clear_map_cache_and_viewer();
        self.settings.switch_account_preferences(
            Some(&prev_uin),
            "",
            crate::login::unix_now() as i64,
        );
        self.user_name.clear();
        self.user_uin.clear();
        self.user_avatar = None;
        crate::account_manager::set_active_uin("");
        self.active_account_epoch = crate::account_manager::account_epoch();
        self.local_wipe_gen = worker::storage_wipe_gen();
        self.settings.save();
        self.background_unread.clear();
        self.threads.clear();
        self.friend_ids.clear();
        self.send2me_id.clear();
        self.unread_counts.clear();
        self.reaction_unread_counts.clear();
        self.notified_msg_ids.clear();
        self.last_sent_seen.clear();
        self.cancel_voice_recording();
        self.voice_player = None;
        self.voice_loading_msg_id = None;
        if let Ok(mut watch) = VANISH_THREADS.lock() {
            *watch = (String::new(), 0, Vec::new());
        }
        self.selected_thread_index = 0;
        self.local_history_request = None;
        self.local_history_failed = false;
        self.unlocked_hidden_threads.clear();
        self.hidden_pin_modal = None;
        self.hidden_pin_search_cache = (String::new(), false);
        self.reset_archived_chat_state(None);
        self.reset_qr_loading("Đang xin mã QR mới…");
        self.status_msg = "Đã đăng xuất".into();
        // Đăng xuất → cache nhóm không còn giá trị.
        self.group_note_drafts.clear();
        self.board_pins_by_thread.clear();
        self.board_pins_fetched_at.clear();
        self.polls.clear();
        self.group_polls_by_thread.clear();
        self.group_polls_fetched_at.clear();
        self.poll_detail_modal = None;
        self.create_poll_modal = None;
        self.group_note_loaded.clear();
        self.group_note_edited_at.clear();
        self.group_note_save_retry_at.clear();
        self.group_note_saved_label.clear();
        self.group_watch_inputs.clear();
        self.group_watch_cache.clear();
        self.group_stats_cache.clear();
        self.doc_previews.clear();
        self.doc_preview_blobs.clear();
        self.doc_preview_thumbs.clear();
        self.doc_viewer_textures = None;
        self.script_list_cache.clear();
        self.script_editing_id = None;
        self.script_output.clear();
        self.group_note_loading.clear();
        self.group_note_load_error.clear();
        self.group_stats_loading.clear();
        self.group_summary_pending = None;
        self.group_jump_pending = None;
        self.saved_items.clear();
        self.scheduled_items.clear();
        self.clear_pending_texture_uploads();
        self.incoming_popup = None;
        self.reaction_inbox = crate::reactions::ReactionInbox::default();
        self.publish_known_threads();
    }

    /// Send a `seenv2` read receipt for `target` once per `(thread_id, gmi)`.
    fn dispatch_seen_receipt_target(&mut self, target: crate::chat::SeenReceiptTarget) {
        if self.settings.block_seen || target.gmi.is_empty() {
            return;
        }
        if self
            .last_sent_seen
            .get(&target.thread_id)
            .is_some_and(|prev| prev == &target.gmi)
        {
            return;
        }
        if self.last_sent_seen.len() > 2048 {
            self.last_sent_seen.clear();
        }
        self.last_sent_seen
            .insert(target.thread_id.clone(), target.gmi.clone());
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::SendSeen { target });
        }
    }

    /// Build and dispatch a `seenv2` read receipt for `thread_idx` when not PIN-locked.
    pub(super) fn maybe_send_seen_receipt(&mut self, thread_idx: usize) {
        if self.settings.block_seen {
            return;
        }
        let Some((tid, hidden)) = self
            .threads
            .get(thread_idx)
            .map(|t| (t.id.clone(), t.presentation.hidden))
        else {
            return;
        };
        if self.is_thread_hidden_locked(&tid, hidden) {
            return;
        }
        let Some(target) = self
            .threads
            .get(thread_idx)
            .and_then(|t| crate::chat::seen_receipt_target_for_thread(t, &self.user_uin))
        else {
            return;
        };
        self.dispatch_seen_receipt_target(target);
    }

    /// Dispatch a single Windows notification without dual-firing built-in popup + Native Toast.
    #[cfg(target_os = "windows")]
    fn dispatch_windows_notification(
        &mut self,
        ctx: Option<&egui::Context>,
        req: crate::windows_toast::ToastRequest,
        fallback_popup: Option<IncomingPopupState>,
        unread_count: usize,
    ) {
        if self.settings.tray_bubble_mode == TrayBubbleMode::Off {
            self.incoming_popup = None;
            return;
        }
        let parked = self.is_parked_in_windows_tray();
        if self.settings.use_windows_native_toast {
            self.incoming_popup = None;
            if crate::windows_toast::show_chat_toast(&req).is_ok() {
                return;
            }
        }
        if parked {
            self.incoming_popup = None;
            if !req.title.trim().is_empty() && !req.body.trim().is_empty() {
                self.notify_windows_tray_with_banner(Some(&req.title), &req.body, unread_count);
            } else {
                self.notify_windows_tray();
            }
        } else {
            self.incoming_popup = fallback_popup;
            if self.incoming_popup.is_some() {
                if let Some(c) = ctx {
                    c.request_repaint();
                }
            }
        }
    }

    /// Drain pending Windows 11 Native Toast click / Quick Reply actions into the GUI.
    #[cfg(target_os = "windows")]
    fn drain_windows_toast_actions(&mut self, ctx: &egui::Context) {
        let actions = crate::windows_toast::take_pending_actions();
        if actions.is_empty() {
            return;
        }
        for action in actions {
            match action {
                crate::windows_toast::ToastAction::OpenThread { thread_id } => {
                    if self.is_parked_in_windows_tray() {
                        self.restore_windows_tray(ctx);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    if let Some(idx) = self.threads.iter().position(|t| t.id == thread_id) {
                        if self.switch_thread_with_draft(idx) {
                            self.composer_focus_pending = true;
                            self.user_engaged_active_thread = true;
                            self.unread_counts.remove(&thread_id);
                            self.reaction_unread_counts.remove(&thread_id);
                        }
                    }
                    ctx.request_repaint();
                }
                crate::windows_toast::ToastAction::QuickReply { thread_id, text } => {
                    if self.app_locked || text.trim().is_empty() {
                        continue;
                    }
                    let is_group = self
                        .threads
                        .iter()
                        .find(|t| t.id == thread_id)
                        .map(|t| t.is_group)
                        .unwrap_or(false);
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::SendMessage {
                            to_id: thread_id.clone(),
                            text,
                            is_group,
                            mentions: Vec::new(),
                        });
                    }
                    if let Some(idx) = self.threads.iter().position(|t| t.id == thread_id) {
                        self.unread_counts.remove(&thread_id);
                        self.reaction_unread_counts.remove(&thread_id);
                        if let Some(t) = self.threads.get_mut(idx) {
                            if let Some(mid) = advance_thread_read_point(t) {
                                self.persist_gui_db_write_async(worker::GuiDbWrite::SetThreadRead {
                                    thread_id: thread_id.clone(),
                                    last_msg_id: mid,
                                });
                            }
                        }
                        self.maybe_send_seen_receipt(idx);
                    }
                    ctx.request_repaint();
                }
            }
        }
    }

    /// Report foreground/background active presence to Zalo via `CMD_PING` / `SUB_KEEP_ACTIVE`
    /// matching Zalo PC's `pingActiveViaKeepAlive` when `show_online_status` is enabled.
    fn sync_active_presence_ping(&mut self, ctx: &egui::Context) {
        if !self.settings.show_online_status {
            self.was_foreground_for_active_ping = false;
            return;
        }
        let fg = !self.is_parked_in_windows_tray() && self.effective_window_focused(ctx);
        let now = crate::login::unix_now();
        if fg && !self.was_foreground_for_active_ping {
            let status = crate::socket::ACTIVE_STATUS_FIRST_FOREGROUND;
            let ws_ok = crate::socket::send_active_ping(status);
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SendActivePing { status });
            }
            if ws_ok || WORKER_TX.get().is_some() {
                self.was_foreground_for_active_ping = true;
                self.last_active_ping_unix = now;
            }
        } else if fg && now.saturating_sub(self.last_active_ping_unix) >= 60 {
            let status = crate::socket::ACTIVE_STATUS_KEEP_FOREGROUND;
            let _ = crate::socket::send_active_ping(status);
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SendActivePing { status });
            }
            self.last_active_ping_unix = now;
        } else if !fg && self.was_foreground_for_active_ping {
            let status = crate::socket::ACTIVE_STATUS_TO_BACKGROUND;
            let _ = crate::socket::send_active_ping(status);
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SendActivePing { status });
            }
            self.was_foreground_for_active_ping = false;
            self.last_active_ping_unix = now;
        }
    }

    /// Clear active thread's unread badge and advance its read-point when focused and user-engaged (#146).
    fn mark_active_thread_read_if_focused(&mut self, ctx: &egui::Context) {
        if !self.effective_window_focused(ctx) {
            self.user_engaged_active_thread = false;
            return;
        }
        if ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty()) {
            self.user_engaged_active_thread = true;
        }
        if !self.user_engaged_active_thread {
            return;
        }
        let Some((tid, hidden)) = self
            .threads
            .get(self.selected_thread_index)
            .map(|t| (t.id.clone(), t.presentation.hidden))
        else {
            return;
        };
        if self.is_thread_hidden_locked(&tid, hidden) {
            return;
        }
        let Some(t) = self.threads.get_mut(self.selected_thread_index) else {
            return;
        };
        let had_unread = self.unread_counts.remove(&tid).is_some();
        let had_react = self.reaction_unread_counts.remove(&tid).is_some();
        if !had_unread && !had_react {
            return;
        }
        for m in &t.messages {
            if !m.id.is_empty() {
                self.notified_msg_ids.insert(m.id.clone());
            }
        }
        if let Some(mid) = advance_thread_read_point(t) {
            self.persist_gui_db_write_async(worker::GuiDbWrite::SetThreadRead {
                thread_id: tid,
                last_msg_id: mid,
            });
        }
        self.maybe_send_seen_receipt(self.selected_thread_index);
        self.sync_window_title_unread(ctx);
    }

    /// Global unread total excluding ordinary unread messages from muted threads.
    pub(super) fn global_unread_count(&self) -> usize {
        let now_unix = crate::login::unix_now() as i64;
        crate::unread::global_unread_badge_total(
            &self.threads,
            &self.unread_counts,
            &self.settings.muted_threads,
            now_unix,
        )
    }

    /// Sync the native window title with the current global unread count.
    pub(super) fn sync_window_title_unread(&self, ctx: &egui::Context) {
        let total_unread =
            self.global_unread_count() + self.background_unread.values().sum::<usize>();
        let title = if total_unread > 0 {
            format!("({total_unread}) {}", self.runtime_mode.window_title())
        } else {
            self.runtime_mode.window_title().to_string()
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    /// Drops any pending non-call texture uploads and unblocks their keys in `loading_stickers`.
    fn clear_pending_texture_uploads(&mut self) {
        while let Some((key, _)) = self.pending_texture_uploads.pop_front() {
            self.loading_stickers.remove(&key);
        }
    }

    /// Uploads a decoded image to GPU memory and protects it in `last_frame_textures` until rendered.
    fn upload_decoded_texture(&mut self, ctx: &egui::Context, key: String, image: egui::ColorImage) {
        let options = if is_call_texture_key(&key)
            || key.starts_with("avt_")
            || key.starts_with("ava_")
        {
            TextureOptions::LINEAR
        } else {
            TextureOptions {
                mipmap_mode: Some(egui::TextureFilter::Linear),
                ..TextureOptions::LINEAR
            }
        };
        let bytes = (image.size()[0] as u64)
            .saturating_mul(image.size()[1] as u64)
            .saturating_mul(4);
        let tex = ctx.load_texture(&key, image, options);
        install_uploaded_texture(
            &mut self.sticker_textures,
            &mut self.texture_lru,
            &mut self.last_frame_textures,
            &mut self.loading_stickers,
            key,
            tex,
            bytes,
            self.active_call.is_some(),
        );
    }

    /// Uploads at most `MAX_TEXTURE_UPLOADS_PER_FRAME` pending textures and schedules another frame if more wait.
    fn drain_pending_texture_uploads(&mut self, ctx: &egui::Context) {
        if self.pending_texture_uploads.is_empty() {
            return;
        }
        let (batch, has_more) = take_pending_upload_batch(
            &mut self.pending_texture_uploads,
            MAX_TEXTURE_UPLOADS_PER_FRAME,
        );
        for (key, PendingTextureUpload { image, backup }) in batch {
            if backup.as_ref().is_some_and(|(scope, _)| !scope.is_current()) {
                self.loading_stickers.remove(&key);
                continue;
            }
            self.upload_decoded_texture(ctx, key, image);
        }
        if has_more {
            ctx.request_repaint();
        }
    }

    fn check_events(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.windows_quit_ready {
            return;
        }
        release_cooled_failed_stickers_with_elapsed(
            &mut self.loading_stickers,
            &self.failed_stickers,
            |last_fail| last_fail.elapsed(),
        );
        while let Ok(ev) = self.extension_events_rx.try_recv() {
            match ev {
                crate::extension_host::HostInboundEvent::UiUpdate {
                    ext_id,
                    tab_id,
                    tree,
                } => {
                    self.extension_ui_trees.insert((ext_id, tab_id), tree);
                }
                crate::extension_host::HostInboundEvent::Toast { message, .. } => {
                    self.show_toast(message);
                }
                crate::extension_host::HostInboundEvent::TabBadge {
                    ext_id,
                    tab_id,
                    count,
                } => {
                    if count == 0 {
                        self.extension_tab_badges.remove(&(ext_id, tab_id));
                    } else {
                        self.extension_tab_badges.insert((ext_id, tab_id), count);
                    }
                }
                crate::extension_host::HostInboundEvent::DraftText { text, .. } => {
                    self.input_message = text;
                }
                crate::extension_host::HostInboundEvent::StatusChanged { ext_id, status } => {
                    self.extension_statuses.insert(ext_id, status);
                }
            }
        }
        while let Ok(store_res) = self.extension_store_rx.try_recv() {
            self.extension_store_loading = false;
            match store_res {
                Ok(idx) => {
                    let n = idx.extensions.len();
                    self.extension_store_index = Some(idx);
                    self.show_toast(format!("Đã tải kho cộng đồng ({n} tiện ích)"));
                }
                Err(e) => self.show_toast(format!("Không tải được kho cộng đồng: {e}")),
            }
        }
        while let Ok(inst_res) = self.extension_install_rx.try_recv() {
            match inst_res {
                Ok(name) => {
                    let ext_dir = crate::data_dir::plugin_extension_dir();
                    let theme_dir = crate::data_dir::plugin_theme_dir();
                    self.extension_registry = crate::extension_manifest::ExtensionRegistry::discover(
                        &ext_dir,
                        &theme_dir,
                        &mut self.extension_state,
                    );
                    self.theme_registry = crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
                        &theme_dir,
                        &ext_dir,
                    ]);
                    self.theme_dirty = true;
                    self.show_toast(format!("Đã cài đặt tiện ích \"{name}\""));
                }
                Err(e) => self.show_toast(format!("Cài đặt tiện ích thất bại: {e}")),
            }
        }
        while let Ok(event) = self.event_rx.try_recv() {
            #[cfg(windows)]
            if self.windows_quit_deadline.is_some()
                && !matches!(&event, GuiEvent::SettingsSaveFailed | GuiEvent::SettingsFlushed)
            {
                continue;
            }
            let startup_summaries = matches!(&event, GuiEvent::StartupThreadsLoaded { .. });
            let live_delivery = matches!(&event, GuiEvent::LiveThreadsUpdated { .. });
            let is_history_delivery = matches!(&event, GuiEvent::HistoryThreadsLoaded { .. });
            let history_user_initiated = matches!(
                &event,
                GuiEvent::HistoryThreadsLoaded {
                    user_initiated: true,
                    ..
                }
            );
            let history_window_edge = match &event {
                GuiEvent::HistoryThreadsLoaded { window_edge_ts, .. } => *window_edge_ts,
                _ => None,
            };
            let cur_epoch = crate::account_manager::account_epoch();
            let event_matches_active = !self.account_switch_in_flight && !self.user_uin.is_empty();
            let event = match event {
                GuiEvent::StartupThreadsLoaded {
                    account,
                    epoch,
                    threads,
                }
                | GuiEvent::SyncThreadsUpdated {
                    account,
                    epoch,
                    threads,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::ThreadsUpdated {
                        account,
                        epoch,
                        threads,
                    }
                }
                GuiEvent::ThreadsUpdated {
                    account,
                    epoch,
                    threads,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::ThreadsUpdated {
                        account,
                        epoch,
                        threads,
                    }
                }
                GuiEvent::LiveThreadsUpdated {
                    account,
                    epoch,
                    threads,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::LiveThreadsUpdated {
                        account,
                        epoch,
                        threads,
                    }
                }
                GuiEvent::HistoryThreadsLoaded {
                    threads,
                    account_uin,
                    epoch,
                    user_initiated,
                    window_edge_ts,
                } => {
                    if !event_matches_active
                        || self.user_uin != account_uin
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::HistoryThreadsLoaded {
                        threads,
                        account_uin,
                        epoch,
                        user_initiated,
                        window_edge_ts,
                    }
                }
                GuiEvent::FriendsLoaded {
                    account,
                    epoch,
                    ids,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::FriendsLoaded {
                        account,
                        epoch,
                        ids,
                    }
                }
                GuiEvent::MuteSnapshotSynced {
                    account,
                    epoch,
                    mute_map,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::MuteSnapshotSynced {
                        account,
                        epoch,
                        mute_map,
                    }
                }
                GuiEvent::PinnedSnapshotSynced {
                    account,
                    epoch,
                    pinned_ids,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::PinnedSnapshotSynced {
                        account,
                        epoch,
                        pinned_ids,
                    }
                }
                GuiEvent::MuteEventsReceived {
                    account,
                    epoch,
                    events,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::MuteEventsReceived {
                        account,
                        epoch,
                        events,
                    }
                }
                GuiEvent::GroupEventsReceived {
                    account,
                    epoch,
                    events,
                } => {
                    if !event_matches_active
                        || self.user_uin != account
                        || self.active_account_epoch != epoch
                        || cur_epoch != epoch
                    {
                        continue;
                    }
                    GuiEvent::GroupEventsReceived {
                        account,
                        epoch,
                        events,
                    }
                }
                event => event,
            };
            match event {
                GuiEvent::NotificationAuthorization { request_id, result } => {
                    self.notification_authorization.finish(request_id, result);
                }
                GuiEvent::BackupProgress { operation, phase } => {
                    if self.matches_backup_operation(&operation) && !operation.is_cancelled() {
                        self.backup_status = phase;
                    }
                }
                GuiEvent::BackupKeyRecovered { operation, result } => {
                    if !self.matches_backup_operation(&operation) {
                        continue;
                    }
                    self.backup_operation = None;
                    match result {
                        Ok(key) if !operation.is_cancelled() => {
                            self.backup_key = key;
                            self.backup_status =
                                "Đã xác minh khóa. Hãy chọn Nhập bản sao lưu.".into();
                        }
                        Ok(_) => self.backup_status = "Đã hủy tìm khóa".into(),
                        Err(error) => self.backup_status = error,
                    }
                }
                GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose,
                    pick,
                } => {
                    self.settings_pick_in_flight = false;
                    if crate::chat::matches_account_activation(
                        &uin,
                        epoch,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        self.apply_settings_pick(purpose, pick);
                    }
                }
                GuiEvent::BackupFileSelected { operation, path } => {
                    if !self.matches_backup_operation(&operation) {
                        continue;
                    }
                    self.backup_operation = None;
                    self.backup_status.clear();
                    if let Some(path) = path.filter(|_| !operation.is_cancelled()) {
                        self.backup_key = zeroize::Zeroizing::new(String::new());
                        self.backup_file = Some(path);
                    }
                }
                GuiEvent::BackupImportFinished { operation, result } => {
                    if !self.matches_backup_operation(&operation) {
                        continue;
                    }
                    self.backup_operation = None;
                    self.backup_status = match result {
                        Ok((report, updates, refreshed)) => {
                            for incoming in updates {
                                if let Some(existing) =
                                    self.threads.iter_mut().find(|t| t.id == incoming.id)
                                {
                                    crate::chat::merge_thread_into(existing, incoming, false);
                                } else {
                                    self.threads.push(incoming);
                                }
                            }
                            self.local_history_request = None;
                            self.local_history_failed = false;
                            self.hydrated_threads.clear();
                            self.history_reached_start.clear();
                            format!("Đã nhập {} tin nhắn · {} tệp · {} loại chưa hỗ trợ · {} tệp không có trong sao lưu{}", report.messages_added, report.media_added, report.unsupported_records, report.missing_media, if refreshed { "" } else { " · Không thể làm mới hội thoại, hãy mở lại ứng dụng" })
                        }
                        Err(error) => format!("Không thể nhập bản sao lưu: {error}"),
                    };
                    self.show_toast(self.backup_status.clone());
                }
                GuiEvent::QrReady { qr_login, qr_image } => {
                    let blurred = blur_qr_color_image(&qr_image);
                    self.qr_texture =
                        Some(ctx.load_texture("qr_code_tex", qr_image, TextureOptions::NEAREST));
                    self.qr_blurred_texture =
                        Some(ctx.load_texture("qr_code_blur_tex", blurred, TextureOptions::LINEAR));
                    self.qr_state = QrVisualState::Ready;
                    self.qr_scanned_name.clear();
                    let timeout = qr_login.qr_timeout.max(10);
                    self.qr_timeout_secs = timeout;
                    self.qr_expires_at_ui_time = Some(ctx.input(|i| i.time) + timeout as f64);
                    self.qr_status = "Mở ứng dụng Zalo trên điện thoại và quét mã".into();
                    self.login_in_progress = false;
                }
                GuiEvent::QrScanned { name } => {
                    self.qr_state = QrVisualState::Scanned;
                    self.qr_scanned_name = name.clone();
                    self.qr_expires_at_ui_time = None;
                    self.qr_status =
                        format!("Đã quét bởi {name} — Vui lòng bấm Đăng nhập trên điện thoại…");
                }
                GuiEvent::QrFailed(err) => {
                    self.login_in_progress = false;
                    self.qr_state = QrVisualState::ExpiredOrFailed;
                    self.qr_expires_at_ui_time = None;
                    self.qr_status = err;
                }
                GuiEvent::LoginSuccess { name, uin, avatar } => {
                    // Đổi acc: flush note pending của acc cũ TRƯỚC khi đổi identity,
                    // rồi clear cache workspace để acc mới không thấy/đè state cũ.
                    let is_refresh = self.is_logged_in && self.user_uin == uin;
                    if !is_refresh {
                        self.invalidate_screenshot_capture();
                        self.clear_pending_attachments();
                    }
                    if self.user_uin != uin {
                        self.reset_backup_ui();
                    self.phone_sync_progress = 0.0;
                    self.phone_sync_status.clear();
                    self.phone_sync_last_report = None;
                        set_backup_media_scope(&uin);
                        self.image_viewer = None;
                        self.image_print_modal = None;
                        self.flush_group_note_pending();
                        self.group_note_drafts.clear();
        self.board_pins_by_thread.clear();
        self.board_pins_fetched_at.clear();
        self.polls.clear();
        self.group_polls_by_thread.clear();
        self.group_polls_fetched_at.clear();
        self.poll_detail_modal = None;
        self.create_poll_modal = None;
                        self.group_note_loaded.clear();
                        self.group_note_edited_at.clear();
                        self.group_note_save_retry_at.clear();
                        self.group_note_saved_label.clear();
                        self.group_watch_inputs.clear();
                        self.group_watch_cache.clear();
                        self.group_stats_cache.clear();
                        self.doc_previews.clear();
                        self.doc_preview_blobs.clear();
                        self.doc_preview_thumbs.clear();
                        self.doc_viewer_textures = None;
                        self.script_list_cache.clear();
                        self.script_editing_id = None;
                        self.script_output.clear();
                        self.group_note_loading.clear();
                        self.group_note_load_error.clear();
                        self.group_stats_loading.clear();
                        self.group_summary_pending = None;
                        self.group_jump_pending = None;
                        self.clear_map_cache_and_viewer();
                        self.clear_pending_texture_uploads();
                        self.reset_archived_chat_state(Some(&uin));
                    } else if !self.is_logged_in {
                        self.reset_archived_chat_state(Some(&uin));
                    } else if !self.split_priority_state.has_in_flight() {
                        self.restore_split_priority_inbox_for_uin(Some(&uin));
                    }
                    let prev_uin = self.user_uin.clone();
                    self.is_logged_in = true;
                    self.has_saved_credentials_cached = true;
                    self.pending_add_account_uin = None;
                    self.account_switch_in_flight = false;
                    self.user_name = name;
                    self.user_uin = uin;
                    crate::account_manager::set_active_uin(&self.user_uin);
                    self.active_account_epoch = crate::account_manager::account_epoch();
                    self.local_wipe_gen = worker::storage_wipe_gen();
                    self.background_unread.remove(&self.user_uin);
                    if !is_refresh {
                        self.settings.switch_account_preferences(
                            Some(&prev_uin),
                            &self.user_uin,
                            crate::login::unix_now() as i64,
                        );
                        self.settings.save();
                    }
                    if avatar.is_some() {
                        self.user_avatar = avatar;
                    }
                    if !is_refresh {
                        self.threads.clear();
                        self.friend_ids.clear();
                        self.send2me_id.clear();
                        self.unread_counts.clear();
                        self.reaction_unread_counts.clear();
                        self.notified_msg_ids.clear();
                        self.last_sent_seen.clear();
                        self.cancel_voice_recording();
                        self.voice_player = None;
                        self.voice_loading_msg_id = None;
                        self.history_reached_start.clear();
                        self.hydrated_threads.clear();
                        self.hydrating_threads.clear();
                        self.local_history_request = None;
                        self.local_history_failed = false;
                        self.vanish_user_disabled.clear();
                        self.draft_map.clear();
                        self.draft_reply_map.clear();
                        self.draft_reply_msgs.clear();
                        self.composer_mentions.clear();
                        self.draft_mentions_map.clear();
                        self.draft_threads.clear();
                        self.reminder_items.clear();
                        self.reminder_due_pending.clear();
                        self.incoming_popup = None;
                        self.reaction_inbox = crate::reactions::ReactionInbox::default();
                        self.selected_thread_index = 0;
                        self.refresh_scheduled_items();
                        self.refresh_saved_items();
                        self.publish_known_threads();
                    }
                    self.login_in_progress = false;
                    self.composer_sticker_cache.retain(|_, v| !v.is_empty());
                    self.status_msg = "Trực tuyến · Đồng bộ thời gian thực".into();
                    if !self.app_locked {
                        self.app_lock_ui.last_activity_ui_time = ctx.input(|i| i.time);
                    }
                }
                GuiEvent::LoginFailed(failure) => {
                    self.login_in_progress = false;
                    if self.status_msg == crate::login_error::AUTHENTICATING_STATUS {
                        self.status_msg.clear();
                    }
                    self.login_status_msg = failure.message();
                    self.login_failure = Some(failure);
                }
                GuiEvent::FriendsLoaded { ids, .. } => {
                    if !ids.is_empty() {
                        self.friend_ids = ids;
                        for t in &mut self.threads {
                            if !t.is_group
                                && !crate::chat::is_cloud_thread(t, &self.send2me_id)
                                && !crate::chat::is_oa_or_system_thread(t)
                            {
                                t.presentation.is_friend = Some(self.friend_ids.contains(&t.id));
                            }
                        }
                        self.thread_list_cache = None;
                    }
                }
                #[cfg(windows)]
                GuiEvent::SettingsSaveFailed => self.show_toast("Không thể lưu cài đặt."),
                #[cfg(windows)]
                GuiEvent::SettingsFlushed => {
                    self.finish_windows_quit(ctx);
                    break;
                }
                GuiEvent::StartupThreadsLoaded { .. } | GuiEvent::SyncThreadsUpdated { .. } => {}
                GuiEvent::LocalHistoryLoaded { request, thread } => {
                    let Some(selected_id) = self
                        .threads
                        .get(self.selected_thread_index)
                        .map(|selected| selected.id.clone())
                    else {
                        continue;
                    };
                    if !request.is_current(
                        self.local_history_request.as_ref(),
                        &self.user_uin,
                        &selected_id,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    if let Some(page) = thread {
                        if !self.user_uin.is_empty() {
                            self.citilap_desk
                                .mark_known_zalo_threads(&self.user_uin, std::slice::from_ref(&page));
                        }
                        ensure_cjk_font(ctx, thread_texts(std::slice::from_ref(&page)));
                        let renamed = if let Some(selected) = self
                            .threads
                            .iter_mut()
                            .find(|selected| selected.id == selected_id)
                        {
                            let old_id = selected.id.clone();
                            crate::chat::merge_thread_into(selected, page, true);
                            Some((old_id, selected.id.clone()))
                        } else {
                            None
                        };
                        if let Some((old_id, new_id)) = renamed {
                            self.retarget_thread_media(&old_id, &new_id);
                        }
                        self.reconcile_draft_reply_quotes();
                    } else {
                        self.local_history_failed = true;
                        self.show_toast(
                            "Không tải được tin nhắn đã lưu. Chọn lại hội thoại để thử lại.",
                        );
                    }
                }
                GuiEvent::ThreadsUpdated {
                    threads: updates, ..
                }
                | GuiEvent::LiveThreadsUpdated {
                    threads: updates, ..
                }
                | GuiEvent::HistoryThreadsLoaded {
                    threads: updates, ..
                } => {
                    let parked = self.is_parked_in_windows_tray();
                    let parked_live = parked && live_delivery;
                    if !parked {
                        ensure_cjk_font(ctx, thread_texts(&updates));
                    }
                    if self.is_logged_in && !updates.is_empty() {
                        if !self.user_uin.is_empty() {
                            if live_delivery {
                                self.citilap_desk.push_live_zalo_threads(
                                    ctx,
                                    &self.user_uin,
                                    &updates,
                                    &self.threads,
                                    &self.settings.hidden_threads,
                                );
                            } else {
                                self.citilap_desk
                                    .mark_known_zalo_threads(&self.user_uin, &updates);
                            }
                        }
                        self.flush_group_note_pending();
                        let prev_selected = self.threads.get(self.selected_thread_index).cloned();
                        let live_ids: HashSet<String> = self
                            .threads
                            .iter()
                            .chain(updates.iter())
                            .filter(|u| !u.id.is_empty() && u.id != "0")
                            .map(|u| u.id.clone())
                            .collect();
                        let update_ids: HashSet<String> = updates
                            .iter()
                            .filter(|u| !u.id.is_empty() && u.id != "0")
                            .map(|u| u.id.clone())
                            .collect();

                        let active_tid = prev_selected
                            .as_ref()
                            .map(|t| t.id.clone())
                            .unwrap_or_default();
                        let is_focused = !parked && self.effective_window_focused(ctx);
                        let mask_notifications = self.should_mask_notifications();
                        let mut new_incoming_alert = false;
                        let mut unread_changed = false;
                        let mut chat_banners: Vec<(String, String, Option<String>)> = Vec::new();
                        let mut last_notify_thread_id: Option<String> = None;
                        let mut watch_toasts: Vec<String> = Vec::new();
                        let mut script_msg_pending: Vec<(String, Vec<ChatMessage>)> = Vec::new();
                        let mut pending_seen_targets: Vec<crate::chat::SeenReceiptTarget> =
                            Vec::new();
                        let now_ts = crate::login::unix_now();
                        for mut nt in updates {
                            let settings_muted_until = crate::unread::active_mute_until(
                                &self.settings.muted_threads,
                                &nt.id,
                                nt.is_group,
                                now_ts,
                            );
                            let incoming_settings_fresh = nt.unread.settings_fresh;
                            crate::unread::apply_muted_settings_to_thread(
                                &self.settings.muted_threads,
                                &mut nt,
                                now_ts,
                            );
                            let mut renamed_thread = None;
                            if let Some(existing) = self.threads.iter_mut().find(|t| t.id == nt.id)
                            {
                                let is_thread_muted = crate::unread::is_thread_muted(
                                    &self.settings.muted_threads,
                                    existing,
                                    now_ts,
                                ) || crate::unread::is_thread_muted(
                                    &self.settings.muted_threads,
                                    &nt,
                                    now_ts,
                                );
                                let was_empty = existing.messages.is_empty();
                                let old_len = existing.messages.len();
                                let old_max_ts = existing
                                    .messages
                                    .iter()
                                    .map(|m| m.ts)
                                    .max()
                                    .unwrap_or(0);
                                let old_ids: std::collections::HashSet<String> = existing
                                    .messages
                                    .iter()
                                    .filter(|m| !m.id.is_empty())
                                    .map(|m| m.id.clone())
                                    .collect();
                                let seen = existing.unread.last_seen_id.as_deref().unwrap_or("");
                                #[cfg(windows)]
                                {
                                    let alert_candidates =
                                        crate::unread::filter_alert_messages_for_thread(
                                            is_thread_muted,
                                            &nt.messages,
                                            &self.user_uin,
                                        );
                                    if parked_live
                                        && !alert_candidates.is_empty()
                                        && self.settings.enable_notifications
                                    {
                                        let existing_hidden_locked =
                                            crate::app_lock::hidden_chat_requires_pin(
                                                self.settings.hidden_chat_pin_enabled,
                                                &self.settings.hidden_chat_pin_salt,
                                                &self.settings.hidden_chat_pin_hash,
                                            ) && (self.settings.hidden_threads.contains(&existing.id)
                                                || existing.presentation.hidden)
                                                && !self.unlocked_hidden_threads.contains(&existing.id);
                                        if let Some(tray) = &mut self.windows_tray {
                                            if tray.record_message_alerts(
                                                &self.user_uin,
                                                &nt.id,
                                                &alert_candidates,
                                                seen,
                                            ) {
                                                new_incoming_alert = true;
                                                let chosen_msg = alert_candidates
                                                    .iter()
                                                    .rev()
                                                    .find(|m| tray_unread_message(m, seen));
                                                if let Some(m) = chosen_msg {
                                                    let raw_alert_text = if crate::unread::detect_message_mention(
                                                        m,
                                                        &self.user_uin,
                                                    ) && !m.text.starts_with("[Nhắc đến bạn]")
                                                    {
                                                        format!("[Nhắc đến bạn] {}", m.text)
                                                    } else {
                                                        m.text.clone()
                                                    };
                                                    let (sender_label, preview_short) =
                                                        format_incoming_notification_text(
                                                            &existing.name,
                                                            existing.is_group,
                                                            &m.sender,
                                                            &raw_alert_text,
                                                        );
                                                    let (title, body, _) = mask_chat_notification_payload(
                                                        mask_notifications || existing_hidden_locked,
                                                        &sender_label,
                                                        &preview_short,
                                                        None,
                                                        1,
                                                    );
                                                    let icon = cached_avatar_notify_icon(
                                                        existing.avatar.as_deref(),
                                                    );
                                                    last_notify_thread_id = Some(existing.id.clone());
                                                    chat_banners.push((title, body, icon));
                                                }
                                            }
                                        }
                                    }
                                }
                                let live_unread = parked_live.then(|| {
                                    nt.messages
                                        .iter()
                                        .filter(|m| {
                                            tray_unread_message(m, seen)
                                                && (seen.is_empty() || !old_ids.contains(&m.id))
                                        })
                                        .map(|m| {
                                            (
                                                m.id.clone(),
                                                m.sender.clone(),
                                                m.text.clone(),
                                                crate::unread::detect_message_mention(
                                                    m,
                                                    &self.user_uin,
                                                ),
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                });
                                let mut nt = nt;
                                if is_history_delivery
                                    && self.vanish_user_disabled.contains(&existing.id)
                                {
                                    nt.vanish = None;
                                }
                                crate::chat::merge_thread_into(existing, nt, true);
                                if !is_history_delivery {
                                    existing
                                        .unread
                                        .observe_for_account(&existing.messages, &self.user_uin);
                                }
                                if let Some(edge) = history_window_edge {
                                    crate::history_sync::trim_below_window(
                                        &mut existing.messages,
                                        edge,
                                    );
                                }
                                if let Some(until) = settings_muted_until {
                                    existing.presentation.muted = true;
                                    existing.unread.muted = true;
                                    existing.unread.muted_until = (until > 0).then_some(until);
                                } else if incoming_settings_fresh {
                                    existing.presentation.muted = existing.unread.is_muted_at(now_ts);
                                } else if existing.unread.muted_until.is_some_and(|u| u <= now_ts) {
                                    existing.presentation.muted = false;
                                    existing.unread.muted = false;
                                    existing.unread.muted_until = None;
                                }
                                if was_empty
                                    && existing.unread.last_seen_id.is_none()
                                    && !parked_live
                                {
                                    if !parked {
                                        if let Some(mid) = advance_thread_read_point(existing) {
                                            enqueue_gui_db_write(
                                                &self.user_uin,
                                                self.active_account_epoch,
                                                self.local_wipe_gen,
                                                self.account_switch_in_flight,
                                                worker::GuiDbWrite::SetThreadRead {
                                                    thread_id: existing.id.clone(),
                                                    last_msg_id: mid,
                                                },
                                            );
                                        }
                                    }
                                } else {
                                    let seen = existing.unread.last_seen_id.as_deref().unwrap_or("");
                                    let fresh_unread_ids = live_unread.unwrap_or_else(|| {
                                        collect_fresh_incoming_unread(
                                            &existing.messages,
                                            seen,
                                            &old_ids,
                                            old_max_ts,
                                        )
                                        .into_iter()
                                        .map(|m| {
                                            (
                                                m.id.clone(),
                                                m.sender.clone(),
                                                m.text.clone(),
                                                crate::unread::detect_message_mention(
                                                    m,
                                                    &self.user_uin,
                                                ),
                                            )
                                        })
                                        .collect()
                                    });
                                    if !fresh_unread_ids.is_empty() {
                                        if existing.id == active_tid
                                            && is_focused
                                            && self.user_engaged_active_thread
                                        {
                                            for (mid, _, _, _) in &fresh_unread_ids {
                                                self.notified_msg_ids.insert(mid.clone());
                                            }
                                            self.unread_counts.remove(&existing.id);
                                            if let Some(mid) = advance_thread_read_point(existing) {
                                                let tid_c = existing.id.clone();
                                                enqueue_gui_db_write(
                                                    &self.user_uin,
                                                    self.active_account_epoch,
                                                    self.local_wipe_gen,
                                                    self.account_switch_in_flight,
                                                    worker::GuiDbWrite::SetThreadRead {
                                                        thread_id: tid_c,
                                                        last_msg_id: mid,
                                                    },
                                                );
                                            }
                                            if !self.settings.block_seen {
                                                if let Some(target) =
                                                    crate::chat::seen_receipt_target_for_thread(
                                                        existing,
                                                        &self.user_uin,
                                                    )
                                                {
                                                    pending_seen_targets.push(target);
                                                }
                                            }
                                        } else {
                                            let seen_opt =
                                                existing.unread.last_seen_id.as_deref();
                                            let notify_items: Vec<(String, String, String, bool)> =
                                                fresh_unread_ids
                                                    .into_iter()
                                                    .filter(|(mid, _, _, _)| {
                                                        crate::mem_compact::should_notify_message_id(
                                                            mid,
                                                            seen_opt,
                                                            &mut self.notified_msg_ids,
                                                        )
                                                    })
                                                    .collect();
                                            let inc_cnt = notify_items.len();
                                            let has_mention_alert = notify_items
                                                .iter()
                                                .any(|(_, _, _, mentions_me)| *mentions_me);
                                            if inc_cnt > 0 {
                                                unread_changed = true;
                                                *self
                                                    .unread_counts
                                                    .entry(existing.id.clone())
                                                    .or_insert(0) += inc_cnt;
                                                if (!is_thread_muted || has_mention_alert)
                                                    && !parked
                                                    && !is_history_delivery
                                                {
                                                    new_incoming_alert = true;
                                                    let chosen_item = if is_thread_muted {
                                                        notify_items
                                                            .iter()
                                                            .rev()
                                                            .find(|(_, _, _, mentions_me)| *mentions_me)
                                                    } else {
                                                        notify_items.last()
                                                    };
                                                    if let Some((_, sender_raw, text_raw, mentions_me)) =
                                                        chosen_item
                                                    {
                                                        let alert_text = if *mentions_me
                                                            && !text_raw.starts_with("[Nhắc đến bạn]")
                                                        {
                                                            format!("[Nhắc đến bạn] {text_raw}")
                                                        } else {
                                                            text_raw.clone()
                                                        };
                                                        let unread_for_thread = self
                                                            .unread_counts
                                                            .get(&existing.id)
                                                            .copied()
                                                            .unwrap_or(1);
                                                        let existing_hidden_locked =
                                                            crate::app_lock::hidden_chat_requires_pin(
                                                                self.settings.hidden_chat_pin_enabled,
                                                                &self.settings.hidden_chat_pin_salt,
                                                                &self.settings.hidden_chat_pin_hash,
                                                            ) && (self.settings.hidden_threads.contains(&existing.id)
                                                                || existing.presentation.hidden)
                                                                && !self.unlocked_hidden_threads.contains(&existing.id);
                                                        last_notify_thread_id =
                                                            Some(existing.id.clone());
                                                        push_thread_chat_notification(
                                                            existing,
                                                            sender_raw,
                                                            &alert_text,
                                                            unread_for_thread,
                                                            mask_notifications
                                                                || existing_hidden_locked,
                                                            self.settings.tray_bubble_mode,
                                                            &self.sticker_textures,
                                                            &mut self.loading_stickers,
                                                            &self.failed_stickers,
                                                            &mut self.incoming_popup,
                                                            &mut chat_banners,
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                let added = existing.messages.len().saturating_sub(old_len);
                                if added > 0 {
                                    // Group Workspace: tin mới khớp từ khóa → toast ưu tiên.
                                    // Chỉ tin live (id chưa từng thấy) mới match — history
                                    // load (LoadGroupHistory merge) không bắn toast trùng.
                                    // Tôn trọng mute thread + toggle notifications; không cộng
                                    // unread riêng cho watch (tin đã có unread thread).
                                    if !is_history_delivery && existing.is_group {
                                        let fresh: Vec<&ChatMessage> = existing
                                            .messages
                                            .iter()
                                            .filter(|m| {
                                                !m.is_outgoing
                                                    && (m.id.is_empty() || !old_ids.contains(&m.id))
                                            })
                                            .collect();
                                        if !fresh.is_empty() {
                                            let hits =
                                                crate::group_watch::match_new_messages(
                                                    &self.user_uin,
                                                    &existing.id,
                                                    &fresh,
                                                );
                                            if !hits.is_empty()
                                                && !is_thread_muted
                                                && self.settings.enable_notifications
                                            {
                                                for h in hits {
                                                    watch_toasts.push(format!(
                                                        "🔔 [{}] {}: {}",
                                                        h.keyword, h.sender, h.preview
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                    // Script per-thread trigger on_message/on_keyword: gom vào hàng đợi
                                    // (tránh borrow self.threads trong iter_mut), chạy sau merge.
                                    // Exclude hydrated history so opening an older chat never fires live scripts.
                                    if !is_history_delivery {
                                        let fresh_msgs: Vec<ChatMessage> = existing
                                            .messages
                                            .iter()
                                            .filter(|m| {
                                                !m.is_outgoing
                                                    && (m.id.is_empty() || !old_ids.contains(&m.id))
                                            })
                                            .cloned()
                                            .collect();
                                        if !fresh_msgs.is_empty() {
                                            script_msg_pending.push((
                                                existing.id.clone(),
                                                fresh_msgs,
                                            ));
                                        }
                                    }
                                    if existing.id == self.chat_render_window.0 {
                                        self.chat_render_window.1 =
                                            crate::message_navigation::render_limit_after_merge(
                                                &existing.messages,
                                                (!was_empty).then_some(old_max_ts),
                                                self.chat_render_window.1,
                                                added,
                                                history_user_initiated,
                                            );
                                    }
                                }
                            } else if let Some(existing) = self.threads.iter_mut().find(|t| {
                                !update_ids.contains(&t.id)
                                    && crate::chat::threads_represent_same_contact(t, &nt)
                            }) {
                                let mut nt = nt;
                                if is_history_delivery
                                    && self.vanish_user_disabled.contains(&existing.id)
                                {
                                    nt.vanish = None;
                                }
                                let old_id = existing.id.clone();
                                crate::chat::merge_thread_into(existing, nt, true);
                                let new_id = existing.id.clone();
                                if let Some(until) = settings_muted_until {
                                    existing.presentation.muted = true;
                                    existing.unread.muted = true;
                                    existing.unread.muted_until = (until > 0).then_some(until);
                                } else if incoming_settings_fresh {
                                    existing.presentation.muted = existing.unread.is_muted_at(now_ts);
                                } else if existing.unread.muted_until.is_some_and(|u| u <= now_ts) {
                                    existing.presentation.muted = false;
                                    existing.unread.muted = false;
                                    existing.unread.muted_until = None;
                                }
                                renamed_thread = Some((old_id, new_id));
                            } else if !nt.id.is_empty() && nt.id != "0" {
                                // Brand-new thread chưa có read-point (#1445): đây là lần
                                // đầu thấy thread (history load hoặc poll đầu), KHÔNG
                                // đếm toàn bộ history thành unread và không banner tin cũ.
                                // Lựa chọn: seed read-point = tin mới nhất rồi đếm 0 —
                                // lần đầu mở app không báo ồ ạt, tin mới sau đó (WS
                                // event / poll batch tiếp theo) mới đếm qua nhánh
                                // merge ở trên. Đơn giản và đúng vì mọi tin trong
                                // batch đầu đều là history, không phải tin mới.
                                let is_thread_muted = crate::unread::is_thread_muted(
                                    &self.settings.muted_threads,
                                    &nt,
                                    now_ts,
                                );
                                let seen_owned =
                                    nt.unread.last_seen_id.clone().unwrap_or_default();
                                let seen = seen_owned.as_str();
                                #[cfg(windows)]
                                {
                                    let alert_candidates =
                                        crate::unread::filter_alert_messages_for_thread(
                                            is_thread_muted,
                                            &nt.messages,
                                            &self.user_uin,
                                        );
                                    if parked_live
                                        && !alert_candidates.is_empty()
                                        && self.settings.enable_notifications
                                    {
                                        let nt_hidden_locked = self.is_thread_hidden_locked(
                                            &nt.id,
                                            nt.presentation.hidden,
                                        );
                                        if let Some(tray) = &mut self.windows_tray {
                                            if tray.record_message_alerts(
                                                &self.user_uin,
                                                &nt.id,
                                                &alert_candidates,
                                                seen,
                                            ) {
                                                new_incoming_alert = true;
                                                let chosen_msg = alert_candidates
                                                    .iter()
                                                    .rev()
                                                    .find(|m| tray_unread_message(m, seen));
                                                if let Some(m) = chosen_msg {
                                                    let raw_alert_text = if crate::unread::detect_message_mention(
                                                        m,
                                                        &self.user_uin,
                                                    ) && !m.text.starts_with("[Nhắc đến bạn]")
                                                    {
                                                        format!("[Nhắc đến bạn] {}", m.text)
                                                    } else {
                                                        m.text.clone()
                                                    };
                                                    let (sender_label, preview_short) =
                                                        format_incoming_notification_text(
                                                            &nt.name,
                                                            nt.is_group,
                                                            &m.sender,
                                                            &raw_alert_text,
                                                        );
                                                    let (title, body, _) = mask_chat_notification_payload(
                                                        mask_notifications || nt_hidden_locked,
                                                        &sender_label,
                                                        &preview_short,
                                                        None,
                                                        1,
                                                    );
                                                    let icon = cached_avatar_notify_icon(
                                                        nt.avatar.as_deref(),
                                                    );
                                                    last_notify_thread_id = Some(nt.id.clone());
                                                    chat_banners.push((title, body, icon));
                                                }
                                            }
                                        }
                                    }
                                }
                                if seen.is_empty() && !parked_live {
                                    if !parked {
                                        if let Some(mid) = advance_thread_read_point(&mut nt) {
                                            enqueue_gui_db_write(
                                                &self.user_uin,
                                                self.active_account_epoch,
                                                self.local_wipe_gen,
                                                self.account_switch_in_flight,
                                                worker::GuiDbWrite::SetThreadRead {
                                                    thread_id: nt.id.clone(),
                                                    last_msg_id: mid,
                                                },
                                            );
                                        }
                                    }
                                    self.threads.push(nt);
                                    continue;
                                }
                                let seen_opt = (!seen.is_empty()).then_some(seen);
                                let unseen_items: Vec<(String, String, String, bool)> = nt
                                    .messages
                                    .iter()
                                    .filter(|m| {
                                        !m.is_outgoing
                                            && m.kind != crate::message_model::MessageKind::System
                                            && m.unread_policy.counts_unread()
                                            && (!parked_live || !m.id.is_empty())
                                            && (m.id.is_empty()
                                                || crate::mem_compact::should_notify_message_id(
                                                    &m.id,
                                                    seen_opt,
                                                    &mut self.notified_msg_ids,
                                                ))
                                    })
                                    .map(|m| {
                                        (
                                            m.id.clone(),
                                            m.sender.clone(),
                                            m.text.clone(),
                                            crate::unread::detect_message_mention(
                                                m,
                                                &self.user_uin,
                                            ),
                                        )
                                    })
                                    .collect();
                                if !is_history_delivery {
                                    nt.unread.observe_for_account(&nt.messages, &self.user_uin);
                                }
                                let inc_cnt = unseen_items.len();
                                let has_mention_alert = unseen_items
                                    .iter()
                                    .any(|(_, _, _, mentions_me)| *mentions_me);
                                if inc_cnt > 0 && (nt.id != active_tid || !is_focused) {
                                    unread_changed = true;
                                    *self.unread_counts.entry(nt.id.clone()).or_insert(0) +=
                                        inc_cnt;
                                }
                                if !parked
                                    && (!is_thread_muted || has_mention_alert)
                                    && inc_cnt > 0
                                    && (nt.id != active_tid || !is_focused)
                                {
                                    new_incoming_alert = true;
                                    let chosen_item = if is_thread_muted {
                                        unseen_items
                                            .iter()
                                            .rev()
                                            .find(|(_, _, _, mentions_me)| *mentions_me)
                                    } else {
                                        unseen_items.last()
                                    };
                                    if let Some((_, sender_raw, text_raw, mentions_me)) =
                                        chosen_item
                                    {
                                        let alert_text = if *mentions_me
                                            && !text_raw.starts_with("[Nhắc đến bạn]")
                                        {
                                            format!("[Nhắc đến bạn] {text_raw}")
                                        } else {
                                            text_raw.clone()
                                        };
                                        let nt_hidden_locked = self.is_thread_hidden_locked(
                                            &nt.id,
                                            nt.presentation.hidden,
                                        );
                                        last_notify_thread_id = Some(nt.id.clone());
                                        push_thread_chat_notification(
                                            &nt,
                                            sender_raw,
                                            &alert_text,
                                            inc_cnt,
                                            mask_notifications || nt_hidden_locked,
                                            self.settings.tray_bubble_mode,
                                            &self.sticker_textures,
                                            &mut self.loading_stickers,
                                            &self.failed_stickers,
                                            &mut self.incoming_popup,
                                            &mut chat_banners,
                                        );
                                    }
                                }
                                self.threads.push(nt);
                            }
                            if let Some((old_id, new_id)) = renamed_thread {
                                self.retarget_thread_media(&old_id, &new_id);
                            }
                        }
                        for target in pending_seen_targets {
                            self.dispatch_seen_receipt_target(target);
                        }
                        // Group Workspace: bắn toast khớp keyword sau merge (ưu tiên, sau cùng thắng).
                        if mask_notifications {
                            if let Some(first) = watch_toasts.into_iter().next() {
                                self.show_toast(
                                    self.mask_toast_if_locked("🔔 Bạn có thông báo mới", first),
                                );
                            }
                        } else {
                            for toast in watch_toasts {
                                self.show_toast(toast);
                            }
                        }
                        let notify = new_incoming_alert && self.settings.enable_notifications;
                        if notify {
                            if self.settings.play_notification_sound {
                                crate::media::play_notification_chime();
                            }
                            #[cfg(not(target_os = "windows"))]
                            crate::os_notify::notify_chat_batch(&chat_banners);
                            #[cfg(target_os = "windows")]
                            {
                                let total_unread = self.global_unread_count();
                                let fallback_popup = self.incoming_popup.take();
                                let tid = last_notify_thread_id
                                    .clone()
                                    .or_else(|| fallback_popup.as_ref().map(|p| p.thread_id.clone()))
                                    .unwrap_or_default();
                                if let Some((title, body, icon)) = chat_banners.last() {
                                    let req = crate::windows_toast::ToastRequest {
                                        thread_id: tid,
                                        title: title.clone(),
                                        body: body.clone(),
                                        avatar_path: icon.clone(),
                                        masked: mask_notifications,
                                        allow_quick_reply: !mask_notifications
                                            && self.settings.tray_bubble_mode
                                                == TrayBubbleMode::Full,
                                    };
                                    self.dispatch_windows_notification(
                                        Some(ctx),
                                        req,
                                        fallback_popup,
                                        total_unread,
                                    );
                                } else if !self.settings.use_windows_native_toast {
                                    if parked {
                                        self.notify_windows_tray();
                                    } else {
                                        self.incoming_popup = fallback_popup;
                                    }
                                }
                            }
                            ctx.request_repaint();
                            if !is_focused && !parked {
                                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                                    egui::UserAttentionType::Informational,
                                ));
                            }
                        }
                        if notify || (parked && unread_changed) {
                            self.sync_window_title_unread(ctx);
                        }
                        crate::chat::deduplicate_threads(&mut self.threads, Some(&live_ids));
                        // Restore selected thread by exact `id` first so contacts sharing the
                        // same Zalo display name never jump to each other's chat window (#63).
                        if let Some(prev) = prev_selected {
                            if let Some(idx) = self.threads.iter().position(|t| t.id == prev.id) {
                                self.selected_thread_index = idx;
                            } else if let Some(idx) = self
                                .threads
                                .iter()
                                .position(|t| crate::chat::threads_represent_same_contact(t, &prev))
                            {
                                self.selected_thread_index = idx;
                            }
                        }
                        if startup_summaries && active_tid.is_empty() {
                            self.selected_thread_index = startup_selected_thread_index(
                                &self.threads,
                                &self.settings.hidden_threads,
                            )
                            .unwrap_or(0);
                        } else if self.selected_thread_index >= self.threads.len() {
                            self.selected_thread_index = self.threads.len().saturating_sub(1);
                        }
                        // A merge may bring a stale history total; the event ledger is authoritative.
                        if !self.reaction_inbox.is_empty() {
                            let mut reaction_deltas = Vec::new();
                            for t in self.threads.iter_mut() {
                                let mut changed_msgs = Vec::new();
                                for m in t.messages.iter_mut() {
                                    if self.reaction_inbox.apply_to(std::slice::from_mut(m)) {
                                        changed_msgs.push(m.clone());
                                    }
                                }
                                if !changed_msgs.is_empty() {
                                    reaction_deltas.push(t.delta_clone(changed_msgs));
                                }
                            }
                            self.persist_message_delta_async(reaction_deltas);
                        }
                        self.refresh_vanish_watch();
                        if !is_history_delivery && !startup_summaries {
                            self.persist_threads_async();
                        }
                        // Script on_message/on_keyword: gate rẻ theo DB rồi chạy trên RAM snapshot.
                        if !script_msg_pending.is_empty() {
                            let db = crate::store::db_path_for_account(&self.user_uin);
                            let gated: Vec<(String, Vec<ChatMessage>)> =
                                crate::store::MessageStore::open(&db)
                                    .map(|s| {
                                        script_msg_pending
                                            .into_iter()
                                            .filter(|(tid, _)| s.thread_has_message_scripts(tid))
                                            .collect()
                                    })
                                    .unwrap_or_default();
                            if !gated.is_empty() {
                                let snapshot = self.threads.clone();
                                let tx = self.event_tx.clone();
                                let uin = self.user_uin.clone();
                                std::thread::spawn(move || {
                                    for (tid, fresh) in &gated {
                                        Self::run_message_scripts(
                                            &db, &uin, tid, &snapshot, fresh, &tx,
                                        );
                                    }
                                });
                            }
                        }
                        // A pin/unpin from another device arrives only as an event message, so the
                        // board has to be re-read before the banner/chips can match the server.
                        self.maybe_refresh_board_pins(false);
                        self.reconcile_draft_reply_quotes();
                    }
                    self.status_msg = format!("Trực tuyến · Cập nhật {}", crate::ui::clock());
                }
                GuiEvent::SessionExpired(reason) => {
                    self.reset_backup_ui();
                    self.phone_sync_progress = 0.0;
                    self.phone_sync_status.clear();
                    self.phone_sync_last_report = None;
                    let was_logged_in = self.is_logged_in;
                    self.is_logged_in = false;
                    self.invalidate_screenshot_capture();
                    self.clear_pending_attachments();
                    self.map_viewer = None;
                    if was_logged_in || self.qr_texture.is_none() {
                        self.reset_qr_loading(format!(
                            "{reason} — Quét mã QR bên dưới để khôi phục phiên trực tuyến."
                        ));
                    }
                    self.status_msg = format!("{reason} (Lịch sử tin nhắn vẫn được bảo toàn)");
                }
                GuiEvent::SessionUnreachable(reason) => {
                    // Only the network failed: stay logged in, keep the thread list, and
                    // let the next poll retry (#21).
                    self.status_msg = format!("⚠️ {reason} — đang thử lại…");
                }
                GuiEvent::LocalDataWiped { wipe_gen } => {
                    self.local_wipe_gen = wipe_gen;
                    self.clear_map_cache_and_viewer();
                    self.reset_backup_ui();
                    self.phone_sync_progress = 0.0;
                    self.phone_sync_status.clear();
                    self.phone_sync_last_report = None;
                    set_backup_media_scope(&self.user_uin);
                    self.image_viewer = None;
                    self.image_print_modal = None;
                    self.threads.clear();
                    self.unread_counts.clear();
                    self.reaction_unread_counts.clear();
                    self.notified_msg_ids.clear();
                    self.last_sent_seen.clear();
                    self.cancel_voice_recording();
                    self.voice_player = None;
                    self.voice_loading_msg_id = None;
                    self.history_reached_start.clear();
                    self.hydrated_threads.clear();
                    self.hydrating_threads.clear();
                    self.local_history_request = None;
                    self.local_history_failed = false;
                    self.selected_thread_index = 0;
        self.local_history_request = None;
        self.local_history_failed = false;
                    if let Ok(mut watch) = VANISH_THREADS.lock() {
                        *watch = (String::new(), 0, Vec::new());
                    }
                    // Group Workspace cache theo DB cũ → xoá cùng.
                    self.group_note_drafts.clear();
        self.board_pins_by_thread.clear();
        self.board_pins_fetched_at.clear();
        self.polls.clear();
        self.group_polls_by_thread.clear();
        self.group_polls_fetched_at.clear();
        self.poll_detail_modal = None;
        self.create_poll_modal = None;
                    self.group_note_loaded.clear();
                    self.group_note_edited_at.clear();
                    self.group_note_save_retry_at.clear();
                    self.group_note_saved_label.clear();
                    self.group_watch_inputs.clear();
                    self.group_watch_cache.clear();
                    self.group_stats_cache.clear();
                    self.doc_previews.clear();
                    self.doc_preview_blobs.clear();
                    self.doc_preview_thumbs.clear();
                    self.doc_viewer_textures = None;
                    self.script_list_cache.clear();
                    self.script_editing_id = None;
                    self.script_output.clear();
                    self.group_note_loading.clear();
                    self.group_note_load_error.clear();
                    self.group_stats_loading.clear();
                    self.group_summary_pending = None;
                    self.group_jump_pending = None;
                    self.draft_reply_map.clear();
                    self.draft_reply_msgs.clear();
                    self.composer_mentions.clear();
                    self.draft_mentions_map.clear();
                    self.replying_to = None;
                }
                GuiEvent::BackgroundAccountActivity(activity) => {
                    self.handle_background_account_activity(activity);
                }
                GuiEvent::LoggedOut => {
                    self.reset_session_ui_after_logout();
                    self.refresh_saved_credentials_cache();
                }
                GuiEvent::AccountSwitchFailed(err) => {
                    self.account_switch_in_flight = false;
                    self.status_msg = err.clone();
                    self.show_toast(err);
                }
                GuiEvent::AccountSwitched {
                    uin,
                    epoch,
                    name,
                    avatar,
                    send2me_id,
                    mut threads,
                } => {
                    if epoch < self.active_account_epoch
                        || crate::account_manager::account_epoch() != epoch
                    {
                        continue;
                    }
                    self.invalidate_screenshot_capture();
                    self.clear_pending_attachments();
                    let prev_uin = self.user_uin.clone();
                    self.flush_group_note_pending();
                    self.clear_map_cache_and_viewer();
                    self.reset_backup_ui();
                    self.phone_sync_progress = 0.0;
                    self.phone_sync_status.clear();
                    self.phone_sync_last_report = None;
                    set_backup_media_scope(&uin);
                    self.image_viewer = None;
                    self.image_print_modal = None;
                    self.is_logged_in = true;
                    self.has_saved_credentials_cached = true;
                    self.pending_add_account_uin = None;
                    self.account_switch_in_flight = false;
                    self.user_uin = uin;
                    crate::account_manager::set_active_uin(&self.user_uin);
                    self.active_account_epoch = epoch;
                    self.local_wipe_gen = worker::storage_wipe_gen();
                    self.send2me_id = send2me_id;
                    let switch_now = crate::login::unix_now() as i64;
                    self.settings.switch_account_preferences(
                        Some(&prev_uin),
                        &self.user_uin,
                        switch_now,
                    );
                    crate::chat::apply_pinned_threads(
                        &mut threads,
                        &self.settings.pinned_threads,
                    );
                    for t in threads.iter_mut() {
                        crate::unread::apply_muted_settings_to_thread(
                            &self.settings.muted_threads,
                            t,
                            switch_now,
                        );
                    }
                    self.settings.save();
                    self.thread_list_cache = None;
                    self.background_unread.remove(&self.user_uin);
                    self.reaction_unread_counts.clear();
                    self.notified_msg_ids.clear();
                    self.last_sent_seen.clear();
                    self.cancel_voice_recording();
                    self.voice_player = None;
                    self.voice_loading_msg_id = None;
                    self.unread_counts = unread_counts_from_read_points(&threads);
                    self.user_name = name.clone();
                    self.user_avatar = avatar;
                    self.threads = threads;
                    self.refresh_vanish_watch();
                    self.selected_thread_index = 0;
                    self.local_history_request = None;
                    self.local_history_failed = false;
                    self.status_msg = format!("Đã chuyển sang tài khoản {name}");
                    self.history_reached_start.clear();
                    self.hydrated_threads.clear();
                    self.hydrating_threads.clear();
                    self.vanish_user_disabled.clear();
                    self.group_note_drafts.clear();
        self.board_pins_by_thread.clear();
        self.board_pins_fetched_at.clear();
        self.polls.clear();
        self.group_polls_by_thread.clear();
        self.group_polls_fetched_at.clear();
        self.poll_detail_modal = None;
        self.create_poll_modal = None;
                    self.group_note_loaded.clear();
                    self.group_note_edited_at.clear();
                    self.group_note_save_retry_at.clear();
                    self.group_note_saved_label.clear();
                    self.group_watch_inputs.clear();
                    self.group_watch_cache.clear();
                    self.group_stats_cache.clear();
                    self.doc_previews.clear();
                    self.doc_preview_blobs.clear();
                    self.doc_preview_thumbs.clear();
                    self.doc_viewer_textures = None;
                    self.script_list_cache.clear();
                    self.script_editing_id = None;
                    self.script_output.clear();
                    self.group_note_loading.clear();
                    self.group_note_load_error.clear();
                    self.group_stats_loading.clear();
                    self.group_summary_pending = None;
                    self.group_jump_pending = None;
                    self.draft_map.clear();
                    self.draft_reply_map.clear();
                    self.draft_reply_msgs.clear();
                    self.composer_mentions.clear();
                    self.draft_mentions_map.clear();
                    self.draft_threads.clear();
                    self.reminder_items.clear();
                    self.reminder_due_pending.clear();
                    self.remind_pick_msg = None;
                    self.remind_custom_open = false;
                    self.remind_custom_input.clear();
                    self.remind_custom_error = None;
                    self.input_message.clear();
                    self.composer_prev_text.clear();
                    self.replying_to = None;
                    self.incoming_popup = None;
                    self.reaction_inbox = crate::reactions::ReactionInbox::default();
                    let switched_uin = self.user_uin.clone();
                    self.reset_archived_chat_state(Some(&switched_uin));
                    self.refresh_scheduled_items();
                    self.refresh_saved_items();
                    self.publish_known_threads();
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::RefreshThreads);
                    }
                    if !self.app_locked {
                        self.app_lock_ui.last_activity_ui_time = ctx.input(|i| i.time);
                    }
                }
                GuiEvent::StyledMessageSent {
                    client_message_id,
                    thread_id,
                    text,
                    msg_id,
                    text_effect,
                    mentions,
                } => {
                    let sent_matches_draft = self.draft_matches_sent(&thread_id, &text, None);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.preview = text.clone();
                        let now = crate::ui::clock();
                        t.time = now.clone();
                        let final_id = if msg_id.is_empty() {
                            format!("out_{client_message_id}")
                        } else {
                            msg_id
                        };
                        let mut sent_msg = ChatMessage {
                            id: final_id,
                            client_message_id,
                            sender: "Tôi".into(),
                            text: text.clone(),
                            time: now,
                            is_outgoing: true,
                            ts: (crate::login::unix_now() * 1000) as i64,
                            text_effect: if text_effect.is_empty() {
                                None
                            } else {
                                Some(text_effect)
                            },
                            ..Default::default()
                        };
                        if !mentions.is_empty() {
                            crate::chat::apply_outgoing_mentions_to_message(
                                &mut sent_msg,
                                &text,
                                &mentions,
                            );
                        }
                        merge_sent_message(t, sent_msg);
                        self.persist_threads_async();
                    }
                    if sent_matches_draft {
                        self.draft_map.remove(&thread_id);
                        self.draft_reply_map.remove(&thread_id);
                        self.draft_reply_msgs.remove(&thread_id);
                        self.draft_mentions_map.remove(&thread_id);
                        self.draft_threads.remove(&thread_id);
                        let db = crate::store::db_path_for_account(&self.user_uin);
                        if let Ok(mut st) = crate::store::MessageStore::open(&db) {
                            let _ = st.delete_draft(&thread_id);
                        }
                    }
                    self.status_msg = format!("Đã gửi tin nhắn lúc {}", crate::ui::clock());
                }
                GuiEvent::MessageSent {
                    client_message_id,
                    thread_id,
                    text,
                    msg_id,
                    mentions,
                } => {
                    let sent_matches_draft = self.draft_matches_sent(&thread_id, &text, None);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.preview = text.clone();
                        let now = crate::ui::clock();
                        t.time = now.clone();
                        let final_id = if msg_id.is_empty() {
                            format!("out_{client_message_id}")
                        } else {
                            msg_id
                        };
                        let mut sent_msg = ChatMessage {
                            id: final_id,
                            client_message_id,
                            sender: "Tôi".into(),
                            text: text.clone(),
                            time: now,
                            is_outgoing: true,
                            ts: (crate::login::unix_now() * 1000) as i64,
                            ..Default::default()
                        };
                        if !mentions.is_empty() {
                            crate::chat::apply_outgoing_mentions_to_message(
                                &mut sent_msg,
                                &text,
                                &mentions,
                            );
                        }
                        let merged = merge_sent_message(t, sent_msg);
                        let delta = t.delta_clone(vec![merged]);
                        self.persist_message_delta_async(vec![delta]);
                        self.persist_threads_async();
                    }
                    // Gửi xong → xoá nháp thread này (RAM + SQLite).
                    if sent_matches_draft {
                        self.draft_map.remove(&thread_id);
                        self.draft_reply_map.remove(&thread_id);
                        self.draft_reply_msgs.remove(&thread_id);
                        self.draft_mentions_map.remove(&thread_id);
                        self.draft_threads.remove(&thread_id);
                        self.persist_gui_db_write_async(worker::GuiDbWrite::DeleteDraft {
                            thread_id: thread_id.clone(),
                        });
                    }
                    self.status_msg = format!("Đã gửi tin nhắn lúc {}", crate::ui::clock());
                }
                GuiEvent::StickerSent {
                    client_message_id,
                    thread_id,
                    msg_id,
                    sticker_id,
                    cate_id,
                    sticker_type,
                } => {
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.preview = "[Nhãn dán]".into();
                        let now = crate::ui::clock();
                        t.time = now.clone();
                        let final_id = if msg_id.is_empty() {
                            format!("out_{client_message_id}")
                        } else {
                            msg_id
                        };
                        let sent_msg = ChatMessage {
                            id: final_id,
                            client_message_id,
                            sender: "Tôi".into(),
                            text: "[Nhãn dán]".into(),
                            time: now,
                            is_outgoing: true,
                            ts: (crate::login::unix_now() * 1000) as i64,
                            sticker_id: Some(sticker_id),
                            sticker_cate_id: Some(cate_id),
                            sticker_type: Some(sticker_type),
                            ..Default::default()
                        };
                        let merged = merge_sent_message(t, sent_msg);
                        let delta = t.delta_clone(vec![merged]);
                        self.persist_message_delta_async(vec![delta]);
                        self.persist_threads_async();
                    }
                    self.status_msg = format!("Đã gửi nhãn dán lúc {}", crate::ui::clock());
                }
                GuiEvent::AttachmentSent { thread_id, msg } => {
                    let is_voice = msg.kind == crate::message_model::MessageKind::Voice;
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.preview = msg.text.clone();
                        t.time = msg.time.clone();
                        let merged = merge_sent_message(t, msg);
                        let delta = t.delta_clone(vec![merged]);
                        self.persist_message_delta_async(vec![delta]);
                        self.persist_threads_async();
                    }
                    if is_voice {
                        self.status_msg =
                            format!("Đã gửi tin nhắn thoại lúc {}", crate::ui::clock());
                        self.show_toast("✓ Đã gửi tin nhắn thoại");
                    } else {
                        self.status_msg = format!("Đã gửi đính kèm lúc {}", crate::ui::clock());
                    }
                }
                GuiEvent::QuoteSent {
                    client_message_id,
                    thread_id,
                    text,
                    msg_id,
                    quoted,
                    mentions,
                } => {
                    let sent_matches_draft =
                        self.draft_matches_sent(&thread_id, &text, Some(quoted.id.as_str()));
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.preview = text.clone();
                        let now = crate::ui::clock();
                        t.time = now.clone();
                        let final_id = if msg_id.is_empty() {
                            format!("out_{client_message_id}")
                        } else {
                            msg_id
                        };
                        let reply_to_thumb = quoted
                            .link_thumb
                            .clone()
                            .filter(|u| !u.is_empty())
                            .or_else(|| {
                                quoted
                                    .link_url
                                    .clone()
                                    .filter(|u| crate::chat::is_zalo_photo_cdn_url(u))
                            });
                        let reply_to_text = {
                            let preview = crate::chat::quote_preview_text(&quoted);
                            if preview.trim().is_empty() {
                                Some(quoted.text.clone())
                            } else {
                                Some(preview)
                            }
                        };
                        let mut sent_msg = ChatMessage {
                            id: final_id,
                            client_message_id,
                            sender: "Tôi".into(),
                            text: text.clone(),
                            time: now,
                            is_outgoing: true,
                            ts: (crate::login::unix_now() * 1000) as i64,
                            reply_to_id: Some(quoted.id.clone()),
                            reply_to_sender: Some(quoted.sender.clone()),
                            reply_to_text,
                            reply_to_thumb,
                            ..Default::default()
                        };
                        if !mentions.is_empty() {
                            crate::chat::apply_outgoing_mentions_to_message(
                                &mut sent_msg,
                                &text,
                                &mentions,
                            );
                        }
                        let merged = merge_sent_message(t, sent_msg);
                        let delta = t.delta_clone(vec![merged]);
                        self.persist_message_delta_async(vec![delta]);
                        self.persist_threads_async();
                    }
                    if sent_matches_draft {
                        self.draft_map.remove(&thread_id);
                        self.draft_reply_map.remove(&thread_id);
                        self.draft_reply_msgs.remove(&thread_id);
                        self.draft_mentions_map.remove(&thread_id);
                        self.draft_threads.remove(&thread_id);
                        self.persist_gui_db_write_async(worker::GuiDbWrite::DeleteDraft {
                            thread_id: thread_id.clone(),
                        });
                    }
                    self.status_msg = format!("Đã gửi trả lời lúc {}", crate::ui::clock());
                }
                GuiEvent::Reacted {
                    thread_id,
                    msg_id,
                    ts,
                    reaction,
                } => {
                    if crate::chat::is_clear_reaction(&reaction) {
                        let now_ms = crate::login::unix_now();
                        let mut target_client_id = String::new();
                        if let Some(t) = self.threads.iter().find(|t| t.id == thread_id) {
                            if let Some(m) = t.messages.iter().find(|m| {
                                (!msg_id.is_empty() && m.id == msg_id)
                                    || (ts > 0 && m.ts == ts)
                            }) {
                                target_client_id = m.client_message_id.clone();
                            }
                        }
                        let mut clear_evs = vec![crate::reactions::ReactionEvent {
                            message_id: msg_id.clone(),
                            client_message_id: target_client_id.clone(),
                            thread_id: thread_id.clone(),
                            sender_id: "0".into(),
                            r_type: -1,
                            ts: now_ms,
                            ..Default::default()
                        }];
                        if !self.user_uin.is_empty() && self.user_uin != "0" {
                            clear_evs.push(crate::reactions::ReactionEvent {
                                message_id: msg_id.clone(),
                                client_message_id: target_client_id,
                                thread_id: thread_id.clone(),
                                sender_id: self.user_uin.clone(),
                                r_type: -1,
                                ts: now_ms,
                                ..Default::default()
                            });
                        }
                        self.reaction_inbox.record_new(&clear_evs);
                        let mut delta_threads = Vec::new();
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            let mut changed_msgs = Vec::new();
                            for m in t.messages.iter_mut() {
                                let mut msg_changed =
                                    self.reaction_inbox.apply_to(std::slice::from_mut(m));
                                if (!msg_id.is_empty() && m.id == msg_id)
                                    || (ts > 0 && m.ts == ts)
                                {
                                    for ev in &clear_evs {
                                        msg_changed |= m.apply_reaction(ev);
                                    }
                                }
                                if msg_changed {
                                    changed_msgs.push(m.clone());
                                }
                            }
                            if !changed_msgs.is_empty() {
                                delta_threads.push(t.delta_clone(changed_msgs));
                            }
                        }
                        self.persist_message_delta_async(delta_threads);
                        self.status_msg = "Đã thu hồi cảm xúc".into();
                    } else {
                        // Counts come only from the `chat.reaction` echo (ReactionEventsReceived);
                        // adding here as well double-counted every click.
                        self.status_msg = "Đã thả cảm xúc".into();
                    }
                }
                GuiEvent::ReactionEventsReceived(events) => {
                    // Count/banner ONLY newly accepted events (replays ignored) and
                    // only onto MY OWN messages (peer→peer reactions excluded).
                    // Target lookup is ID-first, timestamp-fallback (#1745); the
                    // per-thread unread loop additionally requires `is_outgoing`
                    // like the banner gate (#1812), and both loops iterate the
                    // accepted subset so repeats never double-count (#473, #1773).
                    let total = events.len();
                    let pending_before = self.reaction_inbox.pending_len();
                    let accepted = self.reaction_inbox.record_new(&events);
                    let mut delta_threads = Vec::new();
                    for t in self.threads.iter_mut() {
                        let mut changed_msgs = Vec::new();
                        for m in t.messages.iter_mut() {
                            if self.reaction_inbox.apply_to(std::slice::from_mut(m)) {
                                changed_msgs.push(m.clone());
                            }
                        }
                        if !changed_msgs.is_empty() {
                            delta_threads.push(t.delta_clone(changed_msgs));
                        }
                    }
                    let changed = !delta_threads.is_empty();
                    crate::reactions::trace_batch(
                        total,
                        total.saturating_sub(
                            self.reaction_inbox
                                .pending_len()
                                .saturating_sub(pending_before),
                        ),
                        usize::from(changed),
                        &[],
                    );
                    self.persist_message_delta_async(delta_threads);
                    // Reaction banners for peer reactions onto MY OWN messages
                    // (gate: skip own/removal/historical; respect mute + master toggle).
                    let mut reaction_banners: Vec<(String, String, Option<String>, bool, String)> =
                        Vec::new();
                    let my_uid = self.user_uin.clone();
                    let reactions_notify_on = self.settings.enable_notifications;
                    let reactions_sound_on =
                        self.settings.enable_notifications && self.settings.play_notification_sound;
                    let now_ts_react = crate::login::unix_now();
                    if self.reaction_banner_mark.0 != self.user_uin {
                        self.reaction_banner_mark = (
                            self.user_uin.clone(),
                            crate::reactions::load_banner_mark(&self.user_uin),
                        );
                    }
                    let banner_state = self.reaction_banner_mark.1.clone();
                    for ev in &accepted {
                        if ev.r_type < 0 || ev.historical || banner_state.is_done(ev) {
                            continue;
                        }
                        if ev.sender_id.is_empty() || ev.sender_id == my_uid {
                            continue;
                        }
                        for t in &self.threads {
                            let muted = crate::unread::is_thread_muted(
                                &self.settings.muted_threads,
                                t,
                                now_ts_react,
                            );
                            if muted || !reactions_notify_on {
                                continue;
                            }
                            let hit = find_reaction_target(&t.messages, ev);
                            let Some(m) = hit else { continue };
                            if !m.is_outgoing {
                                continue;
                            }
                            let reactor = resolve_reactor_name(t, &ev.sender_id);
                            let body = crate::os_notify::reaction_banner_body(
                                &reactor,
                                &ev.emoji,
                                &m.text,
                            );
                            reaction_banners.push((
                                t.id.clone(),
                                t.name.clone(),
                                t.avatar.clone().filter(|u| !u.trim().is_empty()),
                                t.is_group,
                                body,
                            ));
                            break;
                        }
                    }
                    // Per-thread reaction unread counts (in-memory only; summaries persist).
                    // Gate mirrors the banner block + focus/active-thread skip.
                    let active_tid_now = self
                        .threads
                        .get(self.selected_thread_index)
                        .map(|t| t.id.clone())
                        .unwrap_or_default();
                    let is_focused_now =
                        !self.is_parked_in_windows_tray() && self.effective_window_focused(ctx);
                    let my_uid_count = self.user_uin.clone();
                    for ev in &accepted {
                        if ev.r_type < 0 || ev.historical || banner_state.is_done(ev) {
                            continue;
                        }
                        if ev.sender_id.is_empty() || ev.sender_id == my_uid_count {
                            continue;
                        }
                        let mut hit_target: Option<(String, bool, bool)> = None;
                        for t in &self.threads {
                            let Some(m) = find_reaction_target(&t.messages, ev) else {
                                continue;
                            };
                            if !m.is_outgoing {
                                continue;
                            }
                            let tid_val = if !ev.thread_id.is_empty() {
                                ev.thread_id.clone()
                            } else {
                                t.id.clone()
                            };
                            let t_muted = crate::unread::is_thread_muted(
                                &self.settings.muted_threads,
                                t,
                                now_ts_react,
                            );
                            hit_target = Some((tid_val, t.is_group, t_muted));
                            break;
                        }
                        let Some((tid, hit_is_group, hit_thread_muted)) = hit_target else {
                            continue;
                        };
                        let is_muted = hit_thread_muted
                            || crate::unread::active_mute_until(
                                &self.settings.muted_threads,
                                &tid,
                                hit_is_group,
                                now_ts_react,
                            )
                            .is_some();
                        if is_muted {
                            continue;
                        }
                        if tid == active_tid_now && is_focused_now {
                            continue;
                        }
                        *self.reaction_unread_counts.entry(tid).or_insert(0) += 1;
                    }
                    // A peer reaction whose target message is not loaded yet got no banner
                    // decision: keep it pending so a later replay can still banner it.
                    let mut next_state = banner_state.clone();
                    for ev in &accepted {
                        let Some(seq) = crate::reactions::banner_seq(ev) else {
                            continue;
                        };
                        if banner_state.is_done(ev) {
                            continue;
                        }
                        let needs_target = !(ev.r_type < 0
                            || ev.historical
                            || ev.sender_id.is_empty()
                            || ev.sender_id == my_uid);
                        let resolved = !needs_target
                            || self
                                .threads
                                .iter()
                                .any(|t| find_reaction_target(&t.messages, ev).is_some());
                        next_state.record(seq, resolved);
                    }
                    if next_state != banner_state {
                        self.reaction_banner_mark.1 = next_state.clone();
                        let uin = self.user_uin.clone();
                        let generation = crate::reactions::next_banner_save_generation();
                        std::thread::spawn(move || {
                            crate::reactions::save_banner_mark(&uin, &next_state, generation)
                        });
                    }
                    if !reaction_banners.is_empty() && reactions_notify_on {
                        let masked_reactions: Vec<(String, String, Option<String>, bool, String)> =
                            reaction_banners
                                .into_iter()
                                .map(|(tid, title, avt, is_grp, body)| {
                                    let (m_title, m_body, m_avt) =
                                        self.mask_notification_payload(&title, &body, avt, 1);
                                    (tid, m_title, m_avt, is_grp, m_body)
                                })
                                .collect();
                        #[cfg(windows)]
                        {
                            if reactions_sound_on {
                                crate::media::play_notification_chime();
                            }
                            if let Some((tid, title, avt, is_grp, body)) =
                                masked_reactions.last().cloned()
                            {
                                let masked = self.should_mask_notifications();
                                let (eff_title, eff_body, eff_icon, fallback_popup) =
                                    match self.settings.tray_bubble_mode {
                                        TrayBubbleMode::Off => (String::new(), String::new(), None, None),
                                        TrayBubbleMode::Simple => {
                                            let sb = format_simple_tray_notification(
                                                masked_reactions.len(),
                                            );
                                            (
                                                "ctdozlite".to_string(),
                                                sb.clone(),
                                                None,
                                                Some(IncomingPopupState::new(
                                                    tid.clone(),
                                                    "ctdozlite".to_string(),
                                                    sb,
                                                    None,
                                                    is_grp,
                                                    masked_reactions.len(),
                                                )),
                                            )
                                        }
                                        TrayBubbleMode::Full => {
                                            if let Some(ref url) = avt {
                                                if let Some(tex_key) = avatar_cache_key(url) {
                                                    queue_sticker_fetch(
                                                        &self.sticker_textures,
                                                        &mut self.loading_stickers,
                                                        &self.failed_stickers,
                                                        tex_key,
                                                        url.clone(),
                                                    );
                                                }
                                            }
                                            let icon = cached_avatar_notify_icon(avt.as_deref());
                                            (
                                                title.clone(),
                                                body.clone(),
                                                icon,
                                                Some(IncomingPopupState::new(
                                                    tid.clone(),
                                                    title,
                                                    body,
                                                    avt,
                                                    is_grp,
                                                    1,
                                                )),
                                            )
                                        }
                                    };
                                let req = crate::windows_toast::ToastRequest {
                                    thread_id: tid,
                                    title: eff_title,
                                    body: eff_body,
                                    avatar_path: eff_icon,
                                    masked,
                                    allow_quick_reply: false,
                                };
                                self.dispatch_windows_notification(
                                    Some(ctx),
                                    req,
                                    fallback_popup,
                                    masked_reactions.len(),
                                );
                            }
                            continue;
                        }
                        match self.settings.tray_bubble_mode {
                            TrayBubbleMode::Off => {}
                            TrayBubbleMode::Simple => {
                                let simple_body =
                                    format_simple_tray_notification(masked_reactions.len());
                                #[cfg(target_os = "windows")]
                                if let Some((tid, _, _, is_grp, _)) = masked_reactions.last() {
                                    self.incoming_popup = Some(IncomingPopupState::new(
                                        tid.clone(),
                                        "ctdozlite".to_string(),
                                        simple_body.clone(),
                                        None,
                                        *is_grp,
                                        masked_reactions.len(),
                                    ));
                                    ctx.request_repaint();
                                }
                                #[cfg(not(target_os = "windows"))]
                                crate::os_notify::notify("ctdozlite", &simple_body);
                            }
                            TrayBubbleMode::Full => {
                                #[cfg(target_os = "windows")]
                                if let Some((tid, title, avt, is_grp, body)) =
                                    masked_reactions.last().cloned()
                                {
                                    if let Some(ref url) = avt {
                                        if let Some(tex_key) = avatar_cache_key(url) {
                                            queue_sticker_fetch(
                                                &self.sticker_textures,
                                                &mut self.loading_stickers,
                                                &self.failed_stickers,
                                                tex_key,
                                                url.clone(),
                                            );
                                        }
                                    }
                                    self.incoming_popup = Some(IncomingPopupState::new(
                                        tid, title, body, avt, is_grp, 1,
                                    ));
                                    ctx.request_repaint();
                                }
                                #[cfg(not(target_os = "windows"))]
                                for (title, body, icon) in reaction_os_notify_payloads(
                                    self.should_mask_notifications(),
                                    &masked_reactions,
                                ) {
                                    crate::os_notify::notify_with_icon(
                                        &title,
                                        &body,
                                        icon.as_deref(),
                                    );
                                }
                            }
                        }
                        if reactions_sound_on {
                            #[cfg(target_os = "windows")]
                            crate::media::play_notification_chime();
                            #[cfg(not(target_os = "windows"))]
                            crate::os_notify::play_notification_sound();
                        }
                    }
                }
                GuiEvent::SavedItemsUpdated {
                    account,
                    epoch,
                    items,
                } => {
                    if account == self.user_uin && epoch == self.active_account_epoch {
                        self.saved_items = items;
                    }
                }
                GuiEvent::MessageDeleted {
                    thread_id,
                    msg_id,
                    ts,
                } => {
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        t.messages.retain(|m| {
                            !((!msg_id.is_empty()
                                && (m.id == msg_id
                                    || m.client_message_id == msg_id
                                    || m.storage_message_id() == msg_id))
                                || (msg_id.is_empty() && m.ts == ts))
                        });
                        t.preview = t
                            .messages
                            .iter()
                            .rev()
                            .find(|m| !crate::chat::is_hidden_deleted_or_empty_message(m))
                            .map(|last| last.text.clone())
                            .unwrap_or_default();
                        self.persist_threads_async();
                    }
                    self.drop_draft_reply_quote(&thread_id, &msg_id, |message| {
                        draft_reply_matches_id(message, &msg_id, ts)
                    });
                    self.status_msg = "Đã xóa tin nhắn ở phía bạn".into();
                }
                GuiEvent::MessageRecalled {
                    thread_id,
                    msg_id,
                    ts,
                } => {
                    let mut recalled_outgoing = false;
                    let mut delta_threads = Vec::new();
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        let updated = t
                            .messages
                            .iter_mut()
                            .find(|m| {
                                (!msg_id.is_empty()
                                    && (m.id == msg_id || m.storage_message_id() == msg_id))
                                    || (msg_id.is_empty() && m.ts == ts)
                            })
                            .map(|m| {
                                recalled_outgoing = m.is_outgoing;
                                crate::chat::apply_recall_merge(m, "[Tin nhắn đã thu hồi]");
                                m.clone()
                            });
                        if let Some(m) = updated {
                            delta_threads.push(t.delta_clone(vec![m]));
                        }
                        if let Some(last) = t.messages.last() {
                            t.preview = if last.text.trim() == "[Tin nhắn đã thu hồi]" {
                                "Tin nhắn đã được thu hồi".into()
                            } else {
                                last.text.clone()
                            };
                        }
                        self.persist_message_delta_async(delta_threads);
                        self.persist_threads_async();
                    }
                    if recalled_outgoing {
                        self.status_msg = "Đã thu hồi tin nhắn với mọi người".into();
                        self.show_toast("Đã thu hồi tin nhắn với mọi người");
                    } else {
                        self.status_msg = "Có tin nhắn vừa bị thu hồi (đã lưu lại)".into();
                    }
                    self.drop_draft_reply_quote(&thread_id, &msg_id, |message| {
                        draft_reply_matches_id(message, &msg_id, ts)
                    });
                }
                GuiEvent::MessageEdited {
                    thread_id,
                    old_msg_id,
                    old_text,
                    new_text,
                    new_msg_id,
                    new_ts,
                } => {
                    // Sửa tin xong (WaveA3): thay text ngay tại chỗ, gắn cờ edited,
                    // lưu bản cũ vào SQLite. Hạn chế đã nói rõ: bên kia thấy
                    // thu hồi + tin mới (không phải edit liền mạch).
                    let mut delta_threads = Vec::new();
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        let updated = t
                            .messages
                            .iter_mut()
                            .find(|m| {
                                (!old_msg_id.is_empty() && m.id == old_msg_id)
                                    || (old_msg_id.is_empty() && m.ts == new_ts)
                            })
                            .map(|m| {
                                m.text = new_text.clone();
                                m.edited = true;
                                m.id = new_msg_id.clone();
                                m.ts = new_ts;
                                m.clone()
                            });
                        if let Some(m) = updated {
                            delta_threads.push(t.delta_clone(vec![m]));
                        }
                        if let Some(last) = t.messages.last() {
                            t.preview = last.text.clone();
                        }
                        self.persist_message_delta_async(delta_threads);
                        self.persist_threads_async();
                    }
                    self.rewrite_draft_reply_edit(
                        &thread_id,
                        &old_msg_id,
                        &new_text,
                        &new_msg_id,
                        new_ts,
                    );
                    record_edit_history_cache_entry(
                        &mut self.edit_history_cache,
                        &old_msg_id,
                        &new_msg_id,
                        &thread_id,
                        &old_text,
                        new_ts,
                    );
                    if let Some((open_id, open_text)) = self.edit_history_open.as_mut() {
                        if !old_msg_id.is_empty() && *open_id == old_msg_id {
                            if !new_msg_id.is_empty() {
                                *open_id = new_msg_id.clone();
                            }
                            *open_text = new_text.clone();
                        }
                    }
                    self.persist_gui_db_write_async(worker::GuiDbWrite::SaveMessageEdit {
                        old_msg_id,
                        new_msg_id,
                        thread_id,
                        old_text,
                        edited_at: new_ts,
                    });
                    self.status_msg = format!("Đã sửa tin nhắn lúc {}", crate::ui::clock());
                }
                GuiEvent::MessageEditFailed {
                    thread_id,
                    is_group,
                    old_msg_id,
                    old_msg_ts,
                    old_text,
                    new_text,
                    reason,
                } => {
                    let active_tid = self
                        .threads
                        .get(self.selected_thread_index)
                        .map(|t| t.id.as_str());
                    if active_tid == Some(thread_id.as_str())
                        && self.input_message.trim().is_empty()
                        && self.editing_message.is_none()
                    {
                        self.editing_message = Some(EditingMessage {
                            thread_id: thread_id.clone(),
                            is_group,
                            msg_id: old_msg_id,
                            msg_ts: old_msg_ts,
                            old_text,
                            draft: String::new(),
                        });
                        self.input_message = new_text;
                        self.composer_prev_text = self.input_message.clone();
                        self.composer_focus_pending = true;
                    } else if !new_text.trim().is_empty()
                        && self
                            .draft_map
                            .get(&thread_id)
                            .is_none_or(|d| d.trim().is_empty())
                    {
                        self.draft_map.insert(thread_id.clone(), new_text.clone());
                        self.draft_threads.insert(thread_id.clone());
                        self.persist_gui_db_write_async(worker::GuiDbWrite::SetDraft {
                            thread_id,
                            text: new_text,
                            reply_ref: String::new(),
                            mentions_json: String::new(),
                            updated_at: crate::login::unix_now() as i64,
                        });
                    }
                    let msg = format!("Không thu hồi được tin cũ để sửa: {reason}");
                    self.status_msg = msg.clone();
                    self.show_toast(msg);
                }
                GuiEvent::VanishSettingChanged {
                    thread_id,
                    duration_sec,
                    started_at_sec,
                } => {
                    if duration_sec > 0 {
                        self.vanish_user_disabled.remove(&thread_id);
                    } else {
                        self.vanish_user_disabled.insert(thread_id.clone());
                    }
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        if duration_sec > 0 {
                            t.vanish = Some(crate::chat::VanishSetting {
                                duration_sec,
                                started_at_sec,
                            });
                        } else {
                            t.vanish = None;
                        }
                    }
                    if let Ok(mut watch) = VANISH_THREADS.lock() {
                        if watch.0 == self.user_uin && watch.1 == self.active_account_epoch {
                            watch.2.retain(|id| *id != thread_id);
                            if duration_sec > 0 {
                                watch.2.push(thread_id);
                            }
                        }
                    }
                    if duration_sec > 0 {
                        self.status_msg = "⏳ Đã bật tin nhắn tự xoá cho hội thoại này".into();
                    } else {
                        self.status_msg = "Đã tắt tin nhắn tự xoá".into();
                    }
                }
                GuiEvent::VanishExpired {
                    thread_id,
                    expired_ids,
                } => {
                    if !expired_ids.is_empty() {
                        let mut delta_threads = Vec::new();
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            let mut vanished_msgs = Vec::new();
                            for m in t.messages.iter_mut() {
                                if expired_ids.contains(&m.id)
                                    && crate::chat::apply_vanish_expiry(m)
                                {
                                    vanished_msgs.push(m.clone());
                                }
                            }
                            if !vanished_msgs.is_empty() {
                                if let Some(last) = t.messages.last() {
                                    t.preview = last.text.clone();
                                }
                                delta_threads.push(t.delta_clone(vanished_msgs));
                                self.persist_message_delta_async(delta_threads);
                                self.persist_threads_async();
                            }
                        }
                        for expired_id in &expired_ids {
                            self.drop_draft_reply_quote(&thread_id, expired_id, |message| {
                                draft_reply_matches_id(message, expired_id, 0)
                            });
                        }
                    }
                }
                GuiEvent::ForwardFinished { target_name, error } => match error {
                    None => {
                        self.show_toast(format!("Đã chuyển tiếp tới {target_name}"));
                        self.status_msg = format!("Đã chuyển tiếp tới {target_name}");
                    }
                    Some(err) => {
                        self.show_toast(format!("Chuyển tiếp tới {target_name} thất bại: {err}"));
                        self.status_msg = format!("Chuyển tiếp thất bại: {err}");
                    }
                },
                GuiEvent::ScreenshotCaptured {
                    thread_id,
                    generation,
                    path,
                    width,
                    height,
                    image,
                } => {
                    if generation != self.screenshot_capture_gen {
                        self.screenshot_attach_thread = None;
                    } else if let Some(origin) =
                        screenshot_attach_origin(Some(thread_id.as_str())).map(str::to_string)
                    {
                        self.screenshot_attach_thread = None;
                        self.queue_decoded_image_for(ctx, &origin, path, width, height, image);
                        self.status_msg = format!("Đã chụp ảnh màn hình ({width}×{height} px)");
                    } else {
                        self.screenshot_attach_thread = None;
                    }
                }
                GuiEvent::AttachmentsPrepared { thread_id, batch } => {
                    self.queue_attachments(ctx, &thread_id, batch.items, batch.truncated);
                }
                GuiEvent::TypingEventsReceived(evs) => {
                    for ev in evs {
                        if ev.is_typing {
                            let name = if let Some(t) =
                                self.threads.iter().find(|t| t.id == ev.thread_id)
                            {
                                if t.is_group {
                                    self.group_members_map
                                        .get(&t.id)
                                        .and_then(|members| members.iter().find(|m| m.id == ev.uid))
                                        .map(|m| m.name.clone())
                                        .unwrap_or_else(|| {
                                            if ev.uid.is_empty() {
                                                "Thành viên".to_string()
                                            } else {
                                                format!("Người dùng {}", ev.uid)
                                            }
                                        })
                                } else {
                                    t.name.clone()
                                }
                            } else {
                                "Đối phương".to_string()
                            };
                            self.typing_map.insert(
                                ev.thread_id,
                                (
                                    name,
                                    std::time::Instant::now() + std::time::Duration::from_secs(6),
                                ),
                            );
                        } else {
                            self.typing_map.remove(&ev.thread_id);
                        }
                    }
                    ctx.request_repaint();
                }
                GuiEvent::SeenEventsReceived(evs) => {
                    for ev in evs {
                        if let Some(t) = self.threads.iter_mut().find(|t| {
                            t.id == ev.thread_id
                                || (t.is_group
                                    && crate::chat::canonical_group_id(&t.id) == ev.thread_id)
                        }) {
                            let seen_ms = if ev.seen_ts >= 1_000_000_000_000 {
                                ev.seen_ts
                            } else {
                                ev.seen_ts.saturating_mul(1000)
                            };
                            for m in t.messages.iter_mut().filter(|m| m.is_outgoing) {
                                if ev.seen_ts == 0 || m.ts <= seen_ms.saturating_add(5000) {
                                    m.delivery = crate::message_model::DeliveryState::Read;
                                }
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                GuiEvent::ReadPointsSynced {
                    account,
                    epoch,
                    points,
                } => {
                    if account != self.user_uin || epoch != crate::account_manager::account_epoch()
                    {
                        continue;
                    }
                    for pt in points {
                        let matched_tid = self
                            .threads
                            .iter_mut()
                            .find(|t| {
                                t.id == pt.thread_id
                                    || (pt.is_group
                                        && t.is_group
                                        && crate::chat::canonical_group_id(&t.id) == pt.thread_id)
                            })
                            .map(|t| {
                                t.unread.advance_seen(&pt.last_msg_id);
                                t.unread.fresh = true;
                                t.unread.marked_unread = false;
                                for m in &t.messages {
                                    if !m.id.is_empty()
                                        && crate::unread::compare_ids(&m.id, &pt.last_msg_id)
                                            != Some(std::cmp::Ordering::Greater)
                                    {
                                        self.notified_msg_ids.insert(m.id.clone());
                                    }
                                }
                                let remaining = t
                                    .messages
                                    .iter()
                                    .filter(|m| {
                                        !m.is_outgoing
                                            && m.kind != crate::message_model::MessageKind::System
                                            && m.unread_policy.counts_unread()
                                            && crate::unread::compare_ids(&m.id, &pt.last_msg_id)
                                                == Some(std::cmp::Ordering::Greater)
                                    })
                                    .count();
                                self.unread_counts.remove(&pt.thread_id);
                                if remaining == 0 {
                                    self.unread_counts.remove(&t.id);
                                    if self
                                        .incoming_popup
                                        .as_ref()
                                        .is_some_and(|p| p.thread_id == t.id)
                                    {
                                        self.incoming_popup = None;
                                    }
                                } else {
                                    self.unread_counts.insert(t.id.clone(), remaining);
                                }
                                t.id.clone()
                            });
                        if matched_tid.is_none() {
                            self.unread_counts.remove(&pt.thread_id);
                            if pt.is_group {
                                self.unread_counts
                                    .remove(&crate::chat::group_wire_id(&pt.thread_id));
                            }
                        }
                    }
                    self.sync_window_title_unread(ctx);
                    ctx.request_repaint();
                }
                GuiEvent::VideoFramesReady(mailbox) => {
                    let (clear, frames, removed) = {
                        let mut state = mailbox.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.notification_pending = false;
                        (
                            std::mem::take(&mut state.clear_textures),
                            std::mem::take(&mut state.frames),
                            std::mem::take(&mut state.removed),
                        )
                    };
                    if clear {
                        clear_call_video_textures(
                            &mut self.sticker_textures,
                            &mut self.texture_lru,
                            &mut self.last_frame_textures,
                            true,
                        );
                    }
                    for key in removed {
                        remove_cached_texture(
                            &mut self.sticker_textures,
                            &mut self.texture_lru,
                            &mut self.last_frame_textures,
                            &key,
                        );
                    }
                    for (key, image) in frames {
                        self.upload_decoded_texture(ctx, key, image);
                    }
                }
                GuiEvent::StickerImageReady { key, image } => {
                    self.failed_stickers.remove(&key);
                    if is_call_texture_key(&key) {
                        self.upload_decoded_texture(ctx, key, image);
                    } else {
                        if let Some(evicted) = push_pending_texture_upload(
                            &mut self.pending_texture_uploads,
                            key,
                            PendingTextureUpload { image, backup: None },
                        ) {
                            self.loading_stickers.remove(&evicted);
                        }
                    }
                }
                GuiEvent::MapImageReady { key, image } => {
                    self.loading_maps.remove(&key);
                    self.failed_maps.remove(&key);
                    if self.map_textures.len() >= 64 && !self.map_textures.contains_key(&key) {
                        self.map_textures.clear();
                    }
                    let tex = ctx.load_texture(&key, image, TextureOptions::LINEAR);
                    self.map_textures.insert(key, tex);
                }
                GuiEvent::MapImageFailed { key, error } => {
                    self.loading_maps.remove(&key);
                    self.failed_maps.insert(key, error);
                }
                GuiEvent::VoicePlaybackStarted { handle } => {
                    let played_id = handle.msg_id().to_string();
                    let played_dur = handle.duration_secs();
                    if self
                        .voice_loading_msg_id
                        .as_deref()
                        .is_some_and(|id| id == played_id)
                    {
                        self.voice_loading_msg_id = None;
                    }
                    if played_dur > 0 {
                        for t in &mut self.threads {
                            if let Some(m) = t.messages.iter_mut().find(|m| m.id == played_id) {
                                if messages::voice_duration_secs(m).is_none() {
                                    let ms = played_dur.saturating_mul(1000);
                                    if let Some(obj) =
                                        m.history_source.as_mut().and_then(|v| v.as_object_mut())
                                    {
                                        obj.insert("duration".into(), serde_json::json!(ms));
                                    } else {
                                        m.history_source =
                                            Some(serde_json::json!({ "duration": ms }));
                                    }
                                    if m.link_title.as_deref().is_none_or(|tt| {
                                        let c = tt.trim();
                                        c.is_empty() || c == "Tin nhắn thoại" || c == "Video"
                                    }) {
                                        m.link_title = Some(format!(
                                            "Tin nhắn thoại ({:02}:{:02})",
                                            played_dur / 60,
                                            played_dur % 60
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    self.voice_player = Some(handle);
                    ctx.request_repaint();
                }
                GuiEvent::VoicePlaybackFallback { msg_id, notice } => {
                    if self.voice_loading_msg_id.as_deref() == Some(msg_id.as_str()) {
                        self.voice_loading_msg_id = None;
                    }
                    self.show_toast(notice);
                }
                GuiEvent::VoicePlaybackFailed { msg_id, error } => {
                    if self.voice_loading_msg_id.as_deref() == Some(msg_id.as_str()) {
                        self.voice_loading_msg_id = None;
                    }
                    self.show_toast(error);
                }
                GuiEvent::StickerImageFailed { key, permanent } => {
                    let remove_tex = handle_sticker_fetch_failure_ex(
                        &mut self.loading_stickers,
                        &mut self.failed_stickers,
                        &key,
                        std::time::Instant::now(),
                        permanent,
                    );
                    if remove_tex {
                        remove_cached_texture(
                            &mut self.sticker_textures,
                            &mut self.texture_lru,
                            &mut self.last_frame_textures,
                            &key,
                        );
                    }
                    ctx.request_repaint();
                    if !permanent && !is_sticker_fetch_exhausted(&self.failed_stickers, &key) {
                        ctx.request_repaint_after(STICKER_RETRY_COOLDOWN);
                    }
                }
                GuiEvent::BackupImageFetched { scope, key, result } => {
                    // The generation is part of the key, so this only releases the originating request.
                    if !scope.is_current() {
                        self.loading_stickers.remove(&key);
                        continue;
                    }
                    if !self.loading_stickers.contains(&key) {
                        continue;
                    }
                    match result {
                        Ok((image, permit)) => {
                            self.failed_stickers.remove(&key);
                            if let Some(evicted) = push_pending_texture_upload(
                                &mut self.pending_texture_uploads,
                                key,
                                PendingTextureUpload { image, backup: Some((scope, permit)) },
                            ) {
                                self.loading_stickers.remove(&evicted);
                            }
                        }
                        Err(BackupImageError::Stale) => {
                            self.loading_stickers.remove(&key);
                        }
                        Err(BackupImageError::Transient) => {
                            record_sticker_fetch_failure(
                                &mut self.failed_stickers,
                                &key,
                                std::time::Instant::now(),
                            );
                            if !is_sticker_fetch_exhausted(&self.failed_stickers, &key) {
                                ctx.request_repaint_after(STICKER_RETRY_COOLDOWN);
                            }
                        }
                        Err(BackupImageError::Permanent) => {
                            handle_sticker_fetch_failure_ex(
                                &mut self.loading_stickers,
                                &mut self.failed_stickers,
                                &key,
                                std::time::Instant::now(),
                                true,
                            );
                        }
                    }
                }
                GuiEvent::ZInstantCardLoaded { msg_id, card } => {
                    let key = format!("zinst_{msg_id}");
                    self.loading_stickers.remove(&key);
                    self.failed_stickers.remove(&key);
                    let card_richness = card.richness();
                    let target_zurl = card
                        .zinstant_html_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    for thread in &mut self.threads {
                        for m in &mut thread.messages {
                            let id_matches = m.id == msg_id || m.storage_message_id() == msg_id;
                            let cur_richness = m
                                .oa_card
                                .as_ref()
                                .map_or(0, crate::chat::OaRichCard::richness);
                            let same_zurl_upgradable = target_zurl.is_some_and(|z| {
                                m.oa_card
                                    .as_ref()
                                    .and_then(|c| c.zinstant_html_url.as_deref())
                                    .map(str::trim)
                                    == Some(z)
                            }) && card_richness > cur_richness;
                            if (id_matches && card_richness >= cur_richness) || same_zurl_upgradable
                            {
                                m.oa_card = Some(card.clone());
                                self.loading_stickers.remove(&format!("zinst_{}", m.id));
                                self.failed_stickers.remove(&format!("zinst_{}", m.id));
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                GuiEvent::StickerStoreLoaded(packs) => {
                    self.sticker_store_loading = false;
                    self.sticker_store_attempted = true;
                    let count = packs.len();
                    self.sticker_store_packs = packs;
                    if count > 0 {
                        self.status_msg = format!("Đã tải Kho Nhãn Dán Zalo ({count} bộ nhãn)");
                    } else {
                        self.status_msg = "Chưa tải được Kho Nhãn Dán Zalo (thử bấm Tải lại kho)".into();
                    }
                }
                GuiEvent::StickerPackItemsLoaded {
                    cate_id,
                    name,
                    items,
                } => {
                    self.loading_sticker_packs.remove(&cate_id);
                    let count = items.len();
                    if items.is_empty() {
                        self.failed_sticker_packs.insert(cate_id);
                        self.status_msg = format!("Chưa tải được bộ nhãn \"{name}\"");
                    } else {
                        self.failed_sticker_packs.remove(&cate_id);
                        if !self
                            .pinned_sticker_packs
                            .iter()
                            .any(|(id, _)| *id == cate_id)
                        {
                            self.pinned_sticker_packs.insert(0, (cate_id, name.clone()));
                        }
                        self.sticker_pack_items.insert(cate_id, items);
                        self.status_msg = format!("Đã mở bộ nhãn \"{name}\" ({count} nhãn dán)");
                    }
                }
                GuiEvent::StickerSearchResults { keyword, items } => {
                    self.sticker_search_loading = false;
                    let count = items.len();
                    self.sticker_search_results = items;
                    self.status_msg =
                        format!("Tìm thấy {count} nhãn dán cho từ khóa \"{keyword}\"");
                }
                GuiEvent::StickerSuggestKeywordsLoaded(kws) => {
                    for k in kws {
                        self.sticker_suggest_keywords.insert(k);
                    }
                }
                GuiEvent::ComposerStickerSuggestions { keyword, items } => {
                    self.composer_sticker_loading.remove(&keyword);
                    self.composer_sticker_cache.insert(keyword, items);
                }
                GuiEvent::LinkPreviewReady(meta) => {
                    self.loading_link_previews.remove(&meta.url);
                    if !meta.thumb.is_empty() {
                        let key = thumb_cache_key(&meta.thumb);
                        self.request_sticker_image(key, meta.thumb.clone());
                    }
                    let mut delta_threads = Vec::new();
                    for t in &mut self.threads {
                        let mut changed_msgs = Vec::new();
                        for m in &mut t.messages {
                            let matches_url = m.link_url.as_deref() == Some(meta.url.as_str())
                                || crate::chat::extract_first_url(&m.text).as_deref()
                                    == Some(meta.url.as_str());
                            if matches_url {
                                let mut updated_msg = false;
                                if m.link_url.is_none() {
                                    m.link_url = Some(meta.url.clone());
                                    updated_msg = true;
                                }
                                if (m.link_title.is_none()
                                    || m.link_title.as_deref() == Some(meta.url.as_str()))
                                    && !meta.title.is_empty()
                                {
                                    m.link_title = Some(meta.title.clone());
                                    updated_msg = true;
                                }
                                if m.link_desc.is_none() && !meta.desc.is_empty() {
                                    m.link_desc = Some(meta.desc.clone());
                                    updated_msg = true;
                                }
                                let old_thumb_expired = m
                                    .link_thumb
                                    .as_deref()
                                    .map(|th| {
                                        th.is_empty()
                                            || (th.contains("zpcloud.zdn.vn")
                                                && !self.sticker_textures.contains_key(&thumb_cache_key(th)))
                                    })
                                    .unwrap_or(true);
                                if old_thumb_expired && !meta.thumb.is_empty() {
                                    m.link_thumb = Some(meta.thumb.clone());
                                    updated_msg = true;
                                }
                                if m.link_src.is_none() && !meta.src.is_empty() {
                                    m.link_src = Some(meta.src.clone());
                                    updated_msg = true;
                                }
                                if updated_msg {
                                    changed_msgs.push(m.clone());
                                }
                            }
                        }
                        if !changed_msgs.is_empty() {
                            delta_threads.push(t.delta_clone(changed_msgs));
                        }
                    }
                    self.link_metadata_cache.insert(meta.url.clone(), meta);
                    self.persist_message_delta_async(delta_threads);
                }
                GuiEvent::MessageTranslated {
                    thread_id,
                    msg_id,
                    text,
                    generation,
                } => {
                    let key = crate::chat::translate_request_key(&thread_id, &msg_id);
                    // Bỏ completion cũ (user đã bấm Dịch lại với target khác).
                    if self.translate_generation.get(&key).copied().unwrap_or(0) != generation {
                        return;
                    }
                    self.translate_generation.remove(&key);
                    self.translate_pending.remove(&key);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        if let Some(m) = t
                            .messages
                            .iter_mut()
                            .find(|m| crate::message_navigation::message_matches_reference(m, &msg_id))
                        {
                            // Từ chối kết quả tới sau khi tin đã vanish.
                            if crate::chat::is_vanished_message(m) {
                                return;
                            }
                            m.translation = Some(text);
                        }
                    }
                }
                GuiEvent::GroupMembersLoaded { group_id, members } => {
                    self.fetching_group_members.remove(&group_id);
                    for m in &members {
                        if let Some(ref ava_url) = m.avatar {
                            if let Some(key) = avatar_cache_key(ava_url) {
                                self.request_sticker_image(key, ava_url.clone());
                            }
                        }
                    }
                    if let Some(t) = self.threads.iter_mut().find(|th| th.id == group_id) {
                        let name_by_id: HashMap<&str, &str> = members
                            .iter()
                            .filter(|m| is_displayable_sender_name(&m.name))
                            .map(|m| (m.id.as_str(), m.name.trim()))
                            .collect();
                        if !name_by_id.is_empty() {
                            for msg in &mut t.messages {
                                if is_displayable_sender_name(&msg.sender) {
                                    continue;
                                }
                                let uid_opt = crate::chat::sidebar_sender_id(msg).or_else(|| {
                                    let s = msg.sender.trim();
                                    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                                        .then(|| s.to_string())
                                });
                                if let Some(uid) = uid_opt {
                                    if let Some(&real_name) = name_by_id.get(uid.as_str()) {
                                        msg.sender = real_name.to_string();
                                    }
                                }
                            }
                        }
                        if !members.is_empty() {
                            t.presentation.members = members.clone();
                            t.presentation.member_count = Some(members.len() as u64);
                        }
                    }
                    self.group_members_map.insert(group_id, members);
                }
                GuiEvent::FriendStatusChecked {
                    user_id,
                    status,
                    online,
                    is_oa,
                } => {
                    self.checking_friend_status.remove(&user_id);
                    if is_oa {
                        for t in &mut self.threads {
                            if t.id == user_id {
                                t.presentation.is_oa = Some(true);
                            }
                        }
                        self.friend_status_map.remove(&user_id);
                    } else {
                        self.friend_status_map.insert(user_id.clone(), status);
                        if let Some(onl) = online {
                            self.user_online_map.insert(user_id.clone(), onl);
                        }
                        if let Some(ref mut prof) = self.phone_lookup_result {
                            if prof.user_id == user_id {
                                prof.friendship = status;
                            }
                        }
                    }
                }
                GuiEvent::PhoneLookupSuccess(res) => {
                    self.phone_lookup_loading = false;
                    self.phone_lookup_error = None;
                    self.phone_modal_open = true;
                    self.show_toast(format!("Đã tìm thấy tài khoản: {}", res.display_name));
                    self.friend_status_map
                        .insert(res.user_id.clone(), res.friendship);
                    self.phone_lookup_result = Some(res);
                }
                GuiEvent::PhoneLookupFailed(err) => {
                    self.phone_lookup_loading = false;
                    self.phone_lookup_result = None;
                    self.phone_modal_open = true;
                    self.phone_lookup_error = Some(err);
                }
                GuiEvent::SendFailed {
                    thread_id,
                    text,
                    error,
                    mentions,
                } => {
                    let active_tid = self
                        .threads
                        .get(self.selected_thread_index)
                        .map(|t| t.id.as_str());
                    if self.input_message.is_empty()
                        && !text.is_empty()
                        && (thread_id.is_empty() || active_tid == Some(thread_id.as_str()))
                    {
                        self.input_message = text;
                        self.composer_prev_text = self.input_message.clone();
                        self.composer_mentions = mentions;
                    } else if !thread_id.is_empty()
                        && !text.is_empty()
                        && active_tid != Some(thread_id.as_str())
                        && !self.draft_map.contains_key(&thread_id)
                    {
                        let mentions_json = if mentions.is_empty() {
                            String::new()
                        } else {
                            serde_json::to_string(&mentions).unwrap_or_default()
                        };
                        self.draft_map.insert(thread_id.clone(), text.clone());
                        if !mentions.is_empty() {
                            self.draft_mentions_map
                                .insert(thread_id.clone(), mentions);
                        } else {
                            self.draft_mentions_map.remove(&thread_id);
                        }
                        self.draft_threads.insert(thread_id.clone());
                        let reply_ref = self
                            .draft_reply_map
                            .get(&thread_id)
                            .cloned()
                            .unwrap_or_default();
                        self.persist_gui_db_write_async(worker::GuiDbWrite::SetDraft {
                            thread_id,
                            text,
                            reply_ref,
                            mentions_json,
                            updated_at: crate::login::unix_now() as i64,
                        });
                    }
                    self.status_msg = format!("Không gửi được: {error}");
                }
                GuiEvent::CallCameraFailed { generation, error } => {
                    let current = self.video_frames.state.lock().map(|state| {
                        state.active && state.generation == generation
                    }).unwrap_or(false);
                    if current {
                        if let Some(call) = self.active_call.as_mut() {
                            call.cam_enabled = false;
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::SetCallMediaState {
                                    is_on_mic: !call.mic_muted,
                                    is_on_cam: false,
                                });
                            }
                        }
                        self.status_msg = format!("Không thể bật camera: {error}");
                    }
                }
                GuiEvent::CallStateChanged(state) => {
                    if state == "free" {
                        // Keep modal open if there is a rejection reason so the user can read it
                        let has_error = self
                            .active_call
                            .as_ref()
                            .and_then(|c| c.error_reason.as_ref())
                            .is_some();
                        clear_call_video_textures(
                            &mut self.sticker_textures,
                            &mut self.texture_lru,
                            &mut self.last_frame_textures,
                            true,
                        );
                        if !has_error {
                            self.active_call = None;
                        }
                    } else if let Some(ref mut call) = self.active_call {
                        let was_connected =
                            call.state_label == "Đang trong cuộc gọi (Pure-Rust VoIP)";
                        if state == "incall" || state == "connected" {
                            call.is_incoming_ringing = false;
                        }
                        if call.error_reason.is_none() {
                            call.state_label = match state.as_str() {
                                "calling" | "ringing" => "Đang đổ chuông…".into(),
                                "incoming_ringing" => "Cuộc gọi đến đang đổ chuông…".into(),
                                "connecting" => "Đang kết nối luồng âm thanh/video…".into(),
                                "incall" | "connected" => {
                                    "Đang trong cuộc gọi (Pure-Rust VoIP)".into()
                                }
                                _ => format!("Đang kết nối ({state})…"),
                            };
                        }
                        if (state == "incall" || state == "connected")
                            && !was_connected
                            && call.is_video
                            && !call.cam_enabled
                        {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::SetCallMediaState {
                                    is_on_mic: !call.mic_muted,
                                    is_on_cam: false,
                                });
                            }
                        }
                    }
                }
                GuiEvent::IncomingCall {
                    call_id: _,
                    caller_id,
                    caller_name,
                    is_video,
                    is_group,
                } => {
                    #[cfg(windows)]
                    self.restore_windows_tray(ctx);
                    let resolved_name = self
                        .threads
                        .iter()
                        .find(|t| t.id == caller_id)
                        .map(|t| t.name.clone())
                        .unwrap_or(caller_name);
                    self.status_msg =
                        incoming_call_status_text(self.app_locked, &resolved_name, is_video);
                    let cam_enabled = if is_video {
                        let (_, cams, scanning) =
                            crate::media::list_media_devices_nonblocking(false);
                        incoming_initial_cam_enabled(true, &cams, scanning)
                    } else {
                        false
                    };
                    self.active_call = Some(ActiveCallOverlay::new(
                        caller_id,
                        resolved_name,
                        is_video,
                        is_group,
                        "Cuộc gọi đến đang đổ chuông…".into(),
                        cam_enabled,
                        true,
                    ));
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                        egui::UserAttentionType::Critical,
                    ));
                }
                GuiEvent::CallRejected { code, reason } => {
                    self.status_msg = format!("⚠️ Từ chối cuộc gọi (mã {code}): {reason}");
                    if let Some(ref mut call) = self.active_call {
                        call.state_label = "Không thể thực hiện cuộc gọi".into();
                        call.error_code = Some(code);
                        call.error_reason = Some(reason);
                    }
                }
                GuiEvent::StatusUpdate(msg) => {
                    self.status_msg = msg;
                }
                GuiEvent::ScriptToast { message, .. } => {
                    self.show_toast(self.mask_toast_if_locked("Thông báo mới", message));
                }
                GuiEvent::ImageCopyFinished(result) => match result {
                    Ok(()) => self.show_toast("Đã sao chép hình ảnh vào bộ nhớ tạm"),
                    Err(err) => self.show_toast(format!("⚠️ Không thể sao chép hình ảnh: {err}")),
                },
                GuiEvent::GroupLeft {
                    uin,
                    activation_gen,
                    group_id,
                    success,
                    error,
                } => {
                    if !crate::chat::matches_account_activation(
                        &uin,
                        activation_gen,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    if success {
                        if self.archived_state.on_group_left(&group_id) {
                            self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
                            self.thread_list_cache = None;
                        }
                        self.show_toast("Đã rời nhóm thành công");
                    } else if let Some(err) = error {
                        self.show_toast(format!("Rời nhóm thất bại: {err}"));
                    }
                }
                GuiEvent::ScriptLogsUpdated { .. } => {
                    // Drawer Scripts đọc log trực tiếp từ DB khi render nên chỉ cần repaint.
                    ctx.request_repaint();
                }
                GuiEvent::HistoryReachedStart {
                    thread_id,
                    account_uin,
                } => {
                    if !account_uin.is_empty()
                        && !self.user_uin.is_empty()
                        && account_uin != self.user_uin
                    {
                        continue;
                    }
                    self.history_reached_start.insert(thread_id);
                    self.show_toast("Đã hiển thị toàn bộ lịch sử tin nhắn của cuộc trò chuyện này");
                }
                GuiEvent::HistoryLoadFinished {
                    thread_id,
                    account_uin,
                    completed,
                } => {
                    if !account_uin.is_empty()
                        && !self.user_uin.is_empty()
                        && account_uin != self.user_uin
                    {
                        continue;
                    }
                    self.hydrating_threads.remove(&thread_id);
                    if completed {
                        self.hydrated_threads.insert(thread_id);
                    }
                }
                GuiEvent::HistoryStatusUpdate { text, account_uin } => {
                    if !account_uin.is_empty()
                        && !self.user_uin.is_empty()
                        && account_uin != self.user_uin
                    {
                        continue;
                    }
                    self.status_msg = text;
                }
                GuiEvent::GroupNoteLoaded { thread_id, uin, note, watch, error } => {
                    self.group_note_loading.remove(&thread_id);
                    // Stale (đổi acc trước khi worker trả) → bỏ, không đè cache acc mới.
                    if uin != self.user_uin {
                        return;
                    }
                    match note {
                        Some(n) => {
                            // Không đè draft user đang gõ: chỉ nạp khi chưa ai sửa.
                            if !self.group_note_edited_at.contains_key(&thread_id)
                                && !self.group_note_drafts.contains_key(&thread_id)
                            {
                                self.group_note_drafts.insert(thread_id.clone(), n);
                            }
                            self.group_watch_cache.insert(thread_id.clone(), watch);
                            self.group_note_loaded.insert(thread_id.clone());
                            self.group_note_load_error.remove(&thread_id);
                        }
                        None => {
                            self.group_note_load_error.insert(
                                thread_id.clone(),
                                error.unwrap_or_else(|| "Không mở được DB".to_string()),
                            );
                        }
                    }
                }
                GuiEvent::GroupNoteSaved { thread_id, saved_at_label, error } => {
                    match error {
                        None => {
                            self.group_note_saved_label.insert(thread_id.clone(), saved_at_label);
                            // Thành công mới clear pending; fail giữ lại để tick sau retry.
                            self.group_note_edited_at.remove(&thread_id);
                            self.group_note_save_retry_at.remove(&thread_id);
                        }
                        Some(e) => {
                            self.group_note_saved_label.insert(
                                thread_id.clone(),
                                "Lưu thất bại, sẽ thử lại".to_string(),
                            );
                            // Giữ group_note_edited_at (pending) + đánh dấu mốc retry.
                            self.group_note_save_retry_at
                                .insert(thread_id.clone(), std::time::Instant::now());
                            let _ = e;
                        }
                    }
                }
                GuiEvent::GroupStatsReady { thread_id, uin, stats } => {
                    self.group_stats_loading.remove(&thread_id);
                    if uin != self.user_uin {
                        return;
                    }
                    self.group_stats_cache
                        .insert(thread_id, (std::time::Instant::now(), stats));
                }
                GuiEvent::RefreshFinished {
                    threads,
                    messages,
                    errors,
                    manual,
                } => {
                    if messages > 0 {
                        self.hydrated_threads.clear();
                        self.reload_selected_history();
                    }
                    let msg = if errors.is_empty() {
                        format!("✅ Đã làm mới {threads} hội thoại ({messages} tin nhắn)")
                    } else {
                        format!(
                            "⚠️ Làm mới {threads} hội thoại · {} lỗi (vd. {})",
                            errors.len(),
                            errors[0]
                        )
                    };
                    self.status_msg = msg.clone();
                    if manual {
                        self.show_toast(msg);
                    }
                }
                GuiEvent::ScheduledListUpdated => {
                    let prev_cnt = self.scheduled_items.len();
                    let prev_failed_ids: HashSet<i64> = self
                        .scheduled_items
                        .iter()
                        .filter(|s| s.status == "failed")
                        .map(|s| s.id)
                        .collect();
                    self.refresh_scheduled_items();
                    let newly_failed: Vec<&crate::scheduler::ScheduledMessage> = self
                        .scheduled_items
                        .iter()
                        .filter(|s| s.status == "failed" && !prev_failed_ids.contains(&s.id))
                        .collect();
                    if let Some(first_fail) = newly_failed.first() {
                        let reason = if first_fail.error_msg.trim().is_empty() {
                            "Không thể gửi tin nhắn hẹn giờ".to_string()
                        } else {
                            first_fail.error_msg.trim().to_string()
                        };
                        if newly_failed.len() > 1 {
                            self.show_toast(format!(
                                "⚠ {} tin hẹn giờ gửi thất bại (vd: {reason})",
                                newly_failed.len()
                            ));
                        } else {
                            self.show_toast(format!("⚠ Tin hẹn giờ gửi thất bại: {reason}"));
                        }
                    } else if self.scheduled_items.len() < prev_cnt {
                        if self.settings.enable_notifications
                            && self.settings.play_notification_sound
                        {
                            crate::media::play_notification_chime();
                        }
                        self.show_toast("⏰ Đã gửi tự động tin nhắn hẹn giờ / nhắc hẹn");
                    }
                }
                GuiEvent::ReminderDue(items) => {
                    if items.is_empty() {
                        return;
                    }
                    if self.settings.enable_notifications && self.settings.play_notification_sound {
                        crate::media::play_notification_chime();
                    }
                    for r in &items {
                        if !self.reminder_due_pending.iter().any(|p| {
                            p.thread_id == r.thread_id && p.msg_id == r.msg_id && p.due_at == r.due_at
                        }) {
                            self.reminder_due_pending.push(r.clone());
                        }
                    }
                    self.refresh_draft_reminder_cache();
                    let first = &items[0];
                    let preview: String = first.text_preview.chars().take(80).collect();
                    let extra = if items.len() > 1 {
                        format!(" (+{} nhắc khác)", items.len() - 1)
                    } else {
                        String::new()
                    };
                    let raw_toast =
                        format!("⏰ Nhắc tin: {preview}{extra} — bấm vào đây để xem");
                    self.show_toast(
                        self.mask_toast_if_locked("⏰ Bạn có nhắc hẹn đến hạn", raw_toast),
                    );
                }
                GuiEvent::ReminderListUpdated => {
                    self.refresh_draft_reminder_cache();
                }
                GuiEvent::SyncFinished {
                    added,
                    errors,
                    cancelled,
                } => {
                    if added > 0 {
                        self.history_reached_start.clear();
                        self.hydrated_threads.clear();
                        self.hydrating_threads.clear();
                    }
                    let mut msg = if !cancelled && added == 0 && errors.is_empty() {
                        let total_have: usize = self
                            .threads
                            .iter()
                            .filter(|t| t.is_group || t.name.contains("Cloud của tôi"))
                            .map(|t| t.messages.len())
                            .sum();
                        format!(
                            "Đồng bộ xong: đã có đầy đủ {total_have} tin nhắn Nhóm/Cloud mới nhất (0 tin cũ hơn trên máy chủ)"
                        )
                    } else {
                        let head = if cancelled {
                            "Đã dừng đồng bộ"
                        } else {
                            "Đồng bộ xong"
                        };
                        format!("{head}: lưu thêm {added} tin cũ")
                    };
                    if let Some(first) = errors.first() {
                        msg.push_str(&format!(" · {} lỗi (vd. {first})", errors.len()));
                    }
                    self.status_msg = msg.clone();
                    self.show_toast(msg);
                }
                GuiEvent::UpdateCheckFinished { result, silent } => {
                    self.update_checking = false;
                    match result {
                        Ok(info) => {
                            if info.has_update {
                                let msg = format!(
                                    "🚀 Có bản cập nhật mới v{} trên GitHub (hiện tại: v{})",
                                    info.latest_version, info.current_version
                                );
                                self.update_status = msg.clone();
                                let is_skipped = silent
                                    && !self.settings.skipped_update_version.is_empty()
                                    && self.settings.skipped_update_version == info.latest_version;
                                let already_notified = self.last_notified_update_version.as_deref()
                                    == Some(info.latest_version.as_str());
                                if !is_skipped {
                                    self.show_toast(msg);
                                    if !already_notified || !silent {
                                        self.last_notified_update_version =
                                            Some(info.latest_version.clone());
                                        self.update_modal_open = true;
                                        self.update_banner_dismissed = false;
                                        if self.settings.enable_notifications {
                                            crate::updater::notify_os_new_update(
                                                &info.latest_version,
                                                &info.current_version,
                                                &info.release_title,
                                            );
                                        }
                                    }
                                }
                            } else {
                                self.update_status = format!(
                                    "✅ Bạn đang sử dụng phiên bản mới nhất (v{})",
                                    info.current_version
                                );
                                if !silent {
                                    self.show_toast(&self.update_status.clone());
                                }
                            }
                            self.update_info = Some(info);
                        }
                        Err(e) => {
                            self.update_status = format!("⚠️ Không kiểm tra được cập nhật: {e}");
                            if !silent {
                                self.show_toast(&self.update_status.clone());
                            }
                        }
                    }
                }
                GuiEvent::UpdateDownloadStatus {
                    downloading,
                    message,
                } => {
                    self.update_downloading = downloading;
                    if !downloading {
                        self.update_progress = None;
                    }
                    self.update_status = message.clone();
                    self.show_toast(message);
                }
                GuiEvent::UpdateDownloadProgress { downloaded, total } => {
                    self.update_downloading = true;
                    self.update_progress = Some((downloaded, total));
                }
                GuiEvent::UpdateAppliedAndRestarting(ver) => {
                    self.update_downloading = false;
                    self.show_toast(format!("✅ Đã cập nhật lên v{ver} — Đang khởi động lại…"));
                    self.allow_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                GuiEvent::SocialProfileLoaded(res) => {
                    self.feed_loading_profile = false;
                    self.account_profile_loading = false;
                    match res {
                        Ok(prof) => {
                            self.feed_profile = Some(prof);
                            self.feed_profile_error = None;
                        }
                        Err(e) => {
                            self.feed_profile_error = Some(e);
                        }
                    }
                }
                GuiEvent::SocialAvatarsLoaded(res) => {
                    self.feed_loading_avatars = false;
                    match res {
                        Ok(photos) => {
                            self.feed_avatars = photos;
                            self.feed_avatars_error = None;
                        }
                        Err(e) => {
                            self.feed_avatars_error = Some(e);
                        }
                    }
                }
                GuiEvent::SocialTimelineLoaded(res) => {
                    self.feed_loading_timeline = false;
                    match res {
                        Ok((profiles, items)) => {
                            self.feed_friend_profiles = profiles;
                            self.feed_items = items;
                        }
                        Err(e) => {
                            self.feed_profile_error = Some(e);
                        }
                    }
                }
                GuiEvent::MuteSnapshotSynced { mute_map, .. } => {
                    let now_ts = crate::login::unix_now() as i64;
                    apply_mute_snapshot_to_state(
                        &mut self.settings.muted_threads,
                        &mut self.threads,
                        mute_map,
                        now_ts,
                    );
                    self.settings.save();
                    self.persist_threads_async();
                    self.sync_window_title_unread(ctx);
                }
                GuiEvent::PinnedSnapshotSynced { pinned_ids, .. } => {
                    let sanitized = crate::chat::sanitize_pinned_thread_ids(&pinned_ids);
                    self.settings.pinned_threads = sanitized;
                    crate::chat::apply_pinned_threads(
                        &mut self.threads,
                        &self.settings.pinned_threads,
                    );
                    self.thread_list_cache = None;
                    self.settings.save();
                    self.persist_threads_async();
                }
                GuiEvent::MuteEventsReceived { events, .. } => {
                    if apply_mute_events_to_state(
                        &mut self.settings.muted_threads,
                        &mut self.threads,
                        events,
                    ) {
                        self.settings.save();
                        self.persist_threads_async();
                        self.sync_window_title_unread(ctx);
                    }
                }
                GuiEvent::GroupEventsReceived { events, .. } => {
                    self.apply_group_control_events(events);
                }
                GuiEvent::SendSeenFailed { thread_id, gmi } => {
                    if self
                        .last_sent_seen
                        .get(&thread_id)
                        .is_some_and(|prev| prev == &gmi)
                    {
                        self.last_sent_seen.remove(&thread_id);
                    }
                }
                GuiEvent::ArchivedChatStatusSynced {
                    uin,
                    activation_gen,
                    enabled,
                } => {
                    if !crate::chat::matches_account_activation(
                        &uin,
                        activation_gen,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    let crate::chat::SplitPriorityUpdateEffect::Apply(effective) =
                        self.split_priority_state.on_synced(enabled)
                    else {
                        continue;
                    };
                    let map_changed = self
                        .settings
                        .split_priority_inbox_by_uin
                        .get(&uin)
                        .copied()
                        != Some(effective);
                    if map_changed {
                        self.settings
                            .split_priority_inbox_by_uin
                            .insert(uin, effective);
                    }
                    if self.settings.split_priority_inbox != effective {
                        self.settings.split_priority_inbox = effective;
                        if !effective && self.thread_filter == ThreadFilter::Other {
                            self.thread_filter = ThreadFilter::All;
                        }
                        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
                        self.thread_list_cache = None;
                        self.settings.save();
                    } else if map_changed {
                        self.settings.save();
                    }
                }
                GuiEvent::ArchivedChatStatusUpdated {
                    uin,
                    activation_gen,
                    enabled,
                    previous,
                    op_seq,
                    error,
                } => {
                    if !crate::chat::matches_account_activation(
                        &uin,
                        activation_gen,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    let effect = self.split_priority_state.on_update_result(
                        op_seq,
                        enabled,
                        previous,
                        error.is_none(),
                    );
                    if let crate::chat::SplitPriorityUpdateEffect::Apply(effective) = effect {
                        self.settings.split_priority_inbox = effective;
                        self.settings
                            .split_priority_inbox_by_uin
                            .insert(uin, effective);
                        if !effective && self.thread_filter == ThreadFilter::Other {
                            self.thread_filter = ThreadFilter::All;
                        }
                        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
                        self.thread_list_cache = None;
                        self.settings.save();
                    }
                    if let Some(err) = error {
                        self.show_toast(format!("Không thể đồng bộ mục Ưu tiên/Khác: {err}"));
                    }
                }
                GuiEvent::ArchivedChatListSynced {
                    uin,
                    activation_gen,
                    items,
                    version,
                } => {
                    if !crate::chat::matches_account_activation(
                        &uin,
                        activation_gen,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    if self.archived_state.apply_synced_list(items, version) {
                        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
                        self.thread_list_cache = None;
                    }
                }
                GuiEvent::ArchivedThreadUpdated {
                    uin,
                    activation_gen,
                    thread_id,
                    is_group,
                    archived,
                    previous_archived,
                    op_seq,
                    version,
                    synced_snapshot,
                    error,
                } => {
                    if !crate::chat::matches_account_activation(
                        &uin,
                        activation_gen,
                        &self.user_uin,
                        crate::account_manager::account_epoch(),
                    ) {
                        continue;
                    }
                    if self.archived_state.apply_thread_updated(
                        &thread_id,
                        is_group,
                        archived,
                        previous_archived,
                        op_seq,
                        version,
                        synced_snapshot,
                        error.is_none(),
                    ) {
                        self.archived_ui_rev = self.archived_ui_rev.wrapping_add(1);
                        self.thread_list_cache = None;
                    }
                    if let Some(err) = error {
                        self.show_toast(format!("Không thể chuyển mục hội thoại: {err}"));
                    }
                }
                GuiEvent::PhoneSyncProgress {
                    uin,
                    progress,
                    status,
                } => {
                    if !uin.is_empty() && self.user_uin != uin {
                        continue;
                    }
                    self.phone_sync_progress = progress;
                    self.phone_sync_status = status.clone();
                    self.status_msg = status;
                }
                GuiEvent::PhoneSyncFinished {
                    uin,
                    threads,
                    protocol,
                    added,
                    phone_added,
                    cloud_added,
                    active_threads,
                    conversations_discovered,
                    cancelled,
                    failure_reason,
                    error,
                    phone_error,
                    warnings,
                } => {
                    if !uin.is_empty() && self.user_uin != uin {
                        continue;
                    }
                    self.phone_sync_progress = 0.0;
                    if added > 0 || phone_added > 0 || cloud_added > 0 || !threads.is_empty() {
                        self.history_reached_start.clear();
                        self.hydrated_threads.clear();
                        self.hydrating_threads.clear();
                    }
                    if !threads.is_empty() {
                        let persist_partial = error.is_some() || cancelled;
                        let mut partial_deltas = Vec::new();
                        for mut nt in threads {
                            let is_pinned = crate::chat::is_valid_pinned_conversation_id(&nt.id)
                                && (nt.presentation.pinned
                                    || self.settings.pinned_threads.contains(&nt.id)
                                    || crate::chat::is_pinned_in_list(
                                        &nt.id,
                                        nt.is_group,
                                        &self.settings.pinned_threads,
                                    ));
                            nt.presentation.pinned = is_pinned;
                            if persist_partial && !nt.messages.is_empty() && !nt.id.is_empty() && nt.id != "0" {
                                partial_deltas.push(nt.delta_clone(nt.messages.clone()));
                            }
                            if let Some(existing) = self.threads.iter_mut().find(|t| t.id == nt.id)
                            {
                                crate::chat::merge_thread_into(existing, nt, true);
                                existing.presentation.pinned =
                                    crate::chat::is_pinned_in_list(
                                        &existing.id,
                                        existing.is_group,
                                        &self.settings.pinned_threads,
                                    );
                            } else if !nt.id.is_empty() && nt.id != "0" {
                                self.threads.push(nt);
                            }
                        }
                        self.settings.save();
                        if !partial_deltas.is_empty()
                            && !self.account_switch_in_flight
                            && crate::account_manager::is_safe_uin(&self.user_uin)
                        {
                            if let Some(wtx) = WORKER_TX.get() {
                                let _ = wtx.send(WorkerCmd::PersistMessageDelta {
                                    uin: self.user_uin.clone(),
                                    epoch: self.active_account_epoch,
                                    wipe_gen: self.local_wipe_gen,
                                    threads: partial_deltas,
                                    with_user_state: false,
                                });
                            }
                        }
                        self.persist_threads_async();
                    }
                    let report = crate::history_sync::PhoneSyncReport {
                        protocol,
                        added,
                        phone_added,
                        cloud_added,
                        active_threads,
                        conversations_discovered,
                        failure_reason,
                        error,
                        warnings,
                    };
                    let msg = phone_sync_completion_message(
                        &report,
                        cancelled,
                        phone_error.as_deref(),
                    );
                    self.phone_sync_last_report = Some(report);
                    self.phone_sync_status = msg.clone();
                    self.status_msg = msg.clone();
                    self.show_toast(msg);
                }
                GuiEvent::MessagePinResult {
                    epoch,
                    thread_id,
                    msg_id,
                    pin,
                    topic_id,
                    error,
                } => {
                    if epoch != self.active_account_epoch {
                        continue;
                    }
                    if let Some(err) = error {
                        let mut delta_threads = Vec::new();
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            let rolled_back = t.messages.iter_mut().find(|m| m.id == msg_id).map(|m| {
                                m.is_pinned = !pin;
                                if pin {
                                    m.board_topic_id.clear();
                                }
                                m.clone()
                            });
                            if let Some(m) = rolled_back {
                                delta_threads.push(t.delta_clone(vec![m]));
                            }
                        }
                        self.persist_message_delta_async(delta_threads);
                        self.persist_threads_async();
                        let action_label = if pin {
                            "Không ghim được tin nhắn"
                        } else {
                            "Không bỏ ghim được tin nhắn"
                        };
                        let msg = format!("⚠️ {action_label}: {err}");
                        self.status_msg = msg.clone();
                        self.show_toast(msg);
                    } else {
                        let mut delta_threads = Vec::new();
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            let updated = t.messages.iter_mut().find(|m| m.id == msg_id).map(|m| {
                                m.is_pinned = pin;
                                if pin {
                                    if !topic_id.is_empty() {
                                        m.board_topic_id = topic_id.clone();
                                    }
                                } else {
                                    m.board_topic_id.clear();
                                }
                                m.clone()
                            });
                            if let Some(m) = updated {
                                delta_threads.push(t.delta_clone(vec![m]));
                            }
                        }
                        if !pin {
                            if let Some(list) = self.board_pins_by_thread.get_mut(&thread_id) {
                                list.retain(|topic| {
                                    !topic.msg_ids.iter().any(|id| id == &msg_id)
                                });
                            }
                        }
                        let ok_msg = if pin {
                            "Đã ghim tin nhắn".to_string()
                        } else {
                            "Đã bỏ ghim tin nhắn".to_string()
                        };
                        self.status_msg = ok_msg.clone();
                        self.show_toast(ok_msg);
                        self.persist_message_delta_async(delta_threads);
                        self.persist_threads_async();
                        self.maybe_refresh_board_pins(true);
                    }
                }
                GuiEvent::PollDetailLoaded { poll_id, result } => {
                    let st = self.polls.entry(poll_id).or_default();
                    st.loading = false;
                    match result {
                        Ok(detail) => {
                            st.detail = Some(detail);
                            st.error = None;
                        }
                        // A failed refresh keeps the last good detail on screen.
                        Err(e) if st.detail.is_none() => st.error = Some(e),
                        Err(_) => {}
                    }
                }
                GuiEvent::PollVoted { poll_id, result } => {
                    let st = self.polls.entry(poll_id).or_default();
                    st.voting = false;
                    let toast = match result {
                        Ok(options) => {
                            st.draft = None;
                            if let Some(d) = st.detail.as_mut() {
                                d.apply_vote_reply(options);
                            }
                            // The worker re-reads the poll right after a vote.
                            st.loading = true;
                            "Đã lưu bình chọn".to_string()
                        }
                        Err(e) => format!("Có lỗi xảy ra trong quá trình bình chọn: {e}"),
                    };
                    self.show_toast(toast);
                }
                GuiEvent::PollCreated {
                    epoch,
                    group_id,
                    result,
                } => {
                    if epoch != self.active_account_epoch {
                        continue;
                    }
                    match result {
                        Ok(detail) => {
                            let pid = detail.poll_id.clone();
                            if !pid.is_empty() {
                                let st = self.polls.entry(pid.clone()).or_default();
                                st.detail = Some(detail);
                                st.loading = false;
                                st.error = None;
                                let list = self
                                    .group_polls_by_thread
                                    .entry(group_id)
                                    .or_default();
                                if !list.contains(&pid) {
                                    list.insert(0, pid);
                                }
                            }
                            self.create_poll_modal = None;
                            self.show_toast("Đã tạo cuộc bình chọn mới");
                            self.maybe_refresh_group_polls(true);
                        }
                        Err(e) => {
                            if let Some(m) = self.create_poll_modal.as_mut() {
                                m.submitting = false;
                                m.error = Some(e.clone());
                            }
                            self.show_toast(format!("Không tạo được bình chọn: {e}"));
                        }
                    }
                }
                GuiEvent::PollOptionAdded { poll_id, result } => {
                    let st = self.polls.entry(poll_id).or_default();
                    st.adding_option = false;
                    let toast = match result {
                        Ok(options) => {
                            st.new_option_draft.clear();
                            st.adding_option_open = false;
                            st.draft = None;
                            if let Some(d) = st.detail.as_mut() {
                                d.apply_vote_reply(options);
                            }
                            st.loading = true;
                            "Đã thêm phương án và bình chọn".to_string()
                        }
                        Err(e) => format!("Không thêm được phương án: {e}"),
                    };
                    self.show_toast(toast);
                }
                GuiEvent::PollLocked { poll_id, result } => {
                    let st = self.polls.entry(poll_id).or_default();
                    st.locking = false;
                    st.confirm_lock = false;
                    let toast = match result {
                        Ok(()) => {
                            if let Some(d) = st.detail.as_mut() {
                                d.closed = true;
                            }
                            st.draft = None;
                            st.loading = true;
                            "Đã khóa cuộc bình chọn".to_string()
                        }
                        Err(e) => format!("Không khóa được bình chọn: {e}"),
                    };
                    self.show_toast(toast);
                }
                GuiEvent::GroupPollsLoaded {
                    epoch,
                    group_id,
                    result,
                } => {
                    if epoch != self.active_account_epoch {
                        continue;
                    }
                    if let Ok(polls) = result {
                        let mut by_question: HashMap<String, (String, String)> = HashMap::new();
                        let mut ids: Vec<String> = Vec::new();
                        for detail in polls {
                            let pid = detail.poll_id.clone();
                            if pid.is_empty() {
                                continue;
                            }
                            let q_norm = crate::poll::normalize_poll_question(&detail.question);
                            if !q_norm.is_empty() {
                                by_question
                                    .entry(q_norm)
                                    .or_insert_with(|| (pid.clone(), detail.question.clone()));
                            }
                            if !ids.contains(&pid) {
                                ids.push(pid.clone());
                            }
                            let st = self.polls.entry(pid).or_default();
                            if !st.voting && !st.adding_option && !st.locking {
                                st.detail = Some(detail);
                                st.loading = false;
                                st.error = None;
                            }
                        }
                        self.group_polls_by_thread.insert(group_id.clone(), ids);
                        if !by_question.is_empty() {
                            if let Some(t) = self.threads.iter_mut().find(|t| t.id == group_id) {
                                let mut repaired = Vec::new();
                                for m in &mut t.messages {
                                    if crate::poll::poll_ref(m).is_some() {
                                        continue;
                                    }
                                    if let Some(q_extracted) =
                                        crate::poll::extract_legacy_poll_question_from_text(&m.text)
                                    {
                                        let q_norm =
                                            crate::poll::normalize_poll_question(&q_extracted);
                                        if let Some((pid, real_q)) = by_question.get(&q_norm) {
                                            let pr = crate::poll::PollRef {
                                                poll_id: pid.clone(),
                                                action: "vote".to_string(),
                                                question: real_q.clone(),
                                            };
                                            m.kind = crate::message_model::MessageKind::System;
                                            m.wire_ref.original_type =
                                                Some(serde_json::Value::String("group.poll".into()));
                                            m.wire_ref.fields.insert(
                                                "content".into(),
                                                crate::poll::wire_content_for_poll_ref(&pr),
                                            );
                                            repaired.push(m.clone());
                                        }
                                    }
                                }
                                if !repaired.is_empty() {
                                    let delta = t.delta_clone(repaired);
                                    self.persist_message_delta_async(vec![delta]);
                                }
                            }
                        }
                    }
                }
                GuiEvent::BoardPinsUpdated {
                    epoch,
                    thread_id,
                    topics,
                    error,
                } => {
                    if epoch != self.active_account_epoch {
                        continue;
                    }
                    if error.is_none() {
                        self.board_pins_by_thread
                            .insert(thread_id.clone(), topics.clone());
                        let pinned_ids: Vec<String> =
                            topics.iter().map(|t| t.id.clone()).collect();
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            let mut changed_msgs = Vec::new();
                            for m in t.messages.iter_mut() {
                                let mut found: Option<&crate::chat::BoardTopic> = None;
                                for topic in &topics {
                                    if topic.msg_ids.iter().any(|id| {
                                        id == &m.id
                                            || (!m.client_message_id.is_empty()
                                                && id == &m.client_message_id)
                                    }) {
                                        found = Some(topic);
                                        break;
                                    }
                                }
                                let mut msg_changed = false;
                                match found {
                                    Some(topic) => {
                                        if !m.is_pinned || m.board_topic_id != topic.id {
                                            m.is_pinned = true;
                                            m.board_topic_id = topic.id.clone();
                                            msg_changed = true;
                                        }
                                    }
                                    None => {
                                        if m.is_pinned && !pinned_ids.contains(&m.board_topic_id) {
                                            m.is_pinned = false;
                                            m.board_topic_id.clear();
                                            msg_changed = true;
                                        }
                                    }
                                }
                                if msg_changed {
                                    changed_msgs.push(m.clone());
                                }
                            }
                            if !changed_msgs.is_empty() {
                                let delta = t.delta_clone(changed_msgs);
                                self.persist_message_delta_async(vec![delta]);
                            }
                        }
                    }
                }
                GuiEvent::ProxyUpdated(res) => match res {
                    Ok(Some(url)) => {
                        let redacted = crate::session::redact_proxy_url(&url);
                        self.settings.proxy_url = url;
                        self.settings.save();
                        let msg = format!("🌐 Đã áp dụng Proxy: {redacted}");
                        self.status_msg = msg.clone();
                        self.show_toast(msg);
                    }
                    Ok(None) => {
                        self.settings.proxy_url.clear();
                        self.settings.save();
                        let msg = "🌐 Đã tắt Proxy (kết nối trực tiếp)".to_string();
                        self.status_msg = msg.clone();
                        self.show_toast(msg);
                    }
                    Err(e) => {
                        let msg = format!("⚠️ Lỗi cấu hình Proxy: {e}");
                        self.status_msg = msg.clone();
                        self.show_toast(msg);
                    }
                },
                GuiEvent::DownloadStarted {
                    id,
                    origin,
                    file_name,
                } => {
                    if origin.applies_to(&self.user_uin, self.active_account_epoch) {
                        self.active_downloads.insert(
                            id,
                            ActiveDownload {
                                origin,
                                file_name,
                                received: 0,
                                total: None,
                            },
                        );
                    }
                }
                GuiEvent::DownloadProgress {
                    id,
                    origin,
                    received,
                    total,
                } => {
                    if let Some(entry) = self
                        .active_downloads
                        .get_mut(&id)
                        .filter(|d| d.origin == origin)
                    {
                        entry.received = received;
                        entry.total = total;
                    }
                }
                GuiEvent::DownloadFinished { id, origin, result } => {
                    self.active_downloads.remove(&id);
                    if let Some(res) = result.filter(|_| {
                        origin.applies_to(&self.user_uin, self.active_account_epoch)
                    }) {
                        self.report_file_download(res);
                    }
                }
                GuiEvent::FileDownloaded(res) => self.report_file_download(res),
                GuiEvent::MediaSaved { url, result } => {
                    self.saving_media.remove(&url);
                    match result {
                        Ok((fname, path)) => self.show_toast_with_reveal(
                            format!("Đã lưu \"{fname}\" tại {path}"),
                            path,
                        ),
                        Err(e) => self.show_toast(format!("Lỗi tải về: {e}")),
                    }
                }
                GuiEvent::PrintImageReady {
                    request_id,
                    printers,
                    image_bytes,
                    image_dims,
                    preview,
                } => {
                    if let Some(modal) = self.image_print_modal.as_mut() {
                        if modal.request_id == request_id {
                            modal.loading = false;
                            modal.error = None;
                            modal.printers = printers;
                            if let Some(matched) = modal
                                .printers
                                .iter()
                                .find(|p| p.name.eq_ignore_ascii_case(modal.options.printer_name.trim()))
                                .or_else(|| modal.printers.iter().find(|p| p.is_default))
                                .or_else(|| modal.printers.first())
                            {
                                modal.options.printer_name = matched.name.clone();
                            }
                            modal.image_bytes = Some(image_bytes);
                            modal.image_dims = Some(image_dims);
                            modal.preview_source = Some(std::sync::Arc::new(preview));
                            modal.preview_key = None;
                            modal.preview_tex = None;
                        }
                    }
                }
                GuiEvent::PrintImageFailed {
                    request_id,
                    printers,
                    error,
                } => {
                    if let Some(modal) = self.image_print_modal.as_mut() {
                        if modal.request_id == request_id {
                            modal.loading = false;
                            modal.printing = false;
                            modal.exporting = false;
                            modal.printers = printers;
                            modal.error = Some(error);
                        }
                    }
                }
                GuiEvent::ImagePrintFinished { request_id, result } => {
                    if self
                        .image_print_modal
                        .as_ref()
                        .is_some_and(|m| m.request_id == request_id)
                    {
                        match result {
                            Ok(printer) => {
                                self.image_print_modal = None;
                                self.show_toast(format!("Đã gửi lệnh in tới {printer}"));
                            }
                            Err(err) => {
                                if let Some(modal) = self.image_print_modal.as_mut() {
                                    modal.printing = false;
                                    modal.error = Some(err.clone());
                                }
                                self.show_toast(format!("Lỗi in ảnh: {err}"));
                            }
                        }
                    }
                }
                GuiEvent::PrintPageExported { request_id, result } => {
                    if let Some(modal) = self.image_print_modal.as_mut() {
                        if modal.request_id == request_id {
                            modal.exporting = false;
                            match result {
                                Ok((fname, path)) => {
                                    self.show_toast_with_reveal(
                                        format!("Đã lưu trang in \"{fname}\" tại {path}"),
                                        path,
                                    );
                                }
                                Err(err) => {
                                    modal.error = Some(err.clone());
                                    self.show_toast(format!("Lỗi lưu trang in: {err}"));
                                }
                            }
                        }
                    }
                }
                GuiEvent::AlbumSaved { album_key, result } => {
                    self.saving_media.remove(&album_key);
                    match result {
                        Ok((saved, 0, dir)) => self.show_toast_with_reveal(
                            format!("Đã lưu {saved} ảnh vào thư mục \"{}\"", folder_label(&dir)),
                            dir,
                        ),
                        Ok((saved, failed, dir)) => self.show_toast_with_reveal(
                            format!(
                                "Đã lưu {saved} ảnh vào \"{}\", {failed} ảnh lỗi",
                                folder_label(&dir)
                            ),
                            dir,
                        ),
                        Err(e) => self.show_toast(format!("Lỗi tải album: {e}")),
                    }
                }
                GuiEvent::DocPreviewReady {
                    msg_id,
                    text,
                    thumb,
                    pages_png,
                } => {
                    self.doc_preview_loading.remove(&msg_id);
                    self.doc_preview_errors.remove(&msg_id);
                    let page_count = pages_png.len();
                    if !pages_png.is_empty() {
                        let total_png_bytes: usize =
                            pages_png.iter().map(|b| b.len()).sum();
                        self.doc_preview_blobs
                            .insert(msg_id.clone(), pages_png, total_png_bytes);
                    }
                    if let Some(img) = thumb {
                        let thumb_bytes = img.size()[0]
                            .saturating_mul(img.size()[1])
                            .saturating_mul(4);
                        let handle = ctx.load_texture(
                            format!("docthumb_{msg_id}"),
                            img,
                            TextureOptions::LINEAR,
                        );
                        self.doc_preview_thumbs.insert(
                            msg_id.clone(),
                            (handle, page_count.max(1)),
                            thumb_bytes,
                        );
                    }
                    self.doc_previews.insert(msg_id.clone(), &text);
                    if let Some((pending_id, pending_name)) = self.doc_preview_auto_open.as_ref() {
                        if pending_id == &msg_id {
                            let fname = pending_name.clone();
                            self.doc_preview_auto_open = None;
                            if !text.is_empty() || self.doc_preview_blobs.contains_key(&msg_id) {
                                self.doc_viewer = Some((msg_id, fname, text));
                            }
                        }
                    }
                }
                GuiEvent::DocPreviewFailed { msg_id, err } => {
                    self.doc_preview_loading.remove(&msg_id);
                    if self
                        .doc_preview_auto_open
                        .as_ref()
                        .is_some_and(|(pid, _)| pid == &msg_id)
                    {
                        self.doc_preview_auto_open = None;
                    }
                    self.doc_preview_errors.insert(msg_id, err);
                }
                GuiEvent::GroupSummaryReady { message } => {
                    self.show_toast(message);
                }
                GuiEvent::ThreadScriptsLoaded {
                    thread_id,
                    scripts,
                    logs,
                } => {
                    self.script_loading_threads.remove(&thread_id);
                    self.script_list_cache.insert(thread_id.clone(), scripts);
                    self.script_logs_cache.insert(thread_id, logs);
                }
                GuiEvent::ThreadScriptSaved {
                    thread_id,
                    close_editor,
                    ok,
                    toast,
                    logs,
                } => {
                    self.script_loading_threads.remove(&thread_id);
                    self.script_list_cache.remove(&thread_id);
                    if let Some(updated_logs) = logs {
                        self.script_logs_cache.insert(thread_id, updated_logs);
                    }
                    if ok && close_editor {
                        self.script_tab = 0;
                        self.script_editing_id = None;
                    }
                    if let Some(msg) = toast {
                        self.show_toast(msg);
                    }
                }
                GuiEvent::ThreadScriptRunResult {
                    thread_id,
                    output,
                    outbox,
                    toasts,
                    is_group,
                    logs,
                } => {
                    for o in &outbox {
                        if let Some(wtx) = WORKER_TX.get() {
                            let _ = wtx.send(WorkerCmd::SendMessage {
                                to_id: o.thread_id.clone(),
                                text: o.text.clone(),
                                is_group,
                                mentions: Vec::new(),
                            });
                        }
                    }
                    for t in toasts {
                        self.show_toast(t);
                    }
                    self.script_output = output;
                    self.script_logs_cache.insert(thread_id, logs);
                }
                GuiEvent::SystemWakeDetected { .. } => {
                    if self.app_lock_config.lock_on_sleep {
                        self.try_trigger_lock(ctx);
                    }
                }
                GuiEvent::LockWatchdogTick => {
                    let now_ui = ctx.input(|i| i.time);
                    if !self.app_locked
                        && self.app_lock_config.enabled
                        && crate::app_lock::is_idle_expired(
                            self.app_lock_ui.last_activity_ui_time,
                            now_ui,
                            self.app_lock_config.idle_timeout_secs,
                            is_live_active_call(self.active_call.as_ref()),
                        )
                    {
                        self.try_trigger_lock(ctx);
                    }
                }
                GuiEvent::ForgotLockSignedOut => {
                    self.reset_session_ui_after_logout();
                    self.pending_add_account_uin = None;
                    self.reset_qr_loading("Đang xin mã QR mới…");
                    self.login_in_progress = false;
                    self.account_menu_accounts.clear();
                    self.has_saved_credentials_cached = false;
                    self.active_call = None;
                    self.app_lock_config = crate::app_lock::AppLockConfig::default();
                    self.app_locked = false;
                    let now_ui = ctx.input(|i| i.time);
                    self.app_lock_ui = AppLockUiState {
                        last_activity_ui_time: now_ui,
                        last_frame_ui_time: now_ui,
                        ..Default::default()
                    };
                    worker::set_idle_lock_timeout_secs(0);
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::RequestQr);
                    }
                }
                GuiEvent::BridgeRelayedSendDone {
                    task,
                    outcome,
                    external_msg_id,
                    error_message,
                } => {
                    self.citilap_desk.on_zalo_relay_send_finished(
                        task,
                        outcome,
                        external_msg_id,
                        error_message,
                    );
                }
            }
        }
    }
}

/// Last component of a folder path, for toasts that name the folder without the full path.
fn folder_label(path: &str) -> &str {
    std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
}

fn read_backup_clipboard_image_bytes(
    scope: &BackupMediaScope,
    msg_id: &str,
) -> Result<Vec<u8>, String> {
    if !scope.is_current() {
        return Err("Tài khoản đã thay đổi".to_string());
    }
    let max_bytes = crate::clipboard_dib::MAX_RAW as i64;
    let store = crate::store::MessageStore::open_for_backup_account(&scope.account_id)
        .map_err(|_| "Không thể mở dữ liệu sao lưu cục bộ".to_string())?;
    store
        .conn
        .query_row(
            "SELECT CASE
                WHEN data IS NOT NULL AND length(data) <= ?2 THEN data
                WHEN preview_data IS NOT NULL AND length(preview_data) <= ?2 THEN preview_data
             END FROM backup_media WHERE msg_id=?1",
            rusqlite::params![msg_id, max_bytes],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        )
        .map_err(|_| "Không tìm thấy ảnh trong bản sao lưu".to_string())?
        .ok_or_else(|| "Ảnh sao lưu vượt quá giới hạn hoặc trống".to_string())
}

fn read_bounded_local_image(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Không thể đọc tệp ảnh: {e}"))?;
    if !meta.is_file() {
        return Err("Đường dẫn ảnh không phải tệp hợp lệ".to_string());
    }
    if meta.len() == 0 {
        return Err("Tệp ảnh trống".to_string());
    }
    if meta.len() > crate::clipboard_dib::MAX_RAW as u64 {
        return Err("Tệp ảnh vượt quá giới hạn kích thước cho phép".to_string());
    }
    std::fs::read(path).map_err(|e| format!("Không thể đọc tệp ảnh: {e}"))
}

async fn download_clipboard_image_once(
    client: &reqwest::Client,
    url: &str,
) -> Result<Vec<u8>, String> {
    let mut resp = client
        .get(url)
        .header("Accept", "image/avif,image/webp,image/apng,image/*,*/*;q=0.8")
        .header("Referer", crate::endpoints::CHAT_REFERER)
        .send()
        .await
        .map_err(|e| format!("Không thể tải ảnh: {e}"))?;
    if !crate::chat::is_safe_external_image_url(resp.url().as_str()) {
        return Err("Đường dẫn chuyển hướng ảnh không an toàn".to_string());
    }
    if !resp.status().is_success() {
        return Err(format!("Máy chủ trả về mã HTTP {}", resp.status()));
    }
    if resp
        .content_length()
        .is_some_and(|len| len > crate::clipboard_dib::MAX_RAW as u64)
    {
        return Err("Ảnh vượt quá giới hạn kích thước cho phép".to_string());
    }
    let cap = resp
        .content_length()
        .map(|len| len.min(crate::clipboard_dib::MAX_RAW as u64) as usize)
        .unwrap_or(0);
    let mut buf = Vec::with_capacity(cap);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Lỗi đọc dữ liệu ảnh: {e}"))?
    {
        if buf.len().saturating_add(chunk.len()) > crate::clipboard_dib::MAX_RAW {
            return Err("Ảnh vượt quá giới hạn kích thước cho phép".to_string());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

fn download_clipboard_image_bytes(url: &str, proxy_url: &str) -> Result<Vec<u8>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Không thể khởi tạo runtime tải ảnh: {e}"))?;
    rt.block_on(async {
        let mut builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(25))
            .user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) ZaloPC/26.10.11 Chrome/122.0.0.0 Electron/29.0.0 Safari/537.36",
            );
        if let Some(raw_proxy) = Some(proxy_url.trim()).filter(|s| !s.is_empty()) {
            if let Ok(Some(norm)) = crate::session::normalize_proxy_url(raw_proxy) {
                if let Ok(mut proxy) = reqwest::Proxy::all(&norm) {
                    if let Ok(parsed) = reqwest::Url::parse(&norm) {
                        let user = parsed.username();
                        if !user.is_empty() {
                            let pass = parsed.password().unwrap_or("");
                            proxy = proxy.basic_auth(user, pass);
                        }
                    }
                    builder = builder.proxy(proxy);
                }
            }
        }
        let client = builder
            .build()
            .map_err(|e| format!("Không thể khởi tạo HTTP client: {e}"))?;
        let fetch_url = crate::store::jxl_to_jpg_url(url);
        match download_clipboard_image_once(&client, &fetch_url).await {
            Ok(bytes) => Ok(bytes),
            Err(primary_err) if fetch_url != url => {
                download_clipboard_image_once(&client, url)
                    .await
                    .map_err(|_| primary_err)
            }
            Err(err) => Err(err),
        }
    })
}

fn copy_image_source_to_clipboard(
    target: &str,
    uin: &str,
    proxy_url: &str,
    scope: &BackupMediaScope,
) -> Result<(), String> {
    if let Some(msg_id) = target.strip_prefix("backup-media:") {
        let bytes = read_backup_clipboard_image_bytes(scope, msg_id)?;
        return attachments::write_image_bytes_to_clipboard(&bytes);
    }
    if !target.starts_with("http://") && !target.starts_with("https://") {
        let file_path = target.strip_prefix("local://").unwrap_or(target);
        let bytes = read_bounded_local_image(std::path::Path::new(file_path))?;
        return attachments::write_image_bytes_to_clipboard(&bytes);
    }
    if !crate::chat::is_safe_external_image_url(target) {
        return Err("Đường dẫn ảnh không an toàn".to_string());
    }

    let hd_key = hd_cache_key(target);
    let hd_path = crate::storage_manager::ensure_media_category_dir(
        uin,
        crate::storage_manager::MediaCategory::Photos,
    )
    .join(format!("{hd_key}.png"));
    if let Ok(bytes) = read_bounded_local_image(&hd_path) {
        if attachments::write_image_bytes_to_clipboard(&bytes).is_ok() {
            return Ok(());
        }
    }

    let thumb_key = thumb_cache_key(target);
    let thumb_path =
        crate::account_manager::media_cache_dir_for(uin).join(format!("{thumb_key}.png"));
    if let Ok(bytes) = read_bounded_local_image(&thumb_path) {
        if attachments::write_image_bytes_to_clipboard(&bytes).is_ok() {
            return Ok(());
        }
    }

    let bytes = download_clipboard_image_bytes(target, proxy_url)?;
    attachments::write_image_bytes_to_clipboard(&bytes)
}

/// Hiện file trong trình quản lý file của OS (Finder/Explorer/xdg-open cha).
/// Fire-and-forget: lỗi mở bị bỏ qua, không bao giờ panic UI (#102).
fn reveal_in_file_manager(path: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").args(["-R", path]).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if let Some(raw_select) = crate::storage_manager::windows_explorer_select_arg(path) {
            let _ = std::process::Command::new("explorer")
                .raw_arg(raw_select)
                .spawn();
        } else if let Some(parent) = std::path::Path::new(path).parent() {
            crate::storage_manager::open_in_file_manager(parent);
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        // Ask the file manager to open the folder with the file selected
        // (`org.freedesktop.FileManager1`, Nautilus/Dolphin/Nemo); fall back to opening the
        // parent folder. Runs on its own thread because `gdbus` is waited on.
        let path = path.to_string();
        let _ = std::thread::Builder::new()
            .name("reveal-file".into())
            .spawn(move || {
                let uri = file_uri(&path);
                let shown = std::process::Command::new("gdbus")
                    .args([
                        "call",
                        "--session",
                        "--dest",
                        "org.freedesktop.FileManager1",
                        "--object-path",
                        "/org/freedesktop/FileManager1",
                        "--method",
                        "org.freedesktop.FileManager1.ShowItems",
                        &format!("['{uri}']"),
                        "",
                    ])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                if !shown {
                    let parent = std::path::Path::new(&path)
                        .parent()
                        .map(|p| p.as_os_str().to_owned())
                        .unwrap_or_else(|| ".".into());
                    let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
                }
            });
    }
}

/// `file://` URI for an absolute path, percent-encoding everything outside the RFC 3986
/// unreserved set (and `'`, which would break the GVariant string literal).
#[cfg_attr(any(target_os = "windows", target_os = "macos"), allow(dead_code))]
fn file_uri(path: &str) -> String {
    let mut out = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// Lightweight Background Session Worker (2-thread Tokio pool, off-UI disk I/O)

// Main eframe::App Implementation

/// Longest wait of a hidden window for its next UI pass.
const HIDDEN_HEARTBEAT: Duration = Duration::from_millis(150);
/// Set by background WS tasks when a live message/reaction arrives so hidden/minimized windows
/// request an immediate UI pass without waiting for `HIDDEN_HEARTBEAT`.
pub(super) static URGENT_UI_WAKEUP: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Scales `egui::Event::MouseWheel` events by `scroll_scale` unless an image viewer
/// overlay is open (where one wheel notch must always map to one zoom step).
pub fn apply_wheel_scroll_scale(
    events: &mut [egui::Event],
    scroll_scale: f32,
    image_viewer_open: bool,
) {
    if image_viewer_open || (scroll_scale - 1.0).abs() <= f32::EPSILON {
        return;
    }
    for event in events {
        if let egui::Event::MouseWheel { delta, .. } = event {
            *delta *= scroll_scale;
        }
    }
}

impl eframe::App for ZaloGuiApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        apply_wheel_scroll_scale(
            &mut raw_input.events,
            self.settings.normalized_scroll_speed(),
            self.image_viewer.is_some(),
        );
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.cached_palette.bg_app.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.ui_clock_secs = ui.input(|i| i.time);
        self.update_frame(ui, frame);
        let ctx = ui.ctx().clone();
        if self.screenshot_overlay.is_some() {
            let outcome = self
                .screenshot_overlay
                .as_mut()
                .and_then(|overlay| overlay.show(&ctx));
            if let Some(outcome) = outcome {
                self.screenshot_overlay = None;
                self.finish_screenshot_overlay(&ctx, outcome);
            } else if self.screenshot_overlay.is_some() {
                ctx.request_repaint();
            }
        }
        if !ctx.will_discard() && !self.is_parked_in_windows_tray() {
            self.color_emoji.paint(&ctx);
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe calls `logic` on every shown frame and on logic-only ticks while the window is
        // hidden or minimized. Tray actions, second-launch show requests and close requests must
        // be handled here so they still work while the window is parked or minimized.
        #[cfg(windows)]
        self.update_windows_close(ctx);
        self.poll_screenshot_helper(ctx);
        self.sync_screenshot_hotkey();
        self.poll_screenshot_hotkey(ctx);
        self.request_hidden_ui_pass(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(mut helper) = self.screenshot_helper.take() {
            helper.shutdown();
        }
        screenshot_overlay::shutdown_global_hotkey();
        #[cfg(target_os = "linux")]
        crate::window_activate::clear_wayland_handles();
        crate::os_theme::shutdown();
        crate::os_notify::shutdown();
        self.reset_backup_ui();
        if !self.allow_quit {
            use std::io::Write;
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("crash.log")
            {
                let _ = writeln!(
                    f,
                    "[{ts}] UNEXPECTED_EXIT: eframe on_exit called while allow_quit=false"
                );
            }
        }
        #[cfg(target_os = "macos")]
        crate::os_notify::set_macos_dock_badge(0);
        #[cfg(target_os = "windows")]
        crate::os_notify::set_windows_taskbar_badge(self.win_hwnd, 0);
        #[cfg(windows)]
        drop(self.windows_tray.take());
        #[cfg(not(windows))]
        self.settings.save();
        worker::flush_storage_blocking();
        #[cfg(unix)]
        let _ = std::fs::remove_file(crate::single_instance::SOCKET_FILE);
        std::process::exit(0);
    }
}

impl ZaloGuiApp {
    /// Ask for a UI pass while the window is hidden or minimized: eframe skips it there, but
    /// messages and notifications are handled in it.
    ///
    /// The input clock only moves with a UI pass, so an unmoved clock means none follows this
    /// call. The request itself wakes the window; answering that echo at once would never end,
    /// so the next request waits for `HIDDEN_HEARTBEAT` or for other work.
    fn request_hidden_ui_pass(&mut self, ctx: &egui::Context) {
        let (hidden, time) = ctx.input(|i| {
            (
                i.viewport().visible() == Some(false) || i.viewport().minimized == Some(true),
                i.time,
            )
        });
        if !hidden || time > self.ui_clock_secs {
            return;
        }
        if URGENT_UI_WAKEUP.swap(false, std::sync::atomic::Ordering::AcqRel) {
            self.hidden_pass_asked = false;
        }
        if std::mem::take(&mut self.hidden_pass_asked) {
            ctx.request_repaint_after(HIDDEN_HEARTBEAT);
            return;
        }
        self.hidden_pass_asked = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
    }

    fn update_frame(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        crate::os_notify::set_app_lock_state(
            self.app_locked,
            self.app_lock_config.hide_notifications_when_locked,
        );
        if !self.is_parked_in_windows_tray() {
            self.ensure_windows_frameless_subclass(ctx);
        }
        // Cache Wayland ptrs + leftover token feed; Focus retries for X11 YesWait.
        #[cfg(target_os = "linux")]
        crate::window_activate::on_ui_frame(ctx, frame);
        #[cfg(target_os = "linux")]
        if crate::window_activate::take_activate_retry() {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::viewport::WindowLevel::Normal,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.request_repaint();
        }
        self.memory_compact_ticks = self.memory_compact_ticks.wrapping_add(1);
        if self.memory_compact_ticks == 16 || self.memory_compact_ticks % 128 == 0 {
            self.compact_session_memory();
            if self.is_parked_in_windows_tray() {
                self.shrink_idle_textures(4 * 1024 * 1024);
                crate::mem_compact::trim_process_memory(true);
            } else if !ctx.input(|i| i.focused) {
                self.shrink_idle_textures(8 * 1024 * 1024);
            }
        }

        #[cfg(not(windows))]
        {
            let quit_now = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Q))
                || self.take_tray_quit_request();
            if quit_now {
                self.allow_quit = true;
            }
            let close_requested = ctx.input(|i| i.viewport().close_requested());
            if close_requested && !self.allow_quit && self.hides_to_tray() {
                self.try_trigger_lock(ctx);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                #[cfg(target_os = "macos")]
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                #[cfg(not(target_os = "macos"))]
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else if quit_now || close_requested {
                self.allow_quit = true;
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::EndCall);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(tray) = self.tray.as_mut() {
            tray.set_unread(
                self.citilap_desk
                    .total_unread()
                    .unwrap_or_else(|| self.global_unread_count()),
            );
        }
        #[cfg(target_os = "macos")]
        crate::os_notify::set_macos_dock_badge(
            self.citilap_desk.total_unread().unwrap_or_else(|| {
                self.global_unread_count()
                    + self.background_unread.values().sum::<usize>()
            }),
        );
        #[cfg(target_os = "windows")]
        {
            static WINDOWS_TOAST_WIRED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WINDOWS_TOAST_WIRED.swap(true, std::sync::atomic::Ordering::AcqRel) {
                crate::windows_toast::init_aumid();
                let wake_ctx = ctx.clone();
                crate::windows_toast::register_wakeup(Box::new(move || {
                    wake_ctx.request_repaint();
                }));
            }
            self.drain_windows_toast_actions(ctx);
        }
        if !self.app_locked
            && self.app_lock_config.enabled
            && ctx.input(|i| {
                (i.modifiers.ctrl || (cfg!(target_os = "macos") && i.modifiers.command))
                    && !i.modifiers.shift
                    && !i.modifiers.alt
                    && i.key_pressed(Key::L)
            })
        {
            self.try_trigger_lock(ctx);
        }
        if !self.app_locked
            && ctx.input(|i| {
                (i.modifiers.ctrl || i.modifiers.command)
                    && i.modifiers.shift
                    && i.key_pressed(Key::P)
            })
        {
            self.settings_modal_open = true;
            self.settings_tab = SettingsTab::Privacy;
        }
        if self.settings.theme_mode == "system" {
            let os_dark = resolve_dark_mode("system", ctx);
            if os_dark != self.dark_mode {
                self.dark_mode = os_dark;
                self.theme_dirty = true;
            }
        }
        let expected_egui_theme = if self.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != expected_egui_theme
            || ctx.global_style().visuals.dark_mode != self.dark_mode
        {
            self.theme_dirty = true;
        }
        if self.theme_dirty {
            self.refresh_cached_palette();
            self.cached_palette.apply_to_ctx_with_anim(
                ctx,
                self.settings.animations_enabled,
                self.settings.normalized_animation_speed(),
            );
            self.theme_dirty = false;
        }

        let (now_ui, has_user_input) = ctx.input(|i| {
            let active = !i.events.is_empty()
                || i.pointer.any_pressed()
                || i.pointer.any_released()
                || i.pointer.delta() != Vec2::ZERO;
            (i.time, active)
        });
        record_activity_if_input(
            &mut self.app_lock_ui.last_activity_ui_time,
            now_ui,
            has_user_input,
        );

        self.check_events(ctx);
        // After the events, so a parked window shows the message that woke this pass.
        #[cfg(target_os = "windows")]
        {
            let total_unread =
                self.global_unread_count() + self.background_unread.values().sum::<usize>();
            if let Some(tray) = &mut self.windows_tray {
                tray.set_unread(total_unread);
            } else {
                let hwnd = self.resolve_windows_hwnd();
                if hwnd != 0 {
                    crate::os_notify::set_windows_taskbar_badge(hwnd, total_unread);
                }
            }
        }
        if self
            .voice_player
            .as_ref()
            .is_some_and(crate::audio::VoicePlaybackHandle::is_finished)
        {
            self.voice_player = None;
        }
        if self
            .voice_player
            .as_ref()
            .is_some_and(|p| !p.is_paused())
            || self.voice_loading_msg_id.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let parked = self.is_parked_in_windows_tray();
        if !parked {
            self.drain_pending_texture_uploads(ctx);
        }

        let now_wall = crate::login::unix_now();
        let wall_delta = now_wall.saturating_sub(self.app_lock_ui.last_frame_wall_unix);
        let ui_delta = (now_ui - self.app_lock_ui.last_frame_ui_time).max(0.0);
        self.app_lock_ui.last_frame_wall_unix = now_wall;
        self.app_lock_ui.last_frame_ui_time = now_ui;

        if !self.app_locked && self.app_lock_config.enabled {
            let sleep_jumped = self.app_lock_config.lock_on_sleep
                && wall_delta >= crate::app_lock::SLEEP_JUMP_THRESHOLD_SECS
                && (wall_delta as f64 - ui_delta) >= 30.0;
            let idle_expired = crate::app_lock::is_idle_expired(
                self.app_lock_ui.last_activity_ui_time,
                now_ui,
                self.app_lock_config.idle_timeout_secs,
                is_live_active_call(self.active_call.as_ref()),
            );
            if sleep_jumped || idle_expired {
                self.try_trigger_lock(ctx);
            }
        }

        #[cfg(windows)]
        if parked || self.allow_quit {
            return;
        }

        let scr_check = ctx.content_rect();
        if scr_check.width() < 64.0 || scr_check.height() < 64.0 {
            if self.incoming_popup.is_some() && self.settings.enable_notifications {
                let pal = self.cached_palette.clone();
                self.render_toast_overlay(ctx, &pal);
            }
            return;
        }

        self.ime_just_committed = false;
        ctx.input_mut(|i| {
            let mut ime_commit_in_frame = false;
            let mut ime_space_commit = false;

            #[cfg(target_os = "macos")]
            let space_is_down = {
                #[link(name = "CoreGraphics", kind = "framework")]
                extern "C" {
                    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
                }
                // state_id = 0 (kCGEventSourceStateCombinedSessionState), key = 49 (kVK_Space)
                unsafe { CGEventSourceKeyState(0, 49) }
            };
            #[cfg(not(target_os = "macos"))]
            let space_is_down = false;

            let space_in_events = i.events.iter().any(|e| match e {
                egui::Event::Key {
                    key: Key::Space,
                    pressed: true,
                    ..
                } => true,
                egui::Event::Text(s) if s == " " => true,
                _ => false,
            }) || i.key_down(Key::Space);

            // Check whether Enter, non-space punctuation/navigation, or a mouse click
            // occurred in the same frame so we only auto-append a trailing space when
            // Spacebar triggered the macOS Vietnamese Telex IME commit (#71).
            let enter_pressed = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    }
                )
            });
            let non_space_trigger = i.events.iter().any(|e| match e {
                egui::Event::Text(s) => s != " ",
                egui::Event::Key {
                    key, pressed: true, ..
                } => !matches!(key, Key::Space | Key::Backspace),
                _ => false,
            });
            let mouse_clicked =
                i.pointer.any_pressed() || i.pointer.any_released() || i.pointer.any_click();
            let space_pressed = space_is_down || space_in_events;
            let mut was_composing = self.ime_active;

            for event in &mut i.events {
                match event {
                    egui::Event::Ime(egui::ImeEvent::Enabled) => {
                        self.ime_active = true;
                        was_composing = true;
                    }
                    egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                        self.ime_active = !text.is_empty();
                        self.ime_preedit_active = !text.is_empty();
                        self.ime_is_cjk = text.chars().any(crate::gui::theme::is_cjk);
                        if !text.is_empty() {
                            was_composing = true;
                        }
                    }
                    egui::Event::Ime(egui::ImeEvent::Commit(ref mut text)) => {
                        let commit_is_cjk = text.chars().any(crate::gui::theme::is_cjk);
                        self.ime_is_cjk = commit_is_cjk;
                        let inferred_macos_space_commit = cfg!(target_os = "macos")
                            && was_composing
                            && !enter_pressed
                            && !non_space_trigger
                            && !mouse_clicked;
                        if (space_pressed || inferred_macos_space_commit)
                            && !text.is_empty()
                            && !commit_is_cjk
                        {
                            if !text.ends_with(' ') {
                                text.push(' ');
                            }
                            ime_space_commit = true;
                        }
                        self.ime_active = false;
                        self.ime_preedit_active = false;
                        self.ime_just_committed = true;
                        ime_commit_in_frame = true;
                    }
                    egui::Event::Ime(egui::ImeEvent::Disabled) => {
                        self.ime_active = false;
                        self.ime_preedit_active = false;
                        self.ime_is_cjk = false;
                    }
                    _ => {}
                }
            }

            if ime_space_commit {
                // Prevent duplicate space insertion if winit also forwarded a Space event in the same frame.
                i.events.retain(|e| {
                    !matches!(e, egui::Event::Text(s) if s == " ")
                        && !matches!(
                            e,
                            egui::Event::Key {
                                key: Key::Space,
                                pressed: true,
                                ..
                            }
                        )
                });
            }

            if self.ime_is_cjk && (self.ime_active || ime_commit_in_frame) {
                // Suppress Enter key events during CJK IME composition/commit so pressing Enter
                // to accept an IME candidate does not blur TextEdit or send prematurely (#71).
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key {
                            key: Key::Enter,
                            ..
                        }
                    )
                });
            }
        });

        // No timer repaint: the worker owns the poll timer and every GuiTx send wakes the UI.

        let pal = self.palette();

        if self.runtime_mode.is_host() {
            self.sync_citilap_desk_native_zalo();
        } else {
            self.citilap_desk.mode = citilap_desk::DeskWorkspaceMode::Omnichannel;
        }
        self.handle_frameless_resize(ctx);
        self.render_custom_title_bar(ui, &pal);
        if !self.app_locked {
            if self.runtime_mode.is_host() {
                for relayed in self.citilap_desk.tick_background_relay(ctx) {
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::ExecuteBridgeRelayedSend(relayed));
                    } else {
                        self.citilap_desk.on_zalo_relay_send_finished(
                            relayed,
                            "FAILED".to_string(),
                            String::new(),
                            "ZALO_WORKER_UNAVAILABLE".to_string(),
                        );
                    }
                }
            }
            self.citilap_desk.render_mode_strip(
                ui,
                &pal,
                self.runtime_mode.is_host() && self.is_logged_in,
                if self.runtime_mode.is_host() {
                    &self.user_name
                } else {
                    ""
                },
            );
        }
        if !self.app_locked && self.dev_mode && self.dev_panel_open {
            egui::Panel::bottom("dev_inspector")
                .resizable(true)
                .default_size(250.0)
                .show_inside(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong("Trình kiểm tra Dev & Giao thức");
                        ui.separator();
                        ui.selectable_value(
                            &mut self.dev_tab,
                            DevTab::Logs,
                            "Lưu lượng mạng (Logs)",
                        );
                        ui.selectable_value(
                            &mut self.dev_tab,
                            DevTab::Scanner,
                            "Quét lỗi hệ thống (Scanner)",
                        );
                        ui.selectable_value(
                            &mut self.dev_tab,
                            DevTab::CryptoState,
                            "Trạng thái Crypto & Keys",
                        );
                        ui.separator();
                        if ui.button("Làm mới quét").clicked() {
                            self.scanner_findings = logger::scan_logs();
                        }
                        if ui.button("Xóa log").clicked() {
                            logger::clear_entries();
                            self.selected_log = None;
                            self.scanner_findings.clear();
                        }
                    });
                    ui.separator();

                    match self.dev_tab {
                        DevTab::Logs => self.render_dev_logs(ui),
                        DevTab::Scanner => self.render_dev_scanner(ui),
                        DevTab::CryptoState => self.render_dev_crypto(ui),
                    }
                });
        }

        if self.app_locked {
            self.render_lock_screen(ui, &pal);
            if self.incoming_popup.is_some() && self.settings.enable_notifications {
                self.render_toast_overlay(ctx, &pal);
            }
        } else if self.runtime_mode.is_client()
            || self.citilap_desk.mode == citilap_desk::DeskWorkspaceMode::Omnichannel
        {
            if self.runtime_mode.is_host() {
                self.citilap_desk.set_native_zalo_call_runtime(
                    self.account_switch_in_flight,
                    self.active_call.is_some(),
                );
            }
            self.citilap_desk.render_workspace(ui, &pal);
            let mut embedded = false;
            if let Some(rect) = self.citilap_desk.embedded_rect.take() {
                let peer = self.citilap_desk.resolve_peer(self.is_logged_in, &self.user_uin,
                    self.account_switch_in_flight, false, &self.settings.hidden_threads, true).ok();
                let index = peer.and_then(|peer| {
                    let mut matches = self.threads.iter().enumerate().filter(|(_, t)| t.id == peer.partner_id);
                    let (idx, t) = matches.next()?;
                    (matches.next().is_none() && !t.presentation.hidden && t.is_group == peer.is_group).then_some(idx)
                });
                if let Some(idx) = index.filter(|_| self.runtime_mode.is_host() && !self.app_locked
                    && self.extension_active_tab.is_none() && self.group_jump_pending.is_none()) {
                    if self.selected_thread_index != idx {
                        if !self.switch_thread_with_draft(idx) {
                            self.citilap_desk.embedded_conv = None;
                            self.citilap_desk.set_error("Hãy hoàn tất ghi âm trước khi chuyển hội thoại.".into());
                            ctx.request_repaint();
                            return;
                        }
                        self.in_chat_search_open = false;
                        self.in_chat_search_query.clear();
                    }
                    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("desk_native_chat")
                        .max_rect(rect).layout(Layout::top_down(Align::Min)));
                    child.set_clip_rect(rect);
                    embedded = true;
                    self.render_zalo_workspace(&mut child, &pal, true);
                } else {
                    self.citilap_desk.embedded_conv = None;
                    self.citilap_desk.set_error("Không mở được đúng hội thoại Zalo gốc. Kiểm tra phiên và trạng thái tài khoản.".into());
                    ctx.request_repaint();
                }
            }
            let pending_zalo_actions =
                std::mem::take(&mut self.citilap_desk.pending_zalo_actions);
            if self.runtime_mode.is_host() {
                for action in pending_zalo_actions {
                    match action {
                        citilap_desk::DeskNativeZaloAction::ExecuteRelayedSend(relayed) => {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::ExecuteBridgeRelayedSend(relayed));
                            } else {
                                self.citilap_desk.on_zalo_relay_send_finished(
                                    relayed,
                                    "FAILED".to_string(),
                                    String::new(),
                                    "ZALO_WORKER_UNAVAILABLE".to_string(),
                                );
                            }
                        }
                        citilap_desk::DeskNativeZaloAction::OpenPhoneLookup {
                            initial_phone,
                            auto_submit,
                        } => {
                            self.phone_modal_open = true;
                            let trimmed = initial_phone.trim().to_string();
                            if !trimmed.is_empty() {
                                self.phone_modal_input = trimmed.clone();
                            }
                            if auto_submit && !self.phone_modal_input.trim().is_empty() {
                                let phone_q = self.phone_modal_input.trim().to_string();
                                self.phone_lookup_loading = true;
                                self.phone_lookup_error = None;
                                self.phone_lookup_result = None;
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::LookupPhone { phone: phone_q });
                                }
                            }
                        }
                        citilap_desk::DeskNativeZaloAction::Message { conversation, message, intent } => {
                            if let Err(reason) = self.open_desk_message(ctx, &conversation, &message, intent) {
                                self.citilap_desk.set_error(reason.to_owned());
                            }
                        }
                        citilap_desk::DeskNativeZaloAction::OpenPhoneSync => {
                            self.sync_popover_open = !self.sync_popover_open;
                            if self.sync_popover_open {
                                self.profile_menu_open = false;
                            }
                            ctx.request_repaint();
                        }
                        citilap_desk::DeskNativeZaloAction::StartCall {
                            partner_id,
                            partner_name,
                            is_video,
                        } => {
                            match self.citilap_desk.resolve_selected_zalo_call_target(
                                self.is_logged_in,
                                &self.user_uin,
                                self.account_switch_in_flight,
                                self.active_call.is_some(),
                                &self.settings.hidden_threads,
                            ) {
                                Ok(target) if target.partner_id == partner_id => {
                                    let label = if is_video {
                                        "Đang gọi video…".to_string()
                                    } else {
                                        "Đang gọi thoại…".to_string()
                                    };
                                    self.start_outgoing_call(
                                        target.partner_id,
                                        if target.partner_name.is_empty() {
                                            partner_name
                                        } else {
                                            target.partner_name
                                        },
                                        is_video,
                                        false,
                                        label,
                                    );
                                }
                                Ok(_) => {
                                    self.citilap_desk.set_error(
                                        crate::citilap_bridge::DeskZaloCallBlockReason::UinOrConnectionMismatch
                                            .vietnamese_message()
                                            .to_string(),
                                    );
                                }
                                Err(reason) => {
                                    self.citilap_desk
                                        .set_error(reason.vietnamese_message().to_string());
                                }
                            }
                        }
                    }
                }
                if !embedded {
                    self.render_phone_lookup_modal(ctx, &pal);
                    self.render_sync_popover(ctx, &pal);
                    self.render_call_overlay(ctx, &pal);
                    self.render_logout_confirm(ctx, &pal);
                }
                self.render_app_lock_setup_modal(ctx, &pal);
            }
            #[cfg(windows)]
            if !embedded { self.render_toast_overlay(ctx, &pal); }
            if std::mem::take(&mut self.citilap_desk.new_unread)
                && self.settings.enable_notifications
            {
                if self.settings.play_notification_sound {
                    crate::media::play_notification_chime();
                }
                #[cfg(windows)]
                if !ctx.input(|i| i.focused) {
                    let total = self.citilap_desk.total_unread().unwrap_or_default();
                    self.notify_windows_tray_with_count(
                        &format_simple_tray_notification(total),
                        total,
                    );
                }
            }
        } else if !self.is_logged_in {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(pal.bg_chat_canvas))
                .show_inside(ui, |ui| {
                    self.render_login_screen(ui, &pal);
                });
            #[cfg(windows)]
            self.render_toast_overlay(ctx, &pal);
        } else {
            self.sync_active_presence_ping(ctx);
            self.mark_active_thread_read_if_focused(ctx);
            self.render_app_lock_setup_modal(ctx, &pal);
            self.render_chat_workspace(ui, &pal);
            self.render_unpin_confirm_modal(ctx, &pal);
        }

        // Auto-notification modal for new GitHub Releases (works on both Login & Chat screens)
        if !self.app_locked {
            self.render_update_notification_modal(ctx, &pal);
        }

        if !self.is_window_maximized(ctx) {
            let screen = ctx.content_rect();
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("window_border_overlay"),
            ))
            .rect_stroke(
                screen.shrink(0.5),
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, pal.border),
                egui::StrokeKind::Middle,
            );
        }
        let touched = drain_frame_touched_textures();
        for k in &touched {
            self.texture_lru.touch(k);
        }
        self.last_frame_textures = touched;
    }
}


#[derive(Default)]
struct ZaloUtilityActions {
    back_to_desk: bool,
    add_account: bool,
    open_logout: bool,
    refresh_accounts: bool,
    switch_target: Option<String>,
    start_call: Option<(String, String, bool)>,
}

fn render_zalo_utility_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    user_name: &str,
    user_uin: &str,
    saved_accounts: &[(String, String)],
    account_switch_in_flight: bool,
    call_target: &Result<
        crate::citilap_bridge::DeskZaloCallTarget,
        crate::citilap_bridge::DeskZaloCallBlockReason,
    >,
) -> ZaloUtilityActions {
    let mut actions = ZaloUtilityActions::default();
    let card_w = ui.available_width().clamp(280.0, 480.0);
    let top_pad = ((ui.available_height() - 320.0) * 0.35).max(20.0);
    ui.add_space(top_pad);
    ui.vertical_centered(|ui| {
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_max_width(card_w - 40.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Tiện ích Zalo (QR · Tài khoản · Cuộc gọi)")
                            .strong()
                            .color(pal.text_primary)
                            .size(16.0),
                    );
                    ui.add_space(4.0);
                    let display = if user_name.trim().is_empty() {
                        format!("Đang đăng nhập · UIN: {}", user_uin.trim())
                    } else {
                        format!("{} · UIN: {}", user_name.trim(), user_uin.trim())
                    };
                    ui.label(RichText::new(display).color(pal.accent_online).size(12.5));
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Danh sách hội thoại Zalo đã được hợp nhất trong CitiLap Desk. Màn hình này chỉ dùng cho đăng nhập QR, đổi tài khoản và lớp phủ cuộc gọi.",
                            )
                            .color(pal.text_secondary)
                            .size(12.0),
                        )
                        .wrap(),
                    );
                    ui.add_space(14.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("← Quay lại CitiLap Desk")
                                        .strong()
                                        .color(pal.primary_fg)
                                        .size(12.5),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            actions.back_to_desk = true;
                        }
                        if ui
                            .add_enabled(
                                !account_switch_in_flight,
                                egui::Button::new(
                                    RichText::new("Thêm tài khoản (QR)")
                                        .color(pal.text_primary)
                                        .size(12.0),
                                )
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            actions.add_account = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Đăng xuất Zalo")
                                        .color(pal.danger_text)
                                        .size(12.0),
                                )
                                .fill(pal.soft_tint(pal.danger_text))
                                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger_text)))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            actions.open_logout = true;
                        }
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Gọi Zalo cho liên hệ đang chọn")
                            .strong()
                            .color(pal.text_primary)
                            .size(12.0),
                    );
                    ui.add_space(4.0);
                    match call_target {
                        Ok(target) => {
                            ui.label(
                                RichText::new(format!(
                                    "Liên hệ: {} (ID: {})",
                                    target.partner_name, target.partner_id
                                ))
                                .color(pal.text_secondary)
                                .size(11.5),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Gọi thoại")
                                                .strong()
                                                .color(pal.primary_fg)
                                                .size(12.0),
                                        )
                                        .fill(pal.accent_online)
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(0.0, 30.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    actions.start_call = Some((
                                        target.partner_id.clone(),
                                        target.partner_name.clone(),
                                        false,
                                    ));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Gọi video")
                                                .strong()
                                                .color(pal.primary_fg)
                                                .size(12.0),
                                        )
                                        .fill(pal.primary)
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(0.0, 30.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    actions.start_call = Some((
                                        target.partner_id.clone(),
                                        target.partner_name.clone(),
                                        true,
                                    ));
                                }
                            });
                        }
                        Err(reason) => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(reason.vietnamese_message())
                                        .color(pal.warning)
                                        .size(11.5),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(
                                        RichText::new("Gọi thoại")
                                            .color(pal.text_muted)
                                            .size(12.0),
                                    )
                                    .fill(pal.bg_input)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 30.0)),
                                )
                                .on_disabled_hover_text(reason.vietnamese_message());
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(
                                        RichText::new("Gọi video")
                                            .color(pal.text_muted)
                                            .size(12.0),
                                    )
                                    .fill(pal.bg_input)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 30.0)),
                                )
                                .on_disabled_hover_text(reason.vietnamese_message());
                            });
                        }
                    }
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Chuyển tài khoản Zalo đã lưu")
                                .strong()
                                .color(pal.text_primary)
                                .size(12.0),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Làm mới DS")
                                            .color(pal.primary_hover)
                                            .size(11.0),
                                    )
                                    .frame(false),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                actions.refresh_accounts = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    if saved_accounts.is_empty() {
                        ui.label(
                            RichText::new("Chưa có tài khoản Zalo khác được lưu trên máy này.")
                                .color(pal.text_muted)
                                .size(11.5),
                        );
                    } else {
                        for (uin, name) in saved_accounts {
                            let label = if name.trim().is_empty() {
                                format!("Chuyển sang UIN {}", uin.trim())
                            } else {
                                format!("Chuyển sang {} ({})", name.trim(), uin.trim())
                            };
                            if ui
                                .add_enabled(
                                    !account_switch_in_flight,
                                    egui::Button::new(
                                        RichText::new(label).color(pal.text_primary).size(12.0),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(Vec2::new(card_w - 48.0, 30.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                actions.switch_target = Some(uin.clone());
                            }
                            ui.add_space(4.0);
                        }
                    }
                });
            });
    });
    actions
}

#[doc(hidden)]
pub fn render_zalo_utility_for_test(
    ui: &mut egui::Ui,
    user_name: &str,
    user_uin: &str,
    saved_accounts: &[(String, String)],
    call_target: &Result<
        crate::citilap_bridge::DeskZaloCallTarget,
        crate::citilap_bridge::DeskZaloCallBlockReason,
    >,
) -> Option<(String, String, bool)> {
    let pal = ThemePalette::dark();
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(pal.bg_chat_canvas)
                .inner_margin(Margin::same(16)),
        )
        .show(ui, |ui| {
            render_zalo_utility_card(
                ui,
                &pal,
                user_name,
                user_uin,
                saved_accounts,
                false,
                call_target,
            )
        })
        .inner
        .start_call
}

impl ZaloGuiApp {
    fn sync_citilap_desk_native_zalo(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.is_logged_in.hash(&mut hasher);
        self.user_uin.hash(&mut hasher);
        self.user_name.hash(&mut hasher);
        self.threads.len().hash(&mut hasher);
        for t in &self.threads {
            t.id.hash(&mut hasher);
            t.name.hash(&mut hasher);
            t.avatar.hash(&mut hasher);
            t.is_group.hash(&mut hasher);
            t.presentation.member_count.hash(&mut hasher);
            self.group_members_map.get(&t.id).map(Vec::len).hash(&mut hasher);
            t.presentation.hidden.hash(&mut hasher);
            t.messages.len().hash(&mut hasher);
            if let Some(last) = t.messages.last() {
                last.id.hash(&mut hasher);
                last.ts.hash(&mut hasher);
                last.text.hash(&mut hasher);
                last.photo_original_url.hash(&mut hasher);
                last.link_thumb.hash(&mut hasher);
            }
        }
        self.settings.pinned_threads.hash(&mut hasher);
        let mut hidden_sorted: Vec<&str> = self
            .settings
            .hidden_threads
            .iter()
            .map(String::as_str)
            .collect();
        hidden_sorted.sort_unstable();
        hidden_sorted.hash(&mut hasher);
        let mut unread_sorted: Vec<(&str, usize)> = self
            .unread_counts
            .iter()
            .map(|(k, &v)| (k.as_str(), v))
            .collect();
        unread_sorted.sort_unstable();
        unread_sorted.hash(&mut hasher);
        let sig = hasher.finish();
        if self.last_native_zalo_sync_sig == Some(sig) {
            return;
        }
        self.last_native_zalo_sync_sig = Some(sig);
        let snapshot = if self.is_logged_in && !self.user_uin.trim().is_empty() {
            crate::citilap_bridge::NativeZaloSnapshot {
                logged_in: true,
                user_uin: self.user_uin.clone(),
                user_name: self.user_name.clone(),
                threads: self.threads.iter().cloned().map(|mut t| {
                    if let Some(members) = self.group_members_map.get(&t.id).filter(|v| !v.is_empty()) {
                        t.presentation.member_count = Some(members.len() as u64);
                    }
                    t
                }).collect(),
                pinned_ids: self.settings.pinned_threads.clone(),
                hidden_ids: self.settings.hidden_threads.clone(),
                unread_counts: self.unread_counts.clone(),
            }
        } else {
            crate::citilap_bridge::NativeZaloSnapshot::default()
        };
        self.citilap_desk.sync_native_zalo_snapshot(snapshot);
    }

    #[cfg(not(target_os = "windows"))]
    fn resize_cursor_for(dir: egui::ResizeDirection) -> CursorIcon {
        match dir {
            egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                CursorIcon::ResizeNwSe
            }
            egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                CursorIcon::ResizeNeSw
            }
            egui::ResizeDirection::West | egui::ResizeDirection::East => {
                CursorIcon::ResizeHorizontal
            }
            egui::ResizeDirection::North | egui::ResizeDirection::South => {
                CursorIcon::ResizeVertical
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn resolve_windows_hwnd(&mut self) -> usize {
        if !win32_frameless::is_valid_window(self.win_hwnd) {
            self.win_hwnd = win32_frameless::find_window_hwnd();
        }
        self.win_hwnd
    }

    fn ensure_windows_frameless_subclass(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                let scale = ctx.pixels_per_point();
                if scale > 0.0 {
                    let reserve_w = title_bar_controls_reserve_width(title_bar_shows_lock_button(
                        self.app_locked,
                        self.is_logged_in || self.has_saved_credentials_cached,
                        self.app_lock_config.enabled,
                    ));
                    let (newly_subclassed, style_changed) = win32_frameless::sync_main_window_state(
                        hwnd,
                        self.dark_mode,
                        (reserve_w * scale).round() as i32,
                        (34.0 * scale).round() as i32,
                        (6.0 * scale).round().max(5.0) as i32,
                        (10.0 * scale).round().max(9.0) as i32,
                    );
                    if newly_subclassed || style_changed {
                        ctx.request_repaint();
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = ctx;
    }

    fn is_window_maximized(&self, ctx: &egui::Context) -> bool {
        #[cfg(target_os = "windows")]
        if win32_frameless::is_window_maximized(self.win_hwnd) {
            return true;
        }
        ctx.input(|i| i.viewport().maximized.unwrap_or(false))
    }

    fn toggle_maximize(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                let is_max = win32_frameless::is_window_maximized(hwnd);
                if win32_frameless::set_window_maximized(hwnd, !is_max) {
                    ctx.request_repaint();
                    return;
                }
            }
        }
        let is_max = self.is_window_maximized(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
    }

    pub(super) fn expand_window_from_narrow(&mut self, ctx: &egui::Context) {
        self.sidebar_collapsed = false;
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                if win32_frameless::is_window_maximized(hwnd) {
                    ctx.request_repaint();
                    return;
                }
                if let Some(cur) = win32_frameless::get_window_rect(hwnd) {
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let target_w = (1000.0 * ppp).round() as i32;
                    let target_h = cur.height().max((640.0 * ppp).round() as i32);
                    let mut next = WinRect {
                        left: cur.left,
                        top: cur.top,
                        right: cur.left + target_w.max(cur.width()),
                        bottom: cur.top + target_h,
                    };
                    if let Some(work) = win32_frameless::get_monitor_work_area(hwnd) {
                        if next.right > work.right {
                            let shift = next.right - work.right;
                            next.left = (next.left - shift).max(work.left);
                            next.right = (next.left + target_w.max(cur.width())).min(work.right);
                        }
                        if next.bottom > work.bottom {
                            let shift = next.bottom - work.bottom;
                            next.top = (next.top - shift).max(work.top);
                            next.bottom = (next.top + target_h).min(work.bottom);
                        }
                    }
                    win32_frameless::set_window_rect(hwnd, next, false);
                    ctx.request_repaint();
                    return;
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1000.0, 680.0)));
        ctx.request_repaint();
    }

    fn restore_before_drag_if_maximized(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 && win32_frameless::is_window_maximized(hwnd) {
                win32_frameless::set_window_maximized(hwnd, false);
                let ppp = ctx.pixels_per_point().max(1.0);
                let fallback_w = (1000.0 * ppp).round() as i32;
                let fallback_h = (640.0 * ppp).round() as i32;
                let min_w = (480.0 * ppp).round() as i32;
                let min_h = (360.0 * ppp).round() as i32;
                let restored = win32_frameless::get_window_rect(hwnd);
                let rw = restored.map_or(fallback_w, |r| r.width()).max(min_w);
                let rh = restored.map_or(fallback_h, |r| r.height()).max(min_h);
                if let (Some((cx, cy)), Some(work)) = (
                    win32_frameless::get_cursor_pos(),
                    win32_frameless::get_monitor_work_area(hwnd),
                ) {
                    let frac =
                        ((cx - work.left) as f32 / work.width().max(1) as f32).clamp(0.05, 0.95);
                    let left = cx - (rw as f32 * frac).round() as i32;
                    let top = (cy - (16.0 * ppp).round() as i32).max(work.top);
                    win32_frameless::set_window_rect(
                        hwnd,
                        WinRect {
                            left,
                            top,
                            right: left + rw,
                            bottom: top + rh,
                        },
                        false,
                    );
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = ctx;
    }

    #[cfg(target_os = "windows")]
    fn handle_frameless_resize(&mut self, _ctx: &egui::Context) {}

    #[cfg(not(target_os = "windows"))]
    fn handle_frameless_resize(&mut self, ctx: &egui::Context) {
        if self.is_window_maximized(ctx) {
            return;
        }

        let screen = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        // Keep the top-right window control buttons (Close / Max / Min / Theme / Lock)
        // clickable even right up to the top-right corner of the frameless window.
        let reserve_w = title_bar_controls_reserve_width(title_bar_shows_lock_button(
            self.app_locked,
            self.is_logged_in || self.has_saved_credentials_cached,
            self.app_lock_config.enabled,
        ));
        if pos.y < screen.top() + 34.0 && pos.x >= screen.right() - reserve_w {
            return;
        }
        let border = 5.0_f32;
        let corner = 9.0_f32;
        let left = (pos.x - screen.left()).abs() <= border;
        let right = (screen.right() - pos.x).abs() <= border;
        let top = (pos.y - screen.top()).abs() <= border;
        let bottom = (screen.bottom() - pos.y).abs() <= border;

        let left_c = (pos.x - screen.left()).abs() <= corner;
        let right_c = (screen.right() - pos.x).abs() <= corner;
        let top_c = (pos.y - screen.top()).abs() <= corner;
        let bottom_c = (screen.bottom() - pos.y).abs() <= corner;

        let dir = if top_c && left_c && (top || left) {
            Some(egui::ResizeDirection::NorthWest)
        } else if top_c && right_c && (top || right) {
            Some(egui::ResizeDirection::NorthEast)
        } else if bottom_c && left_c && (bottom || left) {
            Some(egui::ResizeDirection::SouthWest)
        } else if bottom_c && right_c && (bottom || right) {
            Some(egui::ResizeDirection::SouthEast)
        } else if left {
            Some(egui::ResizeDirection::West)
        } else if right {
            Some(egui::ResizeDirection::East)
        } else if top {
            Some(egui::ResizeDirection::North)
        } else if bottom {
            Some(egui::ResizeDirection::South)
        } else {
            None
        };

        if let Some(dir) = dir {
            ctx.set_cursor_icon(Self::resize_cursor_for(dir));
            if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    }

    fn render_custom_title_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = &ui.ctx().clone();
        let is_maximized = self.is_window_maximized(ctx);
        let mut toggle_max_requested = false;
        let mut drag_started = false;
        let resizing_now = false;
        let total_unread = self
            .citilap_desk
            .total_unread()
            .unwrap_or_else(|| self.global_unread_count());
        if self.last_synced_icon_unread != Some(total_unread) {
            self.last_synced_icon_unread = Some(total_unread);
            if let Some(icon) = crate::gui::theme::load_app_icon_with_badge(total_unread) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
            }
            self.sync_window_title_unread(ctx);
        }

        egui::Panel::top("custom_title_bar")
            .exact_size(32.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_app)
                    .inner_margin(Margin {
                        left: 12,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    })
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show_inside(ui, |ui| {
                let bar_rect = ui.max_rect();
                let mut buttons_left_x = bar_rect.right();

                ui.horizontal_centered(|ui| {
                    let (logo_rect, _) =
                        ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                    if let Some(tex) = &self.app_logo_texture {
                        ui.painter().image(
                            tex.id(),
                            logo_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(logo_rect, CornerRadius::same(5), pal.primary);
                    }

                    ui.add_space(6.0);
                    let app_title = self.runtime_mode.window_title();
                    ui.label(
                        RichText::new(app_title)
                            .color(pal.text_primary)
                            .size(13.5)
                            .strong(),
                    );

                    let compact_title_bar = bar_rect.width() < 560.0;
                    if !compact_title_bar {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .color(pal.text_secondary)
                                .size(11.5),
                        );
                    }

                    if self.runtime_mode.is_host()
                        && title_bar_shows_user_name(
                            compact_title_bar,
                            self.is_logged_in,
                            self.app_locked,
                            &self.user_name,
                        )
                    {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("·  {}", truncate_chars(&self.user_name, 18)))
                                .color(pal.text_secondary)
                                .size(12.0),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        let (close_rect, close_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgb(232, 17, 35),
                            );
                        }
                        let close_fg = if close_resp.hovered() {
                            Color32::WHITE
                        } else {
                            pal.text_secondary
                        };
                        let cc = close_rect.center();
                        let d = 4.6_f32;
                        ui.painter().line_segment(
                            [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
                            Stroke::new(1.4_f32, close_fg),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(cc.x + d, cc.y - d), Pos2::new(cc.x - d, cc.y + d)],
                            Stroke::new(1.4_f32, close_fg),
                        );
                        let to_tray = self.hides_to_tray();
                        let close_resp = close_resp.on_hover_text(if to_tray {
                            "Ẩn xuống khay hệ thống (thoát: menu icon khay hoặc Ctrl+Q)"
                        } else {
                            "Đóng ứng dụng (Ctrl+Q)"
                        });
                        if close_resp.clicked() {
                            #[cfg(windows)]
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                ctx.request_repaint();
                            }
                            #[cfg(not(windows))]
                            if to_tray {
                                self.try_trigger_lock(ctx);
                                #[cfg(target_os = "macos")]
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                                #[cfg(not(target_os = "macos"))]
                                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            } else {
                                self.allow_quit = true;
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::EndCall);
                                }
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }

                        let (max_rect, max_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        #[cfg(target_os = "windows")]
                        if self.win_hwnd != 0 {
                            let scale = ctx.pixels_per_point();
                            if scale > 0.0 {
                                win32_frameless::sync_main_max_button_rect(
                                    self.win_hwnd,
                                    Some((
                                        (max_rect.min.x * scale).round() as i32,
                                        (max_rect.min.y * scale).round() as i32,
                                        (max_rect.max.x * scale).round() as i32,
                                        (max_rect.max.y * scale).round() as i32,
                                    )),
                                );
                            }
                        }
                        #[cfg(target_os = "windows")]
                        let nc_max_hovered =
                            win32_frameless::is_main_max_button_hovered(self.win_hwnd);
                        #[cfg(not(target_os = "windows"))]
                        let nc_max_hovered = false;
                        let max_hovered = max_resp.hovered() || nc_max_hovered;
                        if max_hovered {
                            ui.painter()
                                .rect_filled(max_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let max_fg = if max_hovered {
                            pal.text_primary
                        } else {
                            pal.text_secondary
                        };
                        let mc = max_rect.center();
                        if is_maximized {
                            let back = Rect::from_center_size(
                                Pos2::new(mc.x + 1.2, mc.y - 1.2),
                                Vec2::splat(7.8),
                            );
                            let front = Rect::from_center_size(
                                Pos2::new(mc.x - 1.2, mc.y + 1.2),
                                Vec2::splat(7.8),
                            );
                            ui.painter()
                                .rect_stroke(back, CornerRadius::same(1), Stroke::new(1.25_f32, max_fg), egui::StrokeKind::Middle);
                            ui.painter().rect_filled(
                                front,
                                CornerRadius::same(1),
                                if max_hovered {
                                    pal.bg_hover
                                } else {
                                    pal.bg_app
                                },
                            );
                            ui.painter()
                                .rect_stroke(front, CornerRadius::same(1), Stroke::new(1.25_f32, max_fg), egui::StrokeKind::Middle);
                        } else {
                            let sq = Rect::from_center_size(mc, Vec2::splat(9.5));
                            ui.painter()
                                .rect_stroke(sq, CornerRadius::same(1), Stroke::new(1.3_f32, max_fg), egui::StrokeKind::Middle);
                        }
                        let max_tip = if is_maximized {
                            "Khôi phục kích thước"
                        } else {
                            "Phóng to toàn màn hình"
                        };
                        let max_resp = max_resp.on_hover_text(max_tip);
                        if nc_max_hovered && !max_resp.hovered() {
                            egui::Tooltip::always_open(
                                ctx.clone(),
                                ui.layer_id(),
                                max_resp.id.with("nc_tooltip"),
                                max_rect,
                            )
                            .show(|ui| {
                                ui.label(max_tip);
                            });
                        }
                        if max_resp.clicked() {
                            toggle_max_requested = true;
                        }

                        let (min_rect, min_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        if min_resp.hovered() {
                            ui.painter()
                                .rect_filled(min_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let min_fg = if min_resp.hovered() {
                            pal.text_primary
                        } else {
                            pal.text_secondary
                        };
                        let mnc = min_rect.center();
                        ui.painter().line_segment(
                            [Pos2::new(mnc.x - 5.0, mnc.y), Pos2::new(mnc.x + 5.0, mnc.y)],
                            Stroke::new(1.4_f32, min_fg),
                        );
                        if min_resp.on_hover_text("Thu nhỏ").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        let (title_div, _) =
                            ui.allocate_exact_size(Vec2::new(11.0, 32.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(title_div.center().x, title_div.top() + 9.0),
                                Pos2::new(title_div.center().x, title_div.bottom() - 9.0),
                            ],
                            Stroke::new(1.0_f32, pal.border),
                        );

                        let (th_rect, th_resp) =
                            ui.allocate_exact_size(Vec2::new(36.0, 32.0), Sense::click());
                        if th_resp.hovered() {
                            ui.painter()
                                .rect_filled(th_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let th_icon = if self.dark_mode {
                            lucide::SUN
                        } else {
                            lucide::MOON
                        };
                        ui.painter().text(
                            th_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            th_icon,
                            FontId::proportional(13.5),
                            if th_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_muted
                            },
                        );
                        if th_resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Chuyển đổi giao diện Sáng / Tối")
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            self.settings.theme_mode = if self.dark_mode {
                                "dark".to_string()
                            } else {
                                "light".to_string()
                            };
                            crate::os_theme::set_system_active(false);
                            let _ = self.settings.save();
                            self.theme_dirty = true;
                        }

                        buttons_left_x = th_rect.left();

                        if self.runtime_mode.is_host()
                            && title_bar_shows_lock_button(
                                self.app_locked,
                                self.is_logged_in || self.has_saved_credentials_cached,
                                self.app_lock_config.enabled,
                            )
                        {
                            let (lock_rect, lock_resp) =
                                ui.allocate_exact_size(Vec2::new(36.0, 32.0), Sense::click());
                            if lock_resp.hovered() {
                                ui.painter()
                                    .rect_filled(lock_rect, CornerRadius::ZERO, pal.bg_hover);
                            }
                            let (lock_color, lock_tip) = if self.app_lock_config.enabled {
                                (
                                    if lock_resp.hovered() {
                                        pal.primary_hover
                                    } else {
                                        pal.primary
                                    },
                                    if cfg!(target_os = "macos") {
                                        "Khoá ứng dụng (Cmd+L)"
                                    } else {
                                        "Khoá ứng dụng (Ctrl+L)"
                                    },
                                )
                            } else {
                                (
                                    if lock_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    },
                                    "Thiết lập khoá ứng dụng (App Lock)",
                                )
                            };
                            ui.painter().text(
                                lock_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                lucide::LOCK,
                                FontId::proportional(13.5),
                                lock_color,
                            );
                            if lock_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(lock_tip)
                                .clicked()
                            {
                                if self.app_lock_config.enabled {
                                    self.refresh_saved_credentials_cache();
                                    if self.is_logged_in || self.has_saved_credentials_cached {
                                        self.lock_now(ctx);
                                    }
                                } else if self.is_logged_in {
                                    self.open_app_lock_setup_modal(ctx);
                                } else {
                                    self.show_toast("Đăng nhập để thiết lập Khoá ứng dụng");
                                }
                            }
                            buttons_left_x = lock_rect.left();
                        }

                        if !self.app_locked {
                            if let Some(ref upd) = self.update_info {
                                if title_bar_shows_update_pill(
                                    self.app_locked,
                                    upd.has_update,
                                    compact_title_bar,
                                ) {
                                    ui.add_space(6.0);
                                    let badge_txt = if self.update_downloading {
                                        let (dl, tot) = self.update_progress.unwrap_or((0, 0));
                                        if tot > 0 {
                                            let pct = ((dl as f64 / tot as f64) * 100.0).clamp(0.0, 100.0);
                                            format!("{} Đang cập nhật {pct:.0}%", lucide::REFRESH)
                                        } else {
                                            format!("{} Đang tải cập nhật…", lucide::REFRESH)
                                        }
                                    } else {
                                        format!("{} Cập nhật mới v{}", lucide::SPARKLES, upd.latest_version)
                                    };
                                    let upd_pill = egui::Button::new(
                                        RichText::new(badge_txt)
                                            .size(11.2)
                                            .color(pal.primary_fg)
                                            .strong(),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(5));
                                    let r = ui
                                        .add(upd_pill)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text(format!(
                                            "Đã có phiên bản v{} trên GitHub Releases — Bấm để xem chi tiết & cập nhật tự động",
                                            upd.latest_version
                                        ));
                                    buttons_left_x = r.rect.left() - 8.0;
                                    if r.clicked() {
                                        self.update_modal_open = true;
                                        self.update_banner_dismissed = false;
                                    }
                                }
                            }
                        }

                        if self.runtime_mode.is_host()
                            && title_bar_shows_saved_history_btn(
                                self.app_locked,
                                self.is_logged_in,
                                !self.threads.is_empty(),
                            )
                        {
                            ui.add_space(8.0);
                            let hist_btn = egui::Button::new(
                                RichText::new("Xem lịch sử đã lưu")
                                    .size(11.5)
                                    .color(pal.primary_hover)
                                    .strong(),
                            )
                            .fill(pal.soft_tint(pal.primary))
                            .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                            .corner_radius(CornerRadius::same(5));
                            let r = ui
                                .add(hist_btn)
                                .on_hover_cursor(CursorIcon::PointingHand);
                            buttons_left_x = r.rect.left() - 8.0;
                            if r.clicked() {
                                self.is_logged_in = true;
                            }
                        }
                    });
                });

                // 3. Interactive drag / double-click region covering everything left of the control buttons
                let drag_rect = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new((buttons_left_x - 2.0).max(bar_rect.left() + 40.0), bar_rect.max.y),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    Id::new("custom_title_bar_drag"),
                    Sense::click_and_drag(),
                );
                if !resizing_now && drag_resp.double_clicked() {
                    toggle_max_requested = true;
                } else if !resizing_now && drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    drag_started = true;
                }
            });

        if toggle_max_requested {
            self.toggle_maximize(ctx);
        } else if drag_started {
            self.restore_before_drag_if_maximized(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
}

/// Visual lifecycle state of the login QR stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrVisualState {
    Loading,
    Ready,
    Scanned,
    ExpiredOrFailed,
}

/// Produces an optically blurred, camera-unscannable copy of a QR image using a 3-pass separable box blur.
pub fn blur_qr_color_image(src: &egui::ColorImage) -> egui::ColorImage {
    let w = src.size()[0];
    let h = src.size()[1];
    if w == 0 || h == 0 || src.pixels().len() != w.saturating_mul(h) {
        return egui::ColorImage::default();
    }
    let radius = ((w.min(h) as f32 * 0.085).round() as usize).max(3).min(18);
    let mut buf: Vec<[f32; 3]> = src
        .pixels()
        .iter()
        .map(|c| [c.r() as f32, c.g() as f32, c.b() as f32])
        .collect();
    let mut tmp = vec![[0.0_f32; 3]; buf.len()];
    let r_i = radius as isize;
    let win = (radius * 2 + 1) as f32;

    for _ in 0..3 {
        let w_max = (w - 1) as isize;
        for y in 0..h {
            let row = y * w;
            let mut acc = [0.0_f32; 3];
            for k in -r_i..=r_i {
                let sx = k.max(0).min(w_max) as usize;
                let p = buf[row + sx];
                acc[0] += p[0];
                acc[1] += p[1];
                acc[2] += p[2];
            }
            for x in 0..w {
                tmp[row + x] = [acc[0] / win, acc[1] / win, acc[2] / win];
                let x_i = x as isize;
                let sub_x = (x_i - r_i).max(0).min(w_max) as usize;
                let add_x = (x_i + r_i + 1).max(0).min(w_max) as usize;
                let p_sub = buf[row + sub_x];
                let p_add = buf[row + add_x];
                acc[0] += p_add[0] - p_sub[0];
                acc[1] += p_add[1] - p_sub[1];
                acc[2] += p_add[2] - p_sub[2];
            }
        }

        let h_max = (h - 1) as isize;
        for x in 0..w {
            let mut acc = [0.0_f32; 3];
            for k in -r_i..=r_i {
                let sy = k.max(0).min(h_max) as usize;
                let p = tmp[sy * w + x];
                acc[0] += p[0];
                acc[1] += p[1];
                acc[2] += p[2];
            }
            for y in 0..h {
                buf[y * w + x] = [acc[0] / win, acc[1] / win, acc[2] / win];
                let y_i = y as isize;
                let sub_y = (y_i - r_i).max(0).min(h_max) as usize;
                let add_y = (y_i + r_i + 1).max(0).min(h_max) as usize;
                let p_sub = tmp[sub_y * w + x];
                let p_add = tmp[add_y * w + x];
                acc[0] += p_add[0] - p_sub[0];
                acc[1] += p_add[1] - p_sub[1];
                acc[2] += p_add[2] - p_sub[2];
            }
        }
    }

    let pixels: Vec<Color32> = buf
        .into_iter()
        .map(|p| {
            let r = (p[0] * 0.72 + 248.0 * 0.28).round().max(0.0).min(255.0) as u8;
            let g = (p[1] * 0.72 + 250.0 * 0.28).round().max(0.0).min(255.0) as u8;
            let b = (p[2] * 0.72 + 252.0 * 0.28).round().max(0.0).min(255.0) as u8;
            Color32::from_rgb(r, g, b)
        })
        .collect();
    egui::ColorImage::new([w, h], pixels)
}

/// Classifies a raw QR error into a calm overlay headline, subtitle, and clean detail line.
pub fn format_qr_error_summary(raw: &str) -> (&'static str, &'static str, String) {
    let stripped = raw.trim().trim_start_matches("⚠️").trim();
    let stripped = stripped
        .strip_prefix("Quét QR thất bại hoặc hết hạn:")
        .or_else(|| stripped.strip_prefix("Xác nhận đăng nhập QR thất bại:"))
        .unwrap_or(stripped)
        .trim();
    let detail = if stripped.is_empty() {
        "Mã QR không còn hiệu lực.".to_string()
    } else {
        let mut chars = stripped.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            None => "Mã QR không còn hiệu lực.".to_string(),
        }
    };
    let lower = detail.to_lowercase();
    if lower.contains("18012") || lower.contains("giới hạn") || lower.contains("quá nhiều") {
        ("Tạm giới hạn tạo mã", "Vui lòng đợi rồi thử lại", detail)
    } else if lower.contains("hết thời gian")
        || lower.contains("hết hạn")
        || lower.contains("hết hiệu lực")
        || lower.contains("timeout")
        || lower.contains("expired")
    {
        ("Mã QR đã hết hạn", "Tải mã mới để tiếp tục quét", detail)
    } else {
        ("Không thể quét mã QR", "Tải mã mới để thử lại", detail)
    }
}

/// Formats remaining QR validity seconds as `MM:SS`.
pub fn format_qr_remaining(secs: u64) -> String {
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins:02}:{rem:02}")
}

/// Pure layout geometry for the login screen across desktop 2-column and narrow 1-column widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoginLayoutMetrics {
    pub two_column: bool,
    pub shell_w: f32,
    pub left_w: f32,
    pub right_w: f32,
    pub pane_pad_x: f32,
    pub pane_pad_y: f32,
    pub qr_img_side: f32,
    pub qr_box_side: f32,
    pub top_pad: f32,
}

/// Computes responsive geometry for the login split shell without unchecked dynamic clamps.
pub fn compute_login_layout(avail_w: f32, avail_h: f32) -> LoginLayoutMetrics {
    let w = if avail_w.is_finite() && avail_w > 0.0 {
        avail_w
    } else {
        480.0
    };
    let h = if avail_h.is_finite() && avail_h > 0.0 {
        avail_h
    } else {
        360.0
    };
    let two_column = w >= 740.0;
    if two_column {
        let max_shell = (w - 48.0).max(320.0);
        let shell_w = max_shell.min(820.0).max(660.0_f32.min(max_shell));
        let left_w = (shell_w * 0.45).round().max(260.0);
        let right_w = (shell_w - left_w - 1.0).max(280.0);
        let pane_pad_x = if shell_w < 740.0 { 22.0 } else { 28.0 };
        let pane_pad_y = 26.0;
        let right_inner_w = (right_w - pane_pad_x * 2.0).max(180.0);
        let qr_box_side = (right_inner_w - 16.0).min(244.0).max(176.0);
        let qr_img_side = (qr_box_side - 24.0).max(152.0);
        let top_pad = ((h - 470.0) * 0.42).max(18.0);
        LoginLayoutMetrics {
            two_column: true,
            shell_w,
            left_w,
            right_w,
            pane_pad_x,
            pane_pad_y,
            qr_img_side,
            qr_box_side,
            top_pad,
        }
    } else {
        let outer_margin = if w < 420.0 { 16.0 } else { 32.0 };
        let max_shell = (w - outer_margin).max(180.0);
        let shell_w = max_shell.min(420.0);
        let pane_pad_x = if shell_w < 340.0 { 16.0 } else { 24.0 };
        let pane_pad_y = 20.0;
        let inner_w = (shell_w - pane_pad_x * 2.0).max(140.0);
        let qr_box_side = (inner_w - 8.0).min(244.0).max(140.0);
        let qr_img_side = (qr_box_side - 24.0).max(116.0);
        let top_pad = ((h - 520.0) * 0.30).max(14.0);
        LoginLayoutMetrics {
            two_column: false,
            shell_w,
            left_w: shell_w,
            right_w: shell_w,
            pane_pad_x,
            pane_pad_y,
            qr_img_side,
            qr_box_side,
            top_pad,
        }
    }
}

impl ZaloGuiApp {
    fn render_login_screen(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let saved = crate::account_manager::list_saved_accounts(&self.user_uin);
        let adding_account = self.pending_add_account_uin.is_some();
        egui::ScrollArea::vertical()
            .id_salt("login_screen_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                let metrics = compute_login_layout(avail_w, avail_h);
                let side_pad = ((avail_w - metrics.shell_w) * 0.5).max(0.0);
                let base_spacing_x = ui.spacing().item_spacing.x;

                ui.add_space(metrics.top_pad);
                if metrics.two_column {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(side_pad);

                        let left_bg_idx = ui.painter().add(egui::Shape::Noop);
                        let right_bg_idx = ui.painter().add(egui::Shape::Noop);
                        let split_resp = ui
                            .allocate_ui_with_layout(
                                Vec2::new(metrics.shell_w, 0.0),
                                Layout::left_to_right(Align::Min),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(metrics.left_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            egui::Frame::NONE
                                                .inner_margin(Margin::symmetric((metrics.pane_pad_x).round() as i8, (metrics.pane_pad_y).round() as i8))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.x = base_spacing_x;
                                                    let left_inner_w =
                                                        (metrics.left_w - metrics.pane_pad_x * 2.0)
                                                            .max(160.0);
                                                    ui.set_width(left_inner_w);
                                                    self.render_login_brand_pane(
                                                        ui,
                                                        pal,
                                                        &saved,
                                                        adding_account,
                                                        left_inner_w,
                                                    );
                                                });
                                        },
                                    );
                                    ui.add_space(1.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(metrics.right_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            egui::Frame::NONE
                                                .inner_margin(Margin::symmetric((metrics.pane_pad_x).round() as i8, (metrics.pane_pad_y).round() as i8))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.x = base_spacing_x;
                                                    let right_inner_w = (metrics.right_w
                                                        - metrics.pane_pad_x * 2.0)
                                                        .max(180.0);
                                                    ui.set_width(right_inner_w);
                                                    self.render_login_auth_pane(
                                                        ui,
                                                        pal,
                                                        metrics,
                                                        right_inner_w,
                                                    );
                                                });
                                        },
                                    );
                                },
                            )
                            .response;

                        let outer_rect = split_resp.rect;
                        let split_x = (outer_rect.left() + metrics.left_w).round();
                        let left_rect = Rect::from_min_max(
                            outer_rect.min,
                            Pos2::new(split_x, outer_rect.bottom()),
                        );
                        let right_rect = Rect::from_min_max(
                            Pos2::new(split_x, outer_rect.top()),
                            outer_rect.max,
                        );
                        ui.painter().set(
                            left_bg_idx,
                            egui::Shape::rect_filled(
                                left_rect,
                                CornerRadius {
                                    nw: 12,
                                    sw: 12,
                                    ne: 0,
                                    se: 0,
                                },
                                pal.bg_sidebar,
                            ),
                        );
                        ui.painter().set(
                            right_bg_idx,
                            egui::Shape::rect_filled(
                                right_rect,
                                CornerRadius {
                                    nw: 0,
                                    sw: 0,
                                    ne: 12,
                                    se: 12,
                                },
                                pal.bg_elevated,
                            ),
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(split_x, outer_rect.top() + 1.0),
                                Pos2::new(split_x, outer_rect.bottom() - 1.0),
                            ],
                            Stroke::new(1.0_f32, pal.border),
                        );
                        ui.painter().rect_stroke(
                            outer_rect,
                            CornerRadius::same(12),
                            Stroke::new(1.0_f32, pal.border),
                            egui::StrokeKind::Middle,
                        );
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(side_pad);

                        egui::Frame::NONE
                            .fill(pal.bg_elevated)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(Margin::symmetric((metrics.pane_pad_x).round() as i8, (metrics.pane_pad_y).round() as i8))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = base_spacing_x;
                                let inner_w =
                                    (metrics.shell_w - metrics.pane_pad_x * 2.0).max(140.0);
                                ui.set_width(inner_w);
                                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                    ui.horizontal(|ui| {
                                        if let Some(tex) = &self.app_logo_texture {
                                            ui.image((tex.id(), Vec2::new(36.0, 36.0)));
                                            ui.add_space(10.0);
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(if adding_account {
                                                    "Thêm tài khoản Zalo"
                                                } else {
                                                    "ctdozlite"
                                                })
                                                .font(FontId::new(
                                                    17.0,
                                                    crate::gui::theme::font_family_semibold(),
                                                ))
                                                .color(pal.text_primary),
                                            );
                                            ui.label(
                                                RichText::new(if adding_account {
                                                    "Tài khoản hiện tại vẫn được giữ nguyên"
                                                } else {
                                                    "Nhẹ, bảo mật và đồng bộ thời gian thực"
                                                })
                                                .size(12.0)
                                                .color(pal.text_secondary),
                                            );
                                        });
                                    });
                                    ui.add_space(12.0);
                                    let (div_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, 1.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(div_rect.left(), div_rect.center().y),
                                            Pos2::new(div_rect.right(), div_rect.center().y),
                                        ],
                                        Stroke::new(1.0_f32, pal.border),
                                    );
                                    ui.add_space(14.0);

                                    self.render_login_auth_pane(ui, pal, metrics, inner_w);

                                    if adding_account {
                                        ui.add_space(14.0);
                                        self.render_login_add_account_exit_button(ui, pal, inner_w);
                                    }

                                    if !saved.is_empty() {
                                        ui.add_space(14.0);
                                        let (saved_div_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(inner_w, 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(
                                                    saved_div_rect.left(),
                                                    saved_div_rect.center().y,
                                                ),
                                                Pos2::new(
                                                    saved_div_rect.right(),
                                                    saved_div_rect.center().y,
                                                ),
                                            ],
                                            Stroke::new(1.0_f32, pal.border),
                                        );
                                        ui.add_space(12.0);
                                        self.render_saved_accounts_on_login(
                                            ui, pal, &saved, inner_w, true,
                                        );
                                    }
                                });
                            });
                    });
                }

                ui.add_space(24.0);
            });
    }

    fn render_login_brand_pane(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        saved: &[crate::account_manager::AccountProfile],
        adding_account: bool,
        inner_w: f32,
    ) {
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            let pane_top = ui.cursor().top();
            ui.horizontal(|ui| {
                if let Some(tex) = &self.app_logo_texture {
                    ui.image((tex.id(), Vec2::new(44.0, 44.0)));
                    ui.add_space(10.0);
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("ctdozlite")
                            .font(FontId::new(16.5, crate::gui::theme::font_family_semibold()))
                            .color(pal.text_primary),
                    );
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                });
            });

            ui.add_space(18.0);
            ui.label(
                RichText::new(if adding_account {
                    "Thêm tài khoản Zalo"
                } else {
                    "Đăng nhập"
                })
                .font(FontId::new(21.0, crate::gui::theme::font_family_semibold()))
                .color(pal.text_primary),
            );
            ui.add_space(5.0);
            ui.add(
                egui::Label::new(
                    RichText::new(if adding_account {
                        "Tài khoản hiện tại vẫn được giữ nguyên phiên hoạt động."
                    } else {
                        "Nhẹ, bảo mật và đồng bộ tin nhắn thời gian thực."
                    })
                    .size(13.0)
                    .color(pal.text_secondary),
                )
                .wrap(),
            );

            ui.add_space(16.0);
            let (div_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
            ui.painter().line_segment(
                [
                    Pos2::new(div_rect.left(), div_rect.center().y),
                    Pos2::new(div_rect.right(), div_rect.center().y),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
            ui.add_space(16.0);

            if !saved.is_empty() {
                self.render_saved_accounts_on_login(ui, pal, saved, inner_w, true);
            } else {
                self.render_login_quick_guide(ui, pal, inner_w);
            }

            if adding_account {
                ui.add_space(16.0);
                self.render_login_add_account_exit_button(ui, pal, inner_w);
            }

            let used_h = (ui.cursor().top() - pane_top).max(0.0);
            ui.add_space((336.0 - used_h).max(18.0));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lucide::LOCK)
                        .size(11.5)
                        .color(pal.text_muted),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("Phiên đăng nhập lưu riêng trên thiết bị này")
                            .size(11.5)
                            .color(pal.text_muted),
                    )
                    .wrap(),
                );
            });
        });
    }

    fn render_login_quick_guide(&self, ui: &mut egui::Ui, pal: &ThemePalette, inner_w: f32) {
        let heading = match self.login_tab {
            LoginTab::QrCode => "Cách đăng nhập nhanh",
            LoginTab::Password => "Bảo mật phiên cục bộ",
        };
        ui.label(
            RichText::new(heading)
                .font(FontId::new(12.5, crate::gui::theme::font_family_semibold()))
                .color(pal.text_primary),
        );
        ui.add_space(10.0);

        let items: [(&str, &str); 3] = match self.login_tab {
            LoginTab::QrCode => [
                ("1", "Mở ứng dụng Zalo trên điện thoại."),
                ("2", "Chọn biểu tượng quét mã QR ở thanh tìm kiếm."),
                ("3", "Hướng camera vào mã QR bên phải và xác nhận."),
            ],
            LoginTab::Password => [
                (
                    lucide::SHIELD_CHECK,
                    "Khóa phiên lưu mã hóa cục bộ trên máy này.",
                ),
                (
                    lucide::CLOUD,
                    "Đồng bộ tin nhắn, media và nhóm thời gian thực.",
                ),
                (
                    lucide::LOCK,
                    "Mật khẩu chỉ gửi xác thực, không lưu dạng văn bản.",
                ),
            ],
        };

        for (idx, (badge, text)) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.set_width(inner_w);
                let (badge_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(6),
                    pal.bg_elevated,
                );
                ui.painter().rect_stroke(
                    badge_rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, pal.border),
                    egui::StrokeKind::Middle,
                );
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    *badge,
                    FontId::new(
                        if self.login_tab == LoginTab::QrCode {
                            11.5
                        } else {
                            12.5
                        },
                        crate::gui::theme::font_family_semibold(),
                    ),
                    pal.text_secondary,
                );
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(*text)
                            .size(12.5)
                            .color(pal.text_secondary),
                    )
                    .wrap(),
                );
            });
            if idx + 1 < items.len() {
                ui.add_space(9.0);
            }
        }
    }

    fn render_login_add_account_exit_button(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        width: f32,
    ) {
        let back = egui::Button::new(
            RichText::new(format!(
                "{}  Quay lại tài khoản hiện tại",
                lucide::CHEVRON_LEFT
            ))
            .size(12.5)
            .color(pal.text_primary),
        )
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(width.max(140.0), 34.0));
        if ui
            .add(back)
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Thoát thêm tài khoản và quay lại phiên đang dùng")
            .clicked()
        {
            self.exit_add_account();
        }
    }

    fn render_login_auth_pane(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        metrics: LoginLayoutMetrics,
        inner_w: f32,
    ) {
        egui::Frame::NONE
            .fill(pal.bg_input_track)
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                let slide_t = self.anim_bool(
                    ui.ctx(),
                    Id::new("login_tab_slide"),
                    self.login_tab == LoginTab::Password,
                    0.16,
                );
                let track_w = (inner_w - 8.0).max(120.0);
                let tab_w = ((track_w - 4.0) / 2.0).max(60.0);
                let (track_rect, _) =
                    ui.allocate_exact_size(Vec2::new(track_w, 34.0), Sense::hover());
                let left_rect =
                    Rect::from_min_size(track_rect.min, Vec2::new(tab_w, 34.0));
                let right_rect = Rect::from_min_size(
                    Pos2::new(track_rect.right() - tab_w, track_rect.top()),
                    Vec2::new(tab_w, 34.0),
                );
                let pill_x = egui::lerp(left_rect.left()..=right_rect.left(), slide_t);
                let pill_rect =
                    Rect::from_min_size(Pos2::new(pill_x, track_rect.top()), Vec2::new(tab_w, 34.0));
                ui.painter()
                    .rect_filled(pill_rect, CornerRadius::same(8), pal.primary);

                for (rect, tab, title) in [
                    (left_rect, LoginTab::QrCode, "Quét mã QR"),
                    (right_rect, LoginTab::Password, "Số điện thoại"),
                ] {
                    let resp = ui.interact(
                        rect,
                        Id::new(("login_tab_btn", title)),
                        Sense::click(),
                    );
                    let active = self.login_tab == tab;
                    let label_col = if active {
                        pal.primary_fg
                    } else if resp.hovered() {
                        pal.text_primary
                    } else {
                        pal.text_secondary
                    };
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        title,
                        FontId::new(13.0, crate::gui::theme::font_family_semibold()),
                        label_col,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.login_tab = tab;
                    }
                }
            });

        ui.add_space(18.0);

        match self.login_tab {
            LoginTab::QrCode => {
                let mut remaining_secs: Option<u64> = None;
                if self.qr_state == QrVisualState::Ready {
                    if let Some(expires_at) = self.qr_expires_at_ui_time {
                        let rem = expires_at - ui.input(|i| i.time);
                        if rem <= 0.0 {
                            self.qr_state = QrVisualState::ExpiredOrFailed;
                            self.qr_expires_at_ui_time = None;
                            self.qr_status = format!(
                                "hết thời gian chờ quét QR ({}s)",
                                self.qr_timeout_secs
                            );
                        } else {
                            remaining_secs = Some(rem.ceil() as u64);
                            ui.ctx().request_repaint_after(Duration::from_secs(1));
                        }
                    }
                }

                let mut request_new_qr = false;
                ui.vertical_centered(|ui| {
                    match self.qr_state {
                        QrVisualState::Ready if self.qr_texture.is_some() => {
                            if let Some(tex) = &self.qr_texture {
                                egui::Frame::NONE
                                    .fill(Color32::WHITE)
                                    .corner_radius(CornerRadius::same(12))
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.image((tex.id(), Vec2::splat(metrics.qr_img_side)));
                                    });
                            }

                            ui.add_space(12.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.qr_status)
                                        .color(pal.text_secondary)
                                        .size(12.5),
                                )
                                .wrap(),
                            );
                            if let Some(rem) = remaining_secs {
                                ui.add_space(4.0);
                                let label_col = if rem <= 20 {
                                    pal.danger_text
                                } else {
                                    pal.text_muted
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "{}  Hiệu lực còn {}",
                                        lucide::CLOCK,
                                        format_qr_remaining(rem)
                                    ))
                                    .size(11.5)
                                    .color(label_col),
                                );
                            }
                            ui.add_space(12.0);
                            let refresh_btn = egui::Button::new(
                                RichText::new(format!("{}  Làm mới mã QR", lucide::REFRESH))
                                    .size(13.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(inner_w.min(220.0), 36.0));
                            if ui
                                .add_enabled(!self.login_in_progress, refresh_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                request_new_qr = true;
                            }
                        }
                        QrVisualState::ExpiredOrFailed => {
                            let (qr_box_rect, _) = ui.allocate_exact_size(
                                Vec2::splat(metrics.qr_box_side),
                                Sense::hover(),
                            );
                            if let Some(blur_tex) = &self.qr_blurred_texture {
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    Color32::WHITE,
                                );
                                ui.painter().image(
                                    blur_tex.id(),
                                    qr_box_rect.shrink(12.0),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                let [r, g, b, _] = pal.bg_elevated.to_array();
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    Color32::from_rgba_unmultiplied(
                                        r,
                                        g,
                                        b,
                                        if pal.is_dark { 172 } else { 190 },
                                    ),
                                );
                            } else {
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    pal.bg_input_track,
                                );
                            }
                            ui.painter().rect_stroke(
                                qr_box_rect,
                                CornerRadius::same(12),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );

                            let (overlay_title, overlay_sub, clean_detail) =
                                format_qr_error_summary(&self.qr_status);
                            ui.scope_builder(
                                egui::UiBuilder::new().max_rect(qr_box_rect),
                                |ui| {
                                    ui.add_space(((metrics.qr_box_side - 124.0) * 0.5).max(12.0));
                                    let card_w =
                                        (metrics.qr_box_side - 36.0).min(196.0).max(148.0);
                                    let card_inner_w = (card_w - 28.0).max(120.0);
                                    let card_side_pad =
                                        ((qr_box_rect.width() - card_w) * 0.5).max(8.0);
                                    let base_spacing_x = ui.spacing().item_spacing.x;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        ui.add_space(card_side_pad);
                                        egui::Frame::NONE
                                            .fill(pal.bg_elevated)
                                            .corner_radius(CornerRadius::same(12))
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .inner_margin(Margin::symmetric(14, 12))
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing.x = base_spacing_x;
                                                ui.set_width(card_inner_w);
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        RichText::new(overlay_title)
                                                            .font(FontId::new(
                                                                13.0,
                                                                crate::gui::theme::font_family_semibold(),
                                                            ))
                                                            .color(pal.text_primary),
                                                    );
                                                    ui.add_space(3.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(overlay_sub)
                                                                .size(11.5)
                                                                .color(pal.text_secondary),
                                                        )
                                                        .wrap(),
                                                    );
                                                    ui.add_space(10.0);
                                                    let retry_btn = egui::Button::new(
                                                        RichText::new(format!(
                                                            "{}  Tải mã mới",
                                                            lucide::REFRESH
                                                        ))
                                                        .size(12.5)
                                                        .color(pal.primary_fg)
                                                        .strong(),
                                                    )
                                                    .fill(pal.primary)
                                                    .corner_radius(CornerRadius::same(8))
                                                    .min_size(Vec2::new(card_inner_w, 34.0));
                                                    if ui
                                                        .add_enabled(
                                                            !self.login_in_progress,
                                                            retry_btn,
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .clicked()
                                                    {
                                                        request_new_qr = true;
                                                    }
                                                });
                                            });
                                    });
                                },
                            );

                            ui.add_space(12.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(clean_detail)
                                        .color(pal.danger_text)
                                        .size(12.0),
                                )
                                .wrap(),
                            );
                        }
                        QrVisualState::Scanned => {
                            let (qr_box_rect, _) = ui.allocate_exact_size(
                                Vec2::splat(metrics.qr_box_side),
                                Sense::hover(),
                            );
                            if let Some(blur_tex) = &self.qr_blurred_texture {
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    Color32::WHITE,
                                );
                                ui.painter().image(
                                    blur_tex.id(),
                                    qr_box_rect.shrink(12.0),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                let [r, g, b, _] = pal.bg_elevated.to_array();
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    Color32::from_rgba_unmultiplied(
                                        r,
                                        g,
                                        b,
                                        if pal.is_dark { 172 } else { 190 },
                                    ),
                                );
                            } else {
                                ui.painter().rect_filled(
                                    qr_box_rect,
                                    CornerRadius::same(12),
                                    pal.bg_input_track,
                                );
                            }
                            ui.painter().rect_stroke(
                                qr_box_rect,
                                CornerRadius::same(12),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );

                            ui.scope_builder(
                                egui::UiBuilder::new().max_rect(qr_box_rect),
                                |ui| {
                                    ui.add_space(((metrics.qr_box_side - 118.0) * 0.5).max(12.0));
                                    let card_w =
                                        (metrics.qr_box_side - 36.0).min(196.0).max(148.0);
                                    let card_inner_w = (card_w - 28.0).max(120.0);
                                    let card_side_pad =
                                        ((qr_box_rect.width() - card_w) * 0.5).max(8.0);
                                    let base_spacing_x = ui.spacing().item_spacing.x;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        ui.add_space(card_side_pad);
                                        egui::Frame::NONE
                                            .fill(pal.bg_elevated)
                                            .corner_radius(CornerRadius::same(12))
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .inner_margin(Margin::symmetric(14, 12))
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing.x = base_spacing_x;
                                                ui.set_width(card_inner_w);
                                                ui.vertical_centered(|ui| {
                                                    let (badge_rect, _) = ui.allocate_exact_size(
                                                        Vec2::splat(28.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        badge_rect.center(),
                                                        14.0,
                                                        pal.accent_online,
                                                    );
                                                    ui.painter().text(
                                                        badge_rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        lucide::CHECK,
                                                        FontId::proportional(14.0),
                                                        pal.primary_fg,
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.label(
                                                        RichText::new("Đã quét mã QR")
                                                            .font(FontId::new(
                                                                13.0,
                                                                crate::gui::theme::font_family_semibold(),
                                                            ))
                                                            .color(pal.text_primary),
                                                    );
                                                    ui.add_space(3.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(format!(
                                                                "Bấm Đăng nhập trên điện thoại ({})",
                                                                self.qr_scanned_name
                                                            ))
                                                            .size(11.5)
                                                            .color(pal.text_secondary),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                            });
                                    });
                                },
                            );

                            ui.add_space(12.0);
                            let other_btn = egui::Button::new(
                                RichText::new(format!("{}  Dùng mã QR khác", lucide::REFRESH))
                                    .size(13.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(inner_w.min(220.0), 34.0));
                            if ui
                                .add_enabled(!self.login_in_progress, other_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                request_new_qr = true;
                            }
                        }
                        QrVisualState::Loading | QrVisualState::Ready => {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::splat(metrics.qr_box_side),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(12),
                                pal.bg_input_track,
                            );
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(12),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );
                            draw_icon_refresh(
                                ui.painter(),
                                rect.center() - Vec2::new(0.0, 14.0),
                                18.0,
                                pal.text_muted,
                            );
                            ui.painter().text(
                                rect.center() + Vec2::new(0.0, 12.0),
                                egui::Align2::CENTER_CENTER,
                                "Đang tạo mã QR…",
                                FontId::proportional(13.0),
                                pal.text_secondary,
                            );

                            ui.add_space(12.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.qr_status)
                                        .color(pal.text_secondary)
                                        .size(12.5),
                                )
                                .wrap(),
                            );
                        }
                    }

                    if request_new_qr && !self.login_in_progress {
                        self.login_in_progress = true;
                        self.reset_qr_loading("Đang xin mã QR mới…");
                        if let Some(tx) = WORKER_TX.get() {
                            let _ = tx.send(WorkerCmd::RequestQr);
                        }
                    }
                });
            }
            LoginTab::Password => {
                let phone_id = Id::new("login_phone_input");
                let pass_id = Id::new("login_password_input");
                let phone_focused = ui.memory(|m| m.has_focus(phone_id));
                let pass_focused = ui.memory(|m| m.has_focus(pass_id));
                let mut submit_requested = false;

                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.label(
                        RichText::new("Số điện thoại")
                            .font(FontId::new(12.5, crate::gui::theme::font_family_semibold()))
                            .color(pal.text_secondary),
                    );
                    ui.add_space(4.0);
                    crate::gui::theme::styled_input_frame(pal, phone_focused).show(ui, |ui| {
                        ui.add_sized(
                            [ui.available_width(), 22.0],
                            egui::TextEdit::singleline(&mut self.phone_input)
                                .id(phone_id)
                                .frame(egui::Frame::NONE)
                                .hint_text("Ví dụ: 0912345678"),
                        );
                    });
                    ui.add_space(12.0);

                    ui.label(
                        RichText::new("Mật khẩu")
                            .font(FontId::new(12.5, crate::gui::theme::font_family_semibold()))
                            .color(pal.text_secondary),
                    );
                    ui.add_space(4.0);
                    let pass_resp =
                        crate::gui::theme::styled_input_frame(pal, pass_focused)
                            .show(ui, |ui| {
                                ui.add_sized(
                                    [ui.available_width(), 22.0],
                                    egui::TextEdit::singleline(&mut self.password_input)
                                        .id(pass_id)
                                        .frame(egui::Frame::NONE)
                                        .password(true)
                                        .hint_text("Nhập mật khẩu Zalo"),
                                )
                            })
                            .inner;
                    if pass_resp.lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter))
                        && !self.login_in_progress
                        && !self.phone_input.trim().is_empty()
                    {
                        submit_requested = true;
                    }
                    ui.add_space(14.0);

                    if !self.login_status_msg.is_empty() {
                        let (fill, stroke, text_col) = if self.login_in_progress {
                            (pal.bg_input_track, pal.border, pal.text_secondary)
                        } else {
                            (
                                pal.soft_tint(pal.danger),
                                pal.soft_stroke(pal.danger),
                                pal.danger_text,
                            )
                        };
                        let copy_detail = self
                            .login_failure
                            .as_ref()
                            .filter(|f| {
                                !self.login_in_progress
                                    && !f.detail.is_empty()
                                    && f.message() == self.login_status_msg
                            })
                            .map(|f| f.detail.clone());
                        egui::Frame::NONE
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, stroke))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 20.0).max(100.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.login_status_msg)
                                            .color(text_col)
                                            .size(12.5),
                                    )
                                    .wrap(),
                                );
                                if let Some(detail) = copy_detail {
                                    let copy = ui.small_button(
                                        RichText::new("Sao chép chi tiết kỹ thuật")
                                            .color(pal.text_secondary)
                                            .size(11.0),
                                    );
                                    if copy.clicked() {
                                        ui.ctx().copy_text(detail);
                                    }
                                }
                            });
                        ui.add_space(12.0);
                    }

                    let btn = egui::Button::new(
                        RichText::new(if self.login_in_progress {
                            "Đang đăng nhập…"
                        } else {
                            "Đăng nhập"
                        })
                        .color(pal.primary_fg)
                        .size(14.0)
                        .strong(),
                    )
                    .fill(pal.primary)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(inner_w, 38.0));

                    if ui
                        .add_enabled(!self.login_in_progress, btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        submit_requested = true;
                    }

                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Mẹo: Quét mã QR nhanh hơn và ổn định hơn trên máy mới.")
                                .size(11.5)
                                .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                });

                if submit_requested {
                    self.login_in_progress = true;
                    self.login_status_msg = "Đang kết nối…".into();
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::LoginPassword {
                            phone: self.phone_input.clone(),
                            pass: self.password_input.clone(),
                        });
                    }
                }
            }
        }
    }

    fn reset_qr_loading(&mut self, status: impl Into<String>) {
        self.qr_texture = None;
        self.qr_blurred_texture = None;
        self.qr_state = QrVisualState::Loading;
        self.qr_scanned_name.clear();
        self.qr_expires_at_ui_time = None;
        self.qr_status = status.into();
    }

    /// Raise OS banners and the menu badge for messages received by an inactive account.
    fn handle_background_account_activity(
        &mut self,
        activity: crate::background_accounts::BackgroundActivity,
    ) {
        // The listener of an account that just became active may still flush one event.
        if activity.uin == self.user_uin {
            return;
        }
        // Mute state is evaluated by the listener from that account's own thread list;
        // `settings.muted_threads` describes the active account and must not apply here.
        let unread = activity.incoming.max(1);
        let banners: Vec<(String, String, Option<String>)> = activity
            .banners
            .iter()
            .map(|b| {
                let raw_title = format!("{} → {}", b.title, activity.account_name);
                let (title, body, _) =
                    self.mask_notification_payload(&raw_title, &b.body, None, unread);
                (title, body, None)
            })
            .collect();
        if banners.is_empty() {
            return;
        }
        *self
            .background_unread
            .entry(activity.uin.clone())
            .or_insert(0) += unread;
        if self.settings.enable_notifications {
            if self.settings.play_notification_sound {
                crate::media::play_notification_chime();
            }
            match self.settings.tray_bubble_mode {
                TrayBubbleMode::Off => {}
                TrayBubbleMode::Simple => {
                    let total_unread = self.global_unread_count()
                        + self.background_unread.values().sum::<usize>();
                    let simple_body = format_simple_tray_notification(total_unread);
                    #[cfg(target_os = "windows")]
                    {
                        let req = crate::windows_toast::ToastRequest {
                            thread_id: String::new(),
                            title: "ctdozlite".to_string(),
                            body: simple_body.clone(),
                            avatar_path: None,
                            masked: self.should_mask_notifications(),
                            allow_quick_reply: false,
                        };
                        let fallback = Some(IncomingPopupState::new(
                            String::new(),
                            "ctdozlite".to_string(),
                            simple_body,
                            None,
                            false,
                            total_unread,
                        ));
                        self.dispatch_windows_notification(None, req, fallback, total_unread);
                        return;
                    }
                    #[cfg(not(target_os = "windows"))]
                    crate::os_notify::notify("ctdozlite", &simple_body);
                }
                TrayBubbleMode::Full => {
                    #[cfg(target_os = "windows")]
                    {
                        let total_unread = self.global_unread_count()
                            + self.background_unread.values().sum::<usize>();
                        if let Some((title, body, icon)) = banners.last().cloned() {
                            let req = crate::windows_toast::ToastRequest {
                                thread_id: String::new(),
                                title: title.clone(),
                                body: body.clone(),
                                avatar_path: icon,
                                masked: self.should_mask_notifications(),
                                allow_quick_reply: false,
                            };
                            let fallback = Some(IncomingPopupState::new(
                                String::new(),
                                title,
                                body,
                                None,
                                false,
                                activity.incoming,
                            ));
                            self.dispatch_windows_notification(None, req, fallback, total_unread);
                        }
                        return;
                    }
                    #[cfg(not(target_os = "windows"))]
                    crate::os_notify::notify_chat_batch(&banners);
                }
            }
        }
    }

    /// Refresh the cached saved-credentials flag without running disk checks per frame.
    pub(crate) fn refresh_saved_credentials_cache(&mut self) {
        self.has_saved_credentials_cached =
            self.is_logged_in || crate::account_manager::has_any_saved_credentials();
    }

    /// Reload the saved accounts shown in the account menu.
    pub(crate) fn refresh_account_menu_accounts(&mut self) {
        self.account_menu_accounts = crate::account_manager::list_saved_accounts(&self.user_uin);
        self.has_saved_credentials_cached = self.is_logged_in
            || !self.account_menu_accounts.is_empty()
            || crate::account_manager::has_any_saved_credentials();
    }

    /// Switch the UI to another saved account without scanning a QR code again.
    pub(crate) fn switch_to_saved_account(&mut self, target_uin: String) {
        if self.account_switch_in_flight {
            return;
        }
        self.account_switch_in_flight = true;
        self.invalidate_screenshot_capture();
        self.flush_group_note_pending();
        self.status_msg = "Đang chuyển tài khoản…".into();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::SwitchAccount { target_uin });
        }
    }

    /// Open the login screen to sign in one more account while keeping the current one.
    pub(crate) fn begin_add_account(&mut self) {
        self.flush_group_note_pending();
        if let Err(e) = crate::account_manager::save_current_account_snapshot(&self.user_uin) {
            self.show_toast(format!("⚠️ Không lưu được phiên hiện tại: {e}"));
            self.pending_add_account_uin = None;
            return;
        }
        let prev_uin = self.user_uin.clone();
        self.settings.switch_account_preferences(
            Some(&prev_uin),
            "",
            crate::login::unix_now() as i64,
        );
        self.has_saved_credentials_cached = true;
        if !self.user_uin.is_empty() {
            self.pending_add_account_uin = Some(self.user_uin.clone());
        }
        self.reset_backup_ui();
        set_backup_media_scope("");
        self.image_viewer = None;
        self.image_print_modal = None;
        self.is_logged_in = false;
        self.invalidate_screenshot_capture();
        self.clear_pending_attachments();
        self.cancel_voice_recording();
        self.account_switch_in_flight = false;
        self.clear_map_cache_and_viewer();
        self.user_name.clear();
        self.user_uin.clear();
        self.active_account_epoch = crate::account_manager::account_epoch();
        self.settings.save();
        if let Ok(mut kt) = KNOWN_THREADS.lock() {
            *kt = (String::new(), 0, Vec::new());
        }
        if let Ok(mut watch) = VANISH_THREADS.lock() {
            *watch = (String::new(), 0, Vec::new());
        }
        self.reset_archived_chat_state(None);
        self.threads.clear();
        self.selected_thread_index = 0;
        self.local_history_request = None;
        self.local_history_failed = false;
        self.clear_pending_texture_uploads();
        self.reset_qr_loading("Đang xin mã QR mới…");
        self.login_tab = LoginTab::QrCode;
        self.login_in_progress = true;
        self.login_status_msg.clear();
        self.phone_input.clear();
        self.password_input.clear();
        self.reset_qr_loading("Đang xin mã QR mới…");
        self.status_msg = "Đang xin mã QR đăng nhập tài khoản mới…".into();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::BeginAddAccount);
        }
    }

    /// Leave the add-account login screen and return to the account used before.
    fn exit_add_account(&mut self) {
        let Some(prev_uin) = self.pending_add_account_uin.take() else {
            return;
        };
        self.login_in_progress = false;
        self.account_switch_in_flight = true;
        self.invalidate_screenshot_capture();
        self.login_status_msg.clear();
        self.password_input.clear();
        self.status_msg = "Đã thoát thêm tài khoản".into();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::SwitchAccount {
                target_uin: prev_uin,
            });
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        let raw = msg.into();
        let mask = self.should_mask_notifications();
        let (text, _) = prepare_toast_payload(
            self.app_locked,
            self.app_lock_config.hide_notifications_when_locked,
            raw.clone(),
            None,
        );
        if !mask {
            self.status_msg = raw;
        }
        self.toast_notice = Some((text, std::time::Instant::now()));
        self.toast_reveal_path = None;
    }

    /// Toast with an "Mở thư mục" button that reveals `path` in the OS file manager.
    /// Toast for a finished file download: the saved path, a plain note for a cancel, or the
    /// error.
    fn report_file_download(&mut self, res: Result<(String, String), String>) {
        match res {
            Ok((fname, path)) => {
                // The toast's "Mở thư mục" button reveals the file on demand (#102)
                // instead of popping the file manager up after every download.
                self.show_toast_with_reveal(
                    format!("✅ Đã lưu tập tin \"{fname}\" tại {path}"),
                    path,
                );
            }
            Err(e) if e == crate::download::DownloadError::Cancelled.to_string() => {
                self.show_toast(e)
            }
            Err(e) => {
                let msg = format!("⚠️ Lỗi lưu tập tin: {e}");
                self.status_msg = msg.clone();
                self.show_toast(msg);
            }
        }
    }

    /// The account and account epoch a download started now belongs to.
    fn download_origin(&self) -> crate::download::DownloadOrigin {
        crate::download::DownloadOrigin::new(self.user_uin.clone(), self.active_account_epoch)
    }

    fn show_toast_with_reveal(&mut self, msg: impl Into<String>, path: String) {
        let (_, reveal) = prepare_toast_payload(
            self.app_locked,
            self.app_lock_config.hide_notifications_when_locked,
            String::new(),
            Some(path),
        );
        self.show_toast(msg);
        self.toast_reveal_path = reveal;
    }

    fn composer_thread_id(&self) -> String {
        self.threads
            .get(self.selected_thread_index)
            .map(|t| t.id.clone())
            .unwrap_or_default()
    }

    fn clear_pending_attachments(&mut self) {
        self.pending_attachments.clear();
        self.parked_attachments.clear();
        self.thread_id_renames.clear();
        self.pending_excel_paste = None;
    }

    /// Stop an in-progress recording and drop the switch prompt that belonged to it.
    pub(super) fn cancel_voice_recording(&mut self) {
        if let Some(rec) = self.voice_recorder.take() {
            rec.cancel();
        }
        self.voice_record_thread = None;
        self.pending_voice_switch = None;
    }

    /// Keep parked files and in-flight media owners on a contact whose thread id changed.
    fn retarget_thread_media(&mut self, old_id: &str, new_id: &str) {
        migrate_parked_thread_key(&mut self.parked_attachments, old_id, new_id);
        if old_id.is_empty() || new_id.is_empty() || old_id == new_id {
            return;
        }
        self.thread_id_renames
            .insert(old_id.to_string(), new_id.to_string());
        for renamed in self.thread_id_renames.values_mut() {
            if renamed == old_id {
                *renamed = new_id.to_string();
            }
        }
        if self.voice_record_thread.as_deref() == Some(old_id) {
            self.voice_record_thread = Some(new_id.to_string());
        }
        if self.pending_voice_switch.as_deref() == Some(old_id) {
            self.pending_voice_switch = Some(new_id.to_string());
        }
        if self.screenshot_attach_thread.as_deref() == Some(old_id) {
            self.screenshot_attach_thread = Some(new_id.to_string());
        }
    }

    /// Drop composer media that belonged to a thread the user deleted or left.
    /// If that thread was open, restore the queue of the chat that is selected now.
    pub(super) fn drop_removed_thread_media(&mut self, thread_id: &str, removed_open: bool) {
        self.parked_attachments.remove(thread_id);
        if removed_open {
            self.pending_attachments.clear();
            let next = self.composer_thread_id();
            if !next.is_empty() && next != thread_id {
                self.pending_attachments =
                    restore_thread_attachments(&mut self.parked_attachments, &next);
            }
        }
        let owns_recording = self.voice_record_thread.as_deref() == Some(thread_id)
            || (removed_open && self.voice_recorder.is_some());
        if owns_recording {
            self.cancel_voice_recording();
        } else if self.pending_voice_switch.as_deref() == Some(thread_id) {
            self.pending_voice_switch = None;
        }
    }

    /// Remember the open thread so a screenshot that finishes after a switch still
    /// lands on the conversation that started the capture.
    pub(super) fn remember_screenshot_attach_thread(&mut self) {
        let thread_id = self.composer_thread_id();
        self.screenshot_attach_thread = if thread_id.is_empty() {
            None
        } else {
            Some(thread_id)
        };
    }

    /// Append files to the composer queue of `thread_id`, skipping duplicates and
    /// anything past the cap, then toast a summary when that thread is open.
    /// `truncated` counts files already dropped upstream.
    fn queue_attachments(
        &mut self,
        ctx: &egui::Context,
        thread_id: &str,
        items: Vec<attachments::PreparedAttachment>,
        truncated: usize,
    ) -> usize {
        let ids: Vec<String> = self
            .threads
            .iter()
            .map(|thread| thread.id.clone())
            .collect();
        let thread_id = resolve_renamed_thread_id(&ids, &self.thread_id_renames, thread_id);
        let thread_id = thread_id.as_str();
        let thread_known = ids.iter().any(|known| known == thread_id);
        if !attachment_batch_still_acceptable(
            self.is_logged_in,
            self.app_locked,
            self.account_switch_in_flight,
            thread_id,
            thread_known,
        ) {
            return 0;
        }
        let open_thread = self.composer_thread_id();
        let queue_on_open =
            thread_id.is_empty() || attachment_batch_targets_open_thread(thread_id, &open_thread);
        let mut queue = if queue_on_open {
            std::mem::take(&mut self.pending_attachments)
        } else {
            self.parked_attachments
                .remove(thread_id)
                .unwrap_or_default()
        };
        let mut queued_paths: Vec<std::path::PathBuf> =
            queue.iter().map(|a| a.path.clone()).collect();
        let mut rejected = truncated;
        let mut added = 0usize;
        for item in items {
            let (n_added, n_rejected) = attachments::merge_into_queue(
                &mut queued_paths,
                vec![item.path.clone()],
                attachments::MAX_PENDING_ATTACHMENTS,
            );
            rejected += n_rejected;
            if n_added == 0 {
                continue;
            }
            added += 1;
            let (dims, thumb) = match item.preview {
                Some((w, h, col)) => {
                    let tex = ctx.load_texture(
                        format!("attach_preview_{}", item.path.display()),
                        col,
                        TextureOptions::LINEAR,
                    );
                    (Some((w, h)), Some(tex))
                }
                None => (None, None),
            };
            queue.push(attachments::PendingAttachment {
                path: item.path,
                dims,
                thumb,
            });
        }
        let total = queue.len();
        if queue_on_open {
            self.pending_attachments = queue;
            if added > 0 {
                self.composer_focus_pending = true;
            }
        } else if queue.is_empty() {
            self.parked_attachments.remove(thread_id);
        } else {
            self.parked_attachments
                .insert(thread_id.to_string(), queue);
        }
        if queue_on_open {
            let msg = match (added, rejected) {
                (0, 0) => "Không có tập tin mới để đính kèm".to_string(),
                (a, 0) => format!("Đã thêm {a} tệp ({total} đang chờ) — nhấn Enter để gửi"),
                (a, r) => format!(
                    "Đã thêm {a} tệp, bỏ qua {r} tệp vì vượt giới hạn {} tệp",
                    attachments::MAX_PENDING_ATTACHMENTS
                ),
            };
            self.show_toast(msg);
        }
        added
    }

    /// Queue whatever the clipboard holds: copied files first (decoded on the worker),
    /// otherwise a raw bitmap respecting `settings.excel_paste_mode` when text is also present.
    /// Returns `true` when the paste was handled (and any `egui::Event::Paste` should be swallowed).
    fn paste_clipboard_attachments(&mut self, ctx: &egui::Context) -> bool {
        if self.pending_excel_paste.is_some() {
            return false;
        }
        let files = attachments::read_clipboard_file_list();
        if !files.is_empty() {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::PrepareAttachments {
                    paths: files,
                    thread_id: self.composer_thread_id(),
                });
            }
            return true;
        }
        let clipboard_text = extract_egui_paste_text(ctx).or_else(read_clipboard_text);
        let has_text = clipboard_text.is_some();
        if has_text
            && resolve_excel_paste_action(&self.settings.excel_paste_mode, true, true)
                == ExcelPasteAction::PasteText
        {
            return false;
        }
        let Some((path, w, h, image)) = read_clipboard_image_to_png() else {
            return false;
        };
        match resolve_excel_paste_action(&self.settings.excel_paste_mode, has_text, true) {
            ExcelPasteAction::AttachImage => {
                self.queue_decoded_image(ctx, path, w, h, image);
                true
            }
            ExcelPasteAction::PasteText => {
                let _ = std::fs::remove_file(&path);
                false
            }
            ExcelPasteAction::AskUser => {
                let thread_id = self
                    .threads
                    .get(self.selected_thread_index)
                    .map(|t| t.id.clone());
                self.pending_excel_paste = Some(PendingExcelPaste {
                    text: clipboard_text.unwrap_or_default(),
                    image_path: path,
                    image_width: w,
                    image_height: h,
                    image_preview: image,
                    thread_id,
                });
                true
            }
        }
    }

    /// Queue an image already decoded on the UI thread (raw clipboard bitmap, screenshot).
    fn queue_decoded_image(
        &mut self,
        ctx: &egui::Context,
        path: std::path::PathBuf,
        width: u32,
        height: u32,
        image: egui::ColorImage,
    ) -> usize {
        let thread_id = self.composer_thread_id();
        self.queue_decoded_image_for(ctx, &thread_id, path, width, height, image)
    }

    fn queue_decoded_image_for(
        &mut self,
        ctx: &egui::Context,
        thread_id: &str,
        path: std::path::PathBuf,
        width: u32,
        height: u32,
        image: egui::ColorImage,
    ) -> usize {
        self.queue_attachments(
            ctx,
            thread_id,
            vec![attachments::PreparedAttachment {
                path,
                preview: Some((width, height, image)),
            }],
            0,
        )
    }

    /// Spawn the one-shot helper lazily, only when a capture is requested.
    /// A failed spawn is not latched: the next capture retries, and the
    /// in-process overlay covers this capture.
    fn ensure_screenshot_helper(&mut self, ctx: &egui::Context) {
        if self.screenshot_helper.is_some()
            || !self.is_logged_in
            || self.app_locked
            || self.account_switch_in_flight
        {
            return;
        }
        if let Some(helper) = screenshot_helper::ScreenshotHelper::spawn(ctx.clone()) {
            self.screenshot_helper = Some(helper);
        }
    }

    /// Drop the helper process (after its single result, on invalidation, or
    /// on failure) so no second GUI process stays resident while idle.
    fn stop_screenshot_helper(&mut self) {
        if let Some(mut helper) = self.screenshot_helper.take() {
            helper.shutdown();
        }
    }

    /// Drop any in-flight capture and drain queued hotkey presses so a press
    /// captured before lock/logout/account-switch cannot fire afterwards.
    fn invalidate_screenshot_capture(&mut self) {
        self.screenshot_overlay = None;
        self.screenshot_helper_busy = false;
        self.screenshot_attach_thread = None;
        self.screenshot_capture_gen = self.screenshot_capture_gen.wrapping_add(1);
        let _ = screenshot_overlay::take_hotkey_pressed();
        self.stop_screenshot_helper();
    }

    /// Keep the global hotkey registered only while it may legitimately fire:
    /// setting on, logged in, unlocked, and not switching accounts. A failed
    /// registration is toasted once per episode and retried by the throttled
    /// poster in `set_global_hotkey_enabled`.
    fn sync_screenshot_hotkey(&mut self) {
        let eligible = self.settings.screenshot_hotkey_enabled
            && self.is_logged_in
            && !self.app_locked
            && !self.account_switch_in_flight;
        screenshot_overlay::set_global_hotkey_enabled(eligible);
        if screenshot_overlay::hotkey_registered() {
            self.screenshot_hotkey_error_shown = false;
        }
        if screenshot_overlay::take_hotkey_failed() && !self.screenshot_hotkey_error_shown {
            self.screenshot_hotkey_error_shown = true;
            self.show_toast(
                "Không đăng ký được phím tắt Ctrl+Alt+S — phím có thể đang bị ứng dụng khác chiếm",
            );
        }
    }

    fn poll_screenshot_hotkey(&mut self, ctx: &egui::Context) {
        let pressed = screenshot_overlay::take_hotkey_pressed();
        if self.screenshot_overlay.is_some()
            || self.screenshot_helper_busy
            || !pressed
            || !self.settings.screenshot_hotkey_enabled
            || !self.is_logged_in
            || self.app_locked
            || self.account_switch_in_flight
        {
            return;
        }
        self.begin_screenshot_capture(ctx);
    }

    /// Drain one-shot helper results; a disconnect while busy falls back
    /// in-process for that capture only (never latched, never a respawn loop).
    fn poll_screenshot_helper(&mut self, ctx: &egui::Context) {
        let mut results = Vec::new();
        if let Some(helper) = self.screenshot_helper.as_ref() {
            while let Some(result) = helper.try_result() {
                results.push(result);
            }
        }
        for result in results {
            match result {
                screenshot_helper::HelperResult::Image { kind, png, rgba } => {
                    self.screenshot_helper_busy = false;
                    self.stop_screenshot_helper();
                    let Some(rgba) = rgba else {
                        self.show_toast("Không thể xử lý ảnh chụp màn hình");
                        continue;
                    };
                    match kind {
                        crate::screenshot_ipc::HelperResultKind::Copy => {
                            self.finish_screenshot_overlay(
                                ctx,
                                screenshot_overlay::OverlayOutcome::Copy { png, rgba },
                            );
                        }
                        crate::screenshot_ipc::HelperResultKind::Attach => {
                            self.finish_screenshot_overlay(
                                ctx,
                                screenshot_overlay::OverlayOutcome::Attach { rgba },
                            );
                        }
                        _ => {}
                    }
                }
                screenshot_helper::HelperResult::Empty { kind } => {
                    self.screenshot_helper_busy = false;
                    self.stop_screenshot_helper();
                    match kind {
                        crate::screenshot_ipc::HelperResultKind::Cancel => {
                            self.finish_screenshot_overlay(
                                ctx,
                                screenshot_overlay::OverlayOutcome::Cancel,
                            );
                        }
                        crate::screenshot_ipc::HelperResultKind::Error => {
                            self.show_toast("Không thể chụp màn hình lúc này");
                        }
                        _ => {}
                    }
                }
                screenshot_helper::HelperResult::Disconnected => {
                    let was_busy = self.screenshot_helper_busy;
                    self.screenshot_helper_busy = false;
                    self.screenshot_helper = None;
                    if was_busy {
                        self.begin_screenshot_capture_inner(ctx, false);
                        if self.screenshot_overlay.is_some() {
                            self.show_toast(
                                "Công cụ chụp màn hình đã dừng — đã chuyển sang chế độ dự phòng",
                            );
                        } else {
                            self.show_toast("Công cụ chụp màn hình đã dừng");
                        }
                    }
                }
            }
        }
    }

    /// Capture the whole desktop now and open the selection/annotation overlay.
    pub(crate) fn begin_screenshot_capture(&mut self, ctx: &egui::Context) {
        self.begin_screenshot_capture_inner(ctx, true);
    }

    fn begin_screenshot_capture_inner(&mut self, ctx: &egui::Context, allow_helper: bool) {
        if self.screenshot_overlay.is_some()
            || self.screenshot_helper_busy
            || !self.is_logged_in
            || self.app_locked
            || self.account_switch_in_flight
        {
            return;
        }
        // A helper disconnect falls back in-process for the capture already
        // started. Keep the thread remembered then, including after a switch.
        if allow_helper {
            self.remember_screenshot_attach_thread();
        }
        if allow_helper {
            self.ensure_screenshot_helper(ctx);
            let mut helper_failed = false;
            if let Some(helper) = self.screenshot_helper.as_mut() {
                if helper.show(ctx.zoom_factor()) {
                    self.screenshot_helper_busy = true;
                    self.status_msg = "Đang mở công cụ chụp màn hình…".into();
                    return;
                }
                helper_failed = true;
            }
            if helper_failed {
                self.stop_screenshot_helper();
            }
        }
        let Some(capture) = crate::screen_capture::capture_virtual_screen() else {
            self.show_toast("Không thể chụp màn hình lúc này");
            return;
        };
        let Some(overlay) = screenshot_overlay::ScreenshotOverlay::begin(capture, ctx) else {
            self.show_toast("Không thể mở ảnh chụp màn hình");
            return;
        };
        self.screenshot_overlay = Some(overlay);
        self.prepare_main_window_for_screenshot(ctx);
        self.show_toast("Kéo chuột để chọn vùng cần chụp · Esc để huỷ");
        ctx.request_repaint();
    }

    #[cfg(target_os = "windows")]
    fn prepare_main_window_for_screenshot(&mut self, ctx: &egui::Context) {
        if self.is_parked_in_windows_tray() {
            self.restore_windows_tray(ctx);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn prepare_main_window_for_screenshot(&mut self, _ctx: &egui::Context) {}

    fn finish_screenshot_overlay(
        &mut self,
        ctx: &egui::Context,
        outcome: screenshot_overlay::OverlayOutcome,
    ) {
        match outcome {
            screenshot_overlay::OverlayOutcome::Copy { png, rgba } => {
                self.screenshot_attach_thread = None;
                if !self.is_logged_in || self.app_locked || self.account_switch_in_flight {
                    self.show_toast(
                        "Vui lòng đăng nhập và mở khoá trước khi sao chép ảnh chụp màn hình",
                    );
                    self.status_msg =
                        "Vui lòng đăng nhập và mở khoá trước khi sao chép ảnh chụp màn hình"
                            .into();
                    return;
                }
                #[cfg(target_os = "windows")]
                let owner_hwnd = self.resolve_windows_hwnd();
                #[cfg(not(target_os = "windows"))]
                let owner_hwnd = 0usize;
                if crate::screen_capture::copy_image_to_clipboard(&png, &rgba, owner_hwnd) {
                    self.show_toast("Đã sao chép ảnh chụp màn hình vào clipboard");
                } else {
                    self.show_toast("Không thể sao chép ảnh vào clipboard");
                }
            }
            screenshot_overlay::OverlayOutcome::Attach { rgba } => {
                if !self.is_logged_in || self.app_locked || self.account_switch_in_flight {
                    self.screenshot_attach_thread = None;
                    self.show_toast(
                        "Vui lòng đăng nhập và mở khoá trước khi đưa ảnh vào chat",
                    );
                    self.status_msg =
                        "Vui lòng đăng nhập và mở khoá trước khi đưa ảnh vào chat".into();
                    return;
                }
                if let Some((path, width, height, image)) = finalize_clipboard_rgba_image(rgba) {
                    let Some(origin) =
                        screenshot_attach_origin(self.screenshot_attach_thread.as_deref())
                            .map(str::to_string)
                    else {
                        self.screenshot_attach_thread = None;
                        self.show_toast("Không thể chèn ảnh chụp màn hình");
                        return;
                    };
                    self.screenshot_attach_thread = None;
                    let added =
                        self.queue_decoded_image_for(ctx, &origin, path, width, height, image);
                    if added > 0 {
                        self.show_toast("Đã thêm ảnh chụp màn hình vào ô soạn tin nhắn");
                        self.status_msg =
                            "Đã thêm ảnh chụp màn hình vào ô soạn tin nhắn".into();
                        self.focus_main_window_for_screenshot(ctx);
                    }
                } else {
                    self.show_toast("Không thể chèn ảnh chụp màn hình");
                }
            }
            screenshot_overlay::OverlayOutcome::Cancel => {
                self.screenshot_attach_thread = None;
                self.status_msg = "Đã huỷ chụp màn hình".into();
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn focus_main_window_for_screenshot(&mut self, ctx: &egui::Context) {
        if self.is_parked_in_windows_tray() {
            self.restore_windows_tray(ctx);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn focus_main_window_for_screenshot(&mut self, _ctx: &egui::Context) {}
}

/// Run the private on-demand screenshot helper when requested by the executable arguments.
pub fn run_screenshot_helper_if_requested(args: &[String]) -> anyhow::Result<bool> {
    screenshot_helper::run_if_requested(args)
}

fn settings_default_animation_speed() -> f32 {
    1.0
}

fn default_scroll_speed() -> f32 {
    2.2
}

/// Read the saved theme mode from disk without constructing the full settings.
///
/// `main` uses it to warm the OS-theme watcher before the window exists; the
/// GUI re-applies the live setting once it loads.
pub fn saved_theme_mode() -> Option<String> {
    std::fs::read_to_string("app_settings.json")
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| {
            v.get("theme_mode")
                .and_then(|mode| mode.as_str())
                .map(str::to_owned)
        })
}

/// Decide whether the dark palette should be used for a settings `theme_mode`.
///
/// `"light"` and `"dark"` force the choice. `"system"` prefers the theme egui
/// received from the windowing backend; when that backend reports no theme, the
/// OS is queried instead (see `detect_system_dark_mode`).
pub fn resolve_dark_mode(theme_mode: &str, ctx: &egui::Context) -> bool {
    resolve_dark_mode_with_os(theme_mode, ctx, detect_system_dark_mode)
}

/// [`resolve_dark_mode`] with the OS detector injected, so the "no egui theme"
/// fallback can be asserted without reading the real desktop settings.
pub fn resolve_dark_mode_with_os(
    theme_mode: &str,
    ctx: &egui::Context,
    os_dark_mode: impl FnOnce() -> Option<bool>,
) -> bool {
    match theme_mode {
        "light" => false,
        "system" => match ctx.input(|i| i.raw.system_theme) {
            Some(sys) => sys == egui::Theme::Dark,
            None => os_dark_mode().unwrap_or(true),
        },
        _ => true,
    }
}

/// Resolve the OS dark-mode preference when egui/winit supplied no
/// `system_theme`. winit never reports a theme on Linux, so the GNOME settings
/// are consulted there; other platforms keep their existing behaviour.
pub(super) fn detect_system_dark_mode() -> Option<bool> {
    #[cfg(target_os = "windows")]
    {
        detect_windows_os_dark_mode()
    }
    #[cfg(target_os = "linux")]
    {
        crate::os_theme::system_dark_mode()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_os_dark_mode() -> Option<bool> {
    /// Query HKCU\...\Personalize\AppsUseLightTheme without extra crate deps (0 = dark, 1 = light).
    type Hkey = isize;
    const HKEY_CURRENT_USER: Hkey = -0x7FFF_FFFF_isize; // 0x80000001
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: Hkey,
            lpSubKey: *const u16,
            lpValue: *const u16,
            dwFlags: u32,
            pdwType: *mut u32,
            pvData: *mut core::ffi::c_void,
            pcbData: *mut u32,
        ) -> i32;
    }
    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let val_name = to_wide("AppsUseLightTheme");
    let mut val: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: Stack pointers (`val`, `size`) and null-terminated UTF-16 buffers stay valid across synchronous Win32 API call.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            val_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut val as *mut u32).cast(),
            &mut size,
        )
    };
    if rc == 0 {
        Some(val == 0)
    } else {
        None
    }
}

pub(crate) fn enqueue_gui_db_write(
    uin: &str,
    epoch: u64,
    wipe_gen: u64,
    account_switch_in_flight: bool,
    op: worker::GuiDbWrite,
) {
    if account_switch_in_flight || !crate::account_manager::is_safe_uin(uin) {
        return;
    }
    if let Some(wtx) = WORKER_TX.get() {
        let _ = wtx.send(WorkerCmd::PersistGuiDbWrite {
            uin: uin.to_owned(),
            epoch,
            wipe_gen,
            op,
        });
    }
}

/// Advance a thread's local read-point monotonically using visible numeric IDs,
/// falling back to the last non-empty message ID when no numeric ID exists.
fn advance_thread_read_point(thread: &mut Thread) -> Option<String> {
    let before = thread.unread.last_seen_id.clone();
    thread.unread.read_visible(&thread.messages);
    if thread.unread.last_seen_id.is_none() {
        if let Some(last_id) = thread
            .messages
            .iter()
            .rev()
            .find_map(|m| (!m.id.is_empty()).then(|| m.id.clone()))
        {
            thread.unread.last_seen_id = Some(last_id);
        }
    }
    if thread.unread.last_seen_id.is_some() {
        thread.unread.last_seen_id.clone()
    } else {
        before
    }
}

/// Filter incoming unread messages added to an existing thread after `merge_thread_into`.
///
/// Ignores outgoing/system messages, messages already present before merge, older backfilled
/// messages (`ts < old_max_ts`), non-orderable IDs when a read-point exists, and anything
/// at or behind `seen` (#146).
fn collect_fresh_incoming_unread<'a>(
    messages: &'a [ChatMessage],
    seen: &str,
    old_ids: &HashSet<String>,
    old_max_ts: i64,
) -> Vec<&'a ChatMessage> {
    messages
        .iter()
        .filter(|m| {
            if m.is_outgoing
                || m.kind == crate::message_model::MessageKind::System
                || !m.unread_policy.counts_unread()
            {
                return false;
            }
            if m.id.is_empty() || old_ids.contains(&m.id) {
                return false;
            }
            if old_max_ts > 0 && m.ts < old_max_ts {
                return false;
            }
            if seen.is_empty() {
                old_max_ts > 0 && m.ts > old_max_ts
            } else {
                crate::unread::compare_ids(&m.id, seen) == Some(std::cmp::Ordering::Greater)
            }
        })
        .collect()
}

fn tray_unread_message(message: &ChatMessage, seen: &str) -> bool {
    !message.id.is_empty()
        && !message.is_outgoing
        && message.kind != crate::message_model::MessageKind::System
        && message.unread_policy.counts_unread()
        && (seen.is_empty()
            || crate::unread::compare_ids(&message.id, seen) == Some(std::cmp::Ordering::Greater))
}

/// Message alerts already requested during the current stay in the tray.
#[cfg(any(windows, test))]
#[derive(Default)]
struct TrayMessageAlerts {
    delivered: HashSet<(String, String, String)>,
}

#[cfg(any(windows, test))]
impl TrayMessageAlerts {
    fn record(
        &mut self,
        account: &str,
        thread: &str,
        messages: &[ChatMessage],
        seen: &str,
        since_ms: i64,
    ) -> bool {
        let mut should_alert = false;
        for message in messages.iter().filter(|message| {
            tray_unread_message(message, seen)
                && crate::clock::normalize_ts_ms(message.ts) >= since_ms
        }) {
            should_alert |= self.delivered.insert((
                account.to_owned(),
                thread.to_owned(),
                message.id.clone(),
            ));
        }
        should_alert
    }
}

/// Count incoming messages newer than each thread's read-point.
///
/// Threads without a read-point, and message ids that cannot be ordered against it,
/// count as read: a freshly loaded history must not light up as unread (#1445).
fn unread_counts_from_read_points(threads: &[Thread]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for thread in threads {
        let Some(seen) = thread.unread.last_seen_id.as_deref().filter(|s| !s.is_empty()) else {
            continue;
        };
        let unread = thread
            .messages
            .iter()
            .filter(|m| {
                !m.is_outgoing
                    && crate::unread::compare_ids(&m.id, seen)
                        == Some(std::cmp::Ordering::Greater)
            })
            .count();
        if unread > 0 {
            counts.insert(thread.id.clone(), unread);
        }
    }
    counts
}


pub fn tray_notification_body(mask_notifications: bool, body: &str) -> &str {
    if mask_notifications {
        "Bạn có thông báo mới"
    } else {
        body
    }
}

impl ZaloGuiApp {
    #[cfg(windows)]
    fn notify_windows_tray(&self) {
        self.notify_windows_tray_with_body("Bạn có tin nhắn mới");
    }

    /// Show a Windows tray balloon while leaving sound preference to the application chime.
    #[cfg(windows)]
    fn notify_windows_tray_with_body(&self, body: &str) {
        self.notify_windows_tray_with_count(body, self.global_unread_count());
    }

    /// Show a Windows tray balloon with optional sender title and explicit unread count.
    #[cfg(windows)]
    fn notify_windows_tray_with_banner(
        &self,
        title: Option<&str>,
        body: &str,
        unread_count: usize,
    ) {
        let Some((eff_title, eff_body)) = format_windows_tray_notification(
            self.settings.tray_bubble_mode,
            self.should_mask_notifications(),
            unread_count,
            title.map(|t| (t, body)),
            body,
        ) else {
            return;
        };
        if let Some(tray) = &self.windows_tray {
            if !tray.notify_with_title(&eff_title, &eff_body) {
                eprintln!("Windows did not accept the tray notification");
            }
        }
    }

    /// Show a Windows tray balloon with an explicit unread count for Simple mode.
    #[cfg(windows)]
    fn notify_windows_tray_with_count(&self, body: &str, unread_count: usize) {
        self.notify_windows_tray_with_banner(None, body, unread_count);
    }

    fn is_parked_in_windows_tray(&self) -> bool {
        #[cfg(windows)]
        {
            self.windows_tray.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    #[cfg(windows)]
    fn restore_windows_tray(&mut self, ctx: &egui::Context) {
        if let Some(tray) = self.windows_tray.take() {
            tray.restore_window();
            crate::os_notify::reset_windows_taskbar_badge_cache();
            if self.app_locked {
                self.app_lock_ui.focus_requested = true;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ensure_cjk_font(ctx, thread_texts(&self.threads));
        }
    }

    #[cfg(windows)]
    fn update_windows_close(&mut self, ctx: &egui::Context) {
        use windows_tray::Action;
        let action = self
            .windows_tray
            .as_ref()
            .and_then(windows_tray::Tray::take_action);
        match action {
            Some(Action::Open) if !self.allow_quit => {
                self.restore_windows_tray(ctx);
                ctx.request_repaint();
            }
            Some(Action::ExplorerRestarted)
                if !self.allow_quit
                    && !self.windows_tray.as_ref().is_some_and(windows_tray::Tray::register) =>
            {
                self.restore_windows_tray(ctx);
                ctx.request_repaint();
                self.show_toast("Không thể khôi phục biểu tượng khay hệ thống.");
            }
            _ => {}
        }
        if crate::single_instance::take_show_request()
            && !self.allow_quit
            && action != Some(Action::Quit)
        {
            if self.windows_tray.is_some() {
                self.restore_windows_tray(ctx);
            } else {
                if self.app_locked {
                    self.app_lock_ui.focus_requested = true;
                }
                let hwnd = self.resolve_windows_hwnd();
                win32_frameless::restore_and_focus_window(hwnd);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint();
        }

        let (close_requested, ctrl_q) = ctx.input(|i| {
            (
                i.viewport().close_requested(),
                // Keyboard shortcut uses fresh UI input; ignore stale logic-only state.
                !self.is_parked_in_windows_tray()
                    && i.viewport().focused.unwrap_or(false)
                    && i.modifiers.ctrl
                    && i.key_pressed(Key::Q),
            )
        });
        let quit = self.allow_quit || action == Some(Action::Quit) || ctrl_q;
        if close_requested && !self.windows_quit_ready {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if !self.windows_quit_ready && (quit || close_requested) {
            match windows_close_action(quit, self.settings.close_to_tray, self.active_call.is_some())
            {
                WindowsCloseAction::Quit => self.begin_windows_quit(ctx),
                WindowsCloseAction::Minimize => {
                    self.try_trigger_lock(ctx);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                WindowsCloseAction::Park if self.windows_tray.is_none() => {
                    let hwnd = self.resolve_windows_hwnd();
                    match windows_tray::Tray::new(ctx, hwnd) {
                        Ok(tray) => {
                            self.windows_tray = Some(tray);
                            self.incoming_popup = None;
                            self.try_trigger_lock(ctx);
                        }
                        Err(err) => {
                            crate::logger::log_error("gui::windows_tray", &err.to_string());
                            eprintln!("Could not create Windows tray icon: {err}");
                            self.show_toast("Không thể tạo biểu tượng khay hệ thống.");
                        }
                    }
                }
                WindowsCloseAction::Park => {}
            }
        }
        if self
            .windows_quit_deadline
            .is_some_and(|deadline| crate::clock::monotonic_now() >= deadline)
        {
            self.finish_windows_quit(ctx);
        }
    }

    /// Begin Windows app shutdown with best-effort call cleanup and bounded settings flush.
    #[cfg(windows)]
    fn begin_windows_quit(&mut self, ctx: &egui::Context) {
        if self.windows_quit_deadline.is_some() {
            return;
        }
        self.allow_quit = true;
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::EndCall);
        }
        self.settings.save();
        if worker::flush_app_settings() {
            let timeout = Duration::from_secs(2);
            self.windows_quit_deadline = Some(crate::clock::monotonic_now() + timeout);
            ctx.request_repaint_after(timeout);
        } else {
            self.finish_windows_quit(ctx);
        }
    }

    #[cfg(windows)]
    fn finish_windows_quit(&mut self, ctx: &egui::Context) {
        self.windows_quit_deadline = None;
        self.windows_quit_ready = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }

    /// Closing the window hides it to the tray (or macOS Dock) instead of quitting when enabled.
    fn hides_to_tray(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            // winit cannot hide a window on Wayland (set_visible is a no-op), so X must quit there.
            self.settings.close_to_tray
                && self.tray.is_some()
                && tray::host_online()
                && std::env::var_os("WAYLAND_DISPLAY").is_none()
        }
        #[cfg(windows)]
        {
            self.settings.close_to_tray && self.active_call.is_none()
        }
        #[cfg(target_os = "macos")]
        {
            self.settings.close_to_tray
        }
        #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
        {
            false
        }
    }

    /// A pending "Thoát" from the tray menu.
    #[cfg(not(windows))]
    fn take_tray_quit_request(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            tray::take_quit_request()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
}


/// Disable EGL swap-wait on Linux Wayland so occluded or closing surfaces do not stall shutdown.
pub fn native_vsync_enabled(is_linux: bool, has_wayland_display: bool) -> bool {
    !is_linux || !has_wayland_display
}

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
pub enum WindowsCloseAction {
    Quit,
    Minimize,
    Park,
}

#[cfg(any(windows, test))]
pub fn windows_close_action(quit: bool, close_to_tray: bool, active_call: bool) -> WindowsCloseAction {
    if quit || !close_to_tray {
        WindowsCloseAction::Quit
    } else if active_call {
        WindowsCloseAction::Minimize
    } else {
        WindowsCloseAction::Park
    }
}

#[cfg(test)]
#[path = "../tests/support/gui_video_mailbox.rs"]
mod video_mailbox_tests;

#[cfg(test)]
mod tray_bubble_tests {
    use super::*;

    #[test]
    fn tray_bubble_mode_serde_roundtrip() {
        for (mode, expected) in [
            (TrayBubbleMode::Full, "\"full\""),
            (TrayBubbleMode::Simple, "\"simple\""),
            (TrayBubbleMode::Off, "\"off\""),
        ] {
            let json = serde_json::to_string(&mode).unwrap();
            assert_eq!(json, expected);
            let parsed: TrayBubbleMode = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, mode);
        }
    }

    #[test]
    fn simple_tray_notification_formats_unread_count() {
        assert_eq!(format_simple_tray_notification(0), "Có 1 tin nhắn mới");
        assert_eq!(format_simple_tray_notification(1), "Có 1 tin nhắn mới");
        assert_eq!(format_simple_tray_notification(5), "Có 5 tin nhắn mới");
    }

    #[test]
    fn app_settings_tray_defaults_and_roundtrip() {
        let legacy: AppSettings = serde_json::from_str("{}").unwrap();
        assert!(legacy.close_to_tray);
        assert!(legacy.screenshot_hotkey_enabled);
        assert_eq!(legacy.tray_bubble_mode, TrayBubbleMode::Full);

        let custom = AppSettings {
            close_to_tray: false,
            tray_bubble_mode: TrayBubbleMode::Simple,
            ..AppSettings::default()
        };
        let raw = serde_json::to_string(&custom).unwrap();
        let parsed: AppSettings = serde_json::from_str(&raw).unwrap();
        assert!(!parsed.close_to_tray);
        assert_eq!(parsed.tray_bubble_mode, TrayBubbleMode::Simple);
    }

    #[test]
    fn push_thread_chat_notification_respects_tray_bubble_mode() {
        let thread = Thread {
            id: "thread-1".into(),
            name: "Alice".into(),
            ..Default::default()
        };
        let textures = HashMap::new();
        let mut loading = HashSet::new();
        let failed = HashMap::new();

        // Off mode suppresses popup and banner.
        let mut popup = None;
        let mut banners = Vec::new();
        push_thread_chat_notification(
            &thread,
            "Alice",
            "Secret text",
            3,
            false,
            TrayBubbleMode::Off,
            &textures,
            &mut loading,
            &failed,
            &mut popup,
            &mut banners,
        );
        assert!(popup.is_none());
        assert!(banners.is_empty());

        // Simple mode hides sender/content and reports only the count.
        let mut popup = None;
        let mut banners = Vec::new();
        push_thread_chat_notification(
            &thread,
            "Alice",
            "Secret text",
            3,
            false,
            TrayBubbleMode::Simple,
            &textures,
            &mut loading,
            &failed,
            &mut popup,
            &mut banners,
        );
        let p = popup.expect("simple mode should populate popup");
        assert_eq!(p.sender_name, "ctdozlite");
        assert_eq!(p.preview_text, "Có 3 tin nhắn mới");
        assert_eq!(
            banners,
            vec![("ctdozlite".to_string(), "Có 3 tin nhắn mới".to_string(), None)]
        );

        // Full mode preserves sender and preview text.
        let mut popup = None;
        let mut banners = Vec::new();
        push_thread_chat_notification(
            &thread,
            "Alice",
            "Xin chào",
            2,
            false,
            TrayBubbleMode::Full,
            &textures,
            &mut loading,
            &failed,
            &mut popup,
            &mut banners,
        );
        let p = popup.expect("full mode should populate popup");
        assert_eq!(p.sender_name, "Alice");
        assert!(p.preview_text.contains("Xin chào"));
        assert_eq!(banners.len(), 1);
    }
}
