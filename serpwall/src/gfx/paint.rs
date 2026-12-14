//! A single shader draws everything: sheared rounded rectangles that are either
//! flat, textured or an alpha mask (text and icons). No offscreen passes.

use glow::HasContext;

const VERT: &str = "
attribute vec2 a;
uniform vec2 u_screen;
uniform vec2 u_center;
uniform vec2 u_half;
uniform float u_skew;
uniform float u_soft;
varying vec2 v_local;
varying vec2 v_pos;
void main() {
    v_local = a * (u_half + 1.0 + u_soft);
    v_pos = u_center + vec2(v_local.x + u_skew * v_local.y, v_local.y);
    gl_Position = vec4(v_pos.x / u_screen.x * 2.0 - 1.0, 1.0 - v_pos.y / u_screen.y * 2.0, 0.0, 1.0);
}";

const FRAG: &str = "
precision highp float;
uniform vec2 u_half;
uniform float u_radius;
uniform float u_scale;
uniform float u_soft;
uniform vec4 u_color;
uniform vec4 u_img;
uniform int u_mode;
uniform sampler2D u_tex;
varying vec2 v_local;
varying vec2 v_pos;
void main() {
    vec2 q = abs(v_local) - u_half + u_radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - u_radius;
    float cover = clamp(0.5 - d * u_scale, 0.0, 1.0);
    if (u_soft > 0.0) cover = 1.0 - smoothstep(-u_soft, u_soft, d);
    vec4 c = u_color;
    if (u_mode != 0) {
        vec2 uv = (v_pos - u_img.xy) / u_img.zw;
        vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
        vec4 t = texture2D(u_tex, uv) * inside.x * inside.y;
        c = u_mode == 1 ? t * u_color.a : u_color * t.a;
    }
    gl_FragColor = c * cover;
}";

#[derive(Clone, Copy)]
pub struct Tex {
    pub id: glow::Texture,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

pub type Color = [f32; 4];

pub fn hex(s: &str) -> Color {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0x808080);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255].map(|c| c as f32 / 255.0)
}

/// Straight colour with alpha to the premultiplied form the blender expects.
pub fn alpha(c: Color, a: f32) -> Color {
    [c[0] * a, c[1] * a, c[2] * a, c[3] * a]
}

pub fn compile(gl: &glow::Context, vert: &str, frag: &str) -> Result<glow::Program, String> {
    // SAFETY: plain GL object creation on the current context.
    unsafe {
        let p = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(p, s);
        }
        gl.bind_attrib_location(p, 0, "a");
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            return Err(gl.get_program_info_log(p));
        }
        Ok(p)
    }
}

/// A [-1, 1] quad bound to attribute 0.
pub fn unit_quad(gl: &glow::Context) -> Result<glow::Buffer, String> {
    let v: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
    let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_ne_bytes()).collect();
    // SAFETY: the buffer is filled from a live slice.
    unsafe {
        let b = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
        Ok(b)
    }
}

pub fn upload(gl: &glow::Context, w: u32, h: u32, rgba: &[u8]) -> Tex {
    assert_eq!(rgba.len(), w as usize * h as usize * 4);
    // SAFETY: size checked above; texture is owned by the returned handle.
    unsafe {
        let id = gl.create_texture().expect("texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(id));
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            w as i32,
            h as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(rgba)),
        );
        Tex { id, w, h }
    }
}

/// A thumbnail: RGB565 when `compact`, otherwise RGBA.
pub fn upload_pixels(gl: &glow::Context, w: u32, h: u32, compact: bool, data: &[u8]) -> Tex {
    if !compact {
        return upload(gl, w, h, data);
    }
    assert_eq!(data.len(), w as usize * h as usize * 2);
    // SAFETY: size checked above; rows are tightly packed at alignment 2.
    unsafe {
        let id = gl.create_texture().expect("texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(id));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGB as i32,
            w as i32,
            h as i32,
            0,
            glow::RGB,
            glow::UNSIGNED_SHORT_5_6_5,
            glow::PixelUnpackData::Slice(Some(data)),
        );
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        Tex { id, w, h }
    }
}

pub struct Painter {
    pub gl: glow::Context,
    program: glow::Program,
    quad: glow::Buffer,
    loc: [Option<glow::UniformLocation>; 10],
    logical: (f32, f32),
    scale: f32,
}

