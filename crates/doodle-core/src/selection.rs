/// Integer pixel rectangle, `x1`/`y1` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectI {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl RectI {
    pub fn width(&self) -> i32 {
        (self.x1 - self.x0).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.y1 - self.y0).max(0)
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn clamp_to(&self, w: u32, h: u32) -> RectI {
        RectI {
            x0: self.x0.clamp(0, w as i32),
            y0: self.y0.clamp(0, h as i32),
            x1: self.x1.clamp(0, w as i32),
            y1: self.y1.clamp(0, h as i32),
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    Replace,
    Add,
    Subtract,
    Intersect,
}

/// A selection mask (coverage 0..=255 per pixel) plus an outline for the overlay.
#[derive(Clone, Debug)]
pub struct Selection {
    pub mask: Box<[u8]>,
    pub width: u32,
    pub height: u32,
    pub bounds: Option<RectI>,
    pub outline: Vec<(f32, f32)>,
}

fn compute_bounds(mask: &[u8], width: u32, height: u32) -> Option<RectI> {
    let w = width as usize;
    let mut x0 = usize::MAX;
    let mut y0 = usize::MAX;
    let mut x1 = 0usize;
    let mut y1 = 0usize;
    for y in 0..height as usize {
        let row = &mask[y * w..(y + 1) * w];
        for x in 0..w {
            if row[x] != 0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x0 == usize::MAX {
        None
    } else {
        Some(RectI {
            x0: x0 as i32,
            y0: y0 as i32,
            x1: x1 as i32,
            y1: y1 as i32,
        })
    }
}

impl Selection {
    pub fn from_mask(width: u32, height: u32, mask: Vec<u8>, outline: Vec<(f32, f32)>) -> Option<Self> {
        if mask.len() != width as usize * height as usize {
            return None;
        }
        let bounds = compute_bounds(&mask, width, height)?;
        Some(Self {
            mask: mask.into_boxed_slice(),
            width,
            height,
            bounds: Some(bounds),
            outline,
        })
    }

    /// Axis aligned rectangle in continuous canvas coordinates.
    pub fn rect(width: u32, height: u32, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<Self> {
        let (xa, xb) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        let xa = xa.clamp(0.0, width as f32);
        let xb = xb.clamp(0.0, width as f32);
        let ya = ya.clamp(0.0, height as f32);
        let yb = yb.clamp(0.0, height as f32);
        if xb - xa < 0.5 || yb - ya < 0.5 {
            return None;
        }
        let mut mask = vec![0u8; width as usize * height as usize];
        let px0 = (xa.floor() as i32).clamp(0, width as i32);
        let px1 = (xb.ceil() as i32).clamp(0, width as i32);
        let py0 = (ya.floor() as i32).clamp(0, height as i32);
        let py1 = (yb.ceil() as i32).clamp(0, height as i32);
        for py in py0..py1 {
            let row = py as usize * width as usize;
            for px in px0..px1 {
                mask[row + px as usize] = 255;
            }
        }
        let outline = vec![(xa, ya), (xb, ya), (xb, yb), (xa, yb)];
        Self::from_mask(width, height, mask, outline)
    }

    /// Freehand polygon selection using even-odd scanline rasterization.
    pub fn lasso(width: u32, height: u32, points: &[(f32, f32)]) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        let mut mask = vec![0u8; width as usize * height as usize];
        let n = points.len();
        let min_y = points.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_y = points.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        let y_start = min_y.floor().max(0.0) as i32;
        let y_end = max_y.ceil().min(height as f32) as i32;
        let mut xs: Vec<f32> = Vec::with_capacity(16);
        for py in y_start..y_end {
            let yc = py as f32 + 0.5;
            xs.clear();
            for i in 0..n {
                let (x1, y1) = points[i];
                let (x2, y2) = points[(i + 1) % n];
                if (y1 <= yc && y2 > yc) || (y2 <= yc && y1 > yc) {
                    let t = (yc - y1) / (y2 - y1);
                    xs.push(x1 + t * (x2 - x1));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut i = 0;
            while i + 1 < xs.len() {
                let a = xs[i];
                let b = xs[i + 1];
                let px0 = ((a - 0.5).ceil() as i32).clamp(0, width as i32);
                let px1 = ((b - 0.5).ceil() as i32).clamp(0, width as i32);
                let row = py as usize * width as usize;
                for px in px0..px1 {
                    mask[row + px as usize] = 255;
                }
                i += 2;
            }
        }
        let outline = points.to_vec();
        Self::from_mask(width, height, mask, outline)
    }

    pub fn all(width: u32, height: u32) -> Self {
        let mask = vec![255u8; width as usize * height as usize];
        let outline = vec![
            (0.0, 0.0),
            (width as f32, 0.0),
            (width as f32, height as f32),
            (0.0, height as f32),
        ];
        Self {
            mask: mask.into_boxed_slice(),
            width,
            height,
            bounds: Some(RectI {
                x0: 0,
                y0: 0,
                x1: width as i32,
                y1: height as i32,
            }),
            outline,
        }
    }

    pub fn inverted(&self) -> Self {
        let mask: Vec<u8> = self.mask.iter().map(|v| 255 - *v).collect();
        let outline = vec![
            (0.0, 0.0),
            (self.width as f32, 0.0),
            (self.width as f32, self.height as f32),
            (0.0, self.height as f32),
        ];
        let bounds = compute_bounds(&mask, self.width, self.height);
        Self {
            mask: mask.into_boxed_slice(),
            width: self.width,
            height: self.height,
            bounds,
            outline,
        }
    }

    /// Shift the selection by an integer pixel offset, clipped to the canvas.
    pub fn translated(&self, dx: i32, dy: i32) -> Option<Self> {
        if dx == 0 && dy == 0 {
            return Some(self.clone());
        }
        let w = self.width as i32;
        let h = self.height as i32;
        let mut mask = vec![0u8; self.mask.len()];
        for y in 0..h {
            let ny = y + dy;
            if ny < 0 || ny >= h {
                continue;
            }
            for x in 0..w {
                let nx = x + dx;
                if nx < 0 || nx >= w {
                    continue;
                }
                let v = self.mask[(y * w + x) as usize];
                if v != 0 {
                    mask[(ny * w + nx) as usize] = v;
                }
            }
        }
        let bounds = compute_bounds(&mask, self.width, self.height)?;
        let outline = self
            .outline
            .iter()
            .map(|(x, y)| (*x + dx as f32, *y + dy as f32))
            .collect();
        Some(Self {
            mask: mask.into_boxed_slice(),
            width: self.width,
            height: self.height,
            bounds: Some(bounds),
            outline,
        })
    }

    #[inline]
    pub fn mask_at(&self, x: u32, y: u32) -> u8 {
        if x >= self.width || y >= self.height {
            0
        } else {
            self.mask[(y * self.width + x) as usize]
        }
    }

    /// Combine this selection with `other` using a boolean mode.
    /// Returns `None` when the resulting mask is empty.
    pub fn combine(&self, other: &Selection, mode: SelectionMode) -> Option<Self> {
        if self.width != other.width || self.height != other.height {
            return None;
        }
        let mask: Vec<u8> = match mode {
            SelectionMode::Replace => other.mask.to_vec(),
            SelectionMode::Add => self
                .mask
                .iter()
                .zip(other.mask.iter())
                .map(|(a, b)| (*a).max(*b))
                .collect(),
            SelectionMode::Subtract => self
                .mask
                .iter()
                .zip(other.mask.iter())
                .map(|(a, b)| a.saturating_sub(*b))
                .collect(),
            SelectionMode::Intersect => self
                .mask
                .iter()
                .zip(other.mask.iter())
                .map(|(a, b)| (*a).min(*b))
                .collect(),
        };
        let outline = match mode {
            SelectionMode::Subtract | SelectionMode::Intersect => self.outline.clone(),
            SelectionMode::Replace | SelectionMode::Add => other.outline.clone(),
        };
        Self::from_mask(self.width, self.height, mask, outline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_selection() {
        let s = Selection::rect(100, 100, 10.0, 20.0, 30.0, 40.0).unwrap();
        assert_eq!(s.bounds.unwrap(), RectI { x0: 10, y0: 20, x1: 30, y1: 40 });
        assert_eq!(s.mask_at(10, 20), 255);
        assert_eq!(s.mask_at(29, 39), 255);
        assert_eq!(s.mask_at(30, 20), 0);
        assert!(Selection::rect(100, 100, 5.0, 5.0, 5.0, 5.0).is_none());
    }

    #[test]
    fn lasso_triangle_and_invert() {
        let pts = [(10.0, 10.0), (90.0, 10.0), (50.0, 90.0)];
        let s = Selection::lasso(100, 100, &pts).unwrap();
        assert_eq!(s.mask_at(50, 40), 255);
        assert_eq!(s.mask_at(5, 5), 0);
        assert_eq!(s.mask_at(50, 95), 0);
        let inv = s.inverted();
        assert_eq!(inv.mask_at(5, 5), 255);
        assert_eq!(inv.mask_at(50, 40), 0);
    }

    #[test]
    fn translate_selection() {
        let s = Selection::rect(100, 100, 10.0, 20.0, 30.0, 40.0).unwrap();
        let t = s.translated(5, -4).unwrap();
        assert_eq!(t.mask_at(15, 16), 255);
        assert_eq!(t.mask_at(10, 20), 0);
        assert_eq!(
            t.bounds.unwrap(),
            RectI { x0: 15, y0: 16, x1: 35, y1: 36 }
        );
        assert!(s.translated(-50, 0).is_none());
    }

    #[test]
    fn combine_replace_add_subtract_intersect() {
        let a = Selection::rect(100, 100, 10.0, 10.0, 50.0, 50.0).unwrap();
        let b = Selection::rect(100, 100, 30.0, 30.0, 70.0, 70.0).unwrap();

        let rep = a.combine(&b, SelectionMode::Replace).unwrap();
        assert_eq!(rep.mask_at(20, 20), 0);
        assert_eq!(rep.mask_at(40, 40), 255);
        assert_eq!(rep.mask_at(60, 60), 255);

        let add = a.combine(&b, SelectionMode::Add).unwrap();
        assert_eq!(add.mask_at(20, 20), 255);
        assert_eq!(add.mask_at(40, 40), 255);
        assert_eq!(add.mask_at(60, 60), 255);
        assert_eq!(add.bounds.unwrap(), RectI { x0: 10, y0: 10, x1: 70, y1: 70 });

        let sub = a.combine(&b, SelectionMode::Subtract).unwrap();
        assert_eq!(sub.mask_at(20, 20), 255);
        assert_eq!(sub.mask_at(40, 40), 0);
        assert_eq!(sub.mask_at(60, 60), 0);

        let inter = a.combine(&b, SelectionMode::Intersect).unwrap();
        assert_eq!(inter.mask_at(20, 20), 0);
        assert_eq!(inter.mask_at(40, 40), 255);
        assert_eq!(inter.mask_at(60, 60), 0);
        assert_eq!(inter.bounds.unwrap(), RectI { x0: 30, y0: 30, x1: 50, y1: 50 });
    }

    #[test]
    fn combine_empty_and_mismatched() {
        let a = Selection::rect(100, 100, 10.0, 10.0, 30.0, 30.0).unwrap();
        let b = Selection::rect(100, 100, 50.0, 50.0, 70.0, 70.0).unwrap();
        assert!(a.combine(&b, SelectionMode::Intersect).is_none());
        assert!(a.combine(&a.clone(), SelectionMode::Subtract).is_none());
        let small = Selection::rect(50, 50, 0.0, 0.0, 10.0, 10.0).unwrap();
        assert!(a.combine(&small, SelectionMode::Add).is_none());
    }
}
