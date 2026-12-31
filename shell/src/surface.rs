//! Wayland glue: one layer surface per bar, two for an open popup.

use crate::bar::{self, Action, Anims, Data, View};
use crate::config::{Config, Edge, Style};
use crate::draw::{self, Canvas, Fonts, Rect, sdf};
use crate::skyline::{Press, Skyline};
use crate::{Msg, ipc, process, sources, time, wallpaper, wm};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{self, timer::{TimeoutAction, Timer}},
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{
            AxisScroll, BTN_LEFT, CursorIcon, PointerEvent, PointerEventKind, PointerHandler,
            ThemeSpec, ThemedPointer,
        },
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, QueueHandle,
    globals::{GlobalList, registry_queue_init},
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};
use wayland_protocols::{
    ext::background_effect::v1::client::{
        ext_background_effect_manager_v1::{self, ExtBackgroundEffectManagerV1},
        ext_background_effect_surface_v1::{self, ExtBackgroundEffectSurfaceV1},
    },
    wp::viewporter::client::{
        wp_viewport::{self, WpViewport},
        wp_viewporter::{self, WpViewporter},
    },
};

/// For protocol objects whose events are not needed.
struct Quiet;

macro_rules! quiet {
    ($($object:ty => $event:ty),*) => {$(
        impl<D> Dispatch2<$object, D> for Quiet {
            fn event(&self, _: &mut D, _: &$object, _: $event, _: &Connection, _: &QueueHandle<D>) {}
        }
    )*};
}
quiet!(
    ExtBackgroundEffectManagerV1 => ext_background_effect_manager_v1::Event,
    ExtBackgroundEffectSurfaceV1 => ext_background_effect_surface_v1::Event,
    WpViewporter => wp_viewporter::Event,
    WpViewport => wp_viewport::Event
);

/// A layer surface with its state.
struct Panel {
    layer: LayerSurface,
    blur: Option<ExtBackgroundEffectSurfaceV1>,
    viewport: Option<WpViewport>,
    size: (i32, i32),
    scale: i32,
    configured: bool,
    dirty: bool,
    waiting: bool,
}

impl Panel {
    fn new(layer: LayerSurface) -> Panel {
        Panel { layer, blur: None, viewport: None, size: (0, 0), scale: 1, configured: false, dirty: false, waiting: false }
    }

    fn is(&self, s: &wl_surface::WlSurface) -> bool {
        self.layer.wl_surface() == s
    }

    fn ready(&self) -> bool {
        self.configured && self.dirty && !self.waiting
    }

    /// Blurs behind `shape`, given as a distance function over `bounds`.
    fn set_blur(&self, compositor: &CompositorState, bounds: Rect, shape: impl Fn(f32, f32) -> f32) {
        let Some(blur) = &self.blur else { return };
        let Ok(region) = Region::new(compositor) else { return };
        // regions are rectangles: build the outline row by row
        for y in bounds.y as i32..(bounds.y + bounds.h) as i32 {
            let mut start = None;
            for x in bounds.x as i32..=(bounds.x + bounds.w) as i32 {
                let inside = x < (bounds.x + bounds.w) as i32 && shape(x as f32 + 0.5, y as f32 + 0.5) < 0.0;
                match (inside, start) {
                    (true, None) => start = Some(x),
                    (false, Some(from)) => {
                        region.add(from, y, x - from, 1);
                        start = None;
                    }
                    _ => {}
                }
            }
        }
        blur.set_blur_region(Some(region.wl_region()));
    }

