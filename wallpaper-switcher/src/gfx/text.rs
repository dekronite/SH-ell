//! Text via ab_glyph and a handful of procedurally drawn icons, so no Nerd Font
//! or font stack is required.

use super::paint::{Color, Painter, Tex, upload};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Grid,
    Star,
    StarOutline,
    History,
    Play,
    Pause,
    Search,
    Arrow,
    Cross,
    Monitor,
}

fn find_font(wanted: Option<&str>) -> Option<Vec<u8>> {
    let wanted = wanted.map(str::trim).filter(|w| !w.is_empty());
    if let Some(p) = wanted.filter(|w| w.contains('/'))
        && let Ok(b) = std::fs::read(crate::config::expand(p))
    {
        return Some(b);
    }
    let family = wanted.filter(|w| !w.contains('/')).unwrap_or("Adwaita Mono");
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", &format!("{family},monospace:bold")])
        .output()
        .ok();
    let matched = out.and_then(|o| std::fs::read(String::from_utf8(o.stdout).ok()?.trim()).ok());
    matched.or_else(|| {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
            "/run/current-system/sw/share/X11/fonts/DejaVuSansMono-Bold.ttf",
            "/run/current-system/sw/share/fonts/truetype/DejaVuSansMono-Bold.ttf",
        ]
        .into_iter()
        .find_map(|p| std::fs::read(p).ok())
    })
}

fn seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - a.0 - t * dx).hypot(py - a.1 - t * dy)
}

fn in_polygon(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Is (x, y), in a unit square, part of the icon?
fn icon_at(icon: Icon, x: f32, y: f32) -> bool {
    let line = |a, b, w: f32| seg(x, y, a, b) < w;
    let star: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            let r = if i % 2 == 0 { 0.52 } else { 0.22 };
            (0.5 + r * a.cos(), 0.54 + r * a.sin())
        })
        .collect();
    match icon {
        Icon::Grid => {
            let cell = |v: f32| (0.08..0.45).contains(&v) || (0.55..0.92).contains(&v);
            cell(x) && cell(y)
        }
        Icon::Star => in_polygon(x, y, &star),
        Icon::StarOutline => (0..10).any(|i| line(star[i], star[(i + 1) % 10], 0.05)),
        Icon::History => {
            let (dx, dy) = (x - 0.54, y - 0.5);
            let a = dy.atan2(dx).rem_euclid(TAU);
            let ring = (dx.hypot(dy) - 0.36).abs() < 0.065 && !(2.9..3.7).contains(&a);
            ring || in_polygon(x, y, &[(0.02, 0.46), (0.36, 0.46), (0.19, 0.68)])
        }
        Icon::Play => in_polygon(x, y, &[(0.2, 0.08), (0.9, 0.5), (0.2, 0.92)]),
        Icon::Pause => {
            (0.2..0.4).contains(&x) && (0.1..0.9).contains(&y)
                || (0.6..0.8).contains(&x) && (0.1..0.9).contains(&y)
        }
        Icon::Search => {
            ((x - 0.4).hypot(y - 0.4) - 0.27).abs() < 0.075 || line((0.6, 0.6), (0.9, 0.9), 0.08)
        }
        Icon::Arrow => {
            line((0.1, 0.5), (0.88, 0.5), 0.06)
                || line((0.6, 0.22), (0.88, 0.5), 0.06)
                || line((0.6, 0.78), (0.88, 0.5), 0.06)
        }
        Icon::Cross => {
            line((0.18, 0.18), (0.82, 0.82), 0.06) || line((0.18, 0.82), (0.82, 0.18), 0.06)
        }
        Icon::Monitor => {
            line((0.08, 0.18), (0.92, 0.18), 0.07)
                || line((0.08, 0.68), (0.92, 0.68), 0.07)
                || line((0.08, 0.18), (0.08, 0.68), 0.07)
                || line((0.92, 0.18), (0.92, 0.68), 0.07)
                || line((0.5, 0.68), (0.5, 0.9), 0.06)
                || line((0.3, 0.9), (0.7, 0.9), 0.06)
        }
    }
}

