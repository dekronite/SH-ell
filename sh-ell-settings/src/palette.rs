use egui::Color32;

/// The default appearance; mirrors quickshell/Config.qml.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub base: Color32,
    pub mantle: Color32,
    pub text: Color32,
    pub subtext0: Color32,
    pub surface0: Color32,
    pub surface1: Color32,
    pub surface2: Color32,
    pub mauve: Color32,
}

impl Palette {
    pub const DEFAULT: Self = Self {
        base: Color32::from_rgb(0x0c, 0x1d, 0x23),
        mantle: Color32::from_rgb(0x09, 0x17, 0x1d),
        text: Color32::from_rgb(0xe3, 0xec, 0xea),
        subtext0: Color32::from_rgb(0x93, 0xad, 0xad),
        surface0: Color32::from_rgb(0x15, 0x2d, 0x35),
        surface1: Color32::from_rgb(0x20, 0x43, 0x51),
        surface2: Color32::from_rgb(0x36, 0x65, 0x72),
        mauve: Color32::from_rgb(0x8f, 0xc2, 0xc4),
    };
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
