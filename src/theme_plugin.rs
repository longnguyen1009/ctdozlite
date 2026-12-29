//! Declarative Theme Plugin & App Module Loader for ctdozlite.
//!
//! Community and seasonal themes (Christmas, Tet, Mid-Autumn, custom palettes) are pure JSON
//! manifests stored under `themes/<id>/theme.json` (or `themes/<id>.json`). General app modules
//! live under `plugins/<id>/plugin.json` with explicit capability declarations (`ThemePalette`,
//! `CanvasDecoration`, `StickerAssets`, `QuickReplies`, `SlashCommands`). Zero arbitrary code
//! execution, strict 64 KiB manifest cap, validated IDs, symlink rejection, and WCAG AA checks.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Maximum size of a single theme or app plugin JSON manifest (64 KiB).
pub const MAX_PLUGIN_MANIFEST_BYTES: u64 = 64 * 1024;
/// Maximum number of community plugins loaded per directory to bound startup work and RAM.
pub const MAX_COMMUNITY_PLUGINS: usize = 64;
/// Reserved ID for the built-in default theme (cannot be shadowed by external plugins).
pub const DEFAULT_THEME_ID: &str = "default";
/// Supported manifest schema version.
pub const THEME_PLUGIN_SCHEMA_VERSION: u32 = 1;

/// Closed set of pure-Rust vector ambient canvas effects supported by theme plugins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbientKind {
    #[default]
    None,
    /// Soft drifting snowflakes (Giáng Sinh / Winter).
    Snowfall,
    /// Drifting apricot & peach blossom petals (Tết / Spring).
    Petals,
    /// Gentle floating warm lanterns (Trung Thu / Festival).
    Lanterns,
    /// Subtle rising golden sparks (New Year / Celebration).
    Sparks,
}

/// Declarative ambient effect configuration inside a theme plugin manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbientSpec {
    #[serde(default)]
    pub kind: AmbientKind,
    /// Hex color strings (`#RRGGBB`) used by the ambient painter.
    #[serde(default)]
    pub colors: Vec<String>,
    /// Particle count (clamped to `0..=40`).
    #[serde(default = "default_ambient_density")]
    pub density: u8,
    /// Particle alpha multiplier (clamped to `0.05..=0.35`).
    #[serde(default = "default_ambient_opacity")]
    pub opacity: f32,
    /// Drift speed multiplier (clamped to `0.3..=2.0`).
    #[serde(default = "default_ambient_speed")]
    pub speed: f32,
}

fn default_ambient_density() -> u8 {
    24
}

fn default_ambient_opacity() -> f32 {
    0.22
}

fn default_ambient_speed() -> f32 {
    1.0
}

impl Default for AmbientSpec {
    fn default() -> Self {
        Self {
            kind: AmbientKind::None,
            colors: Vec::new(),
            density: 0,
            opacity: 0.22,
            speed: 1.0,
        }
    }
}

impl AmbientSpec {
    /// Clamp all numeric parameters into safe visual and CPU bounds.
    pub fn sanitized(mut self) -> Self {
        self.density = self.density.min(40);
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(0.05, 0.35)
        } else {
            0.22
        };
        self.speed = if self.speed.is_finite() {
            self.speed.clamp(0.3, 2.0)
        } else {
            1.0
        };
        self.colors.retain(|c| parse_hex_rgb(c).is_some());
        self.colors.truncate(6);
        self
    }
}

/// Declarative scene decorations rendered softly behind chat messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorationKind {
    /// Glowing Christmas string lights draped along the top edge.
    GarlandLights,
    /// Santa Claus & reindeer sleigh gliding across the upper sky.
    SantaSleigh,
    /// Cheerful snowman with carrot nose, scarf & top hat.
    Snowman,
    /// Layered Christmas pine tree with star and twinkling ornaments.
    PineTree,
    /// Swaying crimson Tet lanterns with golden tassels.
    TetLanterns,
    /// Curved apricot-blossom (hoa mai) branch.
    ApricotBranch,
    /// Lucky red envelope (bao lì xì) festive emblem.
    RedEnvelope,
    /// Soft glowing Mid-Autumn harvest full moon.
    FullMoon,
}