    fn present(
        &mut self,
        pool: &mut SlotPool,
        fonts: &Fonts,
        qh: &QueueHandle<Shell>,
        paint: impl FnOnce(&mut Canvas) -> bool,
    ) {
        let (w, h) = (self.size.0 * self.scale, self.size.1 * self.scale);
        let Ok((buffer, data)) = pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) else {
            eprintln!("sh-ell: cannot allocate a buffer");
            return;
        };
        data.fill(0);
        let animate = paint(&mut Canvas { data, width: w, height: h, scale: self.scale as f32, fonts, offset: (0.0, 0.0) });
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.damage_buffer(0, 0, w, h);
        if animate {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        if buffer.attach_to(surface).is_ok() {
            self.waiting = animate;
            self.dirty = animate;
            self.layer.commit();
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(b) = self.blur.take() {
            b.destroy();
        }
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
    }
}

struct Bar {
    panel: Panel,
    output: wl_output::WlOutput,
    name: String,
    hits: Vec<(Rect, Action)>,
    hover: (f32, f32),
    anims: Anims,
    drawn: Instant,
}

struct Popup {
    /// covers the rest of the screen, to close on a click outside
    catcher: Panel,
    panel: Panel,
    skyline: Skyline,
    output: String,
    hits: Vec<(Rect, Press)>,
    hover: (f32, f32),
    max_width: f32,
    scroll: f32,
    opened: Instant,
    closing: Option<Instant>,
}

const SLIDE: f32 = 0.18;

impl Popup {
    /// 0 is hidden in the bar, 1 fully out.
    fn progress(&self) -> f32 {
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        match self.closing {
            Some(t) => 1.0 - ease(t.elapsed().as_secs_f32() / SLIDE),
            None => ease(self.opened.elapsed().as_secs_f32() / SLIDE),
        }
    }

    fn moving(&self) -> bool {
        self.closing.unwrap_or(self.opened).elapsed().as_secs_f32() < SLIDE
    }
}

struct Shell {
    cfg: Config,
    data: Data,
    fonts: Fonts,
    bars: Vec<Bar>,
    popup: Option<Popup>,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    compositor: CompositorState,
    layers: LayerShell,
    effects: Option<ExtBackgroundEffectManagerV1>,
    viewporter: Option<WpViewporter>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<ThemedPointer>,
    cursor: Option<CursorIcon>,
    handle: calloop::LoopHandle<'static, Shell>,
    qh: QueueHandle<Shell>,
    tx: calloop::channel::Sender<Msg>,
    /// sources already running
    started: [bool; 3],
    ticks: u64,
    exit: bool,
}

impl Shell {
    /// Starts what the configured widgets need.
    fn start_sources(&mut self) {
        if self.cfg.has("volume") && !self.started[0] {
            self.started[0] = true;
            sources::audio(self.tx.clone());
        }
        if self.cfg.has("media") && !self.started[1] {
            self.started[1] = true;
            sources::media(self.tx.clone());
        }
        if self.cfg.has("gpu") && !self.started[2] {
            self.started[2] = true;
            if !self.data.stats.read_gpu() {
                sources::nvidia(self.tx.clone());
            }
        }
        self.data.stats.read();
    }

    fn redraw(&mut self) {
        self.bars.iter_mut().for_each(|b| b.panel.dirty = true);
    }

    fn add_bar(&mut self, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        let cfg = &self.cfg;
        let vertical = cfg.edge.vertical();
        let overhang = cfg.shadow.max(if cfg.style == Style::Concave { cfg.radius } else { 0.0 });
        let thick = (cfg.thickness + overhang) as u32;
        let (sw, sh) = info.logical_size.unwrap_or((1920, 1080));
        // shortens the bar along its edge when length < 1
        let screen = if vertical { sh } else { sw } as f32;
        let inset = (cfg.side_margin + screen * (1.0 - cfg.length) / 2.0).round() as i32;
        let edge = cfg.edge_margin as i32;

        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layers.create_layer_surface(&self.qh, surface, Layer::Top, Some("sh-ell-bar"), Some(&output));
        layer.set_anchor(match cfg.edge {
            Edge::Top => Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            Edge::Bottom => Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            Edge::Left => Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM,
            Edge::Right => Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM,
        });
        match cfg.edge {
            Edge::Top => layer.set_margin(edge, inset, 0, inset),
            Edge::Bottom => layer.set_margin(0, inset, edge, inset),
            Edge::Left => layer.set_margin(inset, 0, inset, edge),
            Edge::Right => layer.set_margin(inset, edge, inset, 0),
        }
        if vertical {
            layer.set_size(thick, 0);
        } else {
            layer.set_size(0, thick);
        }
        layer.set_exclusive_zone(cfg.thickness as i32);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        let mut panel = Panel::new(layer);
        panel.scale = info.scale_factor.max(1);
        if cfg.blur {
            panel.blur = self.effects.as_ref().map(|m| m.get_background_effect(panel.layer.wl_surface(), &self.qh, Quiet));
        }
        panel.layer.commit();
        self.bars.push(Bar {
            panel,
            output,
            name: info.name.unwrap_or_default(),
            hits: Vec::new(),
            hover: (-1.0, -1.0),
            anims: Anims::default(),
            drawn: Instant::now(),
        });
    }

