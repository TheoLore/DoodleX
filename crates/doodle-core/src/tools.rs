use std::collections::VecDeque;

use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;
use crate::selection::{RectI, Selection};

#[derive(Clone, Copy, Debug)]
pub struct FillOptions {
    pub tolerance: u8,
    pub contiguous: bool,
    pub sample_all_layers: bool,
    pub alpha_lock: bool,
    pub opacity: f32,
}

impl Default for FillOptions {
    fn default() -> Self {
        Self {
            tolerance: 0,
            contiguous: true,
            sample_all_layers: false,
            alpha_lock: false,
            opacity: 1.0,
        }
    }
}

#[inline]
fn source_alpha_byte(color: Color, opacity: f32, coverage: u8) -> u8 {
    (color.a as f32 * opacity.clamp(0.0, 1.0) * coverage as f32 / 255.0)
        .clamp(0.0, 255.0)
        .round() as u8
}

#[inline]
fn over_into(dst: &mut [u8], src: Color, sa: u8) {
    let sa_f = sa as f32 / 255.0;
    if sa_f <= 0.0 {
        return;
    }
    let da_f = dst[3] as f32 / 255.0;
    let oa = sa_f + da_f * (1.0 - sa_f);
    if oa <= 0.0 {
        dst[0] = 0;
        dst[1] = 0;
        dst[2] = 0;
        dst[3] = 0;
        return;
    }
    let sr = [src.r as f32, src.g as f32, src.b as f32];
    let inv = 1.0 / oa;
    let w_dst = da_f * (1.0 - sa_f);
    for c in 0..3 {
        dst[c] = ((sr[c] * sa_f + dst[c] as f32 * w_dst) * inv)
            .clamp(0.0, 255.0)
            .round() as u8;
    }
    dst[3] = (oa * 255.0).clamp(0.0, 255.0).round() as u8;
}

#[inline]
fn lock_alpha_into(dst: &mut [u8], src: Color, sa: u8) {
    if dst[3] == 0 {
        return;
    }
    let w = sa as f32 / 255.0;
    let sr = [src.r as f32, src.g as f32, src.b as f32];
    for c in 0..3 {
        dst[c] = (dst[c] as f32 + (sr[c] - dst[c] as f32) * w)
            .clamp(0.0, 255.0)
            .round() as u8;
    }
}

fn layer_index(canvas: &Canvas, layer_id: u64) -> Option<usize> {
    canvas.layers.iter().position(|l| l.id == layer_id)
}

