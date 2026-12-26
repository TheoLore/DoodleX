use serde::{Deserialize, Serialize};

use crate::canvas::Canvas;
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushKind {
    Pen,
    Pencil,
    Marker,
    Brush,
    Airbrush,
    Ink,
    Calligraphy,
    Chalk,
    Charcoal,
    Pastel,
    Watercolor,
    Neon,
    Pixel,
    Eraser,
    Smudge,
    Blur,
}

impl BrushKind {
    pub const ALL: [BrushKind; 16] = [
        BrushKind::Pen,
        BrushKind::Pencil,
        BrushKind::Marker,
        BrushKind::Brush,
        BrushKind::Airbrush,
        BrushKind::Ink,
        BrushKind::Calligraphy,
        BrushKind::Chalk,
        BrushKind::Charcoal,
        BrushKind::Pastel,
        BrushKind::Watercolor,
        BrushKind::Neon,
        BrushKind::Pixel,
        BrushKind::Eraser,
        BrushKind::Smudge,
        BrushKind::Blur,
    ];

    pub const PAINT: [BrushKind; 13] = [
        BrushKind::Pen,
        BrushKind::Pencil,
        BrushKind::Marker,
        BrushKind::Ink,
        BrushKind::Calligraphy,
        BrushKind::Brush,
        BrushKind::Watercolor,
        BrushKind::Airbrush,
        BrushKind::Chalk,
        BrushKind::Charcoal,
        BrushKind::Pastel,
        BrushKind::Neon,
        BrushKind::Pixel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BrushKind::Pen => "Pen",
            BrushKind::Pencil => "Pencil",
            BrushKind::Marker => "Marker",
            BrushKind::Brush => "Paint Brush",
            BrushKind::Airbrush => "Airbrush",
            BrushKind::Ink => "Ink",
            BrushKind::Calligraphy => "Calligraphy",
            BrushKind::Chalk => "Chalk",
            BrushKind::Charcoal => "Charcoal",
            BrushKind::Pastel => "Pastel",
            BrushKind::Watercolor => "Watercolor",
            BrushKind::Neon => "Neon",
            BrushKind::Pixel => "Pixel",
            BrushKind::Eraser => "Eraser",
            BrushKind::Smudge => "Smudge",
            BrushKind::Blur => "Blur",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            BrushKind::Pen | BrushKind::Pencil | BrushKind::Marker | BrushKind::Brush => {
                "Basic"
            }
            BrushKind::Ink | BrushKind::Calligraphy => "Ink",
            BrushKind::Airbrush | BrushKind::Watercolor | BrushKind::Neon => "Paint",
            BrushKind::Chalk | BrushKind::Charcoal | BrushKind::Pastel => "Dry",
            BrushKind::Pixel => "Pixel",
            BrushKind::Eraser | BrushKind::Smudge | BrushKind::Blur => "Tools",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            BrushKind::Pen => "Clean, crisp line art",
            BrushKind::Pencil => "Textured graphite sketch",
            BrushKind::Marker => "Bold chisel-tip marks",
            BrushKind::Brush => "Soft bristle paint",
            BrushKind::Airbrush => "Wide, soft spray",
            BrushKind::Ink => "Dense, wet ink",
            BrushKind::Calligraphy => "Angled nib strokes",
            BrushKind::Chalk => "Dry, dusty texture",
            BrushKind::Charcoal => "Rough, smudgy grain",
            BrushKind::Pastel => "Creamy chalk color",
            BrushKind::Watercolor => "Translucent washes",
            BrushKind::Neon => "Bright glowing strokes",
            BrushKind::Pixel => "Hard-edged pixel blocks",
            BrushKind::Eraser => "Erase to transparency",
            BrushKind::Smudge => "Push and blend color",
            BrushKind::Blur => "Soften details",
        }
    }

    pub fn is_eraser(self) -> bool {
        matches!(self, BrushKind::Eraser)
    }

    pub fn is_paint(self) -> bool {
        matches!(
            self,
            BrushKind::Pen
                | BrushKind::Pencil
                | BrushKind::Marker
                | BrushKind::Brush
                | BrushKind::Airbrush
                | BrushKind::Ink
                | BrushKind::Calligraphy
                | BrushKind::Chalk
                | BrushKind::Charcoal
                | BrushKind::Pastel
                | BrushKind::Watercolor
                | BrushKind::Neon
                | BrushKind::Pixel
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BrushParams {
    /// Diameter in canvas pixels.
    pub size: f32,
    pub opacity: f32,
    pub hardness: f32,
    /// Stamp spacing as a fraction of the diameter.
    pub spacing: f32,
    pub flow: f32,
    pub pressure: bool,
    pub stabilizer: f32,
    /// Pencil / texture grain amount 0..=1.
    pub grain: f32,
}

impl BrushParams {
    pub fn for_kind(kind: BrushKind) -> Self {
        match kind {
            BrushKind::Pen => Self {
                size: 12.0,
                opacity: 1.0,
                hardness: 0.92,
                spacing: 0.08,
                flow: 1.0,
                pressure: false,
                stabilizer: 0.15,
                grain: 0.0,
            },
            BrushKind::Pencil => Self {
                size: 7.0,
                opacity: 0.95,
                hardness: 0.75,
                spacing: 0.05,
                flow: 0.55,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.6,
            },
            BrushKind::Marker => Self {
                size: 26.0,
                opacity: 0.85,
                hardness: 0.9,
                spacing: 0.04,
                flow: 0.4,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.12,
            },
            BrushKind::Brush => Self {
                size: 30.0,
                opacity: 0.95,
                hardness: 0.35,
                spacing: 0.08,
                flow: 0.7,
                pressure: false,
                stabilizer: 0.25,
                grain: 0.0,
            },
            BrushKind::Airbrush => Self {
                size: 72.0,
                opacity: 0.8,
                hardness: 0.0,
                spacing: 0.04,
                flow: 0.12,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.0,
            },
            BrushKind::Ink => Self {
                size: 16.0,
                opacity: 1.0,
                hardness: 0.98,
                spacing: 0.03,
                flow: 0.9,
                pressure: false,
                stabilizer: 0.28,
                grain: 0.0,
            },
            BrushKind::Calligraphy => Self {
                size: 34.0,
                opacity: 1.0,
                hardness: 0.96,
                spacing: 0.02,
                flow: 0.95,
                pressure: false,
                stabilizer: 0.22,
                grain: 0.0,
            },
            BrushKind::Chalk => Self {
                size: 34.0,
                opacity: 0.82,
                hardness: 0.55,
                spacing: 0.12,
                flow: 0.55,
                pressure: false,
                stabilizer: 0.12,
                grain: 0.78,
            },
            BrushKind::Charcoal => Self {
                size: 28.0,
                opacity: 0.9,
                hardness: 0.25,
                spacing: 0.09,
                flow: 0.5,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.92,
            },
            BrushKind::Pastel => Self {
                size: 26.0,
                opacity: 0.92,
                hardness: 0.7,
                spacing: 0.08,
                flow: 0.65,
                pressure: false,
                stabilizer: 0.12,
                grain: 0.55,
            },
            BrushKind::Watercolor => Self {
                size: 56.0,
                opacity: 0.55,
                hardness: 0.08,
                spacing: 0.07,
                flow: 0.16,
                pressure: false,
                stabilizer: 0.18,
                grain: 0.18,
            },
            BrushKind::Neon => Self {
                size: 20.0,
                opacity: 1.0,
                hardness: 0.2,
                spacing: 0.05,
                flow: 0.55,
                pressure: false,
                stabilizer: 0.2,
                grain: 0.0,
            },
            BrushKind::Pixel => Self {
                size: 18.0,
                opacity: 1.0,
                hardness: 1.0,
                spacing: 0.35,
                flow: 1.0,
                pressure: false,
                stabilizer: 0.0,
                grain: 0.0,
            },
            BrushKind::Eraser => Self {
                size: 28.0,
                opacity: 1.0,
                hardness: 0.8,
                spacing: 0.08,
                flow: 1.0,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.0,
            },
            BrushKind::Smudge => Self {
                size: 42.0,
                opacity: 0.7,
                hardness: 0.5,
                spacing: 0.06,
                flow: 0.6,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.0,
            },
            BrushKind::Blur => Self {
                size: 42.0,
                opacity: 0.7,
                hardness: 0.5,
                spacing: 0.06,
                flow: 0.6,
                pressure: false,
                stabilizer: 0.1,
                grain: 0.0,
            },
        }
    }

    pub fn clamped(mut self) -> Self {
        self.size = self.size.clamp(1.0, 500.0);
        self.opacity = self.opacity.clamp(0.0, 1.0);
        self.hardness = self.hardness.clamp(0.0, 1.0);
        self.spacing = self.spacing.clamp(0.01, 1.0);
        self.flow = self.flow.clamp(0.0, 1.0);
        self.stabilizer = self.stabilizer.clamp(0.0, 0.95);
        self.grain = self.grain.clamp(0.0, 1.0);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symmetry {
    None,
    Vertical,
    Horizontal,
    Both,
    Radial(u8),
}

impl Symmetry {
    pub fn is_none(self) -> bool {
        matches!(self, Symmetry::None)
    }

    pub fn label(self) -> String {
        match self {
            Symmetry::None => "Off".to_string(),
            Symmetry::Vertical => "Left / Right".to_string(),
            Symmetry::Horizontal => "Top / Bottom".to_string(),
            Symmetry::Both => "4-way".to_string(),
            Symmetry::Radial(n) => format!("Radial x{}", n.max(2)),
        }
    }
}

/// Calls `f(x, y, dir_x, dir_y)` for the original point and every mirrored copy.
pub fn for_each_symmetry<F: FnMut(f32, f32, f32, f32)>(
    sym: Symmetry,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    dx: f32,
    dy: f32,
    mut f: F,
) {
    match sym {
        Symmetry::None => f(x, y, dx, dy),
        Symmetry::Vertical => {
            f(x, y, dx, dy);
            f(width - x, y, -dx, dy);
        }
        Symmetry::Horizontal => {
            f(x, y, dx, dy);
            f(x, height - y, dx, -dy);
        }
        Symmetry::Both => {
            f(x, y, dx, dy);
            f(width - x, y, -dx, dy);
            f(x, height - y, dx, -dy);
            f(width - x, height - y, -dx, -dy);
        }
        Symmetry::Radial(n) => {
            let n = n.clamp(2, 16) as usize;
            let cx = width * 0.5;
            let cy = height * 0.5;
            let rx = x - cx;
            let ry = y - cy;
            for k in 0..n {
                let a = std::f32::consts::TAU * k as f32 / n as f32;
                let (s, c) = a.sin_cos();
                let px = cx + rx * c - ry * s;
                let py = cy + rx * s + ry * c;
                let ddx = dx * c - dy * s;
                let ddy = dx * s + dy * c;
                f(px, py, ddx, ddy);
            }
        }
    }
}

#[inline]
fn falloff(d: f32, r: f32, hardness: f32) -> f32 {
    let inner = r * hardness.clamp(0.0, 0.98);
    if d <= inner {
        1.0
    } else {
        let t = ((d - inner) / (r - inner).max(1e-4)).clamp(0.0, 1.0);
        let s = 1.0 - t;
        s * s * (3.0 - 2.0 * s)
    }
}

#[inline]
fn grain_noise(x: i32, y: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

#[inline]
pub(crate) fn over_in_place(dst: &mut [u8], src: Color, sa: f32) {
    let sa = sa.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    let da = dst[3] as f32 * (1.0 / 255.0);
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        dst[0] = 0;
        dst[1] = 0;
        dst[2] = 0;
        dst[3] = 0;
        return;
    }
    let inv = 1.0 / oa;
    let w_src = sa;
    let w_dst = da * (1.0 - sa);
    let sr = [src.r, src.g, src.b];
    for c in 0..3 {
        dst[c] = ((sr[c] as f32 * w_src + dst[c] as f32 * w_dst) * inv)
            .clamp(0.0, 255.0)
            .round() as u8;
    }
    dst[3] = (oa * 255.0).clamp(0.0, 255.0).round() as u8;
}

#[inline]
pub(crate) fn blend_locked_rgb(dst: &mut [u8], src: Color, wgt: f32) {
    // Alpha lock: only recolor pixels that already have alpha, leaving alpha untouched.
    if dst[3] == 0 {
        return;
    }
    let w = wgt.clamp(0.0, 1.0);
    let sr = [src.r, src.g, src.b];
    for c in 0..3 {
        dst[c] = (dst[c] as f32 + (sr[c] as f32 - dst[c] as f32) * w).round() as u8;
    }
}

struct RegionSnapshot {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    data: Vec<u8>,
}

fn snapshot_region(pixels: &[u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> RegionSnapshot {
    let x0c = x0.clamp(0, w as i32);
    let y0c = y0.clamp(0, h as i32);
    let x1c = x1.clamp(0, w as i32);
    let y1c = y1.clamp(0, h as i32);
    let rw = (x1c - x0c).max(0) as usize;
    let rh = (y1c - y0c).max(0) as usize;
    let mut data = vec![0u8; rw * rh * 4];
    for row in 0..rh {
        let sy = y0c as usize + row;
        let src = (sy * w as usize + x0c as usize) * 4;
        let dst = row * rw * 4;
        data[dst..dst + rw * 4].copy_from_slice(&pixels[src..src + rw * 4]);
    }
    RegionSnapshot { x0: x0c, y0: y0c, x1: x1c, y1: y1c, data }
}

impl RegionSnapshot {
    #[inline]
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x < self.x0 || y < self.y0 || x >= self.x1 || y >= self.y1 {
            return [0, 0, 0, 0];
        }
        let rw = (self.x1 - self.x0) as usize;
        let i = ((y - self.y0) as usize * rw + (x - self.x0) as usize) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }
}

/// Stamps one brush dab (plus all symmetry copies) into the active layer.
/// The caller must have started an edit session on the canvas.
pub fn stamp_dab(
    canvas: &mut Canvas,
    brush: BrushKind,
    params: &BrushParams,
    color: Color,
    x: f32,
    y: f32,
    pressure: f32,
    dir_x: f32,
    dir_y: f32,
    symmetry: Symmetry,
) {
    let p = pressure.clamp(0.0, 1.0);
    let size_scale = if params.pressure { 0.3 + 0.7 * p } else { 1.0 };
    let alpha_scale = if params.pressure { 0.35 + 0.65 * p } else { 1.0 };
    let r = (params.size * 0.5 * size_scale).max(0.35);
    let w = canvas.width as f32;
    let h = canvas.height as f32;
    let mut hits: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(16);
    for_each_symmetry(symmetry, x, y, w, h, dir_x, dir_y, |px, py, dx, dy| {
        if px >= -r - 1.0 && px <= w + r + 1.0 && py >= -r - 1.0 && py <= h + r + 1.0 {
            hits.push((px, py, dx, dy));
        }
    });
    for (cx, cy, dx, dy) in hits {
        stamp_single(canvas, brush, params, color, cx, cy, r, alpha_scale, dx, dy);
    }
}

#[allow(clippy::too_many_arguments)]
fn stamp_single(
    canvas: &mut Canvas,
    brush: BrushKind,
    params: &BrushParams,
    color: Color,
    cx: f32,
    cy: f32,
    r: f32,
    alpha_scale: f32,
    dir_x: f32,
    dir_y: f32,
) {
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x0 = ((cx - r - 1.0).floor() as i32).clamp(0, cw);
    let y0 = ((cy - r - 1.0).floor() as i32).clamp(0, ch);
    let x1 = ((cx + r + 1.0).ceil() as i32).clamp(0, cw);
    let y1 = ((cy + r + 1.0).ceil() as i32).clamp(0, ch);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    canvas.edit_record_rect(x0, y0, x1, y1);
    let layer_id = match &canvas.edit {
        Some(e) => e.layer_id,
        None => return,
    };
    let li = match canvas.layers.iter().position(|l| l.id == layer_id) {
        Some(i) => i,
        None => return,
    };
    let full_w = canvas.width as usize;
    let full_h = canvas.height as usize;
    let r2 = r * r;
    let alpha_locked = canvas.layers[li].alpha_locked;

    // Snapshot region for blur (reads neighboring pixels without feedback).
    let region = if matches!(brush, BrushKind::Blur) {
        let snap_x0 = x0 - 2;
        let snap_y0 = y0 - 2;
        let snap_x1 = x1 + 2;
        let snap_y1 = y1 + 2;
        Some(snapshot_region(
            &canvas.layers[li].pixels,
            canvas.width,
            canvas.height,
            snap_x0,
            snap_y0,
            snap_x1,
            snap_y1,
        ))
    } else {
        None
    };

    let Canvas {
        layers, selection, ..
    } = canvas;
    let layer = &mut layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    let sel_mask = selection.as_ref().map(|s| &s.mask);

    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let ddx = fx - cx;
            let ddy = fy - cy;
            let d2 = ddx * ddx + ddy * ddy;
            if d2 > r2 * 4.0 {
                continue;
            }
            let (d, hard_shape) = match brush {
                BrushKind::Pixel => (ddx.abs().max(ddy.abs()), true),
                BrushKind::Calligraphy | BrushKind::Marker => {
                    let angle = if matches!(brush, BrushKind::Calligraphy) {
                        -0.6f32
                    } else {
                        0.35f32
                    };
                    let aspect = if matches!(brush, BrushKind::Calligraphy) {
                        0.22f32
                    } else {
                        0.45f32
                    };
                    let (sin, cos) = angle.sin_cos();
                    let rx = ddx * cos + ddy * sin;
                    let ry = -ddx * sin + ddy * cos;
                    ((rx * rx + (ry / aspect) * (ry / aspect)).sqrt(), false)
                }
                _ => (d2.sqrt(), false),
            };
            if d > r {
                continue;
            }
            let cov = if hard_shape {
                1.0
            } else {
                falloff(d, r, params.hardness)
            };
            if cov <= 0.0005 {
                continue;
            }
            let idx = ((py as usize) * full_w + px as usize) * 4;
            let mut sa = params.flow * params.opacity * alpha_scale * cov;
            if params.grain > 0.0 {
                let dry = matches!(
                    brush,
                    BrushKind::Pencil
                        | BrushKind::Chalk
                        | BrushKind::Charcoal
                        | BrushKind::Pastel
                );
                if dry {
                    let coarse = grain_noise(px >> 1, py >> 1);
                    if coarse < params.grain * 0.42 {
                        continue;
                    }
                }
                let n = grain_noise(px, py);
                let strength = if dry { params.grain * 0.9 } else { params.grain };
                sa *= 1.0 - strength * n;
            }
            if let Some(mask) = sel_mask {
                sa *= mask[(py as usize) * full_w + px as usize] as f32 * (1.0 / 255.0);
            }
            if sa <= 0.0005 {
                continue;
            }
            sa = sa.clamp(0.0, 1.0);

            match brush {
                BrushKind::Eraser => {
                    if alpha_locked {
                        continue;
                    }
                    let dst = &mut pixels[idx..idx + 4];
                    let a = dst[3] as f32;
                    let na = (a * (1.0 - sa)).round() as u8;
                    if na == 0 {
                        dst[0] = 0;
                        dst[1] = 0;
                        dst[2] = 0;
                        dst[3] = 0;
                    } else {
                        dst[3] = na;
                    }
                }
                BrushKind::Smudge => {
                    let len = (dir_x * dir_x + dir_y * dir_y).sqrt();
                    if len < 0.01 {
                        continue;
                    }
                    let sx = (fx - dir_x / len * r * 0.55).floor() as i32;
                    let sy = (fy - dir_y / len * r * 0.55).floor() as i32;
                    if sx < 0 || sy < 0 || sx >= cw || sy >= ch {
                        continue;
                    }
                    let si = ((sy as usize) * full_w + sx as usize) * 4;
                    let s = Color::new(pixels[si], pixels[si + 1], pixels[si + 2], pixels[si + 3]);
                    let dst = &mut pixels[idx..idx + 4];
                    if alpha_locked {
                        blend_locked_rgb(dst, s, sa);
                    } else {
                        over_in_place(dst, s, sa);
                    }
                }
                BrushKind::Blur => {
                    let Some(reg) = region.as_ref() else { continue };
                    let (mut ar, mut ag, mut ab, mut aa, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
                    for oy in -1..=1 {
                        for ox in -1..=1 {
                            let s = reg.get(px + ox, py + oy);
                            let a = s[3] as u32;
                            ar += s[0] as u32 * a;
                            ag += s[1] as u32 * a;
                            ab += s[2] as u32 * a;
                            aa += a;
                            n += 1;
                        }
                    }
                    if aa == 0 || n == 0 {
                        continue;
                    }
                    let inv = 1.0 / aa as f32;
                    let s = Color::new(
                        (ar as f32 * inv).round() as u8,
                        (ag as f32 * inv).round() as u8,
                        (ab as f32 * inv).round() as u8,
                        (aa as f32 / n as f32).round() as u8,
                    );
                    let dst = &mut pixels[idx..idx + 4];
                    if alpha_locked {
                        blend_locked_rgb(dst, s, sa);
                    } else {
                        over_in_place(dst, s, sa);
                    }
                }
                _ => {
                    let (src_color, src_alpha) = if matches!(brush, BrushKind::Neon) {
                        let core = (1.0 - d / r).clamp(0.0, 1.0).powf(2.5);
                        let lighten = |v: u8| -> u8 {
                            (v as f32 + (255.0 - v as f32) * core * 0.82).round() as u8
                        };
                        (
                            Color::new(
                                lighten(color.r),
                                lighten(color.g),
                                lighten(color.b),
                                color.a,
                            ),
                            (sa * (0.58 + 0.42 * core)).clamp(0.0, 1.0),
                        )
                    } else {
                        (color, sa)
                    };
                    let dst = &mut pixels[idx..idx + 4];
                    if alpha_locked {
                        blend_locked_rgb(dst, src_color, src_alpha);
                    } else {
                        over_in_place(dst, src_color, src_alpha);
                    }
                }
            }
            let _ = full_h;
        }
    }
}

/// Live stroke state: handles input smoothing, spacing interpolation, pressure
/// interpolation and committing the tile diff to history.
pub struct StrokeRuntime {
    pub brush: BrushKind,
    pub params: BrushParams,
    pub color: Color,
    pub symmetry: Symmetry,
    pub active: bool,
    anchor_x: f32,
    anchor_y: f32,
    anchor_p: f32,
    smooth_x: f32,
    smooth_y: f32,
    has_smooth: bool,
}

impl StrokeRuntime {
    pub fn new(brush: BrushKind, params: BrushParams, color: Color, symmetry: Symmetry) -> Self {
        Self {
            brush,
            params: params.clamped(),
            color,
            symmetry,
            active: false,
            anchor_x: 0.0,
            anchor_y: 0.0,
            anchor_p: 1.0,
            smooth_x: 0.0,
            smooth_y: 0.0,
            has_smooth: false,
        }
    }

    pub fn begin(&mut self, canvas: &mut Canvas, x: f32, y: f32, pressure: f32) {
        if self.active {
            return;
        }
        self.active = true;
        canvas.edit_start();
        let p = if self.params.pressure {
            pressure.clamp(0.02, 1.0)
        } else {
            1.0
        };
        self.anchor_x = x;
        self.anchor_y = y;
        self.anchor_p = p;
        self.smooth_x = x;
        self.smooth_y = y;
        self.has_smooth = true;
        if self.brush != BrushKind::Smudge {
            self.stamp(canvas, x, y, p, 0.0, 0.0);
        }
    }

    pub fn extend(&mut self, canvas: &mut Canvas, x: f32, y: f32, pressure: f32) {
        if !self.active {
            return;
        }
        let p = if self.params.pressure {
            pressure.clamp(0.02, 1.0)
        } else {
            1.0
        };
        let stab = self.params.stabilizer.clamp(0.0, 0.95);
        let (tx, ty) = if self.has_smooth {
            (
                self.smooth_x + (x - self.smooth_x) * (1.0 - stab),
                self.smooth_y + (y - self.smooth_y) * (1.0 - stab),
            )
        } else {
            (x, y)
        };
        self.smooth_x = tx;
        self.smooth_y = ty;
        self.has_smooth = true;

        let dx = tx - self.anchor_x;
        let dy = ty - self.anchor_y;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (self.params.size * self.params.spacing).clamp(0.5, 512.0);
        if dist < 1e-4 {
            return;
        }
        let count = (dist / step).floor() as i32;
        if count <= 0 {
            return;
        }
        let dir_x = dx / dist;
        let dir_y = dy / dist;
        for i in 1..=count {
            let t = (i as f32 * step) / dist;
            let px = self.anchor_x + dx * t;
            let py = self.anchor_y + dy * t;
            let pp = self.anchor_p + (p - self.anchor_p) * t;
            self.stamp(canvas, px, py, pp, dir_x, dir_y);
        }
        let last_t = (count as f32 * step) / dist;
        self.anchor_x += dx * last_t;
        self.anchor_y += dy * last_t;
        self.anchor_p += (p - self.anchor_p) * last_t;
    }

    fn stamp(&self, canvas: &mut Canvas, x: f32, y: f32, p: f32, dx: f32, dy: f32) {
        stamp_dab(
            canvas,
            self.brush,
            &self.params,
            self.color,
            x,
            y,
            p,
            dx,
            dy,
            self.symmetry,
        );
    }

    /// Commit the stroke. Returns None when nothing was painted.
    pub fn finish(&mut self, canvas: &mut Canvas) -> Option<crate::canvas::TileDiff> {
        if !self.active {
            return None;
        }
        self.active = false;
        let diff = canvas.edit_finish();
        diff.filter(|d| !d.is_empty())
    }

    /// Cancel the stroke and roll back everything it painted.
    pub fn cancel(&mut self, canvas: &mut Canvas) {
        if !self.active {
            return;
        }
        self.active = false;
        canvas.edit_cancel();
    }
}
