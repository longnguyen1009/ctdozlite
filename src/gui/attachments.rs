//! Composer attachment queue: native multi-file / folder pickers, clipboard file lists and
//! thumbnail preparation for the pending-attachment strip above the composer.

use std::path::{Path, PathBuf};

use eframe::egui;

/// Upper bound on queued attachments, matching the official Zalo PC composer limit.
pub const MAX_PENDING_ATTACHMENTS: usize = 50;

/// Longest edge (px) of the decoded preview kept for each queued image.
const THUMB_EDGE: u32 = 128;

/// Which native dialog the attach controls open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickMode {
    /// Multi-select dialog filtered to image types.
    Images,
    /// Multi-select dialog for any file type.
    Files,
    /// Folder dialog; every visible top-level file inside it is queued.
    Folder,
}

/// A file ready to be queued, with an optional decoded preview produced off the UI thread.
pub struct PreparedAttachment {
    pub path: PathBuf,
    /// `(width, height, thumbnail)` when the file decodes as an image.
    pub preview: Option<(u32, u32, egui::ColorImage)>,
}

/// A file waiting in the composer strip until the user presses Enter.
pub struct PendingAttachment {
    pub path: PathBuf,
    /// Original pixel size for images.
    pub dims: Option<(u32, u32)>,
    pub thumb: Option<egui::TextureHandle>,
}

/// Result of resolving a pick or paste into queueable files.
pub struct PreparedBatch {
    pub items: Vec<PreparedAttachment>,
    /// Files dropped because the batch exceeded [`MAX_PENDING_ATTACHMENTS`].
    pub truncated: usize,
}

/// Lowercase extensions sent as photos rather than generic files.
pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"))
}

pub fn is_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v"))
}

/// Still-photo types Zalo groups into an album; GIFs are sent standalone like Zalo Web.
fn is_album_photo(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp"))
}

/// For each path, its `(index, total)` slot in the album, or `None` when it is sent
/// standalone. An album forms only when at least two still photos are queued.
pub fn plan_album_slots(paths: &[PathBuf]) -> Vec<Option<(u32, u32)>> {
    let total = paths.iter().filter(|p| is_album_photo(p)).count();
    if total < 2 {
        return vec![None; paths.len()];
    }
    let total = total as u32;
    let mut next = 0u32;
    paths
        .iter()
        .map(|p| {
            is_album_photo(p).then(|| {
                let slot = next;
                next += 1;
                (slot, total)
            })
        })
        .collect()
}

/// Reorder a queue so its album photos are sent back to back, starting where the first one
/// was queued; everything else keeps its relative order. Album members must be consecutive
/// in the conversation to render as one grid, so a document or GIF queued between two photos
/// is sent right after the album instead of splitting it.
pub fn album_send_order(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    if paths.iter().filter(|p| is_album_photo(p)).count() < 2 {
        return paths;
    }
    let Some(first) = paths.iter().position(|p| is_album_photo(p)) else {
        return paths;
    };
    let (photos, others): (Vec<PathBuf>, Vec<PathBuf>) =
        paths.into_iter().partition(|p| is_album_photo(p));
    let mut others = others.into_iter();
    let mut out: Vec<PathBuf> = others.by_ref().take(first).collect();
    out.extend(photos);
    out.extend(others);
    out
}

/// Split a Win32 `GetOpenFileNameW` multi-select buffer into absolute paths.
///
/// With `OFN_ALLOWMULTISELECT | OFN_EXPLORER` the buffer is either one full path
/// (`C:\a\b.png\0\0`) or the directory followed by bare names (`C:\a\0b.png\0c.png\0\0`).
/// Only the Win32 dialog produces this format; tests exercise it on every platform.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_multiselect_buffer(buf: &[u16]) -> Vec<PathBuf> {
    let mut parts: Vec<String> = Vec::new();
    for chunk in buf.split(|&c| c == 0) {
        if chunk.is_empty() {
            break;
        }
        parts.push(String::from_utf16_lossy(chunk));
    }
    match parts.len() {
        0 => Vec::new(),
        1 => vec![PathBuf::from(parts.remove(0))],
        _ => {
            let dir = PathBuf::from(parts.remove(0));
            parts.into_iter().map(|name| dir.join(name)).collect()
        }
    }
}

/// Split newline-separated dialog output (zenity, kdialog, osascript) into paths.
#[cfg_attr(windows, allow(dead_code))]
pub fn parse_line_paths(stdout: &str) -> Vec<PathBuf> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Parse a `text/uri-list` clipboard payload into local file paths, skipping comments,
/// non-`file://` URIs and undecodable entries.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn parse_uri_list(payload: &str) -> Vec<PathBuf> {
    payload
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("file://"))
        .map(|rest| {
            // `file://host/path` → drop the authority; `file:///path` has an empty one.
            match rest.find('/') {
                Some(idx) => &rest[idx..],
                None => rest,
            }
        })
        .filter_map(percent_decode)
        .map(PathBuf::from)
        .collect()
}

