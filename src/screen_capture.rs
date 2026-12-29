//! Global screenshot capture, annotation rasterization, and clipboard export.
//!
//! Pure image operations are available on every platform and covered by
//! regression tests. Virtual-screen capture and clipboard writing use the
//! Windows desktop APIs directly.

use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};

/// Maximum pixels accepted for one virtual-screen capture.
const MAX_CAPTURE_PIXELS: u64 = 67_108_864;
/// Border thickness of an annotation box, in image pixels.
const BOX_BORDER_PX: f32 = 3.0;
/// Default text annotation size, in image pixels.
const TEXT_SIZE_PX: f32 = 24.0;

/// A full virtual-screen capture in top-left-origin RGBA order.
#[derive(Clone, Debug)]
pub struct ScreenImage {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub rgba: Vec<u8>,
}

/// A rectangle in source-image pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectPx {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectPx {
    /// Normalize a drag between two points; returns `None` for degenerate or non-finite input.
    pub fn from_drag(start: (f32, f32), end: (f32, f32)) -> Option<Self> {
        if !(start.0.is_finite() && start.1.is_finite() && end.0.is_finite() && end.1.is_finite()) {
            return None;
        }
        let x = start.0.min(end.0);
        let y = start.1.min(end.1);
        let w = (end.0 - start.0).abs();
        let h = (end.1 - start.1).abs();
        if w < 1.0 || h < 1.0 {
            return None;
        }
        Some(Self { x, y, w, h })
    }

    /// Clamp the rectangle to an image of `width x height` pixels.
    pub fn clamped(self, width: u32, height: u32) -> Option<Self> {
        if !(self.x.is_finite() && self.y.is_finite() && self.w.is_finite() && self.h.is_finite()) {
            return None;
        }
        let max_w = width as f32;
        let max_h = height as f32;
        let x = self.x.max(0.0).min(max_w);
        let y = self.y.max(0.0).min(max_h);
        let right = (self.x + self.w).max(0.0).min(max_w);
        let bottom = (self.y + self.h).max(0.0).min(max_h);
        if right - x < 1.0 || bottom - y < 1.0 {
            return None;
        }
        Some(Self {
            x,
            y,
            w: right - x,
            h: bottom - y,
        })
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

/// One annotation drawn on the selected crop.
#[derive(Clone, Debug, PartialEq)]
pub enum Annotation {
    Box {
        rect: RectPx,
    },
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        text: String,
    },
}

/// Compute the two arrowhead wing endpoints for a shaft from `(x1, y1)` to `(x2, y2)`.
pub fn arrow_head_points(x1: f32, y1: f32, x2: f32, y2: f32) -> [(f32, f32); 2] {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let length = (dx * dx + dy * dy).sqrt();
    if !length.is_finite() || length <= 0.001 {
        return [(x2, y2), (x2, y2)];
    }
    let head = (length * 0.25).clamp(10.0, 24.0);
    let angle = 0.55_f32;
    let cos = angle.cos();
    let sin = angle.sin();
    let ux = dx / length;
    let uy = dy / length;
    let left = (
        x2 - (ux * cos - uy * sin) * head,
        y2 - (uy * cos + ux * sin) * head,
    );
    let right = (
        x2 - (ux * cos + uy * sin) * head,
        y2 - (uy * cos - ux * sin) * head,
    );
    [left, right]
}

