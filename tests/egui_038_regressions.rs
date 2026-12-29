//! Behaviour that the egui 0.29 -> 0.38 upgrade changed without a compile error.

use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, Shape};

// Only `ColorEmoji` is used here; the picker helpers of the module are not.
#[allow(dead_code)]
#[path = "../src/gui/color_emoji.rs"]
mod color_emoji;

const MANIFEST: &str = include_str!("../Cargo.toml");
const GUI: &str = include_str!("../src/gui.rs");

/// Lay out `text` at `origin`, run the colour emoji pass, and return the image rectangles.
fn painted_images(text: &str, origin: Pos2) -> (Vec<Rect>, std::sync::Arc<egui::Galley>) {
    let ctx = egui::Context::default();
    let mut emoji = color_emoji::ColorEmoji::default();
    let mut galley = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let font = FontId::proportional(20.0);
        let laid_out = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font, Color32::BLACK);
        ui.painter().galley(origin, laid_out.clone(), Color32::BLACK);
        galley = Some(laid_out);
        emoji.paint(ui.ctx());
    });
    output.textures_delta.clear();
    let images = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect),
            Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
        .collect();
    (images, galley.expect("the UI ran"))
}

#[test]
fn an_emoji_with_a_variation_selector_is_painted_in_colour() {
    let (images, _) = painted_images("❤\u{FE0F}", Pos2::new(10.0, 10.0));
    assert_eq!(images.len(), 1, "{images:?}");
}

#[test]
fn an_emoji_is_painted_on_its_own_row() {
    let origin = Pos2::new(10.0, 10.0);
    let (images, galley) = painted_images("a\nb\n😀", origin);
    assert_eq!(images.len(), 1, "{images:?}");
    let row = galley.rows[2].rect().translate(origin.to_vec2());
    assert!(
        row.y_range().contains(images[0].center().y),
        "image {:?} is outside its row {row:?}",
        images[0]
    );
}

#[test]
fn eframe_keeps_the_system_clipboard_and_links() {
    let eframe = MANIFEST
        .lines()
        .find(|line| line.starts_with("eframe = "))
        .expect("eframe is a dependency");
    for feature in ["\"clipboard\"", "\"links\""] {
        assert!(
            eframe.contains(feature),
            "eframe needs {feature}: without it `copy_text` / `open_url` do nothing outside the app"
        );
    }
}

/// eframe runs only `App::logic` for a hidden or minimized window, but messages and
/// notifications are handled in the UI pass, so `logic` has to ask for one.
#[test]
fn a_hidden_window_still_gets_its_ui_pass() {
    let gui = GUI.replace("\r\n", "\n");
    let body = |name: &str| {
        let start = gui.find(name).unwrap_or_else(|| panic!("{name} exists"));
        let end = gui[start..].find("\n    }\n").expect("the function ends");
        gui[start..start + end].to_owned()
    };
    assert!(body("    fn logic(").contains("self.request_hidden_ui_pass(ctx);"));
    let logic = body("    fn request_hidden_ui_pass(");
    let guard = logic
        .find("if !hidden || time > self.ui_clock_secs {")
        .expect("full passes ask for nothing");
    let echo = logic
        .find("if std::mem::take(&mut self.hidden_pass_asked) {")
        .expect("the echo of a request is not answered at once");
    let ask = logic
        .find("ViewportCommand::RequestPaintWhileHidden")
        .expect("a hidden window asks for a pass");
    assert!(guard < echo && echo < ask);
}
