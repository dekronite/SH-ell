//! EGL + OpenGL ES 2 plumbing shared by the picker and the daemon.

pub mod paint;
pub mod text;

use khronos_egl as egl;
use std::rc::Rc;
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};

type Egl = egl::DynamicInstance<egl::EGL1_4>;

pub struct Gpu {
    egl: Egl,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

pub struct Window {
    surface: egl::Surface,
    native: wayland_egl::WlEglSurface,
    pub size: (i32, i32),
}

impl Gpu {
    pub fn new(conn: &Connection) -> Result<Rc<Self>, String> {
        let err = |what: &str, e: &dyn std::fmt::Display| format!("EGL {what}: {e}");
        // SAFETY: libEGL.so.1 is the system loader library.
        let egl: Egl = unsafe { Egl::load_required() }.map_err(|e| err("load", &e))?;
        let ptr = conn.backend().display_ptr() as *mut std::ffi::c_void;
        // SAFETY: the pointer is a live wl_display owned by `conn`.
        let display = unsafe { egl.get_display(ptr) }.ok_or("no EGL display")?;
        egl.initialize(display).map_err(|e| err("initialize", &e))?;
        egl.bind_api(egl::OPENGL_ES_API).map_err(|e| err("bind API", &e))?;
        let attribs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES2_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &attribs)
            .map_err(|e| err("config", &e))?
            .ok_or("no RGBA EGL config")?;
        let context = egl
            .create_context(display, config, None, &[egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE])
            .map_err(|e| err("context", &e))?;
        Ok(Rc::new(Self { egl, display, config, context }))
    }

    pub fn window(&self, surface: &WlSurface, w: i32, h: i32) -> Result<Window, String> {
        let native =
            wayland_egl::WlEglSurface::new(surface.id(), w, h).map_err(|e| e.to_string())?;
        // SAFETY: `native` outlives the EGL surface (both live in `Window`).
        let egl_surface = unsafe {
            self.egl.create_window_surface(
                self.display,
                self.config,
                native.ptr() as egl::NativeWindowType,
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        Ok(Window { surface: egl_surface, native, size: (w, h) })
    }

    pub fn resize(&self, win: &mut Window, w: i32, h: i32) {
        if win.size != (w, h) {
            win.native.resize(w, h, 0, 0);
            win.size = (w, h);
        }
    }

    pub fn make_current(&self, win: &Window) {
        let s = Some(win.surface);
        if self.egl.make_current(self.display, s, s, Some(self.context)).is_ok() {
            // Frame callbacks pace us, so never block inside swap_buffers.
            let _ = self.egl.swap_interval(self.display, 0);
        }
    }

    pub fn swap(&self, win: &Window) {
        if let Err(e) = self.egl.swap_buffers(self.display, win.surface) {
            eprintln!("wallpaper-switcher: swap failed: {e}");
        }
    }

    pub fn destroy(&self, win: Window) {
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_surface(self.display, win.surface);
    }

    /// GL entry points; a context must be current.
    pub fn gl(&self) -> glow::Context {
        // SAFETY: the loader returns function pointers for the current context.
        unsafe {
            glow::Context::from_loader_function(|name| {
                self.egl.get_proc_address(name).map_or(std::ptr::null(), |p| p as *const _)
            })
        }
    }
}