/// Bucket fill on the active layer.
pub fn bucket_fill(
    canvas: &mut Canvas,
    x: u32,
    y: u32,
    color: Color,
    opts: &FillOptions,
) -> Option<TileDiff> {
    if x >= canvas.width || y >= canvas.height {
        return None;
    }
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    let n = w * h;
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    if opts.sample_all_layers {
        canvas.refresh_dirty();
    }
    let sample_source: Vec<u8> = if opts.sample_all_layers {
        canvas.composite.clone()
    } else {
        canvas.layers[active_idx].pixels.as_ref().clone()
    };
    let target_i = (y as usize * w + x as usize) * 4;
    let target = Color::new(
        sample_source[target_i],
        sample_source[target_i + 1],
        sample_source[target_i + 2],
        sample_source[target_i + 3],
    );
    let tol = opts.tolerance;
    let matches = |idx: usize| -> bool {
        let p = Color::new(
            sample_source[idx],
            sample_source[idx + 1],
            sample_source[idx + 2],
            sample_source[idx + 3],
        );
        target.distance(p) <= tol
    };
    let sel: Option<&[u8]> = canvas.selection.as_ref().map(|s| s.mask.as_ref());
    let mut mask = vec![0u8; n];
    let mut x0 = usize::MAX;
    let mut y0 = usize::MAX;
    let mut x1 = 0usize;
    let mut y1 = 0usize;

    let sx = x as usize;
    let sy = y as usize;
    let start_selected = sel.map(|m| m[sy * w + sx] > 0).unwrap_or(true);
    if start_selected && matches(sy * w * 4 + sx * 4) {
        if opts.contiguous {
            let mut queue: VecDeque<(u32, u32)> = VecDeque::new();
            mask[sy * w + sx] = 1;
            x0 = sx;
            y0 = sy;
            x1 = sx + 1;
            y1 = sy + 1;
            queue.push_back((x as u32, y as u32));
            while let Some((qx, qy)) = queue.pop_front() {
                let qxi = qx as usize;
                let qyi = qy as usize;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = qxi as i32 + dx;
                    let ny = qyi as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let nxi = nx as usize;
                    let nyi = ny as usize;
                    let mi = nyi * w + nxi;
                    if mask[mi] != 0 {
                        continue;
                    }
                    if let Some(m) = sel {
                        if m[mi] == 0 {
                            continue;
                        }
                    }
                    if !matches(mi * 4) {
                        continue;
                    }
                    mask[mi] = 1;
                    x0 = x0.min(nxi);
                    y0 = y0.min(nyi);
                    x1 = x1.max(nxi + 1);
                    y1 = y1.max(nyi + 1);
                    queue.push_back((nxi as u32, nyi as u32));
                }
            }
        } else {
            for py in 0..h {
                for px in 0..w {
                    let mi = py * w + px;
                    if let Some(m) = sel {
                        if m[mi] == 0 {
                            continue;
                        }
                    }
                    if matches(mi * 4) {
                        mask[mi] = 1;
                        x0 = x0.min(px);
                        y0 = y0.min(py);
                        x1 = x1.max(px + 1);
                        y1 = y1.max(py + 1);
                    }
                }
            }
        }
    }
    if x0 == usize::MAX {
        return None;
    }
    canvas.edit_start();
    canvas.edit_record_rect(x0 as i32, y0 as i32, x1 as i32, y1 as i32);
    let layer_id = canvas.layers[active_idx].id;
    let li = layer_index(canvas, layer_id)?;
    let fill_mask = &mask;
    let (layers, selection, cw) = (&mut canvas.layers, &canvas.selection, canvas.width);
    let layer = &mut layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    let alpha_locked = opts.alpha_lock || layer.alpha_locked;
    let sel_mask = selection.as_ref().map(|s| s.mask.as_ref());
    for py in y0..y1 {
        for px in x0..x1 {
            let mi = py * cw as usize + px;
            if fill_mask[mi] == 0 {
                continue;
            }
            let cov = sel_mask.map(|m| m[mi]).unwrap_or(255);
            if cov == 0 {
                continue;
            }
            let sa = source_alpha_byte(color, opts.opacity, cov);
            let idx = mi * 4;
            let dst = &mut pixels[idx..idx + 4];
            if alpha_locked {
                lock_alpha_into(dst, color, sa);
            } else {
                over_into(dst, color, sa);
            }
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

fn selection_bounds(canvas: &Canvas) -> (i32, i32, i32, i32) {
    match canvas.selection.as_ref().and_then(|s| s.bounds) {
        Some(b) => (b.x0, b.y0, b.x1, b.y1),
        None => (0, 0, canvas.width as i32, canvas.height as i32),
    }
}

/// Linear or radial gradient from `(x0, y0)` to `(x1, y1)` on the active layer.
pub fn gradient_fill(
    canvas: &mut Canvas,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color_a: Color,
    color_b: Color,
    radial: bool,
    opacity: f32,
) -> Option<TileDiff> {
    let (bx0, by0, bx1, by1) = selection_bounds(canvas);
    if bx1 <= bx0 || by1 <= by0 {
        return None;
    }
    canvas.edit_start();
    canvas.edit_record_rect(bx0, by0, bx1, by1);
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    let layer_id = canvas.layers[active_idx].id;
    let li = layer_index(canvas, layer_id)?;
    let radius = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(1e-4);
    let dir = (x1 - x0, y1 - y0);
    let opacity = opacity.clamp(0.0, 1.0);
    let (layers, selection, cw) = (&mut canvas.layers, &canvas.selection, canvas.width);
    let layer = &mut layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    let alpha_locked = layer.alpha_locked;
    let sel_mask = selection.as_ref().map(|s| s.mask.as_ref());
    for py in by0..by1 {
        for px in bx0..bx1 {
            let mi = py as usize * cw as usize + px as usize;
            let cov = sel_mask.map(|m| m[mi]).unwrap_or(255);
            if cov == 0 {
                continue;
            }
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let t = if radial {
                ((fx - x0).powi(2) + (fy - y0).powi(2)).sqrt() / radius
            } else {
                ((fx - x0) * dir.0 + (fy - y0) * dir.1) / (radius * radius)
            };
            let t = t.clamp(0.0, 1.0);
            let c = Color::lerp(color_a, color_b, t);
            let sa = source_alpha_byte(c, opacity, cov);
            let idx = mi * 4;
            let dst = &mut pixels[idx..idx + 4];
            if alpha_locked {
                lock_alpha_into(dst, c, sa);
            } else {
                over_into(dst, c, sa);
            }
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

/// Fill the current selection (or the whole layer when nothing is selected).
pub fn fill_selection(canvas: &mut Canvas, color: Color, opacity: f32) -> Option<TileDiff> {
    let (bx0, by0, bx1, by1) = selection_bounds(canvas);
    if bx1 <= bx0 || by1 <= by0 {
        return None;
    }
    canvas.edit_start();
    canvas.edit_record_rect(bx0, by0, bx1, by1);
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    let layer_id = canvas.layers[active_idx].id;
    let li = layer_index(canvas, layer_id)?;
    let (layers, selection, cw) = (&mut canvas.layers, &canvas.selection, canvas.width);
    let layer = &mut layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    let alpha_locked = layer.alpha_locked;
    let sel_mask = selection.as_ref().map(|s| s.mask.as_ref());
    for py in by0..by1 {
        for px in bx0..bx1 {
            let mi = py as usize * cw as usize + px as usize;
            let cov = sel_mask.map(|m| m[mi]).unwrap_or(255);
            if cov == 0 {
                continue;
            }
            let sa = source_alpha_byte(color, opacity, cov);
            let idx = mi * 4;
            let dst = &mut pixels[idx..idx + 4];
            if alpha_locked {
                lock_alpha_into(dst, color, sa);
            } else {
                over_into(dst, color, sa);
            }
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

/// Clear pixels inside the current selection. Returns None when nothing is selected.
pub fn delete_selection(canvas: &mut Canvas) -> Option<TileDiff> {
    let b = canvas.selection.as_ref()?.bounds?;
    if b.is_empty() {
        return None;
    }
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    if canvas.layers[active_idx].alpha_locked {
        return None;
    }
    canvas.edit_start();
    canvas.edit_record_rect(b.x0, b.y0, b.x1, b.y1);
    let layer_id = canvas.layers[active_idx].id;
    let li = layer_index(canvas, layer_id)?;
    let (layers, selection, cw) = (&mut canvas.layers, &canvas.selection, canvas.width);
    let sel_mask = selection.as_ref().map(|s| s.mask.as_ref());
    let layer = &mut layers[li];
    let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
    for py in b.y0..b.y1 {
        for px in b.x0..b.x1 {
            let mi = py as usize * cw as usize + px as usize;
            let cov = sel_mask.map(|m| m[mi]).unwrap_or(255);
            if cov == 0 {
                continue;
            }
            let idx = mi * 4;
            let keep = 255u32 - cov as u32;
            let na = (pixels[idx + 3] as u32 * keep + 127) / 255;
            pixels[idx + 3] = na as u8;
            if na == 0 {
                pixels[idx] = 0;
                pixels[idx + 1] = 0;
                pixels[idx + 2] = 0;
            }
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

/// Clear the whole active layer as one undoable step.
pub fn clear_layer(canvas: &mut Canvas) -> Option<TileDiff> {
    canvas.edit_start();
    canvas.edit_record_all();
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    let layer = &mut canvas.layers[active_idx];
    layer.clear();
    canvas.edit_finish().filter(|d| !d.is_empty())
}

/// Magic wand: create a selection from a contiguous or global color region.
pub fn magic_wand(
    canvas: &mut Canvas,
    x: u32,
    y: u32,
    tolerance: u8,
    contiguous: bool,
    sample_all_layers: bool,
) -> Option<Selection> {
    if x >= canvas.width || y >= canvas.height {
        return None;
    }
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    let n = w * h;
    let active_idx = canvas.active.min(canvas.layers.len() - 1);
    if sample_all_layers {
        canvas.recomposite_all();
    }
    let source: Vec<u8> = if sample_all_layers {
        canvas.composite.clone()
    } else {
        canvas.layers[active_idx].pixels.as_ref().clone()
    };
    let target_i = (y as usize * w + x as usize) * 4;
    let target = Color::new(
        source[target_i],
        source[target_i + 1],
        source[target_i + 2],
        source[target_i + 3],
    );
    let matches = |idx: usize| -> bool {
        let p = Color::new(source[idx], source[idx + 1], source[idx + 2], source[idx + 3]);
        target.distance(p) <= tolerance
    };
    let mut mask = vec![0u8; n];
    let sx = x as usize;
    let sy = y as usize;
    if !matches(sy * w * 4 + sx * 4) {
        return None;
    }
    if contiguous {
        let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
        mask[sy * w + sx] = 255;
        queue.push_back((sx, sy));
        while let Some((cx, cy)) = queue.pop_front() {
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = cx as i32 + dx;
                let ny = cy as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let nxi = nx as usize;
                let nyi = ny as usize;
                let mi = nyi * w + nxi;
                if mask[mi] != 0 {
                    continue;
                }
                if matches(mi * 4) {
                    mask[mi] = 255;
                    queue.push_back((nxi, nyi));
                }
            }
        }
    } else {
        for py in 0..h {
            for px in 0..w {
                let mi = py * w + px;
                if matches(mi * 4) {
                    mask[mi] = 255;
                }
            }
        }
    }
    let mut selection = Selection::from_mask(canvas.width, canvas.height, mask, Vec::new())?;
    if let Some(b) = selection.bounds {
        selection.outline = vec![
            (b.x0 as f32, b.y0 as f32),
            (b.x1 as f32, b.y0 as f32),
            (b.x1 as f32, b.y1 as f32),
            (b.x0 as f32, b.y1 as f32),
        ];
    }
    Some(selection)
}

/// Eyedropper: sample the composite (or the active layer alone).
pub fn pick_color(canvas: &mut Canvas, x: u32, y: u32, sample_all_layers: bool) -> Option<Color> {
    if x >= canvas.width || y >= canvas.height {
        return None;
    }
    if sample_all_layers {
        canvas.recomposite_all();
        Some(canvas.composite_color(x, y))
    } else {
        let active_idx = canvas.active.min(canvas.layers.len() - 1);
        Some(canvas.layers[active_idx].pixel(x, y))
    }
}

pub fn rect_polygon(b: RectI) -> Vec<(f32, f32)> {
    vec![
        (b.x0 as f32, b.y0 as f32),
        (b.x1 as f32, b.y0 as f32),
        (b.x1 as f32, b.y1 as f32),
        (b.x0 as f32, b.y1 as f32),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::Layer;

    fn canvas_with_white(w: u32, h: u32) -> Canvas {
        let mut layer = Layer::new(1, "Layer 1", w, h);
        layer.fill(Color::WHITE);
        Canvas::with_layers(w, h, vec![layer], 0, 2)
    }

    #[test]
    fn contiguous_bucket_fill_bounded_by_black_border() {
        let mut c = canvas_with_white(32, 32);
        for i in 0..32 {
            c.active_layer_mut().set_pixel(i, 16, Color::BLACK);
        }
        let red = Color::rgb(255, 0, 0);
        let diff = bucket_fill(&mut c, 4, 4, red, &FillOptions::default()).unwrap();
        assert!(!diff.tiles.is_empty());
        assert_eq!(c.active_layer().pixel(4, 4), red);
        assert_eq!(c.active_layer().pixel(4, 20), Color::WHITE);
        assert_eq!(c.active_layer().pixel(4, 16), Color::BLACK);
    }

    #[test]
    fn bucket_tolerance_and_non_contiguous() {
        let mut c = canvas_with_white(16, 16);
        c.active_layer_mut().set_pixel(8, 8, Color::rgb(250, 250, 250));
        let opts = FillOptions {
            tolerance: 10,
            contiguous: false,
            ..Default::default()
        };
        let blue = Color::rgb(0, 0, 255);
        bucket_fill(&mut c, 0, 0, blue, &opts).unwrap();
        assert_eq!(c.active_layer().pixel(15, 15), blue);
        assert_eq!(c.active_layer().pixel(8, 8), blue);
    }

    #[test]
    fn bucket_fill_respects_selection() {
        let mut c = canvas_with_white(32, 32);
        c.selection = Selection::rect(32, 32, 0.0, 0.0, 16.0, 16.0);
        let green = Color::rgb(0, 200, 0);
        bucket_fill(&mut c, 4, 4, green, &FillOptions::default()).unwrap();
        assert_eq!(c.active_layer().pixel(4, 4), green);
        assert_eq!(c.active_layer().pixel(20, 4), Color::WHITE);
    }

    #[test]
    fn gradient_runs_and_respects_selection() {
        let mut c = canvas_with_white(32, 32);
        c.selection = Selection::rect(32, 32, 0.0, 0.0, 16.0, 32.0);
        let a = Color::rgb(255, 0, 0);
        let b = Color::rgb(0, 0, 255);
        gradient_fill(&mut c, 0.0, 0.0, 16.0, 0.0, a, b, false, 1.0).unwrap();
        let left = c.active_layer().pixel(0, 5);
        let right = c.active_layer().pixel(15, 5);
        assert!(left.r > left.b);
        assert!(right.b > right.r);
        assert_eq!(c.active_layer().pixel(24, 5), Color::WHITE);
    }

    #[test]
    fn fill_and_delete_selection() {
        let mut c = canvas_with_white(16, 16);
        c.selection = Selection::rect(16, 16, 2.0, 2.0, 8.0, 8.0);
        fill_selection(&mut c, Color::rgb(10, 20, 30), 1.0).unwrap();
        assert_eq!(c.active_layer().pixel(4, 4), Color::rgb(10, 20, 30));
        assert_eq!(c.active_layer().pixel(10, 10), Color::WHITE);
        delete_selection(&mut c).unwrap();
        assert_eq!(c.active_layer().pixel(4, 4).a, 0);
        assert_eq!(c.active_layer().pixel(10, 10), Color::WHITE);
    }

    #[test]
    fn magic_wand_and_pick_color() {
        let mut c = canvas_with_white(24, 24);
        for y in 0..24 {
            for x in 12..24 {
                c.active_layer_mut().set_pixel(x, y, Color::rgb(255, 0, 0));
            }
        }
        let sel = magic_wand(&mut c, 2, 2, 0, true, false).unwrap();
        assert_eq!(sel.bounds, Some(RectI { x0: 0, y0: 0, x1: 12, y1: 24 }));
        assert_eq!(sel.mask_at(2, 2), 255);
        assert_eq!(sel.mask_at(20, 2), 0);
        let picked = pick_color(&mut c, 20, 2, false).unwrap();
        assert_eq!(picked, Color::rgb(255, 0, 0));
        let sel2 = magic_wand(&mut c, 20, 2, 0, true, true).unwrap();
        assert_eq!(sel2.bounds, Some(RectI { x0: 12, y0: 0, x1: 24, y1: 24 }));
    }

    #[test]
    fn alpha_lock_keeps_transparency() {
        let mut c = canvas_with_white(8, 8);
        c.active_layer_mut().alpha_locked = true;
        let red = Color::rgb(255, 0, 0);
        fill_selection(&mut c, red, 1.0).unwrap();
        assert_eq!(c.active_layer().pixel(1, 1), red);
        // transparent pixel remains transparent
        c.active_layer_mut().set_pixel(0, 0, Color::TRANSPARENT);
        fill_selection(&mut c, Color::rgb(0, 255, 0), 1.0);
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);
    }
}
