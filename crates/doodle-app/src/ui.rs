use doodle_core::blend::BlendMode;
use doodle_core::brush::{BrushKind, BrushParams, Symmetry};
use doodle_core::color::Color;
use doodle_core::comic::{FrameLayout, MaterialKind};
use doodle_core::filter::FilterKind;
use doodle_core::project::{ExportFormat, ProjectSort};
use doodle_core::ruler::RulerKind;
use doodle_core::selection::SelectionMode;
use doodle_core::settings::ThemeMode;
use doodle_core::shape::ShapeKind;
use doodle_core::text::{layout_text_segments, TextAlign};
use doodle_core::transform::TransformParams;

use crate::input::TouchMode;
use crate::state::{
    App, CanvasBg, CanvasTransform, Dialog, DialogAction, Screen, Tool, ToolGroup,
    GALLERY_PAGE_SIZE, TOP_H,
};

thread_local! {
    static THEME: std::cell::Cell<ThemeMode> = const { std::cell::Cell::new(ThemeMode::Dark) };
}

fn set_palette_theme(theme: ThemeMode) {
    THEME.with(|c| c.set(theme));
}

fn palette_theme() -> ThemeMode {
    THEME.with(|c| c.get())
}

fn pal_pick(
    light: egui::Color32,
    dark: egui::Color32,
    oled: egui::Color32,
) -> egui::Color32 {
    match palette_theme() {
        ThemeMode::Light => light,
        ThemeMode::Dark => dark,
        ThemeMode::Oled => oled,
    }
}

fn pal_bg() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(242, 246, 248),
        egui::Color32::from_rgb(14, 18, 21),
        egui::Color32::BLACK,
    )
}

fn pal_surface() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(252, 254, 255),
        egui::Color32::from_rgb(20, 25, 29),
        egui::Color32::from_rgb(10, 12, 14),
    )
}

fn pal_surf_low() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(232, 238, 243),
        egui::Color32::from_rgb(16, 21, 24),
        egui::Color32::from_rgb(6, 8, 10),
    )
}

fn pal_surf_cont() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(225, 232, 239),
        egui::Color32::from_rgb(27, 34, 40),
        egui::Color32::from_rgb(16, 19, 23),
    )
}

fn pal_surf_high() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(214, 223, 232),
        egui::Color32::from_rgb(37, 46, 54),
        egui::Color32::from_rgb(24, 29, 35),
    )
}

fn pal_surf_max() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(200, 212, 223),
        egui::Color32::from_rgb(49, 60, 69),
        egui::Color32::from_rgb(34, 41, 49),
    )
}

fn pal_outline_var() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(188, 199, 209),
        egui::Color32::from_rgb(53, 65, 74),
        egui::Color32::from_rgb(36, 44, 52),
    )
}

fn pal_outline() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(142, 155, 167),
        egui::Color32::from_rgb(75, 90, 101),
        egui::Color32::from_rgb(58, 70, 81),
    )
}

fn pal_on_surf() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(25, 32, 37),
        egui::Color32::from_rgb(231, 238, 242),
        egui::Color32::from_rgb(236, 241, 245),
    )
}

fn pal_on_surf_var() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(75, 88, 98),
        egui::Color32::from_rgb(168, 183, 194),
        egui::Color32::from_rgb(156, 170, 181),
    )
}

fn pal_primary() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(0, 111, 138),
        egui::Color32::from_rgb(76, 215, 246),
        egui::Color32::from_rgb(94, 224, 255),
    )
}

fn pal_on_primary() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(255, 255, 255),
        egui::Color32::from_rgb(4, 37, 47),
        egui::Color32::from_rgb(2, 30, 39),
    )
}

fn pal_primary_cont() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(176, 235, 251),
        egui::Color32::from_rgb(18, 75, 90),
        egui::Color32::from_rgb(8, 58, 71),
    )
}

fn pal_on_primary_cont() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(0, 46, 58),
        egui::Color32::from_rgb(182, 240, 255),
        egui::Color32::from_rgb(190, 243, 255),
    )
}

fn pal_error() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(180, 32, 32),
        egui::Color32::from_rgb(255, 180, 170),
        egui::Color32::from_rgb(255, 190, 182),
    )
}

fn pal_error_cont() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(255, 218, 214),
        egui::Color32::from_rgb(92, 30, 26),
        egui::Color32::from_rgb(80, 24, 22),
    )
}

fn pal_preview() -> egui::Color32 {
    pal_pick(
        egui::Color32::from_rgb(148, 94, 0),
        egui::Color32::from_rgb(255, 217, 138),
        egui::Color32::from_rgb(255, 221, 150),
    )
}

fn to_color32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    egui::Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn uv_rect() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

#[derive(Clone, Copy)]
enum ValFmt {
    Int,
    Decimal,
    Percent,
}

fn format_value(v: f32, fmt: ValFmt, suffix: &str) -> String {
    match fmt {
        ValFmt::Int => format!("{:.0}{}", v, suffix),
        ValFmt::Decimal => format!("{:.2}{}", v, suffix),
        ValFmt::Percent => format!("{:.0}%", v * 100.0),
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Home,
    Undo,
    Redo,
    Layers,
    More,
    Tune,
    Brush,
    Eraser,
    Smudge,
    Blur,
    Fill,
    Gradient,
    Picker,
    Move,
    Select,
    Shape,
    Close,
    Eye,
    EyeOff,
    Plus,
    Minus,
    ChevronRight,
    Ruler,
    Fullscreen,
    Settings,
    Import,
}

fn draw_icon(p: &egui::Painter, icon: Icon, c: egui::Pos2, size: f32, color: egui::Color32) {
    let h = size * 0.5;
    let w = (size * 0.095).clamp(1.4, 2.2);
    let st = egui::Stroke::new(w, color);
    let pt = |x: f32, y: f32| egui::pos2(c.x + x * h, c.y + y * h);
    let map = |pts: &[(f32, f32)]| -> Vec<egui::Pos2> {
        pts.iter().map(|&(x, y)| pt(x, y)).collect()
    };
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(map(pts), st));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::closed_line(map(pts), st));
    };
    let filled = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::convex_polygon(map(pts), color, egui::Stroke::NONE));
    };
    match icon {
        Icon::Home => {
            line(&[(-0.85, 0.0), (0.0, -0.8), (0.85, 0.0)]);
            line(&[(-0.62, 0.0), (-0.62, 0.7), (0.62, 0.7), (0.62, 0.0)]);
            line(&[(-0.2, 0.7), (-0.2, 0.22), (0.2, 0.22), (0.2, 0.7)]);
        }
        Icon::Undo => {
            line(&[(-0.72, -0.08), (-0.38, -0.44)]);
            line(&[(-0.72, -0.08), (-0.38, 0.28)]);
            line(&[(-0.72, -0.08), (0.05, -0.08), (0.42, 0.0), (0.68, 0.24), (0.74, 0.55)]);
        }
        Icon::Redo => {
            line(&[(0.72, -0.08), (0.38, -0.44)]);
            line(&[(0.72, -0.08), (0.38, 0.28)]);
            line(&[(0.72, -0.08), (-0.05, -0.08), (-0.42, 0.0), (-0.68, 0.24), (-0.74, 0.55)]);
        }
        Icon::Layers => {
            closed(&[(-0.82, -0.35), (0.0, -0.78), (0.82, -0.35), (0.0, 0.08)]);
            line(&[(-0.82, 0.08), (0.0, 0.50), (0.82, 0.08)]);
            line(&[(-0.82, 0.40), (0.0, 0.82), (0.82, 0.40)]);
        }
        Icon::More => {
            for x in [-0.55, 0.0, 0.55] {
                p.circle_filled(pt(x, 0.0), h * 0.16, color);
            }
        }
        Icon::Tune => {
            line(&[(-0.72, -0.45), (0.72, -0.45)]);
            line(&[(-0.72, 0.0), (0.72, 0.0)]);
            line(&[(-0.72, 0.45), (0.72, 0.45)]);
            p.circle_filled(pt(-0.22, -0.45), h * 0.17, color);
            p.circle_filled(pt(0.30, 0.0), h * 0.17, color);
            p.circle_filled(pt(-0.08, 0.45), h * 0.17, color);
        }
        Icon::Brush => {
            line(&[(-0.7, 0.7), (-0.05, 0.05)]);
            filled(&[(0.08, -0.12), (0.25, -0.58), (0.55, -0.74), (0.74, -0.5), (0.58, -0.2)]);
        }
        Icon::Eraser => {
            closed(&[(-0.72, 0.28), (-0.15, -0.62), (0.72, -0.02), (0.14, 0.68), (-0.38, 0.68)]);
            line(&[(-0.48, -0.12), (0.40, 0.58)]);
        }
        Icon::Smudge => {
            line(&[(-0.7, 0.45), (-0.3, 0.2), (0.1, 0.45), (0.5, 0.2), (0.72, 0.32)]);
            line(&[(-0.5, 0.1), (-0.15, -0.12), (0.2, 0.1), (0.55, -0.12)]);
            line(&[(-0.25, -0.32), (0.0, -0.55), (0.35, -0.4), (0.55, -0.62)]);
        }
        Icon::Blur => {
            p.circle_filled(pt(0.0, 0.0), h * 0.15, color);
            p.circle_stroke(pt(0.0, 0.0), h * 0.44, st);
            p.circle_stroke(pt(0.0, 0.0), h * 0.74, egui::Stroke::new(w * 0.8, color));
        }
        Icon::Fill => {
            closed(&[
                (0.0, -0.78), (0.28, -0.32), (0.50, -0.02), (0.56, 0.26),
                (0.44, 0.54), (0.2, 0.72), (0.0, 0.78), (-0.2, 0.72),
                (-0.44, 0.54), (-0.56, 0.26), (-0.50, -0.02), (-0.28, -0.32),
            ]);
            line(&[(-0.26, 0.30), (0.0, 0.44), (0.26, 0.30)]);
        }
        Icon::Gradient => {
            closed(&[(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)]);
            filled(&[(-0.68, 0.68), (0.68, -0.68), (0.68, 0.68)]);
        }
        Icon::Picker => {
            line(&[(-0.62, 0.62), (0.30, -0.30)]);
            p.circle_filled(pt(0.46, -0.46), h * 0.24, color);
            line(&[(-0.7, 0.7), (-0.44, 0.44)]);
            line(&[(0.06, -0.42), (0.42, -0.06)]);
        }
        Icon::Move => {
            line(&[(-0.78, 0.0), (0.78, 0.0)]);
            line(&[(0.0, -0.78), (0.0, 0.78)]);
            line(&[(-0.4, -0.34), (-0.78, 0.0), (-0.4, 0.34)]);
            line(&[(0.4, -0.34), (0.78, 0.0), (0.4, 0.34)]);
            line(&[(-0.34, -0.4), (0.0, -0.78), (0.34, -0.4)]);
            line(&[(-0.34, 0.4), (0.0, 0.78), (0.34, 0.4)]);
        }
        Icon::Select => {
            line(&[(-0.72, -0.3), (-0.72, -0.72), (-0.3, -0.72)]);
            line(&[(0.3, -0.72), (0.72, -0.72), (0.72, -0.3)]);
            line(&[(0.72, 0.3), (0.72, 0.72), (0.3, 0.72)]);
            line(&[(-0.3, 0.72), (-0.72, 0.72), (-0.72, 0.3)]);
        }
        Icon::Shape => {
            line(&[(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7), (-0.7, -0.7)]);
            line(&[(-0.7, 0.7), (0.7, -0.7)]);
        }
        Icon::Close => {
            line(&[(-0.62, -0.62), (0.62, 0.62)]);
            line(&[(0.62, -0.62), (-0.62, 0.62)]);
        }
        Icon::Eye | Icon::EyeOff => {
            let mut pts = Vec::with_capacity(24);
            for i in 0..24 {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                pts.push(pt(a.cos() * 0.78, a.sin() * 0.46));
            }
            p.add(egui::Shape::closed_line(pts, st));
            p.circle_filled(pt(0.0, 0.0), h * 0.2, color);
            if matches!(icon, Icon::EyeOff) {
                p.line_segment(
                    [pt(-0.76, 0.64), pt(0.76, -0.64)],
                    egui::Stroke::new(w * 1.25, color),
                );
            }
        }
        Icon::Plus => {
            line(&[(-0.62, 0.0), (0.62, 0.0)]);
            line(&[(0.0, -0.62), (0.0, 0.62)]);
        }
        Icon::Minus => {
            line(&[(-0.62, 0.0), (0.62, 0.0)]);
        }
        Icon::ChevronRight => {
            line(&[(-0.25, -0.6), (0.35, 0.0), (-0.25, 0.6)]);
        }
        Icon::Ruler => {
            closed(&[(-0.78, -0.32), (0.78, -0.32), (0.78, 0.32), (-0.78, 0.32)]);
            line(&[(-0.46, -0.32), (-0.46, 0.0)]);
            line(&[(-0.15, -0.32), (-0.15, 0.12)]);
            line(&[(0.15, -0.32), (0.15, 0.0)]);
            line(&[(0.46, -0.32), (0.46, 0.12)]);
        }
        Icon::Fullscreen => {
            line(&[(-0.72, -0.28), (-0.72, -0.72), (-0.28, -0.72)]);
            line(&[(0.28, -0.72), (0.72, -0.72), (0.72, -0.28)]);
            line(&[(0.72, 0.28), (0.72, 0.72), (0.28, 0.72)]);
            line(&[(-0.28, 0.72), (-0.72, 0.72), (-0.72, 0.28)]);
        }
        Icon::Settings => {
            p.circle_stroke(c, h * 0.36, st);
            p.circle_filled(c, h * 0.12, color);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let d = [a.cos(), a.sin()];
                p.line_segment(
                    [pt(d[0] * 0.52, d[1] * 0.52), pt(d[0] * 0.82, d[1] * 0.82)],
                    st,
                );
            }
        }
        Icon::Import => {
            closed(&[(-0.78, -0.52), (0.78, -0.52), (0.78, 0.62), (-0.78, 0.62)]);
            line(&[(-0.78, 0.26), (-0.34, -0.08), (0.04, 0.24), (0.36, -0.02), (0.78, 0.34)]);
            p.circle_filled(pt(-0.42, -0.22), h * 0.13, color);
        }
    }
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    enabled: bool,
    badge: Option<String>,
    tooltip: &str,
) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    let bg = if active {
        pal_primary_cont()
    } else if pressed {
        pal_surf_max()
    } else if hovered {
        pal_surf_high()
    } else {
        egui::Color32::TRANSPARENT
    };
    if bg != egui::Color32::TRANSPARENT {
        p.rect_filled(rect, egui::CornerRadius::same(11), bg);
    }
    let fg = if !enabled {
        pal_outline_var()
    } else if active {
        pal_on_primary_cont()
    } else if hovered {
        pal_on_surf()
    } else {
        pal_on_surf_var()
    };
    draw_icon(p, icon, rect.center(), size * 0.52, fg);
    if let Some(text) = badge {
        let bc = egui::pos2(rect.right() - 9.0, rect.top() + 9.0);
        p.circle_filled(bc, 6.5, pal_primary());
        p.text(
            bc,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(8.5),
            pal_on_primary(),
        );
    }
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

fn paint_icon_tile(
    p: &egui::Painter,
    rect: egui::Rect,
    icon: Icon,
    active: bool,
    hovered: bool,
    enabled: bool,
    icon_size: f32,
) {
    let bg = if active {
        pal_primary_cont()
    } else if hovered && enabled {
        pal_surf_cont()
    } else {
        egui::Color32::TRANSPARENT
    };
    if bg != egui::Color32::TRANSPARENT {
        p.rect_filled(rect, egui::CornerRadius::same(12), bg);
    }
    let fg = if !enabled {
        pal_outline_var()
    } else if active {
        pal_on_primary_cont()
    } else if hovered {
        pal_on_surf()
    } else {
        pal_on_surf_var()
    };
    draw_icon(p, icon, rect.center(), icon_size, fg);
}

fn icon_tile_at(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    icon: Icon,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let resp = ui.interact(rect, id, sense);
    paint_icon_tile(ui.painter(), rect, icon, active, resp.hovered(), enabled, 20.0);
    resp
}

fn icon_for_group(group: ToolGroup) -> Icon {
    match group {
        ToolGroup::Brush => Icon::Brush,
        ToolGroup::Eraser => Icon::Eraser,
        ToolGroup::Smudge => Icon::Smudge,
        ToolGroup::Blur => Icon::Blur,
        ToolGroup::Bucket => Icon::Fill,
        ToolGroup::Gradient => Icon::Gradient,
        ToolGroup::Picker => Icon::Picker,
        ToolGroup::Move => Icon::Move,
        ToolGroup::Select => Icon::Select,
        ToolGroup::Shape => Icon::Shape,
    }
}

fn short_group_label(group: ToolGroup) -> &'static str {
    match group {
        ToolGroup::Brush => "Brush",
        ToolGroup::Eraser => "Eraser",
        ToolGroup::Smudge => "Smudge",
        ToolGroup::Blur => "Blur",
        ToolGroup::Bucket => "Fill",
        ToolGroup::Gradient => "Grad",
        ToolGroup::Picker => "Picker",
        ToolGroup::Move => "Move",
        ToolGroup::Select => "Select",
        ToolGroup::Shape => "Shape",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnKind {
    Filled,
    Tonal,
    Outlined,
    Text,
    Danger,
}

fn m3_button_sized(
    ui: &mut egui::Ui,
    label: &str,
    kind: BtnKind,
    enabled: bool,
    size: egui::Vec2,
    font_size: f32,
) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    let radius = egui::CornerRadius::same((size.y * 0.5).clamp(8.0, 20.0) as u8);
    let (bg, fg, outline) = if !enabled {
        let bg = if matches!(kind, BtnKind::Filled | BtnKind::Tonal | BtnKind::Danger) {
            pal_surf_cont()
        } else {
            egui::Color32::TRANSPARENT
        };
        let outline = if matches!(kind, BtnKind::Outlined) {
            egui::Stroke::new(1.0_f32, pal_outline_var())
        } else {
            egui::Stroke::NONE
        };
        (bg, pal_outline(), outline)
    } else {
        match kind {
            BtnKind::Filled => {
                let bg = if pressed {
                    mix(pal_primary(), pal_surf_low(), 0.18)
                } else if hovered {
                    mix(pal_primary(), egui::Color32::WHITE, 0.14)
                } else {
                    pal_primary()
                };
                (bg, pal_on_primary(), egui::Stroke::NONE)
            }
            BtnKind::Tonal => {
                let bg = if pressed {
                    mix(pal_primary_cont(), pal_surf_low(), 0.16)
                } else if hovered {
                    mix(pal_primary_cont(), egui::Color32::WHITE, 0.10)
                } else {
                    pal_primary_cont()
                };
                (bg, pal_on_primary_cont(), egui::Stroke::NONE)
            }
            BtnKind::Outlined => {
                let bg = if pressed {
                    pal_surf_max()
                } else if hovered {
                    pal_surf_cont()
                } else {
                    egui::Color32::TRANSPARENT
                };
                (bg, pal_on_surf(), egui::Stroke::new(1.0_f32, pal_outline()))
            }
            BtnKind::Text => {
                let bg = if pressed {
                    pal_surf_max()
                } else if hovered {
                    pal_surf_cont()
                } else {
                    egui::Color32::TRANSPARENT
                };
                (bg, pal_primary(), egui::Stroke::NONE)
            }
            BtnKind::Danger => {
                let bg = if pressed {
                    mix(pal_error_cont(), pal_surf_low(), 0.16)
                } else if hovered {
                    mix(pal_error_cont(), egui::Color32::WHITE, 0.10)
                } else {
                    pal_error_cont()
                };
                (bg, pal_error(), egui::Stroke::NONE)
            }
        }
    };
    if bg != egui::Color32::TRANSPARENT {
        p.rect_filled(rect, radius, bg);
    }
    if outline != egui::Stroke::NONE {
        p.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    }
    let galley = p.layout_no_wrap(label.to_owned(), egui::FontId::proportional(font_size), pal_on_surf());
    p.galley_with_override_text_color(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

fn m3_small_button(ui: &mut egui::Ui, label: &str, kind: BtnKind, enabled: bool) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.5), pal_on_surf());
    let w = (galley.size().x + 20.0).ceil();
    m3_button_sized(ui, label, kind, enabled, egui::vec2(w, 28.0), 11.5)
}

fn chip(ui: &mut egui::Ui, label: &str, selected: bool, enabled: bool) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.5), pal_on_surf());
    let w = (galley.size().x + 20.0).ceil();
    let h = 28.0;
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    let radius = egui::CornerRadius::same(14);
    let (bg, fg, outline) = if !enabled {
        (egui::Color32::TRANSPARENT, pal_outline(), egui::Stroke::new(1.0_f32, pal_outline_var()))
    } else if selected {
        (pal_primary_cont(), pal_on_primary_cont(), egui::Stroke::new(1.0_f32, pal_primary()))
    } else if pressed {
        (pal_surf_high(), pal_on_surf(), egui::Stroke::new(1.0_f32, pal_outline()))
    } else if hovered {
        (pal_surf_cont(), pal_on_surf(), egui::Stroke::new(1.0_f32, pal_outline()))
    } else {
        (egui::Color32::TRANSPARENT, pal_on_surf_var(), egui::Stroke::new(1.0_f32, pal_outline_var()))
    };
    if bg != egui::Color32::TRANSPARENT {
        p.rect_filled(rect, radius, bg);
    }
    if outline != egui::Stroke::NONE {
        p.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    }
    p.galley_with_override_text_color(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(pal_surf_cont())
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(3.0);
    ui.label(egui::RichText::new(text).size(11.5).strong().color(pal_primary()));
    ui.add_space(3.0);
}

fn hint_text(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).color(pal_on_surf_var()));
}

