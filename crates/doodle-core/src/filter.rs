use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    BrightnessContrast,
    HueSaturation,
    Invert,
    Grayscale,
    Sepia,
    Blur,
    Sharpen,
    Posterize,
    Threshold,
}

impl FilterKind {
    pub const ALL: [FilterKind; 9] = [
        FilterKind::BrightnessContrast,
        FilterKind::HueSaturation,
        FilterKind::Invert,
        FilterKind::Grayscale,
        FilterKind::Sepia,
        FilterKind::Blur,
        FilterKind::Sharpen,
        FilterKind::Posterize,
        FilterKind::Threshold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilterKind::BrightnessContrast => "Brightness / Contrast",
            FilterKind::HueSaturation => "Hue / Saturation",
            FilterKind::Invert => "Invert",
            FilterKind::Grayscale => "Grayscale",
            FilterKind::Sepia => "Sepia",
            FilterKind::Blur => "Blur",
            FilterKind::Sharpen => "Sharpen",
            FilterKind::Posterize => "Posterize",
            FilterKind::Threshold => "Threshold",
        }
    }

    pub fn params(self) -> FilterParams {
        match self {
            FilterKind::BrightnessContrast => FilterParams { a: 0.0, b: 0.0 },
            FilterKind::HueSaturation => FilterParams { a: 0.0, b: 0.0 },
            FilterKind::Invert => FilterParams { a: 1.0, b: 0.0 },
            FilterKind::Grayscale => FilterParams { a: 1.0, b: 0.0 },
            FilterKind::Sepia => FilterParams { a: 1.0, b: 0.0 },
            FilterKind::Blur => FilterParams { a: 8.0, b: 0.0 },
            FilterKind::Sharpen => FilterParams { a: 0.8, b: 0.0 },
            FilterKind::Posterize => FilterParams { a: 4.0, b: 0.0 },
            FilterKind::Threshold => FilterParams { a: 0.5, b: 0.0 },
        }
    }

    pub fn label_a(self) -> &'static str {
        match self {
            FilterKind::BrightnessContrast => "Brightness",
            FilterKind::HueSaturation => "Hue shift",
            FilterKind::Invert => "Strength",
            FilterKind::Grayscale => "Strength",
            FilterKind::Sepia => "Strength",
            FilterKind::Blur => "Radius",
            FilterKind::Sharpen => "Strength",
            FilterKind::Posterize => "Levels",
            FilterKind::Threshold => "Cutoff",
        }
    }

    pub fn range_a(self) -> (f32, f32) {
        match self {
            FilterKind::BrightnessContrast => (-1.0, 1.0),
            FilterKind::HueSaturation => (-180.0, 180.0),
            FilterKind::Invert => (0.0, 1.0),
            FilterKind::Grayscale => (0.0, 1.0),
            FilterKind::Sepia => (0.0, 1.0),
            FilterKind::Blur => (0.0, 40.0),
            FilterKind::Sharpen => (0.0, 2.0),
            FilterKind::Posterize => (2.0, 16.0),
            FilterKind::Threshold => (0.0, 1.0),
        }
    }

    pub fn has_b(self) -> bool {
        matches!(self, FilterKind::BrightnessContrast | FilterKind::HueSaturation)
    }

    pub fn label_b(self) -> &'static str {
        match self {
            FilterKind::BrightnessContrast => "Contrast",
            FilterKind::HueSaturation => "Saturation",
            _ => "",
        }
    }

    pub fn range_b(self) -> (f32, f32) {
        (-1.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FilterParams {
    pub a: f32,
    pub b: f32,
}

#[inline]
fn clamp_u8(v: f32) -> u8 {
    v.clamp(0.0, 255.0).round() as u8
}

#[inline]
fn filter_rgb(kind: FilterKind, p: FilterParams, rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    match kind {
        FilterKind::BrightnessContrast => {
            let br = p.a * 255.0;
            let c = p.b;
            let f = |v: f32| {
                let v = v + br;
                ((v / 255.0 - 0.5) * (1.0 + c) + 0.5) * 255.0
            };
            [f(r), f(g), f(b)]
        }
        FilterKind::HueSaturation => {
            let col = Color::new(clamp_u8(r), clamp_u8(g), clamp_u8(b), 255);
            let (h, s, v) = col.to_hsv();
            let h2 = h + p.a;
            let s2 = (s * (1.0 + p.b)).clamp(0.0, 1.0);
            let out = Color::from_hsv(h2, s2, v);
            [out.r as f32, out.g as f32, out.b as f32]
        }
        FilterKind::Invert => {
            let k = p.a.clamp(0.0, 1.0);
            [
                r + (255.0 - 2.0 * r) * k,
                g + (255.0 - 2.0 * g) * k,
                b + (255.0 - 2.0 * b) * k,
            ]
        }
        FilterKind::Grayscale => {
            let k = p.a.clamp(0.0, 1.0);
            let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            [r + (gray - r) * k, g + (gray - g) * k, b + (gray - b) * k]
        }
        FilterKind::Sepia => {
            let k = p.a.clamp(0.0, 1.0);
            let sr = (0.393 * r + 0.769 * g + 0.189 * b).min(255.0);
            let sg = (0.349 * r + 0.686 * g + 0.168 * b).min(255.0);
            let sb = (0.272 * r + 0.534 * g + 0.131 * b).min(255.0);
            [r + (sr - r) * k, g + (sg - g) * k, b + (sb - b) * k]
        }
        FilterKind::Posterize => {
            let levels = p.a.round().clamp(2.0, 16.0);
            let steps = levels - 1.0;
            let f = |v: f32| ((v / 255.0 * steps).round() / steps) * 255.0;
            [f(r), f(g), f(b)]
        }
        FilterKind::Threshold => {
            let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
            let v = if lum >= p.a.clamp(0.0, 1.0) { 255.0 } else { 0.0 };
            [v, v, v]
        }
        FilterKind::Blur | FilterKind::Sharpen => rgb,
    }
}

fn horizontal_sums(src: &[u8], w: usize, y: usize, radius: usize) -> Vec<u32> {
    let mut row = vec![0u32; w * 4];
    let mut sums = [0u32; 4];
    let add = |sums: &mut [u32; 4], x: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let i = (y * w + x) * 4;
        let a = src[i + 3] as u32;
        sums[0] += src[i] as u32 * a;
        sums[1] += src[i + 1] as u32 * a;
        sums[2] += src[i + 2] as u32 * a;
        sums[3] += a;
    };
    let sub = |sums: &mut [u32; 4], x: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let i = (y * w + x) * 4;
        let a = src[i + 3] as u32;
        sums[0] -= src[i] as u32 * a;
        sums[1] -= src[i + 1] as u32 * a;
        sums[2] -= src[i + 2] as u32 * a;
        sums[3] -= a;
    };
    let r = radius as isize;
    for k in 0..=(2 * radius) {
        add(&mut sums, k as isize - r);
    }
    for x in 0..w {
        for c in 0..4 {
            row[x * 4 + c] = sums[c];
        }
        let leaving = x as isize - r;
        let entering = x as isize + r + 1;
        sub(&mut sums, leaving);
        add(&mut sums, entering);
    }
    row
}

