//! Immediate-mode drawing of one frame. Records clickable areas as it goes.

mod cards;
mod toolbar;

use super::app::App;
use super::motion::ease_out;
use crate::gfx::paint::{Color, Painter, Rect};
use crate::gfx::text::Text;
use std::time::Instant;

/// Seconds since `t`.
fn age(t: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(t).as_secs_f32()
}

/// 0..1 through a transition of `secs`; a zero length is already over.
fn progress(t: f32, secs: f32) -> f32 {
    if secs <= 0.0 { 1.0 } else { (t / secs).clamp(0.0, 1.0) }
}

fn grow(r: Rect, by: f32) -> Rect {
    Rect::new(r.x - by, r.y - by, r.w + 2.0 * by, r.h + 2.0 * by)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Moves `v` toward `target` at `rate` per second; true while it still moves.
fn approach(v: &mut f32, target: f32, rate: f32, dt: f32) -> bool {
    *v += (target - *v) * (1.0 - (-rate * dt).exp());
    if (target - *v).abs() < 0.004 {
        *v = target;
        return false;
    }
    true
}

pub struct Frame {
    pub now: Instant,
    pub dt: f32,
    /// Fades everything out while closing.
    pub exit: f32,
}

/// Draws the frame and reports whether another one is needed.
pub fn draw(app: &mut App, p: &Painter, text: &mut Text, now: Instant) -> bool {
    let (dt, mut busy) = app.advance(now);
    app.hits.clear();
    let exit = app.closing.map_or(0.0, |t| progress(age(t, now), app.duration(130.0)));
    let exit = ease_out(exit);
    busy |= app.closing.is_some() && exit < 1.0;
    let f = Frame { now, dt, exit };

    if app.cfg.theme.dim > 0.0 {
        let t = ease_out(progress(age(app.opened, now), app.duration(220.0)));
        p.wash(app.cfg.theme.dim * t * (1.0 - exit));
        busy |= t < 1.0;
    }
    busy |= cards::draw(app, p, text, &f);
    busy |= toolbar::draw(app, p, text, &f);
    app.first_frame = false;
    busy
}
