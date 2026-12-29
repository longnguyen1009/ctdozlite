//! Native `egui` Host UI Kit (`UiNode` renderer), Extension Sidebar Tab view,
//! Permission Consent Modal, and Extensions Manager Settings UI.

use super::theme::{font_family_semibold, lucide, parse_hex_color, ThemePalette};
use crate::extension_host::{ExtensionRuntimeStatus, UiNode};
use crate::extension_manifest::{ExtensionRegistry, ExtensionTier, RegisteredExtension};
use crate::extension_store::StoreIndex;
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Pos2, RichText, Sense,
    Stroke, Vec2,
};
use std::collections::HashMap;

/// Action emitted by the Extensions Manager UI in Settings.
pub(super) enum ExtensionUiAction {
    ToggleEnable { ext_id: String, enable: bool },
    RequestConsent { ext_id: String },
    RestartSidecar { ext_id: String },
    Uninstall { ext_id: String },
    ReloadAll,
    OpenExtensionsFolder,
    FetchStoreIndex,
    InstallFromStore { entry_id: String },
}

/// Render a declarative [`UiNode`] tree natively in `egui` using `pal`.
/// Returns `Some(action_id)` when the user clicks a button/list item or presses Enter in a `TextInput`.
pub(super) fn render_ui_node(
    ui: &mut egui::Ui,
    node: &UiNode,
    pal: &ThemePalette,
    fields: &mut HashMap<String, String>,
) -> Option<String> {
    let mut triggered: Option<String> = None;
    match node {
        UiNode::Column { children } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for ch in children {
                    if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                        triggered = Some(act);
                    }
                }
            });
        }
        UiNode::Row { children } => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                for ch in children {
                    if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                        triggered = Some(act);
                    }
                }
            });
        }
        UiNode::Split {
            left_width,
            left,
            right,
        } => {
            let avail = ui.available_size();
            let lw = f32::from(*left_width).clamp(160.0, (avail.x * 0.45).max(160.0));
            let rw = (avail.x - lw - 12.0).max(180.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(lw, avail.y.max(200.0)),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(lw);
                        ui.set_max_width(lw);
                        if let Some(act) = render_ui_node(ui, left, pal, fields) {
                            triggered = Some(act);
                        }
                    },
                );
                let (sep_rect, _) =
                    ui.allocate_exact_size(Vec2::new(1.0, avail.y.max(200.0)), Sense::hover());
                ui.painter()
                    .rect_filled(sep_rect, CornerRadius::ZERO, pal.border);
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(rw, avail.y.max(200.0)),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(rw);
                        ui.set_max_width(rw);
                        if let Some(act) = render_ui_node(ui, right, pal, fields) {
                            triggered = Some(act);
                        }
                    },
                );
            });
        }
        UiNode::Scroll { id, children } => {
            let salt = if id.is_empty() { "ext_scroll" } else { id.as_str() };
            egui::ScrollArea::vertical()
                .id_salt(("ext_ui_scroll", salt))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for ch in children {
                        if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                            triggered = Some(act);
                        }
                    }
                });
        }
        UiNode::Card { children } => {
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    for ch in children {
                        if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                            triggered = Some(act);
                        }
                    }
                });
        }
        UiNode::Divider => {
            ui.separator();
        }
        UiNode::Heading { text } => {
            ui.label(
                RichText::new(text)
                    .font(FontId::new(15.5, font_family_semibold()))
                    .color(pal.text_primary),
            );
        }
        UiNode::Text { text } => {
            ui.add(
                egui::Label::new(RichText::new(text).size(13.5).color(pal.text_primary)).wrap(),
            );
        }
        UiNode::Muted { text } => {
            ui.add(
                egui::Label::new(RichText::new(text).size(12.0).color(pal.text_secondary)).wrap(),
            );
        }
        UiNode::Badge { text } => {
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.primary))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(text)
                            .size(11.5)
                            .color(pal.primary_hover)
                            .strong(),
                    );
                });
        }
        UiNode::Banner { text, tone } => {
            let accent = match tone.as_str() {
                "danger" | "error" => pal.danger,
                "warning" => pal.warning,
                "success" => pal.accent_online,
                _ => pal.primary,
            };
            egui::Frame::NONE
                .fill(pal.soft_tint(accent))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(accent)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(pal.text_primary)).wrap());
                });
        }
        UiNode::EmptyState { title, subtitle } => {
            ui.vertical_centered(|ui| {
                ui.add_space(36.0);
                ui.label(
                    RichText::new(title)
                        .font(FontId::new(15.0, font_family_semibold()))
                        .color(pal.text_primary),
                );
                if !subtitle.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(subtitle).size(12.5).color(pal.text_secondary));
                }
            });
        }
        UiNode::ListItem {
            id: _,
            title,
            subtitle,
            meta,
            badge,
            selected,
            action_id,
        } => {
            let w = ui.available_width().max(120.0);
            let h = if subtitle.is_empty() { 38.0 } else { 54.0 };
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
            let fill = if *selected {
                pal.bg_selected
            } else if resp.hovered() {
                pal.bg_hover
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
            ui.painter().text(
                Pos2::new(rect.left() + 10.0, rect.top() + 15.0),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::new(13.0, font_family_semibold()),
                pal.text_primary,
            );
            if !meta.is_empty() {
                ui.painter().text(
                    Pos2::new(rect.right() - 10.0, rect.top() + 15.0),
                    egui::Align2::RIGHT_CENTER,
                    meta,
                    FontId::proportional(11.0),
                    pal.text_muted,
                );
            }
            if !subtitle.is_empty() {
                ui.painter().text(
                    Pos2::new(rect.left() + 10.0, rect.top() + 36.0),
                    egui::Align2::LEFT_CENTER,
                    subtitle,
                    FontId::proportional(11.5),
                    pal.text_secondary,
                );
            }
            if !badge.is_empty() {
                let bc = Pos2::new(rect.right() - 18.0, rect.bottom() - 16.0);
                ui.painter().circle_filled(bc, 9.0, pal.primary);
                ui.painter().text(
                    bc,
                    egui::Align2::CENTER_CENTER,
                    badge,
                    FontId::new(10.0, font_family_semibold()),
                    pal.primary_fg,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                triggered = Some(action_id.clone());
            }
        }
        UiNode::Button {
            label,
            variant,
            action_id,
        } => {
            let is_primary = variant == "primary";
            let is_danger = variant == "danger";
            let btn = egui::Button::new(
                RichText::new(label)
                    .size(12.5)
                    .color(if is_primary {
                        pal.primary_fg
                    } else if is_danger {
                        pal.danger_text
                    } else {
                        pal.text_primary
                    })
                    .strong(),
            )
            .fill(if is_primary {
                pal.primary
            } else if is_danger {
                pal.soft_tint(pal.danger)
            } else {
                pal.bg_elevated
            })
            .stroke(Stroke::new(
                1.0_f32,
                if is_primary {
                    pal.primary
                } else if is_danger {
                    pal.soft_stroke(pal.danger)
                } else {
                    pal.border
                },
            ))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(72.0, 30.0));
            if ui
                .add(btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                triggered = Some(action_id.clone());
            }
        }
        UiNode::TextInput {
            field_id,
            placeholder,
            submit_action_id,
        } => {
            let buf = fields.entry(field_id.clone()).or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(buf)
                    .hint_text(placeholder)
                    .desired_width(ui.available_width().clamp(140.0, 520.0))
                    .margin(Margin::symmetric(10, 7)),
            );
            if let Some(act) = submit_action_id {
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    triggered = Some(act.clone());
                }
            }
        }
        UiNode::Toggle {
            field_id,
            label,
            value,
            action_id,
        } => {
            let cur = fields
                .get(field_id)
                .map(|s| s == "true")
                .unwrap_or(*value);
            let mut next = cur;
            if ui.checkbox(&mut next, label).changed() {
                fields.insert(
                    field_id.clone(),
                    if next { "true" } else { "false" }.to_string(),
                );
                triggered = Some(action_id.clone());
            }
        }
    }
    triggered
}

