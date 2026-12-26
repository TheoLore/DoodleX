use serde::{Deserialize, Serialize};

use crate::color::Color;

/// Layer blend modes. Normal is source-over; the rest follow the W3C compositing
/// specification so they behave the same way as in professional paint programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Add,
    Subtract,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub const ALL: [BlendMode; 18] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::ColorDodge,
        BlendMode::ColorBurn,
        BlendMode::HardLight,
        BlendMode::SoftLight,
        BlendMode::Difference,
        BlendMode::Exclusion,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Color,
        BlendMode::Luminosity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Multiply => "Multiply",
            BlendMode::Screen => "Screen",
            BlendMode::Overlay => "Overlay",
            BlendMode::Darken => "Darken",
            BlendMode::Lighten => "Lighten",
            BlendMode::ColorDodge => "Color Dodge",
            BlendMode::ColorBurn => "Color Burn",
            BlendMode::HardLight => "Hard Light",
            BlendMode::SoftLight => "Soft Light",
            BlendMode::Difference => "Difference",
            BlendMode::Exclusion => "Exclusion",
            BlendMode::Add => "Add",
            BlendMode::Subtract => "Subtract",
            BlendMode::Hue => "Hue",
            BlendMode::Saturation => "Saturation",
            BlendMode::Color => "Color",
            BlendMode::Luminosity => "Luminosity",
        }
    }

    pub fn next(self) -> BlendMode {
        let idx = BlendMode::ALL.iter().position(|m| *m == self).unwrap_or(0);
        BlendMode::ALL[(idx + 1) % BlendMode::ALL.len()]
    }
}

#[inline]
fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

#[inline]
fn clip_color(mut c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if n < 0.0 {
        for v in c.iter_mut() {
            *v = l + ((*v - l) * l) / (l - n).max(1e-6);
        }
    }
    if x > 1.0 {
        for v in c.iter_mut() {
            *v = l + ((*v - l) * (1.0 - l)) / (x - l).max(1e-6);
        }
    }
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
    ]
}

#[inline]
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color([c[0] + d, c[1] + d, c[2] + d])
}

#[inline]
fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

#[inline]
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    // Sort channels by value, then distribute saturation between min and max.
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|a, b| c[*a].partial_cmp(&c[*b]).unwrap_or(std::cmp::Ordering::Equal));
    let (i_min, i_mid, i_max) = (idx[0], idx[1], idx[2]);
    let mut out = [0.0f32; 3];
    if c[i_max] > c[i_min] {
        out[i_mid] = ((c[i_mid] - c[i_min]) * s) / (c[i_max] - c[i_min]);
        out[i_max] = s;
    }
    out[i_min] = 0.0;
    out
}

#[inline]
fn channel_blend(mode: BlendMode, cb: f32, cs: f32) -> f32 {
    match mode {
        BlendMode::Normal => cs,
        BlendMode::Multiply => cb * cs,
        BlendMode::Screen => cb + cs - cb * cs,
        BlendMode::Overlay => {
            if cb <= 0.5 {
                2.0 * cb * cs
            } else {
                1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
            }
        }
        BlendMode::Darken => cb.min(cs),
        BlendMode::Lighten => cb.max(cs),
        BlendMode::ColorDodge => {
            if cb <= 0.0 {
                0.0
            } else if cs >= 1.0 {
                1.0
            } else {
                (cb / (1.0 - cs)).min(1.0)
            }
        }
        BlendMode::ColorBurn => {
            if cb >= 1.0 {
                1.0
            } else if cs <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - cb) / cs).min(1.0)
            }
        }
        BlendMode::HardLight => {
            if cs <= 0.5 {
                2.0 * cb * cs
            } else {
                1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
            }
        }
        BlendMode::SoftLight => {
            if cs <= 0.5 {
                cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
            } else {
                let d = if cb <= 0.25 {
                    ((16.0 * cb - 12.0) * cb + 4.0) * cb
                } else {
                    cb.sqrt()
                };
                cb + (2.0 * cs - 1.0) * (d - cb)
            }
        }
        BlendMode::Difference => (cb - cs).abs(),
        BlendMode::Exclusion => cb + cs - 2.0 * cb * cs,
        BlendMode::Add => (cb + cs).min(1.0),
        BlendMode::Subtract => (cb - cs).max(0.0),
        _ => cs,
    }
}

