//! Comic frame divider and procedural material generator.
//!
//! Provides two real, pixel-accurate creative systems with zero external assets:
//! 1. Comic panel layouts (margins, gutters, crisp anti-aliased borders, panel fills).
//! 2. Procedural materials (halftone dots, screentone lines, crosshatch, manga speed
//!    lines, checkerboard, comic speech/burst bubbles).

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameLayout {
    TwoVertical,
    TwoHorizontal,
    ThreeStack,
    FourKoma,
    Grid2x2,
    HeroTop,
    Grid2x3,
}

impl FrameLayout {
    pub const ALL: [FrameLayout; 7] = [
        FrameLayout::TwoVertical,
        FrameLayout::TwoHorizontal,
        FrameLayout::ThreeStack,
        FrameLayout::FourKoma,
        FrameLayout::Grid2x2,
        FrameLayout::HeroTop,
        FrameLayout::Grid2x3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FrameLayout::TwoVertical => "2 Side",
            FrameLayout::TwoHorizontal => "2 Stack",
            FrameLayout::ThreeStack => "3 Tier",
            FrameLayout::FourKoma => "4-Koma",
            FrameLayout::Grid2x2 => "2 x 2",
            FrameLayout::HeroTop => "Hero + 2",
            FrameLayout::Grid2x3 => "2 x 3",
        }
    }

    /// Returns normalized panel rectangles `(x0, y0, x1, y1)` within `[0, 1]^2`.
    pub fn rects(self, gap_x: f32, gap_y: f32) -> Vec<(f32, f32, f32, f32)> {
        match self {
            FrameLayout::TwoVertical => {
                let w = ((1.0 - gap_x) * 0.5).max(0.05);
                vec![(0.0, 0.0, w, 1.0), (w + gap_x, 0.0, 1.0, 1.0)]
            }
            FrameLayout::TwoHorizontal => {
                let h = ((1.0 - gap_y) * 0.5).max(0.05);
                vec![(0.0, 0.0, 1.0, h), (0.0, h + gap_y, 1.0, 1.0)]
            }
            FrameLayout::ThreeStack => {
                let h = ((1.0 - gap_y * 2.0) / 3.0).max(0.05);
                vec![
                    (0.0, 0.0, 1.0, h),
                    (0.0, h + gap_y, 1.0, h * 2.0 + gap_y),
                    (0.0, h * 2.0 + gap_y * 2.0, 1.0, 1.0),
                ]
            }
            FrameLayout::FourKoma => {
                let h = ((1.0 - gap_y * 3.0) / 4.0).max(0.05);
                (0..4)
                    .map(|i| {
                        let y0 = i as f32 * (h + gap_y);
                        (0.0, y0, 1.0, (y0 + h).min(1.0))
                    })
                    .collect()
            }
            FrameLayout::Grid2x2 => {
                let w = ((1.0 - gap_x) * 0.5).max(0.05);
                let h = ((1.0 - gap_y) * 0.5).max(0.05);
                vec![
                    (0.0, 0.0, w, h),
                    (w + gap_x, 0.0, 1.0, h),
                    (0.0, h + gap_y, w, 1.0),
                    (w + gap_x, h + gap_y, 1.0, 1.0),
                ]
            }
            FrameLayout::HeroTop => {
                let h0 = ((1.0 - gap_y) * 0.54).max(0.1);
                let w = ((1.0 - gap_x) * 0.5).max(0.05);
                vec![
                    (0.0, 0.0, 1.0, h0),
                    (0.0, h0 + gap_y, w, 1.0),
                    (w + gap_x, h0 + gap_y, 1.0, 1.0),
                ]
            }
            FrameLayout::Grid2x3 => {
                let w = ((1.0 - gap_x) * 0.5).max(0.05);
                let h = ((1.0 - gap_y * 2.0) / 3.0).max(0.05);
                let mut out = Vec::with_capacity(6);
                for row in 0..3 {
                    let y0 = row as f32 * (h + gap_y);
                    let y1 = (y0 + h).min(1.0);
                    out.push((0.0, y0, w, y1));
                    out.push((w + gap_x, y0, 1.0, y1));
                }
                out
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FrameOptions {
    pub layout: FrameLayout,
    pub margin: f32,
    pub gutter: f32,
    pub border_width: f32,
    pub border_color: Color,
    pub fill_gutters: bool,
    pub gutter_color: Color,
}

impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            layout: FrameLayout::Grid2x2,
            margin: 36.0,
            gutter: 24.0,
            border_width: 5.0,
            border_color: Color::BLACK,
            fill_gutters: true,
            gutter_color: Color::WHITE,
        }
    }
}

