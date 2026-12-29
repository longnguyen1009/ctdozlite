use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui;
use zalo_rust::gui::{
    clamp_progress_fraction, clickable_row_with_bg, decode_image_with_fallback, decode_jxl_image,
    hd_cache_key, image_viewer_fetch_exhausted, image_viewer_wheel_zoom, load_app_icon,
    sticker_fetch_failed_once,
    load_app_icon_with_badge, run_bounded_pipe_command,
    toast_has_leading_icon, IMAGE_VIEWER_WHEEL_ZOOM_STEP,
};

#[test]
fn issue215_progress_fraction_is_safely_clamped_and_bars_do_not_animate_overlap() {
    assert_eq!(clamp_progress_fraction(f32::NAN), 0.0);
    assert_eq!(clamp_progress_fraction(f32::INFINITY), 0.0);
    assert_eq!(clamp_progress_fraction(-0.5), 0.0);
    assert!((clamp_progress_fraction(0.37) - 0.37).abs() < 1e-6);
    assert_eq!(clamp_progress_fraction(1.5), 1.0);

    let modals_src = include_str!("../src/gui/modals.rs");
    assert!(
        !modals_src.contains(".animate(true)"),
        "ProgressBar spinner animation overlaps overlay text (#215)"
    );
}

#[test]
fn issue216_toast_leading_icon_detection_prevents_double_dot_and_protruding_bar_removed() {
    assert!(toast_has_leading_icon(
        "✅ Bạn đang sử dụng phiên bản mới nhất (v0.1.4)"
    ));
    assert!(toast_has_leading_icon("  ⚠️ Lỗi kết nối"));
    assert!(toast_has_leading_icon("⏳ Đang tải bản cập nhật…"));
    assert!(toast_has_leading_icon("\u{E001} Đã sao chép"));
    assert!(!toast_has_leading_icon("Đã bỏ ẩn trò chuyện"));
    assert!(!toast_has_leading_icon("   [Nhóm] Tin nhắn mới"));
    assert!(!toast_has_leading_icon(""));

    let modals_src = include_str!("../src/gui/modals.rs");
    assert!(
        !modals_src.contains("max_r.left() - 14.0"),
        "Protruding vertical accent bar in render_toast_overlay must stay removed (#216)"
    );
}

#[test]
fn issue218_clickable_row_label_hover_and_click_never_steals_with_text_cursor() {
    let ctx = egui::Context::default();
    let mut label_rect = egui::Rect::NOTHING;

    let mut out = ctx.run_ui(
        egui::RawInput {
            focused: true,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                let _ = clickable_row_with_bg(ui, egui::Color32::DARK_GRAY, 26.0, |ui| {
                    let lr = ui.label("Rời nhóm");
                    label_rect = lr.rect;
                });
            });
        },
    );
    out.textures_delta.clear();
    assert_ne!(label_rect, egui::Rect::NOTHING);
    let label_center = label_rect.center();

    let mut hover_out = ctx.run_ui(
        egui::RawInput {
            focused: true,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            events: vec![egui::Event::PointerMoved(label_center)],
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                let _ = clickable_row_with_bg(ui, egui::Color32::DARK_GRAY, 26.0, |ui| {
                    ui.label("Rời nhóm");
                });
            });
        },
    );
    hover_out.textures_delta.clear();
    assert_eq!(
        hover_out.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand,
        "hovering directly over row label text must show PointingHand, not Text I-beam (#218)"
    );

    let mut clicked = false;
    for pressed in [true, false] {
        let mut click_out = ctx.run_ui(
            egui::RawInput {
                focused: true,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                events: vec![egui::Event::PointerButton {
                    pos: label_center,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let resp = clickable_row_with_bg(ui, egui::Color32::DARK_GRAY, 26.0, |ui| {
                        ui.label("Rời nhóm");
                    });
                    if resp.clicked() {
                        clicked = true;
                    }
                });
            },
        );
        click_out.textures_delta.clear();
    }
    assert!(
        clicked,
        "clicking center of label text inside row must fire row.clicked() (#218)"
    );
}

