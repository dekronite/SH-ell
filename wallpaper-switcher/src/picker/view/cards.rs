//! The slanted carousel.

use super::{Frame, age, approach, grow, progress};
use crate::gfx::paint::{Painter, Rect, alpha, hex};
use crate::gfx::text::{Icon, Text};
use crate::picker::app::{Action, App};
use crate::picker::model::Filter;
use crate::picker::motion::ease_out;
use crate::thumbs::Source;
use std::collections::HashSet;

const BORDER: f32 = 3.0;

struct Placed {
    index: usize,
    rect: Rect,
    alpha: f32,
}

/// Where every card near the screen goes this frame.
fn layout(app: &App, f: &Frame) -> (Vec<Placed>, Vec<usize>, bool) {
    let ui = app.ui;
    let g = app.geometry;
    let (width, height) = app.size;
    let anchor = width / 2.0 + g.skew * g.card_h / 2.0 * ui;
    let cy = height / 2.0 + 25.0 * ui;
    let opened = age(app.opened, f.now);
    let swapped = age(app.content_since, f.now);
    let (mut visible, mut wanted, mut busy) = (Vec::new(), Vec::new(), false);
    let presence = |i: usize| app.presence(&app.list[i].id, f.now).0;
    g.place(app.list.len(), app.pos.value, presence, |i, left, w, h| {
        let (x, w, h) = (anchor + left * ui, w * ui, h * ui);
        // Two or so cards of prefetch on each side.
        let near = 320.0 * ui;
        if x + w < -near || x > width + near {
            return;
        }
        wanted.push(i);
        let b = BORDER * ui;
        if w <= 2.0 * b || x + w < -h || x > width + h {
            return;
        }
        let dist = (i as f32 - app.pos.value).abs();
        // Cards ripple in from the focus, and crossfade when the list changes.
        let delay = dist.min(6.0) * app.duration(16.0);
        let enter = ease_out(progress(opened - delay, app.duration(230.0)));
        let change = ease_out(progress(swapped, app.duration(160.0)));
        busy |= enter < 1.0 || change < 1.0;
        let (_, fade) = app.presence(&app.list[i].id, f.now);
        let rect = Rect::new(
            x + b + (1.0 - change) * 28.0 * ui,
            cy - h / 2.0 + b + (1.0 - enter) * 40.0 * ui + f.exit * 24.0 * ui,
            w - 2.0 * b,
            h - 2.0 * b,
        );
        visible.push(Placed { index: i, rect, alpha: enter * change * fade * (1.0 - f.exit) });
    });
    (visible, wanted, busy)
}

