//! Native Windows 11 WinRT Toast Notifications with rounded avatar and inline Quick Reply (#288).
//!
//! Uses Microsoft's first-party `windows` WinRT bindings (`ToastNotificationManager`, `XmlDocument`)
//! directly in-process with zero PowerShell invocations (satisfies repository invariant R8).
//! Integrates with Windows 11 Notification Center, respects Do Not Disturb / Focus Assist, and
//! routes toast clicks and inline Quick Replies back to `ZaloGuiApp`.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Explicit Application User Model ID registered for `ctdozlite` on Windows.
pub const APP_USER_MODEL_ID: &str = "ctdozlite.Desktop.App";
/// Input element ID used for inline Quick Reply inside the Toast XML template.
pub const TOAST_REPLY_INPUT_ID: &str = "reply";
const MAX_PENDING_TOAST_ACTIONS: usize = 32;

/// Request payload for displaying a native Windows 11 chat toast notification.
#[derive(Debug, Clone)]
pub struct ToastRequest {
    pub thread_id: String,
    pub title: String,
    pub body: String,
    /// Optional path to a cached local image file for the rounded sender avatar.
    pub avatar_path: Option<String>,
    /// True when App Lock or hidden-chat PIN protection requires hiding sensitive content
    /// and disabling inline Quick Reply.
    pub masked: bool,
    /// Enable the inline Quick Reply input box + Send button (ignored when `masked` is true).
    pub allow_quick_reply: bool,
}

/// User interaction delivered from a Windows 11 Toast Notification callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastAction {
    /// User clicked the toast body to open/focus the conversation.
    OpenThread { thread_id: String },
    /// User typed a reply into the inline Quick Reply box and clicked Send.
    QuickReply { thread_id: String, text: String },
}

static PENDING_ACTIONS: OnceLock<Mutex<VecDeque<ToastAction>>> = OnceLock::new();
static WAKEUP_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

fn action_queue() -> &'static Mutex<VecDeque<ToastAction>> {
    PENDING_ACTIONS.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Register a UI wakeup callback (e.g. `egui::Context::request_repaint`) invoked whenever a
/// Windows Toast activation arrives so parked/idle windows process Quick Replies immediately.
pub fn register_wakeup(cb: Box<dyn Fn() + Send + Sync>) {
    let _ = WAKEUP_CALLBACK.set(cb);
}

/// Enqueue a toast activation action (bounded to avoid unbounded growth if the UI is paused).
pub fn push_toast_action(action: ToastAction) {
    if let Ok(mut q) = action_queue().lock() {
        while q.len() >= MAX_PENDING_TOAST_ACTIONS {
            q.pop_front();
        }
        q.push_back(action);
    }
    if let Some(wake) = WAKEUP_CALLBACK.get() {
        wake();
    }
}

/// Drain all pending Windows Toast actions for the GUI event loop.
pub fn take_pending_actions() -> Vec<ToastAction> {
    if let Ok(mut q) = action_queue().lock() {
        q.drain(..).collect()
    } else {
        Vec::new()
    }
}

/// Escape XML special characters so arbitrary message text or file paths can never break Toast XML.
#[must_use]
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && c != '\n' && c != '\r' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Parse activation `arguments` and optional inline `reply` text into a [`ToastAction`].
#[must_use]
pub fn parse_toast_activation(arguments: &str, reply_text: Option<&str>) -> Option<ToastAction> {
    let trimmed = arguments.trim();
    if let Some(tid) = trimmed.strip_prefix("reply:") {
        let tid = tid.trim();
        let reply = reply_text.map(str::trim).unwrap_or("");
        if !tid.is_empty() && !reply.is_empty() {
            return Some(ToastAction::QuickReply {
                thread_id: tid.to_string(),
                text: reply.to_string(),
            });
        }
        if !tid.is_empty() {
            return Some(ToastAction::OpenThread {
                thread_id: tid.to_string(),
            });
        }
        return None;
    }
    if let Some(tid) = trimmed.strip_prefix("open:") {
        let tid = tid.trim();
        if !tid.is_empty() {
            return Some(ToastAction::OpenThread {
                thread_id: tid.to_string(),
            });
        }
    }
    None
}

