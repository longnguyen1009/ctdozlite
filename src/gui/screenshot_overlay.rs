//! Global screenshot hotkey and the full-screen selection/annotation overlay.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Key, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextureOptions, Vec2, ViewportBuilder, ViewportId,
};

use crate::screen_capture::{self, arrow_head_points, Annotation, RectPx, ScreenImage};

#[cfg(target_os = "windows")]
const OVERLAY_HOTKEY_ID: i32 = 0x4354_5343;
const OVERLAY_VIEWPORT: &str = "ctdozlite_screenshot_overlay";
const RED: Color32 = Color32::from_rgb(220, 38, 38);
const TOOLBAR_BG: Color32 = Color32::from_rgb(24, 24, 28);
const TOOLBAR_BORDER: Color32 = Color32::from_rgb(75, 75, 85);
const MAX_UNDO_STATES: usize = 64;

static HOTKEY_PRESSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "windows")]
static HOTKEY_THREAD_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Desired registration state as last requested by the UI (setting + login/lock gating).
#[cfg(target_os = "windows")]
static HOTKEY_DESIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Registration state the hotkey thread has acknowledged handling, so a lost
/// post is retried on the next UI sync instead of being dropped forever.
#[cfg(target_os = "windows")]
static HOTKEY_ACKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set by the hotkey thread when `RegisterHotKey` fails; consumed by the UI
/// to toast once per failure episode.
#[cfg(target_os = "windows")]
static HOTKEY_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_os = "windows")]
static HOTKEY_LAST_TRY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(target_os = "windows")]
const HOTKEY_RETRY_INTERVAL_MS: u64 = 2000;

#[cfg(target_os = "windows")]
const WM_HOTKEY_REGISTER: u32 = 0x8001;
#[cfg(target_os = "windows")]
const WM_HOTKEY_UNREGISTER: u32 = 0x8002;
#[cfg(target_os = "windows")]
const WM_QUIT: u32 = 0x0012;

#[cfg(target_os = "windows")]
#[link(name = "user32")]
extern "system" {
    fn PostThreadMessageW(thread_id: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
}

/// Install the hotkey listener thread once on Windows. The thread starts with
/// the hotkey unregistered; `set_global_hotkey_enabled` registers it only
/// while the user is logged in, unlocked, and the setting is on, so
/// `Ctrl+Alt+S` is never swallowed in other apps while logged out or locked.
pub(super) fn install_global_hotkey(ctx: egui::Context) {
    #[cfg(target_os = "windows")]
    {
        static INSTALLED: std::sync::Once = std::sync::Once::new();
        INSTALLED.call_once(move || {
            let spawn = std::thread::Builder::new()
                .name("ctdozlite-screenshot-hotkey".into())
                .spawn(move || win_hotkey_loop(ctx));
            if let Err(err) = spawn {
                crate::logger::log_error("gui::screenshot_hotkey", &err.to_string());
            }
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = ctx;
    }
}

#[cfg(target_os = "windows")]
fn hotkey_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Ask the hotkey thread to register/unregister `Ctrl+Alt+S`. Safe to call
/// every frame: it only posts when desired and acknowledged states differ,
/// and register retries are throttled to `HOTKEY_RETRY_INTERVAL_MS`.
pub(super) fn set_global_hotkey_enabled(enabled: bool) {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering::SeqCst;

        HOTKEY_DESIRED.store(enabled, SeqCst);
        if HOTKEY_DESIRED.load(SeqCst) == HOTKEY_ACKED.load(SeqCst) {
            return;
        }
        let thread_id = HOTKEY_THREAD_ID.load(SeqCst);
        if thread_id == 0 {
            return;
        }
        if enabled {
            let now = hotkey_now_ms();
            let last = HOTKEY_LAST_TRY_MS.load(SeqCst);
            if last != 0 && now.saturating_sub(last) < HOTKEY_RETRY_INTERVAL_MS {
                return;
            }
            HOTKEY_LAST_TRY_MS.store(now, SeqCst);
        }
        let msg = if enabled {
            WM_HOTKEY_REGISTER
        } else {
            WM_HOTKEY_UNREGISTER
        };
        unsafe {
            let _ = PostThreadMessageW(thread_id, msg, 0, 0);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
    }
}

/// Ask the hotkey thread to unregister and exit (called from `on_exit`).
pub(super) fn shutdown_global_hotkey() {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering::SeqCst;

        let thread_id = HOTKEY_THREAD_ID.load(SeqCst);
        if thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
            }
        }
    }
}