fn compact_slider(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    salt: &'static str,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    fmt: ValFmt,
    suffix: &str,
) -> bool {
    let id = ui.id().with(("dock_slider", salt));
    let resp = ui.interact(rect, id, egui::Sense::click_and_drag());
    let old = *value;
    let active = resp.is_pointer_button_down_on() || resp.clicked() || resp.dragged();
    let x0 = rect.left() + 42.0;
    let x1 = rect.right() - 46.0;
    if active {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
            *value = min + t * (max - min);
        }
    }
    let v = value.clamp(min.min(max), max.max(min));
    let t = ((v - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
    let p = ui.painter();
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 1.0, cy),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(10.5),
        pal_on_surf_var(),
    );
    p.text(
        egui::pos2(rect.right() - 1.0, cy),
        egui::Align2::RIGHT_CENTER,
        format_value(v, fmt, suffix),
        egui::FontId::proportional(10.5),
        pal_on_surf(),
    );
    p.rect_filled(
        egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2((x1 - x0).max(4.0), 4.0)),
        egui::CornerRadius::same(2),
        pal_surf_max(),
    );
    let fill_w = ((x1 - x0) * t).max(0.0);
    if fill_w > 0.5 {
        p.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2(fill_w, 4.0)),
            egui::CornerRadius::same(2),
            pal_primary(),
        );
    }
    let knob = egui::pos2(x0 + (x1 - x0) * t, cy);
    let r = if active || resp.hovered() { 7.0 } else { 6.0 };
    p.circle_filled(knob, r + 1.5, pal_surf_low());
    p.circle_filled(knob, r, pal_primary());
    (old - *value).abs() > 1e-6
}

fn m3_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    fmt: ValFmt,
    suffix: &str,
) -> bool {
    let width = ui.available_width().max(100.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 48.0), egui::Sense::click_and_drag());
    let old = *value;
    let x0 = rect.left() + 9.0;
    let x1 = rect.right() - 9.0;
    let cy = rect.bottom() - 14.0;
    let active = resp.is_pointer_button_down_on() || resp.clicked() || resp.dragged();
    if active {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
            *value = min + t * (max - min);
        }
    }
    let v = value.clamp(min.min(max), max.max(min));
    let t = ((v - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
    let p = ui.painter();
    p.text(
        egui::pos2(rect.left() + 4.0, rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(12.0),
        pal_on_surf(),
    );
    p.text(
        egui::pos2(rect.right() - 4.0, rect.top() + 4.0),
        egui::Align2::RIGHT_TOP,
        format_value(v, fmt, suffix),
        egui::FontId::proportional(11.0),
        pal_on_surf_var(),
    );
    p.rect_filled(
        egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2((x1 - x0).max(4.0), 4.0)),
        egui::CornerRadius::same(2),
        pal_surf_max(),
    );
    let fill_w = (x1 - x0) * t;
    if fill_w > 0.5 {
        p.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2(fill_w, 4.0)),
            egui::CornerRadius::same(2),
            pal_primary(),
        );
    }
    let knob = egui::pos2(x0 + (x1 - x0) * t, cy);
    let r = if active { 8.5 } else if resp.hovered() { 8.0 } else { 7.0 };
    p.circle_filled(knob, r + 1.5, pal_surf_low());
    p.circle_filled(knob, r, pal_primary());
    (old - *value).abs() > 1e-6
}

fn stepper_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut u32,
    min: u32,
    max: u32,
    step: u32,
    unit: &str,
) -> bool {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::hover());
    let minus_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 124.0, rect.top()),
        egui::vec2(28.0, 26.0),
    );
    let plus_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 28.0, rect.top()),
        egui::vec2(28.0, 26.0),
    );
    let value_rect = egui::Rect::from_min_max(
        egui::pos2(minus_rect.right() + 2.0, rect.top()),
        egui::pos2(plus_rect.left() - 2.0, rect.top() + 26.0),
    );
    let slider_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 4.0, rect.top() + 32.0),
        egui::pos2(rect.right() - 4.0, rect.bottom()),
    );
    let minus_id = ui.id().with(("stepper_minus", label));
    let plus_id = ui.id().with(("stepper_plus", label));
    let slider_id = ui.id().with(("stepper_track", label));
    let minus_resp = ui.interact(minus_rect, minus_id, egui::Sense::click());
    let plus_resp = ui.interact(plus_rect, plus_id, egui::Sense::click());
    let slider_resp = ui.interact(slider_rect, slider_id, egui::Sense::click_and_drag());
    let old = *value;
    let p = ui.painter();
    p.text(
        egui::pos2(rect.left() + 2.0, rect.top() + 13.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        pal_on_surf(),
    );
    for (r, resp, icon) in [
        (minus_rect, &minus_resp, Icon::Minus),
        (plus_rect, &plus_resp, Icon::Plus),
    ] {
        let bg = if resp.is_pointer_button_down_on() {
            pal_surf_max()
        } else if resp.hovered() {
            pal_surf_high()
        } else {
            pal_surf_cont()
        };
        p.rect_filled(r, egui::CornerRadius::same(9), bg);
        draw_icon(p, icon, r.center(), 12.0, pal_on_surf());
    }
    p.text(
        value_rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{} {}", *value, unit),
        egui::FontId::proportional(12.0),
        pal_on_surf(),
    );
    let cy = slider_rect.center().y;
    let x0 = slider_rect.left() + 6.0;
    let x1 = slider_rect.right() - 6.0;
    if minus_resp.clicked() {
        *value = value.saturating_sub(step).max(min);
    }
    if plus_resp.clicked() {
        *value = value.saturating_add(step).min(max);
    }
    let active = slider_resp.is_pointer_button_down_on() || slider_resp.clicked() || slider_resp.dragged();
    if active {
        if let Some(pos) = slider_resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
            *value = (min as f32 + t * (max - min) as f32).round() as u32;
        }
    }
    *value = (*value).clamp(min, max);
    let t = ((*value - min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0);
    p.rect_filled(
        egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2((x1 - x0).max(4.0), 4.0)),
        egui::CornerRadius::same(2),
        pal_surf_max(),
    );
    let fill_w = (x1 - x0) * t;
    if fill_w > 0.5 {
        p.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x0, cy - 2.0), egui::vec2(fill_w, 4.0)),
            egui::CornerRadius::same(2),
            pal_primary(),
        );
    }
    let knob = egui::pos2(x0 + (x1 - x0) * t, cy);
    p.circle_filled(knob, 9.0, pal_surf_low());
    p.circle_filled(knob, if active { 8.0 } else { 7.0 }, pal_primary());
    *value != old
}

fn paint_checker(p: &egui::Painter, rect: egui::Rect, cell: f32) {
    let dark = egui::Color32::from_rgb(112, 122, 130);
    let light = egui::Color32::from_rgb(168, 178, 186);
    p.rect_filled(rect, egui::CornerRadius::same(4), dark);
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 0 {
                let x0 = rect.left() + col as f32 * cell;
                let y0 = rect.top() + row as f32 * cell;
                let r = egui::Rect::from_min_max(
                    egui::pos2(x0, y0),
                    egui::pos2((x0 + cell).min(rect.right()), (y0 + cell).min(rect.bottom())),
                );
                p.rect_filled(r, 0.0, light);
            }
        }
    }
}

fn paint_swatch(
    p: &egui::Painter,
    rect: egui::Rect,
    color: Color,
    border: egui::Color32,
    radius: u8,
) {
    let cr = egui::CornerRadius::same(radius);
    p.rect_filled(rect, cr, egui::Color32::from_rgb(120, 128, 136));
    paint_checker(p, rect.shrink(1.0), (rect.height() * 0.25).clamp(4.0, 10.0));
    if color.a > 0 {
        p.rect_filled(rect.shrink(1.0), egui::CornerRadius::same(radius.saturating_sub(1)), to_color32(color));
    }
    p.rect_stroke(rect, cr, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
}

fn swatch_button(
    ui: &mut egui::Ui,
    color: Color,
    size: egui::Vec2,
    selected: bool,
    border: egui::Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let b = if selected { pal_primary() } else { border };
    if selected {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            egui::CornerRadius::same(7),
            egui::Stroke::new(1.5_f32, pal_primary()),
            egui::StrokeKind::Inside,
        );
    }
    paint_swatch(ui.painter(), rect, color, b, 5);
    resp
}

fn bg_swatch(ui: &mut egui::Ui, bg: CanvasBg, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(56.0, 58.0), egui::Sense::click());
    let p = ui.painter();
    let preview = egui::Rect::from_min_size(egui::pos2(rect.left() + 6.0, rect.top() + 2.0), egui::vec2(44.0, 30.0));
    if let Some(color) = bg.fill() {
        p.rect_filled(preview, egui::CornerRadius::same(8), to_color32(color));
    } else {
        paint_checker(p, preview, 7.0);
    }
    p.rect_stroke(
        preview,
        egui::CornerRadius::same(8),
        egui::Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, if selected { pal_primary() } else { pal_outline() }),
        egui::StrokeKind::Inside,
    );
    p.text(
        egui::pos2(rect.center().x, rect.bottom() - 10.0),
        egui::Align2::CENTER_CENTER,
        bg.label(),
        egui::FontId::proportional(9.5),
        if selected { pal_on_surf() } else { pal_on_surf_var() },
    );
    if selected {
        p.rect_filled(
            egui::Rect::from_min_size(egui::pos2(rect.left() + 18.0, rect.bottom() - 2.0), egui::vec2(20.0, 2.0)),
            egui::CornerRadius::same(1),
            pal_primary(),
        );
    }
    resp
}

fn list_action(ui: &mut egui::Ui, title: &str, subtitle: &str, enabled: bool) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 52.0), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    let bg = if pressed {
        pal_surf_high()
    } else if hovered {
        pal_surf_cont()
    } else {
        pal_surface()
    };
    p.rect_filled(rect, egui::CornerRadius::same(12), bg);
    p.rect_stroke(rect, egui::CornerRadius::same(12), egui::Stroke::new(1.0_f32, pal_outline_var()), egui::StrokeKind::Inside);
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.0),
        if enabled { pal_on_surf() } else { pal_outline() },
    );
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        subtitle,
        egui::FontId::proportional(10.5),
        if enabled { pal_on_surf_var() } else { pal_outline_var() },
    );
    draw_icon(
        p,
        Icon::ChevronRight,
        egui::pos2(rect.right() - 18.0, rect.center().y),
        14.0,
        if enabled { pal_on_surf_var() } else { pal_outline_var() },
    );
    resp
}

fn set_visuals(ctx: &egui::Context, theme: ThemeMode) {
    let mut visuals = if theme == ThemeMode::Light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    let bg = match theme {
        ThemeMode::Oled => egui::Color32::BLACK,
        ThemeMode::Dark => pal_bg(),
        ThemeMode::Light => egui::Color32::from_rgb(242, 246, 248),
    };
    let surf = match theme {
        ThemeMode::Oled => egui::Color32::from_rgb(10, 12, 14),
        ThemeMode::Dark => pal_surface(),
        ThemeMode::Light => egui::Color32::from_rgb(252, 254, 255),
    };
    visuals.override_text_color = Some(pal_on_surf());
    visuals.panel_fill = bg;
    visuals.window_fill = surf;
    visuals.faint_bg_color = pal_surf_cont();
    visuals.extreme_bg_color = pal_surf_low();
    visuals.selection.bg_fill = pal_primary_cont();
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal_primary());
    visuals.widgets.noninteractive.bg_fill = surf;
    visuals.widgets.noninteractive.weak_bg_fill = surf;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal_on_surf());
    visuals.widgets.inactive.bg_fill = pal_surf_high();
    visuals.widgets.inactive.weak_bg_fill = pal_surf_cont();
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal_on_surf());
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = pal_surf_max();
    visuals.widgets.hovered.weak_bg_fill = pal_surf_high();
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, pal_on_surf());
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.active.bg_fill = pal_primary_cont();
    visuals.widgets.active.weak_bg_fill = pal_primary_cont();
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal_on_primary_cont());
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
    visuals.window_corner_radius = egui::CornerRadius::same(18);
    visuals.menu_corner_radius = egui::CornerRadius::same(12);
    ctx.set_visuals(visuals);
}

pub fn show_ui(ctx: &egui::Context, app: &mut App) {
    set_palette_theme(app.settings_theme);
    set_visuals(ctx, app.settings_theme);
    if app.screen == Screen::Home {
        home_screen(ctx, app);
        dialog_layer(ctx, app);
        toast(ctx, app);
        return;
    }
    if !app.fullscreen {
        top_panel(ctx, app);
        bottom_panel(ctx, app);
    }
    central_overlay(ctx, app);
    if app.show_reference && app.dialog == Dialog::None {
        reference_window(ctx, app);
    }
    dialog_layer(ctx, app);
    toast(ctx, app);
}

#[derive(Clone)]
enum HomeAction {
    Open(String),
    NewCanvas(u32, u32),
    Manage,
    Import,
}

fn home_screen(ctx: &egui::Context, app: &mut App) {
    home_top_bar(ctx, app);
    home_nav_bar(ctx, app);
    let frame = egui::Frame::NONE
        .fill(pal_bg())
        .inner_margin(egui::Margin::same(0));
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("home_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 8,
                        bottom: 112,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        home_content(ui, app);
                    });
            });
    });
    home_fab(ctx, app);
}

fn home_top_bar(ctx: &egui::Context, app: &mut App) {
    let frame = egui::Frame::NONE
        .fill(pal_bg())
        .inner_margin(egui::Margin::symmetric(16, 0));
    egui::TopBottomPanel::top("home_top")
        .exact_height(80.0)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (logo_rect, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(logo_rect, egui::CornerRadius::same(15), pal_primary_cont());
                draw_icon(p, Icon::Brush, logo_rect.center(), 22.0, pal_on_primary_cont());
                let text_w = (ui.available_width() - 106.0).max(70.0);
                let (title_rect, _) =
                    ui.allocate_exact_size(egui::vec2(text_w, 48.0), egui::Sense::hover());
                let p = ui.painter();
                p.text(
                    egui::pos2(title_rect.left() + 2.0, title_rect.center().y - 9.0),
                    egui::Align2::LEFT_CENTER,
                    "My Gallery",
                    egui::FontId::proportional(23.0),
                    pal_on_surf(),
                );
                let n = app.gallery.len();
                let sub = if n == 0 {
                    "Your creative studio".to_string()
                } else {
                    format!(
                        "{} artwork{}  /  DoodleX Studio",
                        n,
                        if n == 1 { "" } else { "s" }
                    )
                };
                p.text(
                    egui::pos2(title_rect.left() + 2.0, title_rect.center().y + 12.0),
                    egui::Align2::LEFT_CENTER,
                    sub,
                    egui::FontId::proportional(10.5),
                    pal_on_surf_var(),
                );
                if icon_button(ui, Icon::Import, 40.0, false, true, None, "Import image").clicked() {
                    app.open_dialog(Dialog::Import);
                }
                if icon_button(ui, Icon::Settings, 40.0, false, true, None, "Settings").clicked() {
                    app.open_dialog(Dialog::Settings);
                }
            });
        });
}

fn home_content(ui: &mut egui::Ui, app: &mut App) {
    let mut action: Option<HomeAction> = None;
    let count = app.gallery.len();
    if count == 0 {
        home_empty_hero(ui, app, &mut action);
        ui.add_space(22.0);
    }
    home_section_title(ui, "Quick create", Some("Tap a format to start a canvas"));
    home_quick_presets(ui, app, &mut action);
    if count > 0 {
        ui.add_space(24.0);
        home_section_title(
            ui,
            "Recent artworks",
            Some("Pick up where you left off"),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if chip(ui, "Recent", true, true).clicked() {}
            if m3_small_button(ui, "Manage", BtnKind::Text, true).clicked() {
                action = Some(HomeAction::Manage);
            }
        });
        ui.add_space(6.0);
        let ctx = ui.ctx().clone();
        let total = count.min(8);
        let full = ui.available_width().max(200.0);
        let gap = 12.0;
        let cw = ((full - gap) * 0.5).max(120.0);
        let mut idx = 0usize;
        while idx < total {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for col in 0..2 {
                    if idx + col < total {
                        home_project_card(ui, app, &ctx, idx + col, cw, &mut action);
                    }
                }
            });
            idx += 2;
            if idx < total {
                ui.add_space(gap);
            }
        }
        if count > total {
            ui.add_space(8.0);
            if m3_button_sized(
                ui,
                &format!("View all {} artworks", count),
                BtnKind::Outlined,
                true,
                egui::vec2(ui.available_width(), 42.0),
                13.0,
            )
            .clicked()
            {
                action = Some(HomeAction::Manage);
            }
        }
    } else {
        ui.add_space(20.0);
        if m3_button_sized(
            ui,
            "Browse project manager",
            BtnKind::Outlined,
            true,
            egui::vec2(ui.available_width(), 42.0),
            13.0,
        )
        .clicked()
        {
            action = Some(HomeAction::Manage);
        }
    }
    match action {
        Some(HomeAction::Open(id)) => app.open_project(id),
        Some(HomeAction::NewCanvas(w, h)) => {
            app.new_w = w;
            app.new_h = h;
            app.open_dialog(Dialog::NewCanvas);
        }
        Some(HomeAction::Manage) => app.open_dialog(Dialog::Gallery),
        Some(HomeAction::Import) => app.open_dialog(Dialog::Import),
        None => {}
    }
}

fn home_section_title(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .size(17.5)
            .strong()
            .color(pal_on_surf()),
    );
    if let Some(sub) = subtitle {
        ui.label(
            egui::RichText::new(sub)
                .size(11.0)
                .color(pal_on_surf_var()),
        );
    }
}

fn home_empty_hero(ui: &mut egui::Ui, _app: &mut App, action: &mut Option<HomeAction>) {
    egui::Frame::NONE
        .fill(pal_primary_cont())
        .corner_radius(egui::CornerRadius::same(28))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (art_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.0), egui::Sense::hover());
            let p = ui.painter();
            let c = egui::pos2(art_rect.right() - 42.0, art_rect.center().y);
            p.circle_filled(c, 33.0, mix(pal_primary_cont(), pal_primary(), 0.38));
            draw_icon(p, Icon::Brush, c, 32.0, pal_on_primary_cont());
            p.circle_filled(egui::pos2(art_rect.left() + 18.0, art_rect.top() + 10.0), 6.0, pal_primary());
            p.circle_stroke(
                egui::pos2(art_rect.left() + 44.0, art_rect.bottom() - 8.0),
                4.5,
                egui::Stroke::new(1.6_f32, pal_primary()),
            );
            p.line_segment(
                [
                    egui::pos2(art_rect.left() + 78.0, art_rect.top() + 22.0),
                    egui::pos2(art_rect.left() + 124.0, art_rect.top() + 22.0),
                ],
                egui::Stroke::new(2.0_f32, mix(pal_primary_cont(), pal_primary(), 0.55)),
            );
            p.line_segment(
                [
                    egui::pos2(art_rect.left() + 78.0, art_rect.top() + 34.0),
                    egui::pos2(art_rect.left() + 108.0, art_rect.top() + 34.0),
                ],
                egui::Stroke::new(2.0_f32, mix(pal_primary_cont(), pal_primary(), 0.35)),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Start your next masterpiece")
                    .size(22.0)
                    .strong()
                    .color(pal_on_primary_cont()),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Sketch, paint, add vectors and export from one calm studio.")
                    .size(12.0)
                    .color(pal_on_primary_cont()),
            );
            ui.add_space(14.0);
            if m3_button_sized(
                ui,
                "Create new canvas",
                BtnKind::Filled,
                true,
                egui::vec2(ui.available_width(), 42.0),
                13.5,
            )
            .clicked()
            {
                *action = Some(HomeAction::NewCanvas(1080, 1920));
            }
            ui.add_space(6.0);
            if m3_button_sized(
                ui,
                "Import an image",
                BtnKind::Outlined,
                true,
                egui::vec2(ui.available_width(), 40.0),
                12.5,
            )
            .clicked()
            {
                *action = Some(HomeAction::Import);
            }
        });
}

fn home_quick_presets(ui: &mut egui::Ui, _app: &mut App, action: &mut Option<HomeAction>) {
    let full = ui.available_width().max(180.0);
    let gap = 10.0;
    let cw = ((full - gap * 2.0) / 3.0).max(76.0);
    let presets: [(u32, u32, &str, &str); 3] = [
        (1080, 1920, "Portrait", "9:16"),
        (2048, 2048, "Square", "1:1"),
        (1920, 1080, "Landscape", "16:9"),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (w, h, label, ratio) in presets {
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(cw, 112.0), egui::Sense::click());
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            let p = ui.painter();
            let bg = if pressed {
                pal_surf_high()
            } else if hovered {
                mix(pal_surface(), pal_primary(), 0.08)
            } else {
                pal_surface()
            };
            p.rect_filled(rect, egui::CornerRadius::same(20), bg);
            p.rect_stroke(
                rect,
                egui::CornerRadius::same(20),
                egui::Stroke::new(
                    1.0_f32,
                    if hovered { pal_primary() } else { pal_outline_var() },
                ),
                egui::StrokeKind::Inside,
            );
            let aspect = w as f32 / h as f32;
            let max_w = 30.0_f32;
            let max_h = 36.0_f32;
            let (pw, ph) = if aspect > max_w / max_h {
                (max_w, max_w / aspect)
            } else {
                (max_h * aspect, max_h)
            };
            let page = egui::Rect::from_center_size(
                egui::pos2(rect.center().x, rect.top() + 37.0),
                egui::vec2(pw.max(16.0), ph.max(18.0)),
            );
            p.rect_filled(
                page,
                egui::CornerRadius::same(5),
                if hovered { pal_primary_cont() } else { pal_surf_cont() },
            );
            p.rect_stroke(
                page,
                egui::CornerRadius::same(5),
                egui::Stroke::new(
                    1.4_f32,
                    if hovered { pal_primary() } else { pal_outline() },
                ),
                egui::StrokeKind::Inside,
            );
            p.text(
                egui::pos2(rect.center().x, rect.bottom() - 31.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(12.5),
                pal_on_surf(),
            );
            p.text(
                egui::pos2(rect.center().x, rect.bottom() - 15.0),
                egui::Align2::CENTER_CENTER,
                ratio,
                egui::FontId::proportional(9.5),
                pal_on_surf_var(),
            );
            if resp.clicked() {
                *action = Some(HomeAction::NewCanvas(w, h));
            }
        }
    });
}

fn cover_uv(rect_w: f32, rect_h: f32, img_w: f32, img_h: f32) -> egui::Rect {
    if rect_w <= 0.0 || rect_h <= 0.0 || img_w <= 0.0 || img_h <= 0.0 {
        return uv_rect();
    }
    let container_aspect = rect_w / rect_h;
    let image_aspect = img_w / img_h;
    if image_aspect > container_aspect {
        let crop = container_aspect / image_aspect;
        let margin = (1.0 - crop) * 0.5;
        egui::Rect::from_min_max(egui::pos2(margin, 0.0), egui::pos2(1.0 - margin, 1.0))
    } else {
        let crop = image_aspect / container_aspect;
        let margin = (1.0 - crop) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, margin), egui::pos2(1.0, 1.0 - margin))
    }
}