/// Decode `%XX` escapes in a URI path; `None` on a malformed escape or non-UTF-8 result.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// List the visible, non-empty regular files directly inside `dir`, sorted by name
/// (case-insensitive). Subfolders are not descended into.
///
/// # Errors
/// Returns an error when `dir` cannot be read.
pub fn list_folder_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let hidden_name = entry.file_name().to_string_lossy().starts_with('.');
        if hidden_name {
            continue;
        }
        // `fs::metadata` follows symlinks so linked files are included like Explorer does.
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || is_os_hidden(&meta) {
            continue;
        }
        files.push(path);
    }
    files.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    Ok(files)
}

/// Whether Explorer hides this entry (hidden or system attribute).
#[cfg(windows)]
fn is_os_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
}

/// Unix has no hidden attribute; dot-files are filtered by name instead.
#[cfg(not(windows))]
fn is_os_hidden(_meta: &std::fs::Metadata) -> bool {
    false
}

/// Append `incoming` to `queue`, skipping paths already queued and anything beyond
/// `capacity`. Returns `(added, rejected)`.
pub fn merge_into_queue(
    queue: &mut Vec<PathBuf>,
    incoming: Vec<PathBuf>,
    capacity: usize,
) -> (usize, usize) {
    let mut added = 0;
    let mut rejected = 0;
    for path in incoming {
        if queue.contains(&path) {
            continue;
        }
        if queue.len() >= capacity {
            rejected += 1;
            continue;
        }
        queue.push(path);
        added += 1;
    }
    (added, rejected)
}

/// Maximum longest-edge dimension used when decoding a pending image preview for zoom inspection.
pub const MAX_PREVIEW_EDGE: u32 = 2560;

/// Decode a full-resolution preview image (aspect-ratio-preserving, capped at
/// [`MAX_PREVIEW_EDGE`] px on the longest edge) for zooming a pending composer attachment
/// in [`super::ImageViewerModal`].
pub fn decode_full_preview_image(path: &Path) -> Option<egui::ColorImage> {
    if !is_image_path(path) {
        return None;
    }
    let img = image::open(path).ok()?;
    let scaled = if img.width() > MAX_PREVIEW_EDGE || img.height() > MAX_PREVIEW_EDGE {
        img.thumbnail(MAX_PREVIEW_EDGE, MAX_PREVIEW_EDGE)
    } else {
        img
    };
    let rgba = scaled.to_rgba8();
    let (fw, fh) = rgba.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [fw as usize, fh as usize],
        rgba.as_raw(),
    ))
}

/// Decode a small preview for image files; other files return `None`.
pub fn prepare_one(path: PathBuf) -> PreparedAttachment {
    let preview = if is_image_path(&path) {
        image::open(&path).ok().map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let thumb = if w > THUMB_EDGE || h > THUMB_EDGE {
                image::imageops::thumbnail(&rgba, THUMB_EDGE, THUMB_EDGE)
            } else {
                rgba
            };
            let (tw, th) = thumb.dimensions();
            let col = egui::ColorImage::from_rgba_unmultiplied(
                [tw as usize, th as usize],
                thumb.as_raw(),
            );
            (w, h, col)
        })
    } else {
        None
    };
    PreparedAttachment { path, preview }
}

/// Resolve paths into a capped batch with previews. Blocking: call from a worker thread.
pub fn prepare_batch(paths: Vec<PathBuf>) -> PreparedBatch {
    let truncated = paths.len().saturating_sub(MAX_PENDING_ATTACHMENTS);
    let items = paths
        .into_iter()
        .take(MAX_PENDING_ATTACHMENTS)
        .map(prepare_one)
        .collect();
    PreparedBatch { items, truncated }
}

/// Open the native dialog for `mode`. Returns `None` when the user cancels; a chosen
/// folder with no eligible files yields `Some(vec![])`. Blocking: call from a worker thread.
pub fn pick_attachments(mode: PickMode) -> Option<Vec<PathBuf>> {
    let picked = match mode {
        PickMode::Images => pick_native_files(true, true),
        PickMode::Files => pick_native_files(false, true),
        PickMode::Folder => {
            let dir = pick_native_folder()?;
            return Some(list_folder_files(&dir).unwrap_or_else(|e| {
                crate::logger::log_error("gui::pick_folder", &format!("{}: {e}", dir.display()));
                Vec::new()
            }));
        }
    };
    (!picked.is_empty()).then_some(picked)
}

