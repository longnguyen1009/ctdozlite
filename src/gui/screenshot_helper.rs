//! On-demand screenshot helper process and its client inside the GUI process.
//!
//! The helper is spawned per capture (never at login or while idle), shows the
//! overlay once, writes exactly one result, and exits. Idle private working
//! set therefore stays at the main process baseline.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{self, Pos2, Vec2, ViewportBuilder, ViewportCommand};

use crate::screenshot_ipc::{
    encode_result, encode_show, parse_command, parse_result, HelperCommand, HelperResultKind,
    HELPER_FLAG,
};
use crate::screen_capture::{self, ScreenImage};

use super::screenshot_overlay::{OverlayOutcome, ScreenshotOverlay};

const OFFSCREEN_POS: f32 = -32000.0;

/// Execute the private helper command before normal credential or data startup.
pub(super) fn run_if_requested(args: &[String]) -> anyhow::Result<bool> {
    match args.get(1).map(String::as_str) {
        Some(HELPER_FLAG) => {
            if args.len() != 2 {
                anyhow::bail!("Tham số tiến trình chụp màn hình không hợp lệ.");
            }
            run_helper()?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn run_helper() -> anyhow::Result<()> {
    let viewport = ViewportBuilder::default()
        .with_title("ctdozlite — Chụp màn hình")
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_active(false)
        .with_visible(false)
        .with_inner_size([1.0, 1.0]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "ctdozlite — Chụp màn hình",
        options,
        Box::new(|cc| Ok(Box::new(OverlayHelperApp::new(cc)))),
    )
    .map_err(|err| anyhow::anyhow!("Không khởi động được tiến trình chụp màn hình: {err}"))
}

enum HelperRequest {
    Capture { capture: ScreenImage, zoom: f32 },
    CaptureFailed,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HelperPhase {
    Idle,
    Zooming,
    Sizing,
    Preparing,
    PaintedHidden,
    Showing,
    Finishing,
}

#[derive(Clone, Copy)]
struct CaptureGeometry {
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    zoom: f32,
}

struct OverlayHelperApp {
    requests: Receiver<HelperRequest>,
    overlay: Option<ScreenshotOverlay>,
    pending_capture: Option<(ScreenImage, f32)>,
    active_geometry: Option<CaptureGeometry>,
    geometry_scale: Option<f32>,
    pending_result: Option<(HelperResultKind, Vec<u8>)>,
    phase: HelperPhase,
}

impl OverlayHelperApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        super::theme::setup_custom_fonts_with_choice(&ctx, "default");
        ctx.set_visuals(egui::Visuals::dark());
        Self {
            requests: spawn_request_thread(ctx),
            overlay: None,
            pending_capture: None,
            active_geometry: None,
            geometry_scale: None,
            pending_result: None,
            phase: HelperPhase::Idle,
        }
    }

    fn finish_overlay(&mut self, ctx: &egui::Context, outcome: OverlayOutcome) {
        let (kind, png) = match outcome {
            OverlayOutcome::Copy { png, .. } => (HelperResultKind::Copy, png),
            OverlayOutcome::Attach { rgba } => match screen_capture::encode_png(&rgba) {
                Some(png) => (HelperResultKind::Attach, png),
                None => (HelperResultKind::Error, Vec::new()),
            },
            OverlayOutcome::Cancel => (HelperResultKind::Cancel, Vec::new()),
        };
        self.pending_result = Some((kind, png));
        self.overlay = None;
        self.pending_capture = None;
        self.active_geometry = None;
        self.geometry_scale = None;
        self.phase = HelperPhase::Finishing;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1.0, 1.0)));
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
            OFFSCREEN_POS,
            OFFSCREEN_POS,
        )));
        ctx.request_repaint();
    }

    fn handle_request(&mut self, ctx: &egui::Context, request: HelperRequest) {
        match request {
            HelperRequest::Quit => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            HelperRequest::CaptureFailed => {
                if self.phase == HelperPhase::Idle {
                    self.pending_result = Some((HelperResultKind::Error, Vec::new()));
                    self.phase = HelperPhase::Finishing;
                    ctx.request_repaint();
                }
            }
            HelperRequest::Capture { capture, zoom } => {
                if self.phase != HelperPhase::Idle {
                    return;
                }
                let zoom_changed = (ctx.zoom_factor() - zoom).abs() > 0.0001;
                let geometry = CaptureGeometry {
                    width: capture.width,
                    height: capture.height,
                    left: capture.left,
                    top: capture.top,
                    zoom,
                };
                self.active_geometry = Some(geometry);
                if zoom_changed {
                    ctx.set_zoom_factor(zoom);
                    self.geometry_scale = None;
                    self.phase = HelperPhase::Zooming;
                } else {
                    let scale = Self::anchor_scale(ctx, geometry);
                    self.geometry_scale = Some(self.prepare_geometry(ctx, geometry, scale));
                    self.phase = HelperPhase::Preparing;
                }
                self.pending_capture = Some((capture, zoom));
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
                ctx.request_repaint();
            }
        }
    }

    /// Scale of this window as reported by winit, times the egui zoom. Once
    /// the window has landed on its target monitor this is the scale egui
    /// itself uses to convert logical points to physical pixels.
    fn window_scale(ctx: &egui::Context, zoom: f32) -> f32 {
        let native = ctx
            .native_pixels_per_point()
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(1.0);
        if zoom.is_finite() && zoom > 0.0 {
            native * zoom
        } else {
            native
        }
    }

    /// Initial placement scale anchored on the monitor holding the capture
    /// origin, used until the window reports its own scale after landing.
    fn anchor_scale(ctx: &egui::Context, geometry: CaptureGeometry) -> f32 {
        let native = screen_capture::monitor_scale_at(geometry.left, geometry.top)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or_else(|| {
                ctx.native_pixels_per_point()
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .unwrap_or(1.0)
            });
        if geometry.zoom.is_finite() && geometry.zoom > 0.0 {
            native * geometry.zoom
        } else {
            native
        }
    }

    fn prepare_geometry(
        &self,
        ctx: &egui::Context,
        geometry: CaptureGeometry,
        scale: f32,
    ) -> f32 {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            geometry.width as f32 / scale,
            geometry.height as f32 / scale,
        )));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
            geometry.left as f32 / scale,
            geometry.top as f32 / scale,
        )));
        scale
    }
}