#[inline]
fn blend_over(dst: &mut [u8], src: Color, sa: f32) {
    let sa = sa.clamp(0.0, 1.0);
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

/// Render comic panel borders (and optional white/colored gutters) onto the active layer.
pub fn render_frame_layout(canvas: &mut Canvas, opts: &FrameOptions) -> Option<TileDiff> {
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    if w < 16 || h < 16 {
        return None;
    }
    let fw = w as f32;
    let fh = h as f32;
    let margin = opts.margin.clamp(0.0, fw.min(fh) * 0.35);
    let inner_w = (fw - margin * 2.0).max(8.0);
    let inner_h = (fh - margin * 2.0).max(8.0);
    let gap_x = (opts.gutter.clamp(0.0, inner_w * 0.3)) / inner_w;
    let gap_y = (opts.gutter.clamp(0.0, inner_h * 0.3)) / inner_h;
    let bw = opts.border_width.clamp(1.0, 48.0);

    let panels: Vec<(f32, f32, f32, f32)> = opts
        .layout
        .rects(gap_x, gap_y)
        .into_iter()
        .map(|(x0, y0, x1, y1)| {
            (
                margin + x0 * inner_w,
                margin + y0 * inner_h,
                margin + x1 * inner_w,
                margin + y1 * inner_h,
            )
        })
        .collect();

    canvas.edit_start();
    canvas.edit_record_all();
    let li = canvas.active.min(canvas.layers.len() - 1);
    let pixels = Arc::make_mut(&mut canvas.layers[li].pixels);
    let border_a = opts.border_color.a as f32 / 255.0;
    let gutter_a = opts.gutter_color.a as f32 / 255.0;

    for y in 0..h {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let mut inside_any = false;
            let mut border_cov = 0.0_f32;
            for &(x0, y0, x1, y1) in &panels {
                if px >= x0 && px <= x1 && py >= y0 && py <= y1 {
                    inside_any = true;
                    let d_edge = (px - x0).min(x1 - px).min(py - y0).min(y1 - py);
                    let c = (bw + 0.5 - d_edge).clamp(0.0, 1.0);
                    if c > border_cov {
                        border_cov = c;
                    }
                }
            }
            let off = (y * w + x) * 4;
            let dst = &mut pixels[off..off + 4];
            if !inside_any {
                if opts.fill_gutters && gutter_a > 0.0 {
                    blend_over(dst, opts.gutter_color, gutter_a);
                }
            } else if border_cov > 0.0 && border_a > 0.0 {
                blend_over(dst, opts.border_color, border_a * border_cov);
            }
        }
    }

    canvas.mark_all_dirty();
    canvas.edit_finish().filter(|d| !d.is_empty())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    Halftone,
    Lines,
    Crosshatch,
    Checker,
    SpeedLines,
    SpeechBubble,
    BurstBubble,
}

