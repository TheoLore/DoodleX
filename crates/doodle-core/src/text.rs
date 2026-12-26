//! Pure-Rust vector stroke text rasterizer for the DoodleX Text tool.
//!
//! Covers printable ASCII (space through tilde) with anti-aliased signed-distance
//! capsule rendering, multi-line layout, alignment, letter spacing, weight, and
//! rotation. Requires zero external font dependencies and works identically on
//! every platform and renderer backend.

use std::sync::Arc;

use crate::canvas::{Canvas, TileDiff};
use crate::color::Color;
use crate::selection::Selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub const ALL: [TextAlign; 3] = [TextAlign::Left, TextAlign::Center, TextAlign::Right];

    pub fn label(self) -> &'static str {
        match self {
            TextAlign::Left => "Left",
            TextAlign::Center => "Center",
            TextAlign::Right => "Right",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TextOptions {
    pub size: f32,
    pub weight: f32,
    pub letter_spacing: f32,
    pub line_height: f32,
    pub align: TextAlign,
    pub rotation_deg: f32,
    pub color: Color,
    pub opacity: f32,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            size: 72.0,
            weight: 0.11,
            letter_spacing: 0.18,
            line_height: 1.32,
            align: TextAlign::Center,
            rotation_deg: 0.0,
            color: Color::BLACK,
            opacity: 1.0,
        }
    }
}

/// A single polyline in normalized glyph coordinates:
/// x in [0, advance], y in [0, 1] where 0 is top (cap height) and 1 is baseline.
/// Lowercase descenders may extend down to y = 1.25.
type Poly = &'static [(f32, f32)];

struct Glyph {
    advance: f32,
    strokes: &'static [Poly],
}

