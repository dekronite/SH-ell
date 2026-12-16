//! A short-lived GPU process that plays one transition on top of the daemon's
//! surface. Exiting is what returns the driver's memory, which keeps the
//! resident daemon down to a few megabytes.

use crate::gfx::{Gpu, Window, paint};
use glow::HasContext;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
        },
    },
};
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_surface},
};

pub const KINDS: [&str; 10] =
    ["fade", "wipe", "circle", "swipe", "paint", "wave", "blinds", "clock", "hex", "ink"];
pub const DURATIONS: [u64; 10] = [350, 650, 650, 650, 1000, 750, 650, 750, 850, 1200];

const VERT: &str = "
attribute vec2 a;
varying vec2 v_uv;
void main() {
    v_uv = vec2(a.x, -a.y) * 0.5 + 0.5;
    gl_Position = vec4(a, 0.0, 1.0);
}";

/// Everything the daemon decides; travels on the command line.
pub struct Job {
    pub output: String,
    pub kind: usize,
    pub duration_ms: u64,
    pub size: (u32, u32),
    pub scale: i32,
    pub origin: (f32, f32),
    pub params: [f32; 4],
    /// Raw XRGB8888 images of exactly `size`.
    pub old: String,
    pub new: String,
}

impl Job {
    pub fn to_args(&self) -> Vec<String> {
        let numbers = [
            self.kind as f32,
            self.duration_ms as f32,
            self.size.0 as f32,
            self.size.1 as f32,
            self.scale as f32,
            self.origin.0,
            self.origin.1,
            self.params[0],
            self.params[1],
            self.params[2],
            self.params[3],
        ];
        let mut a = vec![self.output.clone(), self.old.clone(), self.new.clone()];
        a.extend(numbers.iter().map(f32::to_string));
        a
    }

    pub fn from_args(a: &[String]) -> Option<Self> {
        if a.len() != 14 {
            return None;
        }
        let n: Vec<f32> = a[3..].iter().filter_map(|v| v.parse().ok()).collect();
        (n.len() == 11).then(|| Self {
            output: a[0].clone(),
            old: a[1].clone(),
            new: a[2].clone(),
            kind: (n[0] as usize).min(KINDS.len() - 1),
            duration_ms: n[1] as u64,
            size: (n[2] as u32, n[3] as u32),
            scale: n[4] as i32,
            origin: (n[5], n[6]),
            params: [n[7], n[8], n[9], n[10]],
        })
    }
}

struct Player {
    registry: RegistryState,
    outputs: OutputState,
    gpu: Rc<Gpu>,
    layer: Option<LayerSurface>,
    window: Option<Window>,
    gl: Option<(glow::Context, glow::Program)>,
    images: [Vec<u8>; 2],
    /// Set once the daemon has been told to get out of the way.
    start: Option<Instant>,
    drawn: bool,
    done: bool,
    job: Job,
}

impl Player {
    fn setup(&mut self) -> Result<(), String> {
        let (w, h) = self.job.size;
        let layer = self.layer.as_ref().ok_or("no surface")?;
        let window = self.gpu.window(layer.wl_surface(), w as i32, h as i32)?;
        self.gpu.make_current(&window);
        let gl = self.gpu.gl();
        let program = paint::compile(&gl, VERT, include_str!("transition.frag"))?;
        paint::unit_quad(&gl)?;
        for (unit, image) in std::mem::take(&mut self.images).iter().enumerate() {
            // SAFETY: selecting a texture unit on the current context.
            unsafe { gl.active_texture(glow::TEXTURE0 + unit as u32) };
            paint::upload(&gl, w, h, image);
        }
        self.window = Some(window);
        self.gl = Some((gl, program));
        Ok(())
    }

