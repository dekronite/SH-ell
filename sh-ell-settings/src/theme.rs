use crate::wallpaper_cfg::WallpaperTheme;
use egui::Color32;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

include!(concat!(env!("OUT_DIR"), "/bundled_themes.rs"));

#[derive(Clone, Debug)]
pub struct ThemePreset {
    pub name: String,
    pub quickshell_idx: Option<usize>,
    pub palette: ThemePalette,
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub base: Color32,
    pub mantle: Color32,
    pub crust: Color32,
    pub text: Color32,
    pub subtext0: Color32,
    pub surface0: Color32,
    pub surface1: Color32,
    pub surface2: Color32,
    pub blue: Color32,
    pub peach: Color32,
    pub green: Color32,
    pub red: Color32,
    pub mauve: Color32,
    pub yellow: Color32,
}

#[derive(Deserialize)]
struct RawThemeFile {
    name: String,
    colors: Option<RawColors>,
}

#[derive(Deserialize)]
struct RawColors {
    base: String,
    mantle: String,
    crust: Option<String>,
    text: String,
    subtext0: String,
    surface0: String,
    surface1: String,
    surface2: String,
    blue: Option<String>,
    peach: Option<String>,
    green: Option<String>,
    red: Option<String>,
    mauve: String,
    yellow: Option<String>,
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn parse_hex(s: &str, fb: Color32) -> Color32 {
    let h = s.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fb
}

impl ThemePalette {
    pub fn from_qs(bg: &str, surf: &str, txt: &str, acc: &str, acc2: &str, mut_c: &str) -> Self {
        let d = Self::mocha();
        let base = parse_hex(bg, d.base);
        let surface0 = parse_hex(surf, d.surface0);
        Self {
            base,
            mantle: base,
            crust: base,
            text: parse_hex(txt, d.text),
            subtext0: parse_hex(mut_c, d.subtext0),
            surface0,
            surface1: surface0,
            surface2: parse_hex(mut_c, d.surface2),
            blue: parse_hex(acc, d.blue),
            peach: parse_hex(acc2, d.peach),
            green: d.green,
            red: d.red,
            mauve: parse_hex(acc, d.mauve),
            yellow: d.yellow,
        }
    }

    pub fn apply_to_wallpaper_switcher(&self, dst: &mut WallpaperTheme) {
        dst.base = to_hex(self.base);
        dst.surface0 = to_hex(self.surface0);
        dst.surface1 = to_hex(self.surface1);
        dst.surface2 = to_hex(self.surface2);
        dst.text = to_hex(self.text);
        dst.subtext = to_hex(self.subtext0);
        dst.accent = to_hex(self.mauve);
        dst.crust = to_hex(self.crust);
    }

    pub fn mocha() -> Self {
        Self {
            base: Color32::from_rgb(30, 30, 46),
            mantle: Color32::from_rgb(24, 24, 37),
            crust: Color32::from_rgb(17, 17, 27),
            text: Color32::from_rgb(205, 214, 244),
            subtext0: Color32::from_rgb(166, 173, 200),
            surface0: Color32::from_rgb(49, 50, 68),
            surface1: Color32::from_rgb(69, 71, 90),
            surface2: Color32::from_rgb(88, 91, 112),
            blue: Color32::from_rgb(137, 180, 250),
            peach: Color32::from_rgb(250, 179, 135),
            green: Color32::from_rgb(166, 227, 161),
            red: Color32::from_rgb(243, 139, 168),
            mauve: Color32::from_rgb(203, 166, 247),
            yellow: Color32::from_rgb(249, 226, 175),
        }
    }