impl Painter {
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        let program = compile(&gl, VERT, FRAG)?;
        let quad = unit_quad(&gl)?;
        let names = [
            "u_screen", "u_center", "u_half", "u_skew", "u_radius", "u_scale", "u_color", "u_img",
            "u_mode", "u_soft",
        ];
        // SAFETY: querying a linked program.
        let loc = names.map(|n| unsafe { gl.get_uniform_location(program, n) });
        Ok(Self { gl, program, quad, loc, logical: (1.0, 1.0), scale: 1.0 })
    }

    /// Coordinates are logical pixels; `scale` maps them to the buffer.
    pub fn begin(&mut self, w: f32, h: f32, scale: f32) {
        self.logical = (w, h);
        self.scale = scale;
        let gl = &self.gl;
        // SAFETY: state setup on the current context.
        unsafe {
            gl.viewport(0, 0, (w * scale) as i32, (h * scale) as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.uniform_2_f32(self.loc[0].as_ref(), w, h);
            gl.uniform_1_f32(self.loc[5].as_ref(), scale);
            gl.uniform_1_f32(self.loc[9].as_ref(), 0.0);
        }
    }

    /// Darkens the whole screen. Must come before anything else is drawn: a
    /// clear costs almost nothing, a blended full-screen quad does not.
    pub fn wash(&self, opacity: f32) {
        // SAFETY: clear state on the current context.
        unsafe {
            self.gl.clear_color(0.0, 0.0, 0.0, opacity);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub fn clip(&self, r: Option<Rect>) {
        let gl = &self.gl;
        // SAFETY: scissor state only.
        unsafe {
            match r {
                Some(r) => {
                    let s = self.scale;
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(
                        (r.x * s) as i32,
                        ((self.logical.1 - r.y - r.h) * s) as i32,
                        (r.w.max(0.0) * s).ceil() as i32,
                        (r.h.max(0.0) * s).ceil() as i32,
                    );
                }
                None => gl.disable(glow::SCISSOR_TEST),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        r: Rect,
        skew: f32,
        radius: f32,
        color: Color,
        mode: i32,
        tex: Option<Tex>,
        img: Rect,
    ) {
        // Premultiplied: no alpha means nothing to blend, so skip the fill.
        if color[3] < 1.0 / 512.0 {
            return;
        }
        let gl = &self.gl;
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        // SAFETY: uniforms belong to the bound program.
        unsafe {
            gl.uniform_2_f32(self.loc[1].as_ref(), r.x + r.w / 2.0, r.y + r.h / 2.0);
            gl.uniform_2_f32(self.loc[2].as_ref(), r.w / 2.0, r.h / 2.0);
            gl.uniform_1_f32(self.loc[3].as_ref(), skew);
            gl.uniform_1_f32(self.loc[4].as_ref(), radius);
            gl.uniform_4_f32_slice(self.loc[6].as_ref(), &color);
            gl.uniform_4_f32(self.loc[7].as_ref(), img.x, img.y, img.w, img.h);
            gl.uniform_1_i32(self.loc[8].as_ref(), mode);
            if let Some(t) = tex {
                gl.bind_texture(glow::TEXTURE_2D, Some(t.id));
            }
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    pub fn fill(&self, r: Rect, radius: f32, color: Color) {
        self.draw(r, 0.0, radius, color, 0, None, r);
    }

    pub fn fill_skew(&self, r: Rect, skew: f32, radius: f32, color: Color) {
        self.draw(r, skew, radius, color, 0, None, r);
    }

    /// A soft drop shadow of the same shape.
    pub fn shadow(&self, r: Rect, skew: f32, radius: f32, blur: f32, color: Color) {
        // SAFETY: the uniform belongs to the bound program.
        unsafe { self.gl.uniform_1_f32(self.loc[9].as_ref(), blur) };
        self.draw(r, skew, radius, color, 0, None, r);
        // SAFETY: as above.
        unsafe { self.gl.uniform_1_f32(self.loc[9].as_ref(), 0.0) };
    }

    /// `img` is where the upright texture sits on screen; the shape only clips it.
    pub fn image(&self, r: Rect, skew: f32, radius: f32, tex: Tex, img: Rect, opacity: f32) {
        self.draw(r, skew, radius, [opacity; 4], 1, Some(tex), img);
    }

    pub fn mask(&self, tex: Tex, x: f32, y: f32, color: Color) {
        let s = self.scale;
        let r =
            Rect::new((x * s).round() / s, (y * s).round() / s, tex.w as f32 / s, tex.h as f32 / s);
        self.draw(r, 0.0, 0.0, color, 2, Some(tex), r);
    }

    /// An alpha mask stretched to `size` logical pixels square.
    pub fn mask_sized(&self, tex: Tex, x: f32, y: f32, size: f32, color: Color) {
        let r = Rect::new(x, y, size, size);
        self.draw(r, 0.0, 0.0, color, 2, Some(tex), r);
    }

    pub fn delete(&self, tex: Tex) {
        // SAFETY: the handle is not used again by the caller.
        unsafe { self.gl.delete_texture(tex.id) }
    }
}