    fn reload(&mut self) {
        let Some(cfg) = Config::load() else { return };
        // other files in the directory are watched too
        if cfg.source == self.cfg.source {
            return;
        }
        self.popup = None;
        if cfg.font_family != self.fonts.family {
            self.fonts = Fonts::new(&cfg.font_family);
        }
        self.cfg = cfg;
        self.bars.clear();
        let outputs: Vec<_> = self.outputs.outputs().collect();
        for output in outputs {
            self.add_bar(output);
        }
        self.start_sources();
    }

    fn toggle_skyline(&mut self, output: Option<String>) {
        if let Some(popup) = &mut self.popup {
            if popup.closing.is_none() {
                popup.closing = Some(Instant::now());
                popup.panel.dirty = true;
                return;
            }
            self.popup = None;
        }
        // the monitor in use, unless one was clicked
        let wanted = output.unwrap_or_else(|| self.data.wm.focused_output.clone());
        let bar = self.bars.iter().find(|b| b.name == wanted).or_else(|| self.bars.first());
        let Some(bar) = bar else { return };
        let (name, output, scale) = (bar.name.clone(), bar.output.clone(), bar.panel.scale);
        let screen = self.outputs.info(&output).and_then(|i| i.logical_size).unwrap_or((1920, 1080));
        let cfg = &self.cfg;
        let depth = (cfg.thickness + cfg.edge_margin) as i32;
        let (across_x, across_y) = if cfg.edge.vertical() { (depth, 0) } else { (0, depth) };
        let max_width = (screen.0 - across_x - 16) as f32;
        let (w, h) = Skyline::size(max_width);
        let h = h.min((screen.1 - across_y - 16) as f32);

        let surface = self.compositor.create_surface(&self.qh);
        let catch = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some("sh-ell-catcher"), Some(&output));
        catch.set_anchor(Anchor::all());
        // zone 0 keeps it off the bar, which stays clickable
        catch.set_exclusive_zone(0);
        let mut catcher = Panel::new(catch);
        catcher.viewport = self.viewporter.as_ref().map(|v| v.get_viewport(catcher.layer.wl_surface(), &self.qh, Quiet));
        catcher.layer.commit();

        // anchored to the bar's edge only, so the compositor centres it on the bar
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some("sh-ell-popup"), Some(&output));
        layer.set_anchor(match cfg.edge {
            Edge::Top => Anchor::TOP,
            Edge::Bottom => Anchor::BOTTOM,
            Edge::Left => Anchor::LEFT,
            Edge::Right => Anchor::RIGHT,
        });
        match cfg.edge {
            Edge::Top => layer.set_margin(depth, 0, 0, 0),
            Edge::Bottom => layer.set_margin(0, 0, depth, 0),
            Edge::Left => layer.set_margin(0, 0, 0, depth),
            Edge::Right => layer.set_margin(0, depth, 0, 0),
        }
        layer.set_size(w as u32, h as u32);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        let mut panel = Panel::new(layer);
        panel.scale = scale;
        if cfg.blur {
            panel.blur = self.effects.as_ref().map(|m| m.get_background_effect(panel.layer.wl_surface(), &self.qh, Quiet));
        }
        panel.layer.commit();

