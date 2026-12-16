//! The bar above the carousel. It is measured from the text size, shrinks to
//! fit narrow screens, and a highlight slides to whatever is active.

use super::{Frame, age, approach, grow, mix, progress};
use crate::gfx::paint::{Color, Painter, Rect, alpha, hex};
use crate::gfx::text::{Icon, Text};
use crate::picker::app::{Action, App};
use crate::picker::model::Filter;
use crate::picker::motion::{Spring, ease_out};

const SWATCHES: [&str; 8] =
    ["#FF4500", "#FFA500", "#FFD700", "#32CD32", "#1E90FF", "#8A2BE2", "#FF69B4", "#A9A9A9"];
const SEARCH_OPEN: f32 = 300.0;

/// Widths in design units for one choice of unit size.
struct Metrics {
    /// Screen pixels per design unit.
    unit: f32,
    font: f32,
    drawer: f32,
    segments: [f32; 2],
    monitors: Vec<(String, String, f32)>,
}

impl Metrics {
    fn new(app: &App, text: &Text, message: &str, spinning: bool, unit: f32) -> Self {
        // The configured font size is what text is drawn at when the bar fits.
        let font = 12.0 * unit;
        let drawer = if message.is_empty() {
            0.0
        } else {
            text.width(message, font) / unit + if spinning { 52.0 } else { 28.0 }
        };
        let segments =
            ["Recently applied", "Recently added"].map(|l| text.width(l, font) / unit + 24.0);
        let mut monitors = Vec::new();
        if app.outputs.len() > 1 {
            let all = std::iter::once(("*", "All"))
                .chain(app.outputs.iter().map(|o| (o.as_str(), o.as_str())));
            monitors = all
                .map(|(id, label)| {
                    (id.into(), label.into(), text.width(label, 10.0 * unit) / unit + 16.0)
                })
                .collect();
        }
        Self { unit, font, drawer: drawer.min(460.0), segments, monitors }
    }

    fn monitors_open(&self) -> f32 {
        40.0 + self.monitors.iter().map(|m| m.2 + 6.0).sum::<f32>()
    }

    /// Width once every animation has arrived.
    fn total(&self, app: &App) -> f32 {
        let drawer = if self.drawer > 0.0 { self.drawer + 8.0 } else { 0.0 };
        let monitors = match (self.monitors.is_empty(), app.monitors_open) {
            (true, _) => 0.0,
            (false, true) => self.monitors_open() + 8.0,
            (false, false) => 42.0,
        };
        let history = if app.filter == Filter::History {
            8.0 + self.segments[0] + self.segments[1]
        } else {
            0.0
        };
        let search = if app.filter == Filter::Search { SEARCH_OPEN } else { 34.0 };
        20.0 + drawer + monitors + 12.0 * 42.0 + history + search
    }
}

/// Hover and press amounts for one button.
fn button(app: &mut App, f: &Frame, action: &Action, r: Rect) -> (f32, f32, bool) {
    let over = r.contains(app.pointer.0, app.pointer.1);
    let down = app.pressed.as_ref() == Some(action);
    let (rate_in, rate_out) = (app.omega(24.0), app.omega(14.0));
    let v = app.bar.buttons.entry(action.clone()).or_default();
    let mut busy = approach(
        &mut v.0,
        if over { 1.0 } else { 0.0 },
        if over { rate_in } else { rate_out },
        f.dt,
    );
    busy |= approach(&mut v.1, if down { 1.0 } else { 0.0 }, rate_in, f.dt);
    (v.0, v.1, busy)
}

fn step(s: &mut Spring, target: f32, dt: f32, omega: f32) -> bool {
    s.target = target;
    s.step(dt, omega)
}

