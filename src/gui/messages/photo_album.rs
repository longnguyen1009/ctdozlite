//! Photo album bubble: a mosaic of center-cropped tiles with a header that counts the photos
//! and saves them all at once. Long albums collapse to a fixed number of tiles, the last one
//! showing how many more photos are hidden.

use super::*;

use crate::photo_album_layout::{
    album_columns, album_grid_width, album_row_plan, collapse_limit, row_height, row_tile_widths,
    visible_tiles, ALBUM_GAP,
};

/// Height of the header row above the mosaic.
const HEADER_H: f32 = 26.0;
/// Corner radius of each tile.
const TILE_ROUNDING: f32 = 6.0;

/// Rendered width of an album bubble. Every mosaic row fills the full grid width.
pub(super) fn album_rendered_width(count: usize, max_text_width: f32) -> f32 {
    album_grid_width(count, max_text_width)
}

/// `(position of the photo's Zalo album in the run, slot inside that album)`.
type AlbumSortKey = (usize, u32);

/// Album order: Zalo albums in the order they arrived, then each photo's slot in its album.
/// One run can hold several albums when Zalo split a large send.
pub(crate) fn album_display_order<'a>(album: &[(usize, &'a ChatMessage)]) -> Vec<(usize, &'a ChatMessage)> {
    let mut groups: Vec<&str> = Vec::new();
    let mut keyed: Vec<(AlbumSortKey, (usize, &ChatMessage))> = album
        .iter()
        .map(|&(idx, m)| {
            let (gid, slot) = m
                .media_group
                .as_ref()
                .map(|g| (g.id.as_str(), g.index))
                .unwrap_or(("", 0));
            let rank = groups.iter().position(|g| *g == gid).unwrap_or_else(|| {
                groups.push(gid);
                groups.len() - 1
            });
            ((rank, slot), (idx, m))
        })
        .collect();
    keyed.sort_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, v)| v).collect()
}

/// Inputs shared by an album bubble and every tile in it.
pub(super) struct AlbumRenderCtx<'a, 'b> {
    /// Name shown as the sender in the image viewer and the context menu.
    pub sender_label: &'a str,
    pub pal: &'a ThemePalette,
    pub text_col: Color32,
    pub sticker_textures: &'a HashMap<String, TextureHandle>,
    pub loading_stickers: &'b mut HashSet<String>,
    pub failed_stickers: &'a HashMap<String, (u8, std::time::Instant)>,
    pub emoji_textures: &'a HashMap<String, TextureHandle>,
}

/// Egui memory id of an album, derived from its first photo in display order so the grid and
/// a quote jump address the same album. Two albums in one view never share it.
fn album_root_id(first: &ChatMessage) -> Id {
    Id::new(("photo_album", &first.id, first.ts))
}

/// Egui memory slot naming the album photo a quote jump is scrolling to.
fn jump_target_slot() -> Id {
    Id::new("photo_album_jump_target")
}

/// Egui memory slot holding where that photo's tile was drawn this frame.
fn jump_tile_slot() -> Id {
    Id::new("photo_album_jump_tile")
}

/// Prepare a quote jump to `target_msg_id` inside `album`: expand the album so the photo gets a
/// tile, and ask the grid to record that tile's rect so the jump scrolls to the photo itself
/// rather than the middle of a tall album.
pub(crate) fn prepare_album_jump(
    ctx: &egui::Context,
    album: &[(usize, &ChatMessage)],
    target_msg_id: &str,
) {
    let Some(&(_, first)) = album_display_order(album).first() else {
        return;
    };
    let expand_id = album_root_id(first).with("expanded");
    ctx.data_mut(|d| {
        d.insert_temp(expand_id, true);
        d.insert_temp(jump_target_slot(), target_msg_id.to_string());
        d.remove::<Rect>(jump_tile_slot());
    });
}

