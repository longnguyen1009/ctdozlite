use image::Rgba;
use zalo_rust::screen_capture::{
    compose_selection, encode_png, Annotation, RectPx, ScreenImage,
};
#[cfg(target_os = "windows")]
use zalo_rust::screen_capture::capture_virtual_screen;

#[test]
fn rect_from_drag_normalizes_direction() {
    let rect = RectPx::from_drag((10.0, 20.0), (2.0, 4.0)).expect("valid rectangle");
    assert_eq!(rect.x, 2.0);
    assert_eq!(rect.y, 4.0);
    assert_eq!(rect.w, 8.0);
    assert_eq!(rect.h, 16.0);
}

#[test]
fn compose_selection_crops_and_draws_annotations() {
    let mut rgba = vec![0u8; 100 * 100 * 4];
    for (index, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        let x = (index % 100) as u8;
        let y = (index / 100) as u8;
        pixel.copy_from_slice(&[x, y, 40, 255]);
    }
    let capture = ScreenImage {
        width: 100,
        height: 100,
        left: 0,
        top: 0,
        rgba,
    };
    let crop = RectPx::from_drag((10.0, 15.0), (70.0, 65.0)).expect("crop");
    let annotations = vec![
        Annotation::Box {
            rect: RectPx {
                x: 12.0,
                y: 17.0,
                w: 20.0,
                h: 12.0,
            },
        },
        Annotation::Text {
            x: 14.0,
            y: 34.0,
            size: 16.0,
            text: "Xin chào".into(),
        },
    ];
    let out = compose_selection(&capture, crop, &annotations).expect("composed image");
    assert_eq!(out.dimensions(), (60, 50));
    assert_eq!(out.get_pixel(0, 0), &Rgba([10, 15, 40, 255]));
    assert!(out.pixels().any(|p| p[0] > 150 && p[1] < 100 && p[2] < 100));
    let png = encode_png(&out).expect("png bytes");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn compose_selection_copies_only_the_crop_rows() {
    // Regression for PR #362 review: cropping must slice the requested rows
    // out of the borrowed capture (correct at a non-zero offset) rather than
    // clone the full-screen buffer first.
    let mut rgba = vec![0u8; 200 * 200 * 4];
    for (index, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        let x = (index % 200) as u8;
        let y = (index / 200) as u8;
        pixel.copy_from_slice(&[x, y, 7, 255]);
    }
    let capture = ScreenImage {
        width: 200,
        height: 200,
        left: 0,
        top: 0,
        rgba,
    };
    let crop = RectPx::from_drag((150.0, 160.0), (170.0, 180.0)).expect("crop");
    let out = compose_selection(&capture, crop, &[]).expect("composed image");
    assert_eq!(out.dimensions(), (20, 20));
    assert_eq!(out.get_pixel(0, 0), &Rgba([150, 160, 7, 255]));
    assert_eq!(out.get_pixel(19, 19), &Rgba([169, 179, 7, 255]));
}

#[test]
fn text_annotation_draws_visible_glyphs() {
    let capture = ScreenImage {
        width: 160,
        height: 60,
        left: 0,
        top: 0,
        rgba: vec![255; 160 * 60 * 4],
    };
    let crop = RectPx::from_drag((0.0, 0.0), (120.0, 50.0)).expect("crop");
    let annotations = vec![Annotation::Text {
        x: 4.0,
        y: 4.0,
        size: 28.0,
        text: "Chào bạn".into(),
    }];
    let out = compose_selection(&capture, crop, &annotations).expect("composed image");
    assert!(
        out.pixels().any(|p| p[0] > 150 && p[1] < 120),
        "text annotation should paint red glyph pixels"
    );
}

#[test]
fn arrow_annotation_draws_shaft_and_head() {
    let capture = ScreenImage {
        width: 160,
        height: 80,
        left: 0,
        top: 0,
        rgba: vec![255; 160 * 80 * 4],
    };
    let crop = RectPx::from_drag((0.0, 0.0), (160.0, 80.0)).expect("crop");
    let annotations = vec![Annotation::Arrow {
        x1: 20.0,
        y1: 20.0,
        x2: 120.0,
        y2: 60.0,
    }];
    let out = compose_selection(&capture, crop, &annotations).expect("composed image");
    assert!(out.pixels().any(|p| p[0] > 150 && p[1] < 120));
    assert!(out.pixels().any(|p| p[0] > 150 && p[1] < 120 && p[2] < 120));
}

#[test]
#[cfg(target_os = "windows")]
#[ignore = "requires an interactive Windows desktop"]
fn live_virtual_screen_capture_has_pixels() {
    let capture = capture_virtual_screen().expect("virtual-screen capture should succeed");
    assert!(capture.width > 0);
    assert!(capture.height > 0);
    assert_eq!(
        capture.rgba.len(),
        capture.width as usize * capture.height as usize * 4
    );
}

#[test]
fn degenerate_crop_is_rejected() {
    let capture = ScreenImage {
        width: 2,
        height: 2,
        left: 0,
        top: 0,
        rgba: vec![255; 16],
    };
    assert!(compose_selection(
        &capture,
        RectPx {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 1.0,
        },
        &[],
    )
    .is_none());
}
