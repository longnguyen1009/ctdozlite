use super::*;

// ---------------------------------------------------------------------------
// Semantic Design System Tokens (UI/UX Pro Max — Minimalism & Swiss Style)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(super) struct ThemePalette {
    pub(super) is_dark: bool,
    pub(super) bg_app: Color32,
    pub(super) bg_sidebar: Color32,
    pub(super) bg_chat_canvas: Color32,
    pub(super) bg_elevated: Color32,
    pub(super) bg_hover: Color32,
    pub(super) bg_selected: Color32,
    pub(super) bg_input: Color32,
    pub(super) bg_input_track: Color32,
    pub(super) border: Color32,
    pub(super) text_primary: Color32,
    pub(super) text_secondary: Color32,
    pub(super) text_muted: Color32,
    pub(super) primary: Color32,
    pub(super) primary_hover: Color32,
    pub(super) accent_online: Color32,
    pub(super) danger: Color32,
    pub(super) danger_text: Color32,
    pub(super) warning: Color32,
    pub(super) reaction_star: Color32,
    pub(super) code_bg: Color32,
    pub(super) link_text: Color32,
    pub(super) primary_fg: Color32,
    pub(super) bubble_out_bg: Color32,
    pub(super) bubble_out_text: Color32,
    pub(super) bubble_out_meta: Color32,
    pub(super) bubble_in_bg: Color32,
    pub(super) bubble_in_border: Color32,
    pub(super) bubble_in_text: Color32,
    pub(super) bubble_in_meta: Color32,
}

pub(crate) fn relative_luminance(c: Color32) -> f32 {
    let srgb_to_linear = |v: u8| -> f32 {
        let vf = v as f32 / 255.0;
        if vf <= 0.04045 {
            vf / 12.92
        } else {
            ((vf + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * srgb_to_linear(c.r()) + 0.7152 * srgb_to_linear(c.g()) + 0.0722 * srgb_to_linear(c.b())
}

pub(crate) fn contrast_ratio(c1: Color32, c2: Color32) -> f32 {
    let l1 = relative_luminance(c1);
    let l2 = relative_luminance(c2);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

impl ThemePalette {
    pub(super) fn soft_tint(&self, accent: Color32) -> Color32 {
        accent.gamma_multiply(if self.is_dark { 0.14 } else { 0.08 })
    }

    pub(super) fn soft_stroke(&self, accent: Color32) -> Color32 {
        accent.gamma_multiply(if self.is_dark { 0.42 } else { 0.30 })
    }

    pub(super) fn stranger_fg(&self) -> Color32 {
        if self.is_dark {
            Color32::from_rgb(251, 146, 60)
        } else {
            Color32::from_rgb(180, 60, 10)
        }
    }

    pub(super) fn dark() -> Self {
        // Atom One Dark + WCAG 2.1 AA compliant contrast tokens (>= 4.5:1)
        Self {
            is_dark: true,
            bg_app: Color32::from_rgb(34, 38, 43),          // #22262B
            bg_sidebar: Color32::from_rgb(34, 38, 43),      // #22262B
            bg_chat_canvas: Color32::from_rgb(29, 32, 37),  // #1D2025
            bg_elevated: Color32::from_rgb(40, 45, 51),     // #282D33
            bg_hover: Color32::from_rgb(46, 51, 58),        // #2E333A
            bg_selected: Color32::from_rgb(31, 52, 77),     // #1F344D
            bg_input: Color32::from_rgb(26, 29, 34),        // #1A1D22 (darker than bg_elevated)
            bg_input_track: Color32::from_rgb(31, 35, 41),  // #1F2329 segmented track
            border: Color32::from_rgb(55, 61, 69),          // #373D45
            text_primary: Color32::from_rgb(230, 233, 238), // #E6E9EE
            text_secondary: Color32::from_rgb(170, 178, 190), // #AAB2BE
            text_muted: Color32::from_rgb(142, 150, 164),   // #8E96A4 (4.66-5.48:1)
            primary: Color32::from_rgb(37, 99, 235),        // #2563EB (5.17:1 with white)
            primary_hover: Color32::from_rgb(96, 165, 250), // #60A5FA (4.99-5.51:1 on dark)
            accent_online: Color32::from_rgb(74, 222, 128), // #4ADE80 (7.96-9.37:1 on dark)
            danger: Color32::from_rgb(220, 38, 38),         // #DC2626 (4.83:1 with white)
            danger_text: Color32::from_rgb(248, 113, 113),  // #F87171 (5.02-5.91:1 on dark)
            warning: Color32::from_rgb(251, 191, 36),       // #FBBF24 (8.31-9.79:1 on dark)
            reaction_star: Color32::from_rgb(251, 191, 36), // #FBBF24
            code_bg: Color32::from_rgb(22, 25, 29),         // #16191D
            link_text: Color32::from_rgb(96, 165, 250),     // #60A5FA
            primary_fg: Color32::WHITE,
            bubble_out_bg: Color32::from_rgb(31, 52, 77),     // #1F344D
            bubble_out_text: Color32::from_rgb(235, 240, 246), // #EBF0F6
            bubble_out_meta: Color32::from_rgb(157, 178, 204), // #9DB2CC (5.84:1)
            bubble_in_bg: Color32::from_rgb(40, 45, 51),      // #282D33
            bubble_in_border: Color32::from_rgb(55, 61, 69),  // #373D45
            bubble_in_text: Color32::from_rgb(230, 233, 238), // #E6E9EE
            bubble_in_meta: Color32::from_rgb(150, 159, 174), // #969FAE (5.20:1)
        }
    }

    pub(super) fn light() -> Self {
        // Zalo PC Light + layered surface depth + WCAG 2.1 AA contrast (>= 4.5:1)
        Self {
            is_dark: false,
            bg_app: Color32::from_rgb(248, 250, 252),         // #F8FAFC
            bg_sidebar: Color32::from_rgb(248, 250, 252),     // #F8FAFC
            bg_chat_canvas: Color32::from_rgb(235, 240, 247), // #EBF0F7
            bg_elevated: Color32::WHITE,                      // #FFFFFF
            bg_hover: Color32::from_rgb(237, 242, 247),       // #EDF2F7
            bg_selected: Color32::from_rgb(229, 241, 255),    // #E5F1FF
            bg_input: Color32::WHITE,                         // #FFFFFF
            bg_input_track: Color32::from_rgb(230, 236, 245), // #E6ECF5 segmented track
            border: Color32::from_rgb(203, 213, 225),         // #CBD5E1
            text_primary: Color32::from_rgb(15, 23, 42),      // #0F172A
            text_secondary: Color32::from_rgb(71, 85, 105),   // #475569
            text_muted: Color32::from_rgb(92, 100, 112),      // #5C6470 (5.22-5.98:1)
            primary: Color32::from_rgb(0, 104, 255),          // #0068FF (4.75:1 with white)
            primary_hover: Color32::from_rgb(0, 85, 212),     // #0055D4 (5.65:1 on #E5F1FF)
            accent_online: Color32::from_rgb(4, 120, 87),     // #047857 (4.79-5.48:1)
            danger: Color32::from_rgb(195, 24, 24),           // #C31818 (5.30-6.06:1)
            danger_text: Color32::from_rgb(195, 24, 24),      // #C31818
            warning: Color32::from_rgb(154, 91, 0),           // #9A5B00 (4.74-5.43:1)
            reaction_star: Color32::from_rgb(154, 91, 0),     // #9A5B00
            code_bg: Color32::from_rgb(241, 245, 249),        // #F1F5F9
            link_text: Color32::from_rgb(0, 85, 212),         // #0055D4
            primary_fg: Color32::WHITE,
            bubble_out_bg: Color32::from_rgb(229, 239, 255),  // #E5EFFF
            bubble_out_text: Color32::from_rgb(15, 23, 42),   // #0F172A
            bubble_out_meta: Color32::from_rgb(67, 88, 117),  // #435875 (6.27:1)
            bubble_in_bg: Color32::WHITE,                     // #FFFFFF
            bubble_in_border: Color32::from_rgb(216, 224, 236), // #D8E0EC
            bubble_in_text: Color32::from_rgb(15, 23, 42),    // #0F172A
            bubble_in_meta: Color32::from_rgb(92, 100, 112),  // #5C6470 (5.98:1)
        }
    }

    pub(super) fn apply_to_ctx_with_anim(
        &self,
        ctx: &egui::Context,
        animations_enabled: bool,
        animation_speed: f32,
    ) {
        let target_theme = if self.is_dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        let mut style = (*ctx.style_of(target_theme)).clone();
        let mut visuals = if self.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.dark_mode = self.is_dark;

        visuals.panel_fill = self.bg_app;
        visuals.window_fill = self.bg_elevated;
        visuals.extreme_bg_color = self.bg_input;
        visuals.faint_bg_color = self.bg_hover;
        visuals.override_text_color = Some(self.text_primary);
        visuals.widgets.noninteractive.weak_bg_fill = self.bg_app;
        visuals.selection.bg_fill = if self.is_dark {
            Color32::from_rgba_unmultiplied(59, 130, 246, 128)
        } else {
            Color32::from_rgba_unmultiplied(0, 104, 255, 76)
        };
        visuals.selection.stroke = Stroke::new(1.5_f32, self.primary);

        let r = CornerRadius::same(8);
        visuals.widgets.noninteractive.bg_fill = self.bg_app;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = r;

        visuals.widgets.inactive.bg_fill = self.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = self.bg_elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = r;

        visuals.widgets.hovered.bg_fill = self.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = self.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, self.primary);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, self.text_primary);
        visuals.widgets.hovered.corner_radius = r;

        visuals.widgets.active.bg_fill = self.bg_selected;
        visuals.widgets.active.weak_bg_fill = self.bg_selected;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, self.primary);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, self.text_primary);
        visuals.widgets.active.corner_radius = r;

        visuals.widgets.open.bg_fill = self.bg_hover;
        visuals.widgets.open.weak_bg_fill = self.bg_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, self.primary);
        visuals.widgets.open.fg_stroke = Stroke::new(1.2_f32, self.text_primary);
        visuals.widgets.open.corner_radius = r;

        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if self.is_dark { 130 } else { 32 }),
        };

        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 6.0;
        style.animation_time = if animations_enabled {
            (0.12 / animation_speed.clamp(0.5, 2.0)).clamp(0.03, 0.35)
        } else {
            0.0
        };
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
        style.visuals = visuals;

        // Bind active egui::Theme, style slot, and current style so OS theme/persistence
        // never reverts widgets (Buttons, TextEdits) back to default Light visuals.
        ctx.set_theme(target_theme);
        ctx.set_style_of(target_theme, style.clone());
        ctx.set_global_style(style);
    }

    /// Load either the built-in dark/light palette or apply custom overrides from `theme.json` (#7).
    pub(super) fn load_with_custom_override(dark_mode: bool) -> Self {
        let mut base = if dark_mode {
            Self::dark()
        } else {
            Self::light()
        };
        if let Ok(raw) = std::fs::read_to_string("theme.json") {
            base.apply_json_overrides(&raw);
        }
        base
    }

    /// Load a palette resolved from a [`crate::theme_plugin::ThemePluginManifest`] (plus legacy
    /// `theme.json` overrides when the active plugin is `"default"`).
    pub(super) fn load_for_plugin(
        dark_mode: bool,
        plugin: Option<&crate::theme_plugin::ThemePluginManifest>,
    ) -> Self {
        let mut base = if dark_mode {
            Self::dark()
        } else {
            Self::light()
        };
        if let Some(m) = plugin {
            let map = if dark_mode {
                &m.palette.dark
            } else {
                &m.palette.light
            };
            base.apply_token_map(map);
            if m.id == crate::theme_plugin::DEFAULT_THEME_ID {
                if let Ok(raw) = std::fs::read_to_string("theme.json") {
                    base.apply_json_overrides(&raw);
                }
            }
        } else if let Ok(raw) = std::fs::read_to_string("theme.json") {
            base.apply_json_overrides(&raw);
        }
        base
    }

    /// Apply semantic color overrides from a validated plugin token map.
    pub(super) fn apply_token_map(&mut self, map: &std::collections::BTreeMap<String, String>) {
        if map.is_empty() {
            return;
        }
        for (key, target) in [
            ("bg_app", &mut self.bg_app),
            ("bg_sidebar", &mut self.bg_sidebar),
            ("bg_chat_canvas", &mut self.bg_chat_canvas),
            ("bg_elevated", &mut self.bg_elevated),
            ("bg_hover", &mut self.bg_hover),
            ("bg_selected", &mut self.bg_selected),
            ("bg_input", &mut self.bg_input),
            ("bg_input_track", &mut self.bg_input_track),
            ("border", &mut self.border),
            ("text_primary", &mut self.text_primary),
            ("text_secondary", &mut self.text_secondary),
            ("text_muted", &mut self.text_muted),
            ("primary", &mut self.primary),
            ("primary_hover", &mut self.primary_hover),
            ("accent_online", &mut self.accent_online),
            ("danger", &mut self.danger),
            ("danger_text", &mut self.danger_text),
            ("warning", &mut self.warning),
            ("reaction_star", &mut self.reaction_star),
            ("code_bg", &mut self.code_bg),
            ("link_text", &mut self.link_text),
            ("bubble_out_bg", &mut self.bubble_out_bg),
            ("bubble_out_text", &mut self.bubble_out_text),
            ("bubble_out_meta", &mut self.bubble_out_meta),
            ("bubble_in_bg", &mut self.bubble_in_bg),
            ("bubble_in_border", &mut self.bubble_in_border),
            ("bubble_in_text", &mut self.bubble_in_text),
            ("bubble_in_meta", &mut self.bubble_in_meta),
        ] {
            if let Some(hex) = map.get(key) {
                if let Some(c) = parse_hex_color(hex) {
                    *target = c;
                }
            }
        }
    }

    /// Apply any `#RRGGBB` color overrides from a JSON string (`theme.json`) (#7).
    pub(super) fn apply_json_overrides(&mut self, json_text: &str) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
            return;
        };
        let sub = if self.is_dark {
            val.get("dark").unwrap_or(&val)
        } else {
            val.get("light").unwrap_or(&val)
        };
        for (key, target) in [
            ("bg_app", &mut self.bg_app),
            ("bg_sidebar", &mut self.bg_sidebar),
            ("bg_chat_canvas", &mut self.bg_chat_canvas),
            ("bg_elevated", &mut self.bg_elevated),
            ("bg_hover", &mut self.bg_hover),
            ("bg_selected", &mut self.bg_selected),
            ("bg_input", &mut self.bg_input),
            ("bg_input_track", &mut self.bg_input_track),
            ("border", &mut self.border),
            ("text_primary", &mut self.text_primary),
            ("text_secondary", &mut self.text_secondary),
            ("text_muted", &mut self.text_muted),
            ("primary", &mut self.primary),
            ("primary_hover", &mut self.primary_hover),
            ("accent_online", &mut self.accent_online),
            ("danger", &mut self.danger),
            ("danger_text", &mut self.danger_text),
            ("warning", &mut self.warning),
            ("reaction_star", &mut self.reaction_star),
            ("code_bg", &mut self.code_bg),
            ("link_text", &mut self.link_text),
            ("bubble_out_bg", &mut self.bubble_out_bg),
            ("bubble_out_text", &mut self.bubble_out_text),
            ("bubble_out_meta", &mut self.bubble_out_meta),
            ("bubble_in_bg", &mut self.bubble_in_bg),
            ("bubble_in_border", &mut self.bubble_in_border),
            ("bubble_in_text", &mut self.bubble_in_text),
            ("bubble_in_meta", &mut self.bubble_in_meta),
        ] {
            if let Some(hex) = sub.get(key).and_then(|v| v.as_str()) {
                if let Some(c) = parse_hex_color(hex) {
                    *target = c;
                }
            }
        }
    }

    /// Export a sample `theme.json` containing both `dark` and `light` token maps (#7).
    pub(super) fn export_template(path: &str) -> std::io::Result<()> {
        let d = Self::dark();
        let l = Self::light();
        let to_map = |p: &Self| {
            serde_json::json!({
                "bg_app": format_hex_color(p.bg_app),
                "bg_sidebar": format_hex_color(p.bg_sidebar),
                "bg_chat_canvas": format_hex_color(p.bg_chat_canvas),
                "bg_elevated": format_hex_color(p.bg_elevated),
                "bg_hover": format_hex_color(p.bg_hover),
                "bg_selected": format_hex_color(p.bg_selected),
                "bg_input": format_hex_color(p.bg_input),
                "bg_input_track": format_hex_color(p.bg_input_track),
                "border": format_hex_color(p.border),
                "text_primary": format_hex_color(p.text_primary),
                "text_secondary": format_hex_color(p.text_secondary),
                "text_muted": format_hex_color(p.text_muted),
                "primary": format_hex_color(p.primary),
                "primary_hover": format_hex_color(p.primary_hover),
                "accent_online": format_hex_color(p.accent_online),
                "danger": format_hex_color(p.danger),
                "danger_text": format_hex_color(p.danger_text),
                "warning": format_hex_color(p.warning),
                "reaction_star": format_hex_color(p.reaction_star),
                "code_bg": format_hex_color(p.code_bg),
                "link_text": format_hex_color(p.link_text),
                "bubble_out_bg": format_hex_color(p.bubble_out_bg),
                "bubble_out_text": format_hex_color(p.bubble_out_text),
                "bubble_out_meta": format_hex_color(p.bubble_out_meta),
                "bubble_in_bg": format_hex_color(p.bubble_in_bg),
                "bubble_in_border": format_hex_color(p.bubble_in_border),
                "bubble_in_text": format_hex_color(p.bubble_in_text),
                "bubble_in_meta": format_hex_color(p.bubble_in_meta),
            })
        };
        let doc = serde_json::json!({
            "_comment": "ctdozlite custom theme file (#7). Edit hex colors (#RRGGBB) under dark/light and reload in Settings.",
            "dark": to_map(&d),
            "light": to_map(&l),
        });
        let text = serde_json::to_string_pretty(&doc).unwrap_or_default();
        std::fs::write(path, text)
    }

    /// Apply custom color overrides (primary, accent, outbound/inbound bubble backgrounds) (#7, R2).
    pub(super) fn apply_custom_colors(
        &mut self,
        primary_hex: Option<&str>,
        accent_hex: Option<&str>,
        bubble_out_hex: Option<&str>,
        bubble_in_hex: Option<&str>,
    ) {
        let blend_over = |fg: Color32, bg: Color32| -> Color32 {
            if fg.a() == u8::MAX {
                return fg;
            }
            let a = fg.a() as f32 / 255.0;
            let mix = |f: u8, b: u8| -> u8 {
                ((f as f32 * a) + (b as f32 * (1.0 - a))).round().clamp(0.0, 255.0) as u8
            };
            Color32::from_rgb(mix(fg.r(), bg.r()), mix(fg.g(), bg.g()), mix(fg.b(), bg.b()))
        };

        if let Some(hex) = primary_hex {
            if let Some(c) = parse_hex_color(hex).filter(|c| c.a() > 0) {
                let effective = blend_over(c, self.bg_app);
                self.primary = c;
                self.primary_hover = Color32::from_rgba_unmultiplied(
                    c.r().saturating_add(25),
                    c.g().saturating_add(25),
                    c.b().saturating_add(25),
                    c.a(),
                );
                self.primary_fg = if contrast_ratio(Color32::WHITE, effective)
                    >= contrast_ratio(Color32::from_rgb(15, 23, 42), effective)
                {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(15, 23, 42)
                };
            }
        }
        if let Some(hex) = accent_hex {
            if let Some(c) = parse_hex_color(hex).filter(|c| c.a() > 0) {
                self.accent_online = c;
            }
        }
        if let Some(hex) = bubble_out_hex {
            if let Some(c) = parse_hex_color(hex).filter(|c| c.a() > 0) {
                let effective = blend_over(c, self.bg_chat_canvas);
                self.bubble_out_bg = c;
                let dark_text = Color32::from_rgb(15, 23, 42);
                let light_text = Color32::from_rgb(235, 240, 246);
                self.bubble_out_text =
                    if contrast_ratio(dark_text, effective) >= contrast_ratio(light_text, effective)
                    {
                        dark_text
                    } else {
                        light_text
                    };

                let dark_meta = Color32::from_rgb(67, 88, 117);
                let light_meta = Color32::from_rgb(157, 178, 204);
                self.bubble_out_meta =
                    if contrast_ratio(dark_meta, effective) >= contrast_ratio(light_meta, effective)
                    {
                        dark_meta
                    } else {
                        light_meta
                    };
            }
        }
        if let Some(hex) = bubble_in_hex {
            if let Some(c) = parse_hex_color(hex).filter(|c| c.a() > 0) {
                let effective = blend_over(c, self.bg_chat_canvas);
                self.bubble_in_bg = c;
                let dark_text = Color32::from_rgb(15, 23, 42);
                let light_text = Color32::from_rgb(230, 233, 238);
                self.bubble_in_text =
                    if contrast_ratio(dark_text, effective) >= contrast_ratio(light_text, effective)
                    {
                        dark_text
                    } else {
                        light_text
                    };

                let dark_meta = Color32::from_rgb(92, 100, 112);
                let light_meta = Color32::from_rgb(150, 159, 174);
                self.bubble_in_meta =
                    if contrast_ratio(dark_meta, effective) >= contrast_ratio(light_meta, effective)
                    {
                        dark_meta
                    } else {
                        light_meta
                    };
            }
        }
    }
}

