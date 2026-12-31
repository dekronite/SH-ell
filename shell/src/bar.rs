//! What the bar shows: background, widgets and where clicks land.

use crate::config::{Config, Edge, Style, Widget};
use crate::draw::{self, Canvas, Color, Fonts, Rect, sdf};
use crate::icons::Icon;
use crate::sources::Stats;
use crate::{time, wm};
use std::collections::HashMap;

#[derive(Clone, PartialEq)]
pub enum Action {
    Workspace(i64),
    Launch(Vec<String>),
    Settings,
    Skyline,
    PlayPause,
    Mute,
}

/// The data widgets read.
#[derive(Default)]
pub struct Data {
    pub wm: wm::State,
    pub stats: Stats,
    pub volume: Option<(u32, bool)>,
    pub media: Option<(bool, String)>,
}

/// Values easing towards their targets.
#[derive(Default)]
pub struct Anims {
    values: HashMap<String, f32>,
    pub step: f32,
    pub busy: bool,
}

impl Anims {
    fn to(&mut self, key: String, target: f32) -> f32 {
        let value = self.values.entry(key).or_insert(target);
        *value += (target - *value) * self.step;
        if (target - *value).abs() < 0.25 {
            *value = target;
        } else {
            self.busy = true;
        }
        *value
    }
}

pub struct View<'a> {
    pub cfg: &'a Config,
    pub data: &'a Data,
    pub output: &'a str,
    pub hover: (f32, f32),
    pub popup_open: bool,
}

enum Content {
    /// lines of (text, colour, bold); several only on vertical bars
    Text(Vec<(String, Color, bool)>),
    /// an icon or short label in front of a value
    Labelled(Option<Icon>, String, String, Color),
    Turned(String),
    Button(Option<Icon>, String),
    Workspaces(Vec<(i64, bool, bool, f32)>),
}

struct Placed {
    content: Content,
    action: Option<Action>,
    /// extent along the bar
    length: f32,
}

fn line_height(cfg: &Config) -> f32 {
    cfg.font_size * 1.2
}

fn button_size(cfg: &Config) -> f32 {
    (cfg.thickness - 10.0).max(20.0)
}

fn widget(w: &Widget, v: &View, fonts: &Fonts, anims: &mut Anims) -> Option<Placed> {
    let cfg = v.cfg;
    let vertical = cfg.edge.vertical();
    let size = cfg.font_size;
    let mut action = None;
    let stat = |label: &str, value: String| {
        if vertical {
            Content::Text(vec![(label.into(), draw::MUTED, false), (value, draw::TEXT, false)])
        } else {
            Content::Labelled(None, label.into(), value, draw::TEXT)
        }
    };
    let content = match w.kind.as_str() {
        "workspaces" => {
            let list: Vec<_> = v
                .data
                .wm
                .workspaces
                .iter()
                .filter(|s| s.output.is_empty() || s.output == v.output)
                .map(|s| {
                    let target = if s.focused { 22.0 } else { 8.0 };
                    let long = anims.to(format!("ws{}", s.id), target);
                    (s.id, s.focused, s.current, long)
                })
                .collect();
            if list.is_empty() {
                return None;
            }
            Content::Workspaces(list)
        }
        "title" => {
            if v.data.wm.title.is_empty() {
                return None;
            }
            let title = fonts.fit(&v.data.wm.title, size, false, w.number("maxLength", 240.0));
            if vertical { Content::Turned(title) } else { Content::Text(vec![(title, draw::MUTED, false)]) }
        }
        "clock" => {
            let default = if vertical { "HH\nmm" } else { "ddd d MMM   HH:mm" };
            let key = if vertical { "verticalFormat" } else { "format" };
            let text = time::format(w.text(key).unwrap_or(default), &time::now());
            Content::Text(text.lines().map(|l| (l.into(), draw::TEXT, true)).collect())
        }
        "media" => {
            let (playing, title) = v.data.media.as_ref()?;
            action = Some(Action::PlayPause);
            let icon = if *playing { Icon::Play } else { Icon::Pause };
            if vertical {
                Content::Button(Some(icon), String::new())
            } else {
                let title = fonts.fit(title, size, false, w.number("maxLength", 200.0));
                Content::Labelled(Some(icon), String::new(), title, draw::TEXT)
            }
        }
        "cpu" => stat("cpu", format!("{}%", v.data.stats.cpu)),
        "ram" => stat("ram", format!("{}%", v.data.stats.ram)),
        "gpu" => stat("gpu", v.data.stats.gpu.map_or("–".into(), |t| format!("{t}°"))),
        "volume" => {
            action = Some(Action::Mute);
            let value = match v.data.volume {
                None => "–".into(),
                Some((_, true)) => "off".into(),
                Some((level, false)) => format!("{level}%"),
            };
            stat("vol", value)
        }
        "skyline" => {
            action = Some(Action::Skyline);
            Content::Button(Some(Icon::Skyline), String::new())
        }
        "settings" => {
            action = Some(Action::Settings);
            Content::Button(Some(Icon::Settings), String::new())
        }
        "launcher" => {
            let command = w.command().unwrap_or_else(|| {
                ["rofi", "-show", "drun"].map(String::from).to_vec()
            });
            action = Some(Action::Launch(command));
            match w.text("glyph") {
                Some(glyph) => Content::Button(None, glyph.into()),
                None => Content::Button(Some(Icon::Launcher), String::new()),
            }
        }
        _ => return None,
    };
    let length = match &content {
        Content::Text(lines) if vertical => lines.len() as f32 * line_height(cfg),
        Content::Text(lines) => {
            lines.iter().map(|l| fonts.width(&l.0, size, l.2)).fold(0.0, f32::max)
        }
        Content::Labelled(icon, label, value, _) => {
            let lead = if icon.is_some() { size } else { fonts.width(label, size, false) };
            lead + 6.0 + fonts.width(value, size, false)
        }
        Content::Turned(text) => fonts.width(text, size, false),
        Content::Button(..) => button_size(cfg),
        Content::Workspaces(list) => {
            list.iter().map(|s| s.3).sum::<f32>() + 6.0 * (list.len() - 1) as f32
        }
    };
    Some(Placed { content, action, length })
}

