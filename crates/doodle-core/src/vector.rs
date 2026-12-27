//! Editable vector shapes stored on vector layers.

use serde::{Deserialize, Serialize};

use crate::brush::over_in_place;
use crate::color::Color;
use crate::shape::{self, ShapeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VectorKind {
    Line,
    Rectangle,
    Ellipse,
}

impl VectorKind {
    pub const ALL: [VectorKind; 3] = [
        VectorKind::Line,
        VectorKind::Rectangle,
        VectorKind::Ellipse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VectorKind::Line => "Line",
            VectorKind::Rectangle => "Rectangle",
            VectorKind::Ellipse => "Ellipse",
        }
    }

    pub fn shape_kind(self) -> ShapeKind {
        match self {
            VectorKind::Line => ShapeKind::Line,
            VectorKind::Rectangle => ShapeKind::Rectangle,
            VectorKind::Ellipse => ShapeKind::Ellipse,
        }
    }

    pub fn from_shape(kind: ShapeKind) -> Self {
        match kind {
            ShapeKind::Line => VectorKind::Line,
            ShapeKind::Rectangle => VectorKind::Rectangle,
            ShapeKind::Ellipse => VectorKind::Ellipse,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorElement {
    pub id: u64,
    pub kind: VectorKind,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub color: Color,
    pub width: f32,
    pub filled: bool,
    pub opacity: f32,
}

impl VectorElement {
    pub fn bounds(&self) -> [f32; 4] {
        let pad = (self.width * 0.5).max(0.5) + 2.0;
        [
            self.start[0].min(self.end[0]) - pad,
            self.start[1].min(self.end[1]) - pad,
            self.start[0].max(self.end[0]) + pad,
            self.start[1].max(self.end[1]) + pad,
        ]
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.start[0] += dx;
        self.start[1] += dy;
        self.end[0] += dx;
        self.end[1] += dy;
    }

    fn geometry(&self) -> (f32, f32, f32, f32, f32, f32, f32) {
        let radius = (self.width * 0.5).max(0.5);
        let cx = (self.start[0] + self.end[0]) * 0.5;
        let cy = (self.start[1] + self.end[1]) * 0.5;
        let hx = (self.end[0] - self.start[0]).abs() * 0.5;
        let hy = (self.end[1] - self.start[1]).abs() * 0.5;
        (radius, cx, cy, hx, hy, hx.max(radius), hy.max(radius))
    }

    fn distance(&self, fx: f32, fy: f32) -> f32 {
        let (radius, cx, cy, hx, hy, rx, ry) = self.geometry();
        match self.kind {
            VectorKind::Line => shape::sdf_line(fx, fy, self.start[0], self.start[1], self.end[0], self.end[1]) - radius,
            VectorKind::Rectangle => shape::sdf_rect(fx, fy, cx, cy, hx, hy),
            VectorKind::Ellipse => shape::sdf_ellipse(fx, fy, cx, cy, rx, ry),
        }
    }

    pub fn hit_test(&self, x: f32, y: f32, tolerance: f32) -> bool {
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let b = self.bounds();
        let tol = tolerance.max(0.0);
        if x < b[0] - tol || y < b[1] - tol || x > b[2] + tol || y > b[3] + tol {
            return false;
        }
        let (radius, ..) = self.geometry();
        let d = self.distance(x, y);
        shape::coverage(d, radius + tol, self.filled) > 0.02
            || (self.kind == VectorKind::Line && d <= tol)
            || (self.filled && d <= tol)
    }
}

/// Builds a transparent RGBA layer and draws all vector elements onto it in order.
pub fn render_vector_layer(width: u32, height: u32, elements: &[VectorElement]) -> Vec<u8> {
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    for element in elements {
        draw_vector_onto(&mut pixels, width, height, element);
    }
    pixels
}

/// Draws one vector element onto an RGBA pixel buffer using the same SDF coverage
/// as the raster shape tools.
pub fn draw_vector_onto(pixels: &mut [u8], width: u32, height: u32, element: &VectorElement) {
    let opacity = element.opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 || width == 0 || height == 0 {
        return;
    }
    let (radius, ..) = element.geometry();
    let pad = radius + 2.0;
    let x0 = (element.start[0].min(element.end[0]) - pad).floor() as i32;
    let y0 = (element.start[1].min(element.end[1]) - pad).floor() as i32;
    let x1 = (element.start[0].max(element.end[0]) + pad).ceil() as i32 + 1;
    let y1 = (element.start[1].max(element.end[1]) + pad).ceil() as i32 + 1;
    let bx0 = x0.clamp(0, width as i32);
    let by0 = y0.clamp(0, height as i32);
    let bx1 = x1.clamp(0, width as i32);
    let by1 = y1.clamp(0, height as i32);
    if bx1 <= bx0 || by1 <= by0 {
        return;
    }
    let stride = width as usize;
    for py in by0..by1 {
        let fy = py as f32 + 0.5;
        for px in bx0..bx1 {
            let fx = px as f32 + 0.5;
            let d = element.distance(fx, fy);
            let cov = shape::coverage(d, radius, element.filled);
            let sa = cov * opacity;
            if sa <= 0.001 {
                continue;
            }
            let idx = ((py as usize) * stride + px as usize) * 4;
            over_in_place(&mut pixels[idx..idx + 4], element.color, sa);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red() -> Color {
        Color::rgb(255, 0, 0)
    }

    fn rect(id: u64) -> VectorElement {
        VectorElement {
            id,
            kind: VectorKind::Rectangle,
            start: [10.0, 20.0],
            end: [50.0, 60.0],
            color: red(),
            width: 4.0,
            filled: true,
            opacity: 1.0,
        }
    }

    #[test]
    fn vector_hit_test_translate_bounds_and_render() {
        let mut e = rect(1);
        assert!(e.hit_test(12.0, 22.0, 2.0));
        assert!(!e.hit_test(90.0, 40.0, 2.0));
        e.translate(10.0, -5.0);
        assert_eq!(e.start, [20.0, 15.0]);
        assert_eq!(e.end, [60.0, 55.0]);
        assert!(e.hit_test(40.0, 35.0, 2.0));
        assert!(!e.hit_test(12.0, 22.0, 2.0));
        let pixels = render_vector_layer(80, 80, &[e]);
        let at = |x: usize, y: usize| pixels[(y * 80 + x) * 4..(y * 80 + x) * 4 + 4].to_vec();
        assert_eq!(at(40, 35), vec![255, 0, 0, 255]);
        assert_eq!(at(2, 2), vec![0, 0, 0, 0]);
    }

    #[test]
    fn outline_and_filled_coverage_respond_to_hit_region() {
        let mut e = rect(2);
        e.filled = false;
        let pixels = render_vector_layer(80, 80, &[e.clone()]);
        let center = (40 * 80 + 35) * 4;
        let border = (20 * 80 + 20) * 4;
        assert!(pixels[border + 3] > 0);
        assert_eq!(pixels[center + 3], 0);
        assert!(e.hit_test(20.0, 20.0, 3.0));
        assert!(!e.hit_test(40.0, 35.0, 3.0));
    }
}