fn home_project_card(
    ui: &mut egui::Ui,
    app: &mut App,
    ctx: &egui::Context,
    idx: usize,
    w: f32,
    action: &mut Option<HomeAction>,
) {
    app.ensure_gallery_thumb(ctx, idx);
    let Some(entry) = app.gallery.get(idx) else {
        return;
    };
    let id = entry.info.id.clone();
    let name = truncate(entry.info.display_name(), if w < 170.0 { 16 } else { 22 });
    let meta = format!(
        "{} x {}  /  {} layer{}",
        entry.info.meta.width,
        entry.info.meta.height,
        entry.info.meta.layers.len(),
        if entry.info.meta.layers.len() == 1 { "" } else { "s" }
    );
    let thumb_id = entry.thumb.as_ref().map(|t| t.id());
    let thumb_dims = entry
        .info
        .thumbnail
        .as_ref()
        .map(|t| (t.width as f32, t.height as f32));
    let current = !app.project_id.is_empty() && app.project_id == id;
    let thumb_h = (w * 0.86).clamp(96.0, 220.0);
    let h = thumb_h + 54.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let p = ui.painter();
    let card_fill = if pressed {
        pal_surf_cont()
    } else if hovered {
        mix(pal_surface(), pal_primary(), 0.08)
    } else {
        pal_surface()
    };
    p.rect_filled(rect, egui::CornerRadius::same(22), card_fill);
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(22),
        egui::Stroke::new(
            if current { 1.6_f32 } else { 1.0_f32 },
            if current {
                pal_primary()
            } else if hovered {
                pal_outline()
            } else {
                pal_outline_var()
            },
        ),
        egui::StrokeKind::Inside,
    );
    let thumb_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
        egui::vec2(rect.width() - 16.0, thumb_h),
    );
    p.rect_filled(thumb_rect, egui::CornerRadius::same(16), pal_surf_cont());
    paint_checker(p, thumb_rect, 6.0);
    if let (Some(tid), Some((tw, th))) = (thumb_id, thumb_dims) {
        p.image(
            tid,
            thumb_rect,
            cover_uv(thumb_rect.width(), thumb_rect.height(), tw, th),
            egui::Color32::WHITE,
        );
    }
    p.rect_stroke(
        thumb_rect,
        egui::CornerRadius::same(16),
        egui::Stroke::new(1.0_f32, pal_outline_var()),
        egui::StrokeKind::Inside,
    );
    p.text(
        egui::pos2(rect.left() + 12.0, thumb_rect.bottom() + 15.0),
        egui::Align2::LEFT_CENTER,
        &name,
        egui::FontId::proportional(13.0),
        if current { pal_primary() } else { pal_on_surf() },
    );
    p.text(
        egui::pos2(rect.left() + 12.0, thumb_rect.bottom() + 32.0),
        egui::Align2::LEFT_CENTER,
        &meta,
        egui::FontId::proportional(9.5),
        pal_on_surf_var(),
    );
    if resp.clicked() {
        *action = Some(HomeAction::Open(id));
    }
}

fn home_nav_bar(ctx: &egui::Context, app: &mut App) {
    let frame = egui::Frame::NONE
        .fill(pal_surface())
        .inner_margin(egui::Margin::symmetric(8, 0));
    let mut pending: Option<usize> = None;
    egui::TopBottomPanel::bottom("home_nav")
        .exact_height(76.0)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), rect.top() + 0.5),
                    egui::pos2(rect.right(), rect.top() + 0.5),
                ],
                egui::Stroke::new(1.0_f32, pal_outline_var()),
            );
            let items: [(Icon, &str, bool); 3] = [
                (Icon::Home, "Gallery", true),
                (Icon::Import, "Import", false),
                (Icon::Settings, "Settings", false),
            ];
            let w = rect.width() / 3.0;
            for (i, (icon, label, active)) in items.iter().enumerate() {
                let r = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + i as f32 * w, rect.top()),
                    egui::vec2(w, rect.height()),
                );
                let resp = ui.interact(r, ui.id().with(("home_nav", i)), egui::Sense::click());
                let hovered = resp.hovered();
                let p = ui.painter();
                let indicator = egui::Rect::from_center_size(
                    egui::pos2(r.center().x, r.top() + 27.0),
                    egui::vec2(62.0, 32.0),
                );
                if *active {
                    p.rect_filled(indicator, egui::CornerRadius::same(16), pal_primary_cont());
                } else if hovered {
                    p.rect_filled(indicator, egui::CornerRadius::same(16), pal_surf_cont());
                }
                draw_icon(
                    p,
                    *icon,
                    indicator.center(),
                    20.0,
                    if *active {
                        pal_on_primary_cont()
                    } else {
                        pal_on_surf_var()
                    },
                );
                p.text(
                    egui::pos2(r.center().x, r.bottom() - 17.0),
                    egui::Align2::CENTER_CENTER,
                    *label,
                    egui::FontId::proportional(11.0),
                    if *active { pal_on_surf() } else { pal_on_surf_var() },
                );
                if resp.clicked() {
                    pending = Some(i);
                }
            }
        });
    match pending {
        Some(1) => app.open_dialog(Dialog::Import),
        Some(2) => app.open_dialog(Dialog::Settings),
        _ => {}
    }
}

fn home_fab(ctx: &egui::Context, app: &mut App) {
    let mut clicked = false;
    egui::Area::new(egui::Id::new("home_fab"))
        .order(egui::Order::Middle)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -92.0))
        .show(ctx, |ui| {
            let label = "New canvas";
            let galley = ui.painter().layout_no_wrap(
                label.to_owned(),
                egui::FontId::proportional(14.0),
                pal_on_primary(),
            );
            let w = (galley.size().x + 58.0).max(150.0);
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(w, 56.0), egui::Sense::click());
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            let p = ui.painter();
            let bg = if pressed {
                mix(pal_primary(), pal_surf_low(), 0.18)
            } else if hovered {
                mix(pal_primary(), egui::Color32::WHITE, 0.14)
            } else {
                pal_primary()
            };
            p.rect_filled(rect, egui::CornerRadius::same(18), bg);
            draw_icon(
                p,
                Icon::Plus,
                egui::pos2(rect.left() + 26.0, rect.center().y),
                17.0,
                pal_on_primary(),
            );
            p.galley_with_override_text_color(
                egui::pos2(
                    rect.left() + 44.0,
                    rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                pal_on_primary(),
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    if clicked {
        app.open_dialog(Dialog::NewCanvas);
    }
}

fn theme_surface(theme: ThemeMode) -> egui::Color32 {
    match theme {
        ThemeMode::Oled => egui::Color32::from_rgb(8, 10, 12),
        ThemeMode::Dark => pal_surface(),
        ThemeMode::Light => egui::Color32::from_rgb(252, 254, 255),
    }
}

fn top_panel(ctx: &egui::Context, app: &mut App) {
    let frame = egui::Frame::NONE
        .fill(theme_surface(app.settings_theme))
        .inner_margin(egui::Margin::symmetric(10, 0));
    egui::TopBottomPanel::top("studio_top")
        .exact_height(TOP_H)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            ui.painter().line_segment(
                [
                    egui::pos2(ui.max_rect().left(), ui.max_rect().bottom() - 0.5),
                    egui::pos2(ui.max_rect().right(), ui.max_rect().bottom() - 0.5),
                ],
                egui::Stroke::new(1.0_f32, pal_outline_var()),
            );
            ui.spacing_mut().item_spacing = egui::vec2(3.0, 0.0);
            ui.horizontal_centered(|ui| {
                let btn = 34.0;
                if icon_button(ui, Icon::Home, btn, false, true, None, "Back to My Gallery").clicked() {
                    app.go_home();
                    return;
                }
                if icon_button(ui, Icon::Undo, btn, false, app.history.can_undo(), None, "Undo").clicked() {
                    app.undo();
                }
                if icon_button(ui, Icon::Redo, btn, false, app.history.can_redo(), None, "Redo").clicked() {
                    app.redo();
                }
                let title_w = (ui.available_width() - 4.0 * btn - 4.0 * 3.0 - 2.0).max(40.0);
                let (title_rect, title_resp) =
                    ui.allocate_exact_size(egui::vec2(title_w, 42.0), egui::Sense::click());
                let p = ui.painter();
                if title_resp.hovered() {
                    p.rect_filled(title_rect, egui::CornerRadius::same(10), pal_surf_cont());
                }
                let tx = title_rect.left() + 6.0;
                let project_name = app
                    .gallery
                    .iter()
                    .find(|g| g.info.id == app.project_id)
                    .map(|g| g.info.display_name().to_string())
                    .unwrap_or_else(|| "Untitled canvas".to_string());
                p.text(
                    egui::pos2(tx, title_rect.center().y - 7.0),
                    egui::Align2::LEFT_CENTER,
                    truncate(&project_name, if title_w < 110.0 { 10 } else { 18 }),
                    egui::FontId::proportional(14.0),
                    pal_on_surf(),
                );
                let sub = format!(
                    "{} x {}  /  {}",
                    app.canvas.width,
                    app.canvas.height,
                    if app.dirty { "Edited" } else { "Saved" }
                );
                p.text(
                    egui::pos2(tx, title_rect.center().y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    sub,
                    egui::FontId::proportional(9.5),
                    if app.dirty { pal_preview() } else { pal_on_surf_var() },
                );
                if title_resp.clicked() {
                    app.open_dialog(Dialog::Menu);
                }
                if icon_button(
                    ui,
                    Icon::Ruler,
                    btn,
                    app.dialog == Dialog::Ruler || app.ruler.is_active(),
                    true,
                    None,
                    "Drawing rulers",
                )
                .clicked()
                {
                    app.open_dialog(Dialog::Ruler);
                }
                if icon_button(
                    ui,
                    Icon::Fullscreen,
                    btn,
                    app.fullscreen,
                    true,
                    None,
                    "Fullscreen canvas",
                )
                .clicked()
                {
                    app.toggle_fullscreen();
                }
                let layer_count = app.canvas.layers.len().to_string();
                if icon_button(
                    ui,
                    Icon::Layers,
                    btn,
                    app.dialog == Dialog::Layers,
                    true,
                    Some(layer_count),
                    "Layers",
                )
                .clicked()
                {
                    app.open_dialog(Dialog::Layers);
                }
                if icon_button(
                    ui,
                    Icon::More,
                    btn,
                    matches!(app.dialog, Dialog::Menu | Dialog::Filters | Dialog::CanvasSetup),
                    true,
                    None,
                    "Menu and tools",
                )
                .clicked()
                {
                    app.open_dialog(Dialog::Menu);
                }
            });
        });
}

fn bottom_panel(ctx: &egui::Context, app: &mut App) {
    let fill = if app.settings_theme == ThemeMode::Oled {
        egui::Color32::from_rgb(6, 8, 10)
    } else {
        pal_surf_low()
    };
    let frame = egui::Frame::NONE.fill(fill).inner_margin(egui::Margin::same(0));
    egui::TopBottomPanel::bottom("studio_bottom")
        .exact_height(app.bottom_h())
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [egui::pos2(rect.left(), rect.top() + 0.5), egui::pos2(rect.right(), rect.top() + 0.5)],
                egui::Stroke::new(1.0_f32, pal_outline_var()),
            );
            let x0 = rect.left() + 8.0;
            let x1 = rect.right() - 8.0;
            let w = (x1 - x0).max(100.0);
            let row1 = egui::Rect::from_min_size(egui::pos2(x0, rect.top() + 8.0), egui::vec2(w, 50.0));
            let row2 = egui::Rect::from_min_size(egui::pos2(x0, rect.top() + 62.0), egui::vec2(w, 36.0));
            let row3 = egui::Rect::from_min_size(egui::pos2(x0, rect.top() + 104.0), egui::vec2(w, 46.0));
            group_row(ui, app, row1);
            context_row(ui, app, row2);
            control_row(ui, app, row3);
        });
}

fn group_row(ui: &mut egui::Ui, app: &mut App, rect: egui::Rect) {
    let gap = 2.0;
    let tile_w = ((rect.width() - gap * 9.0) / 10.0).max(24.0);
    let current = app.tool.group();
    for (i, group) in ToolGroup::ALL.iter().enumerate() {
        let tile = egui::Rect::from_min_size(
            egui::pos2(rect.left() + i as f32 * (tile_w + gap), rect.top()),
            egui::vec2(tile_w, rect.height()),
        );
        let selected = *group == current;
        let resp = ui.interact(tile, ui.id().with(("tool_group", i)), egui::Sense::click());
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let p = ui.painter();
        let bg = if selected {
            pal_primary_cont()
        } else if pressed {
            pal_surf_high()
        } else if hovered {
            pal_surf_cont()
        } else {
            egui::Color32::TRANSPARENT
        };
        if bg != egui::Color32::TRANSPARENT {
            p.rect_filled(tile, egui::CornerRadius::same(12), bg);
        }
        let fg = if selected {
            pal_on_primary_cont()
        } else if hovered {
            pal_on_surf()
        } else {
            pal_on_surf_var()
        };
        draw_icon(p, icon_for_group(*group), egui::pos2(tile.center().x, tile.top() + 17.0), 19.0, fg);
        p.text(
            egui::pos2(tile.center().x, tile.bottom() - 11.0),
            egui::Align2::CENTER_CENTER,
            short_group_label(*group),
            egui::FontId::proportional(9.0),
            fg,
        );
        if resp.clicked() {
            app.select_group(*group);
        }
    }
}

fn context_hint(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(11.0).color(pal_on_surf_var()));
}

fn context_row(ui: &mut egui::Ui, app: &mut App, rect: egui::Rect) {
    let inner = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.top() + 4.0), egui::vec2(rect.width(), 28.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("dock_context")
            .max_height(28.0)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .drag_to_scroll(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    match app.tool.group() {
                        ToolGroup::Brush => {
                            for kind in BrushKind::PAINT {
                                let selected = app.tool == Tool::from_brush(kind);
                                if chip(ui, kind.label(), selected, true).clicked() {
                                    app.select_brush_kind(kind);
                                }
                            }
                        }
                        ToolGroup::Eraser | ToolGroup::Smudge | ToolGroup::Blur => {
                            if chip(ui, "Pressure", app.brush_params.pressure, true).clicked() {
                                app.brush_params.pressure = !app.brush_params.pressure;
                                app.rebuild_stroke_runtime();
                            }
                            if chip(ui, "Reset", false, true).clicked() {
                                app.brush_params = BrushParams::for_kind(app.brush);
                                app.brush_cache.insert(app.brush, app.brush_params);
                                app.rebuild_stroke_runtime();
                            }
                            context_hint(ui, app.brush.tagline());
                        }
                        ToolGroup::Bucket => {
                            if chip(ui, "Contiguous", app.fill_opts.contiguous, true).clicked() {
                                app.fill_opts.contiguous = !app.fill_opts.contiguous;
                            }
                            if chip(ui, "Sample All", app.fill_opts.sample_all_layers, true).clicked() {
                                app.fill_opts.sample_all_layers = !app.fill_opts.sample_all_layers;
                            }
                            if chip(ui, "Lock Alpha", app.fill_opts.alpha_lock, true).clicked() {
                                app.fill_opts.alpha_lock = !app.fill_opts.alpha_lock;
                            }
                        }
                        ToolGroup::Gradient => {
                            if chip(ui, "Linear", !app.gradient_radial, true).clicked() {
                                app.gradient_radial = false;
                            }
                            if chip(ui, "Radial", app.gradient_radial, true).clicked() {
                                app.gradient_radial = true;
                            }
                            if chip(ui, "Swap A / B", false, true).clicked() {
                                app.swap_colors();
                            }
                            context_hint(ui, "Drag A to B on canvas");
                        }
                        ToolGroup::Picker => {
                            if chip(ui, "Sample All", app.pick_sample_all, true).clicked() {
                                app.pick_sample_all = !app.pick_sample_all;
                            }
                            let hex = app.primary.to_hex();
                            let _ = chip(ui, &format!("Picked {}", hex), false, false);
                        }
                        ToolGroup::Move => {
                            if chip(ui, "Transform...", false, true).clicked() {
                                app.open_dialog(Dialog::Transform);
                            }
                            if app.canvas.selection.is_some() && chip(ui, "Deselect", false, true).clicked() {
                                app.clear_selection();
                            }
                            context_hint(ui, "Drag to move or open Transform");
                        }
                        ToolGroup::Select => {
                            for tool in [Tool::SelectRect, Tool::SelectLasso, Tool::MagicWand] {
                                if chip(ui, tool.label(), app.tool == tool, true).clicked() {
                                    app.select_tool(tool);
                                }
                            }
                            if chip(ui, "All", false, true).clicked() {
                                app.select_all();
                            }
                            if chip(ui, "Invert", false, true).clicked() {
                                app.invert_selection();
                            }
                            if chip(ui, "Clear", false, true).clicked() {
                                app.clear_selection();
                            }
                            if chip(ui, "Clip & Fill", false, true).clicked() {
                                app.open_dialog(Dialog::Selection);
                            }
                        }
                        ToolGroup::Shape => {
                            for tool in [Tool::ShapeLine, Tool::ShapeRect, Tool::ShapeEllipse, Tool::Vector, Tool::Text] {
                                if chip(ui, tool.label(), app.tool == tool, true).clicked() {
                                    app.select_tool(tool);
                                    if tool == Tool::Text {
                                        app.open_dialog(Dialog::Text);
                                    }
                                }
                            }
                            if app.tool == Tool::Vector {
                                for kind in ShapeKind::ALL {
                                    if chip(ui, kind.label(), app.vector_kind == kind, true).clicked() {
                                        app.vector_kind = kind;
                                    }
                                }
                                if chip(ui, if app.shape_filled { "Filled" } else { "Outline" }, app.shape_filled, true).clicked() {
                                    app.shape_filled = !app.shape_filled;
                                }
                                if app.vector_selected.is_some() {
                                    if chip(ui, "Apply Style", false, true).clicked() {
                                        app.vector_restyle_selected();
                                    }
                                    if chip(ui, "Duplicate", false, true).clicked() {
                                        app.vector_duplicate_selected();
                                    }
                                    if chip(ui, "Delete", false, true).clicked() {
                                        app.vector_delete_selected();
                                    }
                                }
                                let active = app.canvas.active.min(app.canvas.layers.len().saturating_sub(1));
                                if app.canvas.layers[active].vectors.is_some()
                                    && chip(ui, "Rasterize Layer", false, true).clicked()
                                {
                                    app.vector_rasterize_active();
                                }
                                context_hint(ui, "Drag to create; tap or drag a vector element");
                            } else if app.tool != Tool::Text {
                                if chip(ui, if app.shape_filled { "Filled" } else { "Outline" }, app.shape_filled, true).clicked() {
                                    app.shape_filled = !app.shape_filled;
                                }
                                context_hint(ui, "Drag to draw");
                            } else {
                                if chip(ui, "Edit Text", app.dialog == Dialog::Text, true).clicked() {
                                    app.open_dialog(Dialog::Text);
                                }
                                context_hint(ui, "Tap canvas to place");
                            }
                        }
                    }
                });
            });
    });
}

fn draw_hint_lines(p: &egui::Painter, rect: egui::Rect, lines: &[&str], color: egui::Color32) {
    let n = lines.len() as f32;
    let step = 14.0;
    let start = rect.center().y - (n - 1.0) * step * 0.5;
    for (i, line) in lines.iter().enumerate() {
        p.text(
            egui::pos2(rect.left() + 6.0, start + i as f32 * step),
            egui::Align2::LEFT_CENTER,
            *line,
            egui::FontId::proportional(10.5),
            color,
        );
    }
}

fn draw_color_dot(
    p: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    color: Color,
    base: egui::Color32,
    stroke: egui::Stroke,
) {
    p.circle_filled(center, radius, base);
    p.circle_filled(center, (radius - 1.2).max(1.0), to_color32(color));
    p.circle_stroke(center, radius, stroke);
}

fn dock_color_widget(ui: &mut egui::Ui, rect: egui::Rect, app: &mut App) {
    let id = ui.id().with("dock_colors");
    let resp = ui.interact(rect, id, egui::Sense::click());
    let prim_c = egui::pos2(rect.left() + 18.0, rect.center().y - 3.0);
    let sec_c = egui::pos2(rect.left() + 33.0, rect.center().y + 4.0);
    let p = ui.painter();
    draw_color_dot(p, sec_c, 11.5, app.secondary, pal_surf_high(), egui::Stroke::new(1.0_f32, pal_outline()));
    p.circle_filled(prim_c, 16.0, pal_surf_low());
    draw_color_dot(
        p,
        prim_c,
        13.5,
        app.primary,
        pal_surf_high(),
        egui::Stroke::new(1.2_f32, mix(pal_on_surf_var(), pal_surf_low(), 0.25)),
    );
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if pos.distance(prim_c) <= pos.distance(sec_c) + 0.5 {
                app.color_target_secondary = false;
            } else {
                app.color_target_secondary = true;
            }
            app.sync_color_from_target();
            app.open_dialog(Dialog::Color);
        }
    }
    if resp.hovered() {
        p.circle_stroke(prim_c, 17.0, egui::Stroke::new(1.0_f32, pal_outline()));
    }
}