/// Animate a scalar `0.0..=1.0` smoothly when animations are enabled, or jump immediately when disabled.
pub(super) fn animate_value_scaled(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    base_secs: f32,
    animations_enabled: bool,
    animation_speed: f32,
) -> f32 {
    if !animations_enabled {
        ctx.animate_value_with_time(id, target, 0.0)
    } else {
        let speed = if animation_speed.is_finite() {
            animation_speed.clamp(0.5, 2.0)
        } else {
            1.0
        };
        let duration = (base_secs / speed).clamp(0.02, 0.45);
        ctx.animate_value_with_time(id, target, duration)
    }
}

/// Animate a boolean transition (`0.0` / `1.0`) respecting user animation settings.
pub(super) fn animate_bool_scaled(
    ctx: &egui::Context,
    id: egui::Id,
    value: bool,
    base_secs: f32,
    animations_enabled: bool,
    animation_speed: f32,
) -> f32 {
    animate_value_scaled(
        ctx,
        id,
        if value { 1.0 } else { 0.0 },
        base_secs,
        animations_enabled,
        animation_speed,
    )
}

/// Stateless, zero-allocation festive scene painter (ambient particles + declarative decorations:
/// snowman, Santa sleigh, Christmas tree, string lights, Tet lanterns, apricot branch, red envelope,
/// full moon). Driven solely by `ctx.input(|i| i.time)` (`0` `Instant::now()` -> R7 compliant).
pub(super) fn paint_theme_scene(
    ui: &egui::Ui,
    rect: egui::Rect,
    spec: &crate::theme_plugin::AmbientSpec,
    decorations: &[crate::theme_plugin::DecorationSpec],
    animations_enabled: bool,
    is_focused: bool,
    idle_secs: f64,
) {
    use crate::theme_plugin::AmbientKind;
    if rect.width() < 120.0 || rect.height() < 160.0 {
        return;
    }
    let t = if animations_enabled {
        ui.ctx().input(|i| i.time) as f32
    } else {
        0.0
    };
    let painter = ui.painter_at(rect);

    for dec in decorations {
        paint_decoration(&painter, rect, dec, t);
    }

    if spec.kind != AmbientKind::None && spec.density > 0 {
        paint_ambient_particles(&painter, rect, spec, t);
    }

    let has_motion = (spec.kind != AmbientKind::None && spec.density > 0) || !decorations.is_empty();
    // ~15 fps is smooth enough for drifting snow; freeze after 30 s without input so an idle,
    // focused window costs no CPU/GPU (#379). The next pointer or key event resumes it.
    if has_motion && animations_enabled && is_focused && idle_secs < 30.0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(66));
    }
}