pub fn draw(app: &mut App, p: &Painter, text: &mut Text, f: &Frame) -> bool {
    let ui = app.ui;
    let now = f.now;
    let (message, spinning) = app.notification();
    if message != app.bar.message.0 {
        app.bar.message = (message.clone(), now);
    }

    // ---- size --------------------------------------------------------------
    let mut unit = ui * (app.cfg.ui.font_size / 12.0);
    let mut m = Metrics::new(app, text, &message, spinning, unit);
    let room = app.size.0 - 24.0 * ui;
    let wanted = m.total(app) * unit;
    if wanted > room {
        unit *= room / wanted;
        m = Metrics::new(app, text, &message, spinning, unit);
    }
    let s = |v: f32| v * m.unit;

    // ---- motion ------------------------------------------------------------
    let omega = app.omega(20.0);
    let history = app.filter == Filter::History;
    let searching = app.filter == Filter::Search;
    let mut busy = step(&mut app.bar.drawer, m.drawer, f.dt, omega);
    let switch = if history { 8.0 + m.segments[0] + m.segments[1] } else { 0.0 };
    busy |= step(&mut app.bar.switch, switch, f.dt, omega);
    busy |= step(&mut app.bar.search, if searching { SEARCH_OPEN } else { 34.0 }, f.dt, omega);
    let monitors = if app.monitors_open { m.monitors_open() } else { 34.0 };
    busy |= step(&mut app.bar.monitors, monitors, f.dt, omega);

    let drawer = app.bar.drawer.value.max(0.0);
    let many = !m.monitors.is_empty();
    let mut total = 20.0 + 12.0 * 42.0 + app.bar.switch.value + app.bar.search.value;
    // The drawer's gap closes with it.
    total += drawer + drawer.min(8.0);
    if many {
        total += app.bar.monitors.value + 8.0;
    }

    // ---- placement ---------------------------------------------------------
    let height = s(48.0);
    let card_top_offset = (app.geometry.card_h + 30.0) / 2.0 + 10.0;
    let rest = (app.size.1 / 2.0 - card_top_offset * ui - height - 14.0 * ui).max(8.0 * ui);
    let enter = ease_out(progress(age(app.opened, now), app.duration(260.0)));
    busy |= enter < 1.0;
    let a = enter * (1.0 - f.exit);
    let top = rest - (1.0 - enter) * 40.0 * ui - f.exit * 30.0 * ui;
    let bar = Rect::new((app.size.0 - s(total)) / 2.0, top, s(total), height);
    let radius = app.cfg.theme.radius * m.unit * 1.5;
    app.bar_rect = bar;
    app.bar_radius = radius;

    background(app, p, bar, radius, a);
    app.hits.push((bar, Action::Bar));

    let y = bar.y + s(7.0);
    let h = s(34.0);
    let cy = y + h / 2.0;
    let round = app.cfg.theme.radius * m.unit * 1.25;
    let mut x = bar.x + s(10.0);

    // ---- status drawer -------------------------------------------------------
    if drawer > 0.5 {
        let r = Rect::new(x, y, s(drawer), h);
        p.fill(r, round, alpha(app.colors.surface0, 0.75 * a));
        p.clip(Some(r));
        let fresh = ease_out(progress(age(app.bar.message.1, now), app.duration(180.0)));
        busy |= fresh < 1.0;
        let pad = if spinning { s(36.0) } else { s(14.0) };
        if spinning {
            let t = age(app.opened, now);
            spinner(p, x + s(18.0), cy, m.unit, t, alpha(app.colors.text, a));
            busy = true;
        }
        text.draw(
            p,
            &message,
            m.font,
            x + pad,
            cy + (1.0 - fresh) * s(9.0),
            alpha(app.colors.text, 0.92 * a * fresh),
        );
        p.clip(None);
        x += s(drawer);
    }
    x += s(drawer.min(8.0));

    // ---- monitor selector ----------------------------------------------------
    if many {
        let w = s(app.bar.monitors.value);
        let r = Rect::new(x, y, w, h);
        p.fill(r, round, alpha(app.colors.surface0, a));
        let btn = Rect::new(x, y, h, h);
        let (hover, down, moving) = button(app, f, &Action::ToggleMonitors, btn);
        busy |= moving;
        p.fill(grow(btn, -down * s(2.0)), round, alpha(app.colors.surface2, hover * a));
        text.icon(p, Icon::Monitor, s(15.0), x + h / 2.0, cy, alpha(app.colors.text, a));
        app.hits.push((btn, Action::ToggleMonitors));
        if app.monitors_open {
            p.clip(Some(r));
            let mut nx = x + h;
            for (id, label, nw) in &m.monitors {
                let nr = Rect::new(nx, y + s(4.0), s(*nw), s(26.0));
                let on = *id == app.output;
                let c = &app.colors;
                p.fill(nr, round * 0.8, alpha(if on { c.text } else { c.surface2 }, a));
                text.draw(
                    p,
                    label,
                    s(10.0),
                    nx + s(8.0),
                    cy,
                    alpha(if on { c.base } else { c.text }, a),
                );
                app.hits.push((nr, Action::Monitor(id.clone())));
                nx += s(*nw + 6.0);
            }
            p.clip(None);
        }
        x += w + s(8.0);
    }

    // ---- positions -----------------------------------------------------------
    let icons = [
        (Filter::All, Icon::Grid, 14.0),
        (Filter::Favorites, Icon::Star, 17.0),
        (Filter::History, Icon::History, 16.0),
        (Filter::Video, Icon::Play, 13.0),
    ];
    let mut slots: Vec<(Action, Rect)> = Vec::with_capacity(13);
    let mut switch_at = 0.0;
    for (filter, _, _) in icons {
        slots.push((Action::Filter(filter), Rect::new(x, y, h, h)));
        x += h;
        if filter == Filter::History {
            switch_at = x;
            x += s(app.bar.switch.value);
        }
        x += s(8.0);
    }
    for i in 0..SWATCHES.len() {
        slots.push((Action::Filter(Filter::Color(i)), Rect::new(x, y, h, h)));
        x += h + s(8.0);
    }
    let search_x = x;
    slots.push((Action::ToggleSearch, Rect::new(x, y, h, h)));

    // ---- sliding highlight ---------------------------------------------------
    let active = match app.filter {
        Filter::Search => Action::ToggleSearch,
        filter => Action::Filter(filter),
    };
    if let Some((_, r)) = slots.iter().find(|(a, _)| *a == active) {
        let ring = matches!(active, Action::Filter(Filter::Color(_)));
        // Stored relative to the bar so it does not drift while the bar resizes.
        let to =
            ((r.x - bar.x) / m.unit - if ring { 3.0 } else { 0.0 }, if ring { 40.0 } else { 34.0 });
        if !app.bar.placed {
            app.bar.highlight_x.snap(to.0);
            app.bar.highlight_w.snap(to.1);
            app.bar.placed = true;
        }
        let omega = app.omega(24.0);
        busy |= step(&mut app.bar.highlight_x, to.0, f.dt, omega);
        busy |= step(&mut app.bar.highlight_w, to.1, f.dt, omega);
    }
    let size = app.bar.highlight_w.value;
    let pill =
        Rect::new(bar.x + s(app.bar.highlight_x.value), cy - s(size) / 2.0, s(size), s(size));
    // Grey under an icon, turning into a white ring around a swatch.
    let ringness = ((size - 34.0) / 6.0).clamp(0.0, 1.0);

    // Button backgrounds, then the highlight, then what sits on top.
    let mut states = Vec::with_capacity(slots.len());
    for (action, r) in &slots {
        let (hover, down, moving) = button(app, f, action, *r);
        busy |= moving;
        states.push((hover, down));
        if !matches!(action, Action::Filter(Filter::Color(_))) {
            let shrink = -down * s(2.0);
            p.fill(grow(*r, shrink), round, alpha(app.colors.surface0, a));
            p.fill(grow(*r, shrink), round, alpha(app.colors.surface1, hover * a));
        }
    }
    let glow = mix(app.colors.surface2, app.colors.text, ringness);
    p.fill(pill, round + s(3.0) * ringness, alpha(glow, a));

    for (n, ((action, r), (hover, down))) in slots.iter().zip(&states).enumerate() {
        let on = *action == active;
        let lift = s(hover * 1.5 - down * 2.0);
        match action {
            Action::Filter(Filter::Color(i)) => {
                p.fill(grow(*r, lift), round, alpha(hex(SWATCHES[*i]), a));
            }
            _ => {
                let (icon, size) = icons.get(n).map_or((Icon::Search, 13.0), |i| (i.1, i.2));
                let color: Color =
                    mix(app.colors.subtext, app.colors.text, if on { 1.0 } else { *hover });
                text.icon(p, icon, s(size) + lift, r.x + h / 2.0, cy, alpha(color, a));
            }
        }
        app.hits.push((*r, action.clone()));
    }

    // "Recently applied | Recently added" slides out of the history button.
    let extra = s(app.bar.switch.value);
    if extra > 0.5 {
        let widths = m.segments.map(s);
        let total = widths[0] + widths[1];
        let mut sx = switch_at + extra - total;
        p.clip(Some(Rect::new(switch_at + s(8.0).min(extra), y, (extra - s(8.0)).max(0.0), h)));
        p.fill(Rect::new(sx, y, total, h), round, alpha(app.colors.surface2, a));
        for (i, label) in ["Recently applied", "Recently added"].iter().enumerate() {
            let part = Rect::new(sx, y, widths[i], h);
            let on = app.recently_added == (i == 1);
            let (hover, down, moving) = button(app, f, &Action::Recent(i == 1), part);
            busy |= moving;
            let c = &app.colors;
            if on {
                p.fill(grow(part, -down * s(2.0)), round, alpha(c.accent, a));
            } else {
                p.fill(part, round, alpha(c.surface1, hover * a));
            }
            text.draw(
                p,
                label,
                m.font,
                sx + s(12.0),
                cy,
                alpha(if on { c.crust } else { c.text }, a),
            );
            if history {
                app.hits.push((part, Action::Recent(i == 1)));
            }
            sx += widths[i];
        }
        p.clip(None);
    }

    // ---- search field --------------------------------------------------------
    let width = s(app.bar.search.value);
    if width > h + 0.5 {
        p.clip(Some(Rect::new(search_x, y, width, h)));
        let t = ((app.bar.search.value - 34.0) / (SEARCH_OPEN - 34.0)).clamp(0.0, 1.0) * a;
        let input = Rect::new(search_x + s(40.0), y, s(220.0), h);
        let focused = app.search.focused;
        if focused {
            p.fill(grow(input, s(1.5)), round, alpha(app.colors.subtext, t));
        }
        p.fill(input, round, alpha(app.colors.surface0, t));
        app.hits.push((input, Action::FocusSearch));
        let tx = input.x + s(12.0);
        let q = &app.search.query;
        let mut end = tx;
        if q.is_empty() {
            text.draw(
                p,
                "Search wallpapers online",
                m.font,
                tx,
                cy,
                alpha(app.colors.subtext, 0.6 * t),
            );
        } else {
            // Keep the caret visible for long queries.
            let avail = input.w - s(44.0);
            let mut shown: &str = q;
            while text.width(shown, m.font) > avail {
                let mut chars = shown.chars();
                chars.next();
                shown = chars.as_str();
            }
            text.draw(p, shown, m.font, tx, cy, alpha(app.colors.text, t));
            end = tx + text.width(shown, m.font);
            let clear = Rect::new(input.x + input.w - s(30.0), y + s(5.0), s(24.0), s(24.0));
            text.icon(p, Icon::Cross, s(11.0), clear.x + s(12.0), cy, alpha(app.colors.subtext, t));
            app.hits.push((clear, Action::ClearSearch));
        }
        if focused {
            p.fill(
                Rect::new(end + s(1.0), y + s(9.0), s(1.5), s(16.0)),
                0.0,
                alpha(app.colors.text, t),
            );
        }
        let go = Rect::new(input.x + input.w + s(6.0), y, h, h);
        let (hover, down, moving) = button(app, f, &Action::Submit, go);
        busy |= moving;
        p.fill(
            grow(go, -down * s(2.0)),
            round,
            alpha(mix(app.colors.surface0, app.colors.surface2, hover), t),
        );
        text.icon(p, Icon::Arrow, s(14.0), go.x + h / 2.0, cy, alpha(app.colors.text, t));
        app.hits.push((go, Action::Submit));
        p.clip(None);
    }
    busy
}