fn glyph(ch: char) -> Glyph {
    match ch {
        ' ' => Glyph { advance: 0.42, strokes: &[] },
        '!' => Glyph {
            advance: 0.25,
            strokes: &[&[(0.12, 0.0), (0.12, 0.68)], &[(0.12, 0.92), (0.12, 1.0)]],
        },
        '"' => Glyph {
            advance: 0.38,
            strokes: &[&[(0.1, 0.0), (0.1, 0.26)], &[(0.28, 0.0), (0.28, 0.26)]],
        },
        '#' => Glyph {
            advance: 0.66,
            strokes: &[
                &[(0.22, 0.05), (0.14, 0.95)],
                &[(0.52, 0.05), (0.44, 0.95)],
                &[(0.06, 0.35), (0.6, 0.35)],
                &[(0.04, 0.68), (0.58, 0.68)],
            ],
        },
        '$' => Glyph {
            advance: 0.6,
            strokes: &[
                &[(0.52, 0.18), (0.36, 0.08), (0.18, 0.12), (0.1, 0.26), (0.18, 0.42), (0.44, 0.56), (0.52, 0.72), (0.42, 0.88), (0.2, 0.92), (0.08, 0.8)],
                &[(0.3, 0.0), (0.3, 1.04)],
            ],
        },
        '%' => Glyph {
            advance: 0.68,
            strokes: &[
                &[(0.1, 0.95), (0.58, 0.05)],
                &[(0.16, 0.1), (0.24, 0.16), (0.24, 0.26), (0.16, 0.32), (0.08, 0.26), (0.08, 0.16), (0.16, 0.1)],
                &[(0.52, 0.68), (0.6, 0.74), (0.6, 0.84), (0.52, 0.9), (0.44, 0.84), (0.44, 0.74), (0.52, 0.68)],
            ],
        },
        '&' => Glyph {
            advance: 0.66,
            strokes: &[
                &[(0.6, 0.96), (0.18, 0.36), (0.16, 0.16), (0.28, 0.05), (0.42, 0.1), (0.44, 0.26), (0.12, 0.64), (0.1, 0.84), (0.24, 0.98), (0.44, 0.94), (0.6, 0.7)],
            ],
        },
        '\'' => Glyph { advance: 0.22, strokes: &[&[(0.11, 0.0), (0.11, 0.26)]] },
        '(' => Glyph {
            advance: 0.32,
            strokes: &[&[(0.24, 0.0), (0.1, 0.28), (0.08, 0.56), (0.12, 0.84), (0.24, 1.08)]],
        },
        ')' => Glyph {
            advance: 0.32,
            strokes: &[&[(0.08, 0.0), (0.22, 0.28), (0.24, 0.56), (0.2, 0.84), (0.08, 1.08)]],
        },
        '*' => Glyph {
            advance: 0.5,
            strokes: &[
                &[(0.25, 0.12), (0.25, 0.6)],
                &[(0.06, 0.24), (0.44, 0.48)],
                &[(0.44, 0.24), (0.06, 0.48)],
            ],
        },
        '+' => Glyph {
            advance: 0.56,
            strokes: &[&[(0.28, 0.24), (0.28, 0.82)], &[(0.06, 0.53), (0.5, 0.53)]],
        },
        ',' => Glyph { advance: 0.24, strokes: &[&[(0.14, 0.92), (0.1, 1.12)]] },
        '-' => Glyph { advance: 0.48, strokes: &[&[(0.08, 0.53), (0.4, 0.53)]] },
        '.' => Glyph { advance: 0.24, strokes: &[&[(0.12, 0.92), (0.12, 1.0)]] },
        '/' => Glyph { advance: 0.46, strokes: &[&[(0.08, 1.0), (0.38, 0.0)]] },
        '0' => Glyph {
            advance: 0.58,
            strokes: &[&[
                (0.29, 0.04), (0.46, 0.12), (0.52, 0.32), (0.52, 0.72), (0.46, 0.92),
                (0.29, 0.98), (0.12, 0.92), (0.06, 0.72), (0.06, 0.32), (0.12, 0.12), (0.29, 0.04),
            ]],
        },
        '1' => Glyph {
            advance: 0.46,
            strokes: &[&[(0.12, 0.22), (0.28, 0.04), (0.28, 0.98)], &[(0.12, 0.98), (0.42, 0.98)]],
        },
        '2' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.08, 0.24), (0.2, 0.06), (0.4, 0.06), (0.5, 0.22), (0.48, 0.42), (0.06, 0.98), (0.52, 0.98)]],
        },
        '3' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.08, 0.16), (0.24, 0.04), (0.44, 0.08), (0.5, 0.26), (0.42, 0.44), (0.24, 0.48), (0.44, 0.54), (0.52, 0.74), (0.44, 0.94), (0.22, 0.98), (0.06, 0.86)]],
        },
        '4' => Glyph {
            advance: 0.6,
            strokes: &[&[(0.42, 0.98), (0.42, 0.04), (0.06, 0.68), (0.54, 0.68)]],
        },
        '5' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.48, 0.06), (0.1, 0.06), (0.08, 0.46), (0.34, 0.42), (0.48, 0.52), (0.52, 0.74), (0.44, 0.92), (0.24, 0.98), (0.08, 0.88)]],
        },
        '6' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.46, 0.12), (0.3, 0.04), (0.12, 0.16), (0.06, 0.52), (0.08, 0.82), (0.24, 0.98), (0.42, 0.94), (0.52, 0.76), (0.46, 0.54), (0.26, 0.46), (0.08, 0.58)]],
        },
        '7' => Glyph {
            advance: 0.56,
            strokes: &[&[(0.06, 0.06), (0.5, 0.06), (0.22, 0.98)]],
        },
        '8' => Glyph {
            advance: 0.58,
            strokes: &[
                &[(0.29, 0.48), (0.14, 0.4), (0.1, 0.22), (0.18, 0.08), (0.29, 0.04), (0.4, 0.08), (0.48, 0.22), (0.44, 0.4), (0.29, 0.48)],
                &[(0.29, 0.48), (0.1, 0.58), (0.06, 0.78), (0.14, 0.94), (0.29, 0.98), (0.44, 0.94), (0.52, 0.78), (0.48, 0.58), (0.29, 0.48)],
            ],
        },
        '9' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.12, 0.88), (0.28, 0.98), (0.46, 0.86), (0.52, 0.5), (0.5, 0.2), (0.34, 0.04), (0.16, 0.08), (0.06, 0.28), (0.12, 0.48), (0.32, 0.54), (0.5, 0.42)]],
        },
        ':' => Glyph {
            advance: 0.24,
            strokes: &[&[(0.12, 0.38), (0.12, 0.46)], &[(0.12, 0.88), (0.12, 0.96)]],
        },
        ';' => Glyph {
            advance: 0.24,
            strokes: &[&[(0.12, 0.38), (0.12, 0.46)], &[(0.14, 0.88), (0.1, 1.1)]],
        },
        '<' => Glyph { advance: 0.52, strokes: &[&[(0.44, 0.24), (0.1, 0.52), (0.44, 0.8)]] },
        '=' => Glyph { advance: 0.54, strokes: &[&[(0.06, 0.4), (0.48, 0.4)], &[(0.06, 0.68), (0.48, 0.68)]] },
        '>' => Glyph { advance: 0.52, strokes: &[&[(0.08, 0.24), (0.42, 0.52), (0.08, 0.8)]] },
        '?' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.08, 0.22), (0.2, 0.06), (0.38, 0.06), (0.48, 0.2), (0.46, 0.38), (0.28, 0.54), (0.28, 0.7)],
                &[(0.28, 0.92), (0.28, 1.0)],
            ],
        },
        '@' => Glyph {
            advance: 0.78,
            strokes: &[
                &[(0.56, 0.44), (0.44, 0.32), (0.3, 0.36), (0.24, 0.52), (0.28, 0.68), (0.42, 0.72), (0.54, 0.58), (0.56, 0.36), (0.58, 0.68), (0.66, 0.64), (0.7, 0.44), (0.64, 0.18), (0.44, 0.06), (0.2, 0.12), (0.08, 0.36), (0.08, 0.66), (0.2, 0.88), (0.46, 0.96), (0.64, 0.88)],
            ],
        },
        'A' => Glyph {
            advance: 0.66,
            strokes: &[&[(0.04, 0.98), (0.33, 0.04), (0.62, 0.98)], &[(0.15, 0.64), (0.51, 0.64)]],
        },
        'B' => Glyph {
            advance: 0.6,
            strokes: &[&[
                (0.08, 0.98), (0.08, 0.04), (0.36, 0.04), (0.48, 0.12), (0.5, 0.28), (0.42, 0.44),
                (0.28, 0.48), (0.08, 0.48), (0.36, 0.48), (0.52, 0.56), (0.54, 0.76), (0.46, 0.92),
                (0.32, 0.98), (0.08, 0.98),
            ]],
        },
        'C' => Glyph {
            advance: 0.62,
            strokes: &[&[(0.56, 0.22), (0.44, 0.08), (0.28, 0.04), (0.14, 0.14), (0.06, 0.38), (0.06, 0.66), (0.14, 0.88), (0.28, 0.98), (0.44, 0.94), (0.56, 0.8)]],
        },
        'D' => Glyph {
            advance: 0.62,
            strokes: &[&[(0.08, 0.98), (0.08, 0.04), (0.32, 0.04), (0.48, 0.14), (0.56, 0.36), (0.56, 0.68), (0.48, 0.88), (0.32, 0.98), (0.08, 0.98)]],
        },
        'E' => Glyph {
            advance: 0.54,
            strokes: &[&[(0.48, 0.04), (0.08, 0.04), (0.08, 0.98), (0.48, 0.98)], &[(0.08, 0.48), (0.4, 0.48)]],
        },
        'F' => Glyph {
            advance: 0.52,
            strokes: &[&[(0.46, 0.04), (0.08, 0.04), (0.08, 0.98)], &[(0.08, 0.48), (0.38, 0.48)]],
        },
        'G' => Glyph {
            advance: 0.64,
            strokes: &[&[(0.56, 0.22), (0.44, 0.08), (0.28, 0.04), (0.14, 0.14), (0.06, 0.38), (0.06, 0.66), (0.14, 0.88), (0.3, 0.98), (0.48, 0.92), (0.56, 0.74), (0.56, 0.52), (0.34, 0.52)]],
        },
        'H' => Glyph {
            advance: 0.62,
            strokes: &[&[(0.08, 0.04), (0.08, 0.98)], &[(0.54, 0.04), (0.54, 0.98)], &[(0.08, 0.48), (0.54, 0.48)]],
        },
        'I' => Glyph {
            advance: 0.36,
            strokes: &[&[(0.18, 0.04), (0.18, 0.98)], &[(0.06, 0.04), (0.3, 0.04)], &[(0.06, 0.98), (0.3, 0.98)]],
        },
        'J' => Glyph {
            advance: 0.5,
            strokes: &[&[(0.4, 0.04), (0.4, 0.76), (0.32, 0.94), (0.18, 0.98), (0.06, 0.88)]],
        },
        'K' => Glyph {
            advance: 0.6,
            strokes: &[&[(0.08, 0.04), (0.08, 0.98)], &[(0.54, 0.04), (0.08, 0.56)], &[(0.24, 0.42), (0.54, 0.98)]],
        },
        'L' => Glyph {
            advance: 0.52,
            strokes: &[&[(0.08, 0.04), (0.08, 0.98), (0.48, 0.98)]],
        },
        'M' => Glyph {
            advance: 0.74,
            strokes: &[&[(0.08, 0.98), (0.08, 0.04), (0.37, 0.62), (0.66, 0.04), (0.66, 0.98)]],
        },
        'N' => Glyph {
            advance: 0.64,
            strokes: &[&[(0.08, 0.98), (0.08, 0.04), (0.56, 0.98), (0.56, 0.04)]],
        },
        'O' => Glyph {
            advance: 0.64,
            strokes: &[&[(0.32, 0.04), (0.5, 0.14), (0.58, 0.36), (0.58, 0.68), (0.5, 0.88), (0.32, 0.98), (0.14, 0.88), (0.06, 0.68), (0.06, 0.36), (0.14, 0.14), (0.32, 0.04)]],
        },
        'P' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.08, 0.98), (0.08, 0.04), (0.36, 0.04), (0.5, 0.14), (0.52, 0.32), (0.44, 0.48), (0.28, 0.54), (0.08, 0.54)]],
        },
        'Q' => Glyph {
            advance: 0.66,
            strokes: &[
                &[(0.32, 0.04), (0.5, 0.14), (0.58, 0.36), (0.58, 0.68), (0.5, 0.88), (0.32, 0.98), (0.14, 0.88), (0.06, 0.68), (0.06, 0.36), (0.14, 0.14), (0.32, 0.04)],
                &[(0.36, 0.72), (0.6, 1.04)],
            ],
        },
        'R' => Glyph {
            advance: 0.6,
            strokes: &[
                &[(0.08, 0.98), (0.08, 0.04), (0.36, 0.04), (0.5, 0.14), (0.52, 0.3), (0.44, 0.46), (0.28, 0.52), (0.08, 0.52)],
                &[(0.3, 0.52), (0.54, 0.98)],
            ],
        },
        'S' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.5, 0.18), (0.36, 0.06), (0.18, 0.08), (0.08, 0.22), (0.14, 0.38), (0.38, 0.5), (0.52, 0.66), (0.5, 0.86), (0.34, 0.98), (0.14, 0.94), (0.06, 0.8)]],
        },
        'T' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.04, 0.04), (0.54, 0.04)], &[(0.29, 0.04), (0.29, 0.98)]],
        },
        'U' => Glyph {
            advance: 0.62,
            strokes: &[&[(0.08, 0.04), (0.08, 0.72), (0.16, 0.92), (0.31, 0.98), (0.46, 0.92), (0.54, 0.72), (0.54, 0.04)]],
        },
        'V' => Glyph {
            advance: 0.62,
            strokes: &[&[(0.06, 0.04), (0.31, 0.98), (0.56, 0.04)]],
        },
        'W' => Glyph {
            advance: 0.8,
            strokes: &[&[(0.04, 0.04), (0.22, 0.98), (0.4, 0.34), (0.58, 0.98), (0.76, 0.04)]],
        },
        'X' => Glyph {
            advance: 0.6,
            strokes: &[&[(0.06, 0.04), (0.54, 0.98)], &[(0.54, 0.04), (0.06, 0.98)]],
        },
        'Y' => Glyph {
            advance: 0.6,
            strokes: &[&[(0.06, 0.04), (0.3, 0.52), (0.54, 0.04)], &[(0.3, 0.52), (0.3, 0.98)]],
        },
        'Z' => Glyph {
            advance: 0.58,
            strokes: &[&[(0.06, 0.04), (0.52, 0.04), (0.06, 0.98), (0.52, 0.98)]],
        },
        '[' => Glyph { advance: 0.32, strokes: &[&[(0.24, 0.0), (0.08, 0.0), (0.08, 1.06), (0.24, 1.06)]] },
        '\\' => Glyph { advance: 0.46, strokes: &[&[(0.08, 0.0), (0.38, 1.0)]] },
        ']' => Glyph { advance: 0.32, strokes: &[&[(0.08, 0.0), (0.24, 0.0), (0.24, 1.06), (0.08, 1.06)]] },
        '^' => Glyph { advance: 0.46, strokes: &[&[(0.08, 0.38), (0.23, 0.1), (0.38, 0.38)]] },
        '_' => Glyph { advance: 0.56, strokes: &[&[(0.04, 1.04), (0.52, 1.04)]] },
        '`' => Glyph { advance: 0.28, strokes: &[&[(0.08, 0.04), (0.22, 0.22)]] },
        'a' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.1, 0.42), (0.26, 0.34), (0.42, 0.4), (0.46, 0.58), (0.46, 0.98)],
                &[(0.46, 0.62), (0.22, 0.62), (0.08, 0.72), (0.08, 0.9), (0.22, 0.98), (0.38, 0.92), (0.46, 0.8)],
            ],
        },
        'b' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.08, 0.04), (0.08, 0.98)],
                &[(0.08, 0.52), (0.24, 0.36), (0.4, 0.38), (0.48, 0.56), (0.48, 0.8), (0.38, 0.96), (0.2, 0.98), (0.08, 0.86)],
            ],
        },
        'c' => Glyph {
            advance: 0.5,
            strokes: &[&[(0.44, 0.46), (0.3, 0.34), (0.14, 0.42), (0.06, 0.64), (0.12, 0.88), (0.28, 0.98), (0.44, 0.88)]],
        },
        'd' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.46, 0.04), (0.46, 0.98)],
                &[(0.46, 0.52), (0.3, 0.36), (0.14, 0.38), (0.06, 0.56), (0.06, 0.8), (0.16, 0.96), (0.34, 0.98), (0.46, 0.86)],
            ],
        },
        'e' => Glyph {
            advance: 0.52,
            strokes: &[&[(0.06, 0.64), (0.46, 0.64), (0.44, 0.46), (0.3, 0.34), (0.14, 0.42), (0.06, 0.64), (0.12, 0.88), (0.28, 0.98), (0.44, 0.88)]],
        },
        'f' => Glyph {
            advance: 0.38,
            strokes: &[&[(0.34, 0.08), (0.24, 0.04), (0.16, 0.14), (0.16, 0.98)], &[(0.04, 0.38), (0.32, 0.38)]],
        },
        'g' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.46, 0.36), (0.46, 1.06), (0.36, 1.2), (0.18, 1.22), (0.08, 1.12)],
                &[(0.46, 0.52), (0.3, 0.36), (0.14, 0.38), (0.06, 0.56), (0.06, 0.78), (0.16, 0.92), (0.34, 0.94), (0.46, 0.82)],
            ],
        },
        'h' => Glyph {
            advance: 0.54,
            strokes: &[&[(0.08, 0.04), (0.08, 0.98)], &[(0.08, 0.52), (0.24, 0.36), (0.4, 0.38), (0.46, 0.54), (0.46, 0.98)]],
        },
        'i' => Glyph {
            advance: 0.24,
            strokes: &[&[(0.12, 0.36), (0.12, 0.98)], &[(0.12, 0.12), (0.12, 0.18)]],
        },
        'j' => Glyph {
            advance: 0.28,
            strokes: &[&[(0.18, 0.36), (0.18, 1.06), (0.1, 1.2), (0.02, 1.2)], &[(0.18, 0.12), (0.18, 0.18)]],
        },
        'k' => Glyph {
            advance: 0.5,
            strokes: &[&[(0.08, 0.04), (0.08, 0.98)], &[(0.44, 0.36), (0.08, 0.7)], &[(0.22, 0.58), (0.46, 0.98)]],
        },
        'l' => Glyph { advance: 0.24, strokes: &[&[(0.12, 0.04), (0.12, 0.9), (0.18, 0.98)]] },
        'm' => Glyph {
            advance: 0.76,
            strokes: &[
                &[(0.08, 0.36), (0.08, 0.98)],
                &[(0.08, 0.52), (0.2, 0.36), (0.34, 0.38), (0.38, 0.52), (0.38, 0.98)],
                &[(0.38, 0.52), (0.5, 0.36), (0.64, 0.38), (0.68, 0.52), (0.68, 0.98)],
            ],
        },
        'n' => Glyph {
            advance: 0.54,
            strokes: &[&[(0.08, 0.36), (0.08, 0.98)], &[(0.08, 0.52), (0.24, 0.36), (0.4, 0.38), (0.46, 0.54), (0.46, 0.98)]],
        },
        'o' => Glyph {
            advance: 0.54,
            strokes: &[&[(0.27, 0.34), (0.42, 0.42), (0.48, 0.66), (0.42, 0.9), (0.27, 0.98), (0.12, 0.9), (0.06, 0.66), (0.12, 0.42), (0.27, 0.34)]],
        },
        'p' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.08, 0.36), (0.08, 1.22)],
                &[(0.08, 0.52), (0.24, 0.36), (0.4, 0.38), (0.48, 0.56), (0.48, 0.8), (0.38, 0.96), (0.2, 0.98), (0.08, 0.86)],
            ],
        },
        'q' => Glyph {
            advance: 0.54,
            strokes: &[
                &[(0.46, 0.36), (0.46, 1.22)],
                &[(0.46, 0.52), (0.3, 0.36), (0.14, 0.38), (0.06, 0.56), (0.06, 0.8), (0.16, 0.96), (0.34, 0.98), (0.46, 0.86)],
            ],
        },
        'r' => Glyph {
            advance: 0.38,
            strokes: &[&[(0.08, 0.36), (0.08, 0.98)], &[(0.08, 0.54), (0.2, 0.38), (0.34, 0.38)]],
        },
        's' => Glyph {
            advance: 0.48,
            strokes: &[&[(0.42, 0.44), (0.28, 0.34), (0.12, 0.38), (0.08, 0.5), (0.18, 0.62), (0.36, 0.7), (0.44, 0.84), (0.32, 0.98), (0.14, 0.96), (0.06, 0.86)]],
        },
        't' => Glyph {
            advance: 0.38,
            strokes: &[&[(0.18, 0.12), (0.18, 0.88), (0.26, 0.98), (0.34, 0.94)], &[(0.04, 0.36), (0.34, 0.36)]],
        },
        'u' => Glyph {
            advance: 0.54,
            strokes: &[&[(0.08, 0.36), (0.08, 0.8), (0.18, 0.96), (0.34, 0.96), (0.46, 0.8)], &[(0.46, 0.36), (0.46, 0.98)]],
        },
        'v' => Glyph { advance: 0.52, strokes: &[&[(0.06, 0.36), (0.26, 0.98), (0.46, 0.36)]] },
        'w' => Glyph { advance: 0.7, strokes: &[&[(0.04, 0.36), (0.2, 0.98), (0.35, 0.52), (0.5, 0.98), (0.66, 0.36)]] },
        'x' => Glyph { advance: 0.48, strokes: &[&[(0.06, 0.36), (0.42, 0.98)], &[(0.42, 0.36), (0.06, 0.98)]] },
        'y' => Glyph {
            advance: 0.52,
            strokes: &[&[(0.06, 0.36), (0.26, 0.96)], &[(0.46, 0.36), (0.2, 1.18), (0.08, 1.22)]],
        },
        'z' => Glyph { advance: 0.48, strokes: &[&[(0.06, 0.36), (0.42, 0.36), (0.06, 0.98), (0.42, 0.98)]] },
        '{' => Glyph {
            advance: 0.34,
            strokes: &[&[(0.26, 0.0), (0.16, 0.06), (0.16, 0.44), (0.06, 0.53), (0.16, 0.62), (0.16, 1.0), (0.26, 1.06)]],
        },
        '|' => Glyph { advance: 0.24, strokes: &[&[(0.12, 0.0), (0.12, 1.08)]] },
        '}' => Glyph {
            advance: 0.34,
            strokes: &[&[(0.08, 0.0), (0.18, 0.06), (0.18, 0.44), (0.28, 0.53), (0.18, 0.62), (0.18, 1.0), (0.08, 1.06)]],
        },
        '~' => Glyph {
            advance: 0.56,
            strokes: &[&[(0.06, 0.58), (0.18, 0.42), (0.36, 0.62), (0.5, 0.44)]],
        },
        _ => Glyph {
            advance: 0.54,
            strokes: &[&[(0.08, 0.14), (0.46, 0.14), (0.46, 0.92), (0.08, 0.92), (0.08, 0.14)]],
        },
    }
}

