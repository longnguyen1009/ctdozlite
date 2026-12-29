use eframe::egui::{Pos2, Rect};
use zalo_rust::gui::clamp_context_menu_pos;

#[test]
fn issue440_passcode_field_caps_single_line_height() {
    let src = include_str!("../src/gui/app_lock_ui.rs");
    let start = src
        .find("fn render_passcode_field(")
        .expect("render_passcode_field must exist");
    let slice = &src[start..(start + 1200).min(src.len())];
    assert!(
        slice.contains("allocate_ui_with_layout") && slice.contains("Vec2::new(row_w, 28.0)"),
        "render_passcode_field must bound its right-to-left row height to a single line (#440)"
    );
    assert!(
        src.contains(".circle_filled(rect.center(), 5.5, pal.primary)")
            && !src.contains("\"●\""),
        "PIN4 dots must render with vector circle_filled instead of missing Unicode bullet glyph"
    );
    assert!(
        src.contains("Vec2::new(inner_w, 34.0)"),
        "app lock setup modal footer must use bounded single-row height outside ScrollArea"
    );
}

#[test]
fn issue441_context_menu_flips_upward_removes_duplicate_reminder_and_double_separator() {
    let screen = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1280.0, 720.0));
    let pos_bottom = clamp_context_menu_pos(Pos2::new(500.0, 650.0), screen, 218.0, 360.0);
    assert!(
        pos_bottom.y + 360.0 <= screen.bottom() - 8.0 + 0.01,
        "menu near bottom must stay inside screen bounds"
    );
    assert!(
        pos_bottom.y <= 650.0 - 360.0 + 0.01,
        "menu near bottom must flip upward above pointer"
    );

    let pos_top = clamp_context_menu_pos(Pos2::new(500.0, 120.0), screen, 218.0, 360.0);
    assert_eq!(pos_top.y, 120.0, "menu with space below opens downward normally");

    let src = include_str!("../src/gui/messages.rs");
    assert!(
        src.contains("\"Nhắc tôi về tin này\""),
        "primary message reminder action must remain"
    );
    assert!(
        !src.contains("\"Hẹn giờ / Nhắc hẹn\""),
        "duplicate reminder item must be removed from bubble context menu (#441)"
    );
    assert!(
        src.contains("if show_edit || show_edit_history {"),
        "edit section separator must only render when edit/history actions exist (#441)"
    );
}

#[test]
fn issue442_landing_auto_fetches_github_releases_and_updates_beta_fallback() {
    let html = include_str!("../ctdozlite_landing/index.html");
    assert!(
        html.contains("https://api.github.com/repos/ctdoteam1110/ctdozlite/releases?per_page=10"),
        "landing page must auto-fetch latest releases from GitHub Releases API (#442)"
    );
    assert!(
        html.contains("v0.2.1-beta3"),
        "landing page beta fallback must point to v0.2.1-beta3 (#442)"
    );
    let pages_yml = include_str!("../.github/workflows/pages.yml");
    assert!(
        pages_yml.contains("release:") && pages_yml.contains("published"),
        "GitHub Pages workflow must auto-deploy on release publish (#442)"
    );
}