/// Box-blur the source layer and return the straight-alpha result for the region.
fn blur_region(
    src: &[u8],
    w: usize,
    h: usize,
    radius: usize,
    rx0: usize,
    ry0: usize,
    rx1: usize,
    ry1: usize,
) -> Vec<u8> {
    let bw = rx1 - rx0;
    let bh = ry1 - ry0;
    let mut out = vec![0u8; bw * bh * 4];
    if bw == 0 || bh == 0 {
        return out;
    }
    let win = (2 * radius + 1) as u32;
    let area = (win * win) as u32;
    let mut vsum = vec![0u32; w * 4];
    let mut ring: VecDeque<(isize, Vec<u32>)> = VecDeque::new();

    let add_row = |ring: &mut VecDeque<(isize, Vec<u32>)>,
                   vsum: &mut Vec<u32>,
                   y: isize| {
        if y < 0 || y as usize >= h {
            return;
        }
        let hs = horizontal_sums(src, w, y as usize, radius);
        for i in 0..w * 4 {
            vsum[i] += hs[i];
        }
        ring.push_back((y, hs));
    };

    let first_y = ry0 as isize - radius as isize;
    for k in 0..win {
        add_row(&mut ring, &mut vsum, first_y + k as isize);
    }
    for oy in 0..bh {
        let y = ry0 + oy;
        if oy > 0 {
            add_row(&mut ring, &mut vsum, y as isize + radius as isize);
            let low = y as isize - radius as isize - 1;
            while let Some((ry, _)) = ring.front() {
                if *ry <= low {
                    let (_, hs) = ring.pop_front().unwrap();
                    for i in 0..w * 4 {
                        vsum[i] -= hs[i];
                    }
                } else {
                    break;
                }
            }
        }
        for ox in 0..bw {
            let x = rx0 + ox;
            let i = x * 4;
            let a_sum = vsum[i + 3];
            let o = (oy * bw + ox) * 4;
            if a_sum == 0 {
                out[o] = 0;
                out[o + 1] = 0;
                out[o + 2] = 0;
                out[o + 3] = 0;
            } else {
                let half = a_sum / 2;
                out[o] = ((vsum[i] + half) / a_sum).min(255) as u8;
                out[o + 1] = ((vsum[i + 1] + half) / a_sum).min(255) as u8;
                out[o + 2] = ((vsum[i + 2] + half) / a_sum).min(255) as u8;
                let a = (a_sum + area / 2) / area;
                out[o + 3] = a.min(255) as u8;
            }
        }
    }
    out
}

