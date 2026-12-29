use std::path::PathBuf;
use zalo_rust::gui::{decode_full_preview_image, MAX_PREVIEW_EDGE};

fn unique_temp_path(stem: &str, ext: &str) -> PathBuf {
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("ctdozlite_{stem}_{pid}_{nanos}.{ext}"))
}

#[test]
fn decode_full_preview_image_keeps_native_size_within_cap() {
    let path = unique_temp_path("preview_native", "png");
    let img = image::RgbaImage::from_pixel(120, 60, image::Rgba([24, 119, 242, 255]));
    img.save(&path).expect("write temp png");

    let decoded = decode_full_preview_image(&path).expect("decode valid png");
    let _ = std::fs::remove_file(&path);

    assert_eq!(decoded.resolution(), [120, 60]);
    assert_eq!(decoded.pixels()[0].r(), 24);
    assert_eq!(decoded.pixels()[0].g(), 119);
    assert_eq!(decoded.pixels()[0].b(), 242);
}

#[test]
fn decode_full_preview_image_caps_longest_edge_preserving_aspect_ratio() {
    let path = unique_temp_path("preview_oversized", "png");
    let img = image::RgbaImage::from_pixel(3200, 1600, image::Rgba([10, 200, 100, 255]));
    img.save(&path).expect("write oversized temp png");

    let decoded = decode_full_preview_image(&path).expect("decode oversized png");
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        decoded.resolution(),
        [MAX_PREVIEW_EDGE as usize, (MAX_PREVIEW_EDGE / 2) as usize]
    );
}

#[test]
fn decode_full_preview_image_returns_none_for_non_image_or_missing_paths() {
    let txt_path = unique_temp_path("preview_text", "txt");
    std::fs::write(&txt_path, b"not an image").expect("write temp txt");
    assert!(decode_full_preview_image(&txt_path).is_none());
    let _ = std::fs::remove_file(&txt_path);

    let missing_png = unique_temp_path("preview_missing", "png");
    assert!(decode_full_preview_image(&missing_png).is_none());
}
