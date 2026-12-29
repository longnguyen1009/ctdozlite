//! Regressions for saved-messages modal (#395) and image viewer aspect/zoom (#402).

use eframe::egui;
use zalo_rust::gui::{
    apply_wheel_scroll_scale, image_viewer_display_size, image_viewer_fit_base_size,
    image_viewer_wheel_zoom, parse_saved_due_edit, IMAGE_VIEWER_WHEEL_ZOOM_STEP,
};

#[test]
fn issue395_parse_saved_due_edit_clears_accepts_valid_and_rejects_invalid() {
    // 2026-06-01 00:00:00 UTC
    let now_ts = 1_780_272_000_i64;

    assert_eq!(parse_saved_due_edit("", now_ts), Ok(None));
    assert_eq!(parse_saved_due_edit("   \t\n ", now_ts), Ok(None));

    let valid = parse_saved_due_edit("2030-01-05 11:00", now_ts);
    assert!(
        matches!(valid, Ok(Some(ts)) if ts > now_ts),
        "valid future due date must parse to Some(ts): {valid:?}"
    );

    let rel = parse_saved_due_edit("+15m", now_ts);
    assert_eq!(rel, Ok(Some(now_ts + 15 * 60)));

    let invalid_calendar = parse_saved_due_edit("2030-02-31 11:00", now_ts);
    assert!(
        invalid_calendar.is_err(),
        "non-existent calendar date must return Err, not silently fall back: {invalid_calendar:?}"
    );

    let invalid_garbage = parse_saved_due_edit("not-a-date", now_ts);
    assert!(
        invalid_garbage.is_err(),
        "garbage due date must return Err: {invalid_garbage:?}"
    );
}

#[test]
fn issue395_saved_button_opens_modal_and_invalid_due_does_not_fallback() {
    let workspace_src = include_str!("../src/gui/workspace.rs");
    let btn_idx = workspace_src
        .find("drawer_pill_saved_tooltip()")
        .expect("saved items button must exist in workspace.rs");
    let btn_block = &workspace_src[btn_idx..workspace_src.len().min(btn_idx + 400)];
    assert!(
        btn_block.contains("self.saved_modal_open = true;"),
        "clicking 'Đã lưu' must open the saved modal (#395)"
    );

    let modals_src = include_str!("../src/gui/modals.rs");
    assert!(
        !modals_src.contains(".unwrap_or(item.due_at)"),
        "saved modal must not silently fall back to item.due_at on invalid due date (#395)"
    );
    assert!(
        modals_src.contains("parse_saved_due_edit("),
        "saved modal must validate due date edits through parse_saved_due_edit (#395)"
    );
}

