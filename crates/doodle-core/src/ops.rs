use std::sync::Arc;

use crate::blend::BlendMode;
use crate::blend::composite_pixel;
use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;
use crate::layer::Layer;
use crate::selection::Selection;

/// Maximum edge length accepted by the canvas resize operation.
pub const MAX_CANVAS_EDGE: u32 = 8192;

/// Pixels copied from a layer, cropped to the selection bounds.
#[derive(Clone, Debug)]
pub struct Clipboard {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Clipboard {
    pub fn is_empty(&self) -> bool {
        self.width == 0
            || self.height == 0
            || self.pixels.chunks_exact(4).all(|p| p[3] == 0)
    }
}

fn set_output(
    canvas: &mut Canvas,
    width: u32,
    height: u32,
    layers: Vec<Layer>,
    active: usize,
    selection: Option<Selection>,
) {
    canvas.rebuild_with_layers(width, height, layers, active);
    canvas.selection = selection;
}

fn rotate_selection(sel: &Selection, clockwise: bool) -> Option<Selection> {
    let w = sel.width as usize;
    let h = sel.height as usize;
    let mut mask = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if clockwise {
                (h - 1 - y, x)
            } else {
                (y, w - 1 - x)
            };
            mask[ny * h + nx] = sel.mask[y * w + x];
        }
    }
    let outline = sel
        .outline
        .iter()
        .map(|(x, y)| {
            if clockwise {
                (h as f32 - *y, *x)
            } else {
                (*y, w as f32 - *x)
            }
        })
        .collect();
    Selection::from_mask(h as u32, w as u32, mask, outline)
}

fn flip_selection(sel: &Selection, horizontal: bool) -> Option<Selection> {
    let w = sel.width as usize;
    let h = sel.height as usize;
    let mut mask = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if horizontal { (w - 1 - x, y) } else { (x, h - 1 - y) };
            mask[ny * w + nx] = sel.mask[y * w + x];
        }
    }
    let outline = sel
        .outline
        .iter()
        .map(|(x, y)| {
            if horizontal {
                (w as f32 - *x, *y)
            } else {
                (*x, h as f32 - *y)
            }
        })
        .collect();
    Selection::from_mask(sel.width, sel.height, mask, outline)
}

fn resize_selection(
    sel: &Selection,
    new_w: u32,
    new_h: u32,
    dx: i32,
    dy: i32,
) -> Option<Selection> {
    let nw = new_w as usize;
    let nh = new_h as usize;
    let mut mask = vec![0u8; nw * nh];
    let ow = sel.width as i32;
    let oh = sel.height as i32;
    for y in 0..oh {
        let ny = y + dy;
        if ny < 0 || ny >= new_h as i32 {
            continue;
        }
        for x in 0..ow {
            let nx = x + dx;
            if nx < 0 || nx >= new_w as i32 {
                continue;
            }
            let v = sel.mask[(y * ow + x) as usize];
            if v != 0 {
                mask[ny as usize * nw + nx as usize] = v;
            }
        }
    }
    let outline = sel
        .outline
        .iter()
        .map(|(x, y)| (*x + dx as f32, *y + dy as f32))
        .collect();
    Selection::from_mask(new_w, new_h, mask, outline)
}

fn crop_selection(sel: &Selection, x0: i32, y0: i32, new_w: u32, new_h: u32) -> Option<Selection> {
    let nw = new_w as usize;
    let nh = new_h as usize;
    let mut mask = vec![0u8; nw * nh];
    let sw = sel.width as i32;
    let sh = sel.height as i32;
    for ny in 0..new_h as i32 {
        let sy = ny + y0;
        if sy < 0 || sy >= sh {
            continue;
        }
        for nx in 0..new_w as i32 {
            let sx = nx + x0;
            if sx < 0 || sx >= sw {
                continue;
            }
            mask[ny as usize * nw + nx as usize] = sel.mask[(sy * sw + sx) as usize];
        }
    }
    let outline = sel
        .outline
        .iter()
        .map(|(x, y)| (*x - x0 as f32, *y - y0 as f32))
        .collect();
    Selection::from_mask(new_w, new_h, mask, outline)
}