/// Consume a pending global-hotkey press.
pub(super) fn take_hotkey_pressed() -> bool {
    HOTKEY_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst)
}

/// Consume a pending `RegisterHotKey` failure report.
pub(super) fn take_hotkey_failed() -> bool {
    #[cfg(target_os = "windows")]
    {
        HOTKEY_FAILED.swap(false, std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Whether the hotkey thread currently holds a live registration.
pub(super) fn hotkey_registered() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering::SeqCst;

        HOTKEY_DESIRED.load(SeqCst) && HOTKEY_ACKED.load(SeqCst)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
fn win_hotkey_loop(ctx: egui::Context) {
    use std::sync::atomic::Ordering::SeqCst;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_NOREPEAT: u32 = 0x4000;
    const VK_S: u32 = 0x53;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hwnd: *mut std::ffi::c_void, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: *mut std::ffi::c_void, id: i32) -> i32;
    }

    // SAFETY: registration is owned by this thread's queue and removed on unregister/quit.
    unsafe {
        HOTKEY_THREAD_ID.store(GetCurrentThreadId(), SeqCst);
        let mut registered = false;
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if result <= 0 {
                break;
            }
            match msg.message {
                WM_HOTKEY_REGISTER => {
                    if !registered {
                        if RegisterHotKey(
                            std::ptr::null_mut(),
                            OVERLAY_HOTKEY_ID,
                            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                            VK_S,
                        ) != 0
                        {
                            registered = true;
                            HOTKEY_ACKED.store(true, SeqCst);
                        } else {
                            let err = std::io::Error::last_os_error();
                            crate::logger::log_error(
                                "gui::screenshot_hotkey",
                                &format!("RegisterHotKey Ctrl+Alt+S failed: {err}"),
                            );
                            HOTKEY_FAILED.store(true, SeqCst);
                            HOTKEY_ACKED.store(false, SeqCst);
                            ctx.request_repaint();
                        }
                    } else {
                        HOTKEY_ACKED.store(true, SeqCst);
                    }
                }
                WM_HOTKEY_UNREGISTER => {
                    if registered {
                        let _ = UnregisterHotKey(std::ptr::null_mut(), OVERLAY_HOTKEY_ID);
                        registered = false;
                    }
                    HOTKEY_ACKED.store(false, SeqCst);
                }
                WM_HOTKEY if registered && msg.wParam == OVERLAY_HOTKEY_ID as usize => {
                    HOTKEY_PRESSED.store(true, SeqCst);
                    ctx.request_repaint();
                }
                _ => {}
            }
        }
        if registered {
            let _ = UnregisterHotKey(std::ptr::null_mut(), OVERLAY_HOTKEY_ID);
        }
        HOTKEY_THREAD_ID.store(0, SeqCst);
        HOTKEY_ACKED.store(false, SeqCst);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Selecting,
    Editing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    RedBox,
    Arrow,
    Text,
}

/// Result of finishing the overlay.
pub(super) enum OverlayOutcome {
    Copy {
        png: Vec<u8>,
        rgba: image::RgbaImage,
    },
    Attach {
        rgba: image::RgbaImage,
    },
    Cancel,
}

/// Full-screen frozen screenshot with region selection and annotations.
pub(super) struct ScreenshotOverlay {
    capture: ScreenImage,
    texture: egui::TextureHandle,
    stage: Stage,
    crop: Option<RectPx>,
    selection_start: Option<(f32, f32)>,
    selection_current: Option<(f32, f32)>,
    tool: Tool,
    annotations: Vec<Annotation>,
    undo_stack: Vec<Vec<Annotation>>,
    box_start: Option<(f32, f32)>,
    box_current: Option<(f32, f32)>,
    arrow_start: Option<(f32, f32)>,
    arrow_current: Option<(f32, f32)>,
    text_anchor: Option<(f32, f32)>,
    text_input: String,
    text_focus: bool,
    text_edit_before: Option<Vec<Annotation>>,
    text_editor_rect: Option<Rect>,
    hover_text: Option<usize>,
    drag_text: Option<usize>,
    drag_offset: (f32, f32),
    drag_start_pointer: Option<(f32, f32)>,
    drag_moved: bool,
    drag_text_before: Option<Vec<Annotation>>,
    toolbar_rect: Option<Rect>,
    applied_native_scale: Option<f32>,
}

impl ScreenshotOverlay {
    /// Upload the frozen desktop capture as a texture for the overlay viewport.
    pub(super) fn begin(capture: ScreenImage, ctx: &egui::Context) -> Option<Self> {
        let expected = (capture.width as usize)
            .checked_mul(capture.height as usize)?
            .checked_mul(4)?;
        if capture.width == 0 || capture.height == 0 || capture.rgba.len() != expected {
            return None;
        }
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [capture.width as usize, capture.height as usize],
            &capture.rgba,
        );
        let texture = ctx.load_texture(OVERLAY_VIEWPORT, color, TextureOptions::LINEAR);
        Some(Self {
            capture,
            texture,
            stage: Stage::Selecting,
            crop: None,
            selection_start: None,
            selection_current: None,
            tool: Tool::RedBox,
            annotations: Vec::new(),
            undo_stack: Vec::new(),
            box_start: None,
            box_current: None,
            arrow_start: None,
            arrow_current: None,
            text_anchor: None,
            text_input: String::new(),
            text_focus: false,
            text_edit_before: None,
            text_editor_rect: None,
            hover_text: None,
            drag_text: None,
            drag_offset: (0.0, 0.0),
            drag_start_pointer: None,
            drag_moved: false,
            drag_text_before: None,
            toolbar_rect: None,
            applied_native_scale: None,
        })
    }

    /// Render the overlay viewport; returns an outcome once the user finishes or cancels.
    /// The first frame anchors on the monitor at the capture origin; later
    /// frames use the viewport window's own reported scale, which is what
    /// egui-winit uses to convert logical points to physical pixels.
    pub(super) fn show(&mut self, ctx: &egui::Context) -> Option<OverlayOutcome> {
        let mut outcome: Option<OverlayOutcome> = None;
        let viewport_id = ViewportId::from_hash_of(OVERLAY_VIEWPORT);
        let native_scale = self
            .applied_native_scale
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or_else(|| {
                screen_capture::monitor_scale_at(self.capture.left, self.capture.top)
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .unwrap_or_else(|| {
                        ctx.native_pixels_per_point()
                            .filter(|value| value.is_finite() && *value > 0.0)
                            .unwrap_or(1.0)
                    })
            });
        let zoom = ctx.zoom_factor();
        let scale = if zoom.is_finite() && zoom > 0.0 {
            native_scale * zoom
        } else {
            native_scale
        };
        let builder = ViewportBuilder::default()
            .with_title("ctdozlite — Chụp màn hình")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(true)
            .with_position([
                self.capture.left as f32 / scale,
                self.capture.top as f32 / scale,
            ])
            .with_inner_size([
                self.capture.width as f32 / scale,
                self.capture.height as f32 / scale,
            ]);

        ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
            let panel = egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::BLACK));
            panel.show(vp_ctx, |ui| {
                if let Some(native) = ui
                    .ctx()
                    .native_pixels_per_point()
                    .filter(|value| value.is_finite() && *value > 0.0)
                {
                    self.applied_native_scale = Some(native);
                }
                outcome = self.render_contents(ui);
            });
        });
        outcome
    }

    /// Handle input and paint the overlay inside the current viewport.
    pub(super) fn render_contents(&mut self, ui: &mut egui::Ui) -> Option<OverlayOutcome> {
        let vp_ctx = ui.ctx();
        vp_ctx.request_repaint();
        if vp_ctx.input(|i| i.viewport().close_requested())
            || vp_ctx.input(|i| i.key_pressed(Key::Escape))
        {
            return Some(OverlayOutcome::Cancel);
        }
        let undo = vp_ctx.input(|i| {
            (i.modifiers.command || i.modifiers.ctrl)
                && !i.modifiers.shift
                && i.key_pressed(Key::Z)
        });
        if undo && self.text_anchor.is_none() && self.drag_text.is_none() {
            self.undo_last_change();
        }
        let mut outcome: Option<OverlayOutcome> = None;
        {
                let full = ui.max_rect();
                let texture_id = self.texture.id();
                ui.painter().image(
                    texture_id,
                    full,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let image_size = (self.capture.width as f32, self.capture.height as f32);
                let to_image = |point: Pos2| -> (f32, f32) {
                    (
                        ((point.x - full.left()) / full.width().max(1.0)) * image_size.0,
                        ((point.y - full.top()) / full.height().max(1.0)) * image_size.1,
                    )
                };
                let to_screen = |x: f32, y: f32| -> Pos2 {
                    Pos2::new(
                        full.left() + (x / image_size.0) * full.width(),
                        full.top() + (y / image_size.1) * full.height(),
                    )
                };
                let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                let primary_down = ui.ctx().input(|i| i.pointer.primary_down());
                let primary_pressed = ui.ctx().input(|i| i.pointer.primary_pressed());
                let primary_released = ui.ctx().input(|i| i.pointer.primary_released());
                let over_toolbar =
                    pointer.is_some_and(|p| self.toolbar_rect.is_some_and(|rect| rect.contains(p)));
                let over_editor = pointer
                    .is_some_and(|p| self.text_editor_rect.is_some_and(|rect| rect.contains(p)));
                let over_ui = over_toolbar || over_editor;
                let pointer_image = pointer.filter(|_| !over_ui).map(to_image);

                let canvas = ui.interact(
                    full,
                    Id::unique("ctdozlite_screenshot_canvas"),
                    Sense::click_and_drag(),
                );

                if self.stage == Stage::Editing {
                    if let Some(index) = self.drag_text {
                        if let Some((px, py)) = pointer_image {
                            if let Some((sx, sy)) = self.drag_start_pointer {
                                let moved = ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
                                if moved >= 4.0 {
                                    self.drag_moved = true;
                                }
                            }
                            if (primary_down || primary_released) && self.drag_moved {
                                self.move_text_annotation(
                                    index,
                                    px - self.drag_offset.0,
                                    py - self.drag_offset.1,
                                );
                            }
                        }
                        if primary_released {
                            let clicked_without_drag = !self.drag_moved;
                            let moved = self.drag_moved;
                            self.drag_text = None;
                            self.drag_start_pointer = None;
                            self.drag_moved = false;
                            if let Some(before) = self.drag_text_before.take() {
                                if moved && self.annotations != before {
                                    self.push_undo_snapshot(before);
                                }
                            }
                            if clicked_without_drag {
                                if let Some((text, tx, ty)) = self.take_text_for_edit(index) {
                                    self.text_anchor = Some((tx, ty));
                                    self.text_input = text;
                                    self.text_focus = true;
                                }
                            }
                        }
                    } else if primary_pressed && pointer_image.is_some() {
                        self.commit_text_annotation();
                        if let Some((px, py)) = pointer_image {
                            if let Some(index) = self.hit_test_text(px, py) {
                                let (tx, ty) = self.text_origin(index).unwrap_or((px, py));
                                self.drag_text = Some(index);
                                self.drag_offset = (px - tx, py - ty);
                                self.drag_start_pointer = Some((px, py));
                                self.drag_moved = false;
                                self.drag_text_before = Some(self.annotations.clone());
                            }
                        }
                    }
                }

                if self.drag_text.is_none() {
                    match self.stage {
                        Stage::Selecting => {
                            if let Some((px, py)) = pointer_image {
                                if primary_pressed {
                                    self.selection_start = Some((px, py));
                                    self.selection_current = Some((px, py));
                                } else if primary_down && self.selection_start.is_some() {
                                    self.selection_current = Some((px, py));
                                }
                            }
                            if primary_released {
                                if let (Some(start), Some(end)) = (
                                    self.selection_start,
                                    self.selection_current.or(pointer_image),
                                ) {
                                    if let Some(rect) =
                                        RectPx::from_drag(start, end).and_then(|rect| {
                                            rect.clamped(self.capture.width, self.capture.height)
                                        })
                                    {
                                        self.crop = Some(rect);
                                        self.stage = Stage::Editing;
                                        self.tool = Tool::RedBox;
                                        self.box_start = None;
                                        self.box_current = None;
                                    }
                                }
                                self.selection_start = None;
                                self.selection_current = None;
                            }
                        }
                        Stage::Editing => match self.tool {
                            Tool::RedBox => {
                                if let Some((px, py)) = pointer_image {
                                    if primary_pressed
                                        && self.crop.is_some_and(|c| c.contains(px, py))
                                    {
                                        self.box_start = Some((px, py));
                                        self.box_current = Some((px, py));
                                    } else if primary_down && self.box_start.is_some() {
                                        self.box_current = Some((px, py));
                                    }
                                }
                                if primary_released {
                                    if let (Some(start), Some(end)) =
                                        (self.box_start, self.box_current.or(pointer_image))
                                    {
                                        if let Some(rect) = RectPx::from_drag(start, end)
                                            .filter(|rect| rect.w >= 4.0 && rect.h >= 4.0)
                                        {
                                            if self.crop.is_some_and(|crop| {
                                                crop.contains(rect.x, rect.y)
                                                    && crop.contains(rect.right(), rect.bottom())
                                            }) {
                                                self.record_undo_snapshot();
                                                self.annotations.push(Annotation::Box { rect });
                                            }
                                        }
                                    }
                                    self.box_start = None;
                                    self.box_current = None;
                                }
                            }
                            Tool::Arrow => {
                                if let Some((px, py)) = pointer_image {
                                    if primary_pressed
                                        && self.crop.is_some_and(|c| c.contains(px, py))
                                    {
                                        self.arrow_start = Some((px, py));
                                        self.arrow_current = Some((px, py));
                                    } else if primary_down && self.arrow_start.is_some() {
                                        self.arrow_current = Some((px, py));
                                    }
                                }
                                if primary_released {
                                    if let (Some(start), Some(end)) =
                                        (self.arrow_start, self.arrow_current.or(pointer_image))
                                    {
                                        let length = ((end.0 - start.0).powi(2)
                                            + (end.1 - start.1).powi(2))
                                        .sqrt();
                                        if length >= 4.0 {
                                            self.record_undo_snapshot();
                                            self.annotations.push(Annotation::Arrow {
                                                x1: start.0,
                                                y1: start.1,
                                                x2: end.0,
                                                y2: end.1,
                                            });
                                        }
                                    }
                                    self.arrow_start = None;
                                    self.arrow_current = None;
                                }
                            }
                            Tool::Text => {
                                if let Some((px, py)) = pointer_image {
                                    if primary_pressed
                                        && self.crop.is_some_and(|c| c.contains(px, py))
                                    {
                                        self.commit_text_annotation();
                                        self.text_anchor = Some((px, py));
                                        self.text_input.clear();
                                        self.text_focus = true;
                                        self.text_edit_before = None;
                                    }
                                }
                            }
                        },
                    }
                }

                self.hover_text = if self.stage == Stage::Editing {
                    pointer_image.and_then(|(px, py)| self.hit_test_text(px, py))
                } else {
                    None
                };
                if !over_ui {
                    if self.drag_text.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if self.hover_text.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
                    } else if canvas.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                    }
                }

                self.paint_overlay(ui, full, to_screen);

                self.text_editor_rect = if let Some((ax, ay)) = self.text_anchor {
                    let view_scale = (full.width() / self.capture.width.max(1) as f32).max(0.1);
                    Some(self.paint_text_editor(ui.ctx(), to_screen(ax, ay), 24.0 * view_scale))
                } else {
                    None
                };

                let toolbar = self.paint_toolbar(vp_ctx, &mut outcome);
                if let Some(rect) = toolbar {
                    self.toolbar_rect = Some(rect);
                }
        }
        outcome
    }

    fn paint_overlay(&self, ui: &egui::Ui, full: Rect, to_screen: impl Fn(f32, f32) -> Pos2) {
        let painter = ui.painter();
        if self.stage == Stage::Selecting {
            if let (Some(start), Some(end)) = (self.selection_start, self.selection_current) {
                let p1 = to_screen(start.0, start.1);
                let p2 = to_screen(end.0, end.1);
                let rect = Rect::from_two_pos(p1, p2);
                paint_shade_outside(painter, full, rect, Color32::from_black_alpha(120));
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(0),
                    Stroke::new(2.0, Color32::from_rgb(0, 120, 215)),
                    StrokeKind::Inside,
                );
            }
            return;
        }
        let Some(crop) = self.crop else {
            return;
        };
        let crop_rect = Rect::from_min_max(
            to_screen(crop.x, crop.y),
            to_screen(crop.right(), crop.bottom()),
        );
        paint_shade_outside(painter, full, crop_rect, Color32::from_black_alpha(150));
        painter.rect_stroke(
            crop_rect,
            CornerRadius::same(0),
            Stroke::new(2.0, Color32::from_rgb(0, 120, 215)),
            StrokeKind::Inside,
        );

        let view_scale = (full.width() / self.capture.width.max(1) as f32).max(0.1);
        for (index, annotation) in self.annotations.iter().enumerate() {
            match annotation {
                Annotation::Box { rect } => {
                    let screen_rect = Rect::from_min_max(
                        to_screen(rect.x, rect.y),
                        to_screen(rect.right(), rect.bottom()),
                    );
                    painter.rect_stroke(
                        screen_rect,
                        CornerRadius::same(0),
                        Stroke::new((3.0 * view_scale).max(1.5), RED),
                        StrokeKind::Inside,
                    );
                }
                Annotation::Arrow { x1, y1, x2, y2 } => {
                    paint_arrow(painter, &to_screen, *x1, *y1, *x2, *y2, view_scale);
                }
                Annotation::Text { x, y, size, text } => {
                    let bounds = text_bounds_px(text, *x, *y, *size);
                    if Some(index) == self.hover_text || Some(index) == self.drag_text {
                        let screen_bounds = Rect::from_min_max(
                            to_screen(bounds.x, bounds.y),
                            to_screen(bounds.right(), bounds.bottom()),
                        );
                        painter.rect_filled(
                            screen_bounds,
                            CornerRadius::same(0),
                            Color32::from_white_alpha(28),
                        );
                        painter.rect_stroke(
                            screen_bounds,
                            CornerRadius::same(0),
                            Stroke::new(1.0, Color32::from_rgb(0, 120, 215)),
                            StrokeKind::Inside,
                        );
                    }
                    painter.text(
                        to_screen(*x, *y),
                        Align2::LEFT_TOP,
                        text,
                        FontId::proportional((*size * view_scale).max(10.0)),
                        RED,
                    );
                }
            }
        }
        if let (Some(start), Some(end)) = (self.box_start, self.box_current) {
            let rect = Rect::from_two_pos(to_screen(start.0, start.1), to_screen(end.0, end.1));
            painter.rect_stroke(
                rect,
                CornerRadius::same(0),
                Stroke::new((3.0 * view_scale).max(1.5), RED),
                StrokeKind::Inside,
            );
        }
        if let (Some(start), Some(end)) = (self.arrow_start, self.arrow_current) {
            paint_arrow(
                painter, &to_screen, start.0, start.1, end.0, end.1, view_scale,
            );
        }
    }

    fn paint_text_editor(&mut self, ctx: &egui::Context, pos: Pos2, font_size: f32) -> Rect {
        let area = egui::Area::new(Id::unique("ctdozlite_screenshot_text_editor"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos);
        let response = area.show(ctx, |ui| {
            egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 90))
                .inner_margin(egui::Margin::symmetric(2, 1))
                .show(ui, |ui| {
                    ui.visuals_mut().override_text_color = Some(RED);
                    ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.active.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().selection.bg_fill =
                        Color32::from_rgba_unmultiplied(0, 120, 215, 120);
                    let font_id = FontId::proportional(font_size.max(8.0));
                    let longest = self
                        .text_input
                        .split('\n')
                        .map(|line| {
                            ui.fonts_mut(|fonts| {
                                fonts
                                    .layout_no_wrap(
                                        line.to_string(),
                                        font_id.clone(),
                                        Color32::WHITE,
                                    )
                                    .size()
                                    .x
                            })
                        })
                        .fold(48.0_f32, f32::max);
                    let rows = self.text_input.split('\n').count().max(1);
                    let desired_width = (longest + 24.0).max(80.0);
                    ui.set_min_width(desired_width);
                    ui.set_max_width(desired_width);
                    let edit = ui.add(
                        egui::TextEdit::multiline(&mut self.text_input)
                            .hint_text("Nhập chữ…")
                            .desired_width(desired_width)
                            .desired_rows(rows)
                            .font(font_id)
                            .frame(egui::Frame::NONE),
                    );
                    if self.text_focus {
                        edit.request_focus();
                        self.text_focus = false;
                    }
                    if ui.input(|i| {
                        (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(Key::Enter)
                    }) {
                        self.commit_text_annotation();
                    }
                });
        });
        response.response.rect
    }

    fn paint_toolbar(
        &mut self,
        ctx: &egui::Context,
        outcome: &mut Option<OverlayOutcome>,
    ) -> Option<Rect> {
        let mut clicked: Option<Action> = None;
        let area = egui::Area::new(Id::unique("ctdozlite_screenshot_toolbar"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -14.0]);
        let response = area.show(ctx, |ui| {
            egui::Frame::NONE
                .fill(TOOLBAR_BG)
                .stroke(Stroke::new(1.0, TOOLBAR_BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                    ui.horizontal(|ui| {
                        if self.stage == Stage::Selecting {
                            ui.label(
                                RichText::new("Kéo chuột chọn vùng · Esc huỷ")
                                    .color(Color32::WHITE)
                                    .size(12.0),
                            );
                        } else {
                            if self.text_anchor.is_some() {
                                ui.label(
                                    RichText::new("Enter: xuống dòng")
                                        .color(Color32::from_rgb(200, 200, 210))
                                        .size(11.5),
                                );
                                if toolbar_button(ui, "Xong", false) {
                                    clicked = Some(Action::CommitText);
                                }
                                ui.separator();
                            }
                            if toolbar_button(ui, "Khung đỏ", self.tool == Tool::RedBox) {
                                clicked = Some(Action::ToolBox);
                            }
                            if toolbar_button(ui, "Mũi tên", self.tool == Tool::Arrow) {
                                clicked = Some(Action::ToolArrow);
                            }
                            if toolbar_button(ui, "Chữ", self.tool == Tool::Text) {
                                clicked = Some(Action::ToolText);
                            }
                            if toolbar_button(ui, "Hoàn tác", false) {
                                clicked = Some(Action::Undo);
                            }
                            if toolbar_button(ui, "Chọn lại", false) {
                                clicked = Some(Action::Reselect);
                            }
                            ui.separator();
                            if toolbar_button(ui, "Sao chép", false) {
                                clicked = Some(Action::Copy);
                            }
                            if toolbar_button(ui, "Vào chat", false) {
                                clicked = Some(Action::Attach);
                            }
                        }
                        if toolbar_button(ui, "Huỷ", false) {
                            clicked = Some(Action::Cancel);
                        }
                    });
                });
        });
        let toolbar_rect = Some(response.response.rect);

        match clicked {
            Some(Action::ToolBox) => {
                self.commit_text_annotation();
                self.tool = Tool::RedBox;
            }
            Some(Action::ToolArrow) => {
                self.commit_text_annotation();
                self.tool = Tool::Arrow;
            }
            Some(Action::ToolText) => {
                self.commit_text_annotation();
                self.tool = Tool::Text;
            }
            Some(Action::CommitText) => {
                self.commit_text_annotation();
            }
            Some(Action::Undo) => {
                if self.text_anchor.is_none() && self.drag_text.is_none() {
                    self.undo_last_change();
                }
            }
            Some(Action::Reselect) => {
                self.stage = Stage::Selecting;
                self.crop = None;
                self.annotations.clear();
                self.undo_stack.clear();
                self.box_start = None;
                self.box_current = None;
                self.arrow_start = None;
                self.arrow_current = None;
                self.text_anchor = None;
                self.text_input.clear();
                self.text_focus = false;
                self.text_edit_before = None;
                self.drag_text = None;
                self.drag_offset = (0.0, 0.0);
                self.drag_start_pointer = None;
                self.drag_moved = false;
                self.drag_text_before = None;
                self.hover_text = None;
            }
            Some(Action::Copy) => {
                self.commit_text_annotation();
                if let Some((png, rgba)) = self.compose() {
                    *outcome = Some(OverlayOutcome::Copy { png, rgba });
                }
            }
            Some(Action::Attach) => {
                self.commit_text_annotation();
                if let Some((_png, rgba)) = self.compose() {
                    *outcome = Some(OverlayOutcome::Attach { rgba });
                }
            }
            Some(Action::Cancel) => {
                *outcome = Some(OverlayOutcome::Cancel);
            }
            None => {}
        }
        toolbar_rect
    }

    fn commit_text_annotation(&mut self) {
        // Editing an existing text becomes undoable only when the commit
        // actually changes the annotations, so an unchanged edit must not
        // consume an Undo step. The pre-edit state is kept aside until then.
        let edit_before = self.text_edit_before.take();
        if let Some((x, y)) = self.text_anchor.take() {
            let text = self.text_input.trim().to_string();
            if !text.is_empty() {
                if edit_before.is_none() {
                    self.record_undo_snapshot();
                }
                self.annotations.push(Annotation::Text {
                    x,
                    y,
                    size: 24.0,
                    text,
                });
            }
        }
        if let Some(before) = edit_before {
            if self.annotations != before {
                self.push_undo_snapshot(before);
            }
        }
        self.text_input.clear();
        self.text_focus = false;
    }

    fn record_undo_snapshot(&mut self) {
        self.push_undo_snapshot(self.annotations.clone());
    }

    fn push_undo_snapshot(&mut self, snapshot: Vec<Annotation>) {
        if self.undo_stack.len() >= MAX_UNDO_STATES {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
    }

    fn undo_last_change(&mut self) -> bool {
        if let Some(previous) = self.undo_stack.pop() {
            self.annotations = previous;
            true
        } else {
            false
        }
    }

    fn text_origin(&self, index: usize) -> Option<(f32, f32)> {
        match self.annotations.get(index)? {
            Annotation::Text { x, y, .. } => Some((*x, *y)),
            Annotation::Box { .. } | Annotation::Arrow { .. } => None,
        }
    }

    fn take_text_for_edit(&mut self, index: usize) -> Option<(String, f32, f32)> {
        let is_text = matches!(self.annotations.get(index), Some(Annotation::Text { .. }));
        if !is_text {
            return None;
        }
        let before = self.annotations.clone();
        match self.annotations.remove(index) {
            Annotation::Text { x, y, text, .. } => {
                self.text_edit_before = Some(before);
                Some((text, x, y))
            }
            _ => None,
        }
    }

    fn hit_test_text(&self, x: f32, y: f32) -> Option<usize> {
        self.annotations
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, annotation)| match annotation {
                Annotation::Text {
                    x: tx,
                    y: ty,
                    size,
                    text,
                } => text_bounds_px(text, *tx, *ty, *size)
                    .contains(x, y)
                    .then_some(index),
                Annotation::Box { .. } | Annotation::Arrow { .. } => None,
            })
    }

    fn move_text_annotation(&mut self, index: usize, x: f32, y: f32) {
        let Some(crop) = self.crop else {
            return;
        };
        let (text, size) = match self.annotations.get(index) {
            Some(Annotation::Text { text, size, .. }) => (text.clone(), *size),
            _ => return,
        };
        let bounds = text_bounds_px(&text, x, y, size);
        let max_x = (crop.right() - bounds.w).max(crop.x);
        let max_y = (crop.bottom() - bounds.h).max(crop.y);
        let x = x.min(max_x).max(crop.x);
        let y = y.min(max_y).max(crop.y);
        if let Some(Annotation::Text { x: tx, y: ty, .. }) = self.annotations.get_mut(index) {
            *tx = x;
            *ty = y;
        }
    }

    fn compose(&self) -> Option<(Vec<u8>, image::RgbaImage)> {
        let crop = self.crop?;
        let image = screen_capture::compose_selection(&self.capture, crop, &self.annotations)?;
        let png = screen_capture::encode_png(&image)?;
        Some((png, image))
    }
}

