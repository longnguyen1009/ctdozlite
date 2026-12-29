//! Native Windows notification-area icon and message callbacks on the GUI thread.

use std::{cell::Cell, io, mem::size_of, ptr::null_mut, rc::Rc};

use eframe::egui;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            CreateRectRgn, DeleteObject, RedrawWindow, SetWindowRgn, RDW_INTERNALPAINT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const TRAY_MESSAGE: u32 = WM_APP + 1;
const KEY_SELECT: u32 = NIN_SELECT | 1;
const OPEN_COMMAND: u32 = 1;
const QUIT_COMMAND: u32 = 2;
const CLASS: windows_sys::core::PCWSTR = w!("ctdozlite.NotificationArea");
/// `DWMWA_CLOAK`: hides a window from the compositor while it stays visible to Win32.
const DWMWA_CLOAK: u32 = 13;

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const u32,
        cb_attribute: u32,
    ) -> i32;
}

/// Cloak or uncloak `hwnd`. The parked window keeps a DWM frame and shadow that an empty
/// region does not remove, which Windows 11 draws as an empty box at the screen corner.
fn set_cloaked(hwnd: HWND, cloaked: bool) {
    let value = u32::from(cloaked);
    // SAFETY: hwnd is owned by the app; `value` outlives the call and is 4 bytes.
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &value, size_of::<u32>() as u32);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
/// A user action or lifecycle event from the Windows shell.
pub(super) enum Action {
    Open,
    Quit,
    ExplorerRestarted,
}

struct Callbacks {
    ctx: egui::Context,
    main_window: HWND,
    taskbar_created: u32,
    action: Cell<Option<Action>>,
}

/// Owns the icon and the hidden window that receives its callbacks.
pub(super) struct Tray {
    hwnd: HWND,
    icon: HICON,
    /// Owned icon carrying the unread badge; null while the static `icon` is shown.
    badge_icon: HICON,
    /// Unread count the shell last accepted; it always matches the icon being shown, so a
    /// failed update leaves it unchanged and is retried on the next pass.
    shown_unread: usize,
    callbacks: Rc<Callbacks>,
    parked_window: ParkedWindow,
    parked_since_ms: i64,
    message_alerts: super::TrayMessageAlerts,
}

/// The main window stays iconic for repaint events, with an empty region to hide its minimized bar.
struct ParkedWindow {
    hwnd: HWND,
    style: isize,
    placement: WINDOWPLACEMENT,
}

impl ParkedWindow {
    fn capture(hwnd: HWND) -> io::Result<Self> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: The app owns hwnd, and placement is writable for the duration of the call.
        unsafe {
            if GetWindowPlacement(hwnd, &mut placement) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                hwnd,
                style: GetWindowLongPtrW(hwnd, GWL_EXSTYLE),
                placement,
            })
        }
    }

    fn park(&self) -> io::Result<()> {
        let tray_style = (self.style | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
        // SAFETY: The GUI thread owns the window and any region Win32 has not taken.
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, tray_style);
            let applied = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            if (applied & WS_EX_TOOLWINDOW as isize) == 0
                || (applied & WS_EX_APPWINDOW as isize) != 0
            {
                self.restore();
                return Err(io::Error::other(
                    "Windows did not apply the tray window style",
                ));
            }
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_null() {
                self.restore();
                return Err(io::Error::other(
                    "Windows could not create an empty window region",
                ));
            }
            if SetWindowRgn(self.hwnd, region, 0) == 0 {
                DeleteObject(region);
                self.restore();
                return Err(io::Error::other(
                    "Windows could not hide the minimized window",
                ));
            }
            ShowWindow(self.hwnd, SW_SHOWMINNOACTIVE);
            if IsIconic(self.hwnd) == 0 || IsWindowVisible(self.hwnd) == 0 {
                self.restore();
                return Err(io::Error::other("Windows did not minimize the tray window"));
            }
            set_cloaked(self.hwnd, true);
        }
        Ok(())
    }

    fn restore(&self) {
        let mut placement = self.placement;
        if placement.showCmd == SW_SHOWMINIMIZED as u32 {
            placement.showCmd = if placement.flags & WPF_RESTORETOMAXIMIZED != 0 {
                SW_SHOWMAXIMIZED as u32
            } else {
                SW_SHOWNORMAL as u32
            };
        }
        // SAFETY: The app still owns hwnd and placement was read from this window.
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            set_cloaked(self.hwnd, false);
            SetWindowRgn(self.hwnd, null_mut(), 0);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, self.style);
            if SetWindowPlacement(self.hwnd, &placement) == 0 {
                ShowWindow(self.hwnd, SW_RESTORE);
            }
        }
    }
}

