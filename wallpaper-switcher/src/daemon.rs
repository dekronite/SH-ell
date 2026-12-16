//! The only resident process. A Wayland wallpaper must be owned by someone, so
//! this holds one background surface per output and otherwise sleeps in poll().
//! It never touches the GPU: images live in memfds it does not even map, and
//! transitions run in a separate process (see transition.rs).

use crate::config::{Config, State};
use crate::ipc::{self, Msg};
use crate::transition::{DURATIONS, Job, KINDS};
use crate::{library, thumbs};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{calloop, calloop_wayland_source::WaylandSource},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler},
};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsFd, AsRawFd, FromRawFd};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_buffer, wl_output, wl_shm, wl_shm_pool, wl_surface},
};

enum Event {
    Msg(Msg),
    Decoded {
        output: String,
        path: String,
        size: (u32, u32),
        pixels: Option<Vec<u8>>,
        kind: Option<String>,
    },
    Ready {
        output: String,
        serial: u64,
    },
    Finished {
        output: String,
        serial: u64,
    },
}

/// User data for the shm objects, which send nothing we need to act on.
struct Plain;

/// An XRGB8888 image in a memfd, shared with the compositor and never mapped here.
struct Frame {
    file: File,
    buffer: wl_buffer::WlBuffer,
    size: (u32, u32),
}