fn with_alpha(c: Color32, opacity: f32) -> Color32 {
    let a = ((c.a() as f32) * opacity.clamp(0.0, 1.0)).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn paint_decoration(
    p: &egui::Painter,
    rect: egui::Rect,
    dec: &crate::theme_plugin::DecorationSpec,
    t: f32,
) {
    use crate::theme_plugin::DecorationKind;
    let op = dec.opacity.clamp(0.10, 0.85);
    let sc = dec.scale.clamp(0.5, 1.6);
    let top_y = rect.top() + 62.0;
    let bottom_y = rect.bottom() - 116.0;

    match dec.kind {
        DecorationKind::GarlandLights => {
            let bulbs = ((rect.width() / 42.0) as usize).clamp(6, 26);
            let step = rect.width() / (bulbs as f32);
            let wire_col = with_alpha(Color32::from_rgb(34, 84, 61), op * 0.85);
            let colors = [
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(34, 197, 94),
                Color32::from_rgb(56, 189, 248),
            ];
            let mut prev = Pos2::new(rect.left(), top_y);
            for i in 0..bulbs {
                let x = rect.left() + (i as f32 + 0.5) * step;
                let sag = ((i % 3) as f32 - 1.0).abs() * 3.5 + 5.0;
                let cur = Pos2::new(x, top_y + sag);
                p.line_segment([prev, cur], Stroke::new(1.2, wire_col));
                prev = cur;
                let pulse = 0.65 + 0.35 * (t * 2.4 + (i as f32) * 0.9).sin();
                let c = colors[i % colors.len()];
                p.circle_filled(
                    Pos2::new(x, cur.y + 3.5),
                    6.5 * sc,
                    with_alpha(c, op * 0.25 * pulse),
                );
                p.circle_filled(
                    Pos2::new(x, cur.y + 3.5),
                    2.8 * sc,
                    with_alpha(c, op * pulse),
                );
            }
            p.line_segment([prev, Pos2::new(rect.right(), top_y)], Stroke::new(1.2, wire_col));
        }
        DecorationKind::SantaSleigh => {
            let span = rect.width() + 220.0;
            let x = rect.left() - 110.0 + ((t * 28.0) % span);
            let y = top_y + 28.0 + (t * 1.4).sin() * 6.0;
            let red = with_alpha(Color32::from_rgb(220, 38, 38), op);
            let gold = with_alpha(Color32::from_rgb(250, 204, 21), op);
            let white = with_alpha(Color32::from_rgb(248, 250, 252), op);
            let deer = with_alpha(Color32::from_rgb(180, 120, 72), op);

            for k in 1..=5 {
                let sx = x - (k as f32) * 14.0 * sc;
                let sy = y + 4.0 + ((k as f32) * 1.1 + t * 3.0).sin() * 3.0;
                p.circle_filled(
                    Pos2::new(sx, sy),
                    (2.4 - k as f32 * 0.3).max(0.8) * sc,
                    with_alpha(Color32::from_rgb(253, 224, 71), op * (0.7 - k as f32 * 0.11)),
                );
            }
            p.line_segment(
                [Pos2::new(x - 16.0 * sc, y + 10.0 * sc), Pos2::new(x + 22.0 * sc, y + 10.0 * sc)],
                Stroke::new(2.0 * sc, gold),
            );
            let sleigh = vec![
                Pos2::new(x - 14.0 * sc, y + 8.0 * sc),
                Pos2::new(x + 14.0 * sc, y + 8.0 * sc),
                Pos2::new(x + 18.0 * sc, y - 2.0 * sc),
                Pos2::new(x - 10.0 * sc, y - 4.0 * sc),
            ];
            p.add(egui::Shape::convex_polygon(sleigh, red, Stroke::NONE));
            p.circle_filled(Pos2::new(x - 2.0 * sc, y - 8.0 * sc), 5.0 * sc, red);
            p.circle_filled(Pos2::new(x - 1.0 * sc, y - 14.0 * sc), 3.6 * sc, white);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x - 5.0 * sc, y - 16.0 * sc),
                    Pos2::new(x + 2.5 * sc, y - 16.0 * sc),
                    Pos2::new(x - 4.0 * sc, y - 22.0 * sc),
                ],
                red,
                Stroke::NONE,
            ));
            p.circle_filled(Pos2::new(x - 4.5 * sc, y - 22.0 * sc), 1.6 * sc, white);
            p.line_segment(
                [Pos2::new(x + 16.0 * sc, y + 2.0 * sc), Pos2::new(x + 42.0 * sc, y + 1.0 * sc)],
                Stroke::new(1.0 * sc, gold),
            );
            let rx = x + 46.0 * sc;
            let ry = y + 2.0 * sc + (t * 4.0).sin() * 1.5;
            p.rect_filled(
                egui::Rect::from_center_size(Pos2::new(rx, ry), Vec2::new(14.0 * sc, 7.0 * sc)),
                CornerRadius::same(3),
                deer,
            );
            p.circle_filled(Pos2::new(rx + 8.0 * sc, ry - 4.0 * sc), 3.5 * sc, deer);
            p.circle_filled(Pos2::new(rx + 11.5 * sc, ry - 4.0 * sc), 1.6 * sc, red);
            p.line_segment(
                [Pos2::new(rx + 7.0 * sc, ry - 7.0 * sc), Pos2::new(rx + 9.0 * sc, ry - 12.0 * sc)],
                Stroke::new(1.1 * sc, gold),
            );
        }
        DecorationKind::Snowman => {
            let sway = (t * 1.3).sin() * 2.0 * sc;
            let cx = rect.right() - 48.0 * sc;
            let base_y = bottom_y - 18.0 * sc;
            let snow = with_alpha(Color32::from_rgb(244, 248, 252), op);
            let shadow = with_alpha(Color32::from_rgb(186, 206, 224), op);
            let coal = with_alpha(Color32::from_rgb(24, 30, 38), op);
            let red = with_alpha(Color32::from_rgb(220, 38, 38), op);
            let orange = with_alpha(Color32::from_rgb(249, 115, 22), op);

            p.circle_filled(Pos2::new(cx, base_y), 19.0 * sc, snow);
            p.circle_stroke(Pos2::new(cx, base_y), 19.0 * sc, Stroke::new(1.0, shadow));
            let mid_y = base_y - 25.0 * sc;
            p.circle_filled(Pos2::new(cx + sway * 0.4, mid_y), 14.0 * sc, snow);
            p.circle_filled(Pos2::new(cx + sway * 0.4, mid_y - 2.0 * sc), 1.8 * sc, coal);
            p.circle_filled(Pos2::new(cx + sway * 0.4, mid_y + 4.5 * sc), 1.8 * sc, coal);
            let head_c = Pos2::new(cx + sway, mid_y - 19.0 * sc);
            p.circle_filled(head_c, 10.5 * sc, snow);
            p.rect_filled(
                egui::Rect::from_center_size(
                    Pos2::new(cx + sway * 0.7, mid_y - 10.5 * sc),
                    Vec2::new(22.0 * sc, 4.5 * sc),
                ),
                CornerRadius::same(2),
                red,
            );
            p.rect_filled(
                egui::Rect::from_min_size(
                    Pos2::new(cx + sway * 0.7 + 4.0 * sc, mid_y - 9.0 * sc),
                    Vec2::new(4.5 * sc, 11.0 * sc),
                ),
                CornerRadius::same(2),
                red,
            );
            p.circle_filled(Pos2::new(head_c.x - 3.5 * sc, head_c.y - 2.0 * sc), 1.5 * sc, coal);
            p.circle_filled(Pos2::new(head_c.x + 3.5 * sc, head_c.y - 2.0 * sc), 1.5 * sc, coal);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(head_c.x, head_c.y - 0.5 * sc),
                    Pos2::new(head_c.x + 9.0 * sc, head_c.y + 1.5 * sc),
                    Pos2::new(head_c.x, head_c.y + 2.8 * sc),
                ],
                orange,
                Stroke::NONE,
            ));
            p.rect_filled(
                egui::Rect::from_center_size(
                    Pos2::new(head_c.x, head_c.y - 10.0 * sc),
                    Vec2::new(20.0 * sc, 3.0 * sc),
                ),
                CornerRadius::same(1),
                coal,
            );
            p.rect_filled(
                egui::Rect::from_center_size(
                    Pos2::new(head_c.x, head_c.y - 16.0 * sc),
                    Vec2::new(13.0 * sc, 10.0 * sc),
                ),
                CornerRadius::same(2),
                coal,
            );
            p.rect_filled(
                egui::Rect::from_center_size(
                    Pos2::new(head_c.x, head_c.y - 12.2 * sc),
                    Vec2::new(13.0 * sc, 2.2 * sc),
                ),
                CornerRadius::ZERO,
                red,
            );
        }
        DecorationKind::PineTree => {
            let cx = rect.left() + 46.0 * sc;
            let base_y = bottom_y;
            let trunk = with_alpha(Color32::from_rgb(120, 74, 42), op);
            let pine1 = with_alpha(Color32::from_rgb(21, 101, 68), op);
            let pine2 = with_alpha(Color32::from_rgb(28, 128, 84), op);
            let gold = with_alpha(Color32::from_rgb(250, 204, 21), op);
            let red = with_alpha(Color32::from_rgb(239, 68, 68), op);
            let cyan = with_alpha(Color32::from_rgb(56, 189, 248), op);

            p.rect_filled(
                egui::Rect::from_center_size(
                    Pos2::new(cx, base_y - 6.0 * sc),
                    Vec2::new(10.0 * sc, 14.0 * sc),
                ),
                CornerRadius::same(2),
                trunk,
            );
            for (idx, (y_bot, half_w, h_tri, col)) in [
                (base_y - 12.0 * sc, 28.0 * sc, 28.0 * sc, pine1),
                (base_y - 28.0 * sc, 23.0 * sc, 26.0 * sc, pine2),
                (base_y - 44.0 * sc, 17.0 * sc, 24.0 * sc, pine1),
            ]
            .into_iter()
            .enumerate()
            {
                let _ = idx;
                p.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(cx, y_bot - h_tri),
                        Pos2::new(cx + half_w, y_bot),
                        Pos2::new(cx - half_w, y_bot),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
            let star_c = Pos2::new(cx, base_y - 70.0 * sc);
            let star_pulse = 0.75 + 0.25 * (t * 3.0).sin();
            p.circle_filled(star_c, 7.5 * sc, with_alpha(Color32::from_rgb(250, 204, 21), op * 0.35 * star_pulse));
            p.circle_filled(star_c, 4.0 * sc, gold);
            for (ox, oy, c, ph) in [
                (-10.0, -20.0, red, 0.0_f32),
                (11.0, -18.0, gold, 1.2),
                (-6.0, -36.0, cyan, 2.4),
                (8.0, -34.0, red, 3.6),
                (0.0, -50.0, gold, 4.8),
            ] {
                let tw = 0.65 + 0.35 * (t * 2.5 + ph).sin();
                p.circle_filled(
                    Pos2::new(cx + ox * sc, base_y + oy * sc),
                    2.6 * sc,
                    with_alpha(c, op * tw),
                );
            }
        }
        DecorationKind::TetLanterns => {
            let red = with_alpha(Color32::from_rgb(220, 38, 38), op);
            let gold = with_alpha(Color32::from_rgb(250, 204, 21), op);
            for (idx, lx) in [rect.left() + 34.0 * sc, rect.right() - 34.0 * sc]
                .into_iter()
                .enumerate()
            {
                let sway = (t * 1.5 + idx as f32 * 1.4).sin() * 4.0 * sc;
                let cy = top_y + 26.0 * sc;
                p.line_segment(
                    [Pos2::new(lx, top_y), Pos2::new(lx + sway * 0.5, cy - 14.0 * sc)],
                    Stroke::new(1.5 * sc, gold),
                );
                let c = Pos2::new(lx + sway, cy);
                p.circle_filled(c, 16.0 * sc, with_alpha(Color32::from_rgb(245, 158, 11), op * 0.22));
                p.rect_filled(
                    egui::Rect::from_center_size(c, Vec2::new(22.0 * sc, 26.0 * sc)),
                    CornerRadius::same(11),
                    red,
                );
                p.rect_filled(
                    egui::Rect::from_center_size(
                        Pos2::new(c.x, c.y - 13.0 * sc),
                        Vec2::new(12.0 * sc, 3.2 * sc),
                    ),
                    CornerRadius::same(1),
                    gold,
                );
                p.rect_filled(
                    egui::Rect::from_center_size(
                        Pos2::new(c.x, c.y + 13.0 * sc),
                        Vec2::new(12.0 * sc, 3.2 * sc),
                    ),
                    CornerRadius::same(1),
                    gold,
                );
                p.line_segment(
                    [Pos2::new(c.x, c.y + 15.0 * sc), Pos2::new(c.x + sway * 0.3, c.y + 27.0 * sc)],
                    Stroke::new(2.0 * sc, gold),
                );
            }
        }
        DecorationKind::ApricotBranch => {
            let bx = rect.left() + 8.0;
            let by = bottom_y;
            let wood = with_alpha(Color32::from_rgb(120, 72, 46), op);
            let mai = with_alpha(Color32::from_rgb(250, 204, 21), op);
            let center = with_alpha(Color32::from_rgb(217, 119, 6), op);
            let pts = [
                Pos2::new(bx, by),
                Pos2::new(bx + 26.0 * sc, by - 22.0 * sc),
                Pos2::new(bx + 54.0 * sc, by - 34.0 * sc),
                Pos2::new(bx + 76.0 * sc, by - 48.0 * sc),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(2.6 * sc, wood));
            }
            for (fx, fy, r) in [
                (26.0, -24.0, 5.0_f32),
                (44.0, -32.0, 4.2),
                (58.0, -34.0, 5.2),
                (74.0, -48.0, 4.6),
                (38.0, -16.0, 3.8),
            ] {
                let fc = Pos2::new(bx + fx * sc, by + fy * sc);
                for k in 0..5 {
                    let a = (k as f32) * std::f32::consts::TAU / 5.0 + t * 0.25;
                    p.circle_filled(
                        Pos2::new(fc.x + a.cos() * r * 0.65 * sc, fc.y + a.sin() * r * 0.65 * sc),
                        r * 0.55 * sc,
                        mai,
                    );
                }
                p.circle_filled(fc, r * 0.35 * sc, center);
            }
        }
        DecorationKind::RedEnvelope => {
            let cx = rect.right() - 40.0 * sc;
            let cy = bottom_y - 26.0 * sc;
            let red = with_alpha(Color32::from_rgb(217, 45, 32), op);
            let gold = with_alpha(Color32::from_rgb(250, 204, 21), op);
            let env_rect =
                egui::Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(30.0 * sc, 42.0 * sc));
            p.rect_filled(env_rect, CornerRadius::same(5), red);
            p.rect_stroke(env_rect, CornerRadius::same(5), Stroke::new(1.4 * sc, gold), egui::StrokeKind::Inside);
            let dm = 7.0 * sc;
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(cx, cy - dm),
                    Pos2::new(cx + dm, cy),
                    Pos2::new(cx, cy + dm),
                    Pos2::new(cx - dm, cy),
                ],
                gold,
                Stroke::NONE,
            ));
        }
        DecorationKind::FullMoon => {
            let mc = Pos2::new(rect.right() - 56.0 * sc, top_y + 44.0 * sc);
            let moon = Color32::from_rgb(254, 240, 138);
            p.circle_filled(mc, 38.0 * sc, with_alpha(moon, op * 0.16));
            p.circle_filled(mc, 26.0 * sc, with_alpha(moon, op * 0.30));
            p.circle_filled(mc, 18.0 * sc, with_alpha(moon, op * 0.85));
        }
    }
}