/// Placement anchor for a declarative canvas decoration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorationAnchor {
    #[default]
    BottomRight,
    BottomLeft,
    Top,
    TopLeft,
    TopRight,
    TopFly,
}

/// A single decorative element declared inside a theme plugin manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecorationSpec {
    pub kind: DecorationKind,
    #[serde(default)]
    pub anchor: DecorationAnchor,
    /// Opacity multiplier (clamped to `0.10..=0.85`).
    #[serde(default = "default_decor_opacity")]
    pub opacity: f32,
    /// Scale multiplier (clamped to `0.5..=1.6`).
    #[serde(default = "default_decor_scale")]
    pub scale: f32,
}

fn default_decor_opacity() -> f32 {
    0.55
}

fn default_decor_scale() -> f32 {
    1.0
}

impl DecorationSpec {
    /// Clamp numeric decoration parameters into safe visual bounds.
    pub fn sanitized(mut self) -> Self {
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(0.10, 0.85)
        } else {
            0.55
        };
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(0.5, 1.6)
        } else {
            1.0
        };
        self
    }
}

/// Optional dark and light semantic color token overrides (`#RRGGBB` or `#RRGGBBAA`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePaletteMap {
    #[serde(default)]
    pub dark: BTreeMap<String, String>,
    #[serde(default)]
    pub light: BTreeMap<String, String>,
}

/// Declarative JSON manifest for a built-in or community theme plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemePluginManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_plugin_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// 3 preview swatch hex colors (`#RRGGBB`) displayed on the theme card.
    #[serde(default)]
    pub preview_colors: Vec<String>,
    #[serde(default)]
    pub palette: ThemePaletteMap,
    #[serde(default)]
    pub ambient: AmbientSpec,
    /// Declarative festive scene decorations (snowman, Santa sleigh, pine tree, lanterns, etc.).
    #[serde(default)]
    pub decorations: Vec<DecorationSpec>,
}

fn default_schema_version() -> u32 {
    THEME_PLUGIN_SCHEMA_VERSION
}

fn default_plugin_version() -> String {
    "1.0.0".to_string()
}

/// A validated theme plugin registered in memory.
#[derive(Debug, Clone)]
pub struct ThemePluginEntry {
    pub manifest: ThemePluginManifest,
    pub builtin: bool,
    pub source_path: Option<String>,
}

/// Registry holding built-in themes + loaded community plugins from `themes/`.
#[derive(Debug, Clone, Default)]
pub struct ThemeRegistry {
    pub plugins: Vec<ThemePluginEntry>,
    pub warnings: Vec<String>,
}

/// Category of an app-level modular plugin discovered by [`PluginLoader`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginKind {
    #[default]
    Theme,
    StickerPack,
    QuickReply,
    SlashCommand,
}

/// Explicit opt-in capabilities declared by an app plugin (`plugins/<id>/plugin.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCapability {
    ThemePalette,
    CanvasDecoration,
    StickerAssets,
    QuickReplies,
    SlashCommands,
}

/// Unified modular plugin manifest (`plugins/<id>/plugin.json`) for future app modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppPluginManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_plugin_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: PluginKind,
    #[serde(default)]
    pub capabilities: Vec<PluginCapability>,
    /// Optional relative entry file inside the plugin directory (e.g. `theme.json`, `stickers.json`).
    #[serde(default)]
    pub entry: String,
}

/// Discovered modular plugin descriptor (either from `plugins/` or wrapped from `themes/`).
#[derive(Debug, Clone)]
pub struct DiscoveredPlugin {
    pub manifest: AppPluginManifest,
    pub root_dir: Option<PathBuf>,
    pub builtin: bool,
}

/// Unified app plugin loader aggregating `themes/` and `plugins/` directories safely.
#[derive(Debug, Clone, Default)]
pub struct PluginLoader {
    pub modules: Vec<DiscoveredPlugin>,
    pub warnings: Vec<String>,
}