        self.popup = Some(Popup {
            catcher,
            panel,
            skyline: Skyline::new(),
            output: name,
            hits: Vec::new(),
            hover: (-1.0, -1.0),
            max_width,
            scroll: 0.0,
            opened: Instant::now(),
            closing: None,
        });
        sources::weather(self.tx.clone());
        self.redraw();
    }

    fn close_popup(&mut self) {
        if self.popup.as_ref().is_some_and(|p| p.closing.is_none()) {
            self.toggle_skyline(None);
            self.redraw();
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Command(command) => {
                let words: Vec<&str> = command.split('\t').collect();
                match words.as_slice() {
                    ["skyline", "toggle"] => self.toggle_skyline(None),
                    ["wallpaper", "open"] => process::run(&["wallpaper-switcher"]),
                    ["wallpaper", "next"] => process::run(&["wallpaper-switcher", "random"]),
                    ["wallpaper", "set", path] => process::run(&["wallpaper-switcher", "set", *path]),
                    ["ipc", "reload-config"] => self.reload(),
                    _ => eprintln!("sh-ell: unknown command"),
                }
                return;
            }
            Msg::Config => return self.reload(),
            Msg::Wm(state) => {
                self.data.wm = state;
                // a popup holds the keyboard, so close it when another monitor is used
                let focused = &self.data.wm.focused_output;
                if self.popup.as_ref().is_some_and(|p| !focused.is_empty() && &p.output != focused) {
                    self.close_popup();
                }
            }
            Msg::Gpu(t) => self.data.stats.gpu = Some(t),
            Msg::Volume(v) => self.data.volume = v,
            Msg::Media(m) => self.data.media = m,
            Msg::Weather(w) => {
                if let Some(p) = &mut self.popup {
                    p.skyline.read(w);
                    p.panel.dirty = true;
                }
                return;
            }
        }
        self.redraw();
    }

    /// Once a second: clocks, and the usage figures every third time.
    fn tick(&mut self) {
        self.ticks += 1;
        let stats = ["cpu", "ram", "gpu"].iter().any(|k| self.cfg.has(k));
        let seconds = self.cfg.widgets().any(|w| {
            w.text("format").is_some_and(|f| f.contains('s'))
                || w.text("verticalFormat").is_some_and(|f| f.contains('s'))
        });
        if stats && self.ticks % 3 == 0 {
            self.data.stats.read();
            if self.cfg.has("gpu") {
                self.data.stats.read_gpu();
            }
            self.redraw();
        }
        if seconds || time::now().second == 0 {
            self.redraw();
        }
        if let Some(p) = &mut self.popup {
            p.panel.dirty = true;
            if p.skyline.refresh_due() {
                p.skyline.asked = Instant::now();
                sources::weather(self.tx.clone());
            }
        }
    }

    fn render(&mut self) {
        if self.popup.as_ref().is_some_and(|p| p.closing.is_some() && !p.moving()) {
            self.popup = None;
            self.redraw();
        }
        let popup_output = self.popup.as_ref().filter(|p| p.closing.is_none()).map(|p| p.output.clone());
        for bar in self.bars.iter_mut().filter(|b| b.panel.ready()) {
            let (w, h) = (bar.panel.size.0 as f32, bar.panel.size.1 as f32);
            let cfg = &self.cfg;
            let body = bar::body(cfg, w, h);
            let all = Rect::new(0.0, 0.0, w, h);
            bar.panel.set_blur(&self.compositor, all, |x, y| bar::outline(cfg, body, x, y));
            if let Ok(input) = Region::new(&self.compositor) {
                input.add(body.x as i32, body.y as i32, body.w as i32, body.h as i32);
                bar.panel.layer.wl_surface().set_input_region(Some(input.wl_region()));
            }
            // ease at the same speed whatever the frame rate
            let elapsed = bar.drawn.elapsed().as_secs_f32().min(0.05);
            bar.drawn = Instant::now();
            bar.anims.step = 1.0 - (-elapsed * 18.0).exp();
            bar.anims.busy = false;
            let view = View {
                cfg,
                data: &self.data,
                output: &bar.name,
                hover: bar.hover,
                popup_open: popup_output.as_deref() == Some(bar.name.as_str()),
            };
            let anims = &mut bar.anims;
            let hits = &mut bar.hits;
            bar.panel.present(&mut self.pool, &self.fonts, &self.qh, |c| {
                *hits = bar::draw(c, &view, w, h, anims);
                anims.busy
            });
        }

        let Some(p) = &mut self.popup else { return };
        if p.catcher.configured && p.catcher.dirty {
            // one transparent pixel, stretched over the screen where possible
            let size = p.catcher.size;
            if let Some(v) = &p.catcher.viewport {
                v.set_destination(size.0, size.1);
                p.catcher.size = (1, 1);
                p.catcher.scale = 1;
            }
            p.catcher.present(&mut self.pool, &self.fonts, &self.qh, |_| false);
            p.catcher.size = size;
        }
        if p.panel.ready() {
            let cfg = &self.cfg;
            let (w, h) = (p.panel.size.0 as f32, p.panel.size.1 as f32);
            let progress = p.progress();
            let hidden = 1.0 - progress;
            let offset = match cfg.edge {
                Edge::Top => (0.0, -h * hidden),
                Edge::Bottom => (0.0, h * hidden),
                Edge::Left => (-w * hidden, 0.0),
                Edge::Right => (w * hidden, 0.0),
            };
            let r = cfg.radius.max(12.0);
            // square where it meets the bar
            let radii = match cfg.edge {
                Edge::Top => [0.0, 0.0, r, r],
                Edge::Bottom => [r, r, 0.0, 0.0],
                Edge::Left => [0.0, r, r, 0.0],
                Edge::Right => [r, 0.0, 0.0, r],
            };
            let card = Rect::new(0.0, 0.0, w, h);
            p.panel.set_blur(&self.compositor, card, |x, y| sdf(card, radii, x - offset.0, y - offset.1));
            let (size, max_width, hover, scroll) = (cfg.font_size, p.max_width, p.hover, p.scroll);
            let moving = p.moving();
            let skyline = &p.skyline;
            let hits = &mut p.hits;
            p.panel.present(&mut self.pool, &self.fonts, &self.qh, |c| {
                c.offset = offset;
                let k = c.scale;
                // a little more solid than the bar, for reading over windows
                let alpha = (cfg.opacity + 0.25).min(0.92);
                c.paint(card, draw::BG.alpha(alpha), |x, y| 0.5 - sdf(card, radii, x, y) * k);
                *hits = skyline.draw(c, size, max_width, hover, scroll);
                if cfg.border > 0.0 {
                    c.paint(card, draw::EDGE, |x, y| {
                        let d = sdf(card, radii, x, y) * k;
                        (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - cfg.border * k).clamp(0.0, 1.0)
                    });
                }
                moving
            });
        }
    }

    fn action(&mut self, action: Action, output: String) {
        match action {
            Action::Workspace(id) => wm::focus_workspace(id),
            Action::Launch(command) => process::run(&command),
            Action::Settings => {
                self.close_popup();
                process::run(&["sh", "-c", "pkill -x sh-ell-settings || sh-ell-settings"]);
            }
            Action::Skyline => {
                self.toggle_skyline(Some(output));
                self.redraw();
            }
            Action::PlayPause => process::run(&["playerctl", "play-pause"]),
            Action::Mute => process::run(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]),
        }
    }

    fn click(&mut self, surface: &wl_surface::WlSurface, x: f32, y: f32) {
        if let Some(bar) = self.bars.iter().find(|b| b.panel.is(surface)) {
            let hit = bar.hits.iter().find(|h| h.0.has(x, y)).map(|h| h.1.clone());
            let output = bar.name.clone();
            match hit {
                Some(action) => self.action(action, output),
                None => self.close_popup(),
            }
        } else if let Some(p) = &mut self.popup {
            if p.catcher.is(surface) {
                self.close_popup();
            } else if let Some(press) = p.hits.iter().find(|h| h.0.has(x, y)).map(|h| h.1) {
                p.skyline.press(press);
                p.panel.dirty = true;
            }
        }
    }

    fn wheel(&mut self, surface: &wl_surface::WlSurface, x: f32, y: f32, notches: f32) {
        if let Some(bar) = self.bars.iter().find(|b| b.panel.is(surface)) {
            if bar.hits.iter().any(|h| h.1 == Action::Mute && h.0.has(x, y)) {
                let step = if notches < 0.0 { "5%+" } else { "5%-" };
                process::run(&["wpctl", "set-volume", "-l", "1", "@DEFAULT_AUDIO_SINK@", step]);
            }
        } else if let Some(p) = &mut self.popup
            && p.panel.is(surface)
        {
            // only needed where the panel is taller than the screen
            let max = (Skyline::size(p.max_width).1 - p.panel.size.1 as f32).max(0.0);
            p.scroll = (p.scroll + notches * 40.0).clamp(0.0, max);
            p.panel.dirty = true;
        }
    }

    fn hover(&mut self, surface: &wl_surface::WlSurface, at: (f32, f32)) -> bool {
        if let Some(bar) = self.bars.iter_mut().find(|b| b.panel.is(surface)) {
            let over = |p: (f32, f32)| bar.hits.iter().position(|h| h.0.has(p.0, p.1));
            let (before, after) = (over(bar.hover), over(at));
            bar.hover = at;
            bar.panel.dirty |= before != after;
            after.is_some()
        } else if let Some(p) = self.popup.as_mut().filter(|p| p.panel.is(surface)) {
            let over = |q: (f32, f32)| p.hits.iter().position(|h| h.0.has(q.0, q.1));
            let (before, after) = (over(p.hover), over(at));
            p.hover = at;
            p.panel.dirty |= before != after;
            after.is_some()
        } else {
            false
        }
    }

    fn panel_mut(&mut self, surface: &wl_surface::WlSurface) -> Option<&mut Panel> {
        if let Some(bar) = self.bars.iter_mut().find(|b| b.panel.is(surface)) {
            return Some(&mut bar.panel);
        }
        let p = self.popup.as_mut()?;
        if p.panel.is(surface) {
            Some(&mut p.panel)
        } else if p.catcher.is(surface) {
            Some(&mut p.catcher)
        } else {
            None
        }
    }

    fn key(&mut self, event: KeyEvent) {
        let name = event.keysym.name().map_or("", |n| n.strip_prefix("XK_").unwrap_or(n));
        let Some(p) = &mut self.popup else { return };
        if p.skyline.key(name) {
            self.close_popup();
        } else {
            p.panel.dirty = true;
        }
    }
}