fn paint_ambient_particles(
    painter: &egui::Painter,
    rect: egui::Rect,
    spec: &crate::theme_plugin::AmbientSpec,
    base_t: f32,
) {
    use crate::theme_plugin::AmbientKind;
    let count = usize::from(spec.density.min(40));
    let opacity = spec.opacity.clamp(0.05, 0.35);
    let speed = spec.speed.clamp(0.3, 2.0);
    let t = base_t * speed;
    let palette_cols: [Color32; 4] = {
        let fallback = match spec.kind {
            AmbientKind::Snowfall => [
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(219, 234, 254),
                Color32::from_rgb(241, 245, 249),
                Color32::from_rgb(224, 242, 254),
            ],
            AmbientKind::Petals => [
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(244, 114, 182),
                Color32::from_rgb(253, 224, 71),
                Color32::from_rgb(249, 168, 212),
            ],
            AmbientKind::Lanterns => [
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(249, 115, 22),
            ],
            AmbientKind::Sparks => [
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(253, 186, 116),
                Color32::from_rgb(254, 240, 138),
                Color32::from_rgb(245, 158, 11),
            ],
            AmbientKind::None => [Color32::TRANSPARENT; 4],
        };
        let mut out = fallback;
        if !spec.colors.is_empty() {
            for idx in 0..4 {
                if let Some(c) = parse_hex_color(&spec.colors[idx % spec.colors.len()]) {
                    out[idx] = c;
                }
            }
        }
        out
    };

    let w = rect.width();
    let h = rect.height();
    for i in 0..count {
        let seed = ((i as u32).wrapping_mul(2_654_435_761)) ^ 0x9E37_79B9;
        let rx = ((seed & 0xFFFF) as f32) / 65535.0;
        let ry = (((seed >> 16) & 0xFFFF) as f32) / 65535.0;
        let phase = (i as f32) * 1.37;
        let size_var = 0.65 + (((seed >> 8) & 0xFF) as f32 / 255.0) * 0.75;
        let base_c = palette_cols[i % 4];
        let alpha = ((opacity * (0.65 + 0.35 * (phase.sin() * 0.5 + 0.5))) * 255.0)
            .clamp(10.0, 96.0) as u8;
        let col = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), alpha);

        match spec.kind {
            AmbientKind::Snowfall => {
                let y_norm = (ry + t * (0.045 + 0.025 * size_var)) % 1.0;
                let x = rect.left() + rx * w + (t * 0.8 + phase).sin() * 14.0;
                let y = rect.top() + y_norm * h;
                painter.circle_filled(Pos2::new(x, y), 1.6 + size_var * 1.7, col);
            }
            AmbientKind::Petals => {
                let y_norm = (ry + t * (0.04 + 0.02 * size_var)) % 1.0;
                let x_norm = (rx + t * 0.014 + (t * 0.9 + phase).sin() * 0.018).rem_euclid(1.0);
                let cx = rect.left() + x_norm * w;
                let cy = rect.top() + y_norm * h;
                let ang = t * 1.1 + phase;
                let r_maj = 2.6 + size_var * 2.2;
                let r_min = r_maj * 0.52;
                let dx = ang.cos() * r_maj;
                let dy = ang.sin() * r_maj;
                let px = -ang.sin() * r_min;
                let py = ang.cos() * r_min;
                let pts = vec![
                    Pos2::new(cx - dx, cy - dy),
                    Pos2::new(cx + px, cy + py),
                    Pos2::new(cx + dx, cy + dy),
                    Pos2::new(cx - px, cy - py),
                ];
                painter.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
            }
            AmbientKind::Lanterns => {
                let y_norm = (ry - t * (0.025 + 0.015 * size_var)).rem_euclid(1.0);
                let x = rect.left() + rx * w + (t * 0.5 + phase).sin() * 10.0;
                let y = rect.top() + y_norm * h;
                let r = 3.5 + size_var * 3.0;
                let glow = Color32::from_rgba_unmultiplied(
                    base_c.r(),
                    base_c.g(),
                    base_c.b(),
                    alpha / 2,
                );
                painter.circle_filled(Pos2::new(x, y), r * 1.9, glow);
                painter.circle_filled(Pos2::new(x, y), r, col);
            }
            AmbientKind::Sparks => {
                let y_norm = (ry - t * (0.06 + 0.04 * size_var)).rem_euclid(1.0);
                let x = rect.left() + rx * w + (t * 1.4 + phase).sin() * 8.0;
                let y = rect.top() + y_norm * h;
                painter.circle_filled(Pos2::new(x, y), 1.3 + size_var * 1.2, col);
            }
            AmbientKind::None => {}
        }
    }
}

/// Shared styled `egui::Frame` wrapper for standard text inputs (`Radius-Ladder` 8px).
pub(super) fn styled_input_frame(pal: &ThemePalette, focused: bool) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.bg_input)
        .stroke(Stroke::new(
            if focused { 1.4_f32 } else { 1.0_f32 },
            if focused { pal.primary } else { pal.border },
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
}

/// Font family identifier for SemiBold headings/labels (backed by `BeVietnamPro-SemiBold.ttf`).
pub(super) fn font_family_semibold() -> egui::FontFamily {
    egui::FontFamily::Name("semibold".into())
}

/// Font family identifier for `Aa` handwriting/script styles (`Young`, `Pangolin`).
pub(super) fn font_family_textfx_script() -> egui::FontFamily {
    egui::FontFamily::Name("textfx_script".into())
}

/// Font family identifier for `Aa` serif styles.
pub(super) fn font_family_textfx_serif() -> egui::FontFamily {
    egui::FontFamily::Name("textfx_serif".into())
}

/// Font family identifier for `Aa` pixel/monospace styles.
pub(super) fn font_family_textfx_mono() -> egui::FontFamily {
    egui::FontFamily::Name("textfx_mono".into())
}

pub(super) fn parse_hex_color(s: &str) -> Option<Color32> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if hex.len() == 8 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
        Some(Color32::from_rgba_unmultiplied(r, g, b, a))
    } else {
        None
    }
}

pub(super) fn format_hex_color(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 {
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", r, g, b, a)
    }
}

// ---------------------------------------------------------------------------
// Zero-allocation Vector Icon Painter Primitives (Replaces Emoji Icons)
// ---------------------------------------------------------------------------

pub(super) fn avatar_color_for(name: &str, is_group: bool) -> Color32 {
    const PALETTE: &[Color32] = &[
        Color32::from_rgb(64, 120, 192), // Atom Blue (#4078C0)
        Color32::from_rgb(56, 148, 160), // Atom Cyan (#3894A0)
        Color32::from_rgb(152, 88, 178), // Atom Purple (#9858B2)
        Color32::from_rgb(190, 80, 70),  // Atom Red (#BE5046)
        Color32::from_rgb(184, 118, 62), // Atom Orange (#B8763E)
        Color32::from_rgb(98, 148, 72),  // Atom Green (#629448)
        Color32::from_rgb(82, 116, 196), // Atom Indigo
        Color32::from_rgb(72, 138, 182), // Atom Cerulean
    ];
    let mut hash: usize = if is_group { 3 } else { 0 };
    for b in name.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as usize);
    }
    PALETTE[hash % PALETTE.len()]
}

pub(super) fn truncate_chars<'a>(s: &'a str, max_chars: usize) -> std::borrow::Cow<'a, str> {
    if let Some((byte_idx, _)) = s.char_indices().nth(max_chars) {
        std::borrow::Cow::Owned(format!("{}…", &s[..byte_idx]))
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

/// Extract up to 2 uppercase alphanumeric initials from a display name (e.g. `"Nguyễn An"` -> `"NA"`, `"Hoang"` -> `"H"`).
pub(super) fn avatar_initials(name: &str) -> String {
    let clean_words: Vec<&str> = name
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    if clean_words.len() >= 2 {
        let c1 = clean_words[0].chars().next().unwrap_or('Z').to_uppercase();
        let c2 = clean_words[clean_words.len() - 1]
            .chars()
            .next()
            .unwrap_or('U')
            .to_uppercase();
        format!("{c1}{c2}")
    } else if let Some(first) = clean_words.first() {
        first
            .chars()
            .next()
            .unwrap_or('Z')
            .to_uppercase()
            .to_string()
    } else {
        "Z".to_string()
    }
}

/// Fold Vietnamese text to lowercase ASCII for diacritic-insensitive search
/// (e.g. `"Nguyễn Văn An"` -> `"nguyen van an"`).
pub(super) fn fold_vn_search(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for raw in s.chars() {
        for c in raw.to_lowercase() {
            let mapped = match c {
                'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ'
                | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' => 'a',
                'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => {
                    'e'
                }
                'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
                'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ'
                | 'ớ' | 'ợ' | 'ở' | 'ỡ' => 'o',
                'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => {
                    'u'
                }
                'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
                'đ' => 'd',
                other => other,
            };
            out.push(mapped);
        }
    }
    out
}

/// Check whether `haystack` matches `query_lower` (or `query_folded` without Vietnamese accents).
pub(super) fn matches_vn_query(haystack: &str, query_lower: &str, query_folded: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    if haystack.to_lowercase().contains(query_lower) {
        return true;
    }
    !query_folded.is_empty() && fold_vn_search(haystack).contains(query_folded)
}

