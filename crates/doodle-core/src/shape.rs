use std::sync::Arc;

use crate::brush::{blend_locked_rgb, over_in_place};
use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rectangle,
    Ellipse,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 3] = [ShapeKind::Line, ShapeKind::Rectangle, ShapeKind::Ellipse];

    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Line => "Line",
            ShapeKind::Rectangle => "Rectangle",
            ShapeKind::Ellipse => "Ellipse",
        }
    }
}

fn sdf_line(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0001 {
        (((x - ax) * vx + (y - ay) * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = x - (ax + vx * t);
    let dy = y - (ay + vy * t);
    (dx * dx + dy * dy).sqrt()
}

fn sdf_rect(x: f32, y: f32, cx: f32, cy: f32, hx: f32, hy: f32) -> f32 {
    let dx = (x - cx).abs() - hx;
    let dy = (y - cy).abs() - hy;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0)
}

fn sdf_ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    if rx <= 0.0001 || ry <= 0.0001 {
        return ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
    }
    let nx = (x - cx) / rx;
    let ny = (y - cy) / ry;
    let k0 = (nx * nx + ny * ny).sqrt();
    if k0 <= 0.0001 {
        return -rx.min(ry);
    }
    let gx = (x - cx) / (rx * rx);
    let gy = (y - cy) / (ry * ry);
    let k1 = (gx * gx + gy * gy).sqrt();
    k0 * (k0 - 1.0) / k1
}

pub fn coverage(d: f32, radius: f32, filled: bool) -> f32 {
    if filled {
        (0.5 - d).clamp(0.0, 1.0)
    } else {
        (radius + 0.5 - d.abs()).clamp(0.0, 1.0)
    }
}

pub fn draw_shape(
    canvas: &mut Canvas,
    shape: ShapeKind,
    start: (f32, f32),
    end: (f32, f32),
    color: Color,
    size: f32,
    opacity: f32,
    filled: bool,
) -> Option<TileDiff> {
    if !canvas.edit_active() {
        return None;
    }
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return None;
    }
    let radius = (size * 0.5).max(0.5);
    let pad = radius + 2.0;
    let x0 = (start.0.min(end.0) - pad).floor() as i32;
    let y0 = (start.1.min(end.1) - pad).floor() as i32;
    let x1 = (start.0.max(end.0) + pad).ceil() as i32 + 1;
    let y1 = (start.1.max(end.1) + pad).ceil() as i32 + 1;
    let cx = (start.0 + end.0) * 0.5;
    let cy = (start.1 + end.1) * 0.5;
    let hx = (end.0 - start.0).abs() * 0.5;
    let hy = (end.1 - start.1).abs() * 0.5;
    let rx = hx.max(radius);
    let ry = hy.max(radius);

    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let bx0 = x0.clamp(0, cw);
    let by0 = y0.clamp(0, ch);
    let bx1 = x1.clamp(0, cw);
    let by1 = y1.clamp(0, ch);
    if bx1 <= bx0 || by1 <= by0 {
        return None;
    }
    canvas.edit_record_rect(bx0, by0, bx1, by1);
    let layer_id = match &canvas.edit {
        Some(e) => e.layer_id,
        None => return None,
    };
    let li = match canvas.layers.iter().position(|l| l.id == layer_id) {
        Some(i) => i,
        None => return None,
    };
    let full_w = canvas.width as usize;
    let alpha_locked = canvas.layers[li].alpha_locked;
    let sel_mask = canvas.selection.as_ref().map(|s| &s.mask);
    let sel_w = canvas.selection.as_ref().map(|s| s.width as usize).unwrap_or(0);
    let Canvas {
        layers, selection, ..
    } = canvas;
    let layer = &mut layers[li];
    let pixels = Arc::make_mut(&mut layer.pixels);
    let _ = selection;

    for py in by0..by1 {
        let fy = py as f32 + 0.5;
        for px in bx0..bx1 {
            let fx = px as f32 + 0.5;
            let idx = ((py as usize) * full_w + px as usize) * 4;
            if let Some(mask) = sel_mask {
                if mask.get(py as usize * sel_w + px as usize).copied().unwrap_or(0) == 0 {
                    continue;
                }
            }
            let d = match shape {
                ShapeKind::Line => sdf_line(fx, fy, start.0, start.1, end.0, end.1) - radius,
                ShapeKind::Rectangle => sdf_rect(fx, fy, cx, cy, hx, hy),
                ShapeKind::Ellipse => sdf_ellipse(fx, fy, cx, cy, rx, ry),
            };
            let cov = coverage(d, radius, filled);
            let sa = cov * opacity;
            if sa <= 0.001 {
                continue;
            }
            let dst = &mut pixels[idx..idx + 4];
            if alpha_locked {
                blend_locked_rgb(dst, color, sa);
            } else {
                over_in_place(dst, color, sa);
            }
        }
    }
    canvas.mark_dirty_rect(bx0, by0, bx1, by1);
    canvas.edit_finish().filter(|d| !d.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;

    fn white() -> Color {
        Color::new(255, 255, 255, 255)
    }

    #[test]
    fn shape_line_rect_ellipse_draw_and_respect_selection() {
        let mut c = Canvas::new(64, 64);
        c.edit_start();
        let diff = draw_shape(&mut c, ShapeKind::Line, (8.0, 32.0), (56.0, 32.0), white(), 4.0, 1.0, false)
            .expect("line diff");
        assert!(!diff.is_empty());
        assert!(c.composite_color(32, 32).a > 0);
        assert_eq!(c.composite_color(32, 8).a, 0);

        c.edit_start();
        let diff = draw_shape(&mut c, ShapeKind::Rectangle, (10.0, 10.0), (50.0, 50.0), white(), 2.0, 1.0, true)
            .expect("rect diff");
        assert!(!diff.is_empty());
        assert!(c.composite_color(30, 30).a > 0);
        assert_eq!(c.composite_color(2, 2).a, 0);

        c.selection = Selection::rect(64, 64, 0.0, 0.0, 20.0, 20.0);
        c.edit_start();
        let diff = draw_shape(&mut c, ShapeKind::Ellipse, (4.0, 4.0), (60.0, 60.0), white(), 2.0, 1.0, true)
            .expect("ellipse diff");
        assert!(!diff.is_empty());
        assert!(c.composite_color(10, 10).a > 0);
        assert_eq!(c.composite_color(50, 50).a, 0);
    }
}