/// Shadow, blurred backdrop and tint.
fn background(app: &App, p: &Painter, bar: Rect, radius: f32, a: f32) {
    let theme = &app.cfg.theme;
    if theme.shadows {
        let under = Rect::new(bar.x, bar.y + 8.0 * app.ui, bar.w, bar.h);
        p.shadow(under, 0.0, radius, 20.0 * app.ui, [0.0, 0.0, 0.0, 0.26 * a]);
    }
    let blurred = theme.blur && (app.native_blur || app.backdrop.is_some());
    if let Some(tex) = app.backdrop.filter(|_| theme.blur && !app.native_blur) {
        // The same cover crop the wallpaper itself uses, so it lines up.
        let (w, h) = app.size;
        p.image(bar, 0.0, radius, tex, Rect::new(0.0, 0.0, w, h), a);
    }
    let opacity = if blurred { theme.opacity } else { theme.opacity.max(0.9) };
    p.fill(bar, radius, alpha(app.colors.base, opacity * a));
    // A faint top light gives the glass an edge.
    let edge = Rect::new(bar.x + radius, bar.y, bar.w - 2.0 * radius, app.ui.max(1.0));
    p.fill(edge, 0.0, alpha([1.0; 4], 0.12 * a));
}

fn spinner(p: &Painter, cx: f32, cy: f32, unit: f32, t: f32, color: Color) {
    let dot = |x: f32, y: f32, r: f32| p.fill(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, color);
    let breathe = 1.0 + 0.18 * (t * 5.0).sin();
    dot(cx, cy, 5.0 * unit);
    for i in 0..5 {
        let a = t * 3.6 + i as f32 * std::f32::consts::TAU / 5.0;
        dot(cx + a.cos() * 4.5 * unit * breathe, cy + a.sin() * 4.5 * unit * breathe, 3.2 * unit);
    }
}
