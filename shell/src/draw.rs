//! A small software canvas for wl_shm buffers: anti-aliased shapes from
//! distance functions, and text through ab_glyph.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use std::process::Command;

#[derive(Clone, Copy, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub fn alpha(self, a: f32) -> Color {
        Color(self.0, self.1, self.2, (a.clamp(0.0, 1.0) * 255.0) as u8)
    }
}

/// The one appearance, taken from the bundled wallpaper.
pub const BG: Color = Color(0x0c, 0x1d, 0x23, 255);
pub const TEXT: Color = Color(0xe3, 0xec, 0xea, 255);
pub const MUTED: Color = Color(0x93, 0xad, 0xad, 255);
pub const ACCENT: Color = Color(0x8f, 0xc2, 0xc4, 255);
/// faint tint for hover and cards
pub const SURFACE: Color = Color(0xe3, 0xec, 0xea, 20);
/// hairline around glass
pub const EDGE: Color = Color(0xe3, 0xec, 0xea, 30);

#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn grow(&self, by: f32) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
}

/// Signed distance to a rounded rectangle; radii are top left, top right,
/// bottom right, bottom left.
pub fn sdf(r: Rect, radii: [f32; 4], x: f32, y: f32) -> f32 {
    let (cx, cy) = r.centre();
    let (px, py) = (x - cx, y - cy);
    let i = match (px > 0.0, py > 0.0) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    };
    let rad = radii[i].min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (qx, qy) = (px.abs() - r.w / 2.0 + rad, py.abs() - r.h / 2.0 + rad);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
}

pub struct Fonts {
    regular: Option<FontVec>,
    bold: Option<FontVec>,
    pub family: String,
}

fn find_font(family: &str, style: &str) -> Option<FontVec> {
    let family = if family.is_empty() { "Inter,Adwaita Sans,sans-serif" } else { family };
    let out = Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}", &format!("{family}:{style}")])
        .output()
        .ok()?;
    let out = String::from_utf8(out.stdout).ok()?;
    let mut lines = out.lines();
    let data = std::fs::read(lines.next()?).ok()?;
    // the upper bits name a variable font instance
    let index = lines.next().and_then(|i| i.parse::<u32>().ok()).unwrap_or(0) & 0xffff;
    FontVec::try_from_vec_and_index(data, index).ok()
}

impl Fonts {
    pub fn new(family: &str) -> Fonts {
        let regular = find_font(family, "medium");
        if regular.is_none() {
            eprintln!("sh-ell: no usable font; is fontconfig installed?");
        }
        Fonts { regular, bold: find_font(family, "semibold"), family: family.into() }
    }

    fn get(&self, bold: bool) -> Option<&FontVec> {
        if bold { self.bold.as_ref().or(self.regular.as_ref()) } else { self.regular.as_ref() }
    }

    fn scale(font: &FontVec, px: f32) -> PxScale {
        PxScale::from(px * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
    }

    pub fn width(&self, s: &str, px: f32, bold: bool) -> f32 {
        let Some(font) = self.get(bold) else { return 0.0 };
        let f = font.as_scaled(Self::scale(font, px));
        s.chars().map(|c| f.h_advance(f.glyph_id(c))).sum()
    }

    /// `s`, shortened with an ellipsis to fit in `max`.
    pub fn fit(&self, s: &str, px: f32, bold: bool, max: f32) -> String {
        if self.width(s, px, bold) <= max {
            return s.into();
        }
        let mut out = String::new();
        let mut used = self.width("…", px, bold);
        for c in s.chars() {
            used += self.width(c.encode_utf8(&mut [0; 4]), px, bold);
            if used > max {
                break;
            }
            out.push(c);
        }
        out.push('…');
        out
    }
}

pub struct Canvas<'a> {
    pub data: &'a mut [u8],
    pub width: i32,
    pub height: i32,
    pub scale: f32,
    pub fonts: &'a Fonts,
    /// added to every position, for slide animations
    pub offset: (f32, f32),
}

