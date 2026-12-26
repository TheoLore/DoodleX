use std::collections::HashMap;
use std::ffi::c_void;

use super::{BackendCapabilities, BackendKind, PaintParams, Renderer};

use glow::HasContext;
use khronos_egl as egl;

use doodle_core::canvas::TILE;

const CANVAS_VS: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
uniform vec2 u_screen;
uniform vec2 u_canvas;
uniform vec2 u_center;
uniform vec2 u_offset;
uniform vec3 u_xf;
out vec2 v_canvas;
void main() {
    vec2 cpos = a_pos * u_canvas;
    vec2 d = (cpos - u_canvas * 0.5) * u_xf.x;
    vec2 r = vec2(d.x * u_xf.y - d.y * u_xf.z, d.x * u_xf.z + d.y * u_xf.y);
    vec2 p = u_center + u_offset + r;
    vec2 ndc = vec2(p.x / u_screen.x * 2.0 - 1.0, 1.0 - p.y / u_screen.y * 2.0);
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_canvas = cpos;
}
"#;

const CANVAS_FS: &str = r#"#version 300 es
precision highp float;
uniform sampler2D u_tex;
uniform vec2 u_canvas;
in vec2 v_canvas;
out vec4 out_color;
void main() {
    vec4 c = texture(u_tex, v_canvas / u_canvas);
    vec2 cell = floor(v_canvas / 16.0);
    float chk = mod(cell.x + cell.y, 2.0);
    vec3 bg = mix(vec3(0.80, 0.80, 0.82), vec3(0.93, 0.93, 0.95), chk);
    out_color = vec4(c.rgb * c.a + bg * (1.0 - c.a), 1.0);
}
"#;

const EGUI_VS: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
uniform vec2 u_screen;
out vec2 v_uv;
out vec4 v_color;
void main() {
    vec2 ndc = vec2(a_pos.x / u_screen.x * 2.0 - 1.0, 1.0 - a_pos.y / u_screen.y * 2.0);
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;

const EGUI_FS: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D u_tex;
in vec2 v_uv;
in vec4 v_color;
out vec4 out_color;
void main() {
    out_color = texture(u_tex, v_uv) * v_color;
}
"#;

struct GlCtx {
    egl: egl::DynamicInstance<egl::EGL1_4>,
    display: egl::Display,
    surface: egl::Surface,
    context: egl::Context,
}

impl GlCtx {
    unsafe fn new(window_ptr: *mut c_void) -> Result<Self, String> {
        let egl = egl::DynamicInstance::<egl::EGL1_4>::load_required_from_filename("libEGL.so")
            .map_err(|e| format!("EGL dlopen: {e:?}"))?;
        let display = egl
            .get_display(egl::DEFAULT_DISPLAY)
            .ok_or_else(|| "EGL get_display failed".to_string())?;
        egl.initialize(display)
            .map_err(|e| format!("EGL initialize: {e:?}"))?;
        let attribs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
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
        let config = match egl.choose_first_config(display, &attribs) {
            Ok(Some(config)) => config,
            Ok(None) => {
                let _ = egl.terminate(display);
                return Err("No ES3 EGL config".to_string());
            }
            Err(e) => {
                let _ = egl.terminate(display);
                return Err(format!("EGL choose_first_config: {e:?}"));
            }
        };
        let surface = match egl.create_window_surface(
            display,
            config,
            window_ptr as egl::NativeWindowType,
            None,
        ) {
            Ok(surface) => surface,
            Err(e) => {
                let _ = egl.terminate(display);
                return Err(format!("EGL create_window_surface: {e:?}"));
            }
        };
        let context = match egl.create_context(
            display,
            config,
            None,
            &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
        ) {
            Ok(context) => context,
            Err(e) => {
                let _ = egl.destroy_surface(display, surface);
                let _ = egl.terminate(display);
                return Err(format!("EGL create_context: {e:?}"));
            }
        };
        if let Err(e) = egl.make_current(display, Some(surface), Some(surface), Some(context)) {
            let _ = egl.destroy_context(display, context);
            let _ = egl.destroy_surface(display, surface);
            let _ = egl.terminate(display);
            return Err(format!("EGL make_current: {e:?}"));
        }
        let _ = egl.swap_interval(display, 1);
        Ok(Self {
            egl,
            display,
            surface,
            context,
        })
    }

    fn swap_buffers(&self) {
        let _ = self.egl.swap_buffers(self.display, self.surface);
    }

    fn get_proc(&self, name: &str) -> *const c_void {
        match self.egl.get_proc_address(name) {
            Some(f) => f as *const c_void,
            None => std::ptr::null(),
        }
    }
}

impl Drop for GlCtx {
    fn drop(&mut self) {
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.destroy_surface(self.display, self.surface);
        let _ = self.egl.terminate(self.display);
    }
}

fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    unsafe {
        let sh = gl
            .create_shader(kind)
            .map_err(|e| format!("create_shader: {e}"))?;
        gl.shader_source(sh, src);
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            let log = gl.get_shader_info_log(sh);
            gl.delete_shader(sh);
            return Err(format!("shader compile failed: {log}"));
        }
        Ok(sh)
    }
}

