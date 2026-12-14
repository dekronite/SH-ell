//! Frame-rate independent motion. Everything that moves follows a critically
//! damped spring, so retargeting mid-flight keeps its velocity and never jerks.

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl Spring {
    pub fn new(v: f32) -> Self {
        Self { value: v, velocity: 0.0, target: v }
    }

    pub fn snap(&mut self, v: f32) {
        *self = Self::new(v);
    }

    /// Advances by `dt` seconds; `omega` is stiffness (bigger is faster).
    /// Returns true while still moving.
    pub fn step(&mut self, dt: f32, omega: f32) -> bool {
        let d = self.value - self.target;
        if d.abs() < 0.001 && self.velocity.abs() < 0.01 {
            self.snap(self.target);
            return false;
        }
        let decay = (-omega * dt).exp();
        let k = (self.velocity + omega * d) * dt;
        self.value = self.target + (d + k) * decay;
        self.velocity = (self.velocity - omega * k) * decay;
        true
    }
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_without_overshoot_at_any_frame_rate() {
        for hz in [30.0, 60.0, 240.0] {
            let mut s = Spring::new(0.0);
            s.target = 10.0;
            let mut frames = 0;
            while s.step(1.0 / hz, 20.0) {
                assert!(s.value <= 10.001);
                frames += 1;
            }
            assert!((frames as f32 / hz) < 0.8);
            assert_eq!(s.value, 10.0);
        }
    }
}