/// Render the full central view of an active sidecar extension tab (with Restart recovery on crash).
pub(super) fn render_extension_tab_view(
    ui: &mut egui::Ui,
    ext_name: &str,
    status: &ExtensionRuntimeStatus,
    tree: Option<&UiNode>,
    pal: &ThemePalette,
    fields: &mut HashMap<String, String>,
) -> (Option<String>, bool) {
    let mut ui_action: Option<String> = None;
    let mut restart_clicked = false;

    egui::Frame::NONE
        .fill(pal.bg_chat_canvas)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            match status {
                ExtensionRuntimeStatus::Crashed(err) => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        ui.label(
                            RichText::new(format!("Tiện ích \"{ext_name}\" đã dừng bất ngờ"))
                                .font(FontId::new(15.5, font_family_semibold()))
                                .color(pal.danger_text),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).size(12.5).color(pal.text_secondary));
                        ui.add_space(14.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Khởi động lại Extension")
                                        .size(13.0)
                                        .color(pal.primary_fg)
                                        .strong(),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(180.0, 34.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            restart_clicked = true;
                        }
                    });
                }
                ExtensionRuntimeStatus::Starting | ExtensionRuntimeStatus::Stopped => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        ui.spinner();
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("Đang khởi động tiện ích \"{ext_name}\"…"))
                                .size(13.5)
                                .color(pal.text_secondary),
                        );
                    });
                }
                ExtensionRuntimeStatus::Running => {
                    if let Some(node) = tree {
                        ui_action = render_ui_node(ui, node, pal, fields);
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(48.0);
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Đang tải giao diện tiện ích…")
                                    .size(13.0)
                                    .color(pal.text_secondary),
                            );
                        });
                    }
                }
            }
        });

    (ui_action, restart_clicked)
}