    fn render(&mut self, qh: &QueueHandle<Self>) {
        let (Some(window), Some((gl, program)), Some(layer)) =
            (&self.window, &self.gl, &self.layer)
        else {
            return;
        };
        let job = &self.job;
        let elapsed = self.start.map_or(0.0, |s| s.elapsed().as_secs_f32() * 1000.0);
        let t = (elapsed / job.duration_ms.max(1) as f32).min(1.0);
        // InOutCubic, as upstream.
        let p = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 };
        let (w, h) = window.size;
        // SAFETY: the program and buffers were created on this context.
        unsafe {
            gl.viewport(0, 0, w, h);
            gl.use_program(Some(*program));
            let at = |n: &str| gl.get_uniform_location(*program, n);
            gl.uniform_1_i32(at("u_old").as_ref(), 0);
            gl.uniform_1_i32(at("u_new").as_ref(), 1);
            gl.uniform_2_f32(at("itemSize").as_ref(), w as f32, h as f32);
            gl.uniform_1_f32(at("progress").as_ref(), p);
            gl.uniform_1_f32(at("transitionType").as_ref(), job.kind as f32);
            gl.uniform_2_f32(at("origin").as_ref(), job.origin.0, job.origin.1);
            gl.uniform_4_f32_slice(at("params").as_ref(), &job.params);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
        let surface = layer.wl_surface();
        surface.set_buffer_scale(job.scale);
        if t < 1.0 {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        self.gpu.swap(window);
        self.drawn = true;
        if t >= 1.0 && !self.done {
            self.done = true;
            let _ = writeln!(std::io::stdout(), "done");
        }
    }
}

pub fn run(job: Job) -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let bytes = job.size.0 as usize * job.size.1 as usize * 4;
    let read = |p: &str| {
        let data = std::fs::read(p).map_err(|x| e(&x))?;
        if data.len() != bytes {
            return Err("image size mismatch".to_string());
        }
        // XRGB8888 (BGRA in memory) to the RGBA that GLES2 uploads.
        let mut data = data;
        data.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        Ok(data)
    };
    let images = [read(&job.old)?, read(&job.new)?];

    // Never outlive a daemon that stopped listening.
    let limit = Duration::from_millis(job.duration_ms + 5000);
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        std::process::exit(0);
    });

    let conn = Connection::connect_to_env().map_err(|x| e(&x))?;
    let (globals, mut queue) = registry_queue_init::<Player>(&conn).map_err(|x| e(&x))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).map_err(|x| e(&x))?;
    let shell = LayerShell::bind(&globals, &qh).map_err(|x| e(&x))?;
    let mut player = Player {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        gpu: Gpu::new(&conn)?,
        layer: None,
        window: None,
        gl: None,
        images,
        start: None,
        drawn: false,
        done: false,
        job,
    };
    queue.roundtrip(&mut player).map_err(|x| e(&x))?;
    queue.roundtrip(&mut player).map_err(|x| e(&x))?;
    let output = player
        .outputs
        .outputs()
        .find(|o| {
            player.outputs.info(o).is_some_and(|i| {
                i.name.unwrap_or_else(|| format!("output-{}", i.id)) == player.job.output
            })
        })
        .ok_or("output is gone")?;
    let surface = compositor.create_surface(&qh);
    let layer = shell.create_layer_surface(
        &qh,
        surface,
        Layer::Background,
        Some("wallpaper-switcher-bg"),
        Some(&output),
    );
    layer.set_anchor(Anchor::all());
    layer.set_exclusive_zone(-1);
    layer.commit();
    player.layer = Some(layer);
    loop {
        queue.blocking_dispatch(&mut player).map_err(|x| e(&x))?;
        if player.drawn && player.start.is_none() {
            // The compositor has the first frame (identical to the current
            // wallpaper) once this returns, so the daemon can turn clear.
            queue.roundtrip(&mut player).map_err(|x| e(&x))?;
            let _ = writeln!(std::io::stdout(), "ready");
            player.start = Some(Instant::now());
        }
    }
}

impl LayerShellHandler for Player {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        std::process::exit(0);
    }
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        if self.window.is_none() {
            if let Err(err) = self.setup() {
                eprintln!("wallpaper-switcher: {err}");
                std::process::exit(1);
            }
            self.render(qh);
        }
    }
}

impl CompositorHandler for Player {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.render(qh);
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

impl OutputHandler for Player {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

delegate_registry!(Player);
impl ProvidesRegistryState for Player {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}
smithay_client_toolkit::delegate_dispatch2!(Player);