fn make_program(gl: &glow::Context, vs: &str, fs: &str) -> Result<glow::Program, String> {
    unsafe {
        let v = compile_shader(gl, glow::VERTEX_SHADER, vs)?;
        let f = compile_shader(gl, glow::FRAGMENT_SHADER, fs)?;
        let p = gl
            .create_program()
            .map_err(|e| format!("create_program: {e}"))?;
        gl.attach_shader(p, v);
        gl.attach_shader(p, f);
        gl.link_program(p);
        let ok = gl.get_program_link_status(p);
        let log = if ok {
            String::new()
        } else {
            gl.get_program_info_log(p)
        };
        gl.detach_shader(p, v);
        gl.detach_shader(p, f);
        gl.delete_shader(v);
        gl.delete_shader(f);
        if !ok {
            gl.delete_program(p);
            return Err(format!("program link failed: {log}"));
        }
        Ok(p)
    }
}

struct CanvasProgram {
    program: glow::Program,
    u_screen: Option<glow::UniformLocation>,
    u_canvas: Option<glow::UniformLocation>,
    u_center: Option<glow::UniformLocation>,
    u_offset: Option<glow::UniformLocation>,
    u_xf: Option<glow::UniformLocation>,
    u_tex: Option<glow::UniformLocation>,
}

struct EguiProgram {
    program: glow::Program,
    u_screen: Option<glow::UniformLocation>,
    u_tex: Option<glow::UniformLocation>,
}

pub struct GlBackend {
    egl: GlCtx,
    caps: BackendCapabilities,
    gl: glow::Context,
    canvas_prog: CanvasProgram,
    egui_prog: EguiProgram,
    quad_vao: glow::VertexArray,
    quad_vbo: glow::Buffer,
    ui_vao: glow::VertexArray,
    ui_vbo: glow::Buffer,
    canvas_tex: glow::Texture,
    canvas_tex_size: (u32, u32),
    ui_textures: HashMap<egui::TextureId, glow::Texture>,
    ui_vertex_bytes: Vec<u8>,
    canvas_upload: Vec<u8>,
}