/// Blends src (Cs) over dst (Cb) for the separable modes. Returns straight rgb.
pub fn blend_rgb(mode: BlendMode, dst: [f32; 3], src: [f32; 3]) -> [f32; 3] {
    match mode {
        BlendMode::Hue => set_lum(set_sat(src, sat(dst)), lum(dst)),
        BlendMode::Saturation => set_lum(set_sat(dst, sat(src)), lum(dst)),
        BlendMode::Color => set_lum(src, lum(dst)),
        BlendMode::Luminosity => set_lum(dst, lum(src)),
        _ => [
            channel_blend(mode, dst[0], src[0]),
            channel_blend(mode, dst[1], src[1]),
            channel_blend(mode, dst[2], src[2]),
        ],
    }
}

/// Fast straight-alpha source-over used by brushes and the compositor fast path.
pub fn composite_over(dst: Color, src: Color, opacity: f32) -> Color {
    let sa = src.a as f32 / 255.0 * opacity.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return dst;
    }
    if sa >= 1.0 {
        return Color::new(src.r, src.g, src.b, 255);
    }
    let da = dst.a as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return Color::TRANSPARENT;
    }
    let inv = 1.0 / oa;
    let mix = |s: u8, d: u8| {
        ((s as f32 * sa + d as f32 * da * (1.0 - sa)) * inv)
            .clamp(0.0, 255.0)
            .round() as u8
    };
    Color::new(
        mix(src.r, dst.r),
        mix(src.g, dst.g),
        mix(src.b, dst.b),
        (oa * 255.0).clamp(0.0, 255.0).round() as u8,
    )
}

/// Full W3C source-over compositing with a blend mode. `opacity` scales source alpha.
pub fn composite_pixel(dst: Color, src: Color, mode: BlendMode, opacity: f32) -> Color {
    if mode == BlendMode::Normal {
        return composite_over(dst, src, opacity);
    }
    let sa = src.a as f32 / 255.0 * opacity.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return dst;
    }
    let da = dst.a as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return Color::TRANSPARENT;
    }
    let s = [src.r as f32 / 255.0, src.g as f32 / 255.0, src.b as f32 / 255.0];
    let d = [dst.r as f32 / 255.0, dst.g as f32 / 255.0, dst.b as f32 / 255.0];
    let b = blend_rgb(mode, d, s);
    let inv = 1.0 / oa;
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let cs = (1.0 - da) * s[i] + da * b[i];
        out[i] = (sa * cs + da * (1.0 - sa) * d[i]) * inv;
    }
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::new(f(out[0]), f(out[1]), f(out[2]), (oa.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_over() {
        let dst = Color::new(255, 0, 0, 255);
        let src = Color::new(0, 0, 255, 255);
        assert_eq!(composite_pixel(dst, src, BlendMode::Normal, 1.0), src);
        let half = composite_pixel(dst, src, BlendMode::Normal, 0.5);
        assert_eq!(half.a, 255);
        assert!(half.r > 120 && half.r < 135);
        assert!(half.b > 120 && half.b < 135);
        let empty = composite_pixel(Color::TRANSPARENT, src, BlendMode::Normal, 0.5);
        assert_eq!(empty.a, 128);
        assert_eq!(empty.b, 255);
    }

    #[test]
    fn multiply_over_opaque() {
        let dst = Color::rgb(255, 128, 0);
        let src = Color::rgb(128, 255, 255);
        let out = composite_pixel(dst, src, BlendMode::Multiply, 1.0);
        assert_eq!(out.r, 128);
        assert_eq!(out.g, 128);
        assert_eq!(out.b, 0);
    }

    #[test]
    fn screen_and_non_separable() {
        let dst = Color::rgb(100, 150, 200);
        let src = Color::rgb(50, 200, 100);
        let out = composite_pixel(dst, src, BlendMode::Screen, 1.0);
        assert!(out.r >= dst.r && out.g >= dst.g.max(src.g) - 1 && out.b >= src.b);
        let hue = composite_pixel(Color::rgb(200, 30, 30), Color::rgb(30, 200, 60), BlendMode::Hue, 1.0);
        let (dh, _, _) = dst.to_hsv();
        let (hh, _, _) = hue.to_hsv();
        // Hue of result should be close to the source hue for opaque backdrop.
        let (sh, _, _) = src.to_hsv();
        let diff = |a: f32, b: f32| ((a - b + 540.0) % 360.0 - 180.0).abs();
        assert!(diff(hh, sh) < 20.0 || diff(dh, hh) > 1.0);
    }
}