/// Render the explicit Permission Consent Modal before enabling a Tier-2 sidecar extension.
/// Returns `Some(true)` on Approve, `Some(false)` on Cancel.
pub(super) fn render_permission_consent_modal(
    ctx: &egui::Context,
    ext: &RegisteredExtension,
    pal: &ThemePalette,
) -> Option<bool> {
    let mut decision: Option<bool> = None;
    egui::Window::new("Xác nhận quyền tiện ích mở rộng")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!(
                    "Bật tiện ích \"{}\" (v{})?",
                    ext.manifest.name, ext.manifest.version
                ))
                .font(FontId::new(14.5, font_family_semibold()))
                .color(pal.text_primary),
            );
            if !ext.manifest.author.is_empty() {
                ui.label(
                    RichText::new(format!("Tác giả: {}", ext.manifest.author))
                        .size(12.0)
                        .color(pal.text_secondary),
                );
            }
            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Tiện ích Tier-2 chạy tiến trình riêng trên máy tính của bạn. \
                                 ctdozlite không truyền cookie/session Zalo cho tiện ích, nhưng chỉ nên \
                                 bật tiện ích từ nguồn bạn tin tưởng.",
                            )
                            .size(12.0)
                            .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Quyền yêu cầu:")
                    .size(12.5)
                    .color(pal.text_secondary)
                    .strong(),
            );
            ui.add_space(4.0);
            if ext.manifest.permissions.is_empty() {
                ui.label(RichText::new("• Không yêu cầu quyền đặc biệt").size(12.0).color(pal.text_muted));
            } else {
                for perm in &ext.manifest.permissions {
                    ui.label(
                        RichText::new(format!("• {}", perm.label_vi()))
                            .size(12.0)
                            .color(pal.text_primary),
                    );
                }
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Hủy").size(12.5).color(pal.text_primary))
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(88.0, 32.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    decision = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Cho phép & Bật")
                                    .size(12.5)
                                    .color(pal.primary_fg)
                                    .strong(),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(130.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        decision = Some(true);
                    }
                });
            });
        });
    decision
}

