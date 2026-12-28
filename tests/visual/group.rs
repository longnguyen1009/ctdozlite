use super::*;
use egui::{Color32, ColorImage, TextureId};
use std::collections::HashMap;

fn raster(
    ctx: &egui::Context,
    out: egui::FullOutput,
    textures: &HashMap<TextureId, ColorImage>,
    w: u32,
    h: u32,
    path: std::path::PathBuf,
) {
    let mut img = image::RgbImage::new(w, h);
    let s = out.pixels_per_point;
    for job in ctx.tessellate(out.shapes, s) {
        let egui::epaint::Primitive::Mesh(m) = job.primitive else {
            panic!("unexpected callback")
        };
        let tex = &textures[&m.texture_id];
        for tri in m.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| m.vertices[tri[i] as usize]);
            let mut bounds = egui::Rect::from_two_pos(a.pos, b.pos);
            bounds.extend_with(c.pos);
            let bounds = bounds.intersect(job.clip_rect);
            let u = b.pos - a.pos;
            let v = c.pos - a.pos;
            let cross = |x: egui::Vec2, y: egui::Vec2| x.x * y.y - x.y * y.x;
            let det = cross(u, v);
            if det.abs() < 0.000001 {
                continue;
            }
            for y in (bounds.top() * s).round() as u32..h.min((bounds.bottom() * s).round() as u32)
            {
                for x in
                    (bounds.left() * s).round() as u32..w.min((bounds.right() * s).round() as u32)
                {
                    let q = egui::pos2((x as f32 + 0.5) / s, (y as f32 + 0.5) / s) - a.pos;
                    let j = cross(q, v) / det;
                    let k = cross(u, q) / det;
                    let i = 1. - j - k;
                    if i.min(j).min(k) < 0. {
                        continue;
                    }
                    let uv = a.uv + (b.uv - a.uv) * j + (c.uv - a.uv) * k;
                    let t = tex[(
                        ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1),
                        ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1),
                    )];
                    let col = |n: usize| {
                        (a.color[n] as f32 * i + b.color[n] as f32 * j + c.color[n] as f32 * k)
                            * t[n] as f32
                            / 255.
                    };
                    let p = img.get_pixel_mut(x, y);
                    let alpha = 1. - col(3) / 255.;
                    for n in 0..3 {
                        p[n] = (col(n) + p[n] as f32 * alpha) as u8;
                    }
                }
            }
        }
    }
    assert!(!path.exists());
    img.save(path).unwrap();
}