fn measure_line(line: &str, spacing: f32) -> f32 {
    if line.is_empty() {
        return 0.0;
    }
    let mut w = 0.0;
    let count = line.chars().count();
    for (i, ch) in line.chars().enumerate() {
        w += glyph(ch).advance;
        if i + 1 < count {
            w += spacing;
        }
    }
    w
}

/// Computes the laid-out polylines of `text` centered around `(0, 0)` in canvas units.
pub fn layout_text_segments(text: &str, opts: &TextOptions) -> (Vec<((f32, f32), (f32, f32))>, f32, f32) {
    let size = opts.size.clamp(6.0, 512.0);
    let spacing = opts.letter_spacing.clamp(-0.1, 1.0);
    let line_h = opts.line_height.clamp(0.8, 3.0);
    let lines: Vec<&str> = text.split('\n').collect();
    let widths: Vec<f32> = lines.iter().map(|l| measure_line(l, spacing)).collect();
    let max_w = widths.iter().copied().fold(0.0_f32, f32::max) * size;
    let total_h = (lines.len().saturating_sub(1) as f32 * line_h + 1.0) * size;

    let mut segs = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let lw = widths[li] * size;
        let x0 = match opts.align {
            TextAlign::Left => -max_w * 0.5,
            TextAlign::Center => -lw * 0.5,
            TextAlign::Right => max_w * 0.5 - lw,
        };
        let y0 = -total_h * 0.5 + li as f32 * line_h * size;
        let mut pen_x = x0;
        let count = line.chars().count();
        for (ci, ch) in line.chars().enumerate() {
            let g = glyph(ch);
            for poly in g.strokes {
                if poly.len() == 1 {
                    let p = (pen_x + poly[0].0 * size, y0 + poly[0].1 * size);
                    segs.push((p, p));
                } else {
                    for pair in poly.windows(2) {
                        let a = (pen_x + pair[0].0 * size, y0 + pair[0].1 * size);
                        let b = (pen_x + pair[1].0 * size, y0 + pair[1].1 * size);
                        segs.push((a, b));
                    }
                }
            }
            pen_x += g.advance * size;
            if ci + 1 < count {
                pen_x += spacing * size;
            }
        }
    }
    (segs, max_w, total_h)
}