fn rotated_pixels(layer: &Layer, clockwise: bool) -> Vec<u8> {
    let w = layer.width as usize;
    let h = layer.height as usize;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if clockwise {
                (h - 1 - y, x)
            } else {
                (y, w - 1 - x)
            };
            let si = (y * w + x) * 4;
            let di = (ny * h + nx) * 4;
            out[di..di + 4].copy_from_slice(&layer.pixels[si..si + 4]);
        }
    }
    out
}

fn flipped_pixels(pixels: &[u8], w: usize, h: usize, horizontal: bool) -> Vec<u8> {
    let mut out = vec![0u8; pixels.len()];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if horizontal { (w - 1 - x, y) } else { (x, h - 1 - y) };
            let si = (y * w + x) * 4;
            let di = (ny * w + nx) * 4;
            out[di..di + 4].copy_from_slice(&pixels[si..si + 4]);
        }
    }
    out
}

fn resized_pixels(layer: &Layer, new_w: u32, new_h: u32, dx: i32, dy: i32) -> Vec<u8> {
    let src_w = layer.width as i32;
    let src_h = layer.height as i32;
    let mut out = vec![0u8; new_w as usize * new_h as usize * 4];
    for y in 0..src_h {
        let ny = y + dy;
        if ny < 0 || ny >= new_h as i32 {
            continue;
        }
        for x in 0..src_w {
            let nx = x + dx;
            if nx < 0 || nx >= new_w as i32 {
                continue;
            }
            let si = (y as usize * layer.width as usize + x as usize) * 4;
            let di = ((ny as usize * new_w as usize) + nx as usize) * 4;
            out[di..di + 4].copy_from_slice(&layer.pixels[si..si + 4]);
        }
    }
    out
}

fn cropped_pixels(pixels: &[u8], w: usize, x0: usize, y0: usize, nw: usize, nh: usize) -> Vec<u8> {
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        let src = ((y + y0) * w + x0) * 4;
        let dst = y * nw * 4;
        out[dst..dst + nw * 4].copy_from_slice(&pixels[src..src + nw * 4]);
    }
    out
}

/// Rotate the whole document by 90 degrees, carrying layers and selection.
pub fn rotate_canvas(canvas: &mut Canvas, clockwise: bool) -> bool {
    canvas.flatten_vectors();
    let old_w = canvas.width;
    let old_h = canvas.height;
    let new_w = old_h;
    let new_h = old_w;
    let selection = canvas
        .selection
        .as_ref()
        .and_then(|s| rotate_selection(s, clockwise));
    let active = canvas.active;
    let mut layers = std::mem::take(&mut canvas.layers);
    for layer in &mut layers {
        layer.pixels = Arc::new(rotated_pixels(layer, clockwise));
        layer.width = new_w;
        layer.height = new_h;
    }
    set_output(canvas, new_w, new_h, layers, active, selection);
    true
}

/// Mirror the whole document horizontally (left <-> right).
pub fn flip_canvas_horizontal(canvas: &mut Canvas) -> bool {
    canvas.flatten_vectors();
    let cw = canvas.width;
    let ch = canvas.height;
    let w = cw as usize;
    let h = ch as usize;
    let selection = canvas.selection.as_ref().and_then(|s| flip_selection(s, true));
    let active = canvas.active;
    let mut layers = std::mem::take(&mut canvas.layers);
    for layer in &mut layers {
        layer.pixels = Arc::new(flipped_pixels(&layer.pixels, w, h, true));
    }
    set_output(canvas, cw, ch, layers, active, selection);
    true
}

/// Mirror the whole document vertically (top <-> bottom).
pub fn flip_canvas_vertical(canvas: &mut Canvas) -> bool {
    canvas.flatten_vectors();
    let cw = canvas.width;
    let ch = canvas.height;
    let w = cw as usize;
    let h = ch as usize;
    let selection = canvas.selection.as_ref().and_then(|s| flip_selection(s, false));
    let active = canvas.active;
    let mut layers = std::mem::take(&mut canvas.layers);
    for layer in &mut layers {
        layer.pixels = Arc::new(flipped_pixels(&layer.pixels, w, h, false));
    }
    set_output(canvas, cw, ch, layers, active, selection);
    true
}