/// Normalize a local filesystem path (including Windows `\\?\` verbatim paths) into a valid `file:///` URI.
#[must_use]
pub fn path_to_file_uri(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("file:///") {
        return trimmed.to_string();
    }
    let stripped = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix("//?/"))
        .unwrap_or(trimmed);
    let normalized = stripped.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 16);
    for ch in normalized.trim_start_matches('/').chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            ' ' => encoded.push_str("%20"),
            '#' => encoded.push_str("%23"),
            '?' => encoded.push_str("%3F"),
            c => encoded.push(c),
        }
    }
    format!("file:///{encoded}")
}

/// Ensure the embedded `ctdozlite` PNG icon exists on disk and return its absolute local path.
#[cfg(target_os = "windows")]
fn ensure_toast_app_icon_path() -> Option<String> {
    const ICON_PNG: &[u8] = include_bytes!("assets/app_icon.png");
    let path = std::env::temp_dir().join("ctdozlite_toast_icon.png");
    let needs_write = std::fs::metadata(&path)
        .map(|m| m.len() != ICON_PNG.len() as u64)
        .unwrap_or(true);
    if needs_write {
        let _ = std::fs::write(&path, ICON_PNG);
    }
    if !path.is_file() {
        return None;
    }
    let abs = path
        .canonicalize()
        .or_else(|_| std::path::absolute(&path))
        .unwrap_or(path);
    let s = abs.to_string_lossy();
    Some(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

/// Map the first meaningful character of `title` to an uppercase ASCII glyph (`A`-`Z`, `0`-`9`).
fn initial_ascii_glyph(title: &str) -> char {
    let ch = title
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .unwrap_or('Z');
    match ch.to_uppercase().next().unwrap_or('Z') {
        'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ'
        | 'Ẩ' | 'Ẫ' | 'Ậ' => 'A',
        'Đ' => 'D',
        'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'E',
        'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
        'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ'
        | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
        'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'U',
        'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
        c if c.is_ascii_alphanumeric() => c,
        _ => 'Z',
    }
}

/// Compact 5x7 monochrome bitmap glyphs for letter-avatar fallback when a sender has no photo.
fn letter_glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' | '0' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
    }
}

/// Generate and cache a 64x64 circular letter-avatar PNG in the OS temp directory when a sender
/// has no downloaded photo avatar, matching `ctdozlite`'s in-app letter avatars.
#[cfg(target_os = "windows")]
fn ensure_letter_avatar_png(title: &str) -> Option<String> {
    const PALETTE: [(u8, u8, u8); 6] = [
        (206, 86, 74),
        (59, 130, 246),
        (16, 185, 129),
        (245, 158, 11),
        (139, 92, 246),
        (236, 72, 153),
    ];
    let ch = initial_ascii_glyph(title);
    let color_idx = title
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize))
        % PALETTE.len();
    let path = std::env::temp_dir().join(format!("ctdozlite_toast_letter_{ch}_{color_idx}.png"));
    if !path.is_file() {
        let size = 64u32;
        let (r, g, b) = PALETTE[color_idx];
        let mut img = image::RgbaImage::from_pixel(size, size, image::Rgba([r, g, b, 255]));
        let rows = letter_glyph_5x7(ch);
        let scale = 4u32;
        let ox = (size - 5 * scale) / 2;
        let oy = (size - 7 * scale) / 2;
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        img.put_pixel(
                            ox + rx * scale + sx,
                            oy + (ry as u32) * scale + sy,
                            image::Rgba([255, 255, 255, 255]),
                        );
                    }
                }
            }
        }
        let _ = img.save(&path);
    }
    if !path.is_file() {
        return None;
    }
    let abs = path
        .canonicalize()
        .or_else(|_| std::path::absolute(&path))
        .unwrap_or(path);
    let s = abs.to_string_lossy();
    Some(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

/// Build a Windows 11 Toast XML payload with optional rounded avatar and inline Quick Reply.
#[must_use]
pub fn build_toast_xml(req: &ToastRequest) -> String {
    let title = escape_xml(req.title.trim());
    let body = escape_xml(req.body.trim());
    let launch_arg = if req.thread_id.trim().is_empty() {
        String::new()
    } else {
        format!(" launch=\"{}\"", escape_xml(&format!("open:{}", req.thread_id.trim())))
    };

    let avatar_tag = if !req.masked {
        req.avatar_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && Path::new(p).is_file())
            .map(|p| {
                let uri = path_to_file_uri(p);
                format!(
                    "<image placement=\"appLogoOverride\" hint-crop=\"circle\" src=\"{}\"/>",
                    escape_xml(&uri)
                )
            })
            .unwrap_or_default()
    } else {
        String::new()
    };

    let actions_block = if !req.masked && req.allow_quick_reply && !req.thread_id.trim().is_empty() {
        let reply_arg = escape_xml(&format!("reply:{}", req.thread_id.trim()));
        format!(
            "<actions>\
               <input id=\"{TOAST_REPLY_INPUT_ID}\" type=\"text\" placeHolderContent=\"Trả lời nhanh...\"/>\
               <action content=\"Gửi\" activationType=\"foreground\" arguments=\"{reply_arg}\" hint-inputId=\"{TOAST_REPLY_INPUT_ID}\"/>\
             </actions>"
        )
    } else {
        String::new()
    };

    format!(
        "<toast{launch_arg}>\
           <visual>\
             <binding template=\"ToastGeneric\">\
               {avatar_tag}\
               <text hint-maxLines=\"1\">{title}</text>\
               <text hint-maxLines=\"3\">{body}</text>\
               <text placement=\"attribution\">Zalo · Tin nhắn mới</text>\
             </binding>\
           </visual>\
           {actions_block}\
           <audio silent=\"true\"/>\
         </toast>"
    )
}

