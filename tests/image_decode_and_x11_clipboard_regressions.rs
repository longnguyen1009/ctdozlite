//! Regression tests for #432 (pure-Rust JXL decode, decode fast-fail, 64 MB GPU texture LRU
//! budget, viewport-bounded media fetch) and #420 (Linux X11 clipboard TARGETS filtering and
//! bounded subprocess timeout).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect};
use zalo_rust::clipboard_dib::{
    run_clipboard_command_bounded, x11_targets_advertise_image, x11_targets_advertise_text,
    x11_targets_advertise_uri_list, CLIPBOARD_CMD_TIMEOUT,
};
use zalo_rust::gui::{
    decode_image_with_fallback, is_row_near_viewport, resolve_excel_paste_action,
    ExcelPasteAction, CHAT_MEDIA_PREFETCH_MARGIN_PX, TEXTURE_LRU_BUDGET_BYTES,
};
use zalo_rust::media_resources::ResourceLru;

#[test]
fn jxl_decodes_in_pure_rust_without_ffmpeg_transcoding() {
    let jxl_bytes = include_bytes!("fixtures/3x3_srgb_lossy.jxl");
    let decoded = decode_image_with_fallback(jxl_bytes, "https://example.invalid/photo.jxl");
    let (img, transcoded_png) = decoded.expect("pure-Rust jxl-oxide must decode valid JXL");
    assert_eq!(img.width(), 3);
    assert_eq!(img.height(), 3);
    let png = transcoded_png.expect("native JXL decode returns a PNG re-encode for the disk cache");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "cache payload must be PNG, not ffmpeg output");
}

#[test]
fn jxl_decodes_by_magic_even_without_extension_hint() {
    let jxl_bytes = include_bytes!("fixtures/3x3_srgb_lossy.jxl");
    let (img, transcoded_png) =
        decode_image_with_fallback(jxl_bytes, "https://example.invalid/media/opaque-id")
            .expect("JXL magic bytes must trigger jxl-oxide without .jxl URL suffix");
    assert_eq!((img.width(), img.height()), (3, 3));
    let png = transcoded_png.expect("native JXL decode returns a PNG re-encode for the disk cache");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn corrupt_or_unsupported_payload_fast_fails_none() {
    let corrupt_jxl = b"\xff\x0a\x00\x00\xde\xad\xbe\xef";
    assert!(decode_image_with_fallback(corrupt_jxl, "https://example.invalid/bad.jxl").is_none());
    assert!(
        decode_image_with_fallback(b"not an image at all", "https://example.invalid/bad.bin")
            .is_none()
    );
}

#[test]
fn texture_lru_budget_is_64_mb_and_retains_thumbnails_with_hd_image() {
    assert_eq!(TEXTURE_LRU_BUDGET_BYTES, 64 * 1024 * 1024);
    let mut lru = ResourceLru::new(TEXTURE_LRU_BUDGET_BYTES);
    let mut protected = HashSet::new();
    let thumb_bytes: u64 = 2 * 1024 * 1024;
    for i in 0..10 {
        let evicted = lru.insert_until_painted(format!("thumb_{i}"), thumb_bytes, &mut protected);
        assert!(evicted.is_empty());
    }
    let hd_bytes: u64 = 16 * 1024 * 1024;
    let evicted = lru.insert_until_painted("hd_photo_1".to_string(), hd_bytes, &mut protected);
    assert!(
        evicted.is_empty(),
        "viewing one 16 MB HD image must not evict nearby group thumbnails under 64 MB budget"
    );
}

#[test]
fn viewport_guard_allows_visible_and_nearby_rows_and_skips_far_offscreen_rows() {
    let clip = Rect::from_min_max(Pos2::new(0.0, 1000.0), Pos2::new(800.0, 1800.0));
    let margin = CHAT_MEDIA_PREFETCH_MARGIN_PX;

    assert!(is_row_near_viewport(1200.0, clip, margin));
    assert!(is_row_near_viewport(1800.0 + margin - 10.0, clip, margin));
    assert!(is_row_near_viewport(1000.0 - margin, clip, margin));

    assert!(
        !is_row_near_viewport(1800.0 + margin + 500.0, clip, margin),
        "rows far below viewport must not enqueue background media fetches"
    );
    assert!(
        !is_row_near_viewport(1000.0 - margin - 900.0, clip, margin),
        "rows far above viewport must not enqueue background media fetches"
    );
    assert!(
        is_row_near_viewport(50_000.0, Rect::EVERYTHING, margin),
        "unbounded headless clip rects must remain fetch-enabled"
    );
}

#[test]
fn x11_targets_parsing_rejects_png_only_clipboard_as_text() {
    let png_only = "TARGETS\nTIMESTAMP\nMULTIPLE\nSAVE_TARGETS\nimage/png\n";
    assert!(!x11_targets_advertise_text(png_only));
    assert!(!x11_targets_advertise_uri_list(png_only));
    assert!(x11_targets_advertise_image(png_only));

    assert_eq!(
        resolve_excel_paste_action(
            "ask",
            x11_targets_advertise_text(png_only),
            x11_targets_advertise_image(png_only),
        ),
        ExcelPasteAction::AttachImage
    );

    let dual = "TARGETS\nUTF8_STRING\ntext/plain;charset=utf-8\nimage/png\n";
    assert!(x11_targets_advertise_text(dual));
    assert!(x11_targets_advertise_image(dual));
    assert!(!x11_targets_advertise_uri_list(dual));
    assert_eq!(
        resolve_excel_paste_action(
            "ask",
            x11_targets_advertise_text(dual),
            x11_targets_advertise_image(dual),
        ),
        ExcelPasteAction::AskUser
    );

    let uri_only = "TARGETS\ntext/uri-list\n";
    assert!(x11_targets_advertise_uri_list(uri_only));
    assert!(!x11_targets_advertise_text(uri_only));
    assert!(!x11_targets_advertise_image(uri_only));
}

#[test]
fn bounded_clipboard_command_reads_stdout_and_kills_hung_process_on_timeout() {
    assert!(CLIPBOARD_CMD_TIMEOUT <= Duration::from_millis(2000));

    #[cfg(target_os = "windows")]
    let mut ok_cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "echo hello-clip"]);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut ok_cmd = {
        let mut c = std::process::Command::new("sh");
        c.args(["-c", "printf 'hello-clip'"]);
        c
    };
    let out = run_clipboard_command_bounded(&mut ok_cmd, None, Duration::from_secs(2), 1024)
        .expect("fast command should succeed");
    assert!(String::from_utf8_lossy(&out).contains("hello-clip"));

    #[cfg(target_os = "windows")]
    let mut slow_cmd = {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-Command", "Start-Sleep -Seconds 5"]);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut slow_cmd = {
        let mut c = std::process::Command::new("sleep");
        c.arg("5");
        c
    };
    let start = Instant::now();
    let res = run_clipboard_command_bounded(&mut slow_cmd, None, Duration::from_millis(150), 1024);
    let elapsed = start.elapsed();
    assert!(res.is_err(), "hung clipboard helper must fail on timeout");
    assert!(
        elapsed < Duration::from_millis(2000),
        "hung clipboard helper must be killed promptly (took {elapsed:?})"
    );
}