/// Crop `capture` to `crop` and rasterize `annotations` into the result,
/// copying only the crop rows out of the borrowed capture (no full-buffer clone).
pub fn compose_selection(
    capture: &ScreenImage,
    crop: RectPx,
    annotations: &[Annotation],
) -> Option<RgbaImage> {
    if capture.width == 0 || capture.height == 0 {
        return None;
    }
    let expected = (capture.width as usize)
        .checked_mul(capture.height as usize)?
        .checked_mul(4)?;
    if capture.rgba.len() != expected {
        return None;
    }
    let crop = crop.clamped(capture.width, capture.height)?;
    let x0 = crop.x.floor().max(0.0) as u32;
    let y0 = crop.y.floor().max(0.0) as u32;
    let x1 = (crop.right().ceil().max(0.0) as u32).min(capture.width);
    let y1 = (crop.bottom().ceil().max(0.0) as u32).min(capture.height);
    let out_w = x1.checked_sub(x0)?;
    let out_h = y1.checked_sub(y0)?;
    if out_w == 0 || out_h == 0 {
        return None;
    }
    let src_stride = (capture.width as usize).checked_mul(4)?;
    let row_bytes = (out_w as usize).checked_mul(4)?;
    let mut cropped = Vec::with_capacity(row_bytes.checked_mul(out_h as usize)?);
    for row in 0..out_h {
        let start = (y0 as usize)
            .checked_add(row as usize)
            .and_then(|y| y.checked_mul(src_stride))
            .and_then(|offset| offset.checked_add(x0 as usize * 4))?;
        let row_data = capture.rgba.get(start..start + row_bytes)?;
        cropped.extend_from_slice(row_data);
    }
    let mut out = RgbaImage::from_raw(out_w, out_h, cropped)?;

    for annotation in annotations {
        match annotation {
            Annotation::Box { rect } => {
                let shifted = RectPx {
                    x: rect.x - x0 as f32,
                    y: rect.y - y0 as f32,
                    w: rect.w,
                    h: rect.h,
                };
                draw_box(&mut out, shifted);
            }
            Annotation::Arrow { x1, y1, x2, y2 } => {
                draw_arrow(
                    &mut out,
                    *x1 - x0 as f32,
                    *y1 - y0 as f32,
                    *x2 - x0 as f32,
                    *y2 - y0 as f32,
                );
            }
            Annotation::Text { x, y, size, text } => {
                draw_text(&mut out, *x - x0 as f32, *y - y0 as f32, *size, text);
            }
        }
    }
    Some(out)
}

fn draw_box(image: &mut RgbaImage, rect: RectPx) {
    let width = image.width() as i32;
    let height = image.height() as i32;
    if width <= 0
        || height <= 0
        || !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.w.is_finite()
        || !rect.h.is_finite()
        || rect.w <= 0.0
        || rect.h <= 0.0
    {
        return;
    }
    let left = rect.x.floor() as i32;
    let top = rect.y.floor() as i32;
    let right = (rect.x + rect.w).ceil() as i32;
    let bottom = (rect.y + rect.h).ceil() as i32;
    let thickness = BOX_BORDER_PX.max(1.0) as i32;
    let red = Rgba([220, 38, 38, 255]);
    for y in top.max(0)..bottom.min(height) {
        for x in left.max(0)..right.min(width) {
            let on_border = x - left < thickness
                || right - 1 - x < thickness
                || y - top < thickness
                || bottom - 1 - y < thickness;
            if on_border {
                image.put_pixel(x as u32, y as u32, red);
            }
        }
    }
}

fn draw_arrow(image: &mut RgbaImage, x1: f32, y1: f32, x2: f32, y2: f32) {
    if !(x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite()) {
        return;
    }
    let red = Rgba([220, 38, 38, 255]);
    let thickness = 3;
    draw_line(image, x1, y1, x2, y2, thickness, red);
    let [left, right] = arrow_head_points(x1, y1, x2, y2);
    draw_line(image, x2, y2, left.0, left.1, thickness, red);
    draw_line(image, x2, y2, right.0, right.1, thickness, red);
}