/// Sanitize an untrusted attachment display name into a safe bare filename for Save As dialogs.
fn sanitize_save_basename(raw: &str) -> String {
    let leaf = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    let cleaned: String = leaf
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_start_matches(['.', '-', ' ']).trim();
    if trimmed.is_empty() {
        "file".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Native OS Save As dialog returning the chosen destination file path (`None` on cancel).
pub fn pick_save_file_path(default_name: &str) -> Option<PathBuf> {
    let safe_name = sanitize_save_basename(default_name);
    pick_native_save_file(&safe_name)
}

/// Single-file native dialog for settings flows (history import). Blocking.
pub fn pick_single_file() -> Option<PathBuf> {
    pick_native_files(false, false).into_iter().next()
}

/// Copied files on the clipboard (Explorer / Finder / file managers), in clipboard order.
pub fn read_clipboard_file_list() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        win::clipboard_hdrop_paths()
    }
    #[cfg(target_os = "macos")]
    {
        // Finder puts every copied file on the pasteboard as an NSURL; JXA reads them all.
        let script = "ObjC.import('AppKit');\
            var pb = $.NSPasteboard.generalPasteboard;\
            var urls = pb.readObjectsForClassesOptions($([$.NSURL]), $({}));\
            var out = [];\
            if (urls) { for (var i = 0; i < urls.count; i++) {\
              var u = urls.objectAtIndex(i); if (u.isFileURL) out.push(ObjC.unwrap(u.path)); } }\
            out.join('\\n');";
        std::process::Command::new("osascript")
            .args(["-l", "JavaScript", "-e", script])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| parse_line_paths(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.is_file())
            .collect()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if has_wayland {
            let mut cmd = std::process::Command::new("wl-paste");
            cmd.args(["--no-newline", "--type", "text/uri-list"]);
            if let Ok(out) = crate::clipboard_dib::run_clipboard_command_bounded(
                &mut cmd,
                None,
                crate::clipboard_dib::CLIPBOARD_CMD_TIMEOUT,
                2 * 1024 * 1024,
            ) {
                let paths: Vec<PathBuf> = parse_uri_list(&String::from_utf8_lossy(&out))
                    .into_iter()
                    .filter(|p| p.is_file())
                    .collect();
                if !paths.is_empty() {
                    return paths;
                }
            }
        }
        let mut targets_cmd = std::process::Command::new("xclip");
        targets_cmd.args(["-selection", "clipboard", "-o", "-t", "TARGETS"]);
        if let Ok(targets_bytes) = crate::clipboard_dib::run_clipboard_command_bounded(
            &mut targets_cmd,
            None,
            crate::clipboard_dib::CLIPBOARD_CMD_TIMEOUT,
            64 * 1024,
        ) {
            let targets = String::from_utf8_lossy(&targets_bytes);
            if crate::clipboard_dib::x11_targets_advertise_uri_list(&targets) {
                let mut uri_cmd = std::process::Command::new("xclip");
                uri_cmd.args(["-selection", "clipboard", "-t", "text/uri-list", "-o"]);
                if let Ok(out) = crate::clipboard_dib::run_clipboard_command_bounded(
                    &mut uri_cmd,
                    None,
                    crate::clipboard_dib::CLIPBOARD_CMD_TIMEOUT,
                    2 * 1024 * 1024,
                ) {
                    let paths: Vec<PathBuf> = parse_uri_list(&String::from_utf8_lossy(&out))
                        .into_iter()
                        .filter(|p| p.is_file())
                        .collect();
                    if !paths.is_empty() {
                        return paths;
                    }
                }
            }
        }
        Vec::new()
    }
}

/// Encode `raw_bytes` into PNG + 32-bit DIB and place the image on the OS clipboard.
/// Blocking on clipboard IPC / helper processes: call from a background thread.
pub(super) fn write_image_bytes_to_clipboard(raw_bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let (png_bytes, dib_bytes) =
            crate::clipboard_dib::encode_image_bytes_for_clipboard(raw_bytes)
                .map_err(|e| e.to_string())?;
        win::write_clipboard_image(&png_bytes, &dib_bytes)
    }
    #[cfg(target_os = "macos")]
    {
        let (png_bytes, _dib_bytes) =
            crate::clipboard_dib::encode_image_bytes_for_clipboard(raw_bytes)
                .map_err(|e| e.to_string())?;
        write_macos_clipboard_png(&png_bytes)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let (png_bytes, _dib_bytes) =
            crate::clipboard_dib::encode_image_bytes_for_clipboard(raw_bytes)
                .map_err(|e| e.to_string())?;
        write_linux_clipboard_png(&png_bytes)
    }
}