/// Register `ctdozlite.App` in `HKCU\Software\Classes\AppUserModelId\` and bind it to the
/// current process so portable `.exe` builds can post Windows 11 Toast Notifications without admin rights.
#[cfg(target_os = "windows")]
pub fn init_aumid() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        use windows::core::{HSTRING, PCWSTR};
        use windows::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ,
        };
        use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

        let aumid = HSTRING::from(APP_USER_MODEL_ID);
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(aumid.as_ptr()));

            let subkey = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"));
            let mut hkey = HKEY::default();
            if RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey).is_ok() {
                let set_sz = |key_name: &str, val: &str| {
                    let k = HSTRING::from(key_name);
                    let mut wide: Vec<u16> = val.encode_utf16().collect();
                    wide.push(0);
                    let bytes =
                        std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                    let _ = RegSetValueExW(hkey, PCWSTR(k.as_ptr()), Some(0), REG_SZ, Some(bytes));
                };
                set_sz("DisplayName", "ctdozlite");
                set_sz("IconBackgroundColor", "00000000");
                if let Some(icon_path) = ensure_toast_app_icon_path() {
                    set_sz("IconUri", &icon_path);
                }
                let _ = RegCloseKey(hkey);
            }
        }
    });
}

/// No-op on non-Windows platforms.
#[cfg(not(target_os = "windows"))]
pub fn init_aumid() {}

/// Show a native Windows 11 Toast Notification asynchronously on a dedicated background thread
/// (pre-warmed `ToastNotifier` so posting never stalls the GUI event loop).
#[cfg(target_os = "windows")]
pub fn show_chat_toast(req: &ToastRequest) -> Result<(), String> {
    use std::sync::mpsc;

    static TOAST_TX: OnceLock<mpsc::Sender<ToastRequest>> = OnceLock::new();
    let tx = TOAST_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<ToastRequest>();
        let _ = std::thread::Builder::new()
            .name("ctdozlite-win-toast".to_string())
            .spawn(move || {
                init_aumid();
                let mut cached_notifier: Option<windows::UI::Notifications::ToastNotifier> = None;
                while let Ok(req) = rx.recv() {
                    let _ = post_toast_sync(&req, &mut cached_notifier);
                }
            });
        tx
    });
    tx.send(req.clone())
        .map_err(|e| format!("Toast worker channel closed: {e}"))
}

