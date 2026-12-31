//! Line icons, drawn rather than taken from an icon font.

use crate::draw::{Canvas, Color, Rect};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Launcher,
    Settings,
    Skyline,
    Play,
    Pause,
    Left,
    Right,
    Sun,
    Partly,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
    Wind,
    Drop,
    Thermo,
}

impl Icon {
    /// The icon for a WMO weather code, with its name.
    pub fn weather(code: u64) -> (Icon, &'static str) {
        match code {
            0 => (Icon::Sun, "Clear"),
            1 | 2 => (Icon::Partly, "Partly cloudy"),
            45 | 48 => (Icon::Fog, "Fog"),
            51..=67 | 80..=82 => (Icon::Rain, "Rain"),
            71..=77 | 85 | 86 => (Icon::Snow, "Snow"),
            95.. => (Icon::Storm, "Thunderstorm"),
            _ => (Icon::Cloud, "Cloudy"),
        }
    }

    pub fn draw(self, c: &mut Canvas, cx: f32, cy: f32, s: f32, ink: Color) {
        let w = (s * 0.09).max(1.3);
        let p = |x: f32, y: f32| (cx + x * s, cy + y * s);
        let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32)| {
            c.line(p(a.0, a.1), p(b.0, b.1), w, ink)
        };
        let sun = |c: &mut Canvas, x: f32, y: f32, r: f32| {
            c.dot(cx + x * s, cy + y * s, r * s, ink);
            for i in 0..8 {
                let a = i as f32 * PI / 4.0;
                let (dx, dy) = (a.cos() * r, a.sin() * r);
                line(c, (x + dx * 1.5, y + dy * 1.5), (x + dx * 1.9, y + dy * 1.9));
            }
        };
        let cloud = |c: &mut Canvas, x: f32, y: f32, k: f32| {
            let (x, y) = (cx + x * s, cy + y * s);
            let k = k * s;
            // one shape, so that a translucent ink does not show the overlaps
            let base = Rect::new(x - 0.36 * k, y - 0.08 * k, 0.72 * k, 0.32 * k);
            let scale = c.scale;
            c.paint(base.grow(0.25 * k), ink, |px, py| {
                let body = crate::draw::sdf(base, [0.16 * k; 4], px, py);
                let top = (px - x + 0.02 * k).hypot(py - y + 0.02 * k) - 0.22 * k;
                0.5 - body.min(top) * scale
            });
        };
        match self {
            Icon::Launcher => {
                for (x, y) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                    let (x, y) = p(x, y);
                    c.fill(Rect::new(x - 0.13 * s, y - 0.13 * s, 0.26 * s, 0.26 * s), 0.07 * s, ink);
                }
            }
            Icon::Settings => {
                for (y, knob) in [(-0.2, 0.14), (0.2, -0.14)] {
                    line(c, (-0.34, y), (0.34, y));
                    let (x, y) = p(knob, y);
                    c.dot(x, y, 0.12 * s, ink);
                }
            }
            Icon::Skyline => {
                let (x, y) = p(-0.33, -0.3);
                c.fill(Rect::new(x, y, 0.66 * s, w), w / 2.0, ink);
                for (a, b) in [((-0.33, -0.3), (-0.33, 0.32)), ((0.33, -0.3), (0.33, 0.32))] {
                    line(c, a, b);
                }
                line(c, (-0.33, 0.32), (0.33, 0.32));
                line(c, (-0.33, -0.08), (0.33, -0.08));
            }
            Icon::Play => {
                line(c, (-0.16, -0.26), (0.24, 0.0));
                line(c, (0.24, 0.0), (-0.16, 0.26));
                line(c, (-0.16, 0.26), (-0.16, -0.26));
            }
            Icon::Pause => {
                line(c, (-0.13, -0.24), (-0.13, 0.24));
                line(c, (0.13, -0.24), (0.13, 0.24));
            }
            Icon::Left => {
                line(c, (0.1, -0.2), (-0.1, 0.0));
                line(c, (-0.1, 0.0), (0.1, 0.2));
            }
            Icon::Right => {
                line(c, (-0.1, -0.2), (0.1, 0.0));
                line(c, (0.1, 0.0), (-0.1, 0.2));
            }
            Icon::Sun => sun(c, 0.0, 0.0, 0.2),
            Icon::Partly => {
                sun(c, 0.14, -0.14, 0.13);
                cloud(c, -0.06, 0.1, 0.85);
            }
            Icon::Cloud => cloud(c, 0.0, 0.0, 1.0),
            Icon::Fog => {
                for y in [-0.18, 0.0, 0.18] {
                    line(c, (-0.3, y), (0.3, y));
                }
            }
            Icon::Wind => {
                for (y, end) in [(-0.18, 0.16), (0.0, 0.32), (0.18, 0.08)] {
                    line(c, (-0.3, y), (end, y));
                }
            }
            Icon::Rain | Icon::Snow | Icon::Storm => {
                cloud(c, 0.0, -0.14, 0.9);
                for x in [-0.17, 0.0, 0.17] {
                    match self {
                        Icon::Rain => line(c, (x, 0.2), (x - 0.05, 0.36)),
                        Icon::Snow => {
                            let (x, y) = p(x, 0.3);
                            c.dot(x, y, 0.05 * s, ink)
                        }
                        _ => {}
                    }
                }
                if self == Icon::Storm {
                    line(c, (0.05, 0.14), (-0.07, 0.3));
                    line(c, (-0.07, 0.3), (0.05, 0.3));
                    line(c, (0.05, 0.3), (-0.05, 0.46));
                }
            }
            Icon::Drop => {
                let (x, y) = p(0.0, 0.08);
                c.ring(x, y, 0.2 * s, w, ink);
                line(c, (-0.17, -0.02), (0.0, -0.32));
                line(c, (0.0, -0.32), (0.17, -0.02));
            }
            Icon::Thermo => {
                line(c, (0.0, -0.3), (0.0, 0.12));
                let (x, y) = p(0.0, 0.2);
                c.ring(x, y, 0.12 * s, w, ink);
            }
        }
    }
}