impl Frame {
    fn path(&self) -> String {
        format!("/proc/{}/fd/{}", std::process::id(), self.file.as_raw_fd())
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

struct Playing {
    child: Child,
    target: Frame,
    /// Transparent buffer shown while the child draws, whatever the stacking order.
    clear: Option<Frame>,
    serial: u64,
}

struct Screen {
    name: String,
    output: wl_output::WlOutput,
    layer: LayerSurface,
    size: (u32, u32),
    scale: i32,
    /// Path currently shown (or being decoded).
    path: Option<String>,
    frame: Option<Frame>,
    playing: Option<Playing>,
    video: Option<Child>,
}

impl Screen {
    fn pixels(&self) -> (u32, u32) {
        (self.size.0 * self.scale as u32, self.size.1 * self.scale as u32)
    }

    fn present(&mut self, frame: Frame) {
        self.attach(&frame);
        self.frame = Some(frame);
    }

    fn attach(&self, frame: &Frame) {
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.attach(Some(&frame.buffer), 0, 0);
        surface.damage_buffer(0, 0, frame.size.0 as i32, frame.size.1 as i32);
        surface.commit();
    }

    /// Shows the transition's target, then removes the transition surface.
    fn finish(&mut self) {
        if let Some(Playing { mut child, target, .. }) = self.playing.take() {
            self.present(target);
            // Hand the decode scratch space back; the daemon now sits idle.
            #[cfg(target_env = "gnu")]
            // SAFETY: only releases memory the allocator already holds as free.
            unsafe {
                libc::malloc_trim(0);
            }
            std::thread::spawn(move || {
                // Lets our commit reach the screen before the cover goes away.
                std::thread::sleep(Duration::from_millis(80));
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }

    fn stop_video(&mut self) {
        if let Some(mut c) = self.video.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct Daemon {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    shell: LayerShell,
    shm: Shm,
    serial: u64,
    screens: Vec<Screen>,
    tx: calloop::channel::Sender<Event>,
    seed: u64,
}

impl Daemon {
    fn random(&mut self) -> f32 {
        // xorshift: transition variety only.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 10_000) as f32 / 10_000.0
    }

    fn add_output(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        let name = info.name.unwrap_or_else(|| format!("output-{}", info.id));
        let surface = self.compositor.create_surface(qh);
        let layer = self.shell.create_layer_surface(
            qh,
            surface,
            Layer::Background,
            Some("wallpaper-switcher-bg"),
            Some(&output),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.commit();
        self.screens.push(Screen {
            name,
            output,
            layer,
            size: (0, 0),
            scale: info.scale_factor.max(1),
            path: None,
            frame: None,
            playing: None,
            video: None,
        });
    }

    fn show(&mut self, index: usize, path: String, kind: Option<String>) {
        let screen = &mut self.screens[index];
        let size = screen.pixels();
        if size.0 == 0 {
            return;
        }
        screen.stop_video();
        screen.path = Some(path.clone());
        let file = PathBuf::from(&path);
        if library::is_video(&file) {
            let spawned = Command::new("mpvpaper")
                .args(["-o", "no-audio loop hwdec=auto-safe panscan=1.0", &screen.name])
                .arg(&file)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .spawn();
            match spawned {
                Ok(c) => screen.video = Some(c),
                Err(e) => eprintln!("wallpaper-switcher: video wallpapers need mpvpaper: {e}"),
            }
        }
        let (tx, output) = (self.tx.clone(), screen.name.clone());
        std::thread::spawn(move || {
            let source = if library::is_video(&file) {
                let cached = crate::config::cache_dir().join(format!("daemon-{output}"));
                thumbs::poster(&file, &cached)
            } else {
                Some(file)
            };
            let pixels = source.and_then(|f| thumbs::decode(&f)).map(|img| {
                // Cover the output exactly so the shader can sample 1:1.
                let img =
                    img.resize_to_fill(size.0, size.1, image::imageops::FilterType::CatmullRom);
                let mut raw = img.into_rgba8().into_raw();
                raw.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                raw
            });
            let _ = tx.send(Event::Decoded { output, path, size, pixels, kind });
        });
    }

    fn make_frame(
        &self,
        qh: &QueueHandle<Self>,
        size: (u32, u32),
        pixels: Option<&[u8]>,
    ) -> std::io::Result<Frame> {
        // SAFETY: memfd_create returns a fresh descriptor that the File then owns.
        let fd = unsafe { libc::memfd_create(c"wallpaper-switcher".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        match pixels {
            Some(p) => file.write_all(p)?,
            None => file.set_len(size.0 as u64 * size.1 as u64 * 4)?, // zeros
        }
        let format =
            if pixels.is_some() { wl_shm::Format::Xrgb8888 } else { wl_shm::Format::Argb8888 };
        let (w, h) = (size.0 as i32, size.1 as i32);
        let pool = self.shm.wl_shm().create_pool(file.as_fd(), w * h * 4, qh, Plain);
        let buffer = pool.create_buffer(0, w, h, w * 4, format, qh, Plain);
        pool.destroy();
        Ok(Frame { file, buffer, size })
    }

    fn start(
        &mut self,
        qh: &QueueHandle<Self>,
        index: usize,
        pixels: Vec<u8>,
        kind: Option<String>,
    ) {
        let size = self.screens[index].pixels();
        let target = match self.make_frame(qh, size, Some(&pixels)) {
            Ok(f) => f,
            Err(e) => return eprintln!("wallpaper-switcher: {e}"),
        };
        drop(pixels);
        // SAFETY: hands freed decode buffers back to the kernel.
        #[cfg(target_env = "gnu")]
        unsafe {
            libc::malloc_trim(0);
        }
        let (cfg, _) = Config::load();
        // Nothing to transition from (login, new output): just show it.
        if !cfg.animation.enabled
            || self.screens[index].frame.as_ref().is_none_or(|f| f.size != size)
        {
            return self.screens[index].present(target);
        }

        let wanted = kind.unwrap_or(cfg.transition.kind);
        if wanted.eq_ignore_ascii_case("none")
            || wanted.eq_ignore_ascii_case("instant")
            || cfg.transition.duration_ms == Some(0)
        {
            return self.screens[index].present(target);
        }
        let kind = KINDS
            .iter()
            .position(|k| *k == wanted)
            .unwrap_or_else(|| (self.random() * 10.0) as usize % 10);
        let duration_ms = cfg.transition.duration_ms.unwrap_or(DURATIONS[kind]);
        let duration_ms = ((duration_ms as f32 / cfg.animation.speed) as u64).clamp(1, 10_000);
        let origin = if kind == 7 {
            (0.5, 0.5)
        } else {
            (0.15 + self.random() * 0.7, 0.15 + self.random() * 0.7)
        };
        let vertical = if self.random() < 0.5 { 1.0 } else { 0.0 };
        let direction = (self.random() * 8.0).floor().min(7.0);
        let params =
            [if kind == 8 { 80.0 } else { vertical }, direction, self.random() * 100.0, 0.0];
        self.serial += 1;
        let serial = self.serial;

        let screen = &mut self.screens[index];
        let Some(old) = &screen.frame else { return };
        let job = Job {
            output: screen.name.clone(),
            kind,
            duration_ms,
            size,
            scale: screen.scale,
            origin,
            params,
            old: old.path(),
            new: target.path(),
        };
        // The running image, even if the file on disk has since been replaced.
        let spawned = Command::new("/proc/self/exe")
            .arg("transition-internal")
            .args(job.to_args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                eprintln!("wallpaper-switcher: transition skipped: {e}");
                return screen.present(target);
            }
        };
        let (tx, output, out) = (self.tx.clone(), job.output.clone(), child.stdout.take());
        std::thread::spawn(move || {
            // Ends on "done", or when the child dies.
            for line in
                out.into_iter().flat_map(|o| BufReader::new(o).lines().map_while(Result::ok))
            {
                match line.as_str() {
                    "ready" => {
                        let _ = tx.send(Event::Ready { output: output.clone(), serial });
                    }
                    _ => break,
                }
            }
            let _ = tx.send(Event::Finished { output, serial });
        });
        // Hidden surfaces get no frame callbacks, so also bound the wait.
        let (tx, output) = (self.tx.clone(), job.output);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(duration_ms + 2000));
            let _ = tx.send(Event::Finished { output, serial });
        });
        screen.playing = Some(Playing { child, target, clear: None, serial });
    }

    fn event(&mut self, qh: &QueueHandle<Self>, event: Event) {
        match event {
            Event::Msg(Msg::Set { path, output, transition }) => {
                for i in 0..self.screens.len() {
                    if output == "*" || self.screens[i].name == output {
                        self.show(i, path.clone(), transition.clone());
                    }
                }
            }
            Event::Msg(Msg::Close) => std::process::exit(0),
            Event::Ready { output, serial } => {
                let Some(i) = self.screens.iter().position(|s| {
                    s.name == output && s.playing.as_ref().is_some_and(|p| p.serial == serial)
                }) else {
                    return;
                };
                match self.make_frame(qh, self.screens[i].pixels(), None) {
                    Ok(clear) => {
                        let screen = &mut self.screens[i];
                        screen.attach(&clear);
                        if let Some(p) = &mut screen.playing {
                            p.clear = Some(clear);
                        }
                    }
                    Err(e) => eprintln!("wallpaper-switcher: {e}"),
                }
            }
            Event::Finished { output, serial } => {
                let done = self.screens.iter_mut().find(|s| {
                    s.name == output && s.playing.as_ref().is_some_and(|p| p.serial == serial)
                });
                if let Some(s) = done {
                    s.finish();
                }
            }
            Event::Decoded { output, path, size, pixels, kind } => {
                let found = self.screens.iter().position(|s| {
                    s.name == output && s.path.as_deref() == Some(&path) && s.pixels() == size
                });
                match (found, pixels) {
                    (Some(i), Some(pixels)) => {
                        // An interrupted transition jumps to its end first.
                        self.screens[i].finish();
                        self.start(qh, i, pixels, kind);
                    }
                    (_, None) => eprintln!("wallpaper-switcher: could not decode {path}"),
                    _ => {} // superseded by a newer request
                }
            }
        }
    }

    fn resized(&mut self, index: usize) {
        let screen = &mut self.screens[index];
        let size = screen.pixels();
        if size.0 == 0 || screen.frame.as_ref().is_some_and(|f| f.size == size) {
            return;
        }
        let state = State::load();
        if let Some(path) = state.current_for(&screen.name).cloned() {
            self.show(index, path, None);
        }
    }

    fn remove(&mut self, index: usize) {
        let mut s = self.screens.remove(index);
        s.stop_video();
        if let Some(mut p) = s.playing.take() {
            let _ = p.child.kill();
            let _ = p.child.wait();
        }
    }

    fn by_surface(&self, s: &wl_surface::WlSurface) -> Option<usize> {
        self.screens.iter().position(|x| x.layer.wl_surface() == s)
    }
}

pub fn run() -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    crate::tune_allocator();
    let conn = Connection::connect_to_env().map_err(|x| e(&x))?;
    let (globals, queue) = registry_queue_init::<Daemon>(&conn).map_err(|x| e(&x))?;
    let qh = queue.handle();
    let mut event_loop: calloop::EventLoop<Daemon> =
        calloop::EventLoop::try_new().map_err(|x| e(&x))?;
    let handle = event_loop.handle();
    let (tx, rx) = calloop::channel::channel::<Event>();

    let ipc_tx = tx.clone();
    let Some(socket) = ipc::listen("daemon", move |m| {
        let _ = ipc_tx.send(Event::Msg(m));
    }) else {
        return Err("daemon is already running".into());
    };

    let qh2 = qh.clone();
    handle
        .insert_source(rx, move |ev, _, d: &mut Daemon| {
            if let calloop::channel::Event::Msg(ev) = ev {
                d.event(&qh2, ev);
            }
        })
        .map_err(|x| e(&x))?;
    WaylandSource::new(conn.clone(), queue).insert(handle).map_err(|x| e(&x))?;

    let mut daemon = Daemon {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).map_err(|x| e(&x))?,
        shell: LayerShell::bind(&globals, &qh).map_err(|_| "compositor lacks wlr-layer-shell")?,
        shm: Shm::bind(&globals, &qh).map_err(|x| e(&x))?,
        serial: 0,
        screens: Vec::new(),
        tx,
        seed: std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64) | 1,
    };
    loop {
        if let Err(err) = event_loop.dispatch(Duration::from_secs(3600), &mut daemon) {
            let _ = std::fs::remove_file(&socket);
            return Err(e(&err));
        }
    }
}

impl CompositorHandler for Daemon {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        s: &wl_surface::WlSurface,
        scale: i32,
    ) {
        if let Some(i) = self.by_surface(s) {
            self.screens[i].scale = scale.max(1);
            self.resized(i);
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
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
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

impl LayerShellHandler for Daemon {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.by_surface(layer.wl_surface()) {
            self.remove(i);
        }
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(i) = self.by_surface(layer.wl_surface()) {
            self.screens[i].size = c.new_size;
            self.resized(i);
        }
    }
}

impl OutputHandler for Daemon {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_output(qh, output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if let Some(i) = self.screens.iter().position(|s| s.output == output) {
            self.remove(i);
        }
    }
}

impl ShmHandler for Daemon {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl Dispatch2<wl_shm_pool::WlShmPool, Daemon> for Plain {
    fn event(
        &self,
        _: &mut Daemon,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &Connection,
        _: &QueueHandle<Daemon>,
    ) {
    }
}
impl Dispatch2<wl_buffer::WlBuffer, Daemon> for Plain {
    fn event(
        &self,
        _: &mut Daemon,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &Connection,
        _: &QueueHandle<Daemon>,
    ) {
    }
}

delegate_registry!(Daemon);
impl ProvidesRegistryState for Daemon {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}
smithay_client_toolkit::delegate_dispatch2!(Daemon);