impl Canvas<'_> {
    fn blend(&mut self, x: i32, y: i32, c: Color, cover: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let a = cover.clamp(0.0, 1.0) * c.3 as f32 / 255.0;
        if a <= 0.0 {
            return;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let src = [c.2 as f32 * a, c.1 as f32 * a, c.0 as f32 * a, 255.0 * a];
        for (d, s) in self.data[i..i + 4].iter_mut().zip(src) {
            *d = (s + *d as f32 * (1.0 - a)).round() as u8;
        }
    }

    /// Paints where `cover` of the distance (in buffer pixels) is above zero,
    /// looking only inside `bounds`.
    pub fn paint(&mut self, bounds: Rect, c: Color, cover: impl Fn(f32, f32) -> f32) {
        let s = self.scale;
        let (ox, oy) = self.offset;
        let x0 = (((bounds.x + ox) * s).floor() as i32).max(0);
        let y0 = (((bounds.y + oy) * s).floor() as i32).max(0);
        let x1 = (((bounds.x + bounds.w + ox) * s).ceil() as i32).min(self.width);
        let y1 = (((bounds.y + bounds.h + oy) * s).ceil() as i32).min(self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                let lx = (x as f32 + 0.5) / s - ox;
                let ly = (y as f32 + 0.5) / s - oy;
                let v = cover(lx, ly);
                if v > 0.0 {
                    self.blend(x, y, c, v);
                }
            }
        }
    }

    pub fn fill(&mut self, r: Rect, radius: f32, c: Color) {
        let s = self.scale;
        self.paint(r, c, |x, y| 0.5 - sdf(r, [radius; 4], x, y) * s);
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Color) {
        let s = self.scale;
        let bounds = Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
            .grow(width);
        self.paint(bounds, c, |x, y| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).max(0.0001);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / len).clamp(0.0, 1.0);
            0.5 - ((x - a.0 - t * dx).hypot(y - a.1 - t * dy) - width / 2.0) * s
        });
    }

    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.fill(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, c);
    }

    pub fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, c: Color) {
        let s = self.scale;
        let bounds = Rect::new(x, y, 0.0, 0.0).grow(r + width);
        self.paint(bounds, c, |px, py| {
            0.5 - (((px - x).hypot(py - y) - r).abs() - width / 2.0) * s
        });
    }

    /// Draws one line of text centred on (cx, cy). With `turned` it reads from
    /// top to bottom.
    pub fn text(&mut self, s: &str, px: f32, bold: bool, cx: f32, cy: f32, c: Color, turned: bool) {
        let fonts = self.fonts;
        let Some(font) = fonts.get(bold) else { return };
        let k = self.scale;
        let scale = Fonts::scale(font, px * k);
        let f = font.as_scaled(scale);
        let total: f32 = s.chars().map(|ch| f.h_advance(f.glyph_id(ch))).sum();
        let (ox, oy) = self.offset;
        let (cx, cy) = ((cx + ox) * k, (cy + oy) * k);
        let mid = (f.ascent() + f.descent()) / 2.0;
        let mut pen = -total / 2.0;
        for ch in s.chars() {
            let mut glyph = f.scaled_glyph(ch);
            glyph.position = point(pen, mid);
            pen += f.h_advance(glyph.id);
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let b = outline.px_bounds();
            outline.draw(|gx, gy, cover| {
                let u = b.min.x + gx as f32;
                let v = b.min.y + gy as f32;
                let (x, y) = if turned { (cx - v, cy + u) } else { (cx + u, cy + v) };
                self.blend(x.round() as i32, y.round() as i32, c, cover);
            });
        }
    }

    /// Text starting at `x`.
    pub fn text_left(&mut self, s: &str, px: f32, bold: bool, x: f32, cy: f32, c: Color) {
        let w = self.fonts.width(s, px, bold);
        self.text(s, px, bold, x + w / 2.0, cy, c, false);
    }
}