fn control_row(ui: &mut egui::Ui, app: &mut App, rect: egui::Rect) {
    let color_rect = egui::Rect::from_min_size(rect.min, egui::vec2(50.0, rect.height()));
    dock_color_widget(ui, color_rect, app);
    let tune = app.tool.brush_kind().is_some();
    let tune_w = if tune { 38.0 } else { 0.0 };
    let area = egui::Rect::from_min_max(
        egui::pos2(color_rect.right() + 6.0, rect.top()),
        egui::pos2(rect.right() - if tune { tune_w + 6.0 } else { 0.0 }, rect.bottom()),
    );
    if app.tool.brush_kind().is_some() {
        let top = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 1.0), egui::vec2(area.width(), 20.0));
        let bottom = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 23.0), egui::vec2(area.width(), 20.0));
        let mut changed = false;
        let mut size = app.brush_params.size;
        if compact_slider(ui, top, "size", "Size", &mut size, 1.0, 200.0, ValFmt::Int, " px") {
            app.brush_params.size = size.clamp(1.0, 200.0);
            changed = true;
        }
        let mut opacity = app.brush_params.opacity;
        if compact_slider(ui, bottom, "opacity", "Opacity", &mut opacity, 0.0, 1.0, ValFmt::Percent, "") {
            app.brush_params.opacity = opacity.clamp(0.0, 1.0);
            changed = true;
        }
        if changed {
            app.brush_params = app.brush_params.clamped();
            app.rebuild_stroke_runtime();
        }
    } else if app.tool == Tool::Bucket {
        let top = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 1.0), egui::vec2(area.width(), 20.0));
        let bottom = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 23.0), egui::vec2(area.width(), 20.0));
        let mut tol = app.fill_opts.tolerance as f32;
        if compact_slider(ui, top, "tolerance", "Tol", &mut tol, 0.0, 255.0, ValFmt::Int, "") {
            app.fill_opts.tolerance = tol.round().clamp(0.0, 255.0) as u8;
        }
        let mut op = app.fill_opts.opacity;
        if compact_slider(ui, bottom, "fill_opacity", "Opacity", &mut op, 0.0, 1.0, ValFmt::Percent, "") {
            app.fill_opts.opacity = op.clamp(0.0, 1.0);
        }
    } else if app.tool == Tool::MagicWand {
        let top = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 1.0), egui::vec2(area.width(), 20.0));
        let mut tol = app.fill_opts.tolerance as f32;
        if compact_slider(ui, top, "tolerance", "Tol", &mut tol, 0.0, 255.0, ValFmt::Int, "") {
            app.fill_opts.tolerance = tol.round().clamp(0.0, 255.0) as u8;
        }
        let hint_rect = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 23.0), egui::vec2(area.width(), 20.0));
        draw_hint_lines(ui.painter(), hint_rect, &["Tap a matching color on the canvas"], pal_on_surf_var());
    } else if app.tool == Tool::Gradient {
        let top = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 1.0), egui::vec2(area.width(), 20.0));
        let mut op = app.gradient_opacity;
        if compact_slider(ui, top, "gradient_opacity", "Opacity", &mut op, 0.05, 1.0, ValFmt::Percent, "") {
            app.gradient_opacity = op.clamp(0.05, 1.0);
        }
        let hint_rect = egui::Rect::from_min_size(egui::pos2(area.left(), area.top() + 23.0), egui::vec2(area.width(), 20.0));
        draw_hint_lines(ui.painter(), hint_rect, &["Drag from color A to color B"], pal_on_surf_var());
    } else {
        let lines: &[&str] = match app.tool {
            Tool::Eyedropper => &["Tap the canvas to pick a color", "Sample All controls layer sampling"],
            Tool::Move => &["Drag on the canvas to move", "Moves the active layer or selection"],
            Tool::SelectRect | Tool::SelectLasso => &["Drag on the canvas to select", "Use the strip above for quick actions"],
            Tool::MagicWand => &["Tap a matching color on the canvas"],
            _ => &["Choose a tool to start drawing"],
        };
        draw_hint_lines(ui.painter(), area, lines, pal_on_surf_var());
    }
    if tune {
        let tune_rect = egui::Rect::from_min_size(egui::pos2(rect.right() - tune_w, rect.top()), egui::vec2(tune_w, rect.height()));
        let tune_id = ui.id().with("dock_tune");
        let resp = icon_tile_at(ui, tune_rect, tune_id, Icon::Tune, false, true);
        if resp.clicked() {
            app.open_dialog(Dialog::Brush);
        }
        resp.on_hover_text("Brush settings");
    }
}

fn draw_canvas_segment(
    p: &egui::Painter,
    t: &CanvasTransform,
    a: (f32, f32),
    b: (f32, f32),
    color: egui::Color32,
    width: f32,
) {
    let sa = t.canvas_to_screen_pt([a.0, a.1]);
    let sb = t.canvas_to_screen_pt([b.0, b.1]);
    p.line_segment(
        [egui::pos2(sa[0], sa[1]), egui::pos2(sb[0], sb[1])],
        egui::Stroke::new(width, color),
    );
}

fn draw_canvas_path(
    p: &egui::Painter,
    t: &CanvasTransform,
    pts: &[(f32, f32)],
    close: bool,
    color: egui::Color32,
    width: f32,
) {
    if pts.len() < 2 {
        return;
    }
    let mut screen: Vec<egui::Pos2> = Vec::with_capacity(pts.len());
    for &(x, y) in pts {
        let s = t.canvas_to_screen_pt([x, y]);
        screen.push(egui::pos2(s[0], s[1]));
    }
    for i in 0..screen.len() - 1 {
        p.line_segment([screen[i], screen[i + 1]], egui::Stroke::new(width, color));
    }
    if close {
        let n = screen.len();
        p.line_segment([screen[n - 1], screen[0]], egui::Stroke::new(width, color));
    }
}

fn overlay_pill(p: &egui::Painter, rect: egui::Rect, text: &str, text_color: egui::Color32) {
    p.rect_filled(rect, egui::CornerRadius::same(13), pal_surface());
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(13),
        egui::Stroke::new(1.0_f32, pal_outline_var()),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(10.5),
        text_color,
    );
}

fn central_overlay(ctx: &egui::Context, app: &mut App) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let clip = ui.max_rect();
            let p = ui.painter_at(clip);
            let t = app.transform();

            if app.settings_grid {
                let step = app.settings_grid_step.clamp(8, 512) as f32;
                let w = app.canvas.width as f32;
                let h = app.canvas.height as f32;
                let grid_col = egui::Color32::from_rgba_unmultiplied(76, 215, 246, 55);
                let mut x = step;
                while x < w {
                    draw_canvas_segment(&p, &t, (x, 0.0), (x, h), grid_col, 0.8);
                    x += step;
                }
                let mut y = step;
                while y < h {
                    draw_canvas_segment(&p, &t, (0.0, y), (w, y), grid_col, 0.8);
                    y += step;
                }
            }

            if app.settings_show_cursor
                && app.dialog == Dialog::None
                && app.tool.brush_kind().is_some()
            {
                if let Some(c) = app.touch.cursor_canvas {
                    let sp = t.canvas_to_screen_pt(c);
                    let pos = egui::pos2(sp[0], sp[1]);
                    let r = (app.brush_params.size * 0.5 * t.fit_scale * t.zoom).max(2.0);
                    p.circle_stroke(
                        pos,
                        r,
                        egui::Stroke::new(3.0_f32, egui::Color32::from_black_alpha(130)),
                    );
                    p.circle_stroke(
                        pos,
                        r,
                        egui::Stroke::new(1.2_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 230)),
                    );
                    p.circle_filled(
                        pos,
                        1.6,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 230),
                    );
                }
            }

            if let Some(sel) = app.canvas.selection.as_ref() {
                if sel.outline.len() >= 2 {
                    draw_canvas_path(&p, &t, &sel.outline, true, egui::Color32::from_black_alpha(130), 4.0);
                    draw_canvas_path(&p, &t, &sel.outline, true, pal_primary(), 1.8);
                }
                if let Some(bounds) = sel.bounds {
                    for (cx, cy) in [
                        (bounds.x0 as f32, bounds.y0 as f32),
                        (bounds.x1 as f32, bounds.y0 as f32),
                        (bounds.x1 as f32, bounds.y1 as f32),
                        (bounds.x0 as f32, bounds.y1 as f32),
                    ] {
                        let sp = t.canvas_to_screen_pt([cx, cy]);
                        let pos = egui::pos2(sp[0], sp[1]);
                        p.circle_filled(pos, 5.0, pal_surf_low());
                        p.circle_filled(pos, 3.6, pal_primary());
                    }
                }
            }

            match &app.touch.mode {
                TouchMode::RectSelect { start, current, .. } => {
                    let a = t.canvas_to_screen_pt(*start);
                    let b = t.canvas_to_screen_pt(*current);
                    let rect = egui::Rect::from_two_pos(
                        egui::pos2(a[0], a[1]),
                        egui::pos2(b[0], b[1]),
                    );
                    p.rect_stroke(
                        rect,
                        egui::CornerRadius::same(2),
                        egui::Stroke::new(1.8_f32, pal_preview()),
                        egui::StrokeKind::Inside,
                    );
                }
                TouchMode::Lasso { points, .. } => {
                    draw_canvas_path(&p, &t, points, true, pal_preview(), 1.8);
                }
                TouchMode::Gradient { start, current, .. } => {
                    let a = t.canvas_to_screen_pt(*start);
                    let b = t.canvas_to_screen_pt(*current);
                    let pa = egui::pos2(a[0], a[1]);
                    let pb = egui::pos2(b[0], b[1]);
                    p.line_segment([pa, pb], egui::Stroke::new(2.0_f32, pal_preview()));
                    p.circle_filled(pa, 5.0, pal_preview());
                    p.circle_stroke(pb, 8.0, egui::Stroke::new(2.0_f32, pal_preview()));
                    p.circle_filled(pb, 2.8, pal_preview());
                }
                TouchMode::Shape { start, current, .. } => {
                    let a = t.canvas_to_screen_pt(*start);
                    let b = t.canvas_to_screen_pt(*current);
                    let pa = egui::pos2(a[0], a[1]);
                    let pb = egui::pos2(b[0], b[1]);
                    let stroke = egui::Stroke::new(1.8_f32, pal_preview());
                    let shape = if app.tool == Tool::Vector {
                        Some(app.vector_kind)
                    } else {
                        match app.tool {
                            Tool::ShapeLine => Some(ShapeKind::Line),
                            Tool::ShapeRect => Some(ShapeKind::Rectangle),
                            Tool::ShapeEllipse => Some(ShapeKind::Ellipse),
                            _ => None,
                        }
                    };
                    match shape {
                        Some(ShapeKind::Line) => {
                            p.line_segment([pa, pb], stroke);
                        }
                        Some(ShapeKind::Rectangle) => {
                            let r = egui::Rect::from_two_pos(pa, pb);
                            if app.shape_filled {
                                p.rect_filled(r, egui::CornerRadius::same(0), egui::Color32::from_rgba_unmultiplied(255, 217, 138, 70));
                            }
                            p.rect_stroke(r, egui::CornerRadius::same(0), stroke, egui::StrokeKind::Inside);
                        }
                        Some(ShapeKind::Ellipse) => {
                            let r = egui::Rect::from_two_pos(pa, pb);
                            if app.shape_filled {
                                p.add(egui::Shape::ellipse_filled(
                                    r.center(),
                                    r.size() * 0.5,
                                    egui::Color32::from_rgba_unmultiplied(255, 217, 138, 70),
                                ));
                            }
                            p.add(egui::Shape::ellipse_stroke(r.center(), r.size() * 0.5, stroke));
                        }
                        None => {}
                    }
                }
                _ => {}
            }

            if app.tool == Tool::Vector && app.dialog == Dialog::None {
                if let Some(id) = app.vector_selected {
                    if let Some(el) = app.canvas.vector_element(id) {
                        let b = el.bounds();
                        let corners = [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]];
                        let pts: Vec<egui::Pos2> = corners
                            .iter()
                            .map(|pt| {
                                let s = t.canvas_to_screen_pt(*pt);
                                egui::pos2(s[0], s[1])
                            })
                            .collect();
                        let stroke = egui::Stroke::new(1.8_f32, pal_primary());
                        for i in 0..4 {
                            p.line_segment([pts[i], pts[(i + 1) % 4]], stroke);
                            p.circle_filled(pts[i], 5.0, pal_surface());
                            p.circle_stroke(pts[i], 5.0, stroke);
                        }
                    }
                }
            }

            if app.tool.brush_kind().is_some() && app.symmetry != Symmetry::None {
                let w = app.canvas.width as f32;
                let h = app.canvas.height as f32;
                let guide = egui::Color32::from_rgba_unmultiplied(76, 215, 246, 150);
                let vertical = matches!(
                    app.symmetry,
                    Symmetry::Vertical | Symmetry::Both | Symmetry::Radial(_)
                );
                let horizontal = matches!(
                    app.symmetry,
                    Symmetry::Horizontal | Symmetry::Both | Symmetry::Radial(_)
                );
                if vertical {
                    draw_canvas_segment(&p, &t, (w * 0.5, 0.0), (w * 0.5, h), guide, 1.2);
                }
                if horizontal {
                    draw_canvas_segment(&p, &t, (0.0, h * 0.5), (w, h * 0.5), guide, 1.2);
                }
                if matches!(app.symmetry, Symmetry::Radial(_)) {
                    let c = t.canvas_to_screen_pt([w * 0.5, h * 0.5]);
                    let pc = egui::pos2(c[0], c[1]);
                    p.circle_stroke(pc, 12.0, egui::Stroke::new(1.2_f32, guide));
                    p.circle_filled(pc, 3.0, guide);
                }
            }

            if app.ruler.is_active() {
                let w = app.canvas.width as f32;
                let h = app.canvas.height as f32;
                let ruler_col = egui::Color32::from_rgba_unmultiplied(76, 215, 246, 210);
                let ruler_soft = egui::Color32::from_rgba_unmultiplied(76, 215, 246, 110);
                match app.ruler.kind {
                    RulerKind::Straight => {
                        let (a, b) = app.ruler.line_segment(app.ruler.center, w, h);
                        draw_canvas_segment(&p, &t, a, b, ruler_col, 1.8);
                    }
                    RulerKind::Parallel => {
                        let (a, b) = app.ruler.line_segment(app.ruler.center, w, h);
                        draw_canvas_segment(&p, &t, a, b, ruler_soft, 1.4);
                        if let Some(anchor) = app.ruler_anchor {
                            let (aa, ab) = app.ruler.line_segment(anchor, w, h);
                            draw_canvas_segment(&p, &t, aa, ab, pal_preview(), 1.8);
                        }
                    }
                    RulerKind::Circle | RulerKind::Ellipse => {
                        let pts = app.ruler.curve_points(96);
                        draw_canvas_path(&p, &t, &pts, true, egui::Color32::from_black_alpha(110), 3.6);
                        draw_canvas_path(&p, &t, &pts, true, ruler_col, 1.8);
                    }
                    RulerKind::None => {}
                }
                let cp = t.canvas_to_screen_pt([app.ruler.center.0, app.ruler.center.1]);
                let pc = egui::pos2(cp[0], cp[1]);
                p.circle_stroke(pc, 7.0, egui::Stroke::new(1.5_f32, ruler_col));
                p.line_segment([egui::pos2(pc.x - 11.0, pc.y), egui::pos2(pc.x + 11.0, pc.y)], egui::Stroke::new(1.2_f32, ruler_soft));
                p.line_segment([egui::pos2(pc.x, pc.y - 11.0), egui::pos2(pc.x, pc.y + 11.0)], egui::Stroke::new(1.2_f32, ruler_soft));
            }

            if (app.dialog == Dialog::Text || app.tool == Tool::Text) && !app.text_buf.trim().is_empty() {
                let mut opts = app.text_opts;
                opts.color = app.primary;
                let (segs, bw, bh) = layout_text_segments(&app.text_buf, &opts);
                let (cx, cy) = app.text_pos;
                let rad = opts.rotation_deg.to_radians();
                let (sin, cos) = rad.sin_cos();
                let preview_col = to_color32(app.primary);
                for (a, b) in segs {
                    let wa = (cx + a.0 * cos - a.1 * sin, cy + a.0 * sin + a.1 * cos);
                    let wb = (cx + b.0 * cos - b.1 * sin, cy + b.0 * sin + b.1 * cos);
                    draw_canvas_segment(&p, &t, wa, wb, preview_col, (opts.size * opts.weight * t.fit_scale * t.zoom).max(1.2));
                }
                let hx = bw * 0.5 + 8.0;
                let hy = bh * 0.5 + 8.0;
                let corners = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
                    .into_iter()
                    .map(|(lx, ly)| (cx + lx * cos - ly * sin, cy + lx * sin + ly * cos))
                    .collect::<Vec<_>>();
                draw_canvas_path(&p, &t, &corners, true, pal_preview(), 1.2);
            }

            let mut top_left_y = clip.top() + 10.0;
            if matches!(app.tool, Tool::Move) && app.move_delta != (0, 0) {
                let text = format!("Move {}, {}", app.move_delta.0, app.move_delta.1);
                let pill = egui::Rect::from_min_size(egui::pos2(clip.left() + 12.0, top_left_y), egui::vec2(112.0, 26.0));
                overlay_pill(&p, pill, &text, pal_on_surf());
                top_left_y += 32.0;
            }
            if app.ruler.is_active() {
                let text = format!("Ruler: {}", app.ruler.kind.label());
                let pill = egui::Rect::from_min_size(egui::pos2(clip.left() + 12.0, top_left_y), egui::vec2(118.0, 26.0));
                overlay_pill(&p, pill, &text, pal_primary());
            }

            if app.view_is_custom() {
                let rect = app.view_pill_rect();
                let pill = egui::Rect::from_min_max(
                    egui::pos2(rect[0], rect[1]),
                    egui::pos2(rect[2], rect[3]),
                );
                let resp = ui.interact(
                    pill,
                    ui.id().with("view_reset_pill"),
                    egui::Sense::click(),
                );
                let pill_bg = if resp.is_pointer_button_down_on() {
                    pal_surf_max()
                } else if resp.hovered() {
                    pal_surf_high()
                } else {
                    pal_surf_cont()
                };
                let p = ui.painter_at(pill);
                p.rect_filled(pill, egui::CornerRadius::same(14), pill_bg);
                p.rect_stroke(
                    pill,
                    egui::CornerRadius::same(14),
                    egui::Stroke::new(
                        1.0_f32,
                        if resp.hovered() { pal_primary() } else { pal_outline_var() },
                    ),
                    egui::StrokeKind::Inside,
                );
                let text = format!(
                    "Reset  {:.0}% / {:.0}\u{00b0}",
                    app.view.zoom * 100.0,
                    app.view.rotation.to_degrees()
                );
                p.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(10.5),
                    if resp.hovered() { pal_on_surf() } else { pal_on_surf_var() },
                );
                if resp.clicked() {
                    app.reset_view();
                    app.notify("View reset");
                }
            }

            if app.canvas.selection.is_none() && app.tool.group() == ToolGroup::Select {
                let text = "Drag on canvas to select";
                let pill = egui::Rect::from_min_size(
                    egui::pos2(clip.left() + 12.0, clip.bottom() - 36.0),
                    egui::vec2(156.0, 26.0),
                );
                overlay_pill(&p, pill, text, pal_on_surf_var());
            }

            if app.fullscreen {
                let er = app.fullscreen_exit_rect();
                let rect = egui::Rect::from_min_max(egui::pos2(er[0], er[1]), egui::pos2(er[2], er[3]));
                let resp = ui.interact(rect, ui.id().with("fullscreen_exit"), egui::Sense::click());
                let bg = if resp.is_pointer_button_down_on() {
                    pal_surf_max()
                } else if resp.hovered() {
                    pal_surf_high()
                } else {
                    pal_surf_cont()
                };
                p.rect_filled(rect, egui::CornerRadius::same(16), bg);
                p.rect_stroke(rect, egui::CornerRadius::same(16), egui::Stroke::new(1.0_f32, pal_outline()), egui::StrokeKind::Inside);
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Exit Full",
                    egui::FontId::proportional(11.5),
                    pal_on_surf(),
                );
                if resp.clicked() {
                    app.fullscreen = false;
                }
            }
        });
}

fn reference_window(ctx: &egui::Context, app: &mut App) {
    app.ensure_reference_tex(ctx);
    let r = app.ref_rect();
    let win_rect = egui::Rect::from_min_max(egui::pos2(r[0], r[1]), egui::pos2(r[2], r[3]));
    egui::Area::new(egui::Id::new("doodle_reference_area"))
        .fixed_pos(win_rect.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(win_rect.size(), egui::Sense::hover());
            let p = ui.painter_at(rect);
            let base = pal_surface();
            let bg = egui::Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 244);
            p.rect_filled(rect, egui::CornerRadius::same(12), bg);
            p.rect_stroke(rect, egui::CornerRadius::same(12), egui::Stroke::new(1.0_f32, pal_outline()), egui::StrokeKind::Inside);

            // Header bar (draggable)
            let hdr_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 24.0));
            let close_rect = egui::Rect::from_min_size(egui::pos2(hdr_rect.right() - 22.0, hdr_rect.top() + 2.0), egui::vec2(20.0, 20.0));
            let size_rect = egui::Rect::from_min_size(egui::pos2(hdr_rect.right() - 44.0, hdr_rect.top() + 2.0), egui::vec2(20.0, 20.0));
            let drag_rect = egui::Rect::from_min_max(hdr_rect.min, egui::pos2(size_rect.left() - 2.0, hdr_rect.bottom()));

            let drag_resp = ui.interact(drag_rect, ui.id().with("ref_drag"), egui::Sense::drag());
            if drag_resp.dragged() {
                let d = drag_resp.drag_delta();
                app.ref_pos[0] = r[0] + d.x;
                app.ref_pos[1] = r[1] + d.y;
            }
            p.text(
                egui::pos2(hdr_rect.left() + 8.0, hdr_rect.center().y),
                egui::Align2::LEFT_CENTER,
                if app.ref_use_image { "Reference" } else { "Overview" },
                egui::FontId::proportional(10.0),
                pal_on_surf_var(),
            );

            let size_resp = ui.interact(size_rect, ui.id().with("ref_size"), egui::Sense::click());
            p.text(
                size_rect.center(),
                egui::Align2::CENTER_CENTER,
                if app.ref_large { "S" } else { "L" },
                egui::FontId::proportional(10.0),
                if size_resp.hovered() { pal_primary() } else { pal_on_surf() },
            );
            if size_resp.clicked() {
                app.ref_large = !app.ref_large;
            }

            let close_resp = ui.interact(close_rect, ui.id().with("ref_close"), egui::Sense::click());
            draw_icon(&p, Icon::Close, close_rect.center(), 10.5, if close_resp.hovered() { pal_error() } else { pal_on_surf_var() });
            if close_resp.clicked() {
                app.show_reference = false;
                return;
            }

            // Image viewport (tap to pick color)
            let img_pad = 5.0;
            let body = egui::Rect::from_min_max(
                egui::pos2(rect.left() + img_pad, hdr_rect.bottom() + 2.0),
                egui::pos2(rect.right() - img_pad, rect.bottom() - img_pad),
            );
            p.rect_filled(body, egui::CornerRadius::same(7), pal_surf_low());
            paint_checker(&p, body.shrink(1.0), 6.0);

            let tex_id = app.ref_tex.as_ref().map(|t| t.id());
            let ref_dims = app.ref_rgba.as_ref().map(|(w, h, _)| (*w, *h));
            let mut picked: Option<Color> = None;
            if let (Some(tid), Some((rw, rh))) = (tex_id, ref_dims) {
                let iw = rw.max(1) as f32;
                let ih = rh.max(1) as f32;
                let scale = ((body.width() - 2.0) / iw).min((body.height() - 2.0) / ih).max(1e-4);
                let draw_size = egui::vec2(iw * scale, ih * scale);
                let draw_rect = egui::Rect::from_center_size(body.center(), draw_size);
                p.image(tid, draw_rect, uv_rect(), egui::Color32::WHITE);

                let pick_resp = ui.interact(draw_rect, ui.id().with("ref_pick"), egui::Sense::click());
                if pick_resp.clicked() {
                    if let Some(pos) = pick_resp.interact_pointer_pos() {
                        let u = ((pos.x - draw_rect.left()) / draw_rect.width().max(1.0)).clamp(0.0, 0.9999);
                        let v = ((pos.y - draw_rect.top()) / draw_rect.height().max(1.0)).clamp(0.0, 0.9999);
                        if let Some((tw, th, pixels)) = app.ref_rgba.as_ref() {
                            let px = (u * *tw as f32) as usize;
                            let py = (v * *th as f32) as usize;
                            let idx = (py * (*tw as usize) + px) * 4;
                            if idx + 3 < pixels.len() {
                                let col = Color::new(pixels[idx], pixels[idx + 1], pixels[idx + 2], pixels[idx + 3]);
                                if col.a > 0 {
                                    picked = Some(col);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(col) = picked {
                app.set_primary_from_pick(col);
                let hex = col.to_hex();
                app.notify(format!("Ref picked {hex}"));
            }
        });
}

fn toast(ctx: &egui::Context, app: &App) {
    if app.status.is_empty() || app.time - app.status_time > 3.6 {
        return;
    }
    let top_offset = if app.screen == Screen::Home { 88.0 } else { TOP_H + 10.0 };
    egui::Area::new(egui::Id::new("studio_toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top_offset))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(pal_surface())
                .stroke(egui::Stroke::new(1.0_f32, pal_outline_var()))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .corner_radius(egui::CornerRadius::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, pal_primary());
                        ui.label(
                            egui::RichText::new(truncate(&app.status, 48))
                                .color(pal_on_surf())
                                .size(12.0),
                        );
                    });
                });
        });
}