impl PluginLoader {
    /// Discover modular plugins under `plugins_dir` and combine with loaded [`ThemeRegistry`] entries.
    pub fn discover(plugins_dir: &Path, theme_registry: &ThemeRegistry) -> Self {
        let mut loader = Self::default();
        for tp in &theme_registry.plugins {
            let mut caps = vec![PluginCapability::ThemePalette];
            if tp.manifest.ambient.kind != AmbientKind::None || !tp.manifest.decorations.is_empty()
            {
                caps.push(PluginCapability::CanvasDecoration);
            }
            loader.modules.push(DiscoveredPlugin {
                manifest: AppPluginManifest {
                    schema_version: tp.manifest.schema_version,
                    id: tp.manifest.id.clone(),
                    name: tp.manifest.name.clone(),
                    author: tp.manifest.author.clone(),
                    version: tp.manifest.version.clone(),
                    description: tp.manifest.description.clone(),
                    kind: PluginKind::Theme,
                    capabilities: caps,
                    entry: "theme.json".to_string(),
                },
                root_dir: tp.source_path.as_ref().map(PathBuf::from),
                builtin: tp.builtin,
            });
        }

        let Ok(entries) = std::fs::read_dir(plugins_dir) else {
            return loader;
        };
        let mut dirs: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                if meta.file_type().is_symlink() {
                    loader
                        .warnings
                        .push(format!("Bỏ qua symlink trong plugins/: {}", path.display()));
                    continue;
                }
                if meta.is_dir() {
                    let manifest_path = path.join("plugin.json");
                    if manifest_path.is_file() {
                        dirs.push(path);
                    }
                }
            }
        }
        dirs.sort();

        for dir in dirs.into_iter().take(MAX_COMMUNITY_PLUGINS) {
            let manifest_path = dir.join("plugin.json");
            let Ok(meta) = std::fs::symlink_metadata(&manifest_path) else {
                continue;
            };
            if meta.file_type().is_symlink() || meta.len() > MAX_PLUGIN_MANIFEST_BYTES {
                loader.warnings.push(format!(
                    "Bỏ qua plugin.json không hợp lệ/quá 64KB: {}",
                    dir.display()
                ));
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(mut m) = serde_json::from_str::<AppPluginManifest>(&raw) else {
                loader.warnings.push(format!(
                    "Lỗi JSON trong {}",
                    manifest_path.display()
                ));
                continue;
            };
            if m.schema_version != THEME_PLUGIN_SCHEMA_VERSION
                || !is_valid_plugin_id(&m.id)
                || m.name.trim().is_empty()
            {
                loader.warnings.push(format!(
                    "Manifest plugin không hợp lệ trong {}",
                    dir.display()
                ));
                continue;
            }
            if !m.entry.is_empty() && !is_safe_relative_entry(&m.entry) {
                loader.warnings.push(format!(
                    "Plugin '{}' có đường dẫn entry không an toàn: {}",
                    m.id, m.entry
                ));
                continue;
            }
            m.name = m.name.trim().chars().take(48).collect();
            m.author = m.author.trim().chars().take(48).collect();
            m.description = m.description.trim().chars().take(160).collect();
            if loader.modules.iter().any(|p| p.manifest.id == m.id) {
                loader
                    .warnings
                    .push(format!("Trùng id module plugin '{}'", m.id));
                continue;
            }
            loader.modules.push(DiscoveredPlugin {
                manifest: m,
                root_dir: Some(dir),
                builtin: false,
            });
        }
        loader
    }
}

/// Ensure a plugin's relative `entry` path contains only a simple filename (no traversal/slashes).
pub fn is_safe_relative_entry(entry: &str) -> bool {
    let t = entry.trim();
    !t.is_empty()
        && t.len() <= 64
        && !t.contains('/')
        && !t.contains('\\')
        && !t.contains("..")
        && !t.starts_with('.')
        && !t.chars().any(char::is_control)
}

/// Validate a plugin ID: 1..=48 chars of lowercase ASCII letters, digits, `-`, or `_`.
pub fn is_valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Parse `#RRGGBB` or `#RRGGBBAA` into RGB `[u8; 3]`.
pub fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

/// WCAG 2.1 relative luminance for an sRGB triplet.
pub fn relative_luminance_rgb(rgb: [u8; 3]) -> f64 {
    let chan = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * chan(rgb[0]) + 0.7152 * chan(rgb[1]) + 0.0722 * chan(rgb[2])
}