/// Remember where `msg`'s tile was drawn when a quote jump is scrolling to it.
fn record_jump_tile(ui: &egui::Ui, msg: &ChatMessage, rect: Rect) {
    if ui
        .data(|d| d.get_temp::<String>(jump_target_slot()))
        .is_some_and(|target| target == msg.id)
    {
        ui.data_mut(|d| d.insert_temp(jump_tile_slot(), rect));
    }
}

/// Rect of the tile recorded since [`prepare_album_jump`], ending that jump request.
pub(crate) fn take_album_jump_tile(ctx: &egui::Context) -> Option<Rect> {
    ctx.data_mut(|d| {
        d.remove::<String>(jump_target_slot());
        let rect = d.get_temp::<Rect>(jump_tile_slot());
        d.remove::<Rect>(jump_tile_slot());
        rect
    })
}

/// Draw an album as a mosaic of center-cropped tiles under a header with the photo count and
/// a "save all" button. Clicking a tile opens it; the "+N" tile expands the album.
pub(super) fn render_photo_album_grid(
    ui: &mut egui::Ui,
    album: &[(usize, &ChatMessage)],
    max_text_width: f32,
    cx: &mut AlbumRenderCtx<'_, '_>,
) -> Option<BubbleAction> {
    let pal = cx.pal;
    let text_col = cx.text_col;
    let mut action = None;
    let members = album_display_order(album);
    let &(_, first) = members.first()?;
    let total = members.len();
    let grid_w = album_grid_width(total, max_text_width);
    // Every id below derives from the album's first message, so two albums in one view never
    // share a widget id (shared ids leave only the last button clickable).
    let album_id = album_root_id(first);
    let expand_id = album_id.with("expanded");
    let expanded = ui.data(|d| d.get_temp::<bool>(expand_id)).unwrap_or(false);
    let (shown, hidden) = visible_tiles(total, expanded);
    let collapsible = collapse_limit(total).is_some();

    ui.spacing_mut().item_spacing = Vec2::splat(ALBUM_GAP);
    match album_header(ui, album_id, pal, grid_w, total, expanded && collapsible) {
        Some(HeaderClick::SaveAll) => {
            action = Some(save_album_action(&members, cx.failed_stickers));
        }
        Some(HeaderClick::Collapse) => {
            ui.data_mut(|d| {
                d.insert_temp(expand_id, false);
            });
        }
        None => {}
    }

    let mut next = 0usize;
    for cols in album_row_plan(shown, album_columns(total)) {
        let h = row_height(cols, grid_w);
        let widths = row_tile_widths(cols, grid_w);
        ui.horizontal(|ui| {
            for w in widths {
                let (member_idx, m) = members[next];
                let overflow = (next + 1 == shown && hidden > 0).then_some(hidden);
                next += 1;
                let tile = AlbumTile {
                    msg: m,
                    member_idx,
                    size: Vec2::new(w, h),
                    overflow,
                };
                match render_album_tile(ui, &tile, cx) {
                    Some(TileClick::Expand) => {
                        ui.data_mut(|d| {
                            d.insert_temp(expand_id, true);
                        });
                    }
                    Some(TileClick::Action(a)) => action = Some(a),
                    None => {}
                }
            }
        });
    }

    // A long expanded album pushes the header off screen, so collapsing is offered at the end
    // as well.
    if expanded && collapsible && album_footer(ui, album_id, pal, grid_w) {
        ui.data_mut(|d| d.insert_temp(expand_id, false));
    }

    if let Some(cap) = members
        .iter()
        .find_map(|(_, m)| extract_photo_user_caption(m))
    {
        ui.add_space(5.0);
        if let Some(name) = render_chat_markdown_block(ui, cap, text_col, pal) {
            if action.is_none() {
                action = Some(BubbleAction::OpenMentionProfile { name });
            }
        }
    }
    action
}

