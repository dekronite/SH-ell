//! GPU thumbnails: loaded when a card comes near the screen, freed once it leaves.

use crate::gfx::paint::{Painter, Tex, upload_pixels};
use crate::thumbs::{self, Done, Job, Pool, Source, Spec};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub struct Slot {
    pub tex: Option<Tex>,
    /// For the fade-in.
    pub since: Instant,
    pub failed: bool,
}

pub struct Textures {
    pub spec: Spec,
    pub pool: Option<Pool>,
    pub slots: HashMap<String, Slot>,
}

impl Textures {
    pub fn new() -> Self {
        Self { spec: Spec { w: 808, h: 450, compact: true }, pool: None, slots: HashMap::new() }
    }

    fn upload(&self, painter: &Painter, data: &[u8]) -> Tex {
        upload_pixels(&painter.gl, self.spec.w, self.spec.h, self.spec.compact, data)
    }

    /// `now_if_cached` loads a cache hit on the spot, so the first frame is complete.
    pub fn request(
        &mut self,
        key: &str,
        source: impl FnOnce() -> Source,
        painter: &Painter,
        now_if_cached: bool,
    ) {
        if self.slots.contains_key(key) {
            return;
        }
        let tex = now_if_cached
            .then(|| thumbs::cached(key, self.spec))
            .flatten()
            .map(|d| self.upload(painter, &d));
        if tex.is_none() {
            let Some(pool) = &self.pool else { return };
            pool.push(Job { key: key.to_owned(), source: source(), pixels: true });
        }
        let now = Instant::now();
        // Cached on first frame: already visible, no fade.
        let since = if tex.is_some() { now - std::time::Duration::from_secs(1) } else { now };
        self.slots.insert(key.to_owned(), Slot { tex, since, failed: false });
    }

    pub fn done(&mut self, d: &Done, painter: Option<&Painter>) {
        if d.indexing {
            return;
        }
        let tex = match (&d.pixels, painter) {
            (Some(data), Some(p)) => Some(self.upload(p, data)),
            _ => None,
        };
        match self.slots.get_mut(&d.key) {
            Some(slot) => {
                slot.failed = !d.ok;
                if tex.is_some() {
                    slot.tex = tex;
                    slot.since = Instant::now();
                }
            }
            // Scrolled away while decoding.
            None => {
                if let (Some(t), Some(p)) = (tex, painter) {
                    p.delete(t);
                }
            }
        }
    }

    pub fn evict(&mut self, painter: &Painter, wanted: &HashSet<String>) {
        if let Some(pool) = &self.pool {
            for key in pool.cancel_except(wanted) {
                self.slots.remove(&key);
            }
        }
        // A little slack so scrolling back and forth does not reload.
        if self.slots.len() <= wanted.len() + 4 {
            return;
        }
        self.slots.retain(|key, slot| {
            let keep = wanted.contains(key) || slot.failed || slot.tex.is_none();
            if let (false, Some(t)) = (keep, slot.tex) {
                painter.delete(t);
            }
            keep
        });
    }
}