#[cfg(target_os = "windows")]
fn post_toast_sync(
    req: &ToastRequest,
    cached_notifier: &mut Option<windows::UI::Notifications::ToastNotifier>,
) -> Result<(), String> {
    use windows::core::{Interface, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::{IPropertyValue, TypedEventHandler};
    use windows::UI::Notifications::{
        ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
    };

    let mut effective = req.clone();
    if !effective.masked && effective.avatar_path.is_none() {
        effective.avatar_path = ensure_letter_avatar_png(&effective.title);
    }
    let xml_str = build_toast_xml(&effective);
    let doc = XmlDocument::new().map_err(|e| format!("XmlDocument::new failed: {e}"))?;
    doc.LoadXml(&HSTRING::from(xml_str))
        .map_err(|e| format!("XmlDocument::LoadXml failed: {e}"))?;

    let toast = ToastNotification::CreateToastNotification(&doc)
        .map_err(|e| format!("CreateToastNotification failed: {e}"))?;

    let handler = TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(
        |_sender, args| {
            if let Some(insp) = args.as_ref() {
                if let Ok(act_args) = insp.cast::<ToastActivatedEventArgs>() {
                    let arg_str = act_args
                        .Arguments()
                        .map(|h| h.to_string_lossy())
                        .unwrap_or_default();
                    let reply_str = act_args.UserInput().ok().and_then(|inputs| {
                        let key = HSTRING::from(TOAST_REPLY_INPUT_ID);
                        let val = inputs.Lookup(&key).ok()?;
                        let pv = val.cast::<IPropertyValue>().ok()?;
                        pv.GetString().ok().map(|h| h.to_string_lossy())
                    });
                    if let Some(action) = parse_toast_activation(&arg_str, reply_str.as_deref()) {
                        push_toast_action(action);
                    }
                }
            }
            Ok(())
        },
    );
    let _ = toast.Activated(&handler);

    if cached_notifier.is_none() {
        *cached_notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
            APP_USER_MODEL_ID,
        ))
        .ok();
    }
    let Some(notifier) = cached_notifier.as_ref() else {
        return Err("CreateToastNotifierWithId failed".to_string());
    };
    if let Err(e) = notifier.Show(&toast) {
        *cached_notifier = None;
        return Err(format!("ToastNotifier::Show failed: {e}"));
    }
    Ok(())
}

/// Unsupported on non-Windows platforms.
#[cfg(not(target_os = "windows"))]
pub fn show_chat_toast(_req: &ToastRequest) -> Result<(), String> {
    Err("Windows Toast Notifications are only available on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_to_file_uri_strips_windows_verbatim_prefix() {
        assert_eq!(
            path_to_file_uri(r"\\?\F:\CODE\zalo\avt_123.png"),
            "file:///F:/CODE/zalo/avt_123.png"
        );
        assert_eq!(
            path_to_file_uri(r"C:\Users\My User\icon #1.png"),
            "file:///C:/Users/My%20User/icon%20%231.png"
        );
        assert_eq!(
            path_to_file_uri("file:///C:/already.png"),
            "file:///C:/already.png"
        );
    }

    #[test]
    fn xml_escaping_prevents_markup_injection() {
        let escaped = escape_xml("A & B <script> \"hi\" 'ok'");
        assert_eq!(escaped, "A &amp; B &lt;script&gt; &quot;hi&quot; &apos;ok&apos;");
    }

    #[test]
    fn toast_xml_includes_quick_reply_when_unmasked_and_omits_when_masked() {
        let open_req = ToastRequest {
            thread_id: "12345".to_string(),
            title: "Hoang".to_string(),
            body: "Xin chào <3".to_string(),
            avatar_path: None,
            masked: false,
            allow_quick_reply: true,
        };
        let xml = build_toast_xml(&open_req);
        assert!(xml.contains("launch=\"open:12345\""));
        assert!(xml.contains("Xin chào &lt;3"));
        assert!(xml.contains("hint-inputId=\"reply\""));
        assert!(xml.contains("arguments=\"reply:12345\""));
        assert!(xml.contains("<audio silent=\"true\"/>"));

        let masked_req = ToastRequest {
            masked: true,
            ..open_req
        };
        let masked_xml = build_toast_xml(&masked_req);
        assert!(!masked_xml.contains("<actions>"));
        assert!(!masked_xml.contains("appLogoOverride"));
    }

    #[test]
    fn parse_activation_routes_quick_reply_and_open_thread() {
        assert_eq!(
            parse_toast_activation("reply:987", Some("  Ok bạn nhé!  ")),
            Some(ToastAction::QuickReply {
                thread_id: "987".to_string(),
                text: "Ok bạn nhé!".to_string(),
            })
        );
        assert_eq!(
            parse_toast_activation("reply:987", Some("   ")),
            Some(ToastAction::OpenThread {
                thread_id: "987".to_string(),
            })
        );
        assert_eq!(
            parse_toast_activation("open:987", None),
            Some(ToastAction::OpenThread {
                thread_id: "987".to_string(),
            })
        );
        assert_eq!(parse_toast_activation("", None), None);
    }
}