#[inline]
fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let vv = vx * vx + vy * vy;
    if vv < 1e-6 {
        return (wx * wx + wy * wy).sqrt();
    }
    let t = ((wx * vx + wy * vy) / vv).clamp(0.0, 1.0);
    let dx = px - (ax + vx * t);
    let dy = py - (ay + vy * t);
    (dx * dx + dy * dy).sqrt()
}

/// Rasterize text centered at `(cx, cy)` onto the active layer, respecting
/// selection mask and layer alpha lock.
pub fn render_text(
    canvas: &mut Canvas,
    text: &str,
    cx: f32,
    cy: f32,
    opts: &TextOptions,
) -> Option<TileDiff> {
    if text.trim().is_empty() {
        return None;
    }
    let size = opts.size.clamp(6.0, 512.0);
    let half_stroke = (size * opts.weight.clamp(0.03, 0.24) * 0.5).max(0.75);
    let (local_segs, _, _) = layout_text_segments(text, opts);
    if local_segs.is_empty() {
        return None;
    }

    let rad = opts.rotation_deg.to_radians();
    let (sin, cos) = rad.sin_cos();
    let mut segs = Vec::with_capacity(local_segs.len());
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for (a, b) in local_segs {
        let ax = cx + a.0 * cos - a.1 * sin;
        let ay = cy + a.0 * sin + a.1 * cos;
        let bx = cx + b.0 * cos - b.1 * sin;
        let by = cy + b.0 * sin + b.1 * cos;
        min_x = min_x.min(ax).min(bx);
        min_y = min_y.min(ay).min(by);
        max_x = max_x.max(ax).max(bx);
        max_y = max_y.max(ay).max(by);
        segs.push((ax, ay, bx, by));
    }

    let pad = half_stroke + 1.5;
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x0 = ((min_x - pad).floor() as i32).clamp(0, cw);
    let y0 = ((min_y - pad).floor() as i32).clamp(0, ch);
    let x1 = ((max_x + pad).ceil() as i32).clamp(0, cw);
    let y1 = ((max_y + pad).ceil() as i32).clamp(0, ch);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }

    let layer_idx = canvas.active.min(canvas.layers.len() - 1);
    let alpha_locked = canvas.layers[layer_idx].alpha_locked;
    let w = canvas.width as usize;
    let src_alpha = (opts.color.a as f32 / 255.0) * opts.opacity.clamp(0.0, 1.0);
    if src_alpha <= 0.0 {
        return None;
    }

    // Build a compact coverage buffer over the text bounding box so overlapping
    // stroke segments don't double-darken semi-transparent text.
    let bw = (x1 - x0) as usize;
    let bh = (y1 - y0) as usize;
    let mut cov = vec![0.0_f32; bw * bh];

    for &(ax, ay, bx, by) in &segs {
        let sx0 = ((ax.min(bx) - pad).floor() as i32).clamp(x0, x1);
        let sy0 = ((ay.min(by) - pad).floor() as i32).clamp(y0, y1);
        let sx1 = ((ax.max(bx) + pad).ceil() as i32).clamp(x0, x1);
        let sy1 = ((ay.max(by) + pad).ceil() as i32).clamp(y0, y1);
        for y in sy0..sy1 {
            let py = y as f32 + 0.5;
            let row = (y - y0) as usize * bw;
            for x in sx0..sx1 {
                let px = x as f32 + 0.5;
                let d = dist_to_segment(px, py, ax, ay, bx, by);
                let c = (half_stroke + 0.75 - d).clamp(0.0, 1.0);
                if c > 0.0 {
                    let idx = row + (x - x0) as usize;
                    if c > cov[idx] {
                        cov[idx] = c;
                    }
                }
            }
        }
    }

    let sel: Option<Selection> = canvas.selection.clone();
    let sr = opts.color.r as f32;
    let sg = opts.color.g as f32;
    let sb = opts.color.b as f32;

    canvas.edit_start();
    canvas.edit_record_rect(x0, y0, x1, y1);
    let mut changed = false;
    {
        let layer = &mut canvas.layers[layer_idx];
        let pixels = Arc::make_mut(&mut layer.pixels);
        for y in y0..y1 {
            let row = (y - y0) as usize * bw;
            for x in x0..x1 {
                let mut c = cov[row + (x - x0) as usize];
                if c <= 0.0 {
                    continue;
                }
                if let Some(s) = sel.as_ref() {
                    let m = s.mask_at(x as u32, y as u32) as f32 / 255.0;
                    if m <= 0.0 {
                        continue;
                    }
                    c *= m;
                }
                let sa = (src_alpha * c).clamp(0.0, 1.0);
                if sa <= 0.0 {
                    continue;
                }
                let off = (y as usize * w + x as usize) * 4;
                let dst = &mut pixels[off..off + 4];
                if alpha_locked {
                    if dst[3] == 0 {
                        continue;
                    }
                    dst[0] = (dst[0] as f32 + (sr - dst[0] as f32) * sa).round().clamp(0.0, 255.0) as u8;
                    dst[1] = (dst[1] as f32 + (sg - dst[1] as f32) * sa).round().clamp(0.0, 255.0) as u8;
                    dst[2] = (dst[2] as f32 + (sb - dst[2] as f32) * sa).round().clamp(0.0, 255.0) as u8;
                } else {
                    let da = dst[3] as f32 / 255.0;
                    let oa = sa + da * (1.0 - sa);
                    if oa <= 0.0 {
                        continue;
                    }
                    let inv = 1.0 / oa;
                    let wd = da * (1.0 - sa);
                    dst[0] = ((sr * sa + dst[0] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
                    dst[1] = ((sg * sa + dst[1] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
                    dst[2] = ((sb * sa + dst[2] as f32 * wd) * inv).round().clamp(0.0, 255.0) as u8;
                    dst[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                changed = true;
            }
        }
    }

    if !changed {
        canvas.edit_cancel();
        return None;
    }

    canvas.mark_dirty_rect(x0, y0, x1, y1);
    canvas.edit_finish().filter(|d| !d.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_opaque(canvas: &Canvas) -> usize {
        canvas.layers[0].pixels.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn empty_or_whitespace_is_noop() {
        let mut c = Canvas::new(128, 128);
        assert!(render_text(&mut c, "", 64.0, 64.0, &TextOptions::default()).is_none());
        assert!(render_text(&mut c, "   \n ", 64.0, 64.0, &TextOptions::default()).is_none());
        assert_eq!(count_opaque(&c), 0);
    }

    #[test]
    fn renders_visible_colored_pixels() {
        let mut c = Canvas::new(320, 160);
        let opts = TextOptions {
            size: 48.0,
            color: Color::rgb(255, 64, 32),
            ..Default::default()
        };
        let diff = render_text(&mut c, "Hello!", 160.0, 80.0, &opts);
        assert!(diff.is_some());
        let painted = count_opaque(&c);
        assert!(painted > 200, "expected substantial painted pixels, got {painted}");
        let sample = c.layers[0].pixels.chunks_exact(4).find(|p| p[3] == 255).unwrap();
        assert_eq!(sample[0], 255);
        assert_eq!(sample[1], 64);
        assert_eq!(sample[2], 32);
    }

    #[test]
    fn multiline_and_alignment_shift_layout() {
        let mut left_opts = TextOptions { size: 32.0, align: TextAlign::Left, ..Default::default() };
        let (l_segs, _, _) = layout_text_segments("I\nMMMM", &left_opts);
        left_opts.align = TextAlign::Right;
        let (r_segs, _, _) = layout_text_segments("I\nMMMM", &left_opts);
        let min_lx = l_segs.iter().map(|s| s.0 .0.min(s.1 .0)).fold(f32::MAX, f32::min);
        let max_lx = l_segs.iter().map(|s| s.0 .0.max(s.1 .0)).fold(f32::MIN, f32::max);
        let l_first_x = l_segs[0].0 .0;
        let r_first_x = r_segs[0].0 .0;
        assert!(r_first_x > l_first_x, "right-aligned short line should shift right");
        assert!(max_lx > min_lx);
    }

    #[test]
    fn respects_selection_clipping() {
        let mut c = Canvas::new(200, 120);
        c.selection = Selection::rect(200, 120, 0.0, 0.0, 100.0, 120.0);
        let opts = TextOptions { size: 40.0, ..Default::default() };
        assert!(render_text(&mut c, "ABCD", 100.0, 60.0, &opts).is_some());
        for y in 0..120 {
            for x in 100..200 {
                let a = c.layers[0].pixels[(y * 200 + x) * 4 + 3];
                assert_eq!(a, 0, "pixel outside selection at ({x},{y}) should remain transparent");
            }
        }
    }

    #[test]
    fn respects_rotation() {
        let mut c = Canvas::new(240, 240);
        let opts = TextOptions { size: 36.0, rotation_deg: 45.0, ..Default::default() };
        assert!(render_text(&mut c, "HI", 120.0, 120.0, &opts).is_some());
        assert!(count_opaque(&c) > 80);
    }

    #[test]
    fn semi_transparent_overlapping_strokes_do_not_double_darken() {
        let mut c = Canvas::new(160, 160);
        let opts = TextOptions {
            size: 64.0,
            color: Color::rgb(0, 0, 0),
            opacity: 0.5,
            ..Default::default()
        };
        assert!(render_text(&mut c, "X", 80.0, 80.0, &opts).is_some());
        let max_a = c.layers[0].pixels.chunks_exact(4).map(|p| p[3]).max().unwrap();
        assert!(max_a <= 130, "coverage buffer should prevent alpha stacking, got {max_a}");
    }
}