#[test]
fn synthetic_group_visual() {
    use zalo_rust::citilap_bridge::DeskRuntimeMode;
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for (w, h, s) in [
            (2048, 1279, 1.0_f32),
            (2048, 1279, 1.25),
            (2048, 1279, 1.5),
            (1600, 900, 1.),
            (1600, 1100, 1.),
            (1280, 840, 1.),
            (880, 800, 1.),
            (480, 760, 1.),
        ] {
            let ctx = egui::Context::default();
            ctx.set_theme(theme);
            let mut fonts = egui::FontDefinitions::default();
            for (name, bytes) in [
                (
                    "regular",
                    include_bytes!("../../src/assets/fonts/BeVietnamPro-Regular.ttf").as_slice(),
                ),
                (
                    "icons",
                    include_bytes!("../../src/assets/fonts/lucide.ttf").as_slice(),
                ),
            ] {
                fonts
                    .font_data
                    .insert(name.into(), egui::FontData::from_static(bytes).into());
                fonts
                    .families
                    .get_mut(&egui::FontFamily::Proportional)
                    .unwrap()
                    .insert(if name == "icons" { 1 } else { 0 }, name.into());
            }
            ctx.set_fonts(fonts);
            let (mut desk, _rx) = docs77_fixture(DeskRuntimeMode::Client);
            desk.set_current_user_for_test(serde_json::from_value(serde_json::json!({"user_id":"usr_sale_1","display_name":"Sale Mai","role":"SALE","permissions":{"view":true,"send":true,"read_attachments":true},"account_scope_mode":"EXPLICIT","allowed_account_ids":["demo"]})).unwrap());
            let mut group = make_synthetic_thread("demo_1", "demo", "Demo", Some("Sale Mai"));
            group.customer_name = "Nhóm thử nghiệm".into();
            group.peer_kind = "GROUP".into();
            let mut pin = make_synthetic_msg("pin", "Lịch trực nhóm");
            pin.is_pinned = true;
            let mut photos = make_synthetic_msg("album", "");
            photos.content_kind = "IMAGE".into();
            photos.caption_text = "[Hình ảnh]".into();
            photos.created_at_ms = pin.created_at_ms + 60000;
            let legacy = h == 1100;
            let heights = if legacy { vec![300; 9] } else { vec![112, 112, 130, 150] };
            let mut history = vec![pin];
            for (i, height) in heights.into_iter().enumerate() {
                let url = format!("/api/media/files/demo-{i}.png");
                let mut tile = ColorImage::filled(
                    [300, height],
                    [
                        Color32::from_rgb(117, 192, 218),
                        Color32::from_rgb(227, 158, 120),
                        Color32::from_rgb(151, 154, 211),
                        Color32::from_rgb(146, 201, 173),
                    ][i % 4],
                );
                for x in 0..300_usize {
                    for y in 0..height {
                        if x.abs_diff(210).pow(2) + y.abs_diff(42).pow(2) < 484 {
                            tile[(x, y)] = Color32::LIGHT_YELLOW;
                        }
                        if y > height / 3 + x.abs_diff(84 + 25 * i) / 2 {
                            tile[(x, y)] = Color32::from_rgb(52, 80, 108);
                        }
                        if y > height / 2 + x.abs_diff(237 - 18 * i) / 3 {
                            tile[(x, y)] = Color32::from_rgb(28, 52, 76);
                        }
                    }
                }
                desk.seed_ready_image(&ctx, &url, tile, vec![1]);
                if legacy {
                    let mut photo = photos.clone();
                    photo.id = format!("photo-{i}");
                    photo.external_msg_id = format!("ext-{i}");
                    // Separate inbound group messages require one verified sender.
                    photo.sender_id = "demo-member-9".into();
                    photo.created_at_ms += i as i64 * 106;
                    photo.media_urls.push(url);
                    photo.media_metadata = Some(serde_json::from_value(serde_json::json!({
                        "album_layout": {"id": "demo-nine", "index": i, "total": 9}
                    })).unwrap());
                    history.push(photo);
                } else {
                    photos.media_urls.push(url);
                }
            }
            if !legacy { history.push(photos); }
            desk.set_active_conv_and_messages(group, history);
            let mut textures = HashMap::<TextureId, ColorImage>::new();
            for frame in 0..4 {
                let screen =
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32) / s);
                let mut raw = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                raw.viewports
                    .get_mut(&raw.viewport_id)
                    .unwrap()
                    .native_pixels_per_point = Some(s);
                let mut out = ctx.run_ui(raw, |ui| {
                    desk.render_full_desk_with_zalo_for_test(ui, false, "")
                });
                for (id, updates) in out.textures_delta.set.drain() {
                    for delta in updates {
                        let egui::ImageData::Color(im) = delta.image;
                        if let Some([x, y]) = delta.pos {
                            let dst = textures.get_mut(&id).unwrap();
                            for dy in 0..im.height() {
                                for dx in 0..im.width() {
                                    dst[(x + dx, y + dy)] = im[(dx, dy)];
                                }
                            }
                        } else {
                            textures.insert(id, (*im).clone());
                        }
                    }
                }
                out.textures_delta.clear();
                if frame == 3 {
                    let name = format!("{theme:?}-{w}-{s}.png");
                    let (panel, input, action, _) = desk.last_composer_layout_for_test();
                    println!("{name} {:?} {:?}", panel, input);
                    for rect in [panel, input, action] {
                        assert!(screen.expand(1.).contains_rect(rect.unwrap()), "{name}");
                    }
                    if matches!((w, h), (2048, 1279) | (1600, 900)) {
                        let ph = panel.unwrap().height();
                        assert!(ph <= 140.0, "{name} expected compact composer <=140pt, got {ph}");
                    }
                    let split = if screen.width() >= 1120.0 {
                        screen.width() * 0.72
                    } else {
                        screen.width() + 1.0
                    };
                    let header_top = out
                        .shapes
                        .iter()
                        .filter_map(|cs| match &cs.shape {
                            egui::Shape::Text(t)
                                if t.pos.x < split && t.galley.text().contains("Nhóm thử nghiệm") =>
                            {
                                Some(t.pos.y)
                            }
                            _ => None,
                        })
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        header_top < 120.0,
                        "{name} expected center header near top (<120pt), got {header_top}"
                    );
                    let mut tile_rects = Vec::new();
                    for cs in &out.shapes {
                        let raw_rect = match &cs.shape {
                            egui::Shape::Mesh(m)
                                if m.texture_id != egui::TextureId::default()
                                    && !m.vertices.is_empty() =>
                            {
                                let mut r = egui::Rect::NOTHING;
                                for v in &m.vertices {
                                    r.extend_with(v.pos);
                                }
                                Some(r)
                            }
                            egui::Shape::Rect(rs)
                                if rs.fill_texture_id() != egui::TextureId::default() =>
                            {
                                Some(rs.rect)
                            }
                            _ => None,
                        };
                        if let Some(r) = raw_rect {
                            let vis = r.intersect(cs.clip_rect);
                            if vis.is_positive() && vis.width() >= 30.0 && vis.height() >= 30.0 {
                                tile_rects.push(vis);
                            }
                        }
                    }
                    let mut center_tiles: Vec<egui::Rect> = tile_rects
                        .iter()
                        .copied()
                        .filter(|r| r.center().x < split)
                        .collect();
                    center_tiles.sort_by(|a, b| {
                        a.top().total_cmp(&b.top()).then_with(|| a.left().total_cmp(&b.left()))
                    });
                    if legacy {
                        assert_eq!(center_tiles.len(), 9, "{name} expected nine photos");
                        if let Some(dir) = std::env::var_os("DESK84_VISUAL_DIR") {
                            raster(&ctx, out, &textures, w, h,
                                std::path::PathBuf::from(dir).join(format!("nine-{theme:?}.png")));
                        }
                        continue;
                    }
                    assert_eq!(
                        center_tiles.len(),
                        4,
                        "{name} expected 4 visible center album tiles, got {center_tiles:?}"
                    );
                    for row in center_tiles.chunks_exact(2) {
                        assert!(
                            (row[0].top() - row[1].top()).abs() <= 1.0
                                && row[0].right() < row[1].left()
                                && (row[0].width() - row[1].width()).abs() <= 1.0,
                            "{name} expected two distinct equal-width photos per row: {center_tiles:?}"
                        );
                    }
                    for col in 0..2 {
                        let upper = center_tiles[col];
                        let lower = center_tiles[col + 2];
                        assert!(
                            lower.top() > upper.bottom()
                                && (lower.left() - upper.left()).abs() <= 1.0
                                && (lower.right() - upper.right()).abs() <= 1.0,
                            "{name} expected aligned 2x2 landscape album: {center_tiles:?}"
                        );
                    }
                    if screen.width() >= 1120.0 {
                        let right_tiles: Vec<egui::Rect> = tile_rects
                            .iter()
                            .copied()
                            .filter(|r| r.left() >= screen.width() * 0.68)
                            .collect();
                        assert_eq!(
                            right_tiles.len(),
                            4,
                            "{name} expected 4 right-panel thumbnails, got {right_tiles:?}"
                        );
                        let min_top = right_tiles.iter().map(|r| r.top()).fold(f32::INFINITY, f32::min);
                        let max_top = right_tiles
                            .iter()
                            .map(|r| r.top())
                            .fold(f32::NEG_INFINITY, f32::max);
                        assert!(
                            (max_top - min_top).abs() <= 1.0,
                            "{name} expected 4 right-panel thumbnails in one row: {right_tiles:?}"
                        );
                    }
                    assert_eq!(desk.draft_text_for_test("demo_1"), "Nháp chat 77");
                    assert_eq!(desk.note_input_for_test(), "Ghi chú 77");
                    if let Some(dir) = std::env::var_os("DESK84_VISUAL_DIR") {
                        raster(
                            &ctx,
                            out,
                            &textures,
                            w,
                            h,
                            std::path::PathBuf::from(dir).join(name),
                        );
                    }
                }
            }
        }
    }
}