/// Mirror just the active layer horizontally.
pub fn flip_layer_horizontal(canvas: &mut Canvas) -> bool {
    canvas.flatten_active_vector();
    let li = canvas.active.min(canvas.layers.len().saturating_sub(1));
    let layer = &canvas.layers[li];
    let w = layer.width as usize;
    let h = layer.height as usize;
    let pixels = flipped_pixels(&layer.pixels, w, h, true);
    canvas.layers[li].pixels = Arc::new(pixels);
    canvas.mark_all_dirty();
    true
}

/// Mirror just the active layer vertically.
pub fn flip_layer_vertical(canvas: &mut Canvas) -> bool {
    canvas.flatten_active_vector();
    let li = canvas.active.min(canvas.layers.len().saturating_sub(1));
    let layer = &canvas.layers[li];
    let w = layer.width as usize;
    let h = layer.height as usize;
    let pixels = flipped_pixels(&layer.pixels, w, h, false);
    canvas.layers[li].pixels = Arc::new(pixels);
    canvas.mark_all_dirty();
    true
}

/// Resize the document with the existing artwork centered; new area is transparent.
/// Returns false when the dimensions are unchanged or invalid.
pub fn resize_canvas(canvas: &mut Canvas, new_w: u32, new_h: u32) -> bool {
    if new_w == 0
        || new_h == 0
        || new_w > MAX_CANVAS_EDGE
        || new_h > MAX_CANVAS_EDGE
        || (new_w == canvas.width && new_h == canvas.height)
    {
        return false;
    }
    canvas.flatten_vectors();
    let dx = ((new_w as i64 - canvas.width as i64).div_euclid(2)) as i32;
    let dy = ((new_h as i64 - canvas.height as i64).div_euclid(2)) as i32;
    let selection = canvas
        .selection
        .as_ref()
        .and_then(|s| resize_selection(s, new_w, new_h, dx, dy));
    let active = canvas.active;
    let mut layers = std::mem::take(&mut canvas.layers);
    for layer in &mut layers {
        layer.pixels = Arc::new(resized_pixels(layer, new_w, new_h, dx, dy));
        layer.width = new_w;
        layer.height = new_h;
    }
    set_output(canvas, new_w, new_h, layers, active, selection);
    true
}

/// Shrink the canvas to the non-transparent bounds of every layer.
pub fn trim_transparent(canvas: &mut Canvas) -> bool {
    canvas.flatten_vectors();
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    let mut x0 = usize::MAX;
    let mut y0 = usize::MAX;
    let mut x1 = 0usize;
    let mut y1 = 0usize;
    for layer in &canvas.layers {
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                if layer.pixels[(row + x) * 4 + 3] != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
    }
    if x0 == usize::MAX || (x0 == 0 && y0 == 0 && x1 == w && y1 == h) {
        return false;
    }
    let nw = (x1 - x0) as u32;
    let nh = (y1 - y0) as u32;
    let selection = canvas
        .selection
        .as_ref()
        .and_then(|s| crop_selection(s, x0 as i32, y0 as i32, nw, nh));
    let active = canvas.active;
    let mut layers = std::mem::take(&mut canvas.layers);
    for layer in &mut layers {
        layer.pixels = Arc::new(cropped_pixels(&layer.pixels, w, x0, y0, nw as usize, nh as usize));
        layer.width = nw;
        layer.height = nh;
    }
    set_output(canvas, nw, nh, layers, active, selection);
    true
}

