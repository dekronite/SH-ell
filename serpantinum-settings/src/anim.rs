use egui::{Context, Id};
use std::collections::HashMap;
pub fn out_cubic(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); 1.0 - (1.0 - t).powi(3) }
pub fn out_expo(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); if t >= 1.0 { 1.0 } else { 1.0 - 2.0_f32.powf(-10.0 * t) } }
pub fn out_back(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); let c1 = 1.70158_f32; let c3 = c1 + 1.0; 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2) }
#[derive(Default)]
pub struct AnimBank { values: HashMap<Id, f32>, active: bool }
impl AnimBank {
    pub fn animate_linear(&mut self, id: Id, target: f32, dt: f32, duration_sec: f32) -> f32 {
        let cur = *self.values.entry(id).or_insert(target);
        if (cur - target).abs() < 0.0005 || duration_sec <= 0.0 { self.values.insert(id, target); return target; }
        self.active = true;
        let step = (dt / duration_sec).clamp(0.0, 1.0);
        let next = if cur < target { (cur + step).min(target) } else { (cur - step).max(target) };
        self.values.insert(id, next);
        next
    }
    pub fn trigger(&mut self, id: Id, start: f32) { self.values.insert(id, start); self.active = true; }
    pub fn request_repaint_if_active(&mut self, ctx: &Context) { if self.active { self.active = false; ctx.request_repaint(); } }
}