/// Row under an expanded album with a centered "collapse" pill; true when it was clicked.
fn album_footer(ui: &mut egui::Ui, album_id: Id, pal: &ThemePalette, grid_w: f32) -> bool {
    let (row, _) = ui.allocate_exact_size(Vec2::new(grid_w, HEADER_H + 2.0), Sense::hover());
    let label = "Thu gọn";
    let probe = header_pill(ui, row, row.right(), label, Some(lucide::CHEVRON_UP));
    let rect = probe.translate(Vec2::new(row.center().x - probe.center().x, 0.0));
    let resp = ui
        .interact(rect, album_id.with("fold_footer"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    paint_header_pill(ui, rect, label, Some(lucide::CHEVRON_UP), pal, &resp, false);
    resp.clicked()
}

/// One photo slot in the mosaic.
struct AlbumTile<'a> {
    msg: &'a ChatMessage,
    member_idx: usize,
    size: Vec2,
    /// Photos hidden behind this tile while the album is collapsed.
    overflow: Option<usize>,
}

enum TileClick {
    Expand,
    Action(BubbleAction),
}

enum HeaderClick {
    SaveAll,
    Collapse,
}

/// Header row: photo count on the left, "collapse" (when expanded) and "save all" on the right.
fn album_header(
    ui: &mut egui::Ui,
    album_id: Id,
    pal: &ThemePalette,
    grid_w: f32,
    total: usize,
    expanded: bool,
) -> Option<HeaderClick> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(grid_w, HEADER_H), Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let label_col = pal.text_secondary;
    draw_lucide_icon(
        &painter,
        Pos2::new(rect.left() + 8.0, rect.center().y),
        lucide::IMAGE,
        14.0,
        label_col,
    );
    painter.text(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{total} ảnh"),
        FontId::proportional(12.5),
        label_col,
    );

    let mut click = None;
    let mut right = rect.right();
    let save_rect = header_pill(ui, rect, right, "Tải tất cả", Some(lucide::DOWNLOAD));
    let save_resp = ui
        .interact(
            save_rect,
            album_id.with("save_all"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(
            "Tải toàn bộ ảnh gốc vào một thư mục mới trong thư mục tải về, đặt theo tên đoạn chat và thời điểm tải",
        );
    paint_header_pill(
        ui,
        save_rect,
        "Tải tất cả",
        Some(lucide::DOWNLOAD),
        pal,
        &save_resp,
        true,
    );
    if save_resp.clicked() {
        click = Some(HeaderClick::SaveAll);
    }
    right = save_rect.left() - 6.0;

    // `expanded` is only true for albums that can collapse.
    if expanded {
        let fold_rect = header_pill(ui, rect, right, "Thu gọn", None);
        let fold_resp = ui
            .interact(fold_rect, album_id.with("fold_header"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        paint_header_pill(ui, fold_rect, "Thu gọn", None, pal, &fold_resp, false);
        if fold_resp.clicked() {
            click = Some(HeaderClick::Collapse);
        }
    }
    click
}

const PILL_FONT: f32 = 12.0;
const PILL_ICON: f32 = 13.0;

/// Rect of a header pill whose right edge sits at `right`, vertically centered in `row`.
fn header_pill(ui: &egui::Ui, row: Rect, right: f32, label: &str, icon: Option<&str>) -> Rect {
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(
            label.to_string(),
            FontId::proportional(PILL_FONT),
            Color32::WHITE,
        )
        .size()
        .x
    });
    let icon_w = if icon.is_some() { PILL_ICON + 5.0 } else { 0.0 };
    let w = (text_w + icon_w + 20.0).ceil();
    Rect::from_min_size(
        Pos2::new(right - w, row.center().y - 11.0),
        Vec2::new(w, 22.0),
    )
}

/// Paint a header pill: the primary action is tinted with the accent, secondary ones stay neutral.
fn paint_header_pill(
    ui: &egui::Ui,
    rect: Rect,
    label: &str,
    icon: Option<&str>,
    pal: &ThemePalette,
    resp: &egui::Response,
    primary: bool,
) {
    let painter = ui.painter();
    // Opaque fills only: a tinted, see-through accent reads as disabled and drops text
    // contrast below 4.5:1 on the dark canvas.
    let (fill, stroke, fg) = match (primary, resp.hovered()) {
        (true, false) => (pal.bg_elevated, pal.border, pal.text_primary),
        (true, true) => (pal.primary, pal.primary, pal.primary_fg),
        (false, false) => (
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            pal.text_secondary,
        ),
        (false, true) => (pal.bg_hover, pal.border, pal.text_primary),
    };
    painter.rect_filled(rect, CornerRadius::same(11), fill);
    if stroke != Color32::TRANSPARENT {
        painter.rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.0_f32, stroke), egui::StrokeKind::Middle);
    }
    let mut x = rect.left() + 10.0;
    if let Some(icon) = icon {
        draw_lucide_icon(
            painter,
            Pos2::new(x + PILL_ICON * 0.5, rect.center().y),
            icon,
            PILL_ICON,
            fg,
        );
        x += PILL_ICON + 5.0;
    }
    painter.text(
        Pos2::new(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(PILL_FONT),
        fg,
    );
}

/// URL that "save all" downloads for one photo: the local backup copy when the photo came
/// from a backup, else the original-resolution photo when Zalo sent a safe one, else the same
/// target the viewer opens.
fn album_download_url(msg: &ChatMessage, thumb_url: &str) -> String {
    if msg.backup_media_ref.is_some() {
        return photo_open_target(msg, thumb_url);
    }
    msg.photo_original_url
        .as_deref()
        .filter(|u| !u.is_empty() && crate::chat::is_safe_external_image_url(u))
        .map(str::to_string)
        .unwrap_or_else(|| photo_open_target(msg, thumb_url))
}

/// Full-size URL and file-name hint for every photo in the album, in album order.
fn save_album_action(
    members: &[(usize, &ChatMessage)],
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
) -> BubbleAction {
    // A photo without any usable URL stays in the list with an empty URL so the save result
    // counts it as failed instead of silently dropping it.
    let items = members
        .iter()
        .map(|(_, m)| {
            let url = photo_effective_url(m, failed_stickers)
                .map(|thumb| album_download_url(m, thumb))
                .unwrap_or_default();
            (url, m.link_title.clone().unwrap_or_default())
        })
        .collect();
    BubbleAction::SaveAlbum {
        album_key: members
            .first()
            .map(|(_, m)| format!("album:{}:{}", m.id, m.ts))
            .unwrap_or_default(),
        items,
    }
}

/// Dim a tile under the "+N" counter of photos hidden while the album is collapsed.
fn paint_overflow_counter(ui: &egui::Ui, resp: &egui::Response, more: usize, size: Vec2) {
    let alpha = if resp.hovered() { 120 } else { 150 };
    ui.painter().rect_filled(
        resp.rect,
        CornerRadius::same((TILE_ROUNDING).round() as u8),
        Color32::from_rgba_unmultiplied(8, 12, 20, alpha),
    );
    ui.painter().text(
        resp.rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("+{more}"),
        FontId::proportional((size.y * 0.24).clamp(18.0, 30.0)),
        Color32::WHITE,
    );
}

/// Draw one tile: the cropped thumbnail (or a placeholder), hover ring, per-photo save button
/// and context menu. With `overflow` set it dims the photo under a "+N" counter that expands
/// the album when clicked.
fn render_album_tile(
    ui: &mut egui::Ui,
    tile: &AlbumTile<'_>,
    cx: &mut AlbumRenderCtx<'_, '_>,
) -> Option<TileClick> {
    let AlbumRenderCtx {
        sender_label,
        pal,
        text_col,
        sticker_textures,
        failed_stickers,
        emoji_textures,
        ..
    } = *cx;
    let loading_stickers = &mut *cx.loading_stickers;
    let m = tile.msg;
    let size = tile.size;
    let Some(thumb_url) = photo_effective_url(m, failed_stickers) else {
        // Keep the mosaic aligned even when a photo has no usable URL; in the "+N" slot it
        // still has to expand the album, or the hidden photos become unreachable.
        let sense = if tile.overflow.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        record_jump_tile(ui, m, rect);
        ui.painter().rect_filled(
            rect,
            CornerRadius::same((TILE_ROUNDING).round() as u8),
            text_col.linear_multiply(0.06),
        );
        let more = tile.overflow?;
        paint_overflow_counter(ui, &resp, more, size);
        return resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Xem thêm {more} ảnh"))
            .clicked()
            .then_some(TileClick::Expand);
    };
    let key = crate::gui::thumb_cache_key(thumb_url);
    crate::gui::queue_sticker_fetch(
        sticker_textures,
        loading_stickers,
        failed_stickers,
        key.clone(),
        thumb_url.to_string(),
    );
    let open_target = photo_open_target(m, thumb_url);
    let is_exhausted = !sticker_textures.contains_key(&key)
        && crate::gui::is_sticker_fetch_exhausted(failed_stickers, &key);
    let resp = match sticker_textures.get(&key) {
        Some(tex) => {
            crate::gui::mark_texture_used(&key);
            let [tw, th] = tex.size();
            ui.add(
                egui::Image::new(tex)
                    .uv(cover_uv_for(tw as f32, th as f32, size.x / size.y.max(1.0)))
                    .fit_to_exact_size(size)
                    .maintain_aspect_ratio(false)
                    .corner_radius(CornerRadius::same((TILE_ROUNDING).round() as u8))
                    .sense(Sense::click()),
            )
        }
        None => {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same((TILE_ROUNDING).round() as u8),
                text_col.linear_multiply(0.06),
            );
            if tile.overflow.is_none() {
                draw_icon_image(
                    ui.painter(),
                    rect.center() - Vec2::new(0.0, if is_exhausted { 8.0 } else { 0.0 }),
                    20.0,
                    text_col.linear_multiply(0.4),
                );
                if is_exhausted {
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 14.0),
                        egui::Align2::CENTER_CENTER,
                        "Lỗi ảnh",
                        FontId::proportional(10.5),
                        text_col.linear_multiply(0.65),
                    );
                }
            }
            resp
        }
    };

    record_jump_tile(ui, m, resp.rect);

    if let Some(more) = tile.overflow {
        paint_overflow_counter(ui, &resp, more, size);
    } else if resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same((TILE_ROUNDING).round() as u8),
            Stroke::new(1.6_f32, pal.primary),
            egui::StrokeKind::Middle,
        );
    }

    let save_clicked = tile.overflow.is_none()
        && media_save_overlay(ui, resp.rect, Id::new(("album_save", &m.id, m.ts)));
    // Each tile has its own menu so reply / delete / recall hit this photo, not the album's
    // first one.
    let menu_action = bubble_context_menu(
        ui,
        &resp,
        m,
        tile.member_idx,
        pal,
        emoji_textures,
        true,
        sender_label,
        false,
    )
    .map(|a| BubbleAction::AlbumMember {
        idx: tile.member_idx,
        action: Box::new(a),
    });
    let hover_text = match (tile.overflow, is_exhausted) {
        (Some(more), _) => format!("Xem thêm {more} ảnh"),
        (None, true) => "Ảnh không khả dụng · Nhấn để thử tải lại".to_string(),
        (None, false) => "Bấm để xem ảnh phóng to trong ứng dụng".to_string(),
    };
    let clicked = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hover_text)
        .clicked();

    if save_clicked {
        return Some(TileClick::Action(BubbleAction::SaveMedia {
            url: open_target,
            file_name: m.link_title.clone().unwrap_or_else(|| "Hình ảnh".into()),
        }));
    }
    if clicked {
        if tile.overflow.is_some() {
            return Some(TileClick::Expand);
        }
        return Some(TileClick::Action(if is_exhausted {
            BubbleAction::RetryMediaFetch {
                key,
                url: thumb_url.to_string(),
            }
        } else {
            BubbleAction::OpenImagePopup {
                tex_key: key,
                full_url: open_target,
                title: "Hình ảnh".to_string(),
                sender: sender_label.to_string(),
                time: m.time.clone(),
            }
        }));
    }
    menu_action.map(TileClick::Action)
}