/// Apply a filter to the active layer (inside the selection if one exists).
/// The whole application is a single undoable edit.
pub fn apply_filter(canvas: &mut Canvas, kind: FilterKind, params: FilterParams) -> Option<TileDiff> {
    let (bx0, by0, bx1, by1) = match canvas.selection.as_ref().and_then(|s| s.bounds) {
        Some(b) => (b.x0, b.y0, b.x1, b.y1),
        None => (0, 0, canvas.width as i32, canvas.height as i32),
    };
    if bx1 <= bx0 || by1 <= by0 {
        return None;
    }
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    let layer_id = canvas.layers[active_idx].id;
    let source: Vec<u8> = canvas.layers[active_idx].pixels.as_ref().clone();
    let alpha_locked = canvas.layers[active_idx].alpha_locked;
    let radius = params.a.round().clamp(0.0, 64.0) as usize;

    let blurred = if kind == FilterKind::Blur && radius > 0 {
        Some(blur_region(&source, w, h, radius, bx0 as usize, by0 as usize, bx1 as usize, by1 as usize))
    } else {
        None
    };

    canvas.edit_start();
    canvas.edit_record_rect(bx0, by0, bx1, by1);
    let li = canvas
        .layers
        .iter()
        .position(|l| l.id == layer_id)?;
    let sel_mask: Option<Vec<u8>> = canvas
        .selection
        .as_ref()
        .map(|s| s.mask.as_ref().to_vec());
    let layer = &mut canvas.layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    let bw = (bx1 - bx0) as usize;

    for py in by0 as usize..by1 as usize {
        for px in bx0 as usize..bx1 as usize {
            let mi = py * w + px;
            let cov = sel_mask.as_ref().map(|m| m[mi]).unwrap_or(255);
            if cov == 0 {
                continue;
            }
            let idx = mi * 4;
            let orig = [source[idx], source[idx + 1], source[idx + 2], source[idx + 3]];
            let result: [u8; 4] = match kind {
                FilterKind::Blur => match &blurred {
                    Some(b) => {
                        let oi = ((py - by0 as usize) * bw + (px - bx0 as usize)) * 4;
                        [b[oi], b[oi + 1], b[oi + 2], b[oi + 3]]
                    }
                    None => orig,
                },
                FilterKind::Sharpen => {
                    let get = |x: isize, y: isize| -> [f32; 3] {
                        let x = x.clamp(0, w as isize - 1) as usize;
                        let y = y.clamp(0, h as isize - 1) as usize;
                        let i = (y * w + x) * 4;
                        [source[i] as f32, source[i + 1] as f32, source[i + 2] as f32]
                    };
                    let s = params.a.clamp(0.0, 2.0);
                    let c = [orig[0] as f32, orig[1] as f32, orig[2] as f32];
                    let n = get(px as isize - 1, py as isize);
                    let so = get(px as isize + 1, py as isize);
                    let wv = get(px as isize, py as isize - 1);
                    let e = get(px as isize, py as isize + 1);
                    let out = [
                        c[0] + s * (4.0 * c[0] - n[0] - so[0] - wv[0] - e[0]),
                        c[1] + s * (4.0 * c[1] - n[1] - so[1] - wv[1] - e[1]),
                        c[2] + s * (4.0 * c[2] - n[2] - so[2] - wv[2] - e[2]),
                    ];
                    [
                        clamp_u8(out[0]),
                        clamp_u8(out[1]),
                        clamp_u8(out[2]),
                        orig[3],
                    ]
                }
                _ => {
                    let out = filter_rgb(
                        kind,
                        params,
                        [orig[0] as f32, orig[1] as f32, orig[2] as f32],
                    );
                    [
                        clamp_u8(out[0]),
                        clamp_u8(out[1]),
                        clamp_u8(out[2]),
                        orig[3],
                    ]
                }
            };
            let t = cov as f32 / 255.0;
            let lerp = |a: u8, b: u8| -> u8 {
                (a as f32 + (b as f32 - a as f32) * t).clamp(0.0, 255.0).round() as u8
            };
            let dst = &mut pixels[idx..idx + 4];
            dst[0] = lerp(orig[0], result[0]);
            dst[1] = lerp(orig[1], result[1]);
            dst[2] = lerp(orig[2], result[2]);
            dst[3] = if alpha_locked {
                orig[3]
            } else {
                lerp(orig[3], result[3])
            };
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::Layer;
    use crate::selection::Selection;

    fn white_canvas(w: u32, h: u32) -> Canvas {
        let mut layer = Layer::new(1, "Layer 1", w, h);
        layer.fill(Color::WHITE);
        Canvas::with_layers(w, h, vec![layer], 0, 2)
    }

    #[test]
    fn invert_full_and_selection() {
        let mut c = white_canvas(16, 16);
        apply_filter(&mut c, FilterKind::Invert, FilterKind::Invert.params()).unwrap();
        assert_eq!(c.active_layer().pixel(3, 3), Color::BLACK);

        let mut c = white_canvas(16, 16);
        c.selection = Selection::rect(16, 16, 0.0, 0.0, 8.0, 16.0);
        apply_filter(&mut c, FilterKind::Invert, FilterKind::Invert.params()).unwrap();
        assert_eq!(c.active_layer().pixel(2, 2), Color::BLACK);
        assert_eq!(c.active_layer().pixel(12, 2), Color::WHITE);
    }

    #[test]
    fn brightness_and_threshold() {
        let mut c = white_canvas(4, 4);
        apply_filter(
            &mut c,
            FilterKind::BrightnessContrast,
            FilterParams { a: -0.5, b: 0.0 },
        )
        .unwrap();
        let p = c.active_layer().pixel(1, 1);
        assert!(p.r < 200 && p.r > 100);

        let mut c = white_canvas(4, 4);
        c.active_layer_mut().set_pixel(0, 0, Color::rgb(10, 10, 10));
        c.active_layer_mut().set_pixel(1, 0, Color::rgb(240, 240, 240));
        apply_filter(
            &mut c,
            FilterKind::Threshold,
            FilterParams { a: 0.5, b: 0.0 },
        )
        .unwrap();
        assert_eq!(c.active_layer().pixel(0, 0), Color::BLACK);
        assert_eq!(c.active_layer().pixel(1, 0), Color::WHITE);
    }

    #[test]
    fn blur_smooths_edge() {
        let mut c = white_canvas(32, 32);
        for y in 0..32 {
            for x in 16..32 {
                c.active_layer_mut().set_pixel(x, y, Color::BLACK);
            }
        }
        apply_filter(&mut c, FilterKind::Blur, FilterParams { a: 4.0, b: 0.0 }).unwrap();
        let left_edge = c.active_layer().pixel(15, 10);
        let right_edge = c.active_layer().pixel(16, 10);
        assert!(left_edge.r < 230 && left_edge.r > 20);
        assert!(right_edge.r < 230 && right_edge.r > 20);
        // Far away from the edge stays untouched.
        assert_eq!(c.active_layer().pixel(2, 10), Color::WHITE);
        assert_eq!(c.active_layer().pixel(29, 10), Color::BLACK);
    }

    #[test]
    fn posterize_and_grayscale() {
        let mut c = white_canvas(4, 4);
        c.active_layer_mut().set_pixel(0, 0, Color::rgb(120, 30, 200));
        apply_filter(&mut c, FilterKind::Grayscale, FilterKind::Grayscale.params()).unwrap();
        let p = c.active_layer().pixel(0, 0);
        assert!(p.r == p.g && p.g == p.b);
        apply_filter(
            &mut c,
            FilterKind::Posterize,
            FilterParams { a: 2.0, b: 0.0 },
        )
        .unwrap();
        let p = c.active_layer().pixel(0, 0);
        assert!(p.r == 0 || p.r == 255);
    }
}