impl eframe::App for OverlayHelperApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.phase == HelperPhase::Finishing && self.overlay.is_none() {
            if let Some((kind, png)) = self.pending_result.take() {
                let _ = write_helper_result(kind, &png);
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
        }
        if self.phase == HelperPhase::Zooming {
            if let Some(geometry) = self.active_geometry {
                let scale = Self::anchor_scale(ctx, geometry);
                self.geometry_scale = Some(self.prepare_geometry(ctx, geometry, scale));
                self.phase = HelperPhase::Sizing;
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
                ctx.request_repaint();
            }
        }
        if self.phase == HelperPhase::Showing {
            if let (Some(geometry), Some(applied_scale)) =
                (self.active_geometry, self.geometry_scale)
            {
                let current_scale = Self::window_scale(ctx, geometry.zoom);
                if (current_scale - applied_scale).abs() > 0.0001 {
                    self.geometry_scale =
                        Some(self.prepare_geometry(ctx, geometry, current_scale));
                    ctx.request_repaint();
                }
            }
        }
        while let Ok(request) = self.requests.try_recv() {
            self.handle_request(ctx, request);
        }
        if self.phase == HelperPhase::PaintedHidden {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            self.phase = HelperPhase::Showing;
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        match self.phase {
            HelperPhase::Idle => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1.0, 1.0)));
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
                    OFFSCREEN_POS,
                    OFFSCREEN_POS,
                )));
                return;
            }
            HelperPhase::Sizing => {
                self.phase = HelperPhase::Preparing;
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
                ctx.request_repaint();
                return;
            }
            HelperPhase::Preparing | HelperPhase::Showing => {}
            HelperPhase::Zooming | HelperPhase::PaintedHidden | HelperPhase::Finishing => return,
        }
        if self.phase == HelperPhase::Preparing {
            let Some((capture, _zoom)) = self.pending_capture.take() else {
                return;
            };
            self.overlay = ScreenshotOverlay::begin(capture, &ctx);
            if self.overlay.is_none() {
                self.pending_result = Some((HelperResultKind::Error, Vec::new()));
                self.active_geometry = None;
                self.geometry_scale = None;
                self.phase = HelperPhase::Finishing;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                ctx.request_repaint();
                return;
            }
        }
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        let outcome = overlay.render_contents(ui);
        if let Some(outcome) = outcome {
            self.finish_overlay(&ctx, outcome);
        } else if self.phase == HelperPhase::Preparing {
            self.phase = HelperPhase::PaintedHidden;
            ctx.request_repaint();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn spawn_request_thread(ctx: egui::Context) -> Receiver<HelperRequest> {
    let (tx, rx) = mpsc::channel();
    let failure_tx = tx.clone();
    let failure_ctx = ctx.clone();
    let spawn = std::thread::Builder::new()
        .name("ctdozlite-screenshot-helper-ipc".into())
        .spawn(move || {
            let stdin = std::io::stdin();
            loop {
                let mut line = String::new();
                let read = stdin.lock().read_line(&mut line);
                match read {
                    Ok(0) | Err(_) => {
                        let _ = tx.send(HelperRequest::Quit);
                        ctx.request_repaint();
                        break;
                    }
                    Ok(_) => match parse_command(&line) {
                        Some(HelperCommand::Quit) => {
                            let _ = tx.send(HelperRequest::Quit);
                            ctx.request_repaint();
                            break;
                        }
                        Some(HelperCommand::Show { zoom }) => {
                            let request = match screen_capture::capture_virtual_screen() {
                                Some(capture) => HelperRequest::Capture { capture, zoom },
                                None => HelperRequest::CaptureFailed,
                            };
                            if tx.send(request).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                        None => {}
                    },
                }
            }
        });
    if let Err(err) = spawn {
        eprintln!("screenshot helper request thread failed: {err}");
        let _ = failure_tx.send(HelperRequest::Quit);
        failure_ctx.request_repaint();
    }
    rx
}

fn write_helper_result(kind: HelperResultKind, png: &[u8]) -> bool {
    let Some(header) = encode_result(kind, png.len()) else {
        return false;
    };
    let mut stdout = std::io::stdout().lock();
    if stdout.write_all(header.as_bytes()).is_err() {
        return false;
    }
    if !png.is_empty() && stdout.write_all(png).is_err() {
        return false;
    }
    stdout.flush().is_ok()
}

/// A helper result read from the helper process. PNG decoding already
/// happened on the reader thread, so the UI thread never decodes here.
pub(super) enum HelperResult {
    Image {
        kind: HelperResultKind,
        png: Vec<u8>,
        rgba: Option<image::RgbaImage>,
    },
    Empty {
        kind: HelperResultKind,
    },
    Disconnected,
}

/// Owns the one-shot helper process and its result reader.
pub(super) struct ScreenshotHelper {
    child: Child,
    stdin: Option<ChildStdin>,
    results: Receiver<HelperResult>,
}

impl ScreenshotHelper {
    pub(super) fn spawn(ctx: egui::Context) -> Option<Self> {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = ctx;
            None
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let exe = std::env::current_exe().ok()?;
            let mut child = Command::new(exe)
                .arg(HELPER_FLAG)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .ok()?;
            let Some(stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            };
            let Some(stdin) = child.stdin.take() else {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            };
            let (tx, rx) = mpsc::channel();
            let spawn = std::thread::Builder::new()
                .name("ctdozlite-screenshot-helper-reader".into())
                .spawn(move || read_helper_results(stdout, tx, ctx));
            if let Err(err) = spawn {
                eprintln!("screenshot helper result thread failed: {err}");
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Some(Self {
                child,
                stdin: Some(stdin),
                results: rx,
            })
        }
    }

    pub(super) fn show(&mut self, zoom: f32) -> bool {
        let Some(line) = encode_show(zoom) else {
            return false;
        };
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        if stdin.write_all(line.as_bytes()).is_err() {
            return false;
        }
        stdin.flush().is_ok()
    }

    pub(super) fn try_result(&self) -> Option<HelperResult> {
        self.results.try_recv().ok()
    }

    pub(super) fn shutdown(&mut self) {
        self.stdin.take();
        match self.child.try_wait() {
            Ok(Some(_)) => {}
            _ => {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
    }
}

impl Drop for ScreenshotHelper {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Read exactly `len` bytes without pre-allocating the declared length: the
/// buffer grows only as bytes actually arrive, and `len` is already bounded
/// by `MAX_HELPER_IMAGE_BYTES` in `parse_result`.
fn read_bounded(reader: &mut BufReader<ChildStdout>, len: usize) -> Option<Vec<u8>> {
    let mut png = Vec::with_capacity(len.min(1024 * 1024));
    let mut chunk = [0u8; 64 * 1024];
    let mut remaining = len;
    while remaining > 0 {
        let want = remaining.min(chunk.len());
        match reader.read(&mut chunk[..want]) {
            Ok(0) | Err(_) => return None,
            Ok(read) => {
                png.extend_from_slice(&chunk[..read]);
                remaining -= read;
            }
        }
    }
    Some(png)
}

/// Read helper results until EOF; PNG decoding happens here on the reader
/// thread so the UI thread never pays decode cost.
fn read_helper_results(stdout: ChildStdout, tx: mpsc::Sender<HelperResult>, ctx: egui::Context) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Some((kind, len)) = parse_result(&line) else {
            break;
        };
        let result = if kind.carries_png() {
            let Some(png) = read_bounded(&mut reader, len) else {
                break;
            };
            let rgba = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                .ok()
                .map(|decoded| decoded.to_rgba8());
            HelperResult::Image { kind, png, rgba }
        } else {
            HelperResult::Empty { kind }
        };
        if tx.send(result).is_err() {
            return;
        }
        ctx.request_repaint();
    }
    let _ = tx.send(HelperResult::Disconnected);
    ctx.request_repaint();
}