/// Draws one widget with its centre line at `across`, starting at `at`.
fn paint(c: &mut Canvas, v: &View, p: &Placed, body: Rect, at: f32, hits: &mut Vec<(Rect, Action)>) {
    let cfg = v.cfg;
    let vertical = cfg.edge.vertical();
    let size = cfg.font_size;
    let area = if vertical {
        Rect::new(body.x, at, body.w, p.length)
    } else {
        Rect::new(at, body.y, p.length, body.h)
    };
    let (cx, cy) = area.centre();
    if let Some(action) = &p.action {
        let target = area.grow(if vertical { 0.0 } else { 3.0 });
        hits.push((target, action.clone()));
    }
    match &p.content {
        Content::Text(lines) => {
            let top = cy - (lines.len() as f32 - 1.0) * line_height(cfg) / 2.0;
            for (i, (text, colour, bold)) in lines.iter().enumerate() {
                c.text(text, size, *bold, cx, top + i as f32 * line_height(cfg), *colour, false);
            }
        }
        Content::Labelled(icon, label, value, colour) => {
            let lead = match icon {
                Some(icon) => {
                    icon.draw(c, at + size / 2.0, cy, size, draw::ACCENT);
                    size
                }
                None => {
                    c.text_left(label, size, false, at, cy, draw::MUTED);
                    c.fonts.width(label, size, false)
                }
            };
            c.text_left(value, size, false, at + lead + 6.0, cy, *colour);
        }
        Content::Turned(text) => c.text(text, size, false, cx, cy, draw::MUTED, true),
        Content::Button(icon, glyph) => {
            let s = button_size(cfg);
            let r = Rect::new(cx - s / 2.0, cy - s / 2.0, s, s);
            let active = v.popup_open && p.action == Some(Action::Skyline);
            if active || r.has(v.hover.0, v.hover.1) {
                c.fill(r, (cfg.radius - 4.0).max(6.0), draw::SURFACE);
            }
            let ink = if active { draw::ACCENT } else { draw::TEXT };
            match icon {
                Some(icon) => icon.draw(c, cx, cy, s * 0.6, ink),
                None => c.text(glyph, size * 1.1, false, cx, cy, ink, false),
            }
        }
        Content::Workspaces(list) => {
            let mut pos = at;
            for &(id, focused, current, long) in list {
                let r = if vertical {
                    Rect::new(cx - 4.0, pos, 8.0, long)
                } else {
                    Rect::new(pos, cy - 4.0, long, 8.0)
                };
                let colour = if focused {
                    draw::ACCENT
                } else if current {
                    draw::MUTED
                } else {
                    draw::TEXT.alpha(0.22)
                };
                c.fill(r, 4.0, colour);
                hits.push((r.grow(3.0), Action::Workspace(id)));
                pos += long + 6.0;
            }
        }
    }
}