/// Merge every visible layer into the lowest visible layer, respecting blend modes,
/// opacity and clipping. Hidden layers are preserved.
pub fn merge_visible(canvas: &mut Canvas) -> bool {
    canvas.flatten_vectors();
    let visible: Vec<usize> = canvas
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.visible)
        .map(|(i, _)| i)
        .collect();
    if visible.len() < 2 {
        return false;
    }
    let layers = &canvas.layers;
    let w = canvas.width as usize;
    let h = canvas.height as usize;
    let mut out = vec![0u8; w * h * 4];
    for idx in 0..w * h {
        let mut acc = Color::TRANSPARENT;
        let i = idx * 4;
        for (li, layer) in layers.iter().enumerate() {
            if !layer.visible {
                continue;
            }
            let sa = layer.pixels[i + 3];
            if sa == 0 {
                continue;
            }
            let mut src = Color::new(
                layer.pixels[i],
                layer.pixels[i + 1],
                layer.pixels[i + 2],
                sa,
            );
            if layer.clipping {
                let base = (0..li).rev().find(|&j| !layers[j].clipping);
                match base {
                    Some(j) if layers[j].visible => {
                        let ba = layers[j].pixels[i + 3] as u32;
                        src.a = ((src.a as u32 * ba + 127) / 255) as u8;
                    }
                    _ => continue,
                }
                if src.a == 0 {
                    continue;
                }
            }
            acc = composite_pixel(acc, src, layer.blend, layer.opacity);
        }
        out[i] = acc.r;
        out[i + 1] = acc.g;
        out[i + 2] = acc.b;
        out[i + 3] = acc.a;
    }

    let bottom = visible[0];
    let cw = canvas.width;
    let ch = canvas.height;
    let layers_ref = &canvas.layers;
    let mut merged_layers = Vec::with_capacity(layers_ref.len());
    let mut merged_pixels = Some(out);
    for (i, layer) in layers_ref.iter().enumerate() {
        if visible.contains(&i) && i != bottom {
            continue;
        }
        let mut copy = layer.clone();
        copy.vectors = None;
        if i == bottom {
            if let Some(pixels) = merged_pixels.take() {
                copy.pixels = Arc::new(pixels);
            }
            copy.opacity = 1.0;
            copy.blend = BlendMode::Normal;
            copy.alpha_locked = false;
            copy.clipping = false;
            copy.visible = true;
        }
        merged_layers.push(copy);
    }
    let selection = canvas.selection.take();
    set_output(canvas, cw, ch, merged_layers, bottom, selection);
    true
}

/// Copy the selected pixels (or the whole active layer without a selection).
pub fn copy_selection(canvas: &Canvas) -> Option<Clipboard> {
    let layer = canvas.active_layer();
    let sel = canvas.selection.as_ref();
    let (x0, y0, cw, ch) = match sel.and_then(|s| s.bounds) {
        Some(b) => (b.x0, b.y0, b.width(), b.height()),
        None if sel.is_none() => (0, 0, layer.width as i32, layer.height as i32),
        None => return None,
    };
    if cw <= 0 || ch <= 0 {
        return None;
    }
    let cw = cw as usize;
    let ch = ch as usize;
    let lw = layer.width as usize;
    let lh = layer.height as usize;
    let mut pixels = vec![0u8; cw * ch * 4];
    for oy in 0..ch {
        let sy = y0 + oy as i32;
        if sy < 0 || sy >= lh as i32 {
            continue;
        }
        for ox in 0..cw {
            let sx = x0 + ox as i32;
            if sx < 0 || sx >= lw as i32 {
                continue;
            }
            let i = (sy as usize * lw + sx as usize) * 4;
            let mut a = layer.pixels[i + 3];
            if a == 0 {
                continue;
            }
            if let Some(s) = sel {
                let m = s.mask[(sy as usize * s.width as usize) + sx as usize] as u32;
                if m == 0 {
                    continue;
                }
                a = ((a as u32 * m + 127) / 255) as u8;
                if a == 0 {
                    continue;
                }
            }
            let o = (oy * cw + ox) * 4;
            pixels[o] = layer.pixels[i];
            pixels[o + 1] = layer.pixels[i + 1];
            pixels[o + 2] = layer.pixels[i + 2];
            pixels[o + 3] = a;
        }
    }
    let clipboard = Clipboard {
        width: cw as u32,
        height: ch as u32,
        pixels,
    };
    if clipboard.is_empty() {
        None
    } else {
        Some(clipboard)
    }
}