/// Render the "Tiện ích mở rộng (Extensions)" section inside Settings -> Appearance.
pub(super) fn render_extensions_manager_section(
    ui: &mut egui::Ui,
    card_w: f32,
    registry: &ExtensionRegistry,
    statuses: &HashMap<String, ExtensionRuntimeStatus>,
    store_index: Option<&StoreIndex>,
    store_loading: bool,
    pal: &ThemePalette,
) -> Option<ExtensionUiAction> {
    let mut action: Option<ExtensionUiAction> = None;

    ui.set_min_width(card_w);
    ui.set_max_width(card_w);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{}  Tải lại tiện ích", lucide::REFRESH))
                        .size(12.0)
                        .color(pal.text_primary),
                )
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(124.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::ReloadAll);
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{}  Mở thư mục plugin/extension/", lucide::FOLDER_OPEN))
                        .size(12.0)
                        .color(pal.text_primary),
                )
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(150.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::OpenExtensionsFolder);
        }
        let store_lbl = if store_loading {
            "Đang tải kho cộng đồng…".to_string()
        } else {
            format!("{}  Khám phá kho cộng đồng", lucide::GLOBE)
        };
        if ui
            .add_enabled(
                !store_loading,
                egui::Button::new(
                    RichText::new(store_lbl)
                        .size(12.0)
                        .color(pal.primary_fg)
                        .strong(),
                )
                .fill(pal.primary)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(160.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::FetchStoreIndex);
        }
    });

    ui.add_space(10.0);
    if registry.extensions.is_empty() {
        ui.label(
            RichText::new(
                "Chưa cài tiện ích mở rộng nào trong plugin/extension/. Bấm \"Khám phá kho cộng đồng\" \
                 hoặc thả thư mục chứa manifest.json vào plugin/extension/.",
            )
            .size(12.0)
            .color(pal.text_secondary),
        );
    } else {
        for ext in &registry.extensions {
            egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width((card_w - 22.0).max(180.0));
                    ui.horizontal(|ui| {
                        let tier_tag = match ext.manifest.tier {
                            ExtensionTier::Declarative => "Declarative",
                            ExtensionTier::Sidecar => "Sidecar (Rust/App)",
                        };
                        ui.label(
                            RichText::new(&ext.manifest.name)
                                .font(FontId::new(13.0, font_family_semibold()))
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("v{} · {tier_tag}", ext.manifest.version))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        if ext.manifest.tier == ExtensionTier::Sidecar {
                            let st = statuses
                                .get(&ext.manifest.id)
                                .unwrap_or(&ExtensionRuntimeStatus::Stopped);
                            let (dot_col, st_txt) = match st {
                                ExtensionRuntimeStatus::Running => (pal.accent_online, "Đang chạy"),
                                ExtensionRuntimeStatus::Starting => (pal.warning, "Đang bật…"),
                                ExtensionRuntimeStatus::Crashed(_) => (pal.danger, "Lỗi"),
                                ExtensionRuntimeStatus::Stopped => (pal.text_muted, "Tạm dừng"),
                            };
                            ui.label(RichText::new(format!("● {st_txt}")).size(11.0).color(dot_col));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !ext.builtin {
                                if ui
                                    .small_button("Gỡ")
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::Uninstall {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                }
                            }
                            if ext.manifest.tier == ExtensionTier::Sidecar && ext.enabled {
                                if ui
                                    .small_button("Khởi động lại")
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::RestartSidecar {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                }
                            }
                            let toggle_lbl = if ext.enabled { "Tắt" } else { "Bật" };
                            if ui
                                .small_button(toggle_lbl)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                if !ext.enabled && ext.manifest.tier == ExtensionTier::Sidecar {
                                    action = Some(ExtensionUiAction::RequestConsent {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                } else {
                                    action = Some(ExtensionUiAction::ToggleEnable {
                                        ext_id: ext.manifest.id.clone(),
                                        enable: !ext.enabled,
                                    });
                                }
                            }
                        });
                    });
                    if !ext.manifest.description.is_empty() {
                        ui.label(
                            RichText::new(&ext.manifest.description)
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    }
                    if ext.needs_reconsent {
                        ui.label(
                            RichText::new("⚠ Yêu cầu quyền mới — bấm Bật để xem và xác nhận lại.")
                                .size(11.0)
                                .color(pal.warning),
                        );
                    }
                });
            ui.add_space(6.0);
        }
    }

    if let Some(store) = store_index {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "Kho cộng đồng ({} tiện ích)",
                store.extensions.len()
            ))
            .font(FontId::new(13.0, font_family_semibold()))
            .color(pal.text_primary),
        );
        ui.add_space(6.0);
        for item in &store.extensions {
            let installed = registry
                .extensions
                .iter()
                .any(|e| e.manifest.id == item.id);
            egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width((card_w - 22.0).max(180.0));
                    ui.horizontal(|ui| {
                        for hex in item.preview_colors.iter().take(3) {
                            if let Some(c) = parse_hex_color(hex) {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 5.0, c);
                            }
                        }
                        ui.label(
                            RichText::new(&item.name)
                                .font(FontId::new(12.5, font_family_semibold()))
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("v{} · {}", item.version, item.author))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let lbl = if installed { "Cập nhật" } else { "Cài đặt" };
                            if ui
                                .small_button(lbl)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                action = Some(ExtensionUiAction::InstallFromStore {
                                    entry_id: item.id.clone(),
                                });
                            }
                        });
                    });
                    if !item.description.is_empty() {
                        ui.label(
                            RichText::new(&item.description)
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    }
                });
            ui.add_space(6.0);
        }
    }

    if !registry.warnings.is_empty() {
        ui.add_space(6.0);
        for w in registry.warnings.iter().take(3) {
            ui.label(RichText::new(format!("⚠ {w}")).size(11.0).color(pal.warning));
        }
    }

    action
}
