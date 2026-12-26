//! Drawing assistance rulers with exact mathematical snapping.
//!
//! Supported rulers:
//! - [`RulerKind::Straight`]: snaps strokes onto a line through `center` at `angle_deg`.
//! - [`RulerKind::Parallel`]: snaps each stroke onto a line through the stroke's
//!   starting point at `angle_deg` (parallel to the guide line).
//! - [`RulerKind::Circle`]: snaps strokes onto a circle of `radius_x` around `center`.
//! - [`RulerKind::Ellipse`]: snaps strokes onto a rotated ellipse around `center`.

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerKind {
    None,
    Straight,
    Circle,
    Ellipse,
    Parallel,
}

impl RulerKind {
    pub const ALL: [RulerKind; 5] = [
        RulerKind::None,
        RulerKind::Straight,
        RulerKind::Circle,
        RulerKind::Ellipse,
        RulerKind::Parallel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RulerKind::None => "Off",
            RulerKind::Straight => "Straight",
            RulerKind::Circle => "Circle",
            RulerKind::Ellipse => "Ellipse",
            RulerKind::Parallel => "Parallel",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ruler {
    pub kind: RulerKind,
    pub center: (f32, f32),
    /// Rotation angle in degrees, used by Straight, Parallel, and Ellipse rulers.
    pub angle_deg: f32,
    /// Radius for Circle ruler, semi-major/X axis for Ellipse ruler.
    pub radius_x: f32,
    /// Semi-minor/Y axis for Ellipse ruler.
    pub radius_y: f32,
}

impl Default for Ruler {
    fn default() -> Self {
        Self {
            kind: RulerKind::None,
            center: (540.0, 960.0),
            angle_deg: 0.0,
            radius_x: 240.0,
            radius_y: 150.0,
        }
    }
}

impl Ruler {
    pub fn centered(width: u32, height: u32) -> Self {
        let min_dim = width.min(height).max(16) as f32;
        Self {
            kind: RulerKind::None,
            center: (width as f32 * 0.5, height as f32 * 0.5),
            angle_deg: 0.0,
            radius_x: (min_dim * 0.3).clamp(24.0, 2048.0),
            radius_y: (min_dim * 0.19).clamp(24.0, 2048.0),
        }
    }

    pub fn is_active(&self) -> bool {
        self.kind != RulerKind::None
    }

    pub fn center_on(&mut self, width: u32, height: u32) {
        self.center = (width as f32 * 0.5, height as f32 * 0.5);
    }

    pub fn reset_geometry(&mut self, width: u32, height: u32) {
        let kind = self.kind;
        *self = Self::centered(width, height);
        self.kind = kind;
    }

    /// Snap a point onto the active ruler.
    ///
    /// For [`RulerKind::Parallel`], `anchor` is the stroke start point so the stroke
    /// slides along the line through `anchor` at `angle_deg`.
    pub fn snap(&self, x: f32, y: f32, anchor: Option<(f32, f32)>) -> (f32, f32) {
        match self.kind {
            RulerKind::None => (x, y),
            RulerKind::Straight => self.snap_line(x, y, self.center),
            RulerKind::Parallel => {
                let origin = anchor.unwrap_or(self.center);
                self.snap_line(x, y, origin)
            }
            RulerKind::Circle => self.snap_circle(x, y),
            RulerKind::Ellipse => self.snap_ellipse(x, y),
        }
    }

    /// Snap to the infinite line passing through `origin` at `self.angle_deg`.
    fn snap_line(&self, x: f32, y: f32, origin: (f32, f32)) -> (f32, f32) {
        let rad = self.angle_deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        let dx = x - origin.0;
        let dy = y - origin.1;
        let proj = dx * cos + dy * sin;
        (origin.0 + cos * proj, origin.1 + sin * proj)
    }

    /// Snap radially onto the circle centered at `self.center` with radius `radius_x`.
    fn snap_circle(&self, x: f32, y: f32) -> (f32, f32) {
        let r = self.radius_x.max(1.0);
        let dx = x - self.center.0;
        let dy = y - self.center.1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-4 {
            (self.center.0 + r, self.center.1)
        } else {
            let s = r / len;
            (self.center.0 + dx * s, self.center.1 + dy * s)
        }
    }

    /// Snap onto the rotated ellipse centered at `self.center` with radii `(radius_x, radius_y)`.
    ///
    /// Uses Newton iterations on the parametric angle `t` to find a point close to the true
    /// orthogonal projection (even for eccentric ellipses).
    fn snap_ellipse(&self, x: f32, y: f32) -> (f32, f32) {
        let a = self.radius_x.max(1.0);
        let b = self.radius_y.max(1.0);
        if (a - b).abs() < 1e-3 {
            return self.snap_circle(x, y);
        }
        let rad = self.angle_deg.to_radians();
        let (sin, cos) = rad.sin_cos();

        // Transform into ellipse local space.
        let dx = x - self.center.0;
        let dy = y - self.center.1;
        let px = dx * cos + dy * sin;
        let py = -dx * sin + dy * cos;

        // Initial angle estimate adjusted for axes.
        let mut t = if px.abs() < 1e-5 && py.abs() < 1e-5 {
            0.0
        } else {
            (py / b).atan2(px / a)
        };

        // Refine using Newton's method on f(t) = (a*cos(t) - px)*(-a*sin(t)) + (b*sin(t) - py)*(b*cos(t)) = 0
        let ab2 = a * a - b * b;
        for _ in 0..8 {
            let (st, ct) = t.sin_cos();
            let f = -ab2 * st * ct + a * px * st - b * py * ct;
            let df = -ab2 * (ct * ct - st * st) + a * px * ct + b * py * st;
            if df.abs() < 1e-6 {
                break;
            }
            let step = (f / df).clamp(-0.5, 0.5);
            t -= step;
            if step.abs() < 1e-5 {
                break;
            }
        }

        let lx = a * t.cos();
        let ly = b * t.sin();

        // Transform back to canvas space.
        (
            self.center.0 + lx * cos - ly * sin,
            self.center.1 + lx * sin + ly * cos,
        )
    }

    /// Returns a line segment spanning far across the canvas for Straight / Parallel rulers.
    pub fn line_segment(&self, origin: (f32, f32), canvas_w: f32, canvas_h: f32) -> ((f32, f32), (f32, f32)) {
        let rad = self.angle_deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        let span = (canvas_w * canvas_w + canvas_h * canvas_h).sqrt().max(1000.0) * 1.5;
        (
            (origin.0 - cos * span, origin.1 - sin * span),
            (origin.0 + cos * span, origin.1 + sin * span),
        )
    }

    /// Returns sampled closed-loop points for Circle / Ellipse overlay rendering.
    pub fn curve_points(&self, segments: usize) -> Vec<(f32, f32)> {
        let n = segments.max(16);
        let a = self.radius_x.max(1.0);
        let b = match self.kind {
            RulerKind::Circle => a,
            RulerKind::Ellipse => self.radius_y.max(1.0),
            _ => return Vec::new(),
        };
        let rad = self.angle_deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 * TAU / n as f32;
            let lx = a * t.cos();
            let ly = b * t.sin();
            pts.push((
                self.center.0 + lx * cos - ly * sin,
                self.center.1 + lx * sin + ly * cos,
            ));
        }
        pts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32, eps: f32) {
        assert!((a - b).abs() <= eps, "expected {a} ≈ {b} (eps {eps})");
    }

    #[test]
    fn straight_horizontal_and_angled() {
        let mut r = Ruler {
            kind: RulerKind::Straight,
            center: (100.0, 200.0),
            angle_deg: 0.0,
            radius_x: 50.0,
            radius_y: 50.0,
        };
        let (x, y) = r.snap(145.0, 260.0, None);
        approx(x, 145.0, 1e-3);
        approx(y, 200.0, 1e-3);

        r.angle_deg = 90.0;
        let (x, y) = r.snap(145.0, 260.0, None);
        approx(x, 100.0, 1e-3);
        approx(y, 260.0, 1e-3);

        r.angle_deg = 45.0;
        let (x, y) = r.snap(100.0, 300.0, None);
        approx(x, 150.0, 1e-2);
        approx(y, 250.0, 1e-2);
    }

    #[test]
    fn parallel_uses_anchor_origin() {
        let r = Ruler {
            kind: RulerKind::Parallel,
            center: (0.0, 0.0),
            angle_deg: 0.0,
            radius_x: 50.0,
            radius_y: 50.0,
        };
        let (x, y) = r.snap(120.0, 80.0, Some((10.0, 35.0)));
        approx(x, 120.0, 1e-3);
        approx(y, 35.0, 1e-3);
    }

    #[test]
    fn circle_snaps_to_radius_and_handles_center() {
        let r = Ruler {
            kind: RulerKind::Circle,
            center: (50.0, 50.0),
            angle_deg: 0.0,
            radius_x: 100.0,
            radius_y: 40.0,
        };
        let (x, y) = r.snap(100.0, 50.0, None);
        approx(x, 150.0, 1e-3);
        approx(y, 50.0, 1e-3);

        let (x, y) = r.snap(80.0, 90.0, None);
        let dist = ((x - 50.0).powi(2) + (y - 50.0).powi(2)).sqrt();
        approx(dist, 100.0, 1e-3);

        let (x, y) = r.snap(50.0, 50.0, None);
        let dist = ((x - 50.0).powi(2) + (y - 50.0).powi(2)).sqrt();
        approx(dist, 100.0, 1e-3);
    }

    #[test]
    fn ellipse_snaps_onto_implicit_curve() {
        let r = Ruler {
            kind: RulerKind::Ellipse,
            center: (200.0, 100.0),
            angle_deg: 30.0,
            radius_x: 120.0,
            radius_y: 60.0,
        };
        let rad = r.angle_deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        for &(px, py) in &[(350.0, 140.0), (190.0, 220.0), (120.0, 20.0), (200.0, 100.0)] {
            let (sx, sy) = r.snap(px, py, None);
            let dx = sx - r.center.0;
            let dy = sy - r.center.1;
            let lx = dx * cos + dy * sin;
            let ly = -dx * sin + dy * cos;
            let eq = (lx / r.radius_x).powi(2) + (ly / r.radius_y).powi(2);
            approx(eq, 1.0, 1e-3);
        }
    }

    #[test]
    fn inactive_ruler_is_identity() {
        let r = Ruler::centered(512, 512);
        assert!(!r.is_active());
        assert_eq!(r.snap(12.5, 99.25, None), (12.5, 99.25));
    }

    #[test]
    fn curve_points_empty_for_linear_rulers() {
        let mut r = Ruler::centered(400, 300);
        r.kind = RulerKind::Straight;
        assert!(r.curve_points(64).is_empty());
        r.kind = RulerKind::Parallel;
        assert!(r.curve_points(64).is_empty());
        r.kind = RulerKind::Circle;
        assert_eq!(r.curve_points(64).len(), 64);
    }
}