fn optional<I>(globals: &GlobalList, qh: &QueueHandle<Shell>) -> Option<I>
where
    I: wayland_client::Proxy + 'static,
    Shell: wayland_client::Dispatch<I, Quiet>,
{
    globals.bind(qh, 1..=1, Quiet).ok()
}

pub fn run() -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let mut event_loop: calloop::EventLoop<'static, Shell> =
        calloop::EventLoop::try_new().map_err(|x| e(&x))?;
    let handle = event_loop.handle();
    let (tx, rx) = calloop::channel::channel::<Msg>();
    if !ipc::listen(tx.clone()) {
        return Err("already running".into());
    }

    let conn = Connection::connect_to_env().map_err(|x| e(&x))?;
    let (globals, queue) = registry_queue_init::<Shell>(&conn).map_err(|x| e(&x))?;
    let qh = queue.handle();
    let shm = Shm::bind(&globals, &qh).map_err(|x| e(&x))?;
    let cfg = Config::load().unwrap_or_else(|| Config::from(&serde_json::Value::Null));

    let mut shell = Shell {
        fonts: Fonts::new(&cfg.font_family),
        cfg,
        data: Data::default(),
        bars: Vec::new(),
        popup: None,
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        pool: SlotPool::new(4096, &shm).map_err(|x| e(&x))?,
        shm,
        compositor: CompositorState::bind(&globals, &qh).map_err(|x| e(&x))?,
        layers: LayerShell::bind(&globals, &qh).map_err(|_| "compositor lacks wlr-layer-shell")?,
        effects: optional(&globals, &qh),
        viewporter: optional(&globals, &qh),
        keyboard: None,
        pointer: None,
        cursor: None,
        handle: handle.clone(),
        qh: qh.clone(),
        tx: tx.clone(),
        started: [false; 3],
        ticks: 0,
        exit: false,
    };

    wallpaper::start();
    sources::config(tx.clone());
    wm::watch(tx);
    shell.start_sources();

    handle
        .insert_source(rx, |event, _, shell: &mut Shell| {
            if let calloop::channel::Event::Msg(msg) = event {
                shell.handle(msg);
            }
        })
        .map_err(|x| e(&x))?;
    handle
        .insert_source(Timer::immediate(), |_, _, shell: &mut Shell| {
            shell.tick();
            // wake just after each second starts
            let past = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_millis() as u64);
            TimeoutAction::ToDuration(Duration::from_millis(1005 - past))
        })
        .map_err(|x| e(&x))?;
    WaylandSource::new(conn.clone(), queue).insert(handle).map_err(|x| e(&x))?;

    while !shell.exit {
        // while closing, finish even if no more frames arrive
        let timeout = shell.popup.as_ref().filter(|p| p.closing.is_some()).map(|_| Duration::from_millis(50));
        event_loop.dispatch(timeout, &mut shell).map_err(|x| e(&x))?;
        shell.render();
    }
    Ok(())
}