fn dialog_titles(dialog: Dialog) -> (&'static str, &'static str) {
    match dialog {
        Dialog::Menu => ("Studio Menu", "Projects, export and tools"),
        Dialog::Gallery => ("Project Manager", "Open, organize and manage saved canvases"),
        Dialog::NewCanvas => ("New Canvas", "Choose a format and start creating"),
        Dialog::Layers => ("Layers", "Structure, blend and edits"),
        Dialog::Color => ("Color", "Primary, secondary and palette"),
        Dialog::Brush => ("Brush Studio", "Size, dynamics and symmetry"),
        Dialog::Filters => ("Filters", "Live preview on active layer"),
        Dialog::CanvasSetup => ("Canvas and View", "Resize, rotate and fit"),
        Dialog::Import => ("Import", "Add an image as a new layer"),
        Dialog::Export => ("Export Artwork", "Format, dimensions, background and quality"),
        Dialog::Selection => ("Selection and Clipboard", "Fill, move, copy and paste"),
        Dialog::Ruler => ("Drawing Rulers", "Snap strokes to lines, circles and ellipses"),
        Dialog::Text => ("Text Tool", "Stamp anti-aliased vector text onto canvas"),
        Dialog::Transform => ("Transform", "Scale, rotate, flip and offset live"),
        Dialog::Panels => ("Comic Panels", "Generate panel frames and gutters"),
        Dialog::Materials => ("Material Library", "Halftones, speed lines and bubbles"),
        Dialog::Playback => ("Drawing Playback", "Replay your session step by step"),
        Dialog::Settings => ("Settings", "Gestures, input, canvas and storage"),
        Dialog::Help => ("Help", "Gestures and quick tips"),
        Dialog::None => ("", ""),
    }
}

fn dialog_header(ui: &mut egui::Ui, app: &mut App, dialog: Dialog) {
    let (title, subtitle) = dialog_titles(dialog);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - 13.0), egui::vec2(4.0, 26.0)),
        egui::CornerRadius::same(2),
        pal_primary(),
    );
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y - 7.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(19.0),
        pal_on_surf(),
    );
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        subtitle,
        egui::FontId::proportional(10.5),
        pal_on_surf_var(),
    );
    let close_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 17.0, rect.center().y), egui::vec2(34.0, 34.0));
    let close_resp = ui.interact(close_rect, ui.id().with("dialog_close"), egui::Sense::click());
    let hovered = close_resp.hovered();
    let pressed = close_resp.is_pointer_button_down_on();
    let p = ui.painter();
    let bg = if pressed { pal_surf_high() } else if hovered { pal_surf_cont() } else { egui::Color32::TRANSPARENT };
    if bg != egui::Color32::TRANSPARENT {
        p.rect_filled(close_rect, egui::CornerRadius::same(10), bg);
    }
    draw_icon(p, Icon::Close, close_rect.center(), 16.0, if hovered { pal_on_surf() } else { pal_on_surf_var() });
    if close_resp.clicked() {
        if app.dialog == Dialog::Filters {
            app.filter_action = Some(DialogAction::Cancel);
        } else {
            app.close_dialog();
        }
    }
}

fn dialog_layer(ctx: &egui::Context, app: &mut App) {
    if app.dialog == Dialog::None {
        app.modal_last_dialog = Dialog::None;
        return;
    }
    if app.dialog != app.modal_last_dialog {
        app.modal_last_dialog = app.dialog;
        app.modal_serial = app.modal_serial.wrapping_add(1);
    }
    let frame = egui::Frame::NONE
        .fill(pal_surface())
        .inner_margin(egui::Margin::same(14))
        .corner_radius(egui::CornerRadius::same(20))
        .stroke(egui::Stroke::new(1.0_f32, pal_outline_var()));
    let opened = app.dialog;
    let content_w = (app.screen_pt[0] - 52.0).clamp(290.0, 440.0);
    let scroll_h = (app.screen_pt[1] - 160.0).clamp(180.0, 660.0);
    let modal_id = egui::Id::new(("studio_modal", app.modal_serial));
    let modal_area = egui::Modal::default_area(modal_id)
        .default_size(egui::vec2(content_w + 28.0, scroll_h + 82.0));
    let resp = egui::Modal::new(modal_id)
        .area(modal_area)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(content_w);
            dialog_header(ui, app, opened);
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("dialog_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    dialog_contents(ui, app);
                });
        });
    if app.dialog == Dialog::None {
        return;
    }
    if opened == Dialog::Filters && app.dialog == Dialog::Filters {
        match app.filter_action.take() {
            Some(DialogAction::Apply) => app.apply_filters(),
            Some(DialogAction::Cancel) => app.close_dialog(),
            None => {
                if resp.should_close() {
                    app.close_dialog();
                }
            }
        }
    } else if app.dialog == opened && resp.should_close() {
        app.close_dialog();
    }
}

fn dialog_contents(ui: &mut egui::Ui, app: &mut App) {
    ui.set_width(ui.available_width());
    match app.dialog {
        Dialog::Menu => menu_dialog(ui, app),
        Dialog::Gallery => gallery_dialog(ui, app),
        Dialog::NewCanvas => new_canvas_dialog(ui, app),
        Dialog::Layers => layers_dialog(ui, app),
        Dialog::Color => color_dialog(ui, app),
        Dialog::Brush => brush_dialog(ui, app),
        Dialog::Filters => filters_dialog(ui, app),
        Dialog::CanvasSetup => canvas_setup_dialog(ui, app),
        Dialog::Import => import_dialog(ui, app),
        Dialog::Export => export_dialog(ui, app),
        Dialog::Selection => selection_dialog(ui, app),
        Dialog::Ruler => ruler_dialog(ui, app),
        Dialog::Text => text_dialog(ui, app),
        Dialog::Transform => transform_dialog(ui, app),
        Dialog::Panels => panels_dialog(ui, app),
        Dialog::Materials => materials_dialog(ui, app),
        Dialog::Playback => playback_dialog(ui, app),
        Dialog::Settings => settings_dialog(ui, app),
        Dialog::Help => help_dialog(ui, app),
        Dialog::None => {}
    }
    ui.add_space(2.0);
}

fn menu_item(ui: &mut egui::Ui, app: &mut App, title: &str, subtitle: &str, target: Dialog) {
    if list_action(ui, title, subtitle, true).clicked() {
        app.open_dialog(target);
    }
    ui.add_space(4.0);
}

fn menu_dialog(ui: &mut egui::Ui, app: &mut App) {
    let layers = app.canvas.layers.len();
    let id = truncate(&app.project_id, 26);
    card(ui, |ui| {
        section_label(ui, "Current canvas");
        ui.label(
            egui::RichText::new(format!("{} x {} px", app.canvas.width, app.canvas.height))
                .size(18.0)
                .strong()
                .color(pal_on_surf()),
        );
        ui.add_space(2.0);
        hint_text(ui, &format!("{} layers  /  {}", layers, if app.dirty { "Unsaved edits" } else { "All changes saved" }));
        ui.add_space(6.0);
        hint_text(ui, &format!("Project {}", id));
    });
    ui.add_space(8.0);
    if m3_button_sized(ui, "Save Project", BtnKind::Filled, true, egui::vec2(ui.available_width(), 40.0), 13.5).clicked() {
        app.close_dialog();
        app.save_now(true);
        return;
    }
    ui.add_space(6.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Export PNG", BtnKind::Tonal, true, egui::vec2(half, 36.0), 12.5).clicked() {
            app.open_export(false);
            return;
        }
        if m3_button_sized(ui, "Export JPEG", BtnKind::Tonal, true, egui::vec2(half, 36.0), 12.5).clicked() {
            app.open_export(true);
            return;
        }
    });
    if app.dialog == Dialog::None {
        return;
    }
    section_label(ui, "Workspace");
    menu_item(ui, app, "Project Manager", "Open, organize and manage saved canvases", Dialog::Gallery);
    menu_item(ui, app, "Canvas and View", "Resize, rotate, trim, zoom and rotation", Dialog::CanvasSetup);
    menu_item(ui, app, "Filters", "Live preview effects for the active layer", Dialog::Filters);
    menu_item(ui, app, "Drawing Rulers", "Straight, parallel, circle and ellipse guides", Dialog::Ruler);
    menu_item(ui, app, "Text Tool", "Add multi-line rotated text to a layer", Dialog::Text);
    menu_item(ui, app, "Transform Layer", "Scale, rotate, flip and move with live preview", Dialog::Transform);
    menu_item(ui, app, "Comic Frame Divider", "Create manga and comic panel layouts", Dialog::Panels);
    menu_item(ui, app, "Material Library", "Screentones, speed lines, crosshatch and bubbles", Dialog::Materials);
    menu_item(ui, app, "Drawing Playback", "Replay your current artwork session", Dialog::Playback);
    menu_item(ui, app, "Selection and Clipboard", "Select, copy, cut, paste and fill", Dialog::Selection);
    menu_item(ui, app, "Import Image", "Add a PNG or JPEG as a new layer or reference", Dialog::Import);
    if list_action(
        ui,
        if app.show_reference { "Hide Reference Window" } else { "Show Reference Window" },
        "Floating overview & color-sampling window",
        true,
    )
    .clicked()
    {
        app.toggle_reference();
        app.close_dialog();
        return;
    }
    ui.add_space(4.0);
    menu_item(ui, app, "Settings", "Gestures, input, canvas and storage", Dialog::Settings);
    menu_item(ui, app, "Help and Gestures", "Touch controls and tips", Dialog::Help);
    ui.add_space(4.0);
    if m3_button_sized(ui, "Resume Drawing", BtnKind::Outlined, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

#[derive(Clone, Debug)]
enum GalleryAction {
    Open(String),
    AskDelete(String),
    ConfirmDelete(String),
    CancelConfirm,
    AskRename(String),
    ConfirmRename(String),
    CancelRename,
    Duplicate(String),
    Export(String),
}

#[derive(Clone)]
struct GalleryRowData {
    id: String,
    name: String,
    meta: String,
    thumb: Option<egui::TextureId>,
    thumb_dims: Option<(f32, f32)>,
    current: bool,
    expanded: bool,
}

fn gallery_dialog(ui: &mut egui::Ui, app: &mut App) {
    if m3_button_sized(
        ui,
        "Create new canvas",
        BtnKind::Filled,
        true,
        egui::vec2(ui.available_width(), 42.0),
        13.5,
    )
    .clicked()
    {
        app.open_dialog(Dialog::NewCanvas);
        return;
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("Saved projects ({})", app.gallery.len()))
                .size(12.5)
                .strong()
                .color(pal_on_surf()),
        );
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (mode, label) in [
            (ProjectSort::Recent, "Recent"),
            (ProjectSort::Oldest, "Oldest"),
            (ProjectSort::Name, "Name"),
            (ProjectSort::Size, "Size"),
        ] {
            if chip(ui, label, app.gallery_sort == mode, true).clicked() {
                app.set_gallery_sort(mode);
            }
        }
    });
    ui.add_space(8.0);
    let mut action: Option<GalleryAction> = None;
    let mut focus_click: Option<Option<String>> = None;

    if app.gallery.is_empty() {
        card(ui, |ui| {
            hint_text(ui, "No saved projects yet. Create your first canvas to see it here.");
        });
    } else {
        let pages = app.gallery_pages();
        if pages > 1 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if m3_small_button(ui, "Prev", BtnKind::Outlined, app.gallery_page > 0).clicked() {
                    app.gallery_page = app.gallery_page.saturating_sub(1);
                    focus_click = Some(None);
                }
                ui.label(
                    egui::RichText::new(format!("Page {}/{}", app.gallery_page + 1, pages))
                        .size(12.0)
                        .color(pal_on_surf_var()),
                );
                if m3_small_button(ui, "Next", BtnKind::Outlined, app.gallery_page + 1 < pages).clicked() {
                    app.gallery_page = (app.gallery_page + 1).min(pages - 1);
                    focus_click = Some(None);
                }
            });
            ui.add_space(8.0);
        }

        let ctx = ui.ctx().clone();
        let start = app.gallery_page * GALLERY_PAGE_SIZE;
        let end = (start + GALLERY_PAGE_SIZE).min(app.gallery.len());
        let mut rows: Vec<GalleryRowData> = Vec::with_capacity(end.saturating_sub(start));
        for idx in start..end {
            app.ensure_gallery_thumb(&ctx, idx);
            let entry = &app.gallery[idx];
            let id = entry.info.id.clone();
            let has_vector = entry.info.meta.layers.iter().any(|l| l.vectors.is_some());
            let mut meta = format!(
                "{} x {}  /  {} layer{}",
                entry.info.meta.width,
                entry.info.meta.height,
                entry.info.meta.layers.len(),
                if entry.info.meta.layers.len() == 1 { "" } else { "s" }
            );
            if has_vector {
                meta.push_str("  /  Vector");
            }
            let current = !app.project_id.is_empty() && app.project_id == id;
            if current {
                meta.push_str("  /  Open");
            }
            rows.push(GalleryRowData {
                expanded: app.gallery_focus.as_deref() == Some(id.as_str()),
                id,
                name: entry.info.display_name().to_string(),
                meta,
                thumb: entry.thumb.as_ref().map(|t| t.id()),
                thumb_dims: entry
                    .info
                    .thumbnail
                    .as_ref()
                    .map(|t| (t.width as f32, t.height as f32)),
                current,
            });
        }

        let avail = ui.available_width().max(200.0);
        for row in &rows {
            let row_h = 84.0;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(avail, row_h), egui::Sense::click());
            let more_rect = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 26.0, rect.center().y),
                egui::vec2(38.0, 38.0),
            );
            let more_resp = ui.interact(
                more_rect,
                ui.id().with(("gallery_more", row.id.as_str())),
                egui::Sense::click(),
            );
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            let p = ui.painter();
            let bg = if row.expanded {
                mix(pal_surface(), pal_primary(), 0.07)
            } else if pressed {
                pal_surf_high()
            } else if hovered {
                pal_surf_cont()
            } else {
                pal_surface()
            };
            p.rect_filled(rect, egui::CornerRadius::same(20), bg);
            p.rect_stroke(
                rect,
                egui::CornerRadius::same(20),
                egui::Stroke::new(
                    if row.expanded || row.current { 1.4_f32 } else { 1.0_f32 },
                    if row.expanded {
                        pal_primary()
                    } else if row.current {
                        mix(pal_primary(), pal_outline_var(), 0.45)
                    } else if hovered {
                        pal_outline()
                    } else {
                        pal_outline_var()
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let thumb_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
                egui::vec2(68.0, 68.0),
            );
            p.rect_filled(thumb_rect, egui::CornerRadius::same(12), pal_surf_cont());
            paint_checker(p, thumb_rect, 6.0);
            if let (Some(tid), Some((tw, th))) = (row.thumb, row.thumb_dims) {
                p.image(
                    tid,
                    thumb_rect,
                    cover_uv(thumb_rect.width(), thumb_rect.height(), tw, th),
                    egui::Color32::WHITE,
                );
            }
            p.rect_stroke(
                thumb_rect,
                egui::CornerRadius::same(12),
                egui::Stroke::new(1.0_f32, pal_outline_var()),
                egui::StrokeKind::Inside,
            );
            let text_left = thumb_rect.right() + 12.0;
            let text_right = more_rect.left() - 6.0;
            let max_chars = (((text_right - text_left) / 7.4) as usize).clamp(10, 30);
            p.text(
                egui::pos2(text_left, rect.center().y - 11.0),
                egui::Align2::LEFT_CENTER,
                truncate(&row.name, max_chars),
                egui::FontId::proportional(13.5),
                if row.current { pal_primary() } else { pal_on_surf() },
            );
            p.text(
                egui::pos2(text_left, rect.center().y + 9.0),
                egui::Align2::LEFT_CENTER,
                truncate(&row.meta, max_chars + 8),
                egui::FontId::proportional(9.8),
                pal_on_surf_var(),
            );
            if row.expanded {
                p.rect_filled(more_rect, egui::CornerRadius::same(12), pal_primary_cont());
            } else if more_resp.hovered() {
                p.rect_filled(more_rect, egui::CornerRadius::same(12), pal_surf_high());
            }
            draw_icon(
                p,
                Icon::More,
                more_rect.center(),
                18.0,
                if row.expanded {
                    pal_on_primary_cont()
                } else {
                    pal_on_surf_var()
                },
            );
            if more_resp.clicked() {
                focus_click = Some(if row.expanded { None } else { Some(row.id.clone()) });
            } else if resp.clicked() {
                action = Some(GalleryAction::Open(row.id.clone()));
            }

            if row.expanded {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(pal_surface())
                    .stroke(egui::Stroke::new(1.0_f32, pal_outline_var()))
                    .corner_radius(egui::CornerRadius::same(18))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            if m3_small_button(ui, "Open", BtnKind::Filled, true).clicked() {
                                action = Some(GalleryAction::Open(row.id.clone()));
                            }
                            if m3_small_button(ui, "Export", BtnKind::Tonal, true).clicked() {
                                action = Some(GalleryAction::Export(row.id.clone()));
                            }
                            if m3_small_button(ui, "Rename", BtnKind::Outlined, true).clicked() {
                                action = Some(GalleryAction::AskRename(row.id.clone()));
                            }
                            if m3_small_button(ui, "Copy", BtnKind::Outlined, true).clicked() {
                                action = Some(GalleryAction::Duplicate(row.id.clone()));
                            }
                            if m3_small_button(ui, "Delete", BtnKind::Danger, true).clicked() {
                                action = Some(GalleryAction::AskDelete(row.id.clone()));
                            }
                        });
                        if app.confirm_delete.as_deref() == Some(row.id.as_str()) {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Delete this project permanently? This cannot be undone.")
                                    .size(11.5)
                                    .color(pal_error()),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if m3_small_button(ui, "Delete", BtnKind::Danger, true).clicked() {
                                    action = Some(GalleryAction::ConfirmDelete(row.id.clone()));
                                }
                                if m3_small_button(ui, "Keep", BtnKind::Outlined, true).clicked() {
                                    action = Some(GalleryAction::CancelConfirm);
                                }
                            });
                        }
                        if app.rename_target.as_deref() == Some(row.id.as_str()) {
                            ui.add_space(8.0);
                            rename_editor(ui, app, &row.id, &mut action);
                        }
                    });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
        }
    }

    if let Some(focus) = focus_click {
        app.gallery_focus = focus;
        app.rename_target = None;
        app.rename_buf.clear();
        app.rename_upper = false;
        app.confirm_delete = None;
    }
    match action {
        Some(GalleryAction::Open(id)) => {
            app.confirm_delete = None;
            app.open_project(id);
            if app.screen == Screen::Canvas {
                return;
            }
        }
        Some(GalleryAction::AskDelete(id)) => {
            app.confirm_delete = Some(id.clone());
            app.rename_target = None;
            app.rename_buf.clear();
            app.rename_upper = false;
            app.gallery_focus = Some(id);
        }
        Some(GalleryAction::ConfirmDelete(id)) => {
            app.delete_gallery_project(&id);
            if app.dialog == Dialog::None {
                return;
            }
        }
        Some(GalleryAction::CancelConfirm) => {
            app.confirm_delete = None;
        }
        Some(GalleryAction::AskRename(id)) => {
            app.rename_target = Some(id.clone());
            app.rename_buf = app
                .gallery
                .iter()
                .find(|g| g.info.id == id)
                .map(|g| g.info.display_name().to_string())
                .unwrap_or_default();
            app.rename_upper = false;
            app.confirm_delete = None;
            app.gallery_focus = Some(id);
        }
        Some(GalleryAction::ConfirmRename(id)) => {
            let name = app.rename_buf.clone();
            app.rename_gallery_project(&id, &name);
        }
        Some(GalleryAction::CancelRename) => {
            app.rename_target = None;
            app.rename_buf.clear();
            app.rename_upper = false;
        }
        Some(GalleryAction::Duplicate(id)) => {
            app.duplicate_gallery_project(&id);
        }
        Some(GalleryAction::Export(id)) => {
            app.confirm_delete = None;
            app.open_project(id);
            if app.screen == Screen::Canvas {
                app.open_export(false);
                return;
            }
        }
        None => {}
    }
    ui.add_space(4.0);
    if m3_button_sized(
        ui,
        "Close",
        BtnKind::Outlined,
        true,
        egui::vec2(ui.available_width(), 40.0),
        13.0,
    )
    .clicked()
    {
        app.close_dialog();
    }
}