#[cfg(target_os = "macos")]
fn write_macos_clipboard_png(png_bytes: &[u8]) -> Result<(), String> {
    static CLIP_COPY_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = CLIP_COPY_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!(
        "ctdozlite_clip_copy_{}_{now_ms}_{seq}.png",
        std::process::id()
    ));
    std::fs::write(&tmp, png_bytes)
        .map_err(|e| format!("Không thể tạo tệp tạm để sao chép ảnh: {e}"))?;

    let path_literal = serde_json::to_string(&tmp.to_string_lossy().as_ref())
        .map_err(|e| format!("Đường dẫn tệp tạm không hợp lệ: {e}"))?;
    let script = format!(
        "ObjC.import('AppKit');\
        var data = $.NSData.dataWithContentsOfFile({path_literal});\
        if (!data || data.isNil()) {{ throw new Error('Không thể đọc tệp PNG tạm'); }}\
        var pb = $.NSPasteboard.generalPasteboard;\
        pb.clearContents();\
        if (!pb.setDataForType(data, $.NSPasteboardTypePNG)) {{ throw new Error('NSPasteboard từ chối PNG'); }}"
    );
    let output = std::process::Command::new("osascript")
        .args(["-l", "JavaScript", "-e", &script])
        .output();
    let _ = std::fs::remove_file(&tmp);

    let out = output.map_err(|e| format!("Không thể chạy osascript: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            format!("osascript trả về mã {}", out.status)
        } else {
            format!("osascript thất bại: {msg}")
        });
    }
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn write_png_via_stdin(prog: &str, args: &[&str], png_bytes: &[u8]) -> Result<(), String> {
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args);
    crate::clipboard_dib::run_clipboard_command_bounded(
        &mut cmd,
        Some(png_bytes),
        crate::clipboard_dib::CLIPBOARD_CMD_TIMEOUT,
        0,
    )
    .map(|_| ())
    .map_err(|e| format!("{prog}: {e}"))
}

#[cfg(target_os = "linux")]
fn write_x11_clipboard_png_arboard(png_bytes: &[u8]) -> Result<(), String> {
    static LINUX_X11_CLIPBOARD: std::sync::Mutex<Option<arboard::Clipboard>> =
        std::sync::Mutex::new(None);
    let rgba = image::load_from_memory(png_bytes)
        .map_err(|e| format!("arboard decode png: {e}"))?
        .into_rgba8();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let raw = rgba.into_raw();
    let mut guard = LINUX_X11_CLIPBOARD
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(
            arboard::Clipboard::new().map_err(|e| format!("arboard init: {e}"))?,
        );
    }
    if let Some(cb) = guard.as_mut() {
        let img = arboard::ImageData {
            width,
            height,
            bytes: std::borrow::Cow::Borrowed(&raw),
        };
        if cb.set_image(img).is_ok() {
            return Ok(());
        }
    }
    *guard = None;
    let mut fresh =
        arboard::Clipboard::new().map_err(|e| format!("arboard reinit: {e}"))?;
    let img = arboard::ImageData {
        width,
        height,
        bytes: std::borrow::Cow::Owned(raw),
    };
    fresh
        .set_image(img)
        .map_err(|e| format!("arboard set_image: {e}"))?;
    *guard = Some(fresh);
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn write_linux_clipboard_png(png_bytes: &[u8]) -> Result<(), String> {
    let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    if has_wayland {
        match write_png_via_stdin("wl-copy", &["--type", "image/png"], png_bytes) {
            Ok(()) => return Ok(()),
            Err(wayland_err) => {
                #[cfg(target_os = "linux")]
                if write_x11_clipboard_png_arboard(png_bytes).is_ok() {
                    return Ok(());
                }
                return write_png_via_stdin(
                    "xclip",
                    &["-selection", "clipboard", "-t", "image/png", "-i"],
                    png_bytes,
                )
                .map_err(|x11_err| {
                    format!(
                        "cần cài đặt `wl-copy` hoặc `xclip` (wl-copy: {wayland_err}; xclip: {x11_err})"
                    )
                });
            }
        }
    }
    #[cfg(target_os = "linux")]
    if write_x11_clipboard_png_arboard(png_bytes).is_ok() {
        return Ok(());
    }
    write_png_via_stdin(
        "xclip",
        &["-selection", "clipboard", "-t", "image/png", "-i"],
        png_bytes,
    )
    .map_err(|x11_err| format!("cần cài đặt `wl-copy` hoặc `xclip` ({x11_err})"))
}

/// Win32 open-file dialog; `multi` enables multi-select. Empty on cancel.
#[cfg(target_os = "windows")]
fn pick_native_files(images_only: bool, multi: bool) -> Vec<PathBuf> {
    win::open_file_dialog(images_only, multi)
}

