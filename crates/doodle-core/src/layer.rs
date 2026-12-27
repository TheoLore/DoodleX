use std::sync::Arc;

use crate::blend::BlendMode;
use crate::color::Color;
use crate::vector::VectorElement;

/// One raster layer. Pixels are straight-alpha sRGBA, row major, width * height * 4 bytes.
/// The pixel buffer is reference counted so snapshots / undo entries are cheap.
#[derive(Clone)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub pixels: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub opacity: f32,
    pub blend: BlendMode,
    pub visible: bool,
    pub alpha_locked: bool,
    pub clipping: bool,
    /// `Some` marks a live vector layer whose pixel buffer is its rendered cache.
    pub vectors: Option<Vec<VectorElement>>,
}

impl Layer {
    pub fn new(id: u64, name: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            name: name.into(),
            pixels: Arc::new(vec![0u8; width as usize * height as usize * 4]),
            width,
            height,
            opacity: 1.0,
            blend: BlendMode::Normal,
            visible: true,
            alpha_locked: false,
            clipping: false,
            vectors: None,
        }
    }

    pub fn from_pixels(
        id: u64,
        name: impl Into<String>,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Result<Self, String> {
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(format!(
                "pixel buffer has {} bytes, expected {}",
                pixels.len(),
                expected
            ));
        }
        let mut layer = Self::new(id, name, width, height);
        layer.pixels = Arc::new(pixels);
        Ok(layer)
    }

    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> Color {
        if x >= self.width || y >= self.height {
            return Color::TRANSPARENT;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let p = &self.pixels[i..i + 4];
        Color::new(p[0], p[1], p[2], p[3])
    }

    #[inline]
    pub fn set_pixel(&mut self, x: u32, y: u32, c: Color) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let p = Arc::make_mut(&mut self.pixels);
        p[i] = c.r;
        p[i + 1] = c.g;
        p[i + 2] = c.b;
        p[i + 3] = c.a;
    }

    pub fn pixels_mut(&mut self) -> &mut Vec<u8> {
        Arc::make_mut(&mut self.pixels)
    }

    pub fn clear(&mut self) {
        let p = Arc::make_mut(&mut self.pixels);
        p.fill(0);
    }

    pub fn fill(&mut self, c: Color) {
        let p = Arc::make_mut(&mut self.pixels);
        for px in p.chunks_exact_mut(4) {
            px[0] = c.r;
            px[1] = c.g;
            px[2] = c.b;
            px[3] = c.a;
        }
    }

    pub fn bytes_used(&self) -> usize {
        self.pixels.len()
    }
}