fn rename_editor(
    ui: &mut egui::Ui,
    app: &mut App,
    id: &str,
    action: &mut Option<GalleryAction>,
) {
    ui.label(
        egui::RichText::new("Project name")
            .size(11.5)
            .strong()
            .color(pal_on_surf()),
    );
    ui.add_space(3.0);
    ui.add(
        egui::TextEdit::singleline(&mut app.rename_buf)
            .desired_width(ui.available_width())
            .char_limit(48)
            .hint_text("Enter a project name"),
    );
    ui.add_space(5.0);
    let rows: [&str; 4] = if app.rename_upper {
        ["1234567890", "QWERTYUIOP", "ASDFGHJKL-_", "ZXCVBNM.,!?"]
    } else {
        ["1234567890", "qwertyuiop", "asdfghjkl-_", "zxcvbnm.,!?"]
    };
    for row in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let kw = ((ui.available_width() - 9.0 * 3.0) / 10.0).clamp(16.0, 38.0);
            for ch_key in row.chars() {
                let lbl = ch_key.to_string();
                if m3_button_sized(
                    ui,
                    &lbl,
                    BtnKind::Tonal,
                    true,
                    egui::vec2(kw, 30.0),
                    11.0,
                )
                .clicked()
                    && app.rename_buf.chars().count() < 48
                {
                    app.rename_buf.push(ch_key);
                }
            }
        });
        ui.add_space(3.0);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        if chip(ui, if app.rename_upper { "ABC" } else { "abc" }, app.rename_upper, true).clicked() {
            app.rename_upper = !app.rename_upper;
        }
        if m3_small_button(ui, "Space", BtnKind::Outlined, true).clicked()
            && app.rename_buf.chars().count() < 48
            && !app.rename_buf.ends_with(' ')
        {
            app.rename_buf.push(' ');
        }
        if m3_small_button(ui, "Del", BtnKind::Outlined, !app.rename_buf.is_empty()).clicked() {
            app.rename_buf.pop();
        }
        if m3_small_button(ui, "Clear", BtnKind::Outlined, !app.rename_buf.is_empty()).clicked() {
            app.rename_buf.clear();
        }
    });
    ui.add_space(6.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(
            ui,
            "Cancel",
            BtnKind::Outlined,
            true,
            egui::vec2(half, 34.0),
            12.0,
        )
        .clicked()
        {
            *action = Some(GalleryAction::CancelRename);
        }
        if m3_button_sized(
            ui,
            "Save name",
            BtnKind::Filled,
            !app.rename_buf.trim().is_empty(),
            egui::vec2(ui.available_width(), 34.0),
            12.0,
        )
        .clicked()
        {
            *action = Some(GalleryAction::ConfirmRename(id.to_string()));
        }
    });
}

#[derive(Clone)]
struct LayerRowData {
    id: u64,
    name: String,
    visible: bool,
    opacity: f32,
    blend: BlendMode,
    alpha_locked: bool,
    clipping: bool,
    is_vector: bool,
    tex: Option<egui::TextureId>,
}

fn layers_dialog(ui: &mut egui::Ui, app: &mut App) {
    app.refresh_layer_thumbs(ui.ctx());
    let len = app.canvas.layers.len();
    let active = app.canvas.active.min(len.saturating_sub(1));
    let active_id = app.canvas.layers[active].id;
    let mut select: Option<usize> = None;
    let mut vis_toggle: Option<(u64, bool)> = None;
    let mut layer_name = String::new();
    let mut rows: Vec<LayerRowData> = Vec::with_capacity(len);
    for idx in (0..len).rev() {
        let layer = &app.canvas.layers[idx];
        if layer.id == active_id {
            layer_name = layer.name.clone();
        }
        rows.push(LayerRowData {
            id: layer.id,
            name: layer.name.clone(),
            visible: layer.visible,
            opacity: layer.opacity,
            blend: layer.blend,
            alpha_locked: layer.alpha_locked,
            clipping: layer.clipping,
            is_vector: layer.vectors.is_some(),
            tex: app.layer_thumbs.get(&layer.id).map(|t| t.id()),
        });
    }

    section_label(ui, "Stack");
    for row in &rows {
        let selected = row.id == active_id;
        let frame_fill = if selected { mix(pal_surface(), pal_primary(), 0.16) } else { pal_surf_cont() };
        let frame_stroke = if selected { egui::Stroke::new(1.0_f32, pal_primary()) } else { egui::Stroke::new(1.0_f32, pal_outline_var()) };
        egui::Frame::NONE.fill(frame_fill).stroke(frame_stroke).corner_radius(egui::CornerRadius::same(12)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let eye_resp = icon_button(ui, if row.visible { Icon::Eye } else { Icon::EyeOff }, 30.0, row.visible, true, None, "Toggle visibility");
                if eye_resp.clicked() {
                    vis_toggle = Some((row.id, !row.visible));
                }
                let (thumb_rect, thumb_resp) = ui.allocate_exact_size(egui::vec2(46.0, 38.0), egui::Sense::click());
                let p = ui.painter();
                p.rect_filled(thumb_rect, egui::CornerRadius::same(8), pal_surf_low());
                paint_checker(p, thumb_rect.shrink(1.0), 5.0);
                if let Some(tex) = row.tex {
                    p.image(tex, thumb_rect.shrink(1.0), uv_rect(), egui::Color32::WHITE);
                }
                p.rect_stroke(thumb_rect, egui::CornerRadius::same(8), egui::Stroke::new(1.0_f32, if selected { pal_primary() } else { pal_outline_var() }), egui::StrokeKind::Inside);
                if thumb_resp.clicked() {
                    if let Some(idx) = app.canvas.layer_index_by_id(row.id) {
                        select = Some(idx);
                    }
                }
                let name_w = (ui.available_width() - 4.0).max(40.0);
                let (text_rect, text_resp) = ui.allocate_exact_size(egui::vec2(name_w, 38.0), egui::Sense::click());
                let p = ui.painter();
                let mut meta = row.blend.label().to_string();
                meta.push_str(&format!("  /  {}%", (row.opacity * 100.0).round() as i32));
                if row.alpha_locked { meta.push_str("  /  A"); }
                if row.clipping { meta.push_str("  /  Clip"); }
                if row.is_vector { meta.push_str("  /  Vector"); }
                p.text(egui::pos2(text_rect.left(), text_rect.top() + 10.0), egui::Align2::LEFT_CENTER, truncate(&row.name, 18), egui::FontId::proportional(13.0), if selected { pal_on_surf() } else { pal_on_surf_var() });
                p.text(egui::pos2(text_rect.left(), text_rect.top() + 28.0), egui::Align2::LEFT_CENTER, meta, egui::FontId::proportional(10.0), pal_on_surf_var());
                if text_resp.clicked() {
                    if let Some(idx) = app.canvas.layer_index_by_id(row.id) {
                        select = Some(idx);
                    }
                }
            });
        });
        ui.add_space(6.0);
    }
    if let Some(idx) = select {
        app.set_active_layer(idx);
    }
    if let Some((id, visible)) = vis_toggle {
        app.modify_layer(id, |l| l.visible = visible);
    }

    section_label(ui, "Active layer");
    let active_idx = app.canvas.active.min(app.canvas.layers.len().saturating_sub(1));
    let layer_id = app.canvas.layers[active_idx].id;
    let mut opacity = app.canvas.layers[active_idx].opacity;
    let mut blend = app.canvas.layers[active_idx].blend;
    let mut visible = app.canvas.layers[active_idx].visible;
    let mut alpha_locked = app.canvas.layers[active_idx].alpha_locked;
    let mut clipping = app.canvas.layers[active_idx].clipping;
    card(ui, |ui| {
        ui.label(egui::RichText::new(truncate(&layer_name, 24)).size(14.0).strong().color(pal_on_surf()));
        ui.add_space(4.0);
        if m3_slider(ui, "Opacity", &mut opacity, 0.0, 1.0, ValFmt::Percent, "") {
            app.begin_layer_edit();
            app.set_layer_opacity_live(layer_id, opacity);
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Blend").size(12.0).color(pal_on_surf_var()));
            let mut new_blend: Option<BlendMode> = None;
            egui::ComboBox::from_id_salt("layer_blend")
                .selected_text(blend.label())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for m in BlendMode::ALL {
                        if ui.selectable_label(m == blend, m.label()).clicked() {
                            new_blend = Some(m);
                            ui.close_menu();
                        }
                    }
                });
            if let Some(m) = new_blend {
                blend = m;
                app.modify_layer(layer_id, |l| l.blend = m);
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if chip(ui, "Visible", visible, true).clicked() {
                visible = !visible;
                app.modify_layer(layer_id, |l| l.visible = visible);
            }
            if chip(ui, "Alpha Lock", alpha_locked, true).clicked() {
                alpha_locked = !alpha_locked;
                app.modify_layer(layer_id, |l| l.alpha_locked = alpha_locked);
            }
            if chip(ui, "Clipping", clipping, true).clicked() {
                clipping = !clipping;
                app.modify_layer(layer_id, |l| l.clipping = clipping);
            }
        });
        ui.add_space(2.0);
        hint_text(ui, "Clipping masks this layer to the alpha below.");
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if m3_small_button(ui, "Add", BtnKind::Tonal, true).clicked() { app.layer_add(); }
        if m3_small_button(ui, "Duplicate", BtnKind::Tonal, true).clicked() { app.layer_duplicate(); }
        if m3_small_button(ui, "Delete", BtnKind::Outlined, app.canvas.layers.len() > 1).clicked() { app.layer_delete(); }
        if m3_small_button(ui, "Up", BtnKind::Outlined, true).clicked() { app.layer_move_up(); }
        if m3_small_button(ui, "Down", BtnKind::Outlined, true).clicked() { app.layer_move_down(); }
        if m3_small_button(ui, "Merge Down", BtnKind::Outlined, true).clicked() { app.layer_merge_down(); }
        if m3_small_button(ui, "Merge Visible", BtnKind::Outlined, true).clicked() { app.layer_merge_visible(); }
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if m3_small_button(ui, "Flip H", BtnKind::Outlined, true).clicked() { app.layer_flip(true); }
        if m3_small_button(ui, "Flip V", BtnKind::Outlined, true).clicked() { app.layer_flip(false); }
        if m3_small_button(ui, "Clear", BtnKind::Danger, true).clicked() { app.layer_clear(); }
    });
    ui.add_space(10.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn color_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if chip(ui, "Primary", !app.color_target_secondary, true).clicked() {
            app.color_target_secondary = false;
            app.sync_color_from_target();
        }
        if chip(ui, "Secondary", app.color_target_secondary, true).clicked() {
            app.color_target_secondary = true;
            app.sync_color_from_target();
        }
        if chip(ui, "Swap", false, true).clicked() {
            app.swap_colors();
        }
    });
    ui.add_space(8.0);
    let current = app.color_result();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (sw_rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
        paint_swatch(ui.painter(), sw_rect, current, pal_outline(), 14);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(if app.hex_editing {
                format!("#{}", app.hex_buf)
            } else {
                current.to_hex()
            }).size(18.0).strong().color(pal_on_surf()));
            ui.label(egui::RichText::new(format!("RGB {}, {}, {}  A {}", current.r, current.g, current.b, current.a)).size(10.5).color(pal_on_surf_var()));
            ui.label(egui::RichText::new(if app.color_target_secondary { "Editing secondary" } else { "Editing primary" }).size(10.5).color(pal_primary()));
        });
    });
    ui.add_space(8.0);

    if app.hex_editing {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if chip(ui, "Done", app.hex_buf.len() == 6 || app.hex_buf.len() == 8, true).clicked() {
                if let Some(c) = Color::from_hex(&app.hex_buf) {
                    app.set_color_edit(c);
                }
            }
            if chip(ui, "Cancel", false, true).clicked() {
                app.hex_editing = false;
            }
            if chip(ui, "Clear", false, true).clicked() {
                app.hex_buf.clear();
            }
        });
        ui.add_space(6.0);
        let digits = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F'];
        for row in 0..2 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for col in 0..8 {
                    let ch = digits[row * 8 + col];
                    if m3_small_button(ui, &ch.to_string(), BtnKind::Tonal, app.hex_buf.len() < 8).clicked() {
                        app.hex_buf.push(ch);
                    }
                }
            });
            ui.add_space(3.0);
        }
        hint_text(ui, "Enter 6 hex digits (RRGGBB) or 8 (RRGGBBAA).");
    } else {
        let hue = app.color_hue;
        let (_, sat, val) = current.to_hsv();
        let avail = ui.available_width().max(120.0);
        let sv_w = avail.min(360.0);
        let (sv_rect, sv_resp) = ui.allocate_exact_size(egui::vec2(sv_w, 170.0), egui::Sense::click_and_drag());
        let pure = Color::from_hsv(hue, 1.0, 1.0);
        let mut mesh = egui::epaint::Mesh::default();
        mesh.colored_vertex(sv_rect.left_top(), egui::Color32::WHITE);
        mesh.colored_vertex(sv_rect.right_top(), egui::Color32::from_rgb(pure.r, pure.g, pure.b));
        mesh.colored_vertex(sv_rect.left_bottom(), egui::Color32::from_rgb(0, 0, 0));
        mesh.colored_vertex(sv_rect.right_bottom(), egui::Color32::from_rgb(0, 0, 0));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        ui.painter().add(egui::Shape::mesh(mesh));
        ui.painter().rect_stroke(sv_rect, egui::CornerRadius::same(10), egui::Stroke::new(1.0_f32, pal_outline_var()), egui::StrokeKind::Inside);
        if sv_resp.clicked() || sv_resp.dragged() {
            if let Some(pos) = sv_resp.interact_pointer_pos() {
                let s = ((pos.x - sv_rect.min.x) / sv_rect.width()).clamp(0.0, 1.0);
                let v = (1.0 - (pos.y - sv_rect.min.y) / sv_rect.height()).clamp(0.0, 1.0);
                app.set_color_edit(Color::from_hsv(hue, s, v).with_alpha(current.a));
            }
        }
        let marker = egui::pos2(sv_rect.min.x + sat * sv_rect.width(), sv_rect.min.y + (1.0 - val) * sv_rect.height());
        ui.painter().circle_stroke(marker, 7.0, egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
        ui.painter().circle_stroke(marker, 8.5, egui::Stroke::new(1.0_f32, egui::Color32::from_black_alpha(180)));

        ui.add_space(8.0);
        let bar_w = avail.min(360.0);
        let (hue_rect, hue_resp) = ui.allocate_exact_size(egui::vec2(bar_w, 24.0), egui::Sense::click_and_drag());
        let segments = 72;
        for i in 0..segments {
            let t0 = i as f32 / segments as f32;
            let t1 = (i + 1) as f32 / segments as f32;
            let c = Color::from_hsv(t0 * 360.0, 1.0, 1.0);
            let r = egui::Rect::from_min_max(
                egui::pos2(hue_rect.min.x + hue_rect.width() * t0, hue_rect.min.y),
                egui::pos2(hue_rect.min.x + hue_rect.width() * t1 + 0.5, hue_rect.max.y),
            );
            ui.painter().rect_filled(r, 0.0, to_color32(c));
        }
        ui.painter().rect_stroke(hue_rect, egui::CornerRadius::same(6), egui::Stroke::new(1.0_f32, pal_outline_var()), egui::StrokeKind::Inside);
        if hue_resp.clicked() || hue_resp.dragged() {
            if let Some(pos) = hue_resp.interact_pointer_pos() {
                let t = ((pos.x - hue_rect.min.x) / hue_rect.width()).clamp(0.0, 1.0);
                let h = (t * 360.0).clamp(0.0, 359.9);
                app.color_hue = h;
                let s = sat.max(0.05);
                let v = val.max(0.05);
                app.set_color_edit(Color::from_hsv(h, s, v).with_alpha(current.a));
                app.color_hue = h;
            }
        }
        let hue_x = hue_rect.min.x + (hue / 360.0) * hue_rect.width();
        ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(hue_x, hue_rect.center().y), egui::vec2(5.0, hue_rect.height() + 2.0)), egui::CornerRadius::same(2), egui::Color32::WHITE);

        ui.add_space(8.0);
        let (alpha_rect, alpha_resp) = ui.allocate_exact_size(egui::vec2(bar_w, 24.0), egui::Sense::click_and_drag());
        paint_checker(ui.painter(), alpha_rect, 6.0);
        for i in 0..segments {
            let t0 = i as f32 / segments as f32;
            let t1 = (i + 1) as f32 / segments as f32;
            let a = (((t0 + t1) * 0.5) * 255.0).round() as u8;
            let c = egui::Color32::from_rgba_unmultiplied(current.r, current.g, current.b, a);
            let r = egui::Rect::from_min_max(
                egui::pos2(alpha_rect.min.x + alpha_rect.width() * t0, alpha_rect.min.y),
                egui::pos2(alpha_rect.min.x + alpha_rect.width() * t1 + 0.5, alpha_rect.max.y),
            );
            ui.painter().rect_filled(r, 0.0, c);
        }
        ui.painter().rect_stroke(alpha_rect, egui::CornerRadius::same(6), egui::Stroke::new(1.0_f32, pal_outline_var()), egui::StrokeKind::Inside);
        if alpha_resp.clicked() || alpha_resp.dragged() {
            if let Some(pos) = alpha_resp.interact_pointer_pos() {
                let t = ((pos.x - alpha_rect.min.x) / alpha_rect.width()).clamp(0.0, 1.0);
                app.color_edit.a = (t * 255.0).round() as u8;
            }
        }
        let ax = alpha_rect.min.x + (current.a as f32 / 255.0) * alpha_rect.width();
        ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(ax, alpha_rect.center().y), egui::vec2(5.0, alpha_rect.height() + 2.0)), egui::CornerRadius::same(2), egui::Color32::WHITE);

        ui.add_space(6.0);
        let mut rgb = [current.r as f32, current.g as f32, current.b as f32];
        let mut alpha = current.a as f32;
        let mut rgb_changed = false;
        rgb_changed |= m3_slider(ui, "Red", &mut rgb[0], 0.0, 255.0, ValFmt::Int, "");
        rgb_changed |= m3_slider(ui, "Green", &mut rgb[1], 0.0, 255.0, ValFmt::Int, "");
        rgb_changed |= m3_slider(ui, "Blue", &mut rgb[2], 0.0, 255.0, ValFmt::Int, "");
        rgb_changed |= m3_slider(ui, "Alpha", &mut alpha, 0.0, 255.0, ValFmt::Int, "");
        if rgb_changed {
            app.set_color_edit(Color::new(rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8, alpha.round() as u8));
        }
        ui.add_space(4.0);
        if chip(ui, "Hex input", false, true).clicked() {
            app.hex_buf = if current.a == 255 {
                format!("{:02X}{:02X}{:02X}", current.r, current.g, current.b)
            } else {
                format!("{:02X}{:02X}{:02X}{:02X}", current.r, current.g, current.b, current.a)
            };
            app.hex_editing = true;
        }
    }

    ui.add_space(6.0);
    let mut picked: Option<Color> = None;
    section_label(ui, "Recent");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for c in &app.recent_colors {
            if swatch_button(ui, *c, egui::vec2(26.0, 26.0), false, pal_outline_var()).clicked() {
                picked = Some(*c);
            }
        }
    });
    section_label(ui, &format!("Palette ({})", app.palette.len()));
    let palette = app.palette.clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (idx, c) in palette.iter().enumerate() {
            if swatch_button(ui, *c, egui::vec2(26.0, 26.0), app.palette_sel == Some(idx), if app.palette_sel == Some(idx) { pal_primary() } else { pal_outline_var() }).clicked() {
                app.palette_sel = Some(idx);
                picked = Some(*c);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if m3_small_button(ui, "Save color", BtnKind::Tonal, app.palette.len() < 48).clicked() {
            app.palette.push(current);
            app.palette_sel = Some(app.palette.len() - 1);
        }
        if let Some(idx) = app.palette_sel {
            if m3_small_button(ui, "Delete", BtnKind::Danger, true).clicked() {
                app.palette.remove(idx);
                app.palette_sel = None;
            }
            if m3_small_button(ui, "<", BtnKind::Outlined, idx > 0).clicked() {
                app.palette.swap(idx, idx - 1);
                app.palette_sel = Some(idx - 1);
            }
            if m3_small_button(ui, ">", BtnKind::Outlined, idx + 1 < app.palette.len()).clicked() {
                app.palette.swap(idx, idx + 1);
                app.palette_sel = Some(idx + 1);
            }
        }
    });
    if let Some(c) = picked {
        app.set_color_edit(c);
        app.palette_sel = palette.iter().position(|x| *x == c);
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(((ui.available_width()-8.0)*0.5).max(80.0), 36.0), 12.5).clicked() {
            app.close_dialog();
        }
        if m3_button_sized(ui, "Apply", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
            app.accept_color();
        }
    });
}