fn paint_circular_image(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    tex: &TextureHandle,
) {
    let [tw, th] = tex.size();
    let (uv_min, uv_max) = if tw == th || tw == 0 || th == 0 {
        (Pos2::ZERO, Pos2::new(1.0, 1.0))
    } else if tw > th {
        let crop = ((tw - th) as f32 / (2.0 * tw as f32)).clamp(0.0, 0.49);
        (Pos2::new(crop, 0.0), Pos2::new(1.0 - crop, 1.0))
    } else {
        let crop = ((th - tw) as f32 / (2.0 * th as f32)).clamp(0.0, 0.49);
        (Pos2::new(0.0, crop), Pos2::new(1.0, 1.0 - crop))
    };

    painter.add(egui::Shape::mesh(circular_image_mesh(
        tex.id(),
        center,
        radius,
        uv_min,
        uv_max,
        painter.ctx().pixels_per_point(),
    )));
}

/// Textured disc with a one-physical-pixel feathered rim. egui anti-aliases its own shapes
/// but not textured meshes, so without the rim the edge of every avatar is jagged.
fn circular_image_mesh(
    texture: egui::TextureId,
    center: Pos2,
    radius: f32,
    uv_min: Pos2,
    uv_max: Pos2,
    pixels_per_point: f32,
) -> egui::Mesh {
    let feather = 1.0 / pixels_per_point.max(0.5);
    let inner_r = (radius - feather * 0.5).max(0.0);
    let outer_r = radius + feather * 0.5;
    // Enough segments that the polygon stays round on large profile avatars.
    let n_pts = ((radius * pixels_per_point) as u32).clamp(32, 128);

    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: Pos2::new((uv_min.x + uv_max.x) * 0.5, (uv_min.y + uv_max.y) * 0.5),
        color: Color32::WHITE,
    });
    for i in 0..=n_pts {
        let angle = (i as f32) / (n_pts as f32) * std::f32::consts::TAU;
        let (sin_a, cos_a) = angle.sin_cos();
        let uv = Pos2::new(
            uv_min.x + (cos_a * 0.5 + 0.5) * (uv_max.x - uv_min.x),
            uv_min.y + (sin_a * 0.5 + 0.5) * (uv_max.y - uv_min.y),
        );
        for (r, color) in [(inner_r, Color32::WHITE), (outer_r, Color32::TRANSPARENT)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: Pos2::new(center.x + r * cos_a, center.y + r * sin_a),
                uv,
                color,
            });
        }
    }
    // Vertex layout: 0 = centre, then (inner_i, outer_i) pairs at 1 + 2i and 2 + 2i.
    for i in 0..n_pts {
        let inner = 1 + 2 * i;
        let outer = inner + 1;
        let next_inner = inner + 2;
        let next_outer = inner + 3;
        mesh.indices.extend_from_slice(&[0, inner, next_inner]);
        mesh.indices.extend_from_slice(&[inner, outer, next_outer]);
        mesh.indices.extend_from_slice(&[inner, next_outer, next_inner]);
    }
    mesh
}


fn paint_single_circle_avatar(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    is_group: bool,
    avatar_url: Option<&str>,
    textures: &HashMap<String, TextureHandle>,
    loading: &mut HashSet<String>,
) {
    if let Some(url) = avatar_url.map(str::trim) {
        if let Some(key) = crate::gui::avatar_cache_key(url) {
            if let Some(tex) = textures.get(&key) {
                crate::gui::mark_texture_used(&key);
                paint_circular_image(painter, center, radius, tex);
                painter.circle_stroke(
                    center,
                    radius,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                );
                return;
            }
            if loading.insert(key.clone()) {
                if let Some(tx) = WORKER_TX.get() {
                    let hash = key.strip_prefix("avt_").unwrap_or(&key);
                    let cache_dir = crate::account_manager::media_cache_dir();
                    let legacy_cache = cache_dir.join(format!("ava_{hash}.png"));
                    let new_cache = cache_dir.join(format!("avt_{hash}.png"));
                    let fetch_url = if !new_cache.is_file() && legacy_cache.is_file() {
                        format!("local://{}", legacy_cache.display())
                    } else {
                        url.to_string()
                    };
                    let _ = tx.send(WorkerCmd::FetchStickerImage {
                        key,
                        url: fetch_url,
                    });
                }
            }
        }
    }

    let av_col = avatar_color_for(name, is_group);
    painter.circle_filled(center, radius, av_col);
    let initial = if radius >= 15.5 {
        avatar_initials(name)
    } else {
        name.trim_matches(|c: char| !c.is_alphanumeric())
            .chars()
            .next()
            .unwrap_or('Z')
            .to_uppercase()
            .to_string()
    };
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        initial,
        FontId::proportional((radius * 0.76).max(8.5)),
        Color32::WHITE,
    );
}

/// Paint a circular user or group avatar:
/// - For 1-1 contacts or groups with a custom uploaded group photo (`http(s)://...`), renders the circular image.
/// - For groups without a single custom photo (`multi:...` or `None`), renders Zalo PC's `zavatar-multi`
///   composite layout (3-member triangle or 2x2 member grid with optional member count badge).
pub(super) fn paint_user_avatar(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    is_group: bool,
    avatar_url: Option<&str>,
    textures: &HashMap<String, TextureHandle>,
    loading: &mut HashSet<String>,
) {
    let raw_ava = avatar_url.map(str::trim).unwrap_or("");
    let has_single_custom_photo = !raw_ava.is_empty()
        && !raw_ava.starts_with("multi:")
        && !raw_ava.ends_with("/default")
        && (raw_ava.starts_with("http://") || raw_ava.starts_with("https://"));

    if !is_group || has_single_custom_photo {
        paint_single_circle_avatar(
            painter, center, radius, name, is_group, avatar_url, textures, loading,
        );
        return;
    }

    // Parse composite group member slots (`multi:<total>;<name1>|<url1>;<name2>|<url2>;...`)
    let mut slots: Vec<(String, String)> = Vec::new();
    let mut total_members: usize = 0;
    if let Some(rest) = raw_ava.strip_prefix("multi:") {
        for (idx, part) in rest.split(';').enumerate() {
            if idx == 0 && !part.contains('|') {
                total_members = part.trim().parse::<usize>().unwrap_or(0);
                continue;
            }
            if let Some((m_name, m_url)) = part.split_once('|') {
                slots.push((m_name.trim().to_string(), m_url.trim().to_string()));
            } else if !part.trim().is_empty() {
                slots.push((part.trim().to_string(), String::new()));
            }
        }
    }

    // Nếu không có slots hoặc tất cả các slot đều không có ảnh URL:
    // Vẽ avatar nhóm chuẩn đơn với màu sắc và tên viết tắt đẹp mắt, không cắt ghép chữ li ti
    let has_any_photo = slots.iter().any(|(_, u)| !u.is_empty());
    if !has_any_photo {
        paint_single_circle_avatar(
            painter, center, radius, name, true, None, textures, loading,
        );
        return;
    }

    if total_members < slots.len() {
        total_members = slots.len();
    }

    let border_col = Color32::from_rgb(26, 30, 38);
    // Vẽ vòng tròn nền lớn chuẩn bán kính R để toàn bộ avatar nhóm nằm gọn trong hình tròn
    painter.circle_filled(center, radius, border_col);
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
    );

    let n_slots = slots.len().min(4);
    if n_slots == 2 {
        let sub_r = radius * 0.46;
        let delta = radius * 0.25;
        let p0 = Pos2::new(center.x - delta, center.y + delta);
        let p1 = Pos2::new(center.x + delta, center.y - delta);
        for &(pos, idx) in &[(p1, 1usize), (p0, 0usize)] {
            if let Some((ref m_name, ref m_url)) = slots.get(idx) {
                painter.circle_filled(pos, sub_r + 1.2, border_col);
                paint_single_circle_avatar(
                    painter,
                    pos,
                    sub_r,
                    m_name,
                    false,
                    if m_url.is_empty() { None } else { Some(m_url.as_str()) },
                    textures,
                    loading,
                );
            }
        }
    } else if n_slots == 3 && total_members <= 3 {
        // Zalo PC `zavatar-multi.zavatar-3`: 1 top-center, 1 bottom-left, 1 bottom-right
        let sub_r = radius * 0.42;
        let p_top = Pos2::new(center.x, center.y - radius * 0.40);
        let p_bl = Pos2::new(center.x - radius * 0.38, center.y + radius * 0.34);
        let p_br = Pos2::new(center.x + radius * 0.38, center.y + radius * 0.34);
        for &(pos, idx) in &[(p_br, 2usize), (p_bl, 1usize), (p_top, 0usize)] {
            if let Some((ref m_name, ref m_url)) = slots.get(idx) {
                painter.circle_filled(pos, sub_r + 1.2, border_col);
                paint_single_circle_avatar(
                    painter,
                    pos,
                    sub_r,
                    m_name,
                    false,
                    if m_url.is_empty() { None } else { Some(m_url.as_str()) },
                    textures,
                    loading,
                );
            }
        }
    } else {
        // Zalo PC `zavatar-multi.zavatar-4`: 2x2 grid (với ô đếm số thành viên còn lại ở góc dưới-phải nếu > 4)
        let sub_r = radius * 0.38;
        let delta = radius * 0.38;
        let p_tl = Pos2::new(center.x - delta, center.y - delta);
        let p_tr = Pos2::new(center.x + delta, center.y - delta);
        let p_bl = Pos2::new(center.x - delta, center.y + delta);
        let p_br = Pos2::new(center.x + delta, center.y + delta);

        let show_counter = total_members > 4;
        if show_counter {
            painter.circle_filled(p_br, sub_r + 1.2, border_col);
            painter.circle_filled(p_br, sub_r, Color32::from_rgb(52, 60, 76));
            let cnt_txt = if total_members > 99 {
                "99+".to_string()
            } else {
                format!("+{}", total_members.saturating_sub(3))
            };
            painter.text(
                p_br,
                egui::Align2::CENTER_CENTER,
                cnt_txt,
                FontId::proportional((sub_r * 0.76).max(8.0)),
                Color32::from_rgb(220, 228, 242),
            );
        } else if let Some((ref m_name, ref m_url)) = slots.get(3) {
            painter.circle_filled(p_br, sub_r + 1.2, border_col);
            paint_single_circle_avatar(
                painter,
                p_br,
                sub_r,
                m_name,
                false,
                if m_url.is_empty() { None } else { Some(m_url.as_str()) },
                textures,
                loading,
            );
        }

        for &(pos, idx) in &[(p_bl, 2usize), (p_tr, 1usize), (p_tl, 0usize)] {
            if let Some((ref m_name, ref m_url)) = slots.get(idx) {
                painter.circle_filled(pos, sub_r + 1.2, border_col);
                paint_single_circle_avatar(
                    painter,
                    pos,
                    sub_r,
                    m_name,
                    false,
                    if m_url.is_empty() { None } else { Some(m_url.as_str()) },
                    textures,
                    loading,
                );
            }
        }
    }
}