/// WCAG 2.1 contrast ratio (`1.0..=21.0`) between two RGB colors.
pub fn contrast_ratio_rgb(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (relative_luminance_rgb(a), relative_luminance_rgb(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Built-in default, Giáng Sinh (Christmas), Tết Nguyên Đán (Lunar New Year), and Trung Thu manifests.
pub fn builtin_manifests() -> Vec<ThemePluginManifest> {
    let default_theme = ThemePluginManifest {
        schema_version: THEME_PLUGIN_SCHEMA_VERSION,
        id: DEFAULT_THEME_ID.to_string(),
        name: "Mặc định".to_string(),
        author: "ctdozlite".to_string(),
        version: "1.0.0".to_string(),
        description: "Giao diện chuẩn ctdozlite (Sáng / Tối)".to_string(),
        preview_colors: vec![
            "#1E2128".to_string(),
            "#0068FF".to_string(),
            "#22C55E".to_string(),
        ],
        palette: ThemePaletteMap::default(),
        ambient: AmbientSpec::default(),
        decorations: Vec::new(),
    };

    let christmas_json = r##"{
      "schema_version": 1,
      "id": "christmas",
      "name": "Giáng Sinh",
      "author": "ctdozlite",
      "version": "1.1.0",
      "description": "Ông già Noel, người tuyết, cây thông, dây đèn và tuyết rơi",
      "preview_colors": ["#13221C", "#C81E3A", "#EAB308"],
      "palette": {
        "dark": {
          "bg_app": "#111D18",
          "bg_sidebar": "#15251F",
          "bg_chat_canvas": "#0E1814",
          "bg_elevated": "#1B2E26",
          "bg_hover": "#223A30",
          "bg_selected": "#2A473B",
          "bg_input": "#162720",
          "bg_input_track": "#22382F",
          "border": "#284237",
          "text_primary": "#F3F7F4",
          "text_secondary": "#B4C7BD",
          "text_muted": "#7C968A",
          "primary": "#C81E3A",
          "primary_hover": "#E0314E",
          "accent_online": "#22C55E",
          "warning": "#EAB308",
          "reaction_star": "#FACC15",
          "link_text": "#FCD34D",
          "bubble_out_bg": "#1D3B2F",
          "bubble_out_text": "#F3F7F4",
          "bubble_out_meta": "#9BC0AE",
          "bubble_in_bg": "#1A2C25",
          "bubble_in_border": "#2B453A",
          "bubble_in_text": "#F3F7F4",
          "bubble_in_meta": "#8BA69A"
        },
        "light": {
          "bg_app": "#FBF9F6",
          "bg_sidebar": "#F5F1EB",
          "bg_chat_canvas": "#F2EEE8",
          "bg_elevated": "#FFFFFF",
          "bg_hover": "#EAE4DC",
          "bg_selected": "#FCE7EA",
          "bg_input": "#FFFFFF",
          "bg_input_track": "#E7E1D8",
          "border": "#DED6CA",
          "text_primary": "#1C2A23",
          "text_secondary": "#46594F",
          "text_muted": "#6E8076",
          "primary": "#B91C1C",
          "primary_hover": "#DC2626",
          "accent_online": "#15803D",
          "warning": "#B45309",
          "reaction_star": "#D97706",
          "link_text": "#B91C1C",
          "bubble_out_bg": "#E7F4EC",
          "bubble_out_text": "#15271E",
          "bubble_out_meta": "#4A6858",
          "bubble_in_bg": "#FFFFFF",
          "bubble_in_border": "#DFD7CC",
          "bubble_in_text": "#1C2A23",
          "bubble_in_meta": "#63756C"
        }
      },
      "ambient": {
        "kind": "snowfall",
        "colors": ["#FFFFFF", "#DCEEFB"],
        "density": 28,
        "opacity": 0.26,
        "speed": 0.9
      },
      "decorations": [
        { "kind": "garland_lights", "anchor": "top", "opacity": 0.72, "scale": 1.0 },
        { "kind": "santa_sleigh", "anchor": "top_fly", "opacity": 0.62, "scale": 1.0 },
        { "kind": "pine_tree", "anchor": "bottom_left", "opacity": 0.50, "scale": 1.0 },
        { "kind": "snowman", "anchor": "bottom_right", "opacity": 0.60, "scale": 1.0 }
      ]
    }"##;

    let tet_json = r##"{
      "schema_version": 1,
      "id": "tet",
      "name": "Tết Nguyên Đán",
      "author": "ctdozlite",
      "version": "1.1.0",
      "description": "Đèn lồng đỏ, cành mai vàng, bao lì xì và cánh hoa rơi",
      "preview_colors": ["#241315", "#D92D20", "#F59E0B"],
      "palette": {
        "dark": {
          "bg_app": "#1F1214",
          "bg_sidebar": "#271619",
          "bg_chat_canvas": "#190E10",
          "bg_elevated": "#301B1E",
          "bg_hover": "#3D2226",
          "bg_selected": "#4D272C",
          "bg_input": "#28171A",
          "bg_input_track": "#3A2024",
          "border": "#4A2A2F",
          "text_primary": "#FAF4EE",
          "text_secondary": "#D2B8B2",
          "text_muted": "#9E807A",
          "primary": "#D92D20",
          "primary_hover": "#F04438",
          "accent_online": "#F59E0B",
          "warning": "#FBBF24",
          "reaction_star": "#FACC15",
          "link_text": "#FCD34D",
          "bubble_out_bg": "#4D1E21",
          "bubble_out_text": "#FFF7ED",
          "bubble_out_meta": "#E2B5AD",
          "bubble_in_bg": "#2B181B",
          "bubble_in_border": "#46282C",
          "bubble_in_text": "#FAF4EE",
          "bubble_in_meta": "#A88B85"
        },
        "light": {
          "bg_app": "#FFFBF5",
          "bg_sidebar": "#FCF4E8",
          "bg_chat_canvas": "#FBF1E3",
          "bg_elevated": "#FFFFFF",
          "bg_hover": "#F5E6D3",
          "bg_selected": "#FDE6E4",
          "bg_input": "#FFFFFF",
          "bg_input_track": "#EFE0CC",
          "border": "#E8D5BC",
          "text_primary": "#2B1416",
          "text_secondary": "#5E3A3C",
          "text_muted": "#876163",
          "primary": "#C81E1E",
          "primary_hover": "#E02424",
          "accent_online": "#D97706",
          "warning": "#B45309",
          "reaction_star": "#D97706",
          "link_text": "#B91C1C",
          "bubble_out_bg": "#FDE8E5",
          "bubble_out_text": "#331214",
          "bubble_out_meta": "#7A4548",
          "bubble_in_bg": "#FFFFFF",
          "bubble_in_border": "#EBDAC4",
          "bubble_in_text": "#2B1416",
          "bubble_in_meta": "#7B5B5D"
        }
      },
      "ambient": {
        "kind": "petals",
        "colors": ["#FACC15", "#F472B6"],
        "density": 24,
        "opacity": 0.26,
        "speed": 0.85
      },
      "decorations": [
        { "kind": "tet_lanterns", "anchor": "top", "opacity": 0.68, "scale": 1.0 },
        { "kind": "apricot_branch", "anchor": "bottom_left", "opacity": 0.52, "scale": 1.0 },
        { "kind": "red_envelope", "anchor": "bottom_right", "opacity": 0.55, "scale": 1.0 }
      ]
    }"##;

    let mid_autumn_json = r##"{
      "schema_version": 1,
      "id": "mid_autumn",
      "name": "Trung Thu",
      "author": "ctdozlite",
      "version": "1.0.0",
      "description": "Đêm trăng rằm xanh thẫm, đèn lồng thả trôi ấm áp",
      "preview_colors": ["#141628", "#F59E0B", "#FB7185"],
      "palette": {
        "dark": {
          "bg_app": "#121424",
          "bg_sidebar": "#171A2E",
          "bg_chat_canvas": "#0F1120",
          "bg_elevated": "#1E223A",
          "bg_hover": "#262B47",
          "bg_selected": "#31375A",
          "bg_input": "#181B30",
          "bg_input_track": "#252A46",
          "border": "#2E3454",
          "text_primary": "#F7F5EE",
          "text_secondary": "#C5C2D4",
          "text_muted": "#8C89A6",
          "primary": "#D97706",
          "primary_hover": "#F59E0B",
          "accent_online": "#FBBF24",
          "warning": "#FACC15",
          "reaction_star": "#FDE047",
          "link_text": "#FCD34D",
          "bubble_out_bg": "#2B2648",
          "bubble_out_text": "#FAF7F0",
          "bubble_out_meta": "#C4BCDF",
          "bubble_in_bg": "#1B1F36",
          "bubble_in_border": "#303657",
          "bubble_in_text": "#F7F5EE",
          "bubble_in_meta": "#9B98B5"
        },
        "light": {
          "bg_app": "#FCFBF7",
          "bg_sidebar": "#F6F2E9",
          "bg_chat_canvas": "#F5EFE4",
          "bg_elevated": "#FFFFFF",
          "bg_hover": "#ECE4D5",
          "bg_selected": "#FEF3C7",
          "bg_input": "#FFFFFF",
          "bg_input_track": "#E8DFCE",
          "border": "#DFD5C3",
          "text_primary": "#1E1B2E",
          "text_secondary": "#4B4663",
          "text_muted": "#77728F",
          "primary": "#B45309",
          "primary_hover": "#D97706",
          "accent_online": "#D97706",
          "warning": "#B45309",
          "reaction_star": "#D97706",
          "link_text": "#B45309",
          "bubble_out_bg": "#FEF3C7",
          "bubble_out_text": "#291D0B",
          "bubble_out_meta": "#785722",
          "bubble_in_bg": "#FFFFFF",
          "bubble_in_border": "#E3D8C5",
          "bubble_in_text": "#1E1B2E",
          "bubble_in_meta": "#6F6A85"
        }
      },
      "ambient": {
        "kind": "lanterns",
        "colors": ["#F59E0B", "#FB7185", "#FBBF24"],
        "density": 18,
        "opacity": 0.25,
        "speed": 0.75
      },
      "decorations": [
        { "kind": "full_moon", "anchor": "top_right", "opacity": 0.52, "scale": 1.0 }
      ]
    }"##;

    let mut out = vec![default_theme];
    for raw in [christmas_json, tet_json, mid_autumn_json] {
        if let Ok(mut m) = serde_json::from_str::<ThemePluginManifest>(raw) {
            m.ambient = m.ambient.sanitized();
            m.decorations = m.decorations.into_iter().map(DecorationSpec::sanitized).collect();
            out.push(m);
        }
    }
    out
}

