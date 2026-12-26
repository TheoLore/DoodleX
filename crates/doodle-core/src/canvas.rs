use std::collections::BTreeMap;
use std::sync::Arc;

use crate::blend::composite_pixel;
use crate::color::Color;
use crate::layer::Layer;
use crate::selection::{RectI, Selection};

/// Tile size used for dirty tracking, undo snapshots and GPU uploads.
pub const TILE: u32 = 128;

#[derive(Clone)]
pub struct CanvasSnapshot {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub active: usize,
}

#[derive(Clone)]
pub struct TileSnapshot {
    pub tx: u32,
    pub ty: u32,
    pub before: Box<[u8]>,
    pub after: Box<[u8]>,
}

/// Undo unit for anything that only changes pixels of one layer.
#[derive(Clone)]
pub struct TileDiff {
    pub layer_id: u64,
    pub tiles: Vec<TileSnapshot>,
}

impl TileDiff {
    pub fn bytes(&self) -> usize {
        self.tiles.len() * 2 * (TILE * TILE * 4) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

pub(crate) struct ActiveEdit {
    pub layer_id: u64,
    pub recorded: BTreeMap<(u32, u32), Box<[u8]>>,
}

pub(crate) fn extract_tile(pixels: &[u8], w: u32, h: u32, tx: u32, ty: u32) -> Box<[u8]> {
    let tile_bytes = (TILE * TILE * 4) as usize;
    let mut out = vec![0u8; tile_bytes];
    let x0 = tx * TILE;
    let y0 = ty * TILE;
    if x0 >= w || y0 >= h {
        return out.into_boxed_slice();
    }
    let tw = TILE.min(w - x0);
    let th = TILE.min(h - y0);
    let row_bytes = (tw * 4) as usize;
    let tile_stride = (TILE * 4) as usize;
    for row in 0..th {
        let src = (((y0 + row) * w + x0) * 4) as usize;
        let dst = row as usize * tile_stride;
        out[dst..dst + row_bytes].copy_from_slice(&pixels[src..src + row_bytes]);
    }
    out.into_boxed_slice()
}

pub(crate) fn apply_tile(pixels: &mut [u8], w: u32, h: u32, tx: u32, ty: u32, data: &[u8]) {
    let x0 = tx * TILE;
    let y0 = ty * TILE;
    if x0 >= w || y0 >= h {
        return;
    }
    let tw = TILE.min(w - x0);
    let th = TILE.min(h - y0);
    let row_bytes = (tw * 4) as usize;
    let tile_stride = (TILE * 4) as usize;
    for row in 0..th {
        let dst = (((y0 + row) * w + x0) * 4) as usize;
        let src = row as usize * tile_stride;
        let src_end = src + row_bytes;
        if src_end <= data.len() {
            pixels[dst..dst + row_bytes].copy_from_slice(&data[src..src_end]);
        }
    }
}

struct Plan<'a> {
    layer: &'a Layer,
    base: Option<&'a Layer>,
    opacity: f32,
    normal: bool,
}

fn build_plans(layers: &[Layer]) -> Vec<Plan<'_>> {
    let mut plans: Vec<Plan> = Vec::with_capacity(layers.len());
    for (i, layer) in layers.iter().enumerate() {
        if !layer.visible {
            continue;
        }
        let mut base = None;
        if layer.clipping {
            // Clip to the nearest non-clipping layer below.
            for j in (0..i).rev() {
                if !layers[j].clipping {
                    base = Some(&layers[j]);
                    break;
                }
            }
            if base.is_none() || !base.unwrap().visible {
                continue;
            }
        }
        plans.push(Plan {
            layer,
            base,
            opacity: layer.opacity.clamp(0.0, 1.0),
            normal: layer.blend == crate::blend::BlendMode::Normal,
        });
    }
    plans
}