fn draw_line(
    image: &mut RgbaImage,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: i32,
    color: Rgba<u8>,
) {
    let width = image.width() as i32;
    let height = image.height() as i32;
    if width <= 0 || height <= 0 {
        return;
    }
    let steps = ((x2 - x1).abs().max((y2 - y1).abs()).ceil() as i32).max(1);
    let radius = thickness.max(1) / 2;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let cx = (x1 + (x2 - x1) * t).round() as i32;
        let cy = (y1 + (y2 - y1) * t).round() as i32;
        for oy in -radius..=radius {
            for ox in -radius..=radius {
                let x = cx + ox;
                let y = cy + oy;
                if x >= 0 && y >= 0 && x < width && y < height {
                    image.put_pixel(x as u32, y as u32, color);
                }
            }
        }
    }
}

/// Bundled Be Vietnam Pro Regular bytes, embedded once and shared with the
/// GUI theme fonts so the binary does not carry two copies of the same file.
pub const BEVIETNAM_PRO_REGULAR_TTF: &[u8] =
    include_bytes!("assets/fonts/BeVietnamPro-Regular.ttf");

fn font() -> Option<&'static FontArc> {
    static FONT: std::sync::OnceLock<Option<FontArc>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| FontArc::try_from_slice(BEVIETNAM_PRO_REGULAR_TTF).ok())
        .as_ref()
}

fn draw_text(image: &mut RgbaImage, x: f32, y: f32, size: f32, text: &str) {
    let Some(font) = font() else {
        return;
    };
    if text.is_empty() || !x.is_finite() || !y.is_finite() {
        return;
    }
    let size = if size.is_finite() {
        size.max(8.0).min(96.0)
    } else {
        TEXT_SIZE_PX
    };
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let line_height = scaled.ascent() - scaled.descent() + scaled.line_gap();
    let mut cursor_x = x;
    let mut cursor_y = y;
    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            if ch == '\n' {
                cursor_x = x;
                cursor_y += line_height;
            }
            continue;
        }
        let glyph_id = scaled.glyph_id(ch);
        let advance = scaled.h_advance(glyph_id);
        if ch != ' ' {
            let baseline = cursor_y + scaled.ascent();
            let glyph =
                glyph_id.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                draw_outlined(
                    image,
                    &outlined,
                    bounds.min.x as i32 + 1,
                    bounds.min.y as i32 + 1,
                    [0, 0, 0],
                    0.55,
                );
                draw_outlined(
                    image,
                    &outlined,
                    bounds.min.x as i32,
                    bounds.min.y as i32,
                    [220, 38, 38],
                    1.0,
                );
            }
        }
        cursor_x += advance;
    }
}

fn draw_outlined(
    image: &mut RgbaImage,
    outlined: &ab_glyph::OutlinedGlyph,
    offset_x: i32,
    offset_y: i32,
    color: [u8; 3],
    alpha_scale: f32,
) {
    let width = image.width() as i32;
    let height = image.height() as i32;
    if width <= 0 || height <= 0 {
        return;
    }
    outlined.draw(|gx, gy, coverage| {
        let x = offset_x + gx as i32;
        let y = offset_y + gy as i32;
        if x < 0 || y < 0 || x >= width || y >= height {
            return;
        }
        let alpha = (coverage.clamp(0.0, 1.0) * alpha_scale).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let pixel = image.get_pixel_mut(x as u32, y as u32);
        let inv = 1.0 - alpha;
        pixel[0] = ((color[0] as f32 * alpha) + (pixel[0] as f32 * inv))
            .round()
            .clamp(0.0, 255.0) as u8;
        pixel[1] = ((color[1] as f32 * alpha) + (pixel[1] as f32 * inv))
            .round()
            .clamp(0.0, 255.0) as u8;
        pixel[2] = ((color[2] as f32 * alpha) + (pixel[2] as f32 * inv))
            .round()
            .clamp(0.0, 255.0) as u8;
        pixel[3] = 255;
    });
}

