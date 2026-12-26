use crate::canvas::{apply_tile, Canvas, CanvasSnapshot, TileDiff};

/// One undoable step.
#[derive(Clone)]
pub enum HistoryEntry {
    Tiles(TileDiff),
    Structural {
        before: CanvasSnapshot,
        after: CanvasSnapshot,
    },
}

impl HistoryEntry {
    pub fn bytes(&self) -> usize {
        match self {
            HistoryEntry::Tiles(diff) => diff.bytes(),
            HistoryEntry::Structural { before, after } => {
                // Only the snapshot vectors are duplicated; layer pixel buffers are refcounted.
                (before.layers.len() + after.layers.len()) * 512
            }
        }
    }
}

/// Undo / redo stack with a memory budget. Oldest entries are dropped first.
pub struct History {
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    max_bytes: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_bytes: 96 * 1024 * 1024,
        }
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.redo.clear();
        self.undo.push(entry);
        self.trim();
    }

    fn trim(&mut self) {
        let mut total: usize = self.undo.iter().map(|e| e.bytes()).sum();
        while total > self.max_bytes && self.undo.len() > 1 {
            let removed = self.undo.remove(0);
            total = total.saturating_sub(removed.bytes());
        }
    }

    pub fn undo(&mut self, canvas: &mut Canvas) -> bool {
        let entry = match self.undo.pop() {
            Some(e) => e,
            None => return false,
        };
        apply_backward(canvas, &entry);
        self.redo.push(entry);
        true
    }

    pub fn redo(&mut self, canvas: &mut Canvas) -> bool {
        let entry = match self.redo.pop() {
            Some(e) => e,
            None => return false,
        };
        apply_forward(canvas, &entry);
        self.undo.push(entry);
        true
    }
}

fn apply_tiles(canvas: &mut Canvas, diff: &TileDiff, forward: bool) {
    let li = match canvas.layers.iter().position(|l| l.id == diff.layer_id) {
        Some(i) => i,
        None => return,
    };
    let w = canvas.width;
    let h = canvas.height;
    {
        let layer = &mut canvas.layers[li];
        let pixels = std::sync::Arc::make_mut(&mut layer.pixels);
        for t in &diff.tiles {
            let data: &[u8] = if forward { &t.after } else { &t.before };
            apply_tile(pixels, w, h, t.tx, t.ty, data);
        }
    }
    for t in &diff.tiles {
        canvas.mark_tile_dirty(t.tx, t.ty);
    }
}

fn apply_forward(canvas: &mut Canvas, entry: &HistoryEntry) {
    match entry {
        HistoryEntry::Tiles(diff) => apply_tiles(canvas, diff, true),
        HistoryEntry::Structural { after, .. } => canvas.restore(after),
    }
}

fn apply_backward(canvas: &mut Canvas, entry: &HistoryEntry) {
    match entry {
        HistoryEntry::Tiles(diff) => apply_tiles(canvas, diff, false),
        HistoryEntry::Structural { before, .. } => canvas.restore(before),
    }
}