pub mod lucide {
    pub const SEARCH: &str = "\u{e151}";
    pub const REFRESH: &str = "\u{e145}";
    pub const SMILE: &str = "\u{e164}";
    pub const SEND: &str = "\u{e4f2}";
    pub const SUN: &str = "\u{e178}";
    pub const MOON: &str = "\u{e11e}";
    pub const PHONE: &str = "\u{e133}";
    pub const PHONE_CALL: &str = "\u{e134}";
    pub const PHONE_OFF: &str = "\u{e138}";
    pub const VIDEO: &str = "\u{e1a5}";
    pub const VIDEO_OFF: &str = "\u{e1a6}";
    pub const CAMERA: &str = "\u{e064}";
    pub const IMAGE: &str = "\u{e0f6}";
    pub const PAPERCLIP: &str = "\u{e12d}";
    pub const CHECK: &str = "\u{e06c}";
    pub const CHECK_CHECK: &str = "\u{e38e}";
    pub const MESSAGE_SQUARE: &str = "\u{e117}";
    pub const USERS: &str = "\u{e1a4}";
    pub const USER_PLUS: &str = "\u{e1a2}";
    pub const CLOUD: &str = "\u{e088}";
    pub const SETTINGS: &str = "\u{e154}";
    pub const PANEL_RIGHT: &str = "\u{e431}";
    pub const PIN: &str = "\u{e259}";
    pub const COPY: &str = "\u{e09e}";
    pub const STAR: &str = "\u{e176}";
    pub const GLOBE: &str = "\u{e0e8}";
    pub const LINK: &str = "\u{e102}";
    pub const EXTERNAL_LINK: &str = "\u{e0b9}";
    pub const X: &str = "\u{e1b2}";
    pub const PLUS: &str = "\u{e13d}";
    pub const MINUS: &str = "\u{e11c}";
    pub const STORE: &str = "\u{e3e4}";
    pub const FLAME: &str = "\u{e0d2}";
    pub const SPARKLES: &str = "\u{e412}";
    pub const BAN: &str = "\u{e051}";
    pub const MIC: &str = "\u{e118}";
    pub const MIC_OFF: &str = "\u{e119}";
    pub const CLOCK: &str = "\u{e087}";
    pub const LOG_OUT: &str = "\u{e10e}";
    pub const FILE_TEXT: &str = "\u{e0cc}";
    pub const FILM: &str = "\u{e0d0}";
    pub const SHIELD_CHECK: &str = "\u{e1ff}";
    pub const LOCK: &str = "\u{e10b}";
    pub const BELL: &str = "\u{e059}";
    pub const PAINTBRUSH: &str = "\u{e2e7}";
    pub const SLIDERS: &str = "\u{e29a}";
    pub const FOLDER_OPEN: &str = "\u{e247}";
    pub const CHEVRON_LEFT: &str = "\u{e06e}";
    pub const CHEVRON_RIGHT: &str = "\u{e06f}";
    pub const CHEVRON_DOWN: &str = "\u{e06d}";
    /// Upward chevron glyph used by collapse controls.
    pub const CHEVRON_UP: &str = "\u{e070}";
    pub const USER: &str = "\u{e19f}";
    pub const NEWSPAPER: &str = "\u{e124}";
    pub const QUOTE: &str = "\u{e239}";
    pub const FORWARD: &str = "\u{e229}";
    pub const SHARE_2: &str = "\u{e156}";
    pub const TRASH_2: &str = "\u{e18e}";
    pub const INFO: &str = "\u{e0f9}";
    pub const DOWNLOAD: &str = "\u{e0b2}";
    pub const PRINTER: &str = "\u{e141}";
    pub const ROTATE_CCW: &str = "\u{e148}";
    pub const ROTATE_CW: &str = "\u{e149}";
    pub const FLIP_HORIZONTAL: &str = "\u{e35e}";
    pub const FLIP_VERTICAL: &str = "\u{e360}";
    pub const UNDO_2: &str = "\u{e2a1}";
    pub const FRAME: &str = "\u{e291}";
}

pub(super) fn draw_lucide_icon(
    painter: &egui::Painter,
    center: Pos2,
    icon: &str,
    size: f32,
    color: Color32,
) {
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(size),
        color,
    );
}

pub(super) fn draw_icon_search(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::SEARCH, size, color);
}

pub(super) fn draw_icon_refresh(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::REFRESH, size, color);
}

pub(super) fn draw_icon_sticker(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::SMILE, size, color);
}

pub(super) fn draw_icon_send(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::SEND, size, color);
}

pub(super) fn draw_icon_phone(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::PHONE, size, color);
}

pub(super) fn draw_icon_video(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::VIDEO, size, color);
}

pub(super) fn draw_icon_image(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::IMAGE, size, color);
}

pub(super) fn draw_icon_camera(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::CAMERA, size, color);
}

pub(super) fn draw_icon_mic(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::MIC, size, color);
}

pub(super) fn draw_icon_attachment(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    draw_lucide_icon(painter, center, lucide::PAPERCLIP, size, color);
}

pub(super) fn draw_icon_chat_nav(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::MESSAGE_SQUARE, size, color);
}

pub(super) fn draw_icon_contacts(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::USERS, size, color);
}

pub(super) fn draw_icon_cloud(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::CLOUD, size, color);
}

pub(super) fn draw_icon_settings(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::SETTINGS, size, color);
}
pub(super) fn draw_icon_feed(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let w = (size * 0.78).max(10.0);
    let h = (size * 0.82).max(10.0);
    let sw = (size * 0.085).clamp(1.3, 1.8);
    let card = Rect::from_center_size(center, Vec2::new(w, h));
    painter.rect_stroke(card, CornerRadius::same(3), Stroke::new(sw, color), egui::StrokeKind::Middle);
    let pad_x = w * 0.20;
    let left = card.left() + pad_x;
    let right = card.right() - pad_x;
    let y1 = card.top() + h * 0.30;
    let y2 = card.top() + h * 0.52;
    let y3 = card.top() + h * 0.74;
    painter.line_segment([Pos2::new(left, y1), Pos2::new(right, y1)], Stroke::new(sw, color));
    painter.line_segment([Pos2::new(left, y2), Pos2::new(right, y2)], Stroke::new(sw, color));
    painter.line_segment(
        [Pos2::new(left, y3), Pos2::new(left + (right - left) * 0.62, y3)],
        Stroke::new(sw, color),
    );
}

pub(super) fn draw_icon_hourglass(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let hw = (size * 0.32).max(4.0);
    let hh = (size * 0.42).max(5.5);
    let sw = (size * 0.095).clamp(1.3, 1.8);
    let top_l = Pos2::new(center.x - hw, center.y - hh);
    let top_r = Pos2::new(center.x + hw, center.y - hh);
    let bot_l = Pos2::new(center.x - hw, center.y + hh);
    let bot_r = Pos2::new(center.x + hw, center.y + hh);
    painter.line_segment([top_l, top_r], Stroke::new(sw, color));
    painter.line_segment([bot_l, bot_r], Stroke::new(sw, color));
    painter.line_segment([top_l, bot_r], Stroke::new(sw, color));
    painter.line_segment([top_r, bot_l], Stroke::new(sw, color));
}

pub(super) fn draw_icon_drawer(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    // Icon ⓘ to rõ thay vì PANEL_RIGHT mờ khó thấy.
    draw_lucide_icon(painter, center, lucide::INFO, size * 1.15, color);
}

pub(super) fn draw_icon_pin(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::PIN, size, color);
}

pub(super) fn draw_icon_copy(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    draw_lucide_icon(painter, center, lucide::COPY, size, color);
}

pub(super) fn draw_icon_user_plus(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    draw_lucide_icon(painter, center, lucide::USER_PLUS, size, color);
}

/// Draw a crisp diagonal vector pencil (avoids missing `✎` glyph boxes across system fonts).
pub(super) fn draw_icon_pencil(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    let r = (size * 0.38).max(3.0);
    let sw = (size * 0.13).clamp(1.2, 2.0);
    let tip = Pos2::new(center.x - r * 0.85, center.y + r * 0.85);
    let tail = Pos2::new(center.x + r * 0.78, center.y - r * 0.78);
    let body_start = Pos2::new(center.x - r * 0.35, center.y + r * 0.35);
    painter.line_segment([body_start, tail], Stroke::new(sw * 1.35, color));
    painter.line_segment([tip, body_start], Stroke::new(sw * 0.9, color));
    let cap_a = Pos2::new(center.x + r * 0.42, center.y - r * 0.95);
    let cap_b = Pos2::new(center.x + r * 0.95, center.y - r * 0.42);
    painter.line_segment([cap_a, cap_b], Stroke::new(sw * 0.95, color));
}

/// Draw a crisp filled right-pointing play triangle (avoids missing `▶` glyph boxes).
pub(super) fn draw_icon_play(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    let r = (size * 0.38).max(3.5);
    let pts = vec![
        Pos2::new(center.x - r * 0.55, center.y - r * 0.85),
        Pos2::new(center.x + r * 0.95, center.y),
        Pos2::new(center.x - r * 0.55, center.y + r * 0.85),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Draw a crisp vector pause icon (two vertical bars).
pub(super) fn draw_icon_pause(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    let bar_w = (size * 0.18).clamp(2.0, 4.0);
    let bar_h = (size * 0.65).max(6.0);
    let gap = (size * 0.22).max(3.0);
    let b1 = Rect::from_center_size(Pos2::new(center.x - gap, center.y), Vec2::new(bar_w, bar_h));
    let b2 = Rect::from_center_size(Pos2::new(center.x + gap, center.y), Vec2::new(bar_w, bar_h));
    painter.rect_filled(b1, CornerRadius::same(1), color);
    painter.rect_filled(b2, CornerRadius::same(1), color);
}

/// Draw a crisp vector clock icon (avoids missing `🕒` glyph boxes).
pub(super) fn draw_icon_clock(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    let r = (size * 0.40).max(4.5);
    let sw = (size * 0.10).clamp(1.2, 1.8);
    painter.circle_stroke(center, r, Stroke::new(sw, color));
    painter.line_segment([center, Pos2::new(center.x, center.y - r * 0.52)], Stroke::new(sw, color));
    painter.line_segment(
        [center, Pos2::new(center.x + r * 0.42, center.y + r * 0.18)],
        Stroke::new(sw, color),
    );
}

/// Draw a crisp vector warning triangle with exclamation mark (avoids missing `⚠` glyph boxes).
pub(super) fn draw_icon_warning(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    let r = (size * 0.44).max(4.5);
    let sw = (size * 0.11).clamp(1.2, 1.8);
    let top = Pos2::new(center.x, center.y - r * 0.85);
    let left = Pos2::new(center.x - r * 0.92, center.y + r * 0.78);
    let right = Pos2::new(center.x + r * 0.92, center.y + r * 0.78);
    painter.line_segment([top, right], Stroke::new(sw, color));
    painter.line_segment([right, left], Stroke::new(sw, color));
    painter.line_segment([left, top], Stroke::new(sw, color));
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - r * 0.25),
            Pos2::new(center.x, center.y + r * 0.26),
        ],
        Stroke::new(sw, color),
    );
    painter.circle_filled(Pos2::new(center.x, center.y + r * 0.50), sw * 0.55, color);
}

pub const REACTION_LIST: [(&str, &str, &str); 6] = [
    ("👍", "like", "Thích"),
    ("❤️", "heart", "Yêu thích"),
    ("😆", "smile", "Haha"),
    ("😮", "surprised", "Wow"),
    ("😢", "cry", "Buồn"),
    ("😠", "rage", "Phẫn nộ"),
];

pub fn emoji_to_tex_key(emoji: &str) -> &'static str {
    match emoji.trim() {
        "👍" | "/-strong" => "like",
        "❤️" | "❤" | "/-heart" => "heart",
        "😆" | ":>" => "smile",
        "😮" | ":o" => "surprised",
        "😢" | ":-((" => "cry",
        "😠" | ":-h" => "rage",
        _ => "",
    }
}

pub(super) const APP_ICON_SVG: &[u8] = include_bytes!("../assets/app_icon.svg");

/// Rasterize the embedded SVG application logo into a straight (unpremultiplied) RGBA buffer
/// of `size x size` pixels with transparent corners preserved.
pub(super) fn render_app_logo_rgba(size: u32) -> Option<Vec<u8>> {
    if size == 0 {
        return None;
    }
    let opt = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers::default();
    let tree = resvg::usvg::Tree::from_data(APP_ICON_SVG, &opt, &resolvers).ok()?;
    let src = tree.size();
    let sx = size as f32 / src.width().max(1.0);
    let sy = size as f32 / src.height().max(1.0);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut rgba = Vec::with_capacity((size as usize) * (size as usize) * 4);
    for px in pixmap.pixels() {
        let c = px.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some(rgba)
}

/// Rasterize the embedded SVG application icon to a 256x256 RGBA bitmap for the OS window/taskbar (`ViewportBuilder::with_icon`).
pub fn load_app_icon() -> Option<egui::IconData> {
    let size: u32 = 256;
    let rgba = render_app_logo_rgba(size)?;
    Some(egui::IconData {
        rgba,
        width: size,
        height: size,
    })
}

/// Rows of the 3x5 bitmap font used by the unread badges (bit 2 is the left column).
fn badge_glyph_3x5(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        _ => [0; 5],
    }
}