impl CompositorHandler for Shell {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &wl_surface::WlSurface, scale: i32) {
        if let Some(p) = self.panel_mut(s) {
            p.scale = scale.max(1);
            p.dirty = true;
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &wl_surface::WlSurface, _: u32) {
        if let Some(p) = self.panel_mut(s) {
            p.waiting = false;
            p.dirty = true;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl LayerShellHandler for Shell {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        let surface = layer.wl_surface();
        self.bars.retain(|b| !b.panel.is(surface));
        if self.popup.as_ref().is_some_and(|p| p.panel.is(surface) || p.catcher.is(surface)) {
            self.popup = None;
        }
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        if let Some(p) = self.panel_mut(layer.wl_surface()) {
            p.size = (c.new_size.0.max(1) as i32, c.new_size.1.max(1) as i32);
            p.configured = true;
            p.dirty = true;
            p.waiting = false;
        }
    }
}

impl SeatHandler for Shell {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|s: &mut Shell, _: &wl_keyboard::WlKeyboard, ev| s.key(ev));
            self.keyboard = self
                .seats
                .get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat)
                .ok();
        }
        if cap == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            self.pointer = self
                .seats
                .get_pointer_with_theme::<Shell, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::System)
                .ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if cap == Capability::Pointer {
            self.pointer = None;
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for Shell {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, ev: KeyEvent) {
        self.key(ev);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, ev: KeyEvent) {
        self.key(ev);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: RawModifiers, _: u32) {}
}

