//! Asks the compositor to blur what is behind the toolbar
//! (ext-background-effect, niri 26.04 and later).

use crate::gfx::paint::Rect;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::dispatch2::Dispatch2;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, globals::GlobalList, protocol::wl_surface::WlSurface,
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{Capability, Event, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::{self, ExtBackgroundEffectSurfaceV1},
};

/// Receives the manager's capability report.
pub trait Capable {
    fn blur_available(&mut self, yes: bool);
}

pub struct Effect;

impl<D: Capable> Dispatch2<ExtBackgroundEffectManagerV1, D> for Effect {
    fn event(
        &self,
        state: &mut D,
        _: &ExtBackgroundEffectManagerV1,
        event: Event,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        if let Event::Capabilities { flags: WEnum::Value(flags) } = event {
            state.blur_available(flags.contains(Capability::Blur));
        }
    }
}

impl<D> Dispatch2<ExtBackgroundEffectSurfaceV1, D> for Effect {
    fn event(
        &self,
        _: &mut D,
        _: &ExtBackgroundEffectSurfaceV1,
        _: ext_background_effect_surface_v1::Event,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
    }
}

pub struct Blur {
    surface: ExtBackgroundEffectSurfaceV1,
    last: Option<[i32; 5]>,
}

impl Blur {
    pub fn new<D>(globals: &GlobalList, qh: &QueueHandle<D>, wl: &WlSurface) -> Option<Self>
    where
        D: Dispatch<ExtBackgroundEffectManagerV1, Effect>
            + Dispatch<ExtBackgroundEffectSurfaceV1, Effect>
            + 'static,
    {
        let manager: ExtBackgroundEffectManagerV1 = globals.bind(qh, 1..=1, Effect).ok()?;
        Some(Self { surface: manager.get_background_effect(wl, qh, Effect), last: None })
    }

    /// Takes effect with the next surface commit.
    pub fn set(&mut self, compositor: &CompositorState, r: Rect, radius: f32) {
        let key = [r.x, r.y, r.w, r.h, radius].map(|v| v.round() as i32);
        if self.last == Some(key) {
            return;
        }
        let Ok(region) = Region::new(compositor) else { return };
        let [x, y, w, h, radius] = key;
        let radius = radius.clamp(0, h / 2);
        // Regions are rectangles: build the rounded corners row by row.
        for row in 0..radius {
            let dy = (radius - row) as f32 - 0.5;
            let inset =
                (radius as f32 - ((radius * radius) as f32 - dy * dy).sqrt()).round() as i32;
            region.add(x + inset, y + row, w - 2 * inset, 1);
            region.add(x + inset, y + h - 1 - row, w - 2 * inset, 1);
        }
        region.add(x, y + radius, w, h - 2 * radius);
        self.surface.set_blur_region(Some(region.wl_region()));
        self.last = Some(key);
    }
}