/// Erase the selected pixels from the active layer (or clear it without a selection).
pub fn delete_selection(canvas: &mut Canvas) -> Option<TileDiff> {
    let active = canvas.active.min(canvas.layers.len().saturating_sub(1));
    let layer = &canvas.layers[active];
    if layer.alpha_locked {
        return None;
    }
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    let sel_mask: Option<Vec<u8>> = canvas.selection.as_ref().map(|s| s.mask.to_vec());
    let (x0, y0, x1, y1) = match canvas.selection.as_ref().and_then(|s| s.bounds) {
        Some(b) => (b.x0.clamp(0, w), b.y0.clamp(0, h), b.x1.clamp(0, w), b.y1.clamp(0, h)),
        None if sel_mask.is_none() => (0, 0, w, h),
        None => return None,
    };
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let lw = layer.width as usize;
    let mut any = false;
    'scan: for py in y0..y1 {
        for px in x0..x1 {
            let m = sel_mask
                .as_ref()
                .map(|mask| mask[py as usize * lw + px as usize])
                .unwrap_or(255);
            if m > 0 && layer.pixels[((py as usize * lw) + px as usize) * 4 + 3] > 0 {
                any = true;
                break 'scan;
            }
        }
    }
    if !any {
        return None;
    }
    canvas.edit_start();
    canvas.edit_record_rect(x0, y0, x1, y1);
    {
        let layer = &mut canvas.layers[active];
        let pixels = Arc::make_mut(&mut layer.pixels);
        for py in y0..y1 {
            for px in x0..x1 {
                let i = (py as usize * lw + px as usize) * 4;
                let m = sel_mask
                    .as_ref()
                    .map(|mask| mask[py as usize * lw + px as usize])
                    .unwrap_or(255);
                if m == 0 {
                    continue;
                }
                let a = pixels[i + 3] as u32;
                let na = (a * (255 - m as u32) + 127) / 255;
                if na == 0 {
                    pixels[i] = 0;
                    pixels[i + 1] = 0;
                    pixels[i + 2] = 0;
                    pixels[i + 3] = 0;
                } else {
                    pixels[i + 3] = na as u8;
                }
            }
        }
    }
    canvas.edit_finish().filter(|d| !d.is_empty())
}

/// Paste clipboard pixels as a new layer above the active layer. `x`/`y` are the
/// canvas-space coordinates of the clipboard's top-left corner.
pub fn paste_clipboard(canvas: &mut Canvas, clip: &Clipboard, x: i32, y: i32) -> Option<usize> {
    if clip.is_empty() {
        return None;
    }
    let cw = clip.width as i32;
    let ch = clip.height as i32;
    let w = canvas.width;
    let h = canvas.height;
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    for sy in 0..ch {
        let dy = y + sy;
        if dy < 0 || dy >= h as i32 {
            continue;
        }
        for sx in 0..cw {
            let dx = x + sx;
            if dx < 0 || dx >= w as i32 {
                continue;
            }
            let si = (sy as usize * clip.width as usize + sx as usize) * 4;
            let di = (dy as usize * w as usize + dx as usize) * 4;
            pixels[di..di + 4].copy_from_slice(&clip.pixels[si..si + 4]);
        }
    }
    canvas.add_layer_with_pixels("Pasted", pixels).ok()
}