#[derive(Clone, Copy)]
enum Action {
    ToolBox,
    ToolArrow,
    ToolText,
    CommitText,
    Undo,
    Reselect,
    Copy,
    Attach,
    Cancel,
}

fn toolbar_button(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let fill = if active {
        Color32::from_rgb(0, 105, 255)
    } else {
        Color32::from_rgb(48, 48, 56)
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE).size(12.5))
            .fill(fill)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 26.0)),
    )
    .clicked()
}

fn paint_shade_outside(painter: &egui::Painter, full: Rect, cutout: Rect, shade: Color32) {
    let left = cutout.min.x.min(full.max.x).max(full.min.x);
    let right = cutout.max.x.min(full.max.x).max(full.min.x);
    let top = cutout.min.y.min(full.max.y).max(full.min.y);
    let bottom = cutout.max.y.min(full.max.y).max(full.min.y);
    if top > full.min.y {
        painter.rect_filled(
            Rect::from_min_max(full.min, Pos2::new(full.max.x, top)),
            CornerRadius::same(0),
            shade,
        );
    }
    if bottom < full.max.y {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(full.min.x, bottom), full.max),
            CornerRadius::same(0),
            shade,
        );
    }
    if left > full.min.x {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(full.min.x, top), Pos2::new(left, bottom)),
            CornerRadius::same(0),
            shade,
        );
    }
    if right < full.max.x {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(right, top), Pos2::new(full.max.x, bottom)),
            CornerRadius::same(0),
            shade,
        );
    }
}

fn paint_arrow(
    painter: &egui::Painter,
    to_screen: &impl Fn(f32, f32) -> Pos2,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    view_scale: f32,
) {
    let end = to_screen(x2, y2);
    let stroke = Stroke::new((3.0 * view_scale).max(1.5), RED);
    painter.line_segment([to_screen(x1, y1), end], stroke);
    let [left, right] = arrow_head_points(x1, y1, x2, y2);
    painter.line_segment([end, to_screen(left.0, left.1)], stroke);
    painter.line_segment([end, to_screen(right.0, right.1)], stroke);
}

fn text_bounds_px(text: &str, x: f32, y: f32, size: f32) -> RectPx {
    let size = if size.is_finite() {
        size.max(1.0)
    } else {
        24.0
    };
    let mut max_chars = 0usize;
    let mut lines = 0usize;
    for line in text.split('\n') {
        lines += 1;
        max_chars = max_chars.max(line.chars().count());
    }
    let lines = lines.max(1);
    let width = (max_chars as f32 * size * 0.65).max(size);
    let height = lines as f32 * size * 1.35;
    RectPx {
        x,
        y,
        w: width,
        h: height,
    }
}
