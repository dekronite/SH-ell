//! Wayland glue: layer surface, input, frame pacing.

use super::app::{App, Event};
use super::blur::{Blur, Capable};
use super::keys::Mods;
use super::view;
use crate::gfx::{Gpu, Window, paint::Painter, text::Text};
use crate::ipc;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{calloop, calloop_wayland_source::WaylandSource},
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
    shm::{Shm, ShmHandler},
};
use std::rc::Rc;
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface},
};

struct Picker {
    app: App,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    compositor: CompositorState,
    layer: LayerSurface,
    gpu: Rc<Gpu>,
    window: Option<Window>,
    painter: Option<Painter>,
    text: Text,
    scale: i32,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<ThemedPointer>,
    cursor: Option<CursorIcon>,
    mods: Modifiers,
    blur: Option<Blur>,
    handle: calloop::LoopHandle<'static, Picker>,
    frame_pending: bool,
    exit: bool,
    /// Prints time-to-first-frame when SERPWALL_TIMING is set.
    started: Option<Instant>,
}

impl Picker {
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let (Some(window), Some(painter)) = (&self.window, &mut self.painter) else { return };
        let now = Instant::now();
        self.app.dirty = false;
        self.gpu.make_current(window);
        let (w, h) = self.app.size;
        painter.begin(w, h, self.scale as f32);
        self.text.scale = self.scale as f32;
        let busy = view::draw(&mut self.app, painter, &mut self.text, now);
        self.app.animating = busy;
        if let Some(blur) =
            self.blur.as_mut().filter(|_| self.app.native_blur && self.app.cfg.theme.blur)
        {
            blur.set(&self.compositor, self.app.bar_rect, self.app.bar_radius);
        }
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale);
        if busy {
            surface.frame(qh, FrameCallbackData(surface.clone()));
            self.frame_pending = true;
        }
        self.gpu.swap(window);
        if let Some(t) = self.started.take() {
            eprintln!("first frame after {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
        let fade = Duration::from_secs_f32(self.app.duration(130.0));
        if self.app.closing.is_some_and(|t| t.elapsed() >= fade) {
            self.exit = true;
        }
    }

    fn resize(&mut self, qh: &QueueHandle<Self>) {
        let (w, h) = self.app.size;
        let (pw, ph) = ((w as i32) * self.scale, (h as i32) * self.scale);
        match &mut self.window {
            Some(win) => self.gpu.resize(win, pw, ph),
            None => match self.gpu.window(self.layer.wl_surface(), pw, ph) {
                Ok(win) => {
                    self.gpu.make_current(&win);
                    match Painter::new(self.gpu.gl()) {
                        Ok(p) => self.painter = Some(p),
                        Err(e) => {
                            eprintln!("serpwall: {e}");
                            self.exit = true;
                        }
                    }
                    self.window = Some(win);
                    self.app.start_workers(self.scale as f32);
                    self.app.request_backdrop();
                    self.app.opened = Instant::now();
                }
                Err(e) => {
                    eprintln!("serpwall: {e}");
                    self.exit = true;
                }
            },
        }
        self.draw(qh);
    }

    fn update_outputs(&mut self) {
        self.app.outputs =
            self.outputs.outputs().filter_map(|o| self.outputs.info(&o)?.name).collect();
        self.app.outputs.sort();
        self.app.dirty = true;
    }

    fn key(&mut self, event: KeyEvent) {
        let mods = Mods {
            ctrl: self.mods.ctrl,
            alt: self.mods.alt,
            shift: self.mods.shift,
            logo: self.mods.logo,
        };
        let name = event.keysym.name().map_or("", |n| n.strip_prefix("XK_").unwrap_or(n));
        self.app.key(name, mods, event.utf8.as_deref());
    }
}

impl Capable for Picker {
    fn blur_available(&mut self, yes: bool) {
        self.app.native_blur = yes;
        self.app.dirty = true;
    }
}