/// The document: a rectangular canvas with a stack of layers (bottom to top), a
/// selection mask, undo-friendly edit sessions and a cached flattened composite.
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub selection: Option<Selection>,
    pub next_layer_id: u64,
    /// Cached flattened straight-alpha sRGBA image (width * height * 4).
    pub composite: Vec<u8>,
    pub tiles_x: u32,
    pub tiles_y: u32,
    dirty: Vec<bool>,
    full_upload_pending: bool,
    pub(crate) edit: Option<ActiveEdit>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let layer = Layer::new(1, "Layer 1", width, height);
        Self::with_layers(width, height, vec![layer], 0, 2)
    }

    pub fn with_layers(
        width: u32,
        height: u32,
        mut layers: Vec<Layer>,
        active: usize,
        next_layer_id: u64,
    ) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        if layers.is_empty() {
            layers.push(Layer::new(1, "Layer 1", width, height));
        }
        let active = active.min(layers.len() - 1);
        let tiles_x = (width + TILE - 1) / TILE;
        let tiles_y = (height + TILE - 1) / TILE;
        let mut canvas = Self {
            width,
            height,
            layers,
            active,
            selection: None,
            next_layer_id,
            composite: vec![0u8; width as usize * height as usize * 4],
            tiles_x,
            tiles_y,
            dirty: vec![true; (tiles_x * tiles_y) as usize],
            full_upload_pending: true,
            edit: None,
        };
        canvas.recomposite_all();
        canvas
    }

    #[inline]
    pub fn active_layer(&self) -> &Layer {
        &self.layers[self.active.min(self.layers.len() - 1)]
    }

    #[inline]
    pub fn active_layer_mut(&mut self) -> &mut Layer {
        let i = self.active.min(self.layers.len() - 1);
        &mut self.layers[i]
    }

    pub fn layer_index_by_id(&self, id: u64) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    // ------------------------------------------------------------------
    // Dirty tracking + compositing
    // ------------------------------------------------------------------

    pub fn mark_all_dirty(&mut self) {
        self.dirty.iter_mut().for_each(|d| *d = true);
    }

    #[inline]
    pub fn mark_tile_dirty(&mut self, tx: u32, ty: u32) {
        if tx < self.tiles_x && ty < self.tiles_y {
            self.dirty[(ty * self.tiles_x + tx) as usize] = true;
        }
    }

    pub fn mark_dirty_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let x0 = x0.clamp(0, self.width as i32);
        let y0 = y0.clamp(0, self.height as i32);
        let x1 = x1.clamp(0, self.width as i32);
        let y1 = y1.clamp(0, self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let tx0 = (x0 as u32) / TILE;
        let ty0 = (y0 as u32) / TILE;
        let tx1 = ((x1 as u32 - 1) / TILE).min(self.tiles_x - 1);
        let ty1 = ((y1 as u32 - 1) / TILE).min(self.tiles_y - 1);
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                self.dirty[(ty * self.tiles_x + tx) as usize] = true;
            }
        }
    }

    fn recomposite_tile_into(
        w: u32,
        h: u32,
        composite: &mut [u8],
        tx: u32,
        ty: u32,
        plans: &[Plan<'_>],
    ) {
        let x0 = tx * TILE;
        let y0 = ty * TILE;
        if x0 >= w || y0 >= h {
            return;
        }
        let tw = TILE.min(w - x0);
        let th = TILE.min(h - y0);
        for py in 0..th {
            let y = y0 + py;
            let row_start = ((y * w + x0) * 4) as usize;
            for px in 0..tw {
                let idx = row_start + px as usize * 4;
                let mut acc = [0.0f32; 4];
                for plan in plans {
                    let lp = &plan.layer.pixels;
                    let a8 = lp[idx + 3];
                    if a8 == 0 {
                        continue;
                    }
                    let mut sa = a8 as f32 * (1.0 / 255.0) * plan.opacity;
                    if let Some(base) = plan.base {
                        let ba = base.pixels[idx + 3] as f32 * (1.0 / 255.0);
                        sa *= ba;
                        if sa <= 0.0 {
                            continue;
                        }
                    }
                    if sa <= 0.0 {
                        continue;
                    }
                    let sr = lp[idx] as f32 * (1.0 / 255.0);
                    let sg = lp[idx + 1] as f32 * (1.0 / 255.0);
                    let sb = lp[idx + 2] as f32 * (1.0 / 255.0);
                    let (br, bg, bb, ba) = (acc[0], acc[1], acc[2], acc[3]);
                    if plan.normal {
                        let oa = sa + ba * (1.0 - sa);
                        if oa > 0.0 {
                            let inv = 1.0 / oa;
                            let wd = ba * (1.0 - sa);
                            acc[0] = (sr * sa + br * wd) * inv;
                            acc[1] = (sg * sa + bg * wd) * inv;
                            acc[2] = (sb * sa + bb * wd) * inv;
                            acc[3] = oa;
                        }
                    } else {
                        let b = crate::blend::blend_rgb(plan.layer.blend, [br, bg, bb], [sr, sg, sb]);
                        let oa = sa + ba * (1.0 - sa);
                        if oa > 0.0 {
                            let inv = 1.0 / oa;
                            let srcs = [sr, sg, sb];
                            let dsts = [br, bg, bb];
                            let mut out = [0.0f32; 3];
                            for c in 0..3 {
                                let cs = (1.0 - ba) * srcs[c] + ba * b[c];
                                out[c] = (sa * cs + ba * (1.0 - sa) * dsts[c]) * inv;
                            }
                            acc[0] = out[0];
                            acc[1] = out[1];
                            acc[2] = out[2];
                            acc[3] = oa;
                        }
                    }
                }
                let c = &mut composite[idx..idx + 4];
                if acc[3] <= 0.0 {
                    c[0] = 0;
                    c[1] = 0;
                    c[2] = 0;
                    c[3] = 0;
                } else {
                    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    c[0] = f(acc[0]);
                    c[1] = f(acc[1]);
                    c[2] = f(acc[2]);
                    c[3] = f(acc[3]);
                }
            }
        }
    }

    /// Recompute the entire flattened composite now.
    pub fn recomposite_all(&mut self) {
        let w = self.width;
        let h = self.height;
        let plans = build_plans(&self.layers);
        for ty in 0..self.tiles_y {
            for tx in 0..self.tiles_x {
                Self::recomposite_tile_into(w, h, &mut self.composite, tx, ty, &plans);
            }
        }
        drop(plans);
        self.dirty.iter_mut().for_each(|d| *d = false);
        self.full_upload_pending = true;
    }

    /// Recompute dirty tiles into `composite` without clearing dirty flags.
    pub fn refresh_dirty(&mut self) {
        let planes_dirty: Vec<(u32, u32)> = self
            .dirty
            .iter()
            .enumerate()
            .filter(|(_, d)| **d)
            .map(|(i, _)| {
                let i = i as u32;
                (i % self.tiles_x, i / self.tiles_x)
            })
            .collect();
        if planes_dirty.is_empty() {
            return;
        }
        let w = self.width;
        let h = self.height;
        let plans = build_plans(&self.layers);
        for (tx, ty) in planes_dirty {
            Self::recomposite_tile_into(w, h, &mut self.composite, tx, ty, &plans);
        }
    }

    /// Recompute dirty tiles, clear the dirty flags and report what the GPU needs.
    /// Returns `(dirty_tiles, full_upload_needed)`. When the second value is true the
    /// caller should upload the whole `composite` buffer.
    pub fn recomposite_dirty(&mut self) -> (Vec<(u32, u32)>, bool) {
        if self.full_upload_pending {
            self.full_upload_pending = false;
            // Make sure the composite is up to date (restore() may have cleared flags).
            let mut any = false;
            for d in &self.dirty {
                if *d {
                    any = true;
                    break;
                }
            }
            if any {
                let w = self.width;
                let h = self.height;
                let plans = build_plans(&self.layers);
                for ty in 0..self.tiles_y {
                    for tx in 0..self.tiles_x {
                        Self::recomposite_tile_into(w, h, &mut self.composite, tx, ty, &plans);
                    }
                }
                drop(plans);
                self.dirty.iter_mut().for_each(|d| *d = false);
            }
            return (Vec::new(), true);
        }
        let dirty_count = self.dirty.iter().filter(|d| **d).count();
        if dirty_count == 0 {
            return (Vec::new(), false);
        }
        if dirty_count == self.dirty.len() {
            let w = self.width;
            let h = self.height;
            let plans = build_plans(&self.layers);
            for ty in 0..self.tiles_y {
                for tx in 0..self.tiles_x {
                    Self::recomposite_tile_into(w, h, &mut self.composite, tx, ty, &plans);
                }
            }
            drop(plans);
            self.dirty.iter_mut().for_each(|d| *d = false);
            return (Vec::new(), true);
        }
        let list: Vec<(u32, u32)> = self
            .dirty
            .iter()
            .enumerate()
            .filter(|(_, d)| **d)
            .map(|(i, _)| {
                let i = i as u32;
                (i % self.tiles_x, i / self.tiles_x)
            })
            .collect();
        let w = self.width;
        let h = self.height;
        let plans = build_plans(&self.layers);
        for &(tx, ty) in &list {
            Self::recomposite_tile_into(w, h, &mut self.composite, tx, ty, &plans);
        }
        drop(plans);
        for &(tx, ty) in &list {
            self.dirty[(ty * self.tiles_x + tx) as usize] = false;
        }
        (list, false)
    }

    /// Flattened color at a pixel (straight alpha). Makes sure the composite is current.
    pub fn composite_color(&mut self, x: u32, y: u32) -> Color {
        self.refresh_dirty();
        if x >= self.width || y >= self.height {
            return Color::TRANSPARENT;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let p = &self.composite[i..i + 4];
        Color::new(p[0], p[1], p[2], p[3])
    }

    // ------------------------------------------------------------------
    // Snapshots and structural operations
    // ------------------------------------------------------------------

    pub fn snapshot(&self) -> CanvasSnapshot {
        CanvasSnapshot {
            width: self.width,
            height: self.height,
            layers: self.layers.clone(),
            active: self.active,
        }
    }

    pub fn restore(&mut self, snap: &CanvasSnapshot) {
        let width = snap.width.max(1);
        let height = snap.height.max(1);
        let mut layers = snap.layers.clone();
        if layers.is_empty() {
            layers.push(Layer::new(1, "Layer 1", width, height));
        }
        let next_id = self
            .next_layer_id
            .max(layers.iter().map(|l| l.id + 1).max().unwrap_or(1))
            .max(2);
        *self = Self::with_layers(width, height, layers, snap.active, next_id);
    }

    /// Replace the document pixels and dimensions as one structural step, keeping the
    /// per-document layer id counter monotonic.
    pub(crate) fn rebuild_with_layers(
        &mut self,
        width: u32,
        height: u32,
        layers: Vec<Layer>,
        active: usize,
    ) {
        let next_id = self
            .next_layer_id
            .max(layers.iter().map(|l| l.id + 1).max().unwrap_or(1))
            .max(2);
        *self = Self::with_layers(width, height, layers, active, next_id);
    }

    fn insert_layer_above_active(&mut self, layer: Layer) -> usize {
        let idx = (self.active + 1).min(self.layers.len());
        self.layers.insert(idx, layer);
        self.active = idx;
        self.mark_all_dirty();
        idx
    }

    pub fn add_layer_above(&mut self) -> usize {
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        let layer = Layer::new(id, format!("Layer {}", self.layers.len() + 1), self.width, self.height);
        self.insert_layer_above_active(layer)
    }

    pub fn add_layer_with_pixels(
        &mut self,
        name: impl Into<String>,
        pixels: Vec<u8>,
    ) -> Result<usize, String> {
        let id = self.next_layer_id;
        let layer = Layer::from_pixels(id, name, self.width, self.height, pixels)?;
        self.next_layer_id += 1;
        Ok(self.insert_layer_above_active(layer))
    }

    pub fn duplicate_active(&mut self) -> usize {
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        let mut copy = self.active_layer().clone();
        copy.id = id;
        copy.name = format!("{} copy", copy.name);
        copy.clipping = false;
        self.insert_layer_above_active(copy)
    }

    pub fn delete_active(&mut self) -> bool {
        if self.layers.len() <= 1 {
            return false;
        }
        let idx = self.active.min(self.layers.len() - 1);
        self.layers.remove(idx);
        self.active = idx.min(self.layers.len() - 1);
        self.mark_all_dirty();
        true
    }

    pub fn move_layer_up(&mut self) -> bool {
        let i = self.active;
        if i + 1 >= self.layers.len() {
            return false;
        }
        self.layers.swap(i, i + 1);
        self.active = i + 1;
        self.mark_all_dirty();
        true
    }

    pub fn move_layer_down(&mut self) -> bool {
        let i = self.active;
        if i == 0 {
            return false;
        }
        self.layers.swap(i, i - 1);
        self.active = i - 1;
        self.mark_all_dirty();
        true
    }

    /// Merge the active layer into the layer below it. Returns false if impossible.
    pub fn merge_down(&mut self) -> bool {
        let top_i = self.active.min(self.layers.len() - 1);
        if top_i == 0 {
            return false;
        }
        let top = self.layers[top_i].clone();
        let bottom_i = top_i - 1;
        let w = self.width;
        let h = self.height;
        if top.visible && top.opacity > 0.0 {
            let bottom_pixels_arc = self.layers[bottom_i].pixels.clone();
            let mut out = vec![0u8; w as usize * h as usize * 4];
            for i in (0..bottom_pixels_arc.len()).step_by(4) {
                let b = Color::new(
                    bottom_pixels_arc[i],
                    bottom_pixels_arc[i + 1],
                    bottom_pixels_arc[i + 2],
                    bottom_pixels_arc[i + 3],
                );
                let mut s = Color::new(top.pixels[i], top.pixels[i + 1], top.pixels[i + 2], top.pixels[i + 3]);
                if top.clipping {
                    s.a = ((s.a as u32 * b.a as u32) / 255) as u8;
                }
                let c = composite_pixel(b, s, top.blend, top.opacity);
                out[i] = c.r;
                out[i + 1] = c.g;
                out[i + 2] = c.b;
                out[i + 3] = c.a;
            }
            self.layers[bottom_i].pixels = Arc::new(out);
            self.layers[bottom_i].alpha_locked = false;
        }
        self.layers.remove(top_i);
        self.active = bottom_i.min(self.layers.len() - 1);
        self.mark_all_dirty();
        true
    }

    /// Clear the active layer to transparent.
    pub fn clear_active(&mut self) {
        self.active_layer_mut().clear();
        self.mark_all_dirty();
    }

    // ------------------------------------------------------------------
    // Pixel edit sessions (used for strokes, fills, filters...)
    // ------------------------------------------------------------------

    pub fn edit_active(&self) -> bool {
        self.edit.is_some()
    }

    pub fn edit_start(&mut self) {
        if self.edit.is_none() {
            let layer_id = self.active_layer().id;
            self.edit = Some(ActiveEdit {
                layer_id,
                recorded: BTreeMap::new(),
            });
        }
    }

    pub fn edit_record_tile(&mut self, tx: u32, ty: u32) {
        if tx >= self.tiles_x || ty >= self.tiles_y {
            return;
        }
        self.mark_tile_dirty(tx, ty);
        let layer_id = match &self.edit {
            Some(e) => e.layer_id,
            None => return,
        };
        if self
            .edit
            .as_ref()
            .map(|e| e.recorded.contains_key(&(tx, ty)))
            .unwrap_or(true)
        {
            return;
        }
        let li = match self.layers.iter().position(|l| l.id == layer_id) {
            Some(i) => i,
            None => return,
        };
        let snap = extract_tile(&self.layers[li].pixels, self.width, self.height, tx, ty);
        if let Some(e) = self.edit.as_mut() {
            e.recorded.insert((tx, ty), snap);
        }
    }

    /// Record (snapshot) every tile intersecting the pixel rect [x0,x1) x [y0,y1)
    /// and mark those tiles dirty. Call before modifying pixels.
    pub fn edit_record_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let x0 = x0.clamp(0, self.width as i32);
        let y0 = y0.clamp(0, self.height as i32);
        let x1 = x1.clamp(0, self.width as i32);
        let y1 = y1.clamp(0, self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let tx0 = (x0 as u32) / TILE;
        let ty0 = (y0 as u32) / TILE;
        let tx1 = ((x1 as u32 - 1) / TILE).min(self.tiles_x - 1);
        let ty1 = ((y1 as u32 - 1) / TILE).min(self.tiles_y - 1);
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                self.edit_record_tile(tx, ty);
            }
        }
    }

    pub fn edit_record_all(&mut self) {
        self.edit_record_rect(0, 0, self.width as i32, self.height as i32);
    }

    /// Finish the active edit and return its undo diff (before/after tiles).
    pub fn edit_finish(&mut self) -> Option<TileDiff> {
        let edit = self.edit.take()?;
        let li = self.layers.iter().position(|l| l.id == edit.layer_id)?;
        let layer = &self.layers[li];
        let mut tiles = Vec::with_capacity(edit.recorded.len());
        for ((tx, ty), before) in edit.recorded {
            let after = extract_tile(&layer.pixels, self.width, self.height, tx, ty);
            tiles.push(TileSnapshot { tx, ty, before, after });
        }
        Some(TileDiff {
            layer_id: edit.layer_id,
            tiles,
        })
    }

    /// Abort the active edit, restoring all recorded tiles.
    pub fn edit_cancel(&mut self) {
        let edit = match self.edit.take() {
            Some(e) => e,
            None => return,
        };
        let li = match self.layers.iter().position(|l| l.id == edit.layer_id) {
            Some(i) => i,
            None => return,
        };
        {
            let layer = &mut self.layers[li];
            let pixels = Arc::make_mut(&mut layer.pixels);
            for ((tx, ty), before) in &edit.recorded {
                apply_tile(pixels, self.width, self.height, *tx, *ty, before);
            }
        }
        for (tx, ty) in edit.recorded.keys() {
            self.mark_tile_dirty(*tx, *ty);
        }
    }

}

/// Clip a continuous canvas rect to pixel bounds.
pub fn canvas_pixel_bounds(canvas_w: u32, canvas_h: u32, x0: f32, y0: f32, x1: f32, y1: f32) -> RectI {
    let xa = x0.min(x1).floor().clamp(0.0, canvas_w as f32) as i32;
    let ya = y0.min(y1).floor().clamp(0.0, canvas_h as f32) as i32;
    let xb = x0.max(x1).ceil().clamp(0.0, canvas_w as f32) as i32;
    let yb = y0.max(y1).ceil().clamp(0.0, canvas_h as f32) as i32;
    RectI { x0: xa, y0: ya, x1: xb, y1: yb }
}