/// Validate a parsed community manifest and collect non-fatal WCAG contrast warnings.
fn validate_community_manifest(
    mut m: ThemePluginManifest,
    source_label: &str,
) -> Result<(ThemePluginManifest, Vec<String>), String> {
    if m.schema_version != THEME_PLUGIN_SCHEMA_VERSION {
        return Err(format!(
            "{source_label}: schema_version {} không hỗ trợ (cần {THEME_PLUGIN_SCHEMA_VERSION})",
            m.schema_version
        ));
    }
    if !is_valid_plugin_id(&m.id) {
        return Err(format!(
            "{source_label}: id '{}' không hợp lệ (chỉ dùng a-z, 0-9, -, _ tối đa 48 ký tự)",
            m.id
        ));
    }
    if m.id == DEFAULT_THEME_ID {
        return Err(format!(
            "{source_label}: không được ghi đè id mặc định '{DEFAULT_THEME_ID}'"
        ));
    }
    if m.name.trim().is_empty() {
        return Err(format!("{source_label}: thiếu tên theme (name)"));
    }
    m.name = m.name.trim().chars().take(48).collect();
    m.author = m.author.trim().chars().take(48).collect();
    m.description = m.description.trim().chars().take(160).collect();
    m.ambient = m.ambient.sanitized();
    m.decorations = m
        .decorations
        .into_iter()
        .take(8)
        .map(DecorationSpec::sanitized)
        .collect();

    let mut warnings = Vec::new();
    for (mode_name, map) in [("dark", &m.palette.dark), ("light", &m.palette.light)] {
        if let (Some(fg_hex), Some(bg_hex)) = (map.get("text_primary"), map.get("bg_chat_canvas")) {
            if let (Some(fg), Some(bg)) = (parse_hex_rgb(fg_hex), parse_hex_rgb(bg_hex)) {
                let ratio = contrast_ratio_rgb(fg, bg);
                if ratio < 4.5 {
                    warnings.push(format!(
                        "Plugin '{}' ({mode_name}): độ tương phản text/nền {ratio:.2} < 4.5 (WCAG AA)",
                        m.id
                    ));
                }
            }
        }
    }
    Ok((m, warnings))
}