impl Tray {
    /// Install the icon before the caller hides its main window.
    ///
    /// # Errors
    /// Returns an error if the callback window or shell icon cannot be created.
    pub(super) fn new(ctx: &egui::Context, hwnd: usize) -> io::Result<Self> {
        let parked_window = ParkedWindow::capture(hwnd as HWND)?;
        // SAFETY: The GUI thread owns the class and keeps callbacks alive until DestroyWindow.
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let loaded_icon = LoadIconW(instance, 1_usize as windows_sys::core::PCWSTR);
            let icon = if loaded_icon.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                loaded_icon
            };
            let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
            if icon.is_null() || taskbar_created == 0 {
                return Err(io::Error::last_os_error());
            }
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(io::Error::last_os_error());
            }
            let callbacks = Rc::new(Callbacks {
                ctx: ctx.clone(),
                main_window: parked_window.hwnd,
                taskbar_created,
                action: Cell::new(None),
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("ctdozlite"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                Rc::as_ptr(&callbacks).cast(),
            );
            if hwnd.is_null() {
                let error = io::Error::last_os_error();
                UnregisterClassW(CLASS, instance);
                return Err(error);
            }
            let tray = Self {
                hwnd,
                icon,
                badge_icon: null_mut(),
                shown_unread: 0,
                callbacks,
                parked_window,
                parked_since_ms: crate::clock::normalize_ts_ms(crate::login::unix_now()),
                message_alerts: Default::default(),
            };
            if tray.register() {
                tray.parked_window.park()?;
                Ok(tray)
            } else {
                Err(io::Error::other(format!(
                    "Windows did not register the tray icon: {}",
                    io::Error::last_os_error()
                )))
            }
        }
    }

    /// Return the main window to its normal taskbar style and placement.
    pub(super) fn restore_window(self) {
        self.parked_window.restore();
    }

    /// Record eligible live delivery separately from the unread and message stores.
    pub(super) fn record_message_alerts(
        &mut self,
        account: &str,
        thread: &str,
        messages: &[super::ChatMessage],
        seen: &str,
    ) -> bool {
        self.message_alerts
            .record(account, thread, messages, seen, self.parked_since_ms)
    }

    /// Reinstall the icon after Explorer has discarded its notification area.
    pub(super) fn register(&self) -> bool {
        let mut add_data = icon_data(self.hwnd);
        add_data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        add_data.hIcon = if self.badge_icon.is_null() {
            self.icon
        } else {
            self.badge_icon
        };
        add_data.uCallbackMessage = TRAY_MESSAGE;
        let tip = tooltip(self.shown_unread);
        add_data.szTip = wide_text(&tip);
        // SAFETY: The callback window is live, and structs are initialized for Shell_NotifyIconW.
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &add_data) == 0 {
                return false;
            }
            let mut ver_data = icon_data(self.hwnd);
            ver_data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            if Shell_NotifyIconW(NIM_SETVERSION, &ver_data) == 0 {
                return false;
            }
            let mut tip_data = icon_data(self.hwnd);
            tip_data.uFlags = NIF_TIP | NIF_SHOWTIP;
            tip_data.szTip = wide_text(&tip);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &tip_data);
            true
        }
    }

    /// Show the unread count on the notification-area icon and its tooltip.
    pub(super) fn set_unread(&mut self, count: usize) {
        if self.shown_unread == count {
            return;
        }
        let badge_icon = create_badge_icon(count);
        if count > 0 && badge_icon.is_null() {
            return;
        }
        let mut data = icon_data(self.hwnd);
        data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.hIcon = if badge_icon.is_null() {
            self.icon
        } else {
            badge_icon
        };
        data.szTip = wide_text(&tooltip(count));
        // SAFETY: data is initialized, and only an icon the shell no longer shows is destroyed.
        unsafe {
            if Shell_NotifyIconW(NIM_MODIFY, &data) != 0 {
                let old = std::mem::replace(&mut self.badge_icon, badge_icon);
                if !old.is_null() {
                    DestroyIcon(old);
                }
                self.shown_unread = count;
            } else if !badge_icon.is_null() {
                DestroyIcon(badge_icon);
            }
        }
    }

    /// Take the action queued by the shell callback.
    pub(super) fn take_action(&self) -> Option<Action> {
        self.callbacks.action.take()
    }

    /// Ask Windows to show a message alert under the tray icon with explicit title and body.
    pub(super) fn notify_with_title(&self, title: &str, body: &str) -> bool {
        let mut data = icon_data(self.hwnd);
        data.uFlags = NIF_INFO;
        let effective_title = if title.trim().is_empty() {
            "ctdozlite"
        } else {
            title
        };
        data.szInfoTitle = wide_text(effective_title);
        data.szInfo = wide_text(body);
        data.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME | NIIF_NOSOUND;
        // SAFETY: The window still owns this icon and data lives through the call.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) != 0 }
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: The GUI thread still owns the window, class, and callbacks.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &icon_data(self.hwnd));
            if !self.badge_icon.is_null() {
                DestroyIcon(self.badge_icon);
            }
            DestroyWindow(self.hwnd);
            UnregisterClassW(CLASS, GetModuleHandleW(std::ptr::null()));
        }
    }
}