/// Move the active layer, or only the selected pixels when a selection exists.
/// When moving a selection, unselected pixels stay put and the moved pixels are
/// composited back onto the layer. Selection masks are not modified here.
pub fn translate_active(canvas: &mut Canvas, dx: i32, dy: i32) -> bool {
    if dx == 0 && dy == 0 {
        return false;
    }
    canvas.flatten_active_vector();
    let li = canvas.active.min(canvas.layers.len().saturating_sub(1));
    let (w, h, old) = {
        let layer = &canvas.layers[li];
        (
            layer.width as usize,
            layer.height as usize,
            layer.pixels.clone(),
        )
    };
    let sel = canvas
        .selection
        .as_ref()
        .filter(|s| s.width as usize == w && s.height as usize == h);
    let mut new_pixels = if sel.is_some() {
        old.as_ref().clone()
    } else {
        vec![0u8; w * h * 4]
    };

    if let Some(sel) = sel {
        for y in 0..h {
            for x in 0..w {
                let m = sel.mask[y * w + x] as u32;
                if m == 0 {
                    continue;
                }
                let i = (y * w + x) * 4;
                let a = old[i + 3] as u32;
                let na = (a * (255 - m) + 127) / 255;
                if na == 0 {
                    new_pixels[i] = 0;
                    new_pixels[i + 1] = 0;
                    new_pixels[i + 2] = 0;
                    new_pixels[i + 3] = 0;
                } else {
                    new_pixels[i + 3] = na as u8;
                }
            }
        }
        for y in 0..h {
            let ny = y as i32 + dy;
            if ny < 0 || ny >= h as i32 {
                continue;
            }
            for x in 0..w {
                let nx = x as i32 + dx;
                if nx < 0 || nx >= w as i32 {
                    continue;
                }
                let m = sel.mask[y * w + x] as u32;
                if m == 0 {
                    continue;
                }
                let si = (y * w + x) * 4;
                let sa = old[si + 3];
                if sa == 0 {
                    continue;
                }
                let cov = ((sa as u32 * m + 127) / 255) as u8;
                if cov == 0 {
                    continue;
                }
                let di = (ny as usize * w + nx as usize) * 4;
                let src = Color::new(old[si], old[si + 1], old[si + 2], cov);
                let dst = Color::new(
                    new_pixels[di],
                    new_pixels[di + 1],
                    new_pixels[di + 2],
                    new_pixels[di + 3],
                );
                let c = composite_pixel(dst, src, BlendMode::Normal, 1.0);
                new_pixels[di] = c.r;
                new_pixels[di + 1] = c.g;
                new_pixels[di + 2] = c.b;
                new_pixels[di + 3] = c.a;
            }
        }
    } else {
        for y in 0..h {
            let ny = y as i32 + dy;
            if ny < 0 || ny >= h as i32 {
                continue;
            }
            for x in 0..w {
                let nx = x as i32 + dx;
                if nx < 0 || nx >= w as i32 {
                    continue;
                }
                let si = (y * w + x) * 4;
                let di = (ny as usize * w + nx as usize) * 4;
                new_pixels[di..di + 4].copy_from_slice(&old[si..si + 4]);
            }
        }
    }
    canvas.layers[li].pixels = Arc::new(new_pixels);
    canvas.mark_all_dirty();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::RectI;

    fn canvas_with(w: u32, h: u32) -> Canvas {
        Canvas::new(w, h)
    }

    #[test]
    fn rotate_and_flip_canvas() {
        let mut c = canvas_with(3, 2);
        c.active_layer_mut().set_pixel(0, 0, Color::rgb(255, 0, 0));
        c.active_layer_mut().set_pixel(2, 1, Color::rgb(0, 255, 0));
        c.selection = Selection::rect(3, 2, 0.0, 0.0, 1.0, 1.0);
        let before = c.snapshot();

        rotate_canvas(&mut c, true);
        assert_eq!((c.width, c.height), (2, 3));
        assert_eq!(c.active_layer().pixel(1, 0), Color::rgb(255, 0, 0));
        assert_eq!(c.active_layer().pixel(0, 2), Color::rgb(0, 255, 0));
        assert_eq!(
            c.selection.as_ref().unwrap().bounds.unwrap(),
            RectI { x0: 1, y0: 0, x1: 2, y1: 1 }
        );

        rotate_canvas(&mut c, false);
        assert_eq!((c.width, c.height), (3, 2));
        assert_eq!(c.active_layer().pixel(0, 0), Color::rgb(255, 0, 0));
        assert_eq!(c.active_layer().pixel(2, 1), Color::rgb(0, 255, 0));

        flip_canvas_horizontal(&mut c);
        assert_eq!(c.active_layer().pixel(2, 0), Color::rgb(255, 0, 0));
        flip_canvas_vertical(&mut c);
        assert_eq!(c.active_layer().pixel(2, 1), Color::rgb(255, 0, 0));

        c.restore(&before);
        assert_eq!((c.width, c.height), (3, 2));
        assert_eq!(c.active_layer().pixel(0, 0), Color::rgb(255, 0, 0));
    }

    #[test]
    fn flip_layer_only() {
        let mut c = canvas_with(3, 1);
        c.active_layer_mut().set_pixel(0, 0, Color::WHITE);
        assert!(flip_layer_horizontal(&mut c));
        assert_eq!(c.active_layer().pixel(2, 0), Color::WHITE);
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);
        flip_layer_vertical(&mut c);
        assert_eq!(c.active_layer().pixel(2, 0), Color::WHITE);
    }

    #[test]
    fn resize_and_trim() {
        let mut c = canvas_with(4, 4);
        c.active_layer_mut().set_pixel(1, 1, Color::WHITE);
        c.selection = Selection::rect(4, 4, 1.0, 1.0, 2.0, 2.0);
        assert!(resize_canvas(&mut c, 6, 6));
        assert_eq!((c.width, c.height), (6, 6));
        assert_eq!(c.active_layer().pixel(2, 2), Color::WHITE);
        assert_eq!(
            c.selection.as_ref().unwrap().bounds.unwrap(),
            RectI { x0: 2, y0: 2, x1: 3, y1: 3 }
        );
        assert!(trim_transparent(&mut c));
        assert_eq!((c.width, c.height), (1, 1));
        assert_eq!(c.active_layer().pixel(0, 0), Color::WHITE);
        assert_eq!(
            c.selection.as_ref().unwrap().bounds.unwrap(),
            RectI { x0: 0, y0: 0, x1: 1, y1: 1 }
        );
        assert!(!resize_canvas(&mut c, 1, 1));
        assert!(!resize_canvas(&mut c, 0, 4));
        assert!(!trim_transparent(&mut c));
    }

    #[test]
    fn merge_visible_keeps_hidden() {
        let mut c = canvas_with(2, 2);
        c.active_layer_mut().fill(Color::rgb(255, 0, 0));
        c.add_layer_above();
        c.active_layer_mut().set_pixel(0, 0, Color::WHITE);
        c.add_layer_above();
        let hidden = c.active;
        c.active_layer_mut().fill(Color::rgb(0, 255, 0));
        c.layers[hidden].visible = false;
        c.add_layer_above();
        c.active_layer_mut().set_pixel(1, 1, Color::rgb(0, 0, 255));
        c.selection = Selection::rect(2, 2, 0.0, 0.0, 1.0, 1.0);
        assert!(merge_visible(&mut c));
        assert_eq!(c.layers.len(), 2);
        assert_eq!(c.active_layer().pixel(0, 0), Color::WHITE);
        assert_eq!(c.active_layer().pixel(1, 1), Color::rgb(0, 0, 255));
        assert_eq!(c.layers[1].pixel(0, 0), Color::rgb(0, 255, 0));
        assert!(!c.layers[1].visible);
        assert!(c.selection.is_some());
        assert!(!merge_visible(&mut c));
    }

    #[test]
    fn clipboard_copy_delete_paste() {
        let mut c = canvas_with(4, 4);
        for y in 0..4 {
            for x in 0..2 {
                c.active_layer_mut().set_pixel(x, y, Color::rgb(10, 20, 30));
            }
        }
        c.selection = Selection::rect(4, 4, 0.0, 0.0, 2.0, 4.0);
        let clip = copy_selection(&c).unwrap();
        assert_eq!((clip.width, clip.height), (2, 4));
        let diff = delete_selection(&mut c).unwrap();
        assert!(!diff.is_empty());
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);
        assert_eq!(c.active_layer().pixel(2, 0), Color::TRANSPARENT);
        assert_eq!(paste_clipboard(&mut c, &clip, 2, 0), Some(1));
        assert_eq!(c.layers.len(), 2);
        assert_eq!(c.active_layer().pixel(2, 0), Color::rgb(10, 20, 30));
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);
        assert_eq!(paste_clipboard(&mut c, &clip, 100, 100), Some(2));
    }

    #[test]
    fn translate_whole_layer_and_selection() {
        let mut c = canvas_with(4, 4);
        c.active_layer_mut().set_pixel(0, 0, Color::WHITE);
        assert!(translate_active(&mut c, 2, 1));
        assert_eq!(c.active_layer().pixel(2, 1), Color::WHITE);
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);

        let mut c = canvas_with(4, 4);
        c.active_layer_mut().set_pixel(0, 0, Color::WHITE);
        c.active_layer_mut().set_pixel(3, 3, Color::rgb(255, 0, 0));
        c.selection = Selection::rect(4, 4, 0.0, 0.0, 1.0, 1.0);
        assert!(translate_active(&mut c, 1, 0));
        assert_eq!(c.active_layer().pixel(0, 0), Color::TRANSPARENT);
        assert_eq!(c.active_layer().pixel(1, 0), Color::WHITE);
        assert_eq!(c.active_layer().pixel(3, 3), Color::rgb(255, 0, 0));
        assert!(!translate_active(&mut c, 0, 0));
    }
}