impl ThemeRegistry {
    /// Load built-in themes plus any valid community manifests under `themes_dir`.
    pub fn load(themes_dir: &Path) -> Self {
        Self::load_from_dirs(&[themes_dir])
    }

    /// Load built-in themes plus community manifests from multiple directories in priority order.
    pub fn load_from_dirs(dirs: &[&Path]) -> Self {
        let mut reg = Self::default();
        for manifest in builtin_manifests() {
            reg.plugins.push(ThemePluginEntry {
                manifest,
                builtin: true,
                source_path: None,
            });
        }

        let mut candidates: Vec<PathBuf> = Vec::new();
        for themes_dir in dirs {
            let Ok(entries) = std::fs::read_dir(themes_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if let Ok(meta) = std::fs::symlink_metadata(&path) {
                    if meta.file_type().is_symlink() {
                        reg.warnings.push(format!(
                            "Bỏ qua symlink trong {}: {}",
                            themes_dir.display(),
                            path.display()
                        ));
                        continue;
                    }
                    if meta.is_dir() {
                        let manifest_path = path.join("theme.json");
                        if manifest_path.is_file() {
                            candidates.push(manifest_path);
                        }
                    } else if meta.is_file()
                        && path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                    {
                        candidates.push(path);
                    }
                }
            }
        }
        candidates.sort();

        let mut loaded_community = 0usize;
        for path in candidates {
            if loaded_community >= MAX_COMMUNITY_PLUGINS {
                reg.warnings.push(format!(
                    "Đã đạt giới hạn {MAX_COMMUNITY_PLUGINS} theme plugin cộng đồng."
                ));
                break;
            }
            let label = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("theme.json")
                .to_string();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                reg.warnings
                    .push(format!("Bỏ qua symlink manifest: {label}"));
                continue;
            }
            if meta.len() > MAX_PLUGIN_MANIFEST_BYTES {
                reg.warnings.push(format!(
                    "Bỏ qua {label}: vượt quá giới hạn {} KB",
                    MAX_PLUGIN_MANIFEST_BYTES / 1024
                ));
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else {
                reg.warnings.push(format!("Không đọc được {label}"));
                continue;
            };
            let parsed = match serde_json::from_str::<ThemePluginManifest>(&raw) {
                Ok(m) => m,
                Err(e) => {
                    reg.warnings.push(format!("Lỗi JSON trong {label}: {e}"));
                    continue;
                }
            };
            match validate_community_manifest(parsed, &label) {
                Ok((manifest, warns)) => {
                    reg.warnings.extend(warns);
                    let src = path.display().to_string();
                    if let Some(existing) =
                        reg.plugins.iter_mut().find(|p| p.manifest.id == manifest.id)
                    {
                        if existing.builtin {
                            existing.manifest = manifest;
                            existing.source_path = Some(src);
                        } else {
                            reg.warnings.push(format!(
                                "Trùng id '{}' ở {label} — giữ bản đầu tiên",
                                manifest.id
                            ));
                        }
                    } else {
                        reg.plugins.push(ThemePluginEntry {
                            manifest,
                            builtin: false,
                            source_path: Some(src),
                        });
                        loaded_community += 1;
                    }
                }
                Err(reason) => reg.warnings.push(reason),
            }
        }
        reg
    }