#[test]
fn issue217_image_viewer_exhausted_and_hd_key_canonicalization() {
    let mut failed = HashMap::new();
    let now = Instant::now();

    assert!(!image_viewer_fetch_exhausted(None, "", &failed));
    assert!(!image_viewer_fetch_exhausted(
        Some("hd_1"),
        "thumb_1",
        &failed
    ));

    failed.insert("thumb_1".to_string(), (2, now));
    assert!(!image_viewer_fetch_exhausted(
        Some("hd_1"),
        "thumb_1",
        &failed
    ));
    assert!(!image_viewer_fetch_exhausted(None, "thumb_1", &failed));

    failed.insert("thumb_1".to_string(), (3, now));
    assert!(image_viewer_fetch_exhausted(None, "thumb_1", &failed));
    assert!(!image_viewer_fetch_exhausted(
        Some("hd_1"),
        "thumb_1",
        &failed
    ));

    failed.insert("hd_1".to_string(), (3, now));
    assert!(image_viewer_fetch_exhausted(
        Some("hd_1"),
        "thumb_1",
        &failed
    ));

    assert_eq!(
        hd_cache_key("https://b-f12.zdn.vn/jxl/photo123.jxl?jxlstatus=1"),
        hd_cache_key("https://b-f12.zdn.vn/jpg/photo123.jpg")
    );
}

fn python_executable() -> Option<&'static str> {
    for bin in ["python", "python3"] {
        if std::process::Command::new(bin)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some(bin);
        }
    }
    None
}

#[test]
fn issue217_and_245_bounded_pipe_command_avoids_deadlock_and_kills_stalled_children() {
    let Some(py) = python_executable() else {
        return;
    };

    let payload = vec![b'X'; 262_144];
    let mut echo_cmd = std::process::Command::new(py);
    echo_cmd.args([
        "-c",
        "import sys; data = sys.stdin.buffer.read(); sys.stdout.buffer.write(data); sys.stdout.buffer.flush()",
    ]);
    let out = run_bounded_pipe_command(
        &mut echo_cmd,
        Some(&payload),
        Duration::from_secs(5),
        512 * 1024,
    )
    .expect("large duplex pipe must complete without 4KB Windows pipe deadlock");
    assert_eq!(out.len(), payload.len());
    assert_eq!(out, payload);

    let mut stall_cmd = std::process::Command::new(py);
    stall_cmd.args(["-c", "import time; time.sleep(10)"]);
    let started = Instant::now();
    let timed_out = run_bounded_pipe_command(
        &mut stall_cmd,
        None,
        Duration::from_millis(250),
        64 * 1024,
    );
    assert!(timed_out.is_none(), "stalled child must return None");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "timeout kill must reap stalled child promptly (elapsed={:?})",
        started.elapsed()
    );
}