/// Render the notification-area icon at its exact pixel size with a red unread pill in the
/// bottom-right corner. Drawing at the target size keeps the digits sharp at 16 px.
///
/// Returns straight-alpha RGBA, or `None` when there is nothing unread or `size` is below 16.
pub fn render_tray_icon_with_badge(size: u32, unread_count: usize) -> Option<egui::IconData> {
    if size < 16 {
        return None;
    }
    let label = crate::os_notify::format_dock_badge_label(unread_count)?;
    let mut rgba = render_app_logo_rgba(size)?;
    let side = size as usize;
    let height = (side * 7 + 5) / 10;
    // Glyphs are 3 units wide with a 1 unit gap between them.
    let text_units = label.chars().count() * 4 - 1;
    let scale = ((height - 4) / 5).min((side - 2) / text_units).max(1);
    let text_w = text_units * scale;
    let width = (text_w + 4).max(height).min(side);
    let (left, top) = (side - width, side - height);

    let (half_w, half_h) = (width as f32 * 0.5, height as f32 * 0.5);
    // Longer labels get tighter corners so the outer digits stay on red at large sizes.
    let radius = if label.len() > 1 {
        half_h.min(8.0)
    } else {
        half_h
    };
    let (cx, cy) = (left as f32 + half_w, top as f32 + half_h);
    for y in top..side {
        for x in left..side {
            let dx = ((x as f32 + 0.5 - cx).abs() - (half_w - radius)).max(0.0);
            let dy = ((y as f32 + 0.5 - cy).abs() - (half_h - radius)).max(0.0);
            let dist = dx.hypot(dy);
            let cover = (radius + 0.5 - dist).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let idx = (y * side + x) * 4;
            let under = f32::from(rgba[idx + 3]) / 255.0 * (1.0 - cover);
            let alpha = cover + under;
            for (channel, red) in [229.0_f32, 37.0, 42.0].into_iter().enumerate() {
                let below = f32::from(rgba[idx + channel]);
                rgba[idx + channel] = ((red * cover + below * under) / alpha).round() as u8;
            }
            rgba[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }

    let text_left = left + width.saturating_sub(text_w) / 2;
    let text_top = top + height.saturating_sub(5 * scale) / 2;
    for (i, ch) in label.chars().enumerate() {
        let glyph_left = text_left + i * 4 * scale;
        for (row, mask) in badge_glyph_3x5(ch).into_iter().enumerate() {
            for col in (0..3).filter(|col| (mask >> (2 - *col)) & 1 == 1) {
                for y in text_top + row * scale..text_top + (row + 1) * scale {
                    for x in glyph_left + col * scale..glyph_left + (col + 1) * scale {
                        let idx = (y * side + x) * 4;
                        rgba[idx..idx + 4].fill(255);
                    }
                }
            }
        }
    }

    Some(egui::IconData {
        rgba,
        width: size,
        height: size,
    })
}

/// Render a dynamic 64x64 RGBA window/taskbar icon with a crisp anti-aliased red unread badge
/// (`1`..`99+`) using a 3x5 bitmap pixel font renderer.
pub fn load_app_icon_with_badge(unread_count: usize) -> Option<egui::IconData> {
    if unread_count == 0 {
        return load_app_icon();
    }
    let size: u32 = 64;
    let mut rgba = render_app_logo_rgba(size)?;

    let label = if unread_count > 99 {
        "99+".to_string()
    } else {
        unread_count.to_string()
    };
    let chars: Vec<char> = label.chars().collect();

    let blend_pixel = |buf: &mut [u8], x: i32, y: i32, r: u8, g: u8, b: u8, alpha: u8| {
        if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 || alpha == 0 {
            return;
        }
        let idx = ((y as u32 * size + x as u32) * 4) as usize;
        let src_a = alpha as f32 / 255.0;
        let dst_a = buf[idx + 3] as f32 / 255.0;
        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= 0.0 {
            return;
        }
        buf[idx] = (((r as f32) * src_a + (buf[idx] as f32) * dst_a * (1.0 - src_a)) / out_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        buf[idx + 1] = (((g as f32) * src_a + (buf[idx + 1] as f32) * dst_a * (1.0 - src_a))
            / out_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        buf[idx + 2] = (((b as f32) * src_a + (buf[idx + 2] as f32) * dst_a * (1.0 - src_a))
            / out_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        buf[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    };

    let scale: f32 = 2.0;
    let badge_radius: f32 = 6.5 * scale;
    let half_span: f32 = if chars.len() >= 3 {
        4.0 * scale
    } else if chars.len() == 2 {
        2.0 * scale
    } else {
        0.0
    };
    let border_w: f32 = 1.2 * scale;
    let cx: f32 = (size as f32) - badge_radius - half_span - border_w.ceil();
    let cy: f32 = badge_radius + border_w.floor();

    let min_y = ((cy - badge_radius - border_w - 1.0).floor() as i32).max(0);
    let max_y = ((cy + badge_radius + border_w + 2.0).ceil() as i32).min(size as i32);
    let min_x = ((cx - half_span - badge_radius - border_w - 1.0).floor() as i32).max(0);
    let max_x = ((cx + half_span + badge_radius + border_w + 2.0).ceil() as i32).min(size as i32);

    for y in min_y..max_y {
        for x in min_x..max_x {
            let fx = x as f32;
            let fy = y as f32;
            let lo_x = cx - half_span;
            let hi_x = (cx + half_span).max(lo_x);
            let clamped_x = fx.clamp(lo_x, hi_x);
            let dist = (fx - clamped_x).hypot(fy - cy);
            if dist <= badge_radius + border_w + 0.6 {
                if dist <= badge_radius - 0.5 {
                    blend_pixel(&mut rgba, x, y, 239, 56, 56, 255);
                } else if dist <= badge_radius + 0.5 {
                    let t = dist - (badge_radius - 0.5);
                    let r = (239.0 * (1.0 - t) + 255.0 * t).round() as u8;
                    let g = (56.0 * (1.0 - t) + 255.0 * t).round() as u8;
                    let b = (56.0 * (1.0 - t) + 255.0 * t).round() as u8;
                    blend_pixel(&mut rgba, x, y, r, g, b, 255);
                } else if dist <= badge_radius + border_w - 0.3 {
                    blend_pixel(&mut rgba, x, y, 255, 255, 255, 255);
                } else {
                    let a = ((badge_radius + border_w + 0.6 - dist) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    blend_pixel(&mut rgba, x, y, 255, 255, 255, a);
                }
            }
        }
    }

    let px_scale: i32 = 2;
    let glyph_w: i32 = 3 * px_scale;
    let glyph_h: i32 = 5 * px_scale;
    let gap: i32 = px_scale;
    let total_w: i32 = (chars.len() as i32) * glyph_w + ((chars.len() as i32 - 1).max(0)) * gap;
    let start_x: i32 = (cx - (total_w as f32) * 0.5).round() as i32;
    let start_y: i32 = (cy - (glyph_h as f32) * 0.5).round() as i32;

    for (idx, ch) in chars.iter().enumerate() {
        let rows = badge_glyph_3x5(*ch);
        let gx = start_x + (idx as i32) * (glyph_w + gap);
        for (r, mask) in rows.iter().enumerate() {
            for c in 0..3_i32 {
                if (mask >> (2 - c)) & 1 == 1 {
                    for dy in 0..px_scale {
                        for dx in 0..px_scale {
                            blend_pixel(
                                &mut rgba,
                                gx + c * px_scale + dx,
                                start_y + (r as i32) * px_scale + dy,
                                255,
                                255,
                                255,
                                255,
                            );
                        }
                    }
                }
            }
        }
    }

    Some(egui::IconData {
        rgba,
        width: size,
        height: size,
    })
}

pub(super) fn load_app_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let size: u32 = 256;
    let rgba = render_app_logo_rgba(size)?;
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba);
    Some(ctx.load_texture("zalo_app_logo", color_img, TextureOptions::LINEAR))
}

pub(super) fn load_default_emoji_textures(ctx: &egui::Context) -> HashMap<String, TextureHandle> {
    let raw: [(&str, &[u8]); 6] = [
        ("like", include_bytes!("../assets/emojis/like.png")),
        ("heart", include_bytes!("../assets/emojis/heart.png")),
        ("smile", include_bytes!("../assets/emojis/smile.png")),
        (
            "surprised",
            include_bytes!("../assets/emojis/surprised.png"),
        ),
        ("cry", include_bytes!("../assets/emojis/cry.png")),
        ("rage", include_bytes!("../assets/emojis/rage.png")),
    ];
    let mut map = HashMap::new();
    for (name, bytes) in raw {
        if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let color_img =
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            let tex = ctx.load_texture(
                format!("zalo_emoji_{name}"),
                color_img,
                TextureOptions::LINEAR,
            );
            map.insert(name.to_string(), tex);
        }
    }
    map
}

/// Render an iOS/Zalo PC style rounded Toggle Switch in pure egui.
pub(super) fn render_toggle_switch(
    ui: &mut egui::Ui,
    value: &mut bool,
    pal: &ThemePalette,
) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let bg = if *value {
        if resp.hovered() {
            pal.primary_hover
        } else {
            pal.primary
        }
    } else if resp.hovered() {
        pal.text_muted.gamma_multiply(0.65)
    } else {
        pal.border
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);

    let knob_radius = 7.0_f32;
    let knob_x = if *value {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        knob_radius,
        Color32::WHITE,
    );
    resp
}

static CJK_LOADED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ACTIVE_FONT_CHOICE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub(crate) fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x3040..=0x30FF | 0x3130..=0x318F | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF)
}

/// Load the CJK fallback the first time Han / Kana / Hangul text shows up. msyh.ttc alone is
/// ~20 MB held in memory for the whole run, which a Vietnamese-only user never needs.
pub(super) fn ensure_cjk_font<'a>(ctx: &egui::Context, mut texts: impl Iterator<Item = &'a str>) {
    use std::sync::atomic::Ordering;
    if CJK_LOADED.load(Ordering::Relaxed) || !texts.any(|t| t.chars().any(is_cjk)) {
        return;
    }
    CJK_LOADED.store(true, Ordering::Relaxed);
    let choice = ACTIVE_FONT_CHOICE
        .lock()
        .map(|c| c.clone())
        .unwrap_or_else(|_| "default".into());
    build_fonts(ctx, &choice, true);
}

pub(super) fn setup_custom_fonts_with_choice(ctx: &egui::Context, font_choice: &str) {
    if let Ok(mut active) = ACTIVE_FONT_CHOICE.lock() {
        *active = font_choice.to_string();
    }
    let with_cjk = CJK_LOADED.load(std::sync::atomic::Ordering::Relaxed);
    build_fonts(ctx, font_choice, with_cjk);
}

