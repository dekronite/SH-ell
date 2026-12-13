use egui::{Context, Id};
use std::collections::HashMap;

pub fn out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn out_quint(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

pub fn out_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2.0f32.powf(-10.0 * t)
    }
}

pub fn out_back(t: f32, overshoot: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c3 = overshoot + 1.0;
    let p = t - 1.0;
    1.0 + c3 * p.powi(3) + overshoot * p.powi(2)
}

pub fn in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn in_out_sine(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    -(std::f32::consts::PI * t).cos() * 0.5 + 0.5
}

#[derive(Default)]
pub struct AnimBank {
    values: HashMap<Id, f32>,
    any_active: bool,
}

impl AnimBank {
    pub fn begin_frame(&mut self) {
        self.any_active = false;
    }

    pub fn end_frame(&self, ctx: &Context) {
        if self.any_active {
            ctx.request_repaint();
        }
    }

    /// Smoothly approaches `target` using an exponential decay calibrated to `duration_secs`
    /// (independent of frame rate, 60Hz or 144Hz+).
    pub fn animate(&mut self, id: Id, target: f32, dt: f32, duration_secs: f32) -> f32 {
        let cur = *self.values.entry(id).or_insert(target);
        if (cur - target).abs() < 0.001 {
            self.values.insert(id, target);
            return target;
        }
        let speed = 6.5 / duration_secs.max(0.02);
        let factor = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();
        let next = cur + (target - cur) * factor;
        self.values.insert(id, next);
        self.any_active = true;
        next
    }

    /// Linearly advances a 0..1 progress value over `duration_secs` (ideal for shaped easings).
    pub fn animate_linear(&mut self, id: Id, target: f32, dt: f32, duration_secs: f32) -> f32 {
        let cur = *self.values.entry(id).or_insert(target);
        if (cur - target).abs() < 0.001 {
            self.values.insert(id, target);
            return target;
        }
        let step = dt.clamp(0.001, 0.05) / duration_secs.max(0.02);
        let next = if target > cur {
            (cur + step).min(target)
        } else {
            (cur - step).max(target)
        };
        self.values.insert(id, next);
        if (next - target).abs() >= 0.001 {
            self.any_active = true;
        }
        next
    }

    pub fn set(&mut self, id: Id, value: f32) {
        self.values.insert(id, value);
    }

    pub fn get(&self, id: Id) -> Option<f32> {
        self.values.get(&id).copied()
    }

    pub fn mark_active(&mut self) {
        self.any_active = true;
    }
}