impl GlBackend {
    pub fn new(window_ptr: *mut c_void) -> Result<Self, String> {
        let egl = unsafe { GlCtx::new(window_ptr) }?;
        let gl = unsafe { glow::Context::from_loader_function(|name| egl.get_proc(name)) };
        unsafe {
            let cprog = make_program(&gl, CANVAS_VS, CANVAS_FS)?;
            let canvas_prog = CanvasProgram {
                program: cprog,
                u_screen: gl.get_uniform_location(cprog, "u_screen"),
                u_canvas: gl.get_uniform_location(cprog, "u_canvas"),
                u_center: gl.get_uniform_location(cprog, "u_center"),
                u_offset: gl.get_uniform_location(cprog, "u_offset"),
                u_xf: gl.get_uniform_location(cprog, "u_xf"),
                u_tex: gl.get_uniform_location(cprog, "u_tex"),
            };
            let eprog = make_program(&gl, EGUI_VS, EGUI_FS)?;
            let egui_prog = EguiProgram {
                program: eprog,
                u_screen: gl.get_uniform_location(eprog, "u_screen"),
                u_tex: gl.get_uniform_location(eprog, "u_tex"),
            };

            let quad_vao = gl
                .create_vertex_array()
                .map_err(|e| format!("quad vao: {e}"))?;
            let quad_vbo = gl.create_buffer().map_err(|e| format!("quad vbo: {e}"))?;
            gl.bind_vertex_array(Some(quad_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad_vbo));
            let verts: [f32; 12] = [
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0,
            ];
            let vert_bytes: &[u8] = std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                verts.len() * std::mem::size_of::<f32>(),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vert_bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.bind_vertex_array(None);

            let ui_vao = gl.create_vertex_array().map_err(|e| format!("ui vao: {e}"))?;
            let ui_vbo = gl.create_buffer().map_err(|e| format!("ui vbo: {e}"))?;
            gl.bind_vertex_array(Some(ui_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(ui_vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 20, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 20, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 20, 16);
            gl.bind_vertex_array(None);

            let max_texture_size = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32;
            let renderer_str = gl.get_parameter_string(glow::RENDERER);
            let caps = BackendCapabilities {
                kind: BackendKind::Gles3,
                max_texture_size,
                device_name: if renderer_str.is_empty() {
                    "GLES3".to_string()
                } else {
                    renderer_str
                },
            };
            let canvas_tex = gl
                .create_texture()
                .map_err(|e| format!("canvas texture: {e}"))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(canvas_tex));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.bind_texture(glow::TEXTURE_2D, None);

            Ok(Self {
                egl,
                caps,
                gl,
                canvas_prog,
                egui_prog,
                quad_vao,
                quad_vbo,
                ui_vao,
                ui_vbo,
                canvas_tex,
                canvas_tex_size: (0, 0),
                ui_textures: HashMap::new(),
                ui_vertex_bytes: Vec::new(),
                canvas_upload: Vec::new(),
            })
        }
    }

    pub fn upload_canvas(&mut self, canvas: &mut doodle_core::canvas::Canvas) {
        let (dirty, full) = canvas.recomposite_dirty();
        let cw = canvas.width;
        let ch = canvas.height;
        let tex_ok = self.ensure_canvas_texture(cw, ch);
        if !tex_ok {
            return;
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.canvas_tex));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            if full {
                let need = (cw as usize) * (ch as usize) * 4;
                if self.canvas_upload.len() != need {
                    self.canvas_upload.resize(need, 0);
                }
                self.canvas_upload.copy_from_slice(&canvas.composite);
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    cw as i32,
                    ch as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&self.canvas_upload)),
                );
            }
            for (tx, ty) in dirty {
                let x0 = tx * TILE;
                let y0 = ty * TILE;
                if x0 >= cw || y0 >= ch {
                    continue;
                }
                let tw = TILE.min(cw - x0) as usize;
                let th = TILE.min(ch - y0) as usize;
                let need = tw * th * 4;
                if self.canvas_upload.len() < need {
                    self.canvas_upload.resize(need, 0);
                }
                let row_bytes = tw * 4;
                for row in 0..th {
                    let src = ((y0 as usize + row) * cw as usize + x0 as usize) * 4;
                    let dst = row * row_bytes;
                    self.canvas_upload[dst..dst + row_bytes]
                        .copy_from_slice(&canvas.composite[src..src + row_bytes]);
                }
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    x0 as i32,
                    y0 as i32,
                    tw as i32,
                    th as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&self.canvas_upload[..need])),
                );
            }
        }
    }

    fn ensure_canvas_texture(&mut self, cw: u32, ch: u32) -> bool {
        if self.canvas_tex_size == (cw, ch) {
            return true;
        }
        unsafe {
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.canvas_tex));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                cw as i32,
                ch as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
        }
        self.canvas_tex_size = (cw, ch);
        true
    }

    unsafe fn apply_egui_textures(&mut self, delta: &egui::TexturesDelta) {
        for (id, image_delta) in &delta.set {
            let (w, h) = (image_delta.image.width(), image_delta.image.height());
            let mut bytes: Vec<u8> = Vec::with_capacity(w * h * 4);
            match &image_delta.image {
                egui::ImageData::Color(img) => {
                    for p in &img.pixels {
                        bytes.extend_from_slice(&p.to_array());
                    }
                }
                egui::ImageData::Font(img) => {
                    for p in img.srgba_pixels(None) {
                        bytes.extend_from_slice(&p.to_array());
                    }
                }
            }
            let existing = self.ui_textures.get(id).copied();
            if let (Some(pos), Some(tex)) = (image_delta.pos, existing) {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    pos[0] as i32,
                    pos[1] as i32,
                    w as i32,
                    h as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&bytes)),
                );
                continue;
            }
            if let Some(old) = self.ui_textures.remove(id) {
                self.gl.delete_texture(old);
            }
            match self.gl.create_texture() {
                Ok(tex) => {
                    self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                    let opts = image_delta.options;
                    let min_filter = match opts.minification {
                        egui::TextureFilter::Nearest => glow::NEAREST,
                        egui::TextureFilter::Linear => glow::LINEAR,
                    };
                    let mag_filter = match opts.magnification {
                        egui::TextureFilter::Nearest => glow::NEAREST,
                        egui::TextureFilter::Linear => glow::LINEAR,
                    };
                    let wrap = match opts.wrap_mode {
                        egui::TextureWrapMode::ClampToEdge => glow::CLAMP_TO_EDGE,
                        egui::TextureWrapMode::Repeat => glow::REPEAT,
                        egui::TextureWrapMode::MirroredRepeat => glow::MIRRORED_REPEAT,
                    };
                    self.gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        min_filter as i32,
                    );
                    self.gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MAG_FILTER,
                        mag_filter as i32,
                    );
                    self.gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_WRAP_S,
                        wrap as i32,
                    );
                    self.gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_WRAP_T,
                        wrap as i32,
                    );
                    self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                    self.gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        w as i32,
                        h as i32,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(&bytes)),
                    );
                    self.ui_textures.insert(*id, tex);
                }
                Err(e) => {
                    log::error!("egui texture create failed: {e}");
                }
            }
        }
    }

    unsafe fn free_egui_textures(&mut self, free: &[egui::TextureId]) {
        for id in free {
            if let Some(tex) = self.ui_textures.remove(id) {
                self.gl.delete_texture(tex);
            }
        }
    }

    unsafe fn draw_canvas(&self, screen_px: [f32; 2], params: &PaintParams) {
        self.gl.disable(glow::SCISSOR_TEST);
        self.gl.disable(glow::DEPTH_TEST);
        self.gl.disable(glow::CULL_FACE);
        self.gl.disable(glow::BLEND);
        self.gl.use_program(Some(self.canvas_prog.program));
        self.gl
            .uniform_2_f32(self.canvas_prog.u_screen.as_ref(), screen_px[0], screen_px[1]);
        self.gl.uniform_2_f32(
            self.canvas_prog.u_canvas.as_ref(),
            params.canvas_w as f32,
            params.canvas_h as f32,
        );
        self.gl.uniform_2_f32(
            self.canvas_prog.u_center.as_ref(),
            params.vp_center_px[0],
            params.vp_center_px[1],
        );
        self.gl.uniform_2_f32(
            self.canvas_prog.u_offset.as_ref(),
            params.offset_px[0],
            params.offset_px[1],
        );
        let scale = params.fit_px * params.zoom;
        let (sin, cos) = params.rotation.sin_cos();
        self.gl
            .uniform_3_f32(self.canvas_prog.u_xf.as_ref(), scale, cos, sin);
        self.gl.active_texture(glow::TEXTURE0);
        self.gl
            .bind_texture(glow::TEXTURE_2D, Some(self.canvas_tex));
        self.gl
            .uniform_1_i32(self.canvas_prog.u_tex.as_ref(), 0);
        self.gl.bind_vertex_array(Some(self.quad_vao));
        self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
        self.gl.bind_vertex_array(None);
    }

    unsafe fn draw_egui(
        &mut self,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
    ) {
        self.gl.enable(glow::SCISSOR_TEST);
        self.gl.enable(glow::BLEND);
        self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        self.gl.use_program(Some(self.egui_prog.program));
        self.gl
            .uniform_2_f32(self.egui_prog.u_screen.as_ref(), screen_px[0], screen_px[1]);
        self.gl.uniform_1_i32(self.egui_prog.u_tex.as_ref(), 0);
        self.gl.active_texture(glow::TEXTURE0);
        self.gl.bind_vertex_array(Some(self.ui_vao));
        self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.ui_vbo));

        for cp in primitives {
            let mesh = match &cp.primitive {
                egui::epaint::Primitive::Mesh(m) => m,
                egui::epaint::Primitive::Callback(_) => continue,
            };
            if mesh.indices.is_empty() {
                continue;
            }
            let c = cp.clip_rect;
            let x0 = (c.min.x * ppp).floor().max(0.0) as i32;
            let x1 = (c.max.x * ppp).ceil().min(screen_px[0]) as i32;
            let y0_top = (c.min.y * ppp).floor().max(0.0) as i32;
            let y1_top = (c.max.y * ppp).ceil().min(screen_px[1]) as i32;
            let sy = (screen_px[1] as i32 - y1_top).max(0);
            let sh = (y1_top - y0_top).max(0);
            let sw = (x1 - x0).max(0);
            if sw == 0 || sh == 0 {
                continue;
            }
            self.gl.scissor(x0, sy, sw, sh);

            let Some(&tex) = self.ui_textures.get(&mesh.texture_id) else {
                continue;
            };
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));

            self.ui_vertex_bytes.clear();
            for &idx in &mesh.indices {
                let Some(v) = mesh.vertices.get(idx as usize) else {
                    continue;
                };
                self.ui_vertex_bytes
                    .extend_from_slice(&(v.pos.x * ppp).to_le_bytes());
                self.ui_vertex_bytes
                    .extend_from_slice(&(v.pos.y * ppp).to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.uv.x.to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.uv.y.to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.color.to_array());
            }
            if self.ui_vertex_bytes.is_empty() {
                continue;
            }
            self.gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                &self.ui_vertex_bytes,
                glow::STREAM_DRAW,
            );
            let n = (self.ui_vertex_bytes.len() / 20) as i32;
            self.gl.draw_arrays(glow::TRIANGLES, 0, n);
        }
        self.gl.bind_vertex_array(None);
        self.gl.disable(glow::SCISSOR_TEST);
    }

    fn render_inner(
        &mut self,
        canvas: &mut doodle_core::canvas::Canvas,
        params: &PaintParams,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        textures_delta: &egui::TexturesDelta,
    ) {
        self.upload_canvas(canvas);
        unsafe {
            self.gl.viewport(0, 0, screen_px[0] as i32, screen_px[1] as i32);
            self.gl.clear_color(0.105, 0.113, 0.137, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.draw_canvas(screen_px, params);
            self.apply_egui_textures(textures_delta);
            self.draw_egui(screen_px, ppp, primitives);
            self.free_egui_textures(&textures_delta.free);
        }
    }
}

impl Renderer for GlBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Gles3
    }

    fn capabilities(&self) -> &BackendCapabilities {
        &self.caps
    }

    fn render(
        &mut self,
        canvas: &mut doodle_core::canvas::Canvas,
        params: &PaintParams,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        textures_delta: &egui::TexturesDelta,
    ) -> Result<(), String> {
        self.render_inner(canvas, params, screen_px, ppp, primitives, textures_delta);
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        self.egl.swap_buffers();
        Ok(())
    }
}
