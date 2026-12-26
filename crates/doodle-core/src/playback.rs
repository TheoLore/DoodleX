//! Lightweight drawing playback / timelapse recorder.
//!
//! Captures compact composite thumbnails after each committed edit. When the
//! frame limit is reached, older intermediate frames are decimated (keeping the
//! very first frame) so long sessions preserve the full drawing arc within a
//! tight memory budget.

use crate::canvas::Canvas;
use crate::project::make_thumbnail;

#[derive(Clone, Debug)]
pub struct PlaybackFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub label: String,
}

impl PlaybackFrame {
    pub fn bytes(&self) -> usize {
        self.pixels.len() + self.label.len()
    }
}

pub struct PlaybackRecorder {
    frames: Vec<PlaybackFrame>,
    max_frames: usize,
    max_dim: u32,
}

impl Default for PlaybackRecorder {
    fn default() -> Self {
        Self::new(96, 224)
    }
}

impl PlaybackRecorder {
    pub fn new(max_frames: usize, max_dim: u32) -> Self {
        Self {
            frames: Vec::new(),
            max_frames: max_frames.max(8),
            max_dim: max_dim.clamp(64, 512),
        }
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn get(&self, idx: usize) -> Option<&PlaybackFrame> {
        self.frames.get(idx)
    }

    pub fn bytes(&self) -> usize {
        self.frames.iter().map(PlaybackFrame::bytes).sum()
    }

    pub fn record_canvas(&mut self, canvas: &mut Canvas, label: impl Into<String>) {
        canvas.refresh_dirty();
        let thumb = make_thumbnail(&canvas.composite, canvas.width, canvas.height, self.max_dim);
        self.push_frame(PlaybackFrame {
            width: thumb.width,
            height: thumb.height,
            pixels: thumb.pixels,
            label: label.into(),
        });
    }

    pub fn push_frame(&mut self, frame: PlaybackFrame) {
        // Avoid storing exact duplicate consecutive frames.
        if let Some(last) = self.frames.last() {
            if last.width == frame.width
                && last.height == frame.height
                && last.pixels == frame.pixels
            {
                return;
            }
        }
        if self.frames.len() >= self.max_frames {
            // Decimate odd indices in the first half while always preserving frame 0.
            let half = (self.frames.len() / 2).max(2);
            let mut next = Vec::with_capacity(self.frames.len());
            for (i, f) in self.frames.drain(..).enumerate() {
                if i == 0 || i >= half || i % 2 == 0 {
                    next.push(f);
                }
            }
            self.frames = next;
        }
        self.frames.push(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn solid_frame(v: u8, label: &str) -> PlaybackFrame {
        PlaybackFrame {
            width: 8,
            height: 8,
            pixels: vec![v; 8 * 8 * 4],
            label: label.to_string(),
        }
    }

    #[test]
    fn skips_duplicate_frames() {
        let mut rec = PlaybackRecorder::new(16, 64);
        rec.push_frame(solid_frame(10, "a"));
        rec.push_frame(solid_frame(10, "b"));
        assert_eq!(rec.len(), 1);
    }

    #[test]
    fn decimation_preserves_first_and_latest_frames() {
        let mut rec = PlaybackRecorder::new(8, 64);
        for i in 0..20u8 {
            rec.push_frame(solid_frame(i, &format!("s{i}")));
        }
        assert!(rec.len() <= 8);
        assert_eq!(rec.get(0).unwrap().label, "s0");
        assert_eq!(rec.get(rec.len() - 1).unwrap().label, "s19");
    }

    #[test]
    fn record_canvas_captures_composite() {
        let mut c = Canvas::new(128, 96);
        let mut rec = PlaybackRecorder::new(12, 64);
        rec.record_canvas(&mut c, "init");
        {
            let p = Arc::make_mut(&mut c.layers[0].pixels);
            for px in p.chunks_exact_mut(4) {
                px[0] = 200;
                px[3] = 255;
            }
            c.mark_all_dirty();
        }
        rec.record_canvas(&mut c, "painted");
        assert_eq!(rec.len(), 2);
        assert_eq!(rec.get(1).unwrap().width, 64);
        assert_eq!(rec.get(1).unwrap().height, 48);
        assert_eq!(rec.get(1).unwrap().pixels[0], 200);
        assert!(rec.bytes() > 0);
    }
}