impl PointerHandler for Shell {
    fn pointer_frame(&mut self, conn: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for e in events {
            let (x, y) = (e.position.0 as f32, e.position.1 as f32);
            let mut over = None;
            match e.kind {
                PointerEventKind::Enter { .. } => {
                    self.cursor = None;
                    over = Some(self.hover(&e.surface, (x, y)));
                }
                PointerEventKind::Motion { .. } => over = Some(self.hover(&e.surface, (x, y))),
                PointerEventKind::Leave { .. } => {
                    self.hover(&e.surface, (-1.0, -1.0));
                }
                PointerEventKind::Press { button: BTN_LEFT, .. } => self.click(&e.surface, x, y),
                PointerEventKind::Axis { vertical, .. } => {
                    // wheels report detents (value120); touchpads report pixels
                    let notches = |a: AxisScroll| {
                        if a.value120 != 0 { a.value120 as f32 / 120.0 } else { a.absolute as f32 / 45.0 }
                    };
                    let n = notches(vertical);
                    if n != 0.0 {
                        self.wheel(&e.surface, x, y, n);
                    }
                }
                _ => {}
            }
            if let Some(over) = over {
                let icon = if over { CursorIcon::Pointer } else { CursorIcon::Default };
                if self.cursor != Some(icon)
                    && let Some(p) = &self.pointer
                    && p.set_cursor(conn, icon).is_ok()
                {
                    self.cursor = Some(icon);
                }
            }
        }
    }
}

impl OutputHandler for Shell {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_bar(output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // the side inset of a shortened bar depends on the output's size
        if self.cfg.length < 1.0 || !self.bars.iter().any(|b| b.output == output) {
            self.bars.retain(|b| b.output != output);
            self.add_bar(output);
        }
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(name) = self.bars.iter().find(|b| b.output == output).map(|b| b.name.clone())
            && self.popup.as_ref().is_some_and(|p| p.output == name)
        {
            self.popup = None;
        }
        self.bars.retain(|b| b.output != output);
    }
}

impl ShmHandler for Shell {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(Shell);
impl ProvidesRegistryState for Shell {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
smithay_client_toolkit::delegate_dispatch2!(Shell);