#[test]
fn image_viewer_wheel_zooms_one_quarter_step_per_notch() {
    let notch = 40.0;
    assert_eq!(IMAGE_VIEWER_WHEEL_ZOOM_STEP, 0.25);

    // One notch in, one notch out.
    let (zoom, accum) = image_viewer_wheel_zoom(1.0, 0.0, notch, notch);
    assert_eq!((zoom, accum), (1.25, 0.0));
    let (zoom, _) = image_viewer_wheel_zoom(zoom, accum, -notch, notch);
    assert_eq!(zoom, 1.0);

    // Frames without wheel input leave the zoom alone.
    assert_eq!(image_viewer_wheel_zoom(1.5, 0.0, 0.0, notch), (1.5, 0.0));

    // Trackpad deltas add up until they make a whole notch.
    let (zoom, accum) = image_viewer_wheel_zoom(1.0, 0.0, 15.0, notch);
    assert_eq!(zoom, 1.0);
    let (zoom, accum) = image_viewer_wheel_zoom(zoom, accum, 15.0, notch);
    assert_eq!(zoom, 1.0);
    let (zoom, accum) = image_viewer_wheel_zoom(zoom, accum, 15.0, notch);
    assert_eq!(zoom, 1.25);
    assert!((accum - 0.125).abs() < 1e-6);

    // Zoom stays within 25%..800% and resets residual accumulator at the bounds.
    assert_eq!(image_viewer_wheel_zoom(0.25, -0.3, -notch, notch), (0.25, 0.0));
    assert_eq!(image_viewer_wheel_zoom(8.0, 0.3, notch * 3.0, notch), (8.0, 0.0));
}
#[test]
fn app_icon_and_unread_badge_rasterize_from_svg_while_png_remains_intact() {
    let icon = load_app_icon().expect("SVG app icon must rasterize cleanly");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);

    let px_at = |rgba: &[u8], w: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };

    // Rounded corners (`rx="116"` in 512x512) must remain transparent, not white-filled.
    assert_eq!(px_at(&icon.rgba, icon.width, 0, 0)[3], 0);

    // Top-center background must be opaque blue matching `#0072FF`.
    let bg_px = px_at(&icon.rgba, icon.width, 128, 12);
    assert_eq!(bg_px[3], 255);
    assert!(bg_px[0] < 20 && bg_px[2] > 200, "unexpected bg pixel: {bg_px:?}");

    // Center artwork must include bright white pixels and cyan accent pixels.
    let mut has_bright_white = false;
    let mut has_cyan = false;
    for y in 32..224_u32 {
        for x in 32..224_u32 {
            let [r, g, b, a] = px_at(&icon.rgba, icon.width, x, y);
            if a == 255 && r > 240 && g > 240 && b > 240 {
                has_bright_white = true;
            }
            if a == 255 && r < 30 && g > 140 && b > 220 {
                has_cyan = true;
            }
        }
    }
    assert!(has_bright_white, "expected bright white artwork in SVG logo");
    assert!(has_cyan, "expected cyan accent strokes in SVG logo");

    // Unread badge version must render at 64x64 with opaque red badge pixels in top-right quadrant.
    let badged = load_app_icon_with_badge(5).expect("SVG icon with unread badge must render");
    assert_eq!(badged.width, 64);
    assert_eq!(badged.height, 64);
    assert_eq!(badged.rgba.len(), 64 * 64 * 4);
    let has_red_badge = (0..32_u32).any(|y| {
        (32..64_u32).any(|x| {
            let [r, g, b, a] = px_at(&badged.rgba, badged.width, x, y);
            a == 255 && r > 200 && g < 80 && b < 80
        })
    });
    assert!(has_red_badge, "expected red unread badge in top-right quadrant");

    let png_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/assets/app_icon.png");
    let png_meta = std::fs::metadata(&png_path).expect("src/assets/app_icon.png must remain on disk");
    assert!(png_meta.len() > 0, "src/assets/app_icon.png must remain non-empty");
}

