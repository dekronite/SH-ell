//! Card geometry of the "classic" style as a continuous function of the scroll
//! position, so sizes and offsets follow one number. No drawing, no input.

use crate::config::Layout;

#[derive(Clone, Copy)]
pub struct Geometry {
    pub card_w: f32,
    pub card_h: f32,
    /// Horizontal shear per pixel of height.
    pub skew: f32,
}

impl Geometry {
    pub fn new(l: &Layout) -> Self {
        Self { card_w: l.card_width, card_h: l.card_height, skew: l.skew }
    }

    /// The upright image behind each sheared card window.
    pub fn image(&self) -> (f32, f32) {
        let h = self.card_h + 30.0;
        (self.card_w * 1.5 + h * self.skew.abs() + 50.0, h)
    }

    /// Horizontal travel of a side card when scrolling by one.
    pub fn pitch(&self) -> f32 {
        self.card_w * 0.48
    }

    fn whole(&self, dist: usize) -> (f32, f32) {
        if dist == 0 {
            return (self.card_w * 1.5 + 4.0, self.card_h + 30.0);
        }
        let steps = dist.min(6) as i32 - 1;
        (self.pitch() * 0.88f32.powi(steps).max(0.58), self.card_h * 0.90f32.powi(steps).max(0.62))
    }

    /// Cell size of a card `dist` positions from the focus.
    pub fn size(&self, dist: f32) -> (f32, f32) {
        let lo = dist.floor();
        let t = dist - lo;
        let (a, b) = (self.whole(lo as usize), self.whole(lo as usize + 1));
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }

    /// Calls `place(index, left, width, height)` with `left` measured from the
    /// focus point. `presence` shrinks a card that is being removed.
    pub fn place(
        &self,
        count: usize,
        pos: f32,
        presence: impl Fn(usize) -> f32,
        mut place: impl FnMut(usize, f32, f32, f32),
    ) {
        if count == 0 {
            return;
        }
        let cell = |i: usize| {
            let (w, h) = self.size((i as f32 - pos).abs());
            (w * presence(i), h)
        };
        let clamped = pos.clamp(0.0, (count - 1) as f32);
        let (lo, frac) = (clamped.floor() as usize, clamped.fract());
        let before: f32 = (0..lo).map(|i| cell(i).0).sum();
        let mut focus = before + cell(lo).0 / 2.0;
        if frac > 0.0 {
            focus += (cell(lo).0 + cell(lo + 1).0) / 2.0 * frac;
        }
        // Rubber band beyond either end.
        focus += (pos - clamped) * self.pitch();
        let mut left = -focus;
        for i in 0..count {
            let (w, h) = cell(i);
            place(i, left, w, h);
            left += w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g() -> Geometry {
        Geometry::new(&Layout::default())
    }

    fn lefts(pos: f32) -> Vec<f32> {
        let mut v = Vec::new();
        g().place(5, pos, |_| 1.0, |_, x, _, _| v.push(x));
        v
    }

    #[test]
    fn matches_upstream_sizes() {
        assert_eq!(g().size(0.0), (604.0, 450.0));
        assert_eq!(g().size(1.0), (192.0, 420.0));
        assert_eq!(g().size(2.0).1, 378.0);
    }

    #[test]
    fn focus_is_centred_and_motion_is_continuous() {
        assert_eq!(lefts(0.0)[0], -302.0);
        assert_eq!(lefts(1.0)[1], -302.0);
        for k in 0..400 {
            let (a, b) = (lefts(k as f32 / 100.0), lefts((k + 1) as f32 / 100.0));
            assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 12.0), "jump at {k}");
        }
    }
}