fn brush_dialog(ui: &mut egui::Ui, app: &mut App) {
    let cats: [(&str, &[BrushKind]); 6] = [
        ("Basic", &[BrushKind::Pen, BrushKind::Pencil, BrushKind::Marker, BrushKind::Brush]),
        ("Ink", &[BrushKind::Ink, BrushKind::Calligraphy]),
        ("Paint", &[BrushKind::Airbrush, BrushKind::Watercolor, BrushKind::Neon]),
        ("Dry", &[BrushKind::Chalk, BrushKind::Charcoal, BrushKind::Pastel]),
        ("Pixel", &[BrushKind::Pixel]),
        ("Tools", &[BrushKind::Eraser, BrushKind::Smudge, BrushKind::Blur]),
    ];
    let default_cat = match app.brush.category() {
        "Ink" => 1, "Paint" => 2, "Dry" => 3, "Pixel" => 4, "Tools" => 5, _ => 0,
    };
    let cat_id = ui.id().with("brush_cat");
    let mut cat = ui.data_mut(|d| d.get_temp::<usize>(cat_id)).unwrap_or(default_cat);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if chip(ui, "Search", app.brush_searching, true).clicked() {
            app.brush_searching = !app.brush_searching;
            if !app.brush_searching {
                app.brush_search.clear();
            }
        }
        if !app.brush_search.is_empty() && chip(ui, "Clear", false, true).clicked() {
            app.brush_search.clear();
        }
    });
    if app.brush_searching {
        ui.label(egui::RichText::new(format!("Filter: {}", app.brush_search)).size(12.0).color(pal_on_surf()));
        for row in ["abcdefghi", "jklmnopqr", "stuvwxyz0", "123456789"] {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for ch in row.chars() {
                    let label = ch.to_string();
                    if m3_small_button(ui, &label, BtnKind::Tonal, app.brush_search.len() < 24).clicked() {
                        app.brush_search.push(ch);
                    }
                }
                if m3_small_button(ui, "Del", BtnKind::Outlined, !app.brush_search.is_empty()).clicked() {
                    app.brush_search.pop();
                }
            });
        }
        ui.add_space(4.0);
    }
    let query = app.brush_search.trim().to_lowercase();
    let filtered: Vec<BrushKind> = if query.is_empty() {
        Vec::new()
    } else {
        BrushKind::ALL
            .iter()
            .copied()
            .filter(|k| {
                k.label().to_lowercase().contains(&query)
                    || k.tagline().to_lowercase().contains(&query)
                    || k.category().to_lowercase().contains(&query)
            })
            .collect()
    };
    if !app.recent_brushes.is_empty() {
        section_label(ui, "Recently used");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            let recent = app.recent_brushes.clone();
            for kind in recent {
                if chip(ui, kind.label(), app.brush == kind, true).clicked() {
                    app.select_brush_kind(kind);
                }
            }
        });
    }
    ui.add_space(6.0);
    if query.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for (i, (name, _)) in cats.iter().enumerate() {
                if chip(ui, name, cat == i, true).clicked() {
                    cat = i;
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(cat_id, cat));
    }
    ui.add_space(8.0);
    let list: Vec<BrushKind> = if query.is_empty() {
        cats[cat.min(cats.len() - 1)].1.to_vec()
    } else {
        filtered
    };
    let avail = ui.available_width().max(120.0);
    let bw = ((avail - 6.0) * 0.5).max(90.0);
    let mut picked: Option<BrushKind> = None;
    egui::Grid::new("brush_grid").num_columns(2).spacing(egui::vec2(6.0, 6.0)).show(ui, |ui| {
        for kind in list {
            let selected = app.brush == kind;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(bw, 52.0), egui::Sense::click());
            let p = ui.painter();
            let bg = if selected { pal_primary_cont() } else if resp.hovered() { pal_surf_high() } else { pal_surf_cont() };
            let border = if selected { pal_primary() } else { pal_outline_var() };
            p.rect_filled(rect, egui::CornerRadius::same(12), bg);
            p.rect_stroke(rect, egui::CornerRadius::same(12), egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
            let icon = if kind.is_eraser() { Icon::Eraser } else if kind == BrushKind::Smudge { Icon::Smudge } else if kind == BrushKind::Blur { Icon::Blur } else { Icon::Brush };
            draw_icon(p, icon, egui::pos2(rect.left() + 20.0, rect.center().y), 18.0, if selected { pal_on_primary_cont() } else { pal_on_surf_var() });
            p.text(egui::pos2(rect.left() + 40.0, rect.center().y - 7.0), egui::Align2::LEFT_CENTER, kind.label(), egui::FontId::proportional(12.5), if selected { pal_on_primary_cont() } else { pal_on_surf() });
            p.text(egui::pos2(rect.left() + 40.0, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, truncate(kind.tagline(), 18), egui::FontId::proportional(9.0), if selected { pal_on_primary_cont() } else { pal_on_surf_var() });
            let preview_x0 = rect.right() - 34.0;
            let stroke_col = if selected { pal_on_primary_cont() } else { pal_primary() };
            let sw = match kind {
                BrushKind::Pen | BrushKind::Ink | BrushKind::Calligraphy | BrushKind::Pixel => 2.0_f32,
                BrushKind::Marker | BrushKind::Brush | BrushKind::Airbrush | BrushKind::Watercolor | BrushKind::Neon => 5.0_f32,
                BrushKind::Chalk | BrushKind::Charcoal | BrushKind::Pastel => 4.0_f32,
                _ => 3.0_f32,
            };
            let a = egui::pos2(preview_x0, rect.center().y + 4.0);
            let m = egui::pos2(preview_x0 + 14.0, rect.center().y - 4.0);
            let b = egui::pos2(preview_x0 + 28.0, rect.center().y + 3.0);
            p.line_segment([a, m], egui::Stroke::new(sw, stroke_col));
            p.line_segment([m, b], egui::Stroke::new(sw, stroke_col));
            if resp.clicked() {
                picked = Some(kind);
            }
        }
    });
    if let Some(kind) = picked {
        app.select_brush_kind(kind);
    }

    section_label(ui, "Dynamics");
    card(ui, |ui| {
        let mut changed = false;
        changed |= m3_slider(ui, "Size", &mut app.brush_params.size, 1.0, 300.0, ValFmt::Int, " px");
        changed |= m3_slider(ui, "Opacity", &mut app.brush_params.opacity, 0.0, 1.0, ValFmt::Percent, "");
        changed |= m3_slider(ui, "Hardness", &mut app.brush_params.hardness, 0.0, 1.0, ValFmt::Decimal, "");
        changed |= m3_slider(ui, "Spacing", &mut app.brush_params.spacing, 0.01, 1.0, ValFmt::Decimal, "");
        changed |= m3_slider(ui, "Flow", &mut app.brush_params.flow, 0.0, 1.0, ValFmt::Decimal, "");
        changed |= m3_slider(ui, "Stabilizer", &mut app.brush_params.stabilizer, 0.0, 0.95, ValFmt::Percent, "");
        changed |= m3_slider(ui, "Grain", &mut app.brush_params.grain, 0.0, 1.0, ValFmt::Percent, "");
        ui.add_space(4.0);
        if chip(ui, "Pressure dynamics", app.brush_params.pressure, true).clicked() {
            app.brush_params.pressure = !app.brush_params.pressure;
            changed = true;
        }
        if changed {
            app.brush_params = app.brush_params.clamped();
            app.brush_cache.insert(app.brush, app.brush_params);
            app.rebuild_stroke_runtime();
        }
    });

    section_label(ui, "Symmetry");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            let mut new_sym = app.symmetry;
            let mut radial = app.radial_count.clamp(2, 12);
            if chip(ui, "Off", matches!(new_sym, Symmetry::None), true).clicked() { new_sym = Symmetry::None; }
            if chip(ui, "Vertical", matches!(new_sym, Symmetry::Vertical), true).clicked() { new_sym = Symmetry::Vertical; }
            if chip(ui, "Horizontal", matches!(new_sym, Symmetry::Horizontal), true).clicked() { new_sym = Symmetry::Horizontal; }
            if chip(ui, "Both", matches!(new_sym, Symmetry::Both), true).clicked() { new_sym = Symmetry::Both; }
            if chip(ui, "Radial", matches!(new_sym, Symmetry::Radial(_)), true).clicked() { new_sym = Symmetry::Radial(radial.max(2)); }
            if matches!(new_sym, Symmetry::Radial(_)) {
                let mut r = radial as f32;
                if m3_slider(ui, "Radial count", &mut r, 2.0, 12.0, ValFmt::Int, "") {
                    radial = (r.round() as u8).clamp(2, 12);
                    new_sym = Symmetry::Radial(radial);
                }
            }
            if new_sym != app.symmetry || radial != app.radial_count {
                app.symmetry = new_sym;
                app.radial_count = radial.max(2);
                app.rebuild_stroke_runtime();
            }
        });
    });
    ui.add_space(10.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn filters_dialog(ui: &mut egui::Ui, app: &mut App) {
    hint_text(ui, "Live preview on the active layer. Apply to keep, Cancel to revert.");
    ui.add_space(6.0);
    let all_cats = ["Color", "Focus", "Stylize", "Tone", "Effects"];
    let cat_id = ui.id().with("filter_cat");
    let default_cat = all_cats.iter().position(|c| *c == app.filter_kind.category()).unwrap_or(0);
    let mut cat = ui.data_mut(|d| d.get_temp::<usize>(cat_id)).unwrap_or(default_cat);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (i, name) in all_cats.iter().enumerate() {
            if chip(ui, name, cat == i, true).clicked() {
                cat = i;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(cat_id, cat));
    ui.add_space(8.0);

    let visible: Vec<FilterKind> = FilterKind::ALL
        .into_iter()
        .filter(|k| k.category() == all_cats[cat.min(all_cats.len() - 1)])
        .collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for k in &visible {
            if chip(ui, k.label(), app.filter_kind == *k, true).clicked() {
                app.filter_kind = *k;
                app.filter_params = k.params();
                app.preview_filter();
            }
        }
    });
    ui.add_space(8.0);

    card(ui, |ui| {
        let (a_min, a_max) = app.filter_kind.range_a();
        let label_a = app.filter_kind.label_a();
        let mut a_val = app.filter_params.a;
        if m3_slider(ui, label_a, &mut a_val, a_min, a_max, ValFmt::Decimal, "") {
            app.filter_params.a = a_val;
            if app.filter_kind == FilterKind::Posterize {
                app.filter_params.a = app.filter_params.a.round().clamp(2.0, 16.0);
            }
            app.preview_filter();
        }
        if app.filter_kind.has_b() {
            let (b_min, b_max) = app.filter_kind.range_b();
            let label_b = app.filter_kind.label_b();
            let mut b_val = app.filter_params.b;
            if m3_slider(ui, label_b, &mut b_val, b_min, b_max, ValFmt::Decimal, "") {
                app.filter_params.b = b_val;
                app.preview_filter();
            }
        }
        ui.add_space(4.0);
        if m3_small_button(ui, "Reset values", BtnKind::Outlined, true).clicked() {
            app.filter_params = app.filter_kind.params();
            app.preview_filter();
        }
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let half = ((ui.available_width() - 8.0) * 0.5).max(80.0);
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.filter_action = Some(DialogAction::Cancel);
        }
        if m3_button_sized(ui, "Apply", BtnKind::Filled, true, egui::vec2(ui.available_width(), 38.0), 12.5).clicked() {
            app.filter_action = Some(DialogAction::Apply);
        }
    });
}

fn new_canvas_dialog(ui: &mut egui::Ui, app: &mut App) {
    let mut nw = app.new_w.clamp(64, 4096);
    let mut nh = app.new_h.clamp(64, 4096);
    let mut bg = app.new_bg;
    let mut create = false;

    section_label(ui, "Format");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for (w, h, label) in [
                (1080u32, 1920u32, "Portrait"),
                (1920u32, 1080u32, "Landscape"),
                (2048u32, 2048u32, "Square"),
                (1600u32, 2560u32, "2:3 Tall"),
                (1280u32, 720u32, "16:9"),
                (1080u32, 1080u32, "Social"),
            ] {
                let selected = nw == w && nh == h;
                if chip(ui, label, selected, true).clicked() {
                    nw = w;
                    nh = h;
                }
            }
        });
        ui.add_space(8.0);
        let box_h = 132.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), box_h),
            egui::Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(rect, egui::CornerRadius::same(16), pal_surf_low());
        let avail = rect.shrink(12.0);
        let aspect = nw as f32 / nh.max(1) as f32;
        let mut pw = avail.width();
        let mut ph = pw / aspect;
        if ph > avail.height() {
            ph = avail.height();
            pw = ph * aspect;
        }
        let page = egui::Rect::from_center_size(rect.center(), egui::vec2(pw.max(12.0), ph.max(12.0)));
        p.rect_filled(page, egui::CornerRadius::same(8), egui::Color32::from_rgb(120, 128, 136));
        if let Some(color) = bg.fill() {
            p.rect_filled(page, egui::CornerRadius::same(8), to_color32(color));
        } else {
            paint_checker(p, page, 8.0);
        }
        p.rect_stroke(
            page,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.5_f32, pal_primary()),
            egui::StrokeKind::Inside,
        );
    });

    section_label(ui, "Canvas size");
    card(ui, |ui| {
        if stepper_slider(ui, "Width", &mut nw, 64, 4096, 64, "px") {}
        if stepper_slider(ui, "Height", &mut nh, 64, 4096, 64, "px") {}
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(format!("Output: {} x {} px", nw, nh))
                .size(11.0)
                .color(pal_on_surf_var()),
        );
    });

    section_label(ui, "Background");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            for b in CanvasBg::ALL {
                if bg_swatch(ui, b, bg == b).clicked() {
                    bg = b;
                }
            }
        });
    });
    ui.add_space(12.0);

    app.new_w = nw;
    app.new_h = nh;
    app.new_bg = bg;
    if m3_button_sized(
        ui,
        &format!("Create canvas  {} x {}", nw, nh),
        BtnKind::Filled,
        true,
        egui::vec2(ui.available_width(), 44.0),
        13.5,
    )
    .clicked()
    {
        create = true;
    }
    ui.add_space(4.0);
    if m3_button_sized(
        ui,
        "Cancel",
        BtnKind::Outlined,
        true,
        egui::vec2(ui.available_width(), 38.0),
        12.5,
    )
    .clicked()
    {
        app.close_dialog();
        return;
    }
    if create {
        app.create_project(nw, nh);
    }
}

fn canvas_setup_dialog(ui: &mut egui::Ui, app: &mut App) {
    let mut rw = app.resize_w.clamp(64, 8192);
    let mut rh = app.resize_h.clamp(64, 8192);
    section_label(ui, "Canvas size");
    card(ui, |ui| {
        hint_text(ui, &format!("Current: {} x {} px", app.canvas.width, app.canvas.height));
        ui.add_space(4.0);
        if stepper_slider(ui, "Width", &mut rw, 64, 8192, 64, "px") {}
        if stepper_slider(ui, "Height", &mut rh, 64, 8192, 64, "px") {}
        ui.add_space(6.0);
        if m3_button_sized(ui, "Apply Resize", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
            app.canvas_resize(rw, rh);
        }
        ui.add_space(4.0);
        hint_text(ui, "Resizing keeps the existing artwork anchored at the top left.");
    });
    app.resize_w = rw;
    app.resize_h = rh;

    section_label(ui, "Transform");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if m3_small_button(ui, "Rotate Left", BtnKind::Tonal, true).clicked() { app.canvas_rotate(false); }
            if m3_small_button(ui, "Rotate Right", BtnKind::Tonal, true).clicked() { app.canvas_rotate(true); }
            if m3_small_button(ui, "Flip H", BtnKind::Outlined, true).clicked() { app.canvas_flip(true); }
            if m3_small_button(ui, "Flip V", BtnKind::Outlined, true).clicked() { app.canvas_flip(false); }
            if m3_small_button(ui, "Trim Edges", BtnKind::Outlined, true).clicked() { app.canvas_trim(); }
        });
    });

    section_label(ui, "View");
    card(ui, |ui| {
        hint_text(ui, &format!("Zoom {:.0}%   Rotation {:.0} deg", app.view.zoom * 100.0, app.view.rotation.to_degrees()));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if m3_small_button(ui, "Fit / Reset", BtnKind::Tonal, true).clicked() { app.reset_view(); }
            if m3_small_button(ui, "Zoom In", BtnKind::Outlined, true).clicked() { app.zoom_by(1.25); }
            if m3_small_button(ui, "Zoom Out", BtnKind::Outlined, true).clicked() { app.zoom_by(0.8); }
            if m3_small_button(ui, "Rotate 90", BtnKind::Outlined, true).clicked() { app.rotate_view_90(); }
        });
    });
    ui.add_space(8.0);
    if m3_button_sized(ui, "New Canvas", BtnKind::Outlined, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.open_dialog(Dialog::Gallery);
        return;
    }
    ui.add_space(4.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn import_dialog(ui: &mut egui::Ui, app: &mut App) {
    card(ui, |ui| {
        hint_text(ui, "Copy PNG or JPEG files into the import folder, then tap Refresh.");
        ui.add_space(4.0);
        hint_text(ui, &format!("{}", app.import_dir.display()));
        ui.add_space(6.0);
        if m3_small_button(ui, "Refresh", BtnKind::Tonal, true).clicked() {
            app.refresh_imports();
        }
    });
    section_label(ui, &format!("Available images ({})", app.import_files.len()));
    if app.import_files.is_empty() {
        card(ui, |ui| {
            hint_text(ui, "No PNG or JPEG images found.");
        });
    } else {
        let names: Vec<String> = app.import_files.iter().map(|f| truncate(&f.name, 26)).collect();
        let mut chosen_layer: Option<usize> = None;
        let mut chosen_ref: Option<usize> = None;
        for (i, name) in names.iter().enumerate() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    let text_w = (ui.available_width() - 134.0).max(60.0);
                    ui.add_sized(
                        egui::vec2(text_w, 28.0),
                        egui::Label::new(egui::RichText::new(name).size(12.5).color(pal_on_surf())).truncate(),
                    );
                    if m3_small_button(ui, "Layer", BtnKind::Tonal, true).clicked() {
                        chosen_layer = Some(i);
                    }
                    if m3_small_button(ui, "Ref", BtnKind::Outlined, true).clicked() {
                        chosen_ref = Some(i);
                    }
                });
            });
            ui.add_space(4.0);
        }
        if let Some(i) = chosen_layer {
            app.import_as_layer(i);
            if app.dialog == Dialog::None {
                return;
            }
        }
        if let Some(i) = chosen_ref {
            app.load_reference_from_import(i);
            if app.dialog == Dialog::None {
                return;
            }
        }
    }
    ui.add_space(8.0);
    if m3_button_sized(ui, "Close", BtnKind::Outlined, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn export_dialog(ui: &mut egui::Ui, app: &mut App) {
    section_label(ui, "Format");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (fmt, label) in [(ExportFormat::Png, "PNG"), (ExportFormat::Jpeg, "JPEG")] {
            if chip(ui, label, app.export_format == fmt, true).clicked() {
                app.export_format = fmt;
            }
        }
    });
    ui.add_space(8.0);

    section_label(ui, "Dimensions");
    card(ui, |ui| {
        let mut pct = app.export_scale * 100.0;
        if m3_slider(ui, "Scale", &mut pct, 10.0, 200.0, ValFmt::Int, "%") {
            app.export_scale = (pct / 100.0).clamp(0.1, 2.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for p in [25u32, 50, 75, 100, 150, 200] {
                let selected = (app.export_scale * 100.0 - p as f32).abs() < 0.5;
                if chip(ui, &format!("{p}%"), selected, true).clicked() {
                    app.export_scale = p as f32 / 100.0;
                }
            }
        });
        let ow = ((app.canvas.width as f32 * app.export_scale).round() as u32).max(1);
        let oh = ((app.canvas.height as f32 * app.export_scale).round() as u32).max(1);
        ui.add_space(2.0);
        hint_text(
            ui,
            &format!(
                "Output: {ow} x {oh} px  (canvas {} x {})",
                app.canvas.width, app.canvas.height
            ),
        );
    });
    ui.add_space(8.0);

    section_label(ui, "Quality and background");
    card(ui, |ui| {
        if app.export_format == ExportFormat::Jpeg {
            let mut q = app.export_quality;
            if m3_slider(ui, "JPEG quality", &mut q, 40.0, 100.0, ValFmt::Int, "") {
                app.export_quality = q;
            }
        }
        if app.export_format == ExportFormat::Png {
            setting_toggle(
                ui,
                "Transparent background",
                "Keep the alpha channel in the PNG file",
                &mut app.export_transparent,
            );
            ui.add_space(5.0);
        }
        if app.export_format == ExportFormat::Jpeg || !app.export_transparent {
            hint_text(ui, "Flatten onto background color");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                for (col, label) in [
                    (Color::WHITE, "White"),
                    (Color::BLACK, "Black"),
                    (app.secondary, "Secondary"),
                ] {
                    if swatch_button(ui, col, egui::vec2(34.0, 34.0), app.export_background == col, pal_outline()).clicked() {
                        app.export_background = col;
                    }
                    ui.label(egui::RichText::new(label).size(10.0).color(pal_on_surf_var()));
                }
            });
        }
    });
    ui.add_space(8.0);

    section_label(ui, "Destination");
    card(ui, |ui| {
        hint_text(ui, &format!("Folder: {}", app.export_dir.display()));
        hint_text(
            ui,
            &format!(
                "File: Doodle_<project>_<timestamp>.{}",
                app.export_format.extension()
            ),
        );
    });
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let half = ((ui.available_width() - 8.0) * 0.5).max(80.0);
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.close_dialog();
        }
        if m3_button_sized(
            ui,
            &format!("Export {}", app.export_format.label()),
            BtnKind::Filled,
            true,
            egui::vec2(ui.available_width(), 38.0),
            12.5,
        )
        .clicked()
        {
            app.export_now();
        }
    });
}