#[test]
fn issue432_jxl_bytes_decode_natively_without_ffmpeg_and_cache_as_png() {
    let jxl_bytes = include_bytes!("fixtures/3x3_srgb_lossy.jxl");

    // Native entry point only: no `ffmpeg` fallback can satisfy this assertion,
    // even on machines whose `ffmpeg` understands JPEG XL.
    let (native_img, native_png) =
        decode_jxl_image(jxl_bytes).expect("native JXL decoder must decode the fixture");
    assert_eq!((native_img.width(), native_img.height()), (3, 3));
    let native_png = native_png.expect("native decode must return a PNG re-encode");
    assert_eq!(&native_png[..8], b"\x89PNG\r\n\x1a\n");
    // The GUI route raises the allocation budget above the backup default;
    // a tiny budget must still be rejected by the decoder.
    assert!(zalo_rust::backup::decode_jxl_with_alloc_limit(jxl_bytes, 1024).is_err());

    // Phone-size lossy photos: the 512 MiB GUI budget must decode 8 MP, 12 MP
    // and 16 MP VarDCT frames; the tighter backup-preview budget rejects 12 MP.
    let img8 =
        zalo_rust::backup::decode_jxl_with_alloc_limit(include_bytes!("fixtures/8mp_lossy.jxl"), 512 * 1024 * 1024)
            .expect("8 MP lossy JXL must decode within the GUI allocation budget");
    assert_eq!((img8.width(), img8.height()), (4000, 2000));
    let bulk12 = include_bytes!("fixtures/12mp_lossy.jxl");
    assert!(zalo_rust::backup::decode_backup_image(bulk12).is_err());
    let img12 = zalo_rust::backup::decode_jxl_with_alloc_limit(bulk12, 512 * 1024 * 1024)
        .expect("12 MP lossy JXL must decode within the GUI allocation budget");
    assert_eq!((img12.width(), img12.height()), (4000, 3000));
    let img16 =
        zalo_rust::backup::decode_jxl_with_alloc_limit(include_bytes!("fixtures/16mp_lossy.jxl"), 512 * 1024 * 1024)
            .expect("16 MP lossy JXL must decode within the GUI allocation budget");
    assert_eq!((img16.width(), img16.height()), (4000, 4000));

    // Hint says `.jxl`: pure-Rust `jxl-oxide` must decode even when no `ffmpeg`
    // binary exists on the machine (#432).
    let (img, transcoded_png) = decode_image_with_fallback(
        jxl_bytes,
        "https://b-f12.zdn.vn/jxl/photo123.jxl?jxlstatus=1",
    )
    .expect("JXL fixture must decode via the native JXL path");
    assert_eq!((img.width(), img.height()), (3, 3));

    // The transcoded payload must be a loadable PNG so the disk cache stores
    // PNG (fast re-decode on scroll-back) instead of re-decoding JXL each hit.
    let png_bytes = transcoded_png.expect("JXL decode must return a PNG re-encode for caching");
    assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n");
    let cached = image::load_from_memory(&png_bytes).expect("transcoded cache payload must be PNG");
    assert_eq!((cached.width(), cached.height()), (3, 3));

    // CDN can return JXL bytes at the converted `.jpg` URL: magic-byte
    // detection must still route to the native decoder.
    let (img_by_magic, _) =
        decode_image_with_fallback(jxl_bytes, "https://b-f12.zdn.vn/jpg/photo123.jpg")
            .expect("JXL magic bytes must decode regardless of the hint extension");
    assert_eq!((img_by_magic.width(), img_by_magic.height()), (3, 3));

    // Undecodable bytes still fail.
    assert!(decode_image_with_fallback(b"not an image", "https://example.invalid/x.jpg").is_none());

    // Fallback selection is separate from retry exhaustion: one failure is
    // enough to move the photo selector to another URL, while the failed key
    // keeps its bounded retries instead of being exhausted immediately.
    let mut failures = HashMap::new();
    assert!(!sticker_fetch_failed_once(&failures, "thumb_x"));
    failures.insert("thumb_x".to_string(), (1, Instant::now()));
    assert!(sticker_fetch_failed_once(&failures, "thumb_x"));

    let worker_src = include_str!("../src/gui/worker.rs");
    assert!(
        worker_src.contains("decode_jxl_image(bytes)"),
        "worker decode path must try the native JXL decoder (#432)"
    );
    assert!(
        !worker_src.contains("let permanent = from_network"),
        "decode failures must stay retryable; fallback selection lives in the selector (#432)"
    );
    let messages_src = include_str!("../src/gui/messages.rs");
    assert!(
        messages_src.contains("sticker_fetch_failed_once("),
        "photo selector must fall back on the first failure without exhausting retries (#432)"
    );
    assert!(
        worker_src.contains("write_cache_bytes_atomically(&cache_path, png_bytes)"),
        "cache upgrade must not truncate a valid entry on a failed write (#432)"
    );
}