/// Win32 folder browser; `None` on cancel.
#[cfg(target_os = "windows")]
fn pick_native_folder() -> Option<PathBuf> {
    win::browse_for_folder("Chọn thư mục")
}

/// Win32 Explorer Save As dialog; `None` on cancel.
#[cfg(target_os = "windows")]
fn pick_native_save_file(default_name: &str) -> Option<PathBuf> {
    win::save_file_dialog(default_name)
}

/// AppleScript `choose file`, optionally multi-select and image-only. Empty on cancel.
#[cfg(target_os = "macos")]
fn pick_native_files(images_only: bool, multi: bool) -> Vec<PathBuf> {
    let (prompt, of_type) = if images_only {
        (
            "Chọn hình ảnh để gửi qua Zalo",
            " of type {\"public.image\"}",
        )
    } else {
        ("Chọn tập tin đính kèm để gửi qua Zalo", "")
    };
    let multi_clause = if multi {
        " with multiple selections allowed"
    } else {
        ""
    };
    let script = format!(
        "set fs to (choose file with prompt \"{prompt}\"{of_type}{multi_clause})\n\
         if class of fs is not list then set fs to {{fs}}\n\
         set out to \"\"\n\
         repeat with f in fs\n\
         set out to out & POSIX path of f & linefeed\n\
         end repeat\n\
         return out"
    );
    run_dialog_command("osascript", &["-e", &script]).unwrap_or_default()
}

/// AppleScript `choose folder`; `None` on cancel.
#[cfg(target_os = "macos")]
fn pick_native_folder() -> Option<PathBuf> {
    run_dialog_command(
        "osascript",
        &[
            "-e",
            "POSIX path of (choose folder with prompt \"Chọn thư mục để gửi qua Zalo\")",
        ],
    )
    .unwrap_or_default()
    .into_iter()
    .next()
}

/// AppleScript `choose file name` Save As sheet; `None` on cancel.
#[cfg(target_os = "macos")]
fn pick_native_save_file(default_name: &str) -> Option<PathBuf> {
    let safe_name = default_name.replace(['"', '\\', '\n', '\r'], "_");
    let script = format!(
        "POSIX path of (choose file name with prompt \"Lưu tập tin\" default name \"{safe_name}\")"
    );
    run_dialog_command("osascript", &["-e", &script])
        .unwrap_or_default()
        .into_iter()
        .next()
}

/// zenity file dialog, falling back to kdialog when zenity is missing or cannot open.
/// Empty on cancel.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn pick_native_files(images_only: bool, multi: bool) -> Vec<PathBuf> {
    pick_files_with_helpers(run_dialog_command, images_only, multi)
}

/// zenity → kdialog file-picker dispatch over an injectable helper runner. `run` returns
/// `None` when a helper could not open (try the next one) and `Some(paths)` otherwise,
/// where an empty list is a cancel and must not fall through to kdialog.
#[cfg_attr(any(target_os = "windows", target_os = "macos"), allow(dead_code))]
fn pick_files_with_helpers(
    mut run: impl FnMut(&str, &[&str]) -> Option<Vec<PathBuf>>,
    images_only: bool,
    multi: bool,
) -> Vec<PathBuf> {
    let mut zenity_args = vec!["--file-selection"];
    if multi {
        zenity_args.extend(["--multiple", "--separator=\n"]);
    }
    if images_only {
        zenity_args.push("--file-filter=Images | *.png *.jpg *.jpeg *.webp *.gif *.bmp");
    }
    // Fall back to kdialog only when zenity is missing or cannot open, never after a cancel.
    if let Some(picked) = run("zenity", &zenity_args) {
        return picked;
    }
    let mut kdialog_args = vec!["--getopenfilename"];
    if multi || images_only {
        // kdialog takes the start dir before the filter; "." keeps its default location.
        kdialog_args.push(".");
    }
    if images_only {
        kdialog_args.push("*.png *.jpg *.jpeg *.webp *.gif *.bmp|Images");
    }
    if multi {
        kdialog_args.extend(["--multiple", "--separate-output"]);
    }
    match run("kdialog", &kdialog_args) {
        Some(picked) => picked,
        None => {
            crate::logger::log_error(
                "gui::file_dialog",
                "Không mở được hộp thoại chọn tệp: thiếu zenity và kdialog. Hãy cài đặt một trong hai gói (ví dụ: sudo apt install zenity).",
            );
            Vec::new()
        }
    }
}