fn selection_dialog(ui: &mut egui::Ui, app: &mut App) {
    let has_sel = app.canvas.selection.is_some();
    let clip_info = match &app.clipboard {
        Some(c) => format!("Clipboard: {} x {} px", c.width, c.height),
        None => "Clipboard is empty".to_string(),
    };
    card(ui, |ui| {
        ui.label(egui::RichText::new(if has_sel { "An area is selected" } else { "No active selection" }).size(14.0).strong().color(pal_on_surf()));
        ui.add_space(2.0);
        hint_text(ui, &clip_info);
    });
    ui.add_space(8.0);
    section_label(ui, "Selection mode");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (mode, label) in [
            (SelectionMode::Replace, "Replace"),
            (SelectionMode::Add, "Add"),
            (SelectionMode::Subtract, "Subtract"),
            (SelectionMode::Intersect, "Intersect"),
        ] {
            if chip(ui, label, app.selection_mode == mode, true).clicked() {
                app.selection_mode = mode;
            }
        }
    });
    hint_text(ui, "Choose a mode, then use Rect, Lasso or Magic Wand to refine the selection.");
    ui.add_space(6.0);
    section_label(ui, "Selection");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if m3_small_button(ui, "All", BtnKind::Tonal, true).clicked() { app.select_all(); }
        if m3_small_button(ui, "Deselect", BtnKind::Outlined, has_sel).clicked() { app.clear_selection(); }
        if m3_small_button(ui, "Invert", BtnKind::Outlined, true).clicked() { app.invert_selection(); }
        if m3_small_button(ui, "Fill Color", BtnKind::Outlined, has_sel).clicked() { app.fill_selection_with_primary(); }
        if m3_small_button(ui, "Delete", BtnKind::Danger, has_sel).clicked() { app.delete_selection(); }
        if m3_small_button(ui, "Clear Layer", BtnKind::Danger, true).clicked() { app.layer_clear(); }
    });
    section_label(ui, "Clipboard");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if m3_small_button(ui, "Copy", BtnKind::Tonal, has_sel).clicked() { app.copy_selection(); }
        if m3_small_button(ui, "Cut", BtnKind::Outlined, has_sel).clicked() { app.cut_selection(); }
        if m3_small_button(ui, "Paste", BtnKind::Filled, app.clipboard.is_some()).clicked() { app.paste_clipboard(); }
        if m3_small_button(ui, "Move Tool", BtnKind::Outlined, true).clicked() { app.select_tool(Tool::Move); }
    });
    ui.add_space(4.0);
    hint_text(ui, "After pasting, drag the canvas to position the selection, then Deselect.");
    ui.add_space(10.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn help_section(ui: &mut egui::Ui, title: &str, lines: &[&str]) {
    card(ui, |ui| {
        section_label(ui, title);
        for line in lines {
            hint_text(ui, line);
        }
    });
    ui.add_space(6.0);
}

fn help_dialog(ui: &mut egui::Ui, app: &mut App) {
    help_section(ui, "Home and canvases", &[
        "- My Gallery opens first: pick a recent artwork or start a new canvas.",
        "- Quick presets start a portrait, square or landscape canvas.",
        "- Project Manager opens, renames, duplicates, exports or deletes artwork.",
        "- Tap Home in the canvas top bar to return to your gallery.",
    ]);
    help_section(ui, "Canvas gestures", &[
        "- One finger uses the selected tool.",
        "- Two fingers: pinch zoom, twist rotate, drag pan.",
        "- Tap the Reset pill at top right to reset pan, zoom and rotation.",
        "- A second finger cancels the current stroke and transforms.",
        "- Two-finger tap undoes and three-finger tap redoes.",
        "- Back closes a dialog, returns Home from the canvas, or resets the view.",
    ]);
    help_section(ui, "Tools", &[
        "- 16 brushes, eraser, smudge and blur; bucket fill, gradient and picker.",
        "- Shapes: line, rectangle and ellipse; Vector keeps editable elements.",
        "- Text adds multi-line vector lettering; Move repositions a layer.",
        "- Select uses rectangle, lasso and magic wand with add/subtract modes.",
        "- Drag the bottom sliders for quick size and opacity edits.",
    ]);
    help_section(ui, "Layers, color and extras", &[
        "- Opacity, 18 blend modes, visibility, alpha lock and clipping.",
        "- Flip, merge down, merge visible and layer thumbnails.",
        "- Tap the color chips to open the HSV picker and palette.",
        "- More opens rulers, transforms, comic panels, materials, playback and import.",
    ]);
    help_section(ui, "Projects and export", &[
        "- Save, export PNG/JPEG, resize and trim from the Studio menu.",
        "- Filters preview live; Apply commits and Cancel reverts.",
        "- Saved artwork autosaves on pause and before project switches.",
    ]);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn setting_toggle(ui: &mut egui::Ui, label: &str, desc: &str, value: &mut bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(12), if resp.hovered() { pal_surf_high() } else { pal_surf_cont() });
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        pal_on_surf(),
    );
    p.text(
        egui::pos2(rect.left() + 14.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        desc,
        egui::FontId::proportional(9.5),
        pal_on_surf_var(),
    );
    let sw = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 52.0, rect.center().y - 11.0),
        egui::vec2(40.0, 22.0),
    );
    p.rect_filled(sw, egui::CornerRadius::same(11), if *value { pal_primary() } else { pal_outline_var() });
    let knob_cx = if *value { sw.right() - 11.0 } else { sw.left() + 11.0 };
    p.circle_filled(egui::pos2(knob_cx, sw.center().y), 8.0, if *value { pal_on_primary() } else { pal_on_surf() });
    if resp.clicked() {
        *value = !*value;
    }
}

fn ruler_dialog(ui: &mut egui::Ui, app: &mut App) {
    let cw = app.canvas.width as f32;
    let ch = app.canvas.height as f32;
    let max_r = cw.max(ch).max(64.0) * 0.9;

    section_label(ui, "Ruler type");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for kind in RulerKind::ALL {
            if chip(ui, kind.label(), app.ruler.kind == kind, true).clicked() {
                app.ruler.kind = kind;
                app.ruler_anchor = None;
            }
        }
    });
    ui.add_space(6.0);

    if !app.ruler.is_active() {
        hint_text(ui, "Choose a ruler to snap brush, eraser, smudge and blur strokes.");
        ui.add_space(10.0);
        if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
            app.close_dialog();
        }
        return;
    }

    card(ui, |ui| {
        if matches!(app.ruler.kind, RulerKind::Straight | RulerKind::Parallel | RulerKind::Ellipse) {
            m3_slider(ui, "Angle", &mut app.ruler.angle_deg, -180.0, 180.0, ValFmt::Int, " deg");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                for deg in [-45.0_f32, 0.0, 45.0, 90.0] {
                    let sel = (app.ruler.angle_deg - deg).abs() < 0.5;
                    if chip(ui, &format!("{deg:.0} deg"), sel, true).clicked() {
                        app.ruler.angle_deg = deg;
                    }
                }
            });
            ui.add_space(4.0);
        }

        if matches!(app.ruler.kind, RulerKind::Straight | RulerKind::Circle | RulerKind::Ellipse) {
            m3_slider(ui, "Center X", &mut app.ruler.center.0, 0.0, cw, ValFmt::Int, " px");
            m3_slider(ui, "Center Y", &mut app.ruler.center.1, 0.0, ch, ValFmt::Int, " px");
        }

        if matches!(app.ruler.kind, RulerKind::Circle | RulerKind::Ellipse) {
            let label = if app.ruler.kind == RulerKind::Circle { "Radius" } else { "Radius X" };
            m3_slider(ui, label, &mut app.ruler.radius_x, 16.0, max_r, ValFmt::Int, " px");
        }

        if app.ruler.kind == RulerKind::Ellipse {
            m3_slider(ui, "Radius Y", &mut app.ruler.radius_y, 16.0, max_r, ValFmt::Int, " px");
        }

        if app.ruler.kind == RulerKind::Parallel {
            hint_text(ui, "Every stroke snaps parallel to the guide line from where you touch down.");
        }
    });

    ui.add_space(8.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Center", BtnKind::Tonal, true, egui::vec2(half, 36.0), 12.5).clicked() {
            app.ruler.center_on(app.canvas.width, app.canvas.height);
        }
        if m3_button_sized(ui, "Reset", BtnKind::Outlined, true, egui::vec2(half, 36.0), 12.5).clicked() {
            app.ruler.reset_geometry(app.canvas.width, app.canvas.height);
        }
    });
    ui.add_space(6.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn text_dialog(ui: &mut egui::Ui, app: &mut App) {
    let cw = app.canvas.width as f32;
    let ch = app.canvas.height as f32;

    card(ui, |ui| {
        section_label(ui, "Text content");
        ui.add(
            egui::TextEdit::multiline(&mut app.text_buf)
                .desired_rows(2)
                .desired_width(ui.available_width())
                .hint_text("Type text here or use keypad below"),
        );
        ui.add_space(4.0);
        let rows: [&str; 4] = if app.text_upper {
            ["1234567890", "QWERTYUIOP", "ASDFGHJKL!", "ZXCVBNM.?,"]
        } else {
            ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm.?,"]
        };
        for row in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.5;
                let kw = ((ui.available_width() - 9.0 * 2.5) / 10.0).clamp(20.0, 34.0);
                for ch_key in row.chars() {
                    let lbl = ch_key.to_string();
                    if m3_button_sized(ui, &lbl, BtnKind::Tonal, true, egui::vec2(kw, 28.0), 11.0).clicked()
                        && app.text_buf.chars().count() < 120
                    {
                        app.text_buf.push(ch_key);
                    }
                }
            });
            ui.add_space(2.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            if chip(ui, if app.text_upper { "ABC" } else { "abc" }, app.text_upper, true).clicked() {
                app.text_upper = !app.text_upper;
            }
            if m3_small_button(ui, "Space", BtnKind::Outlined, true).clicked() && app.text_buf.chars().count() < 120 {
                app.text_buf.push(' ');
            }
            if m3_small_button(ui, "Line", BtnKind::Outlined, true).clicked() && app.text_buf.chars().count() < 120 {
                app.text_buf.push('\n');
            }
            if m3_small_button(ui, "Del", BtnKind::Outlined, !app.text_buf.is_empty()).clicked() {
                app.text_buf.pop();
            }
            if m3_small_button(ui, "Clear", BtnKind::Outlined, !app.text_buf.is_empty()).clicked() {
                app.text_buf.clear();
            }
        });
    });

    ui.add_space(6.0);
    card(ui, |ui| {
        section_label(ui, "Typography and placement");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            for align in TextAlign::ALL {
                if chip(ui, align.label(), app.text_opts.align == align, true).clicked() {
                    app.text_opts.align = align;
                }
            }
            let (sw_rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            paint_swatch(ui.painter(), sw_rect, app.primary, pal_outline(), 6);
        });
        m3_slider(ui, "Size", &mut app.text_opts.size, 12.0, 240.0, ValFmt::Int, " px");
        let mut weight_pct = app.text_opts.weight * 100.0;
        if m3_slider(ui, "Weight", &mut weight_pct, 3.0, 24.0, ValFmt::Decimal, "%") {
            app.text_opts.weight = weight_pct / 100.0;
        }
        m3_slider(ui, "Rotation", &mut app.text_opts.rotation_deg, -180.0, 180.0, ValFmt::Int, " deg");
        m3_slider(ui, "Opacity", &mut app.text_opts.opacity, 0.05, 1.0, ValFmt::Percent, "");
        m3_slider(ui, "Position X", &mut app.text_pos.0, 0.0, cw, ValFmt::Int, " px");
        m3_slider(ui, "Position Y", &mut app.text_pos.1, 0.0, ch, ValFmt::Int, " px");
    });

    ui.add_space(6.0);
    setting_toggle(ui, "New layer", "Create a separate layer for this text", &mut app.text_new_layer);
    ui.add_space(8.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Stamp Text", BtnKind::Filled, !app.text_buf.trim().is_empty(), egui::vec2(half, 38.0), 12.5).clicked() {
            app.stamp_text();
        }
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.close_dialog();
        }
    });
}

fn transform_dialog(ui: &mut egui::Ui, app: &mut App) {
    let hw = (app.canvas.width as f32 * 0.8).max(64.0);
    let hh = (app.canvas.height as f32 * 0.8).max(64.0);
    let mut dirty = false;

    card(ui, |ui| {
        section_label(ui, "Scale and rotation");
        let mut sx_pct = app.transform_params.scale_x * 100.0;
        let label_x = if app.transform_uniform { "Scale" } else { "Scale X" };
        if m3_slider(ui, label_x, &mut sx_pct, 10.0, 400.0, ValFmt::Int, "%") {
            let s = (sx_pct / 100.0).clamp(0.1, 4.0);
            app.transform_params.scale_x = s;
            if app.transform_uniform {
                app.transform_params.scale_y = s;
            }
            dirty = true;
        }
        if !app.transform_uniform {
            let mut sy_pct = app.transform_params.scale_y * 100.0;
            if m3_slider(ui, "Scale Y", &mut sy_pct, 10.0, 400.0, ValFmt::Int, "%") {
                app.transform_params.scale_y = (sy_pct / 100.0).clamp(0.1, 4.0);
                dirty = true;
            }
        }
        if m3_slider(ui, "Angle", &mut app.transform_params.angle_deg, -180.0, 180.0, ValFmt::Int, " deg") {
            dirty = true;
        }
        if m3_slider(ui, "Offset X", &mut app.transform_params.tx, -hw, hw, ValFmt::Int, " px") {
            dirty = true;
        }
        if m3_slider(ui, "Offset Y", &mut app.transform_params.ty, -hh, hh, ValFmt::Int, " px") {
            dirty = true;
        }
    });

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        if chip(ui, "Uniform", app.transform_uniform, true).clicked() {
            app.transform_uniform = !app.transform_uniform;
            if app.transform_uniform {
                app.transform_params.scale_y = app.transform_params.scale_x;
                dirty = true;
            }
        }
        if chip(ui, "Flip H", app.transform_params.flip_h, true).clicked() {
            app.transform_params.flip_h = !app.transform_params.flip_h;
            dirty = true;
        }
        if chip(ui, "Flip V", app.transform_params.flip_v, true).clicked() {
            app.transform_params.flip_v = !app.transform_params.flip_v;
            dirty = true;
        }
        if chip(ui, "-90 deg", false, true).clicked() {
            app.transform_params.angle_deg = (app.transform_params.angle_deg - 90.0).rem_euclid(360.0);
            if app.transform_params.angle_deg > 180.0 {
                app.transform_params.angle_deg -= 360.0;
            }
            dirty = true;
        }
        if chip(ui, "+90 deg", false, true).clicked() {
            app.transform_params.angle_deg = (app.transform_params.angle_deg + 90.0).rem_euclid(360.0);
            if app.transform_params.angle_deg > 180.0 {
                app.transform_params.angle_deg -= 360.0;
            }
            dirty = true;
        }
        if chip(ui, "Reset", false, !app.transform_params.is_identity()).clicked() {
            app.transform_params = TransformParams::default();
            dirty = true;
        }
    });

    if dirty {
        app.preview_transform();
    }

    ui.add_space(10.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Apply", BtnKind::Filled, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.apply_transform();
        }
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.cancel_transform();
        }
    });
}

fn panels_dialog(ui: &mut egui::Ui, app: &mut App) {
    section_label(ui, "Layout preset");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for layout in FrameLayout::ALL {
            if chip(ui, layout.label(), app.frame_opts.layout == layout, true).clicked() {
                app.frame_opts.layout = layout;
            }
        }
    });
    ui.add_space(6.0);
    card(ui, |ui| {
        section_label(ui, "Frame geometry");
        let max_m = (app.canvas.width.min(app.canvas.height) as f32 * 0.25).max(32.0);
        m3_slider(ui, "Outer margin", &mut app.frame_opts.margin, 0.0, max_m, ValFmt::Int, " px");
        m3_slider(ui, "Gutter width", &mut app.frame_opts.gutter, 0.0, max_m, ValFmt::Int, " px");
        m3_slider(ui, "Border thickness", &mut app.frame_opts.border_width, 1.0, 32.0, ValFmt::Int, " px");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (sw_rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
            paint_swatch(ui.painter(), sw_rect, app.primary, pal_outline(), 5);
            hint_text(ui, "Border uses the active primary color");
        });
    });
    ui.add_space(6.0);
    setting_toggle(ui, "Fill gutters white", "Opaque white outside panel borders", &mut app.frame_opts.fill_gutters);
    ui.add_space(5.0);
    setting_toggle(ui, "New layer", "Create a separate Panels layer", &mut app.frame_new_layer);
    ui.add_space(8.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Create Panels", BtnKind::Filled, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.apply_panels();
        }
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.close_dialog();
        }
    });
}

fn materials_dialog(ui: &mut egui::Ui, app: &mut App) {
    section_label(ui, "Material type");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for kind in MaterialKind::ALL {
            if chip(ui, kind.label(), app.material_opts.kind == kind, true).clicked() {
                app.material_opts.kind = kind;
            }
        }
    });
    ui.add_space(6.0);
    card(ui, |ui| {
        section_label(ui, "Parameters");
        m3_slider(ui, "Scale", &mut app.material_opts.scale, 6.0, 128.0, ValFmt::Int, " px");
        m3_slider(ui, "Density", &mut app.material_opts.density, 0.1, 0.9, ValFmt::Percent, "");
        if matches!(
            app.material_opts.kind,
            MaterialKind::Halftone
                | MaterialKind::Lines
                | MaterialKind::Crosshatch
                | MaterialKind::Checker
        ) {
            m3_slider(ui, "Angle", &mut app.material_opts.angle_deg, -180.0, 180.0, ValFmt::Int, " deg");
        }
        m3_slider(ui, "Opacity", &mut app.material_opts.opacity, 0.05, 1.0, ValFmt::Percent, "");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (sw_rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
            paint_swatch(ui.painter(), sw_rect, app.primary, pal_outline(), 5);
            hint_text(ui, "Uses primary color and active selection");
        });
    });
    ui.add_space(6.0);
    setting_toggle(ui, "New layer", "Place material on its own layer", &mut app.material_new_layer);
    ui.add_space(8.0);
    let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_button_sized(ui, "Insert Material", BtnKind::Filled, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.apply_material();
        }
        if m3_button_sized(ui, "Cancel", BtnKind::Outlined, true, egui::vec2(half, 38.0), 12.5).clicked() {
            app.close_dialog();
        }
    });
}

fn playback_dialog(ui: &mut egui::Ui, app: &mut App) {
    let total = app.playback.len();
    if app.playback_playing && total > 1 {
        let interval = (0.42 / app.playback_speed.clamp(0.5, 8.0)) as f64;
        if app.time - app.playback_last_tick >= interval {
            app.playback_last_tick = app.time;
            if app.playback_index + 1 < total {
                app.playback_index += 1;
            } else {
                app.playback_playing = false;
            }
        }
        ui.ctx().request_repaint();
    }

    let ctx = ui.ctx().clone();
    app.ensure_playback_tex(&ctx);

    card(ui, |ui| {
        let box_h = 220.0;
        let (frame_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), box_h), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(frame_rect, egui::CornerRadius::same(10), pal_surf_low());
        paint_checker(p, frame_rect.shrink(1.0), 8.0);
        if let (Some(tex), Some(frame)) = (app.playback_tex.as_ref(), app.playback.get(app.playback_index)) {
            let iw = frame.width.max(1) as f32;
            let ih = frame.height.max(1) as f32;
            let scale = ((frame_rect.width() - 8.0) / iw)
                .min((frame_rect.height() - 8.0) / ih)
                .max(1e-4);
            let draw_rect = egui::Rect::from_center_size(frame_rect.center(), egui::vec2(iw * scale, ih * scale));
            p.image(tex.id(), draw_rect, uv_rect(), egui::Color32::WHITE);
        } else {
            p.text(
                frame_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Draw something to record playback",
                egui::FontId::proportional(12.0),
                pal_on_surf_var(),
            );
        }
    });

    ui.add_space(6.0);
    if total > 1 {
        let mut pos = app.playback_index as f32;
        if m3_slider(ui, "Timeline", &mut pos, 0.0, (total - 1) as f32, ValFmt::Int, "") {
            app.playback_index = (pos.round() as usize).min(total - 1);
            app.playback_playing = false;
        }
    }
    hint_text(
        ui,
        &format!(
            "Frame {} of {}  /  {:.1} KB in memory",
            if total == 0 { 0 } else { app.playback_index + 1 },
            total,
            app.playback.bytes() as f32 / 1024.0
        ),
    );
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let play_label = if app.playback_playing { "Pause" } else { "Play" };
        if m3_small_button(ui, play_label, BtnKind::Filled, total > 1).clicked() {
            if !app.playback_playing && app.playback_index + 1 >= total {
                app.playback_index = 0;
            }
            app.playback_playing = !app.playback_playing;
            app.playback_last_tick = app.time;
        }
        if m3_small_button(ui, "Restart", BtnKind::Tonal, total > 0).clicked() {
            app.playback_index = 0;
            app.playback_playing = total > 1;
            app.playback_last_tick = app.time;
        }
        for sp in [1.0_f32, 2.0, 4.0] {
            if chip(ui, &format!("{sp:.0}x"), (app.playback_speed - sp).abs() < 0.1, true).clicked() {
                app.playback_speed = sp;
            }
        }
    });

    ui.add_space(8.0);
    if m3_button_sized(ui, "Done", BtnKind::Outlined, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}

fn settings_dialog(ui: &mut egui::Ui, app: &mut App) {
    section_label(ui, "Appearance");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::Oled] {
            if chip(ui, mode.label(), app.settings_theme == mode, true).clicked() {
                app.settings_theme = mode;
                app.save_user_settings();
            }
        }
    });
    ui.add_space(8.0);

    section_label(ui, "Touch and input");
    setting_toggle(ui, "Multi-touch gestures", "Two-finger pinch zoom, twist rotate and pan", &mut app.settings_multi_touch);
    ui.add_space(5.0);
    setting_toggle(ui, "Twist to rotate", "Rotation from two-finger twist (needs multi-touch)", &mut app.settings_rotation);
    ui.add_space(5.0);
    setting_toggle(ui, "Two-finger tap undo", "Quickly tap with two fingers to undo", &mut app.settings_two_finger_undo);
    ui.add_space(5.0);
    setting_toggle(ui, "Three-finger tap redo", "Quickly tap with three fingers to redo", &mut app.settings_three_finger_redo);
    ui.add_space(5.0);
    setting_toggle(ui, "Pressure sensitivity", "Stylus pressure scales brush size and opacity", &mut app.settings_pressure);
    ui.add_space(5.0);
    setting_toggle(ui, "Show brush cursor", "Outline the active brush size while drawing on canvas", &mut app.settings_show_cursor);
    ui.add_space(8.0);

    section_label(ui, "Canvas");
    setting_toggle(ui, "Grid overlay", "Draw a live grid over the canvas", &mut app.settings_grid);
    if app.settings_grid {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for step in [16_u32, 32, 64, 128, 256] {
                if chip(ui, &format!("{} px", step), app.settings_grid_step == step, true).clicked() {
                    app.settings_grid_step = step;
                }
            }
        });
    }
    ui.add_space(5.0);
    setting_toggle(ui, "Compact toolbar", "Shorter bottom tool dock for more canvas", &mut app.settings_compact);
    ui.add_space(8.0);

    section_label(ui, "Storage");
    setting_toggle(ui, "Autosave", "Save periodically while drawing and when the app backgrounds", &mut app.settings_autosave);
    ui.add_space(6.0);
    if m3_button_sized(ui, "Clear temp files and caches", BtnKind::Tonal, true, egui::vec2(ui.available_width(), 36.0), 12.0).clicked() {
        app.cleanup_caches();
    }
    ui.add_space(4.0);
    hint_text(ui, "Projects are saved transactionally; interrupted saves are recovered on launch.");
    ui.add_space(8.0);

    section_label(ui, "Other");
    if m3_button_sized(ui, "Reset all settings", BtnKind::Outlined, true, egui::vec2(ui.available_width(), 36.0), 12.0).clicked() {
        app.reset_settings();
    }
    ui.add_space(10.0);
    if m3_button_sized(ui, "Done", BtnKind::Filled, true, egui::vec2(ui.available_width(), 36.0), 12.5).clicked() {
        app.close_dialog();
    }
}