fn tooltip(unread_count: usize) -> String {
    if unread_count == 0 {
        "ctdozlite".to_string()
    } else {
        format!("ctdozlite - {unread_count} tin nhắn chưa đọc")
    }
}

/// Build the badged icon at the small-icon size; null when there is nothing to badge or on failure.
fn create_badge_icon(unread_count: usize) -> HICON {
    // SAFETY: GetSystemMetrics only reads a system value.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let Some(icon) = super::render_tray_icon_with_badge(size as u32, unread_count) else {
        return null_mut();
    };
    // Icons take straight alpha: Windows premultiplies while drawing.
    let mut bgra = icon.rgba;
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    // SAFETY: bgra holds exactly size * size 32-bit pixels.
    unsafe { crate::os_notify::create_hicon_from_bgra(&bgra, size) }
}

fn wide_text<const N: usize>(value: &str) -> [u16; N] {
    let mut text = [0; N];
    for (out, unit) in text.iter_mut().take(N - 1).zip(value.encode_utf16()) {
        *out = unit;
    }
    text
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: WM_NCCREATE provides the Rc pointer, which is cleared before its owner drops.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        if message == WM_NCDESTROY {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        }
        let callbacks = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Callbacks;
        if let Some(callbacks) = callbacks.as_ref() {
            let action = if message == callbacks.taskbar_created {
                Some(Action::ExplorerRestarted)
            } else if message == TRAY_MESSAGE {
                let event = (lparam as u32) & 0xffff;
                match event {
                    WM_LBUTTONUP | NIN_SELECT | KEY_SELECT | NIN_BALLOONUSERCLICK => {
                        Some(Action::Open)
                    }
                    WM_CONTEXTMENU => {
                        let ptr = callbacks as *const Callbacks;
                        Rc::increment_strong_count(ptr);
                        let callbacks = Rc::from_raw(ptr);
                        if let Some(action) = tray_menu(hwnd, wparam) {
                            queue_action(&callbacks, action);
                        }
                        return 0;
                    }
                    _ => None,
                }
            } else {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            };
            if let Some(action) = action {
                queue_action(callbacks, action);
            }
            return 0;
        }
        DefWindowProcW(hwnd, message, wparam, lparam)
    }
}

fn queue_action(callbacks: &Callbacks, action: Action) {
    let queued = callbacks.action.get();
    if queued != Some(Action::Quit) && (action != Action::ExplorerRestarted || queued.is_none()) {
        callbacks.action.set(Some(action));
        // SAFETY: The GUI thread owns the main window, and the redraw only queues a paint.
        unsafe {
            let _ = RedrawWindow(
                callbacks.main_window,
                std::ptr::null(),
                null_mut(),
                RDW_INTERNALPAINT,
            );
        }
        callbacks.ctx.request_repaint();
    }
}

fn tray_menu(hwnd: HWND, anchor: WPARAM) -> Option<Action> {
    let x = (anchor as u16 as i16) as i32;
    let y = ((anchor >> 16) as u16 as i16) as i32;
    // SAFETY: hwnd is the live callback window and the popup is local to this call.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        let result = if AppendMenuW(menu, MF_STRING, OPEN_COMMAND as usize, w!("Mở ctdozlite")) != 0
            && AppendMenuW(
                menu,
                MF_STRING,
                QUIT_COMMAND as usize,
                w!("Thoát hoàn toàn"),
            ) != 0
        {
            SetForegroundWindow(hwnd);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                x,
                y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            match selected as u32 {
                OPEN_COMMAND => Some(Action::Open),
                QUIT_COMMAND => Some(Action::Quit),
                _ => {
                    Shell_NotifyIconW(NIM_SETFOCUS, &icon_data(hwnd));
                    None
                }
            }
        } else {
            None
        };
        DestroyMenu(menu);
        result
    }
}