/// Encode an RGBA image to PNG bytes without cloning the pixel buffer.
pub fn encode_png(image: &RgbaImage) -> Option<Vec<u8>> {
    use image::ImageEncoder;

    let (width, height) = image.dimensions();
    let mut bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder
        .write_image(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(bytes)
}

/// Effective DPI scale (96 DPI == 1.0) of the monitor containing the physical
/// point `(x, y)`, for anchoring overlay geometry on mixed-DPI setups.
pub fn monitor_scale_at(x: i32, y: i32) -> Option<f32> {
    #[cfg(target_os = "windows")]
    {
        win::monitor_scale_at(x, y)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (x, y);
        None
    }
}

/// Capture the virtual desktop on Windows; returns `None` on other platforms or on failure.
pub fn capture_virtual_screen() -> Option<ScreenImage> {
    #[cfg(target_os = "windows")]
    {
        win::capture_virtual_screen()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Put an image on the system clipboard as DIB and PNG (Windows only).
pub fn copy_image_to_clipboard(png: &[u8], image: &RgbaImage, owner_hwnd: usize) -> bool {
    #[cfg(target_os = "windows")]
    {
        win::copy_image_to_clipboard(png, image, owner_hwnd)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (png, image, owner_hwnd);
        false
    }
}

#[cfg(target_os = "windows")]
mod win {
    use super::{ScreenImage, MAX_CAPTURE_PIXELS};
    use image::RgbaImage;
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;
    const SRCCOPY: u32 = 0x00CC_0020;
    const CAPTUREBLT: u32 = 0x4000_0000;
    const DIB_RGB_COLORS: u32 = 0;
    const BI_RGB: u32 = 0;
    const CF_DIB: u32 = 8;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    struct RawPoint {
        x: i32,
        y: i32,
    }

    #[link(name = "shcore")]
    extern "system" {
        fn GetDpiForMonitor(
            monitor: *mut c_void,
            dpi_type: i32,
            dpi_x: *mut u32,
            dpi_y: *mut u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromPoint(point: RawPoint, flags: u32) -> *mut c_void;
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn CloseClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn RegisterClipboardFormatA(name: *const u8) -> u32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn CreateCompatibleBitmap(hdc: *mut c_void, width: i32, height: i32) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        fn BitBlt(
            dest: *mut c_void,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            source: *mut c_void,
            x_src: i32,
            y_src: i32,
            rop: u32,
        ) -> i32;
        fn GetDIBits(
            hdc: *mut c_void,
            bitmap: *mut c_void,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            info: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
        fn DeleteObject(obj: *mut c_void) -> i32;
        fn DeleteDC(hdc: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *const u8;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    }

    pub(super) fn monitor_scale_at(x: i32, y: i32) -> Option<f32> {
        const MONITOR_DEFAULTTONEAREST: u32 = 0x0002;
        const MDT_EFFECTIVE_DPI: i32 = 0;
        // SAFETY: by-value POINT in, two local u32 out-params; failures return None.
        unsafe {
            let monitor = MonitorFromPoint(
                RawPoint { x, y },
                MONITOR_DEFAULTTONEAREST,
            );
            if monitor.is_null() {
                return None;
            }
            let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) != 0
                || dpi_x == 0
            {
                return None;
            }
            let scale = dpi_x as f32 / 96.0;
            (scale.is_finite() && scale > 0.0).then_some(scale)
        }
    }

    pub(super) fn capture_virtual_screen() -> Option<ScreenImage> {
        // SAFETY: Screen metrics and GDI handles are thread-safe for this process;
        // every created handle is released before returning.
        unsafe {
            let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if width <= 0 || height <= 0 || width > 32768 || height > 32768 {
                return None;
            }
            let pixels = (width as u64).checked_mul(height as u64)?;
            if pixels == 0 || pixels > MAX_CAPTURE_PIXELS {
                return None;
            }
            let bytes_len = usize::try_from(pixels.checked_mul(4)?).ok()?;

            let screen_dc = GetDC(null_mut());
            if screen_dc.is_null() {
                return None;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(null_mut(), screen_dc);
                return None;
            }
            let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
            if bitmap.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(null_mut(), screen_dc);
                return None;
            }
            let old = SelectObject(mem_dc, bitmap);
            let mut result = None;
            let mut bitmap_deselected = false;
            if BitBlt(
                mem_dc,
                0,
                0,
                width,
                height,
                screen_dc,
                left,
                top,
                SRCCOPY | CAPTUREBLT,
            ) != 0
            {
                if !old.is_null() {
                    SelectObject(mem_dc, old);
                    bitmap_deselected = true;
                }
                let mut info = BitmapInfo {
                    bmi_header: BitmapInfoHeader {
                        bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                        bi_width: width,
                        bi_height: -height,
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: BI_RGB,
                        bi_size_image: bytes_len as u32,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    },
                    bmi_colors: [0],
                };
                let mut buffer = vec![0u8; bytes_len];
                let lines = GetDIBits(
                    mem_dc,
                    bitmap,
                    0,
                    height as u32,
                    buffer.as_mut_ptr().cast::<c_void>(),
                    &mut info,
                    DIB_RGB_COLORS,
                );
                if lines == height {
                    for pixel in buffer.chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                        pixel[3] = 255;
                    }
                    result = Some(ScreenImage {
                        width: width as u32,
                        height: height as u32,
                        left,
                        top,
                        rgba: buffer,
                    });
                }
            }
            if !old.is_null() && !bitmap_deselected {
                SelectObject(mem_dc, old);
            }
            DeleteObject(bitmap);
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            result
        }
    }

    fn global_bytes(bytes: &[u8]) -> Option<*mut c_void> {
        // SAFETY: The allocation is owned by the caller until SetClipboardData or GlobalFree.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if memory.is_null() {
                return None;
            }
            let pointer = GlobalLock(memory);
            if pointer.is_null() {
                GlobalFree(memory);
                return None;
            }
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                pointer.cast_mut().cast::<u8>(),
                bytes.len(),
            );
            GlobalUnlock(memory);
            Some(memory)
        }
    }

    fn set_format(format: u32, bytes: &[u8]) -> bool {
        let Some(memory) = global_bytes(bytes) else {
            return false;
        };
        // SAFETY: `memory` is a movable global allocation owned by this thread;
        // ownership transfers to the clipboard on success.
        unsafe {
            if SetClipboardData(format, memory).is_null() {
                GlobalFree(memory);
                false
            } else {
                true
            }
        }
    }

    pub(super) fn copy_image_to_clipboard(
        png: &[u8],
        image: &RgbaImage,
        owner_hwnd: usize,
    ) -> bool {
        let owner = owner_hwnd as *mut c_void;
        if owner.is_null() {
            return false;
        }
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 || width > 32768 || height > 32768 {
            return false;
        }
        let header_size = std::mem::size_of::<BitmapInfoHeader>() as u32;
        let Some(pixel_bytes) = (width as u64)
            .checked_mul(height as u64)
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| usize::try_from(n).ok())
        else {
            return false;
        };
        let Some(total_size) = pixel_bytes.checked_add(header_size as usize) else {
            return false;
        };
        let mut dib = Vec::with_capacity(total_size);
        dib.extend_from_slice(&header_size.to_le_bytes());
        dib.extend_from_slice(&(width as i32).to_le_bytes());
        dib.extend_from_slice(&(height as i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&BI_RGB.to_le_bytes());
        dib.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        for y in (0..height).rev() {
            for x in 0..width {
                let pixel = image.get_pixel(x, y);
                dib.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
        }

        // SAFETY: Clipboard access and ownership transfer follow the Win32 clipboard contract.
        unsafe {
            let png_format = RegisterClipboardFormatA(b"PNG\0".as_ptr());
            if OpenClipboard(owner) == 0 {
                return false;
            }
            if EmptyClipboard() == 0 {
                CloseClipboard();
                return false;
            }
            let mut ok = set_format(CF_DIB, &dib);
            if png_format != 0 && !png.is_empty() {
                ok = set_format(png_format, png) || ok;
            }
            CloseClipboard();
            ok
        }
    }
}