impl MaterialKind {
    pub const ALL: [MaterialKind; 7] = [
        MaterialKind::Halftone,
        MaterialKind::Lines,
        MaterialKind::Crosshatch,
        MaterialKind::Checker,
        MaterialKind::SpeedLines,
        MaterialKind::SpeechBubble,
        MaterialKind::BurstBubble,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MaterialKind::Halftone => "Halftone",
            MaterialKind::Lines => "Tone Lines",
            MaterialKind::Crosshatch => "Crosshatch",
            MaterialKind::Checker => "Checker",
            MaterialKind::SpeedLines => "Speed Lines",
            MaterialKind::SpeechBubble => "Bubble",
            MaterialKind::BurstBubble => "Burst",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MaterialOptions {
    pub kind: MaterialKind,
    pub scale: f32,
    pub density: f32,
    pub angle_deg: f32,
    pub opacity: f32,
    pub color: Color,
}

impl Default for MaterialOptions {
    fn default() -> Self {
        Self {
            kind: MaterialKind::Halftone,
            scale: 20.0,
            density: 0.42,
            angle_deg: 45.0,
            opacity: 0.85,
            color: Color::BLACK,
        }
    }
}

/// Render a procedural material or manga element onto the active layer (respecting selection).
pub fn render_material(canvas: &mut Canvas, opts: &MaterialOptions) -> Option<TileDiff> {
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let scale = opts.scale.clamp(4.0, 256.0);
    let density = opts.density.clamp(0.08, 0.92);
    let op = opts.opacity.clamp(0.02, 1.0) * (opts.color.a as f32 / 255.0);
    if op <= 0.0 {
        return None;
    }
    let (sin, cos) = opts.angle_deg.to_radians().sin_cos();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_r = (cx * cx + cy * cy).sqrt().max(1.0);
    let sel = canvas.selection.clone();

    canvas.edit_start();
    canvas.edit_record_all();
    let li = canvas.active.min(canvas.layers.len() - 1);
    let pixels = Arc::make_mut(&mut canvas.layers[li].pixels);
    let mut changed = false;

    for y in 0..h {
        let py = y as f32 + 0.5;
        let dy = py - cy;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let dx = px - cx;
            let sel_m = match sel.as_ref() {
                Some(s) => s.mask_at(x as u32, y as u32) as f32 / 255.0,
                None => 1.0,
            };
            if sel_m <= 0.0 {
                continue;
            }

            let rx = dx * cos + dy * sin;
            let ry = -dx * sin + dy * cos;

            let (cov, fill_white) = match opts.kind {
                MaterialKind::Halftone => {
                    let gx = (rx / scale).rem_euclid(1.0) - 0.5;
                    let gy = (ry / scale).rem_euclid(1.0) - 0.5;
                    let d = (gx * gx + gy * gy).sqrt() * scale;
                    let rad = density * 0.5 * scale;
                    ((rad + 0.6 - d).clamp(0.0, 1.0), false)
                }
                MaterialKind::Lines => {
                    let g = (ry / scale).rem_euclid(1.0);
                    let d = (g - 0.5).abs() * scale;
                    let hw = density * 0.5 * scale;
                    ((hw + 0.6 - d).clamp(0.0, 1.0), false)
                }
                MaterialKind::Crosshatch => {
                    let g1 = (ry / scale).rem_euclid(1.0);
                    let g2 = (rx / scale).rem_euclid(1.0);
                    let hw = density * 0.35 * scale;
                    let c1 = (hw + 0.6 - (g1 - 0.5).abs() * scale).clamp(0.0, 1.0);
                    let c2 = (hw + 0.6 - (g2 - 0.5).abs() * scale).clamp(0.0, 1.0);
                    (c1.max(c2), false)
                }
                MaterialKind::Checker => {
                    let ix = (rx / scale).floor() as i32;
                    let iy = (ry / scale).floor() as i32;
                    (if (ix + iy).rem_euclid(2) == 0 { 1.0 } else { 0.0 }, false)
                }
                MaterialKind::SpeedLines => {
                    let dist = (dx * dx + dy * dy).sqrt();
                    let norm_r = dist / max_r;
                    let inner = (0.28 + (1.0 - density) * 0.38).clamp(0.15, 0.72);
                    if norm_r < inner {
                        (0.0, false)
                    } else {
                        let a = dy.atan2(dx) + PI;
                        let spokes = (scale * 1.8).clamp(16.0, 180.0);
                        let sector = (a / TAU * spokes).floor() as u32;
                        let frac = (a / TAU * spokes).fract();
                        let hash = ((sector.wrapping_mul(2654435761)) >> 16) as f32 / 65535.0;
                        let active = hash < density;
                        let width_frac = 0.06 + (norm_r - inner) * 0.45;
                        let c = if active && (frac - 0.5).abs() < width_frac * 0.5 {
                            ((norm_r - inner) / 0.15).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        (c, false)
                    }
                }
                MaterialKind::SpeechBubble => {
                    let a = (w as f32 * 0.34).max(16.0);
                    let b = (h as f32 * 0.24).max(16.0);
                    let nd = ((dx / a).powi(2) + (dy / b).powi(2)).sqrt();
                    let border_w = (scale * 0.22).clamp(2.5, 16.0);
                    let approx_px = (nd - 1.0) * a.min(b);
                    let in_border = (border_w * 0.5 + 0.7 - approx_px.abs()).clamp(0.0, 1.0);
                    let inside = approx_px < -border_w * 0.5;
                    (in_border, inside)
                }
                MaterialKind::BurstBubble => {
                    let a = (w as f32 * 0.32).max(16.0);
                    let b = (h as f32 * 0.24).max(16.0);
                    let ang = dy.atan2(dx);
                    let spikes = (scale * 0.6).round().clamp(8.0, 28.0);
                    let wave = (ang * spikes).cos().abs();
                    let spike_mod = 0.82 + wave * (0.28 + density * 0.18);
                    let nd = ((dx / (a * spike_mod)).powi(2) + (dy / (b * spike_mod)).powi(2)).sqrt();
                    let border_w = (scale * 0.2).clamp(2.5, 14.0);
                    let approx_px = (nd - 1.0) * a.min(b);
                    let in_border = (border_w * 0.5 + 0.7 - approx_px.abs()).clamp(0.0, 1.0);
                    let inside = approx_px < -border_w * 0.5;
                    (in_border, inside)
                }
            };

            let off = (y * w + x) * 4;
            let dst = &mut pixels[off..off + 4];
            if fill_white {
                blend_over(dst, Color::WHITE, op * sel_m);
                changed = true;
            }
            if cov > 0.0 {
                blend_over(dst, opts.color, op * cov * sel_m);
                changed = true;
            }
        }
    }

    if !changed {
        canvas.edit_cancel();
        return None;
    }
    canvas.mark_all_dirty();
    canvas.edit_finish().filter(|d| !d.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_opaque(c: &Canvas) -> usize {
        c.layers[0].pixels.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn frame_layouts_return_expected_panel_counts() {
        assert_eq!(FrameLayout::TwoVertical.rects(0.05, 0.05).len(), 2);
        assert_eq!(FrameLayout::TwoHorizontal.rects(0.05, 0.05).len(), 2);
        assert_eq!(FrameLayout::ThreeStack.rects(0.05, 0.05).len(), 3);
        assert_eq!(FrameLayout::FourKoma.rects(0.05, 0.05).len(), 4);
        assert_eq!(FrameLayout::Grid2x2.rects(0.05, 0.05).len(), 4);
        assert_eq!(FrameLayout::HeroTop.rects(0.05, 0.05).len(), 3);
        assert_eq!(FrameLayout::Grid2x3.rects(0.05, 0.05).len(), 6);
    }

    #[test]
    fn render_frame_layout_draws_borders_and_gutters() {
        let mut c = Canvas::new(200, 200);
        let opts = FrameOptions {
            layout: FrameLayout::Grid2x2,
            margin: 12.0,
            gutter: 12.0,
            border_width: 4.0,
            border_color: Color::BLACK,
            fill_gutters: true,
            gutter_color: Color::WHITE,
        };
        assert!(render_frame_layout(&mut c, &opts).is_some());
        // Corner margin should be gutter white
        let corner = &c.layers[0].pixels[0..4];
        assert_eq!(corner, &[255, 255, 255, 255]);
        // Center of top-left panel should remain transparent
        let p_off = (50 * 200 + 50) * 4;
        assert_eq!(c.layers[0].pixels[p_off + 3], 0);
        // Border just inside top-left panel edge (12, 50) should be opaque black
        let b_off = (50 * 200 + 13) * 4;
        assert_eq!(&c.layers[0].pixels[b_off..b_off + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn all_materials_render_pixels() {
        for kind in MaterialKind::ALL {
            let mut c = Canvas::new(128, 128);
            let opts = MaterialOptions {
                kind,
                scale: 16.0,
                density: 0.45,
                angle_deg: 30.0,
                opacity: 1.0,
                color: Color::rgb(20, 40, 80),
            };
            assert!(render_material(&mut c, &opts).is_some(), "{kind:?} returned None");
            assert!(count_opaque(&c) > 50, "{kind:?} drew too few pixels");
        }
    }
}