    /// Find a registered theme plugin by ID, falling back to `default`.
    pub fn find_or_default(&self, id: &str) -> Option<&ThemePluginEntry> {
        self.plugins
            .iter()
            .find(|p| p.manifest.id == id)
            .or_else(|| self.plugins.iter().find(|p| p.manifest.id == DEFAULT_THEME_ID))
    }

    /// Export a ready-to-edit community plugin template under `themes_dir/<id>/theme.json`.
    pub fn export_template(
        themes_dir: &Path,
        base: &ThemePluginManifest,
        new_id: &str,
        new_name: &str,
    ) -> std::io::Result<PathBuf> {
        let safe_id = if is_valid_plugin_id(new_id) && new_id != DEFAULT_THEME_ID {
            new_id.to_string()
        } else {
            "custom-theme".to_string()
        };
        let mut tpl = base.clone();
        tpl.schema_version = THEME_PLUGIN_SCHEMA_VERSION;
        tpl.id = safe_id.clone();
        tpl.name = new_name.to_string();
        tpl.author = "Community".to_string();
        let dir = themes_dir.join(&safe_id);
        std::fs::create_dir_all(&dir)?;
        let out_path = dir.join("theme.json");
        let text = serde_json::to_string_pretty(&tpl).unwrap_or_default();
        std::fs::write(&out_path, text)?;
        Ok(out_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_seasonal_themes_meet_wcag_aa_and_declare_decorations() {
        let builtins = builtin_manifests();
        let xmas = builtins.iter().find(|m| m.id == "christmas").expect("christmas");
        assert!(xmas.decorations.iter().any(|d| d.kind == DecorationKind::Snowman));
        assert!(xmas.decorations.iter().any(|d| d.kind == DecorationKind::SantaSleigh));
        assert!(xmas.decorations.iter().any(|d| d.kind == DecorationKind::PineTree));
        assert!(xmas.decorations.iter().any(|d| d.kind == DecorationKind::GarlandLights));

        let tet = builtins.iter().find(|m| m.id == "tet").expect("tet");
        assert!(tet.decorations.iter().any(|d| d.kind == DecorationKind::TetLanterns));
        assert!(tet.decorations.iter().any(|d| d.kind == DecorationKind::ApricotBranch));

        assert!(builtins.iter().any(|m| m.id == "mid_autumn"));

        for m in builtins.iter().filter(|m| m.id != "default") {
            for (mode, map) in [("dark", &m.palette.dark), ("light", &m.palette.light)] {
                let fg = parse_hex_rgb(map.get("text_primary").expect("text_primary")).expect("fg");
                let bg =
                    parse_hex_rgb(map.get("bg_chat_canvas").expect("bg_chat_canvas")).expect("bg");
                let ratio = contrast_ratio_rgb(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "theme {} ({mode}) contrast {ratio:.2} < 4.5",
                    m.id
                );
            }
        }
    }

    #[test]
    fn plugin_loader_discovers_modular_plugins_and_blocks_unsafe_entries() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let themes_dir = tmp.path().join("themes");
        let plugins_dir = tmp.path().join("plugins");
        let mod_ok = plugins_dir.join("quick-notes");
        let mod_bad = plugins_dir.join("evil-mod");
        std::fs::create_dir_all(&mod_ok).expect("mkdir ok");
        std::fs::create_dir_all(&mod_bad).expect("mkdir bad");

        std::fs::write(
            mod_ok.join("plugin.json"),
            r#"{
                "schema_version": 1,
                "id": "quick-notes",
                "name": "Ghi chú nhanh",
                "author": "Community",
                "kind": "quick_reply",
                "capabilities": ["quick_replies"],
                "entry": "replies.json"
            }"#,
        )
        .expect("write ok plugin");

        std::fs::write(
            mod_bad.join("plugin.json"),
            r#"{
                "schema_version": 1,
                "id": "evil-mod",
                "name": "Evil",
                "kind": "slash_command",
                "entry": "../../session.json"
            }"#,
        )
        .expect("write bad plugin");

        let reg = ThemeRegistry::load(&themes_dir);
        let loader = PluginLoader::discover(&plugins_dir, &reg);
        assert!(loader.modules.iter().any(|m| m.manifest.id == "quick-notes"));
        assert!(!loader.modules.iter().any(|m| m.manifest.id == "evil-mod"));
        assert!(loader.warnings.iter().any(|w| w.contains("không an toàn")));
    }
}