pub fn run(started: Instant) -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    // A second launch toggles the open picker shut.
    if ipc::send("picker", &ipc::Msg::Close).is_ok() {
        return Ok(());
    }
    crate::tune_allocator();
    let mut event_loop: calloop::EventLoop<'static, Picker> =
        calloop::EventLoop::try_new().map_err(|x| e(&x))?;
    let handle = event_loop.handle();
    let (tx, rx) = calloop::channel::channel::<Event>();
    let ipc_tx = tx.clone();
    let Some(socket) = ipc::listen("picker", move |m| {
        let _ = ipc_tx.send(Event::Ipc(m));
    }) else {
        return Ok(());
    };

    // Font discovery and the directory scan overlap the Wayland/EGL setup.
    let font = crate::config::Config::load().0.ui.font;
    let font_thread = std::thread::spawn(move || Text::new(font.as_deref()));
    let app = App::new(tx);

    let conn = Connection::connect_to_env().map_err(|x| e(&x))?;
    let (globals, queue) = registry_queue_init::<Picker>(&conn).map_err(|x| e(&x))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).map_err(|x| e(&x))?;
    let shell = LayerShell::bind(&globals, &qh).map_err(|_| "compositor lacks wlr-layer-shell")?;
    let surface = compositor.create_surface(&qh);
    let layer =
        shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("serpwall-picker"), None);
    layer.set_anchor(Anchor::all());
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    let blur = Blur::new(&globals, &qh, layer.wl_surface());
    layer.commit();

    let mut picker = Picker {
        app,
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        shm: Shm::bind(&globals, &qh).map_err(|x| e(&x))?,
        compositor,
        layer,
        gpu: Gpu::new(&conn)?,
        window: None,
        painter: None,
        text: font_thread.join().map_err(|_| "font loading failed")?,
        scale: 1,
        keyboard: None,
        pointer: None,
        cursor: None,
        mods: Modifiers::default(),
        blur,
        handle: handle.clone(),
        frame_pending: false,
        exit: false,
        started: std::env::var_os("SERPWALL_TIMING").map(|_| started),
    };

    handle
        .insert_source(rx, |ev, _, p: &mut Picker| {
            if let calloop::channel::Event::Msg(ev) = ev {
                if let (Some(win), Some(_)) = (&p.window, &p.painter) {
                    p.gpu.make_current(win);
                }
                p.app.handle(ev, p.painter.as_ref());
            }
        })
        .map_err(|x| e(&x))?;
    WaylandSource::new(conn.clone(), queue).insert(handle).map_err(|x| e(&x))?;

    while !picker.exit {
        // While closing, wake even if the compositor stops sending frames.
        let timeout = picker.app.closing.map(|_| Duration::from_millis(50));
        event_loop.dispatch(timeout, &mut picker).map_err(|x| e(&x))?;
        let limit =
            Duration::from_secs_f32(picker.app.duration(130.0)) + Duration::from_millis(150);
        if picker.app.closing.is_some_and(|t| t.elapsed() > limit) {
            break;
        }
        if picker.app.dirty && !picker.frame_pending {
            picker.draw(&qh);
        }
    }
    picker.app.stop_preview();
    // Unmap first so the screen is free while a pending apply finishes.
    if let (Some(w), Some(p)) = (picker.window.take(), picker.painter.take()) {
        drop(p);
        picker.gpu.destroy(w);
    }
    drop(picker.layer);
    let _ = conn.flush();
    let _ = std::fs::remove_file(socket);
    picker.app.finish();
    Ok(())
}

impl CompositorHandler for Picker {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        scale: i32,
    ) {
        self.scale = scale.max(1);
        if self.window.is_some() {
            self.resize(qh);
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, s: &wl_surface::WlSurface, _: u32) {
        if s == self.layer.wl_surface() {
            self.frame_pending = false;
            self.draw(qh);
        }
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for Picker {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = (c.new_size.0.max(1) as f32, c.new_size.1.max(1) as f32);
        self.app.size = (w, h);
        if self.window.is_none() {
            self.app.ui = self.app.cfg.ui.scale.unwrap_or((w / 1920.0).clamp(0.6, 2.0));
            // Take the output's scale now so thumbnails are made at the right size.
            let scales = self
                .outputs
                .outputs()
                .filter_map(|o| self.outputs.info(&o))
                .map(|i| i.scale_factor);
            self.scale = self.scale.max(scales.max().unwrap_or(1));
        }
        self.resize(qh);
    }
}

impl SeatHandler for Picker {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|p: &mut Picker, _: &wl_keyboard::WlKeyboard, ev| p.key(ev));
            self.keyboard = self
                .seats
                .get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat)
                .ok();
        }
        if cap == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            self.pointer = self
                .seats
                .get_pointer_with_theme::<Picker, ()>(
                    qh,
                    &seat,
                    self.shm.wl_shm(),
                    surface,
                    ThemeSpec::System,
                )
                .ok();
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        cap: Capability,
    ) {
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

impl KeyboardHandler for Picker {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        ev: KeyEvent,
    ) {
        self.key(ev);
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        ev: KeyEvent,
    ) {
        self.key(ev);
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = m;
    }
}

impl PointerHandler for Picker {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for e in events.iter().filter(|e| &e.surface == self.layer.wl_surface()) {
            let (x, y) = (e.position.0 as f32, e.position.1 as f32);
            match e.kind {
                PointerEventKind::Enter { .. } => {
                    self.cursor = None;
                    self.app.motion(x, y);
                }
                PointerEventKind::Motion { .. } => self.app.motion(x, y),
                PointerEventKind::Leave { .. } => self.app.motion(-1.0, -1.0),
                PointerEventKind::Press { button: BTN_LEFT, .. } => self.app.press(x, y),
                PointerEventKind::Release { button: BTN_LEFT, .. } => self.app.release(),
                PointerEventKind::Axis { horizontal, vertical, .. } => {
                    // Wheels report detents (value120); touchpads report pixels.
                    let notches = |a: AxisScroll| {
                        if a.value120 != 0 {
                            a.value120 as f32 / 120.0
                        } else {
                            a.absolute as f32 / 45.0
                        }
                    };
                    let (dx, dy) = (notches(horizontal), notches(vertical));
                    self.app.scroll(if dx.abs() > dy.abs() { dx } else { dy });
                }
                _ => {}
            }
        }
        let (x, y) = self.app.pointer;
        let over = self.app.hit(x, y).is_some_and(|a| a != super::app::Action::Bar)
            || self.app.card_at(x, y).is_some();
        let icon = match self.app.drag {
            Some(super::app::Drag::Strip { moved: true, .. }) => CursorIcon::Grabbing,
            _ if over => CursorIcon::Pointer,
            _ => CursorIcon::Default,
        };
        if self.cursor != Some(icon)
            && let Some(p) = &self.pointer
            && p.set_cursor(conn, icon).is_ok()
        {
            self.cursor = Some(icon);
        }
    }
}

impl OutputHandler for Picker {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.update_outputs();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.update_outputs();
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.update_outputs();
    }
}

impl ShmHandler for Picker {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(Picker);
impl ProvidesRegistryState for Picker {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
smithay_client_toolkit::delegate_dispatch2!(Picker);