    pub fn latte() -> Self {
        Self {
            base: Color32::from_rgb(239, 241, 245),
            mantle: Color32::from_rgb(230, 233, 239),
            crust: Color32::from_rgb(220, 224, 232),
            text: Color32::from_rgb(76, 79, 105),
            subtext0: Color32::from_rgb(108, 111, 133),
            surface0: Color32::from_rgb(204, 208, 218),
            surface1: Color32::from_rgb(188, 192, 204),
            surface2: Color32::from_rgb(172, 176, 190),
            blue: Color32::from_rgb(30, 102, 245),
            peach: Color32::from_rgb(254, 100, 11),
            green: Color32::from_rgb(64, 160, 43),
            red: Color32::from_rgb(210, 15, 57),
            mauve: Color32::from_rgb(136, 57, 239),
            yellow: Color32::from_rgb(223, 142, 29),
        }
    }
}

fn parse_theme_json(raw: &str, d: ThemePalette) -> Option<ThemePreset> {
    let tf: RawThemeFile = serde_json::from_str(raw).ok()?;
    let c = tf.colors?;
    Some(ThemePreset {
        name: tf.name,
        quickshell_idx: None,
        palette: ThemePalette {
            base: parse_hex(&c.base, d.base),
            mantle: parse_hex(&c.mantle, d.mantle),
            crust: c.crust.as_deref().map(|s| parse_hex(s, d.crust)).unwrap_or(d.crust),
            text: parse_hex(&c.text, d.text),
            subtext0: parse_hex(&c.subtext0, d.subtext0),
            surface0: parse_hex(&c.surface0, d.surface0),
            surface1: parse_hex(&c.surface1, d.surface1),
            surface2: parse_hex(&c.surface2, d.surface2),
            blue: c.blue.as_deref().map(|s| parse_hex(s, d.blue)).unwrap_or(d.blue),
            peach: c.peach.as_deref().map(|s| parse_hex(s, d.peach)).unwrap_or(d.peach),
            green: c.green.as_deref().map(|s| parse_hex(s, d.green)).unwrap_or(d.green),
            red: c.red.as_deref().map(|s| parse_hex(s, d.red)).unwrap_or(d.red),
            mauve: parse_hex(&c.mauve, d.mauve),
            yellow: c.yellow.as_deref().map(|s| parse_hex(s, d.yellow)).unwrap_or(d.yellow),
        },
    })
}

pub fn load_theme_presets() -> Vec<ThemePreset> {
    let mut out = vec![
        ThemePreset {
            name: "Mojave Night".into(),
            quickshell_idx: Some(0),
            palette: ThemePalette::from_qs("#0D0B14", "#242233", "#E8E4F0", "#A67BE0", "#D4685C", "#6B6A80"),
        },
        ThemePreset {
            name: "Tokyo Ghoul".into(),
            quickshell_idx: Some(1),
            palette: ThemePalette::from_qs("#F4F4F6", "#E2E2E8", "#111118", "#C0172B", "#424153", "#8A8A94"),
        },
        ThemePreset {
            name: "Dracula".into(),
            quickshell_idx: Some(2),
            palette: ThemePalette::from_qs("#282A36", "#44475A", "#F8F8F2", "#BD93F9", "#FF79C6", "#6272A4"),
        },
        ThemePreset {
            name: "Frostwood".into(),
            quickshell_idx: Some(3),
            palette: ThemePalette::from_qs("#0B1018", "#141B26", "#E6EEF7", "#6FA8DC", "#B08A4F", "#3A4658"),
        },
        ThemePreset {
            name: "Catppuccin Mocha".into(),
            quickshell_idx: Some(4),
            palette: ThemePalette::from_qs("#1E1E2E", "#313244", "#CDD6F4", "#89B4FA", "#CBA6F7", "#6C7086"),
        },
    ];

    let d = ThemePalette::mocha();
    let mut extra = Vec::new();

    for raw in BUNDLED_THEMES {
        if let Some(p) = parse_theme_json(raw, d) {
            if !out.iter().any(|x| x.name.eq_ignore_ascii_case(&p.name))
                && !extra.iter().any(|x: &ThemePreset| x.name.eq_ignore_ascii_case(&p.name))
            {
                extra.push(p);
            }
        }
    }

    if let Some(user_dir) = dirs::config_dir().map(|c| c.join("sh-ell/themes")) {
        if let Ok(rd) = fs::read_dir(user_dir) {
            for e in rd.flatten() {
                if e.path().extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(raw) = fs::read_to_string(e.path()) {
                        if let Some(p) = parse_theme_json(&raw, d) {
                            if !out.iter().any(|x| x.name.eq_ignore_ascii_case(&p.name))
                                && !extra.iter().any(|x| x.name.eq_ignore_ascii_case(&p.name))
                            {
                                extra.push(p);
                            }
                        }
                    }
                }
            }
        }
    }

    extra.sort_by(|a, b| a.name.cmp(&b.name));
    out.extend(extra);
    out
}

pub fn resolve_palette(presets: &[ThemePreset], active: &str, mode: &str) -> ThemePalette {
    presets
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(active))
        .map(|p| p.palette)
        .unwrap_or_else(|| if mode == "light" { ThemePalette::latte() } else { ThemePalette::mocha() })
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

pub fn lighten(c: Color32, amount: f32) -> Color32 {
    lerp_color(c, Color32::WHITE, amount)
}

#[allow(dead_code)]
fn _unused_path_anchor(_: PathBuf) {}