#[test]
fn issue402_image_viewer_preserves_aspect_ratio_for_tall_wide_and_tiny_images() {
    // Stage area 800x600 => max_stage_w = 752.0, max_stage_h = 564.0
    let max_stage_w = 752.0_f32;
    let max_stage_h = 564.0_f32;

    // 160x3200 at 100% => 28.2 x 564.0 (not stretched to 48 x 564)
    let (bw, bh) = image_viewer_fit_base_size(160, 3200, max_stage_w, max_stage_h);
    let (dw, dh) = image_viewer_display_size(bw, bh, 1.0);
    assert!((dw - 28.2).abs() < 0.05, "dw={dw}");
    assert!((dh - 564.0).abs() < 0.05, "dh={dh}");
    assert!(
        ((dw / dh) - (160.0 / 3200.0)).abs() < 1e-4,
        "aspect ratio distorted: {dw}x{dh}"
    );

    // 400x2400 at 25% => 23.5 x 141.0 (not stretched to 48 x 141)
    let (bw, bh) = image_viewer_fit_base_size(400, 2400, max_stage_w, max_stage_h);
    let (dw, dh) = image_viewer_display_size(bw, bh, 0.25);
    assert!((dw - 23.5).abs() < 0.05, "dw={dw}");
    assert!((dh - 141.0).abs() < 0.05, "dh={dh}");
    assert!(
        ((dw / dh) - (400.0 / 2400.0)).abs() < 1e-4,
        "aspect ratio distorted: {dw}x{dh}"
    );

    // 1600x1200 at 100% => 752.0 x 564.0
    let (bw, bh) = image_viewer_fit_base_size(1600, 1200, max_stage_w, max_stage_h);
    let (dw, dh) = image_viewer_display_size(bw, bh, 1.0);
    assert!((dw - 752.0).abs() < 0.05, "dw={dw}");
    assert!((dh - 564.0).abs() < 0.05, "dh={dh}");

    // Ultra-wide 3200x160 at 100% => 752.0 x 37.6 (not stretched to 752 x 48)
    let (bw, bh) = image_viewer_fit_base_size(3200, 160, max_stage_w, max_stage_h);
    let (dw, dh) = image_viewer_display_size(bw, bh, 1.0);
    assert!((dw - 752.0).abs() < 0.05, "dw={dw}");
    assert!((dh - 37.6).abs() < 0.05, "dh={dh}");
    assert!(
        ((dw / dh) - (3200.0 / 160.0)).abs() < 1e-3,
        "aspect ratio distorted: {dw}x{dh}"
    );

    // Tiny non-square 20x10 at 25% lifts uniformly so longest side is 48.0 and ratio stays 2:1
    let (bw, bh) = image_viewer_fit_base_size(20, 10, max_stage_w, max_stage_h);
    let (dw, dh) = image_viewer_display_size(bw, bh, 0.25);
    assert!((dw - 48.0).abs() < 1e-3, "dw={dw}");
    assert!((dh - 24.0).abs() < 1e-3, "dh={dh}");

    // Non-finite or zero base dims fall back safely
    assert_eq!(image_viewer_display_size(0.0, 100.0, 1.0), (48.0, 48.0));
    assert_eq!(
        image_viewer_display_size(f32::NAN, 100.0, 1.0),
        (48.0, 48.0)
    );
}

#[test]
fn issue402_wheel_scroll_scale_skipped_when_image_viewer_open() {
    let make_wheel = || {
        vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        }]
    };

    // With image viewer open, 2.2x scroll speed must NOT scale the wheel event.
    let mut viewer_events = make_wheel();
    apply_wheel_scroll_scale(&mut viewer_events, 2.2, true);
    match viewer_events[0] {
        egui::Event::MouseWheel { delta, .. } => {
            assert!((delta.y - 40.0).abs() < 1e-6, "unexpected delta: {delta:?}");
        }
        _ => panic!("expected MouseWheel event"),
    }

    // With image viewer closed, 2.2x scroll speed scales normal scrolling as configured.
    let mut normal_events = make_wheel();
    apply_wheel_scroll_scale(&mut normal_events, 2.2, false);
    match normal_events[0] {
        egui::Event::MouseWheel { delta, .. } => {
            assert!((delta.y - 88.0).abs() < 1e-5, "unexpected delta: {delta:?}");
        }
        _ => panic!("expected MouseWheel event"),
    }

    // Single wheel notch (40pt) through egui with 2.2x user scroll speed still steps 100% -> 125%.
    let ctx = egui::Context::default();
    let mut zoom = 1.0_f32;
    let mut accum = 0.0_f32;
    let notch = 40.0_f32;

    for frame_idx in 0..30 {
        let mut events = if frame_idx == 0 {
            make_wheel()
        } else {
            Vec::new()
        };
        apply_wheel_scroll_scale(&mut events, 2.2, true);
        let raw = egui::RawInput {
            time: Some(frame_idx as f64 * (1.0 / 60.0)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            let scroll_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            let (nz, na) = image_viewer_wheel_zoom(zoom, accum, scroll_y, notch);
            zoom = nz;
            accum = na;
        });
        out.textures_delta.clear();
    }

    assert!(
        (zoom - (1.0 + IMAGE_VIEWER_WHEEL_ZOOM_STEP)).abs() < 1e-5,
        "one wheel notch at 2.2x scroll speed must zoom 100% -> 125%, got {zoom}"
    );
}
