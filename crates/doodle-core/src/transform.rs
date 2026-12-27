//! Affine layer / selection transform with premultiplied-alpha bilinear sampling.
//!
//! Supports independent X/Y scale, rotation, X/Y translation, and horizontal / vertical
//! flip around the center of the canvas (or selection bounding box when selected).

use std::sync::Arc;

use crate::canvas::Canvas;
use crate::color::Color;

#[derive(Clone, Copy, Debug)]
pub struct TransformParams {
    pub tx: f32,
    pub ty: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub angle_deg: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for TransformParams {
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            angle_deg: 0.0,
            flip_h: false,
            flip_v: false,
        }
    }
}

impl TransformParams {
    pub fn is_identity(&self) -> bool {
        self.tx.abs() < 1e-4
            && self.ty.abs() < 1e-4
            && (self.scale_x - 1.0).abs() < 1e-4
            && (self.scale_y - 1.0).abs() < 1e-4
            && self.angle_deg.abs() < 1e-4
            && !self.flip_h
            && !self.flip_v
    }
}

#[inline]
fn sample_premul_bilinear(src: &[u8], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    if x < -0.5 || y < -0.5 || x > w as f32 - 0.5 || y > h as f32 - 0.5 {
        return [0.0; 4];
    }
    let sx = (x - 0.5).clamp(0.0, (w.saturating_sub(1)) as f32);
    let sy = (y - 0.5).clamp(0.0, (h.saturating_sub(1)) as f32);
    let x0 = sx.floor() as usize;
    let y0 = sy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = sx - x0 as f32;
    let fy = sy - y0 as f32;

    let tap = |px: usize, py: usize| -> [f32; 4] {
        let i = (py * w + px) * 4;
        let a = src[i + 3] as f32 / 255.0;
        [
            src[i] as f32 * a,
            src[i + 1] as f32 * a,
            src[i + 2] as f32 * a,
            a,
        ]
    };

    let c00 = tap(x0, y0);
    let c10 = tap(x1, y0);
    let c01 = tap(x0, y1);
    let c11 = tap(x1, y1);

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

#[inline]
fn unpremul_to_color(p: [f32; 4]) -> Color {
    if p[3] <= 1e-4 {
        return Color::TRANSPARENT;
    }
    let inv = 1.0 / p[3];
    Color::new(
        (p[0] * inv).round().clamp(0.0, 255.0) as u8,
        (p[1] * inv).round().clamp(0.0, 255.0) as u8,
        (p[2] * inv).round().clamp(0.0, 255.0) as u8,
        (p[3] * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[inline]
fn over_into(dst: &mut [u8], src: Color) {
    let sa = src.a as f32 / 255.0;
    if sa <= 0.0 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return;
    }
    let inv = 1.0 / oa;
    let wd = da * (1.0 - sa);
    dst[0] = ((src.r as f32 * sa + dst[0] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
    dst[1] = ((src.g as f32 * sa + dst[1] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
    dst[2] = ((src.b as f32 * sa + dst[2] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
    dst[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Apply an affine transform to the active layer (or the selected region when a selection is active).
pub fn transform_active(canvas: &mut Canvas, params: &TransformParams) -> bool {
    if params.is_identity() {
        return false;
    }
    canvas.flatten_active_vector();
    let li = canvas.active.min(canvas.layers.len().saturating_sub(1));
    let w = canvas.layers[li].width as usize;
    let h = canvas.layers[li].height as usize;
    if w == 0 || h == 0 {
        return false;
    }

    let sel_opt = canvas
        .selection
        .as_ref()
        .filter(|s| s.width as usize == w && s.height as usize == h);

    let (pivot_x, pivot_y) = match sel_opt.and_then(|s| s.bounds) {
        Some(b) => ((b.x0 + b.x1) as f32 * 0.5, (b.y0 + b.y1) as f32 * 0.5),
        None => (w as f32 * 0.5, h as f32 * 0.5),
    };

    let sx = params.scale_x.clamp(0.05, 8.0) * if params.flip_h { -1.0 } else { 1.0 };
    let sy = params.scale_y.clamp(0.05, 8.0) * if params.flip_v { -1.0 } else { 1.0 };
    let inv_sx = 1.0 / sx;
    let inv_sy = 1.0 / sy;
    let (sin, cos) = params.angle_deg.to_radians().sin_cos();

    let old_pixels = canvas.layers[li].pixels.clone();

    // When a selection exists, extract the selected content into a source buffer and
    // erase it from the base buffer before compositing the transformed copy back.
    let (src_buf, mut dst_buf) = if let Some(sel) = sel_opt {
        let mut src = vec![0u8; w * h * 4];
        let mut dst = old_pixels.as_ref().clone();
        for y in 0..h {
            for x in 0..w {
                let m = sel.mask[y * w + x] as u32;
                if m == 0 {
                    continue;
                }
                let i = (y * w + x) * 4;
                let a = old_pixels[i + 3] as u32;
                if a > 0 {
                    src[i] = old_pixels[i];
                    src[i + 1] = old_pixels[i + 1];
                    src[i + 2] = old_pixels[i + 2];
                    src[i + 3] = ((a * m + 127) / 255) as u8;
                    let remain = ((a * (255 - m) + 127) / 255) as u8;
                    if remain == 0 {
                        dst[i] = 0;
                        dst[i + 1] = 0;
                        dst[i + 2] = 0;
                        dst[i + 3] = 0;
                    } else {
                        dst[i + 3] = remain;
                    }
                }
            }
        }
        (src, dst)
    } else {
        (old_pixels.as_ref().clone(), vec![0u8; w * h * 4])
    };

    // Inverse-map every destination pixel back into source space.
    for y in 0..h {
        let dy = (y as f32 + 0.5) - pivot_y - params.ty;
        for x in 0..w {
            let dx = (x as f32 + 0.5) - pivot_x - params.tx;
            // Undo rotation first, then undo scale/flip.
            let rx = dx * cos + dy * sin;
            let ry = -dx * sin + dy * cos;
            let u = pivot_x + rx * inv_sx;
            let v = pivot_y + ry * inv_sy;
            let sample = sample_premul_bilinear(&src_buf, w, h, u, v);
            let col = unpremul_to_color(sample);
            if col.a > 0 {
                let di = (y * w + x) * 4;
                if sel_opt.is_some() {
                    over_into(&mut dst_buf[di..di + 4], col);
                } else {
                    dst_buf[di] = col.r;
                    dst_buf[di + 1] = col.g;
                    dst_buf[di + 2] = col.b;
                    dst_buf[di + 3] = col.a;
                }
            }
        }
    }

    let pixels = Arc::make_mut(&mut canvas.layers[li].pixels);
    *pixels = dst_buf;
    canvas.mark_all_dirty();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;

    fn set_px(c: &mut Canvas, x: usize, y: usize, col: Color) {
        let w = c.width as usize;
        let i = (y * w + x) * 4;
        let p = Arc::make_mut(&mut c.layers[0].pixels);
        p[i] = col.r;
        p[i + 1] = col.g;
        p[i + 2] = col.b;
        p[i + 3] = col.a;
    }

    fn get_px(c: &Canvas, x: usize, y: usize) -> Color {
        let w = c.width as usize;
        let i = (y * w + x) * 4;
        let p = &c.layers[0].pixels;
        Color::new(p[i], p[i + 1], p[i + 2], p[i + 3])
    }

    #[test]
    fn identity_is_noop() {
        let mut c = Canvas::new(32, 32);
        assert!(!transform_active(&mut c, &TransformParams::default()));
    }

    #[test]
    fn flip_horizontal_mirrors_pixels() {
        let mut c = Canvas::new(40, 20);
        set_px(&mut c, 5, 10, Color::rgb(255, 0, 0));
        let p = TransformParams { flip_h: true, ..Default::default() };
        assert!(transform_active(&mut c, &p));
        assert_eq!(get_px(&c, 5, 10).a, 0);
        assert!(get_px(&c, 34, 10).r > 200 && get_px(&c, 34, 10).a > 200);
    }

    #[test]
    fn rotate_90_moves_top_to_right() {
        let mut c = Canvas::new(40, 40);
        for y in 4..8 {
            for x in 18..22 {
                set_px(&mut c, x, y, Color::rgb(0, 255, 0));
            }
        }
        let p = TransformParams { angle_deg: 90.0, ..Default::default() };
        assert!(transform_active(&mut c, &p));
        assert!(get_px(&c, 34, 20).g > 200);
        assert_eq!(get_px(&c, 20, 6).a, 0);
    }

    #[test]
    fn scale_up_expands_content() {
        let mut c = Canvas::new(60, 60);
        for y in 26..34 {
            for x in 26..34 {
                set_px(&mut c, x, y, Color::rgb(0, 0, 255));
            }
        }
        let before = c.layers[0].pixels.chunks_exact(4).filter(|p| p[3] > 128).count();
        let p = TransformParams { scale_x: 2.0, scale_y: 2.0, ..Default::default() };
        assert!(transform_active(&mut c, &p));
        let after = c.layers[0].pixels.chunks_exact(4).filter(|p| p[3] > 128).count();
        assert!(after > before * 3, "expected ~4x area, got before={before} after={after}");
    }

    #[test]
    fn transform_respects_selection() {
        let mut c = Canvas::new(40, 40);
        set_px(&mut c, 5, 5, Color::rgb(255, 0, 0));
        set_px(&mut c, 25, 25, Color::rgb(0, 255, 0));
        c.selection = Selection::rect(40, 40, 20.0, 20.0, 36.0, 36.0);
        let p = TransformParams { tx: -10.0, ty: 0.0, ..Default::default() };
        assert!(transform_active(&mut c, &p));
        // Unselected red pixel at (5,5) stays put.
        assert_eq!(get_px(&c, 5, 5).r, 255);
        // Selected green pixel shifted left by 10.
        assert!(get_px(&c, 15, 25).g > 200);
        assert_eq!(get_px(&c, 25, 25).a, 0);
    }
}