pub fn icon_mask(icon: Icon, size: u32) -> Vec<u8> {
    const N: u32 = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0;
            for s in 0..N * N {
                let x = (px as f32 + ((s % N) as f32 + 0.5) / N as f32) / size as f32;
                let y = (py as f32 + ((s / N) as f32 + 0.5) / N as f32) / size as f32;
                hits += icon_at(icon, x, y) as u32;
            }
            out.extend([255, 255, 255, (hits * 255 / (N * N)) as u8]);
        }
    }
    out
}

/// ab_glyph reads outlines on demand, so even a large Nerd Font costs little
/// more than its file.
pub struct Text {
    font: Option<FontVec>,
    strings: HashMap<(String, u32), (Tex, f32)>,
    icons: HashMap<(Icon, u32), Tex>,
    /// Buffer pixels per logical pixel.
    pub scale: f32,
}

/// `px` is the em size; ab_glyph scales by line height instead.
fn em(font: &FontVec, px: f32) -> PxScale {
    PxScale::from(px * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
}

fn advance(font: &FontVec, s: &str, scale: PxScale) -> f32 {
    let f = font.as_scaled(scale);
    s.chars().map(|c| f.h_advance(f.glyph_id(c))).sum()
}

impl Text {
    pub fn new(wanted: Option<&str>) -> Self {
        let font = find_font(wanted).and_then(|b| FontVec::try_from_vec_and_index(b, 0).ok());
        if font.is_none() {
            eprintln!("wallpaper-switcher: no usable font; set ui.font to a .ttf path");
        }
        Self { font, strings: HashMap::new(), icons: HashMap::new(), scale: 1.0 }
    }

    pub fn width(&self, s: &str, px: f32) -> f32 {
        self.font.as_ref().map_or(0.0, |f| advance(f, s, em(f, px * self.scale)) / self.scale)
    }

    /// Draws `s` with its vertical centre at `cy`.
    pub fn draw(&mut self, p: &Painter, s: &str, px: f32, x: f32, cy: f32, color: Color) {
        if s.is_empty() {
            return;
        }
        let Some(font) = &self.font else { return };
        let size = px * self.scale;
        let key = (s.to_owned(), size.round() as u32);
        if !self.strings.contains_key(&key) {
            let scale = em(font, size);
            let f = font.as_scaled(scale);
            let h = (f.ascent() - f.descent()).ceil() as usize + 2;
            let w = (advance(font, s, scale).ceil() as usize + 4).min(2048);
            let mut buf = vec![0u8; w * h * 4];
            let mut pen = 1.0;
            for c in s.chars() {
                let mut glyph = f.scaled_glyph(c);
                glyph.position = point(pen, f.ascent());
                pen += f.h_advance(glyph.id);
                let Some(outline) = font.outline_glyph(glyph) else { continue };
                let bounds = outline.px_bounds();
                outline.draw(|gx, gy, coverage| {
                    let x = bounds.min.x as i32 + gx as i32;
                    let y = bounds.min.y as i32 + gy as i32;
                    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                        let at = (y as usize * w + x as usize) * 4;
                        let a = (coverage.clamp(0.0, 1.0) * 255.0) as u8;
                        let merged = a.max(buf[at + 3]);
                        buf[at..at + 4].copy_from_slice(&[255, 255, 255, merged]);
                    }
                });
            }
            // Search queries make unbounded strings, so bound the cache.
            if self.strings.len() > 96 {
                for (_, (t, _)) in self.strings.drain() {
                    p.delete(t);
                }
            }
            self.strings.insert(key.clone(), (upload(&p.gl, w as u32, h as u32, &buf), h as f32));
        }
        let (tex, h) = self.strings[&key];
        p.mask(tex, x, cy - h / self.scale / 2.0, color);
    }

    pub fn icon(&mut self, p: &Painter, icon: Icon, size: f32, cx: f32, cy: f32, color: Color) {
        // Quantised so animated sizes do not make a texture per frame.
        let n = ((size * self.scale / 2.0).round() * 2.0).max(2.0) as u32;
        let tex = *self
            .icons
            .entry((icon, n))
            .or_insert_with(|| upload(&p.gl, n, n, &icon_mask(icon, n)));
        p.mask_sized(tex, cx - size / 2.0, cy - size / 2.0, size, color);
    }
}