/// Build egui fonts; the bundled sans bytes are shared with `screen_capture`.
pub(super) fn build_fonts(ctx: &egui::Context, font_choice: &str, with_cjk: bool) {
    let mut fonts = egui::FontDefinitions::default();

    /// 1. Embed official Lucide Icon Font (vector glyphs for all UI icons)
    const LUCIDE_BYTES: &[u8] = include_bytes!("../assets/fonts/lucide.ttf");
    let mut lucide_font = egui::FontData::from_static(LUCIDE_BYTES);
    lucide_font.tweak = egui::FontTweak {
        y_offset_factor: 0.05,
        ..Default::default()
    };
    fonts.font_data.insert(
        "lucide_font".to_owned(),
        std::sync::Arc::new(lucide_font),
    );

    // 2. Bundled Vietnamese sans-serif (Regular + SemiBold) so diacritics & bold headings
    /// render identically on every OS. System fonts below are only an optional override.
    const BUNDLED_SANS: &[u8] = crate::screen_capture::BEVIETNAM_PRO_REGULAR_TTF;
    const BUNDLED_SANS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-SemiBold.ttf");
    fonts.font_data.insert(
        "bundled_sans".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(BUNDLED_SANS)),
    );
    fonts.font_data.insert(
        "bundled_sans_semibold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(BUNDLED_SANS_SEMIBOLD)),
    );
    use_bundled_emoji_font(&mut fonts);

    // 3. Optional user-selected system or custom font family (Requirement R2)
    let mut selected_font_loaded = false;
    let choice_norm = font_choice.trim().to_lowercase();
    match choice_norm.as_str() {
        "segoe_ui" | "segoe" => {
            let candidates = [
                "C:\\Windows\\Fonts\\segoeui.ttf",
                "/usr/share/fonts/truetype/segoeui.ttf",
            ];
            for path in candidates {
                if let Ok(font_data) = std::fs::read(path) {
                    fonts.font_data.insert(
                        "selected_font".to_owned(),
                        std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                    );
                    selected_font_loaded = true;
                    break;
                }
            }
        }
        "arial" => {
            let candidates = [
                "C:\\Windows\\Fonts\\arial.ttf",
                "/System/Library/Fonts/Supplemental/Arial.ttf",
                "/Library/Fonts/Arial.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ];
            for path in candidates {
                if let Ok(font_data) = std::fs::read(path) {
                    fonts.font_data.insert(
                        "selected_font".to_owned(),
                        std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                    );
                    selected_font_loaded = true;
                    break;
                }
            }
        }
        "tahoma" => {
            let candidates = [
                "C:\\Windows\\Fonts\\tahoma.ttf",
                "/System/Library/Fonts/Supplemental/Tahoma.ttf",
            ];
            for path in candidates {
                if let Ok(font_data) = std::fs::read(path) {
                    fonts.font_data.insert(
                        "selected_font".to_owned(),
                        std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                    );
                    selected_font_loaded = true;
                    break;
                }
            }
        }
        "open_sans" => {
            /// Bundled Open Sans (OFL), the face Telegram Desktop uses; covers Vietnamese.
            const OPEN_SANS: &[u8] = include_bytes!("../assets/fonts/OpenSans-Regular.ttf");
            const OPEN_SANS_SEMIBOLD: &[u8] =
                include_bytes!("../assets/fonts/OpenSans-SemiBold.ttf");
            fonts.font_data.insert(
                "selected_font".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(OPEN_SANS)),
            );
            fonts.font_data.insert(
                "selected_font_semibold".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(OPEN_SANS_SEMIBOLD)),
            );
            selected_font_loaded = true;
        }
        "default" | "" => {
            // Uses bundled_sans directly at priority index 0
        }
        _custom_path => {
            if let Ok(font_data) = std::fs::read(font_choice.trim()) {
                fonts.font_data.insert(
                    "selected_font".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                );
                selected_font_loaded = true;
            }
        }
    }

    // Also load generic system vietnamese_font as supplementary candidate if available
    let font_candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "C:\\Windows\\Fonts\\tahoma.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Tahoma.ttf",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];

    for path in font_candidates {
        if let Ok(font_data) = std::fs::read(path) {
            fonts.font_data.insert(
                "vietnamese_font".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(font_data)),
            );
            break;
        }
    }

    // 4. Optional CJK (Chinese / Japanese / Korean) system font fallback (#5, #6)
    let cjk_candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\simsun.ttc",
        "C:\\Windows\\Fonts\\malgun.ttf",
        "C:\\Windows\\Fonts\\YuGothR.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/wqy-zenhei/wqy-zenhei.ttc",
    ];
    for path in cjk_candidates.into_iter().filter(|_| with_cjk) {
        if let Ok(font_data) = std::fs::read(path) {
            fonts
                .font_data
                .insert("cjk_font".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(font_data)));
            break;
        }
    }

    // If a custom or system font is selected, place it at index 0.
    // Index 1 (or 0 for default) is bundled_sans, guaranteeing full Vietnamese diacritic coverage.
    let prop = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    if selected_font_loaded {
        prop.insert(0, "selected_font".to_owned());
        prop.insert(1, "bundled_sans".to_owned());
    } else {
        prop.insert(0, "bundled_sans".to_owned());
    }
    if fonts.font_data.contains_key("vietnamese_font") && !selected_font_loaded {
        prop.push("vietnamese_font".to_owned());
    }
    if fonts.font_data.contains_key("cjk_font") {
        prop.push("cjk_font".to_owned());
    }
    prop.push("lucide_font".to_owned());

    let mono = fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default();
    mono.push("bundled_sans".to_owned());
    if fonts.font_data.contains_key("vietnamese_font") {
        mono.push("vietnamese_font".to_owned());
    }
    if fonts.font_data.contains_key("cjk_font") {
        mono.push("cjk_font".to_owned());
    }
    mono.push("lucide_font".to_owned());

    let semibold = fonts.families.entry(font_family_semibold()).or_default();
    if fonts.font_data.contains_key("selected_font_semibold") {
        semibold.push("selected_font_semibold".to_owned());
    }
    if selected_font_loaded {
        semibold.push("selected_font".to_owned());
    }
    semibold.push("bundled_sans_semibold".to_owned());
    semibold.push("bundled_sans".to_owned());
    semibold.push(EMOJI_FONT.to_owned());
    if fonts.font_data.contains_key("vietnamese_font") {
        semibold.push("vietnamese_font".to_owned());
    }
    if fonts.font_data.contains_key("cjk_font") {
        semibold.push("cjk_font".to_owned());
    }
    semibold.push("lucide_font".to_owned());

    let load_os_font_first = |fonts: &mut egui::FontDefinitions, key: &str, paths: &[&str]| {
        for p in paths {
            if let Ok(bytes) = std::fs::read(p) {
                fonts
                    .font_data
                    .insert(key.to_owned(), egui::FontData::from_owned(bytes).into());
                return true;
            }
        }
        false
    };
    let script_loaded = load_os_font_first(
        &mut fonts,
        "os_textfx_script",
        &[
            "C:/Windows/Fonts/segoepr.ttf",
            "C:/Windows/Fonts/comic.ttf",
            "/System/Library/Fonts/Supplemental/ChalkboardSE.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
        ],
    );
    let serif_loaded = load_os_font_first(
        &mut fonts,
        "os_textfx_serif",
        &[
            "C:/Windows/Fonts/georgia.ttf",
            "C:/Windows/Fonts/times.ttf",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        ],
    );
    let mono_fx_loaded = load_os_font_first(
        &mut fonts,
        "os_textfx_mono",
        &[
            "C:/Windows/Fonts/consola.ttf",
            "/System/Library/Fonts/Menlo.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ],
    );

    let has_vn = fonts.font_data.contains_key("vietnamese_font");
    let has_cjk = fonts.font_data.contains_key("cjk_font");
    for (fam, os_key, loaded) in [
        (font_family_textfx_script(), "os_textfx_script", script_loaded),
        (font_family_textfx_serif(), "os_textfx_serif", serif_loaded),
        (font_family_textfx_mono(), "os_textfx_mono", mono_fx_loaded),
    ] {
        let entry = fonts.families.entry(fam).or_default();
        if loaded {
            entry.push(os_key.to_owned());
        }
        entry.push("bundled_sans".to_owned());
        entry.push(EMOJI_FONT.to_owned());
        if has_vn {
            entry.push("vietnamese_font".to_owned());
        }
        if has_cjk {
            entry.push("cjk_font".to_owned());
        }
        entry.push("lucide_font".to_owned());
    }

    ctx.set_fonts(fonts);
}

const EMOJI_FONT: &str = "noto_emoji";

/// Replace egui's built-in emoji fallback with the bundled Noto Emoji 3.002.
///
/// The built-in copy stops around Unicode 8, so newer emoji such as 🤣 drew as `◻`.
/// The bundled font also maps the U+FE0F variation selector to an empty glyph;
/// before, every "❤️" sent from a phone ended in a `◻`.
fn use_bundled_emoji_font(fonts: &mut egui::FontDefinitions) {
    // Static Regular instance of google/fonts `ofl/notoemoji/NotoEmoji[wght].ttf`,
    /// with the layout tables dropped because egui does no shaping.
    const NOTO_EMOJI: &[u8] = include_bytes!("../assets/fonts/NotoEmoji-Regular.ttf");
    const BUILTIN_EMOJI: &str = "NotoEmoji-Regular";
    fonts.font_data.remove(BUILTIN_EMOJI);
    fonts.font_data.insert(
        EMOJI_FONT.to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(NOTO_EMOJI)),
    );
    for family in fonts.families.values_mut() {
        for name in family.iter_mut().filter(|name| *name == BUILTIN_EMOJI) {
            *name = EMOJI_FONT.to_owned();
        }
    }
    // egui 0.38 no longer lists its emoji font in the default families (`monochrome_emoji_fonts`
    // is off), so the replacement above finds nothing. Without an emoji font every emoji fell back
    // to a half-em placeholder, and the Twemoji images painted over it overlapped (#382).
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let entry = fonts.families.entry(family).or_default();
        if !entry.iter().any(|name| name == EMOJI_FONT) {
            entry.push(EMOJI_FONT.to_owned());
        }
    }
}

pub(super) fn style_context_menu(ui: &mut egui::Ui, pal: &ThemePalette, width: f32) {
    ui.set_width(width);
    ui.set_min_width(width);
    ui.set_max_width(width);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
    ui.spacing_mut().interact_size.y = 28.0;
    let v = ui.visuals_mut();
    let r = CornerRadius::same(6);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.weak_bg_fill = pal.bg_hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.corner_radius = r;
    v.widgets.open.weak_bg_fill = pal.bg_selected;
    v.widgets.open.bg_stroke = Stroke::NONE;
    v.widgets.open.corner_radius = r;
    v.widgets.active.weak_bg_fill = pal.bg_selected;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.corner_radius = r;
}

pub(super) fn context_menu_item(
    ui: &mut egui::Ui,
    icon: Option<&str>,
    label: &str,
    pal: &ThemePalette,
    is_danger: bool,
) -> egui::Response {
    let w = ui.available_width().clamp(120.0, ui.max_rect().width().max(120.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if resp.hovered() {
        let fill = if is_danger {
            pal.soft_tint(pal.danger)
        } else {
            pal.bg_hover
        };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    }
    let text_col = if is_danger {
        pal.danger_text
    } else {
        pal.text_primary
    };
    let text_x = if let Some(ic) = icon {
        let ic_col = if is_danger {
            pal.danger_text
        } else {
            pal.text_secondary
        };
        draw_lucide_icon(
            ui.painter(),
            Pos2::new(rect.left() + 14.0, rect.center().y),
            ic,
            13.0,
            ic_col,
        );
        rect.left() + 29.0
    } else {
        rect.left() + 10.0
    };
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        text_col,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn context_menu_color_dot_item(
    ui: &mut egui::Ui,
    label: &str,
    dot_col: Color32,
    checked: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let w = ui.available_width().clamp(120.0, ui.max_rect().width().max(120.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if checked || resp.hovered() {
        let fill = if checked { pal.bg_selected } else { pal.bg_hover };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    }
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 13.0, rect.center().y), 4.0, dot_col);
    ui.painter().text(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        pal.text_primary,
    );
    if checked {
        draw_lucide_icon(
            ui.painter(),
            Pos2::new(rect.right() - 12.0, rect.center().y),
            lucide::CHECK,
            12.0,
            pal.primary,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn context_menu_divider(ui: &mut egui::Ui, pal: &ThemePalette) {
    let w = ui.available_width().clamp(100.0, ui.max_rect().width().max(100.0));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 6.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [Pos2::new(rect.left() + 6.0, y), Pos2::new(rect.right() - 6.0, y)],
        Stroke::new(1.0_f32, pal.border),
    );
}

/// Full-width clickable row with text selection disabled so child labels never steal hover/clicks with an I-beam cursor.
pub fn clickable_row_with_bg(
    ui: &mut egui::Ui,
    hover_fill: Color32,
    min_height: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let resp = ui
        .scope(|ui| {
            ui.style_mut().interaction.selectable_labels = false;
            ui.horizontal(|ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(min_height);
                add_contents(ui);
            })
            .response
        })
        .inner
        .interact(Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().set(
            bg_idx,
            egui::Shape::rect_filled(
                resp.rect.expand2(Vec2::new(6.0, 2.0)),
                CornerRadius::same(6),
                hover_fill,
            ),
        );
    }
    resp
}

pub(super) fn clickable_full_row(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    clickable_row_with_bg(ui, pal.bg_hover, 26.0, add_contents)
}

#[cfg(test)]
mod emoji_layout_tests {
    use eframe::egui;

    /// Each emoji must take at least the width of the Twemoji image painted over it, or a run of
    /// emoji overlaps (#382). This failed when the bundled emoji font was not in the families.
    #[test]
    fn emoji_glyphs_are_as_wide_as_the_painted_image() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        super::build_fonts(&ctx, "default", false);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for size in [14.0_f32, 28.0] {
                let id = egui::FontId::proportional(size);
                for emoji in ["😭", "👍", "🤣"] {
                    assert!(ui.fonts_mut(|f| f.has_glyphs(&id, emoji)), "{emoji} has no glyph");
                }
                let galley = ui
                    .painter()
                    .layout_no_wrap("😭😭😭".to_owned(), id, egui::Color32::WHITE);
                for glyph in galley.rows.iter().flat_map(|row| row.glyphs.iter()) {
                    let side = glyph.font_height * super::super::color_emoji::IMAGE_SCALE;
                    assert!(
                        glyph.advance_width >= side * 0.95,
                        "size {size}: advance {} narrower than image {side}",
                        glyph.advance_width
                    );
                }
            }
        });
        out.textures_delta.clear();
    }
}
