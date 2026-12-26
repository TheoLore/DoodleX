pub mod gl;
pub mod spirv;
pub mod vulkan;

use std::ffi::c_void;

use doodle_core::canvas::Canvas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Vulkan,
    Gles3,
}

#[derive(Debug, Clone)]
pub struct BackendCapabilities {
    pub kind: BackendKind,
    pub max_texture_size: u32,
    pub device_name: String,
}

#[derive(Debug, Clone, Copy)]
pub struct PaintParams {
    pub canvas_w: u32,
    pub canvas_h: u32,
    pub vp_center_px: [f32; 2],
    pub offset_px: [f32; 2],
    pub fit_px: f32,
    pub zoom: f32,
    pub rotation: f32,
}

pub trait Renderer {
    fn kind(&self) -> BackendKind;
    fn capabilities(&self) -> &BackendCapabilities;
    fn render(
        &mut self,
        canvas: &mut Canvas,
        params: &PaintParams,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        textures_delta: &egui::TexturesDelta,
    ) -> Result<(), String>;
    fn present(&mut self) -> Result<(), String>;
}

pub fn create_renderer(window_ptr: *mut c_void) -> Result<Box<dyn Renderer>, String> {
    match vulkan::VulkanBackend::new(window_ptr) {
        Ok(b) => {
            log::info!(
                "Vulkan backend selected: {} (max texture {})",
                b.capabilities().device_name,
                b.capabilities().max_texture_size
            );
            return Ok(Box::new(b));
        }
        Err(e) => {
            log::warn!("Vulkan unavailable ({e}); falling back to GLES3");
        }
    }
    let b = gl::GlBackend::new(window_ptr)?;
    log::info!(
        "GLES3 backend selected: {} (max texture {})",
        b.capabilities().device_name,
        b.capabilities().max_texture_size
    );
    Ok(Box::new(b))
}