/// zenity directory dialog, falling back to kdialog; `None` on cancel.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn pick_native_folder() -> Option<PathBuf> {
    run_dialog_command("zenity", &["--file-selection", "--directory"])
        .or_else(|| run_dialog_command("kdialog", &["--getexistingdirectory"]))?
        .into_iter()
        .next()
}

/// zenity Save As dialog, falling back to kdialog; `None` on cancel.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn pick_native_save_file(default_name: &str) -> Option<PathBuf> {
    let fn_arg = format!("--filename={default_name}");
    run_dialog_command(
        "zenity",
        &["--file-selection", "--save", "--confirm-overwrite", &fn_arg],
    )
    .or_else(|| run_dialog_command("kdialog", &["--getsavefilename", "--", default_name]))?
    .into_iter()
    .next()
}

/// Run a dialog helper and parse the chosen paths. `None` means the helper is missing or
/// could not open (try another helper); `Some(empty)` means the user cancelled.
#[cfg(not(target_os = "windows"))]
fn run_dialog_command(prog: &str, args: &[&str]) -> Option<Vec<PathBuf>> {
    match std::process::Command::new(prog).args(args).output() {
        Ok(out) if out.status.success() => {
            Some(parse_line_paths(&String::from_utf8_lossy(&out.stdout)))
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if dialog_failed_to_open(out.status.code(), &stderr) {
                crate::logger::log_error(
                    "gui::file_dialog",
                    &format!("{prog} failed ({:?}): {}", out.status.code(), stderr.trim()),
                );
                None
            } else {
                Some(Vec::new())
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            crate::logger::log_error("gui::file_dialog", &format!("{prog}: {e} (permission denied)"));
            None
        }
        Err(e) => {
            crate::logger::log_error("gui::file_dialog", &format!("{prog}: {e}"));
            None
        }
    }
}

/// Whether a non-zero dialog exit is a failure to open rather than a cancel. zenity and
/// kdialog exit with 1 on cancel; any other code, a signal, or a display error means the
/// dialog never appeared.
#[cfg_attr(windows, allow(dead_code))]
fn dialog_failed_to_open(code: Option<i32>, stderr: &str) -> bool {
    let stderr = stderr.to_ascii_lowercase();
    const DISPLAY_ERRORS: [&str; 3] = [
        "cannot open display",
        "could not connect to display",
        // GTK's gtk_init failure text, printed by zenity before exiting with status 1.
        "failed to open display",
    ];
    code != Some(1) || DISPLAY_ERRORS.iter().any(|e| stderr.contains(e))
}

#[cfg(target_os = "windows")]
pub(super) mod win {
    use std::ffi::c_void;
    use std::path::PathBuf;

    /// Characters reserved for `GetOpenFileNameW` results: 50 long paths fit comfortably.
    const MULTISELECT_BUF_CHARS: usize = 64 * 1024;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: *const c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[repr(C)]
    struct BrowseInfoW {
        hwnd_owner: *mut c_void,
        pidl_root: *const c_void,
        psz_display_name: *mut u16,
        lpsz_title: *const u16,
        ul_flags: u32,
        lpfn: *const c_void,
        l_param: isize,
        i_image: i32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn CommDlgExtendedError() -> u32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(lpbi: *mut BrowseInfoW) -> *mut c_void;
        fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
        fn DragQueryFileW(h_drop: *mut c_void, i_file: u32, lpsz_file: *mut u16, cch: u32) -> u32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(pv: *mut c_void);
    }
    #[link(name = "user32")]
    extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
        fn RegisterClipboardFormatA(lpsz_format: *const u8) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *const u8;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    /// NUL-terminated UTF-16 for Win32 wide-string parameters.
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Show `GetOpenFileNameW` and return the chosen paths; logs dialog errors, empty on cancel.
    pub(super) fn open_file_dialog(images_only: bool, multi: bool) -> Vec<PathBuf> {
        let filter_raw = if images_only {
            "Image Files (*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp\0All Files (*.*)\0*.*\0"
        } else {
            "All Files (*.*)\0*.*\0Video & Media (*.mp4;*.mov;*.mkv;*.mp3;*.wav)\0*.mp4;*.mov;*.mkv;*.mp3;*.wav\0Documents (*.pdf;*.zip;*.docx;*.xlsx;*.txt)\0*.pdf;*.zip;*.docx;*.xlsx;*.txt\0"
        };
        let title = match (images_only, multi) {
            (true, _) => "Chọn hình ảnh để gửi qua Zalo (có thể chọn nhiều)",
            (false, true) => "Chọn tập tin đính kèm để gửi qua Zalo (có thể chọn nhiều)",
            (false, false) => "Chọn tập tin",
        };
        // `wide` appends the final NUL, giving the double-NUL the filter list requires.
        let filter_u16 = wide(filter_raw);
        let title_u16 = wide(title);
        let mut file_buf = vec![0u16; MULTISELECT_BUF_CHARS];
        const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
        const OFN_ALLOWMULTISELECT: u32 = 0x0000_0200;
        const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
        const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
        const OFN_EXPLORER: u32 = 0x0008_0000;
        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: std::ptr::null_mut(),
            h_instance: std::ptr::null_mut(),
            lpstr_filter: filter_u16.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title_u16.as_ptr(),
            flags: OFN_EXPLORER
                | (if multi { OFN_ALLOWMULTISELECT } else { 0 })
                | OFN_FILEMUSTEXIST
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: std::ptr::null(),
            l_cust_data: 0,
            lpfn_hook: std::ptr::null(),
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        // SAFETY: every pointer in `ofn` references a buffer that outlives this call.
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            // SAFETY: plain query of the thread-local common dialog error code.
            let code = unsafe { CommDlgExtendedError() };
            if code != 0 {
                crate::logger::log_error(
                    "gui::file_dialog",
                    &format!("GetOpenFileNameW failed: 0x{code:04X}"),
                );
            }
            return Vec::new();
        }
        super::parse_multiselect_buffer(&file_buf)
    }

    /// Show modern Windows Explorer `GetSaveFileNameW` dialog pre-filled with `default_name`.
    pub(super) fn save_file_dialog(default_name: &str) -> Option<PathBuf> {
        let clean_name: String = default_name
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                    || c.is_control()
                {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let ext = std::path::Path::new(&clean_name)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty() && e.len() <= 10)
            .unwrap_or("");
        let filter_raw = if !ext.is_empty() {
            format!(
                "{} (*.{ext})\0*.{ext}\0All Files (*.*)\0*.*\0",
                ext.to_ascii_uppercase()
            )
        } else {
            "All Files (*.*)\0*.*\0".to_string()
        };
        let filter_u16 = wide(&filter_raw);
        let title_u16 = wide("Lưu tập tin");
        let def_ext_u16 = if !ext.is_empty() {
            Some(wide(ext))
        } else {
            None
        };
        let mut file_buf = vec![0u16; 4096];
        let name_u16: Vec<u16> = clean_name.encode_utf16().collect();
        let copy_len = name_u16.len().min(file_buf.len().saturating_sub(1));
        file_buf[..copy_len].copy_from_slice(&name_u16[..copy_len]);

        const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
        const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
        const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
        const OFN_EXPLORER: u32 = 0x0008_0000;
        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: std::ptr::null_mut(),
            h_instance: std::ptr::null_mut(),
            lpstr_filter: filter_u16.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title_u16.as_ptr(),
            flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext_u16
                .as_ref()
                .map_or(std::ptr::null(), |v| v.as_ptr()),
            l_cust_data: 0,
            lpfn_hook: std::ptr::null(),
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetSaveFileNameW(&mut ofn) };
        if ok == 0 {
            let code = unsafe { CommDlgExtendedError() };
            if code != 0 {
                crate::logger::log_error(
                    "gui::file_dialog",
                    &format!("GetSaveFileNameW failed: 0x{code:04X}"),
                );
            }
            return None;
        }
        let nul = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
        let chosen = String::from_utf16_lossy(&file_buf[..nul]);
        if chosen.is_empty() {
            None
        } else {
            Some(PathBuf::from(chosen))
        }
    }

    /// Show `SHBrowseForFolderW` with COM initialised for this thread; `None` on cancel.
    pub(in crate::gui) fn browse_for_folder(title: &str) -> Option<PathBuf> {
        const COINIT_APARTMENTTHREADED: u32 = 0x2;
        const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
        const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
        const MAX_PATH_CHARS: usize = 260;

        // SAFETY: COM is initialised on this blocking worker thread and balanced below;
        // the PIDL is freed with CoTaskMemFree as SHBrowseForFolderW requires.
        unsafe {
            let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
            let com_ready = hr >= 0;
            let title = wide(title);
            let mut display = vec![0u16; MAX_PATH_CHARS];
            let mut bi = BrowseInfoW {
                hwnd_owner: std::ptr::null_mut(),
                pidl_root: std::ptr::null(),
                psz_display_name: display.as_mut_ptr(),
                lpsz_title: title.as_ptr(),
                ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
                lpfn: std::ptr::null(),
                l_param: 0,
                i_image: 0,
            };
            let pidl = SHBrowseForFolderW(&mut bi);
            let mut result = None;
            if !pidl.is_null() {
                let mut path_buf = vec![0u16; MAX_PATH_CHARS];
                if SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr()) != 0 {
                    let end = path_buf
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(path_buf.len());
                    if end > 0 {
                        result = Some(PathBuf::from(String::from_utf16_lossy(&path_buf[..end])));
                    }
                }
                CoTaskMemFree(pidl);
            }
            if com_ready {
                CoUninitialize();
            }
            result
        }
    }

    /// Open the Windows clipboard without sleeping on the UI thread.
    pub(in crate::gui) unsafe fn try_open_clipboard() -> bool {
        for _ in 0..32 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                return true;
            }
            std::thread::yield_now();
        }
        false
    }

    /// Every path in the clipboard's `CF_HDROP` list, in order; empty when absent or locked.
    pub(super) fn clipboard_hdrop_paths() -> Vec<PathBuf> {
        const CF_HDROP: u32 = 15;
        const QUERY_COUNT: u32 = 0xFFFF_FFFF;
        // SAFETY: the clipboard is opened and closed on this thread; DragQueryFileW copies
        // each name into an owned buffer before the handle is released.
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP) == 0 {
                return Vec::new();
            }
            if !try_open_clipboard() {
                return Vec::new();
            }
            let mut paths = Vec::new();
            let hdrop = GetClipboardData(CF_HDROP);
            if !hdrop.is_null() {
                let count = DragQueryFileW(hdrop, QUERY_COUNT, std::ptr::null_mut(), 0);
                for idx in 0..count {
                    let needed = DragQueryFileW(hdrop, idx, std::ptr::null_mut(), 0) as usize;
                    if needed == 0 {
                        continue;
                    }
                    let mut buf = vec![0u16; needed + 1];
                    let got =
                        DragQueryFileW(hdrop, idx, buf.as_mut_ptr(), buf.len() as u32) as usize;
                    if got > 0 && got <= needed {
                        paths.push(PathBuf::from(String::from_utf16_lossy(&buf[..got])));
                    }
                }
            }
            CloseClipboard();
            paths
        }
    }

    /// Allocate a `GMEM_MOVEABLE` Win32 global block and copy `data` into it.
    ///
    /// # Safety
    /// Caller owns the returned handle until `SetClipboardData` succeeds or `GlobalFree` runs.
    unsafe fn alloc_hglobal_bytes(data: &[u8]) -> Result<*mut c_void, String> {
        const GMEM_MOVEABLE: u32 = 0x0002;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if hmem.is_null() {
            return Err("Không thể cấp phát bộ nhớ tạm (GlobalAlloc)".to_string());
        }
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            GlobalFree(hmem);
            return Err("Không thể khóa bộ nhớ tạm (GlobalLock)".to_string());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast_mut(), data.len());
        GlobalUnlock(hmem);
        Ok(hmem)
    }

    /// Place both `CF_DIB` (`8`) and registered `"PNG"` formats onto the Windows clipboard.
    pub(super) fn write_clipboard_image(
        png_bytes: &[u8],
        dib_bytes: &[u8],
    ) -> Result<(), String> {
        const CF_DIB: u32 = 8;
        if png_bytes.is_empty() || dib_bytes.is_empty() {
            return Err("Dữ liệu ảnh bộ nhớ tạm trống".to_string());
        }
        // SAFETY: Clipboard is opened and always closed on this thread; `GlobalFree` runs only if
        // `SetClipboardData` fails, because Windows owns the handle once `SetClipboardData` succeeds.
        unsafe {
            let cf_png = RegisterClipboardFormatA(c"PNG".as_ptr().cast::<u8>());
            if cf_png == 0 {
                return Err("Không thể đăng ký định dạng clipboard PNG".to_string());
            }
            if !try_open_clipboard() {
                return Err("Không thể mở bộ nhớ tạm của Windows".to_string());
            }
            if EmptyClipboard() == 0 {
                CloseClipboard();
                return Err("Không thể làm trống bộ nhớ tạm".to_string());
            }

            let h_dib = match alloc_hglobal_bytes(dib_bytes) {
                Ok(h) => h,
                Err(e) => {
                    CloseClipboard();
                    return Err(e);
                }
            };
            if SetClipboardData(CF_DIB, h_dib).is_null() {
                GlobalFree(h_dib);
                CloseClipboard();
                return Err("Không thể ghi dữ liệu DIB vào bộ nhớ tạm".to_string());
            }

            let h_png = match alloc_hglobal_bytes(png_bytes) {
                Ok(h) => h,
                Err(e) => {
                    CloseClipboard();
                    return Err(e);
                }
            };
            if SetClipboardData(cf_png, h_png).is_null() {
                GlobalFree(h_png);
                CloseClipboard();
                return Err("Không thể ghi dữ liệu PNG vào bộ nhớ tạm".to_string());
            }

            CloseClipboard();
            Ok(())
        }
    }
}