pub fn draw(app: &mut App, p: &Painter, text: &mut Text, f: &Frame) -> bool {
    let ui = app.ui;
    let g = app.geometry;
    let (visible, mut wanted, mut busy) = layout(app, f);

    // Thumbnails: far first, because the queue serves the newest request first.
    let focus = app.pos.value;
    wanted.sort_by(|a, b| (*b as f32 - focus).abs().total_cmp(&(*a as f32 - focus).abs()));
    let keys: HashSet<String> = wanted.iter().map(|&i| app.list[i].id.clone()).collect();
    for &i in &wanted {
        let item = &app.list[i];
        let source = || match &item.remote {
            Some(hit) => Source::Remote { url: hit.thumb.clone() },
            None => Source::Local { path: item.path.clone(), video: item.video },
        };
        app.textures.request(&item.id, source, p, app.first_frame);
    }
    app.textures.evict(p, &keys);

    let mut visible = visible;
    visible
        .sort_by(|a, b| (b.index as f32 - focus).abs().total_cmp(&(a.index as f32 - focus).abs()));

    // Hover is judged against what is on screen.
    let (px, py) = app.pointer;
    let still = app.drag.is_none() && !app.bar_rect.contains(px, py);
    app.placed = visible.iter().map(|c| (c.index, c.rect)).collect();
    let hovered = app.card_at(px, py).filter(|_| still);

    let radius = app.cfg.theme.radius * ui;
    let k = g.skew;
    let (iw, ih) = g.image();
    let cy = app.size.1 / 2.0 + 25.0 * ui;
    let lift_rate = app.omega(18.0);
    for card in visible {
        let Placed { index: i, rect: mut r, alpha: a } = card;
        let id = app.list[i].id.clone();
        let selected = i == app.selected;
        let lift = app.lift.entry(id.clone()).or_insert(0.0);
        busy |= approach(lift, if hovered == Some(i) { 1.0 } else { 0.0 }, lift_rate, f.dt);
        let lift = *lift;
        r = grow(r, lift * 3.0 * ui);
        r.y -= lift * 6.0 * ui;
        // Pressing a card dips it, so the click is felt before anything loads.
        if let Some((_, at)) = app.applied.as_ref().filter(|(x, _)| *x == id) {
            let t = progress(age(*at, f.now), app.duration(280.0));
            r = grow(r, -(t * std::f32::consts::PI).sin() * 8.0 * ui);
            busy |= t < 1.0;
        }
        let c = &app.colors;
        let item = &app.list[i];
        if app.cfg.theme.shadows {
            let under = Rect::new(r.x, r.y + (12.0 + lift * 6.0) * ui, r.w, r.h);
            p.shadow(under, k, radius, 24.0 * ui, [0.0, 0.0, 0.0, (0.34 + lift * 0.1) * a]);
        }
        // How close this card is to the focus, for the bright rim.
        let focusness = (1.0 - (i as f32 - focus).abs()).max(0.0);
        if focusness > 0.0 {
            p.fill_skew(
                grow(r, 2.0 * ui),
                k,
                radius + 2.0 * ui,
                alpha(c.text, 0.45 * focusness * a),
            );
        }
        p.fill_skew(r, k, radius, alpha(c.surface0, a));

        // The image stays upright while the sheared window moves over it.
        let (iw, ih) = (iw * ui, ih * ui);
        let zoom = 1.0 + lift * 0.035;
        let img = Rect::new(
            r.x + r.w / 2.0 - iw * zoom / 2.0,
            cy - ih * zoom / 2.0,
            iw * zoom,
            ih * zoom,
        );
        if let Some(slot) = app.textures.slots.get(&id)
            && let Some(tex) = slot.tex
        {
            let t = progress(age(slot.since, f.now), app.duration(180.0));
            busy |= t < 1.0;
            p.image(r, k, radius, tex, img, a * ease_out(t));
        }
        let playing = app.preview.as_ref().is_some_and(|v| v.id == id);
        if let Some(tex) = app.preview_tex.filter(|_| playing) {
            p.image(r, k, radius, tex, img, a);
        }
        if lift > 0.0 && !selected {
            p.fill_skew(r, k, radius, alpha([1.0; 4], 0.07 * lift * a));
        }
        if let Some((_, at)) = app.applied.as_ref().filter(|(x, _)| *x == id) {
            let t = progress(age(*at, f.now), app.duration(420.0));
            p.fill_skew(r, k, radius, alpha([1.0; 4], 0.28 * (1.0 - t) * a));
            busy |= t < 1.0;
        }

        // x of the top-left corner of the sheared card.
        let left = r.x - k * r.h / 2.0;
        if item.video && (selected || lift > 0.01) {
            let size = (r.h * 0.22).clamp(34.0 * ui, 52.0 * ui);
            let btn = Rect::new(r.x + (r.w - size) / 2.0, cy - size / 2.0, size, size);
            let va = a * if selected { 1.0 } else { lift } * if playing { 0.25 } else { 0.9 };
            p.fill(btn, 16.0 * ui, alpha(c.surface0, va * 0.7));
            let icon = if playing { Icon::Pause } else { Icon::Play };
            text.icon(p, icon, size * 0.34, btn.x + size / 2.0, cy, alpha(c.text, va));
            app.hits.push((btn, Action::Preview(i)));
        }
        if let Some(hit) = &item.remote {
            if selected {
                let busy_download = app.downloading.as_ref() == Some(&id);
                let state = if busy_download {
                    "Downloading…"
                } else if item.path.is_file() {
                    "Downloaded"
                } else {
                    "Click to download"
                };
                let label = format!("{}×{}  ·  {state}", hit.width, hit.height);
                let size = 11.0 * ui;
                let w = text.width(&label, size) + 20.0 * ui;
                let badge = Rect::new(r.x + (r.w - w) / 2.0, r.y + r.h - 40.0 * ui, w, 28.0 * ui);
                p.fill(badge, 14.0 * ui, alpha(c.base, 0.8 * a));
                text.draw(
                    p,
                    &label,
                    size,
                    badge.x + 10.0 * ui,
                    badge.y + 14.0 * ui,
                    alpha(c.text, a),
                );
            }
        } else if app.filter != Filter::Search && (selected || lift > 0.01) {
            let fav =
                item.path.to_str().is_some_and(|s| app.state.favorites.iter().any(|f| f == s));
            let (sx, sy) = (left + 30.0 * ui, r.y + 25.0 * ui);
            let hot = Rect::new(sx - 18.0 * ui, sy - 18.0 * ui, 36.0 * ui, 36.0 * ui);
            let over = hot.contains(px, py);
            let va = a * if selected { 1.0 } else { lift };
            let (icon, color) =
                if fav { (Icon::Star, hex("#1E90FF")) } else { (Icon::StarOutline, c.text) };
            let size = if over { 25.0 } else { 21.0 } * ui;
            text.icon(
                p,
                icon,
                size + 3.0 * ui,
                sx + ui,
                sy + ui,
                alpha([0.0, 0.0, 0.0, 1.0], 0.45 * va),
            );
            text.icon(p, icon, size, sx, sy, alpha(color, va));
            app.hits.push((hot, Action::Favorite(i)));
        }
    }
    app.lift.retain(|id, v| *v > 0.0 || keys.contains(id));
    busy
}
