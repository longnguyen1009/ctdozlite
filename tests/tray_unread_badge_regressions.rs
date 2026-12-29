//! The notification-area icon carries a readable unread badge at every small-icon size.

use zalo_rust::gui::render_tray_icon_with_badge;

const SIZES: [u32; 6] = [16, 20, 24, 32, 40, 48];

fn badged(size: u32, count: usize) -> Vec<u8> {
    let icon = render_tray_icon_with_badge(size, count).expect("badged tray icon");
    assert_eq!((icon.width, icon.height), (size, size));
    icon.rgba
}

/// Straight-alpha rasterization of the logo without any badge.
fn plain_logo(size: u32) -> Vec<u8> {
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../src/assets/app_icon.svg"),
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("logo svg");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let transform = resvg::tiny_skia::Transform::from_scale(
        size as f32 / tree.size().width(),
        size as f32 / tree.size().height(),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .pixels()
        .iter()
        .flat_map(|px| {
            let c = px.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

#[test]
fn badge_is_red_and_white_in_the_bottom_right_corner() {
    for size in SIZES {
        let logo = plain_logo(size);
        for count in [1, 9, 42, 99, 150] {
            let rgba = badged(size, count);
            assert_eq!(rgba.len(), (size * size * 4) as usize);
            let side = size as usize;
            let (mut red, mut white) = (0, 0);
            for y in side / 2..side {
                for x in side / 2..side {
                    match rgba[(y * side + x) * 4..][..4] {
                        [229, 37, 42, 255] => red += 1,
                        [255, 255, 255, 255] => white += 1,
                        _ => {}
                    }
                }
            }
            assert!(red > 0 && white > 0, "size {size} count {count}");
            // The rows above the pill keep the logo untouched.
            let untouched = side * (side / 4) * 4;
            assert_eq!(rgba[..untouched], logo[..untouched]);
        }
    }
}

#[test]
fn no_badge_without_unread_or_below_the_minimum_size() {
    assert!(render_tray_icon_with_badge(16, 0).is_none());
    assert!(render_tray_icon_with_badge(15, 3).is_none());
}

#[test]
fn label_caps_at_99_plus_and_distinguishes_counts() {
    for size in SIZES {
        assert_eq!(badged(size, 150), badged(size, 100));
        assert_ne!(badged(size, 5), badged(size, 6));
    }
}