/// The bar body inside its surface, which is larger when there is a shadow or a
/// concave end.
pub fn body(cfg: &Config, width: f32, height: f32) -> Rect {
    let t = cfg.thickness;
    match cfg.edge {
        Edge::Top => Rect::new(0.0, 0.0, width, t),
        Edge::Bottom => Rect::new(0.0, height - t, width, t),
        Edge::Left => Rect::new(0.0, 0.0, t, height),
        Edge::Right => Rect::new(width - t, 0.0, t, height),
    }
}

fn radii(cfg: &Config) -> [f32; 4] {
    let r = cfg.radius.min(cfg.thickness / 2.0);
    match cfg.style {
        Style::Floating => [r; 4],
        Style::Concave => [0.0; 4],
        // square against the screen edge
        Style::Attached => match cfg.edge {
            Edge::Top => [0.0, 0.0, r, r],
            Edge::Bottom => [r, r, 0.0, 0.0],
            Edge::Left => [0.0, r, r, 0.0],
            Edge::Right => [r, 0.0, 0.0, r],
        },
    }
}

/// Distance to the bar's outline, including the curves of a concave bar.
pub fn outline(cfg: &Config, body: Rect, x: f32, y: f32) -> f32 {
    let mut d = sdf(body, radii(cfg), x, y);
    let f = cfg.radius;
    if cfg.style == Style::Concave && f > 0.0 {
        // in bar coordinates: u along the bar, v away from the screen edge
        let (u, v, length) = match cfg.edge {
            Edge::Top => (x - body.x, y - body.y, body.w),
            Edge::Bottom => (x - body.x, body.y + body.h - y, body.w),
            Edge::Left => (y - body.y, x - body.x, body.h),
            Edge::Right => (y - body.y, body.x + body.w - x, body.h),
        };
        let end = u.min(length - u);
        let t = cfg.thickness;
        if end >= -0.5 && end <= f && v >= t - 0.5 && v <= t + f {
            let curve = f - (end - f).hypot(v - t - f);
            d = d.min(curve.max(t - v));
        }
    }
    d
}

/// Draws the bar and returns where clicks land.
pub fn draw(c: &mut Canvas, v: &View, width: f32, height: f32, anims: &mut Anims) -> Vec<(Rect, Action)> {
    let cfg = v.cfg;
    let body = body(cfg, width, height);
    let all = Rect::new(0.0, 0.0, width, height);
    let scale = c.scale;
    if cfg.shadow > 0.0 {
        c.paint(all, Color(0, 0, 0, 120), |x, y| {
            let d = outline(cfg, body, x, y);
            if d <= 0.0 { 0.0 } else { (1.0 - d / cfg.shadow).max(0.0).powi(2) }
        });
    }
    c.paint(all, draw::BG.alpha(cfg.opacity), |x, y| 0.5 - outline(cfg, body, x, y) * scale);
    if cfg.border > 0.0 {
        c.paint(all, draw::EDGE, |x, y| {
            let d = outline(cfg, body, x, y) * scale;
            (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - cfg.border * scale).clamp(0.0, 1.0)
        });
    }

    let vertical = cfg.edge.vertical();
    let length = if vertical { body.h } else { body.w };
    let origin = if vertical { body.y } else { body.x };
    let mut groups = Vec::new();
    for list in [&cfg.start, &cfg.center, &cfg.end] {
        let placed: Vec<Placed> = list.iter().filter_map(|w| widget(w, v, c.fonts, anims)).collect();
        let total = placed.iter().map(|p| p.length).sum::<f32>()
            + cfg.spacing * placed.len().saturating_sub(1) as f32;
        groups.push((placed, total));
    }
    // the centre group is centred, but pushed aside when a side needs the room
    let low = cfg.padding + groups[0].1 + cfg.spacing;
    let high = length - cfg.padding - groups[2].1 - cfg.spacing - groups[1].1;
    let starts = [
        cfg.padding,
        ((length - groups[1].1) / 2.0).min(high).max(low),
        length - cfg.padding - groups[2].1,
    ];
    let mut hits = Vec::new();
    for ((placed, _), start) in groups.iter().zip(starts) {
        let mut at = origin + start.round();
        for p in placed {
            paint(c, v, p, body, at, &mut hits);
            at += p.length + cfg.spacing;
        }
    }
    hits
}
