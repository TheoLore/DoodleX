use doodle_core::blend::BlendMode;
use doodle_core::brush::{BrushKind, BrushParams, Symmetry};
use doodle_core::color::Color;
use doodle_core::filter::FilterKind;

use crate::input::TouchMode;
use crate::state::{
    App, CanvasTransform, Dialog, DialogAction, Tool, BOTTOM_H, GALLERY_PAGE_SIZE, TOP_H,
};

const PANEL: egui::Color32 = egui::Color32::from_rgb(27, 30, 38);
const PANEL2: egui::Color32 = egui::Color32::from_rgb(32, 35, 45);
const BTN_BG: egui::Color32 = egui::Color32::from_rgb(48, 52, 66);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(66, 133, 244);
const TEXT: egui::Color32 = egui::Color32::from_rgb(232, 236, 245);
const MUTED: egui::Color32 = egui::Color32::from_rgb(160, 168, 184);
const PREVIEW: egui::Color32 = egui::Color32::from_rgb(255, 228, 105);
const SELECTION: egui::Color32 = egui::Color32::from_rgb(120, 210, 255);

fn to_color32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgb(c.r, c.g, c.b)
}

fn paint_swatch(ui: &egui::Ui, rect: egui::Rect, color: Color, border: egui::Color32) {
    let p = ui.painter();
    p.rect_filled(
        rect,
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(215, 218, 224),
    );
    p.rect_filled(rect.shrink(2.0), egui::CornerRadius::same(3), to_color32(color));
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
}

fn swatch_button(
    ui: &mut egui::Ui,
    color: Color,
    size: egui::Vec2,
    selected: bool,
    border: egui::Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let b = if selected { egui::Color32::WHITE } else { border };
    paint_swatch(ui, rect, color, b);
    resp
}

fn small_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(12.0))
            .min_size(egui::vec2(0.0, 26.0)),
    )
}

pub fn show_ui(ctx: &egui::Context, app: &mut App) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = egui::Color32::from_rgb(18, 20, 26);
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = egui::Color32::from_rgb(15, 17, 22);
    ctx.set_visuals(visuals);

    top_panel(ctx, app);
    bottom_panel(ctx, app);
    central_overlay(ctx, app);
    toast(ctx, app);
    dialog_layer(ctx, app);
}

// ---------------------------------------------------------------------------
// Top bar
// ---------------------------------------------------------------------------

fn top_panel(ctx: &egui::Context, app: &mut App) {
    let frame = egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(egui::Margin::symmetric(5, 6));
    egui::TopBottomPanel::top("top_bar")
        .exact_height(TOP_H)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal_centered(|ui| {
                if small_btn(ui, "Menu").clicked() {
                    app.open_dialog(Dialog::Menu);
                }
                let undo_btn = egui::Button::new(egui::RichText::new("Undo").size(12.0))
                    .min_size(egui::vec2(0.0, 26.0));
                if ui.add_enabled(app.history.can_undo(), undo_btn).clicked() {
                    app.undo();
                }
                let redo_btn = egui::Button::new(egui::RichText::new("Redo").size(12.0))
                    .min_size(egui::vec2(0.0, 26.0));
                if ui.add_enabled(app.history.can_redo(), redo_btn).clicked() {
                    app.redo();
                }
                if small_btn(ui, "Fit").clicked() {
                    app.reset_view();
                }
                if small_btn(ui, "Layers").clicked() {
                    app.open_dialog(Dialog::Layers);
                }
                if small_btn(ui, "Filter").clicked() {
                    app.open_dialog(Dialog::Filters);
                }
                if small_btn(ui, "Save").clicked() {
                    app.save_now(true);
                }
                let p = app.primary;
                let p_selected = !app.color_target_secondary;
                if swatch_button(ui, p, egui::vec2(24.0, 24.0), p_selected, MUTED).clicked() {
                    app.color_target_secondary = false;
                    app.open_dialog(Dialog::Color);
                }
                let s = app.secondary;
                if swatch_button(ui, s, egui::vec2(24.0, 24.0), !p_selected, MUTED).clicked() {
                    app.color_target_secondary = true;
                    app.open_dialog(Dialog::Color);
                }
            });
        });
}

// ---------------------------------------------------------------------------
// Bottom panel
// ---------------------------------------------------------------------------

fn bottom_panel(ctx: &egui::Context, app: &mut App) {
    let frame = egui::Frame::NONE
        .fill(PANEL2)
        .inner_margin(egui::Margin::symmetric(5, 5));
    egui::TopBottomPanel::bottom("bottom_bar")
        .exact_height(BOTTOM_H)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| {
            let avail = ui.available_width();
            let gap = 4.0f32;
            let bw = ((avail - gap * 6.0) / 7.0).max(28.0);
            let mut chosen: Option<Tool> = None;
            egui::Grid::new("tool_grid")
                .num_columns(7)
                .spacing(egui::vec2(gap, 4.0))
                .show(ui, |ui| {
                    for (i, tool) in Tool::ALL.iter().enumerate() {
                        let selected = app.tool == *tool;
                        let fill = if selected { ACCENT } else { BTN_BG };
                        let color = if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(214, 219, 230)
                        };
                        let btn = egui::Button::new(
                            egui::RichText::new(tool.label()).size(11.0).color(color),
                        )
                        .fill(fill)
                        .corner_radius(egui::CornerRadius::same(5))
                        .min_size(egui::vec2(bw, 28.0));
                        if ui.add(btn).clicked() {
                            chosen = Some(*tool);
                        }
                        if (i + 1) % 7 == 0 {
                            ui.end_row();
                        }
                    }
                });
            if let Some(t) = chosen {
                app.select_tool(t);
            }
            ui.add_space(3.0);
            let max_h = ui.available_height().max(10.0);
            egui::ScrollArea::vertical()
                .id_salt("ctx_scroll")
                .max_height(max_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().slider_width = 92.0;
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 3.0);
                    context_ui(ui, app);
                });
        });
}

fn selection_actions(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Select All").clicked() {
            app.select_all();
        }
        if ui.button("Deselect").clicked() {
            app.clear_selection();
        }
        if ui.button("Invert").clicked() {
            app.invert_selection();
        }
        if ui.button("Fill").clicked() {
            app.fill_selection_with_primary();
        }
        if ui.button("Delete").clicked() {
            app.delete_selection();
        }
        if ui.button("Clear Layer").clicked() {
            app.layer_clear();
        }
    });
}

fn context_ui(ui: &mut egui::Ui, app: &mut App) {
    if app.tool.brush_kind().is_some() {
        ui.horizontal(|ui| {
            let p = app.primary;
            if swatch_button(ui, p, egui::vec2(26.0, 24.0), false, MUTED).clicked() {
                app.color_target_secondary = false;
                app.open_dialog(Dialog::Color);
            }
            let blabel = format!("{} Settings", app.brush.label());
            if ui
                .add(egui::Button::new(egui::RichText::new(blabel).size(12.0)))
                .clicked()
            {
                app.open_dialog(Dialog::Brush);
            }
            let slabel = match app.symmetry {
                Symmetry::None => "Symmetry: Off",
                Symmetry::Vertical => "Symmetry: Vertical",
                Symmetry::Horizontal => "Symmetry: Horizontal",
                Symmetry::Both => "Symmetry: Both",
                Symmetry::Radial(_) => "Symmetry: Radial",
            };
            if ui
                .add(egui::Button::new(egui::RichText::new(slabel).size(12.0)))
                .clicked()
            {
                app.open_dialog(Dialog::Brush);
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Size").size(11.0).color(MUTED));
            if ui
                .add(egui::Slider::new(&mut app.brush_params.size, 1.0..=200.0).fixed_decimals(0))
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
            ui.label(egui::RichText::new("Opacity").size(11.0).color(MUTED));
            if ui
                .add(egui::Slider::new(&mut app.brush_params.opacity, 0.0..=1.0).fixed_decimals(2))
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Hard").size(11.0).color(MUTED));
            if ui
                .add(egui::Slider::new(&mut app.brush_params.hardness, 0.0..=1.0).fixed_decimals(2))
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
            ui.label(egui::RichText::new("Flow").size(11.0).color(MUTED));
            if ui
                .add(egui::Slider::new(&mut app.brush_params.flow, 0.0..=1.0).fixed_decimals(2))
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Stab").size(11.0).color(MUTED));
            if ui
                .add(
                    egui::Slider::new(&mut app.brush_params.stabilizer, 0.0..=0.95)
                        .fixed_decimals(2),
                )
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
            if ui
                .checkbox(&mut app.brush_params.pressure, "Pressure")
                .changed()
            {
                app.rebuild_stroke_runtime();
            }
            let mut grain_on = app.brush_params.grain > 0.0;
            if ui.checkbox(&mut grain_on, "Grain").changed() {
                app.brush_params.grain = if grain_on { 0.6 } else { 0.0 };
                app.rebuild_stroke_runtime();
            }
        });
        return;
    }

    match app.tool {
        Tool::Bucket => {
            ui.horizontal(|ui| {
                let p = app.primary;
                if swatch_button(ui, p, egui::vec2(26.0, 24.0), false, MUTED).clicked() {
                    app.color_target_secondary = false;
                    app.open_dialog(Dialog::Color);
                }
                ui.label(egui::RichText::new("Tolerance").size(11.0).color(MUTED));
                let mut tol = app.fill_opts.tolerance as i32;
                if ui.add(egui::Slider::new(&mut tol, 0..=255)).changed() {
                    app.fill_opts.tolerance = tol.clamp(0, 255) as u8;
                }
                ui.label(egui::RichText::new("Opacity").size(11.0).color(MUTED));
                let _ = ui.add(
                    egui::Slider::new(&mut app.fill_opts.opacity, 0.0..=1.0).fixed_decimals(2),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.fill_opts.contiguous, "Contiguous");
                ui.checkbox(&mut app.fill_opts.sample_all_layers, "Sample all");
                ui.checkbox(&mut app.fill_opts.alpha_lock, "Lock alpha");
            });
        }
        Tool::Gradient => {
            ui.horizontal(|ui| {
                let p = app.primary;
                if swatch_button(ui, p, egui::vec2(26.0, 24.0), false, MUTED).clicked() {
                    app.color_target_secondary = false;
                    app.open_dialog(Dialog::Color);
                }
                ui.label("A");
                let s = app.secondary;
                if swatch_button(ui, s, egui::vec2(26.0, 24.0), false, MUTED).clicked() {
                    app.color_target_secondary = true;
                    app.open_dialog(Dialog::Color);
                }
                ui.label("B");
                let _ = ui.selectable_value(&mut app.gradient_radial, false, "Linear");
                let _ = ui.selectable_value(&mut app.gradient_radial, true, "Radial");
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Opacity").size(11.0).color(MUTED));
                let _ = ui.add(
                    egui::Slider::new(&mut app.gradient_opacity, 0.05..=1.0).fixed_decimals(2),
                );
                ui.label(
                    egui::RichText::new("Drag from A to B on the canvas")
                        .size(11.0)
                        .color(MUTED),
                );
            });
        }
        Tool::Eyedropper => {
            ui.horizontal(|ui| {
                let p = app.primary;
                let _ = swatch_button(ui, p, egui::vec2(26.0, 24.0), false, MUTED);
                ui.label(format!("Pick a color on the canvas ({})", p.to_hex()));
            });
            ui.checkbox(&mut app.pick_sample_all, "Sample all layers");
        }
        Tool::SelectRect | Tool::SelectLasso => {
            selection_actions(ui, app);
            ui.label(
                egui::RichText::new("Drag on the canvas to make a selection")
                    .size(11.0)
                    .color(MUTED),
            );
        }
        Tool::MagicWand => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Tolerance").size(11.0).color(MUTED));
                let mut tol = app.fill_opts.tolerance as i32;
                if ui.add(egui::Slider::new(&mut tol, 0..=255)).changed() {
                    app.fill_opts.tolerance = tol.clamp(0, 255) as u8;
                }
                ui.checkbox(&mut app.fill_opts.contiguous, "Contiguous");
                ui.checkbox(&mut app.fill_opts.sample_all_layers, "Sample all");
            });
            selection_actions(ui, app);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Central canvas overlays
// ---------------------------------------------------------------------------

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
        p.line_segment(
            [screen[n - 1], screen[0]],
            egui::Stroke::new(width, color),
        );
    }
}

fn central_overlay(ctx: &egui::Context, app: &App) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let clip = ui.max_rect();
            let p = ui.painter_at(clip);
            let t = app.transform();

            if let Some(sel) = app.canvas.selection.as_ref() {
                if sel.outline.len() >= 2 {
                    draw_canvas_path(&p, &t, &sel.outline, true, SELECTION, 1.6);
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
                        0.0,
                        egui::Stroke::new(1.6, PREVIEW),
                        egui::StrokeKind::Inside,
                    );
                }
                TouchMode::Lasso { points, .. } => {
                    draw_canvas_path(&p, &t, points, true, PREVIEW, 1.6);
                }
                TouchMode::Gradient { start, current, .. } => {
                    let a = t.canvas_to_screen_pt(*start);
                    let b = t.canvas_to_screen_pt(*current);
                    let pa = egui::pos2(a[0], a[1]);
                    let pb = egui::pos2(b[0], b[1]);
                    p.line_segment([pa, pb], egui::Stroke::new(1.6, PREVIEW));
                    p.circle_filled(pa, 4.0, PREVIEW);
                    p.circle_stroke(pb, 7.0, egui::Stroke::new(1.6, PREVIEW));
                    p.circle_filled(pb, 2.5, PREVIEW);
                }
                _ => {}
            }

            if app.tool.brush_kind().is_some() && app.symmetry != Symmetry::None {
                let w = app.canvas.width as f32;
                let h = app.canvas.height as f32;
                let guide = egui::Color32::from_rgba_unmultiplied(110, 185, 255, 175);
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
                    p.circle_stroke(pc, 12.0, egui::Stroke::new(1.2, guide));
                    p.circle_filled(pc, 3.0, guide);
                }
            }
        });
}

fn toast(ctx: &egui::Context, app: &App) {
    if app.status.is_empty() || app.time - app.status_time > 4.0 {
        return;
    }
    egui::Area::new(egui::Id::new("status_toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, TOP_H + 10.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_black_alpha(215))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .corner_radius(egui::CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(app.status.as_str())
                            .color(egui::Color32::WHITE)
                            .size(13.0),
                    );
                });
        });
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

fn dialog_layer(ctx: &egui::Context, app: &mut App) {
    if app.dialog == Dialog::None {
        return;
    }
    let frame = egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(egui::Margin::same(12))
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(egui::Stroke::new(
            1.0,
            egui::Color32::from_rgb(72, 80, 102),
        ));
    let opened = app.dialog;
    let resp = egui::Modal::new(egui::Id::new("doodlex_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            dialog_body(ui, app);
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

fn dialog_body(ui: &mut egui::Ui, app: &mut App) {
    let dialog = app.dialog;
    let w = (app.screen_pt[0] - 48.0).clamp(270.0, 380.0);
    ui.set_width(w);
    let max_h = (app.screen_pt[1] - 130.0).clamp(180.0, 620.0);
    egui::ScrollArea::vertical()
        .id_salt("dialog_scroll")
        .max_height(max_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            match dialog {
                Dialog::Menu => menu_dialog(ui, app),
                Dialog::Gallery => gallery_dialog(ui, app),
                Dialog::Layers => layers_dialog(ui, app),
                Dialog::Color => color_dialog(ui, app),
                Dialog::Brush => brush_dialog(ui, app),
                Dialog::Filters => filters_dialog(ui, app),
                Dialog::CanvasSetup => canvas_setup_dialog(ui, app),
                Dialog::Import => import_dialog(ui, app),
                Dialog::Help => help_dialog(ui, app),
                Dialog::None => {}
            }
        });
}

fn menu_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("DoodleX");
    ui.label(
        egui::RichText::new(format!("Project: {}", app.project_id))
            .size(12.0)
            .color(MUTED),
    );
    ui.separator();
    let full_w = ui.available_width();
    if ui
        .add_sized(
            egui::vec2(full_w, 34.0),
            egui::Button::new(egui::RichText::new("Save Project").strong()),
        )
        .clicked()
    {
        app.close_dialog();
        app.save_now(true);
    }
    ui.horizontal(|ui| {
        if ui.button("Export PNG").clicked() {
            app.close_dialog();
            app.export_image(false);
        }
        if ui.button("Export JPEG").clicked() {
            app.close_dialog();
            app.export_image(true);
        }
    });
    ui.separator();
    if ui.button("Filters...").clicked() {
        app.open_dialog(Dialog::Filters);
    }
    if ui.button("Gallery & New Project...").clicked() {
        app.open_dialog(Dialog::Gallery);
    }
    if ui.button("Canvas Setup & View...").clicked() {
        app.open_dialog(Dialog::CanvasSetup);
    }
    if ui.button("Import Image...").clicked() {
        app.open_dialog(Dialog::Import);
    }
    if ui.button("Help / Gestures").clicked() {
        app.open_dialog(Dialog::Help);
    }
    ui.separator();
    if ui.button("Resume Drawing").clicked() {
        app.close_dialog();
    }
}

enum GalleryAction {
    Open(String),
    AskDelete(String),
    ConfirmDelete(String),
    CancelConfirm,
}

fn gallery_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Gallery & New Project");
    ui.label(
        egui::RichText::new("New canvas")
            .strong()
            .size(13.0),
    );
    let mut nw = app.new_w.clamp(64, 4096) as i32;
    let mut nh = app.new_h.clamp(64, 4096) as i32;
    ui.horizontal_wrapped(|ui| {
        for (w, h, label) in [
            (1080i32, 1920i32, "Portrait"),
            (1920, 1080, "Landscape"),
            (2048, 2048, "Square"),
            (1600, 2560, "2:3 Tall"),
            (1280, 720, "16:9"),
        ] {
            if ui.small_button(label).clicked() {
                nw = w;
                nh = h;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Width");
        let _ = ui.add(
            egui::Slider::new(&mut nw, 64..=4096)
                .fixed_decimals(0)
                .show_value(true),
        );
        ui.label("Height");
        let _ = ui.add(
            egui::Slider::new(&mut nh, 64..=4096)
                .fixed_decimals(0)
                .show_value(true),
        );
    });
    app.new_w = nw.clamp(64, 4096) as u32;
    app.new_h = nh.clamp(64, 4096) as u32;
    let (cw, ch) = (app.new_w, app.new_h);
    let full_w = ui.available_width();
    if ui
        .add_sized(
            egui::vec2(full_w, 34.0),
            egui::Button::new(
                egui::RichText::new(format!("Create New Canvas ({} x {})", cw, ch)).strong(),
            ),
        )
        .clicked()
    {
        app.create_project(cw, ch);
        return;
    }

    ui.separator();
    ui.label(
        egui::RichText::new(format!("Saved projects ({})", app.gallery.len()))
            .strong()
            .size(13.0),
    );
    let pages = app.gallery_pages();
    if pages > 1 {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(app.gallery_page > 0, egui::Button::new("Prev"))
                .clicked()
            {
                app.gallery_page = app.gallery_page.saturating_sub(1);
            }
            ui.label(format!("Page {}/{}", app.gallery_page + 1, pages));
            if ui
                .add_enabled(app.gallery_page + 1 < pages, egui::Button::new("Next"))
                .clicked()
            {
                app.gallery_page = (app.gallery_page + 1).min(pages - 1);
            }
        });
    }

    if app.gallery.is_empty() {
        ui.label(
            egui::RichText::new("No saved projects yet.")
                .size(12.0)
                .color(MUTED),
        );
    }
    let start = app.gallery_page * GALLERY_PAGE_SIZE;
    let end = (start + GALLERY_PAGE_SIZE).min(app.gallery.len());
    let mut action: Option<GalleryAction> = None;
    for idx in start..end {
        let ctx = ui.ctx().clone();
        app.ensure_gallery_thumb(&ctx, idx);
        let id = app.gallery[idx].info.id.clone();
        let dims = format!(
            "{} x {}  {} layers",
            app.gallery[idx].info.meta.width,
            app.gallery[idx].info.meta.height,
            app.gallery[idx].info.meta.layers.len()
        );
        let is_current = id == app.project_id;
        let confirming = app.confirm_delete.as_deref() == Some(id.as_str());
        ui.horizontal(|ui| {
            if let Some(tex) = app.gallery[idx].thumb.as_ref() {
                let _ = ui.add(
                    egui::Image::new(tex)
                        .fit_to_exact_size(egui::vec2(74.0, 56.0))
                        .maintain_aspect_ratio(false),
                );
            } else {
                let (r, _) = ui.allocate_exact_size(
                    egui::vec2(74.0, 56.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(
                    r,
                    egui::CornerRadius::same(4),
                    egui::Color32::from_rgb(58, 62, 78),
                );
            }
            ui.vertical(|ui| {
                let title = if is_current {
                    format!("{} (open)", id)
                } else {
                    id.clone()
                };
                ui.label(egui::RichText::new(title).strong().size(12.0));
                ui.label(egui::RichText::new(dims).size(11.0).color(MUTED));
                ui.horizontal(|ui| {
                    if confirming {
                        if ui
                            .button(
                                egui::RichText::new("Confirm")
                                    .color(egui::Color32::from_rgb(255, 130, 130)),
                            )
                            .clicked()
                        {
                            action = Some(GalleryAction::ConfirmDelete(id.clone()));
                        }
                        if ui.button("Cancel").clicked() {
                            action = Some(GalleryAction::CancelConfirm);
                        }
                    } else {
                        if ui.button("Open").clicked() {
                            action = Some(GalleryAction::Open(id.clone()));
                        }
                        if ui.button("Delete").clicked() {
                            action = Some(GalleryAction::AskDelete(id.clone()));
                        }
                    }
                });
            });
        });
        ui.separator();
    }
    match action {
        Some(GalleryAction::Open(id)) => {
            app.confirm_delete = None;
            app.open_project(id);
        }
        Some(GalleryAction::AskDelete(id)) => {
            app.confirm_delete = Some(id);
        }
        Some(GalleryAction::ConfirmDelete(id)) => {
            app.delete_gallery_project(&id);
        }
        Some(GalleryAction::CancelConfirm) => {
            app.confirm_delete = None;
        }
        None => {}
    }

    ui.add_space(4.0);
    if ui.button("Close").clicked() {
        app.close_dialog();
    }
}

fn layers_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Layers");
    let len = app.canvas.layers.len();
    let active = app.canvas.active.min(len.saturating_sub(1));
    let mut select: Option<usize> = None;
    let mut vis_toggle: Option<(u64, bool)> = None;
    for idx in (0..len).rev() {
        let layer = &app.canvas.layers[idx];
        let id = layer.id;
        let name = layer.name.clone();
        let visible = layer.visible;
        let alpha_locked = layer.alpha_locked;
        let clipping = layer.clipping;
        let active_row = idx == active;
        ui.horizontal(|ui| {
            let prefix = if active_row { "> " } else { "  " };
            let mut text = format!("{}{}", prefix, name);
            if alpha_locked {
                text.push_str(" [A]");
            }
            if clipping {
                text.push_str(" [Clip]");
            }
            if ui
                .selectable_label(active_row, egui::RichText::new(text).size(12.0))
                .clicked()
            {
                select = Some(idx);
            }
            let vis_label = if visible { "shown" } else { "hidden" };
            if ui.small_button(vis_label).clicked() {
                vis_toggle = Some((id, !visible));
            }
        });
    }
    if let Some(idx) = select {
        app.canvas.active = idx.min(app.canvas.layers.len().saturating_sub(1));
        app.mark_dirty();
    }
    if let Some((id, new_vis)) = vis_toggle {
        app.modify_layer(id, |l| l.visible = new_vis);
    }

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Add").clicked() {
            app.layer_add();
        }
        if ui.button("Duplicate").clicked() {
            app.layer_duplicate();
        }
        if ui.button("Up").clicked() {
            app.layer_move_up();
        }
        if ui.button("Down").clicked() {
            app.layer_move_down();
        }
        if ui.button("Merge Down").clicked() {
            app.layer_merge_down();
        }
        if ui.button("Clear").clicked() {
            app.layer_clear();
        }
        let can_delete = app.canvas.layers.len() > 1;
        if ui.add_enabled(can_delete, egui::Button::new("Delete")).clicked() {
            app.layer_delete();
        }
    });

    ui.separator();
    let len_now = app.canvas.layers.len();
    let active_now = app.canvas.active.min(len_now.saturating_sub(1));
    let layer = &app.canvas.layers[active_now];
    let id = layer.id;
    let name = layer.name.clone();
    let mut opacity = layer.opacity;
    let mut blend = layer.blend;
    let mut visible = layer.visible;
    let mut alpha_locked = layer.alpha_locked;
    let mut clipping = layer.clipping;
    ui.label(
        egui::RichText::new(format!("Active layer: {}", name))
            .strong()
            .size(12.0),
    );
    ui.horizontal(|ui| {
        ui.label("Opacity");
        if ui
            .add(egui::Slider::new(&mut opacity, 0.0..=1.0).fixed_decimals(2))
            .changed()
        {
            app.modify_layer(id, |l| l.opacity = opacity.clamp(0.0, 1.0));
        }
    });
    ui.horizontal(|ui| {
        ui.label("Blend");
        let mut new_blend: Option<BlendMode> = None;
        egui::ComboBox::from_id_salt("layer_blend")
            .selected_text(blend.label())
            .width(170.0)
            .show_ui(ui, |ui| {
                for m in BlendMode::ALL {
                    if ui.selectable_label(m == blend, m.label()).clicked() {
                        new_blend = Some(m);
                        ui.close_menu();
                    }
                }
            });
        if let Some(m) = new_blend {
            app.modify_layer(id, |l| l.blend = m);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut visible, "Visible").changed() {
            app.modify_layer(id, |l| l.visible = visible);
        }
        if ui.checkbox(&mut alpha_locked, "Lock Alpha").changed() {
            app.modify_layer(id, |l| l.alpha_locked = alpha_locked);
        }
        if ui.checkbox(&mut clipping, "Clipping").changed() {
            app.modify_layer(id, |l| l.clipping = clipping);
        }
    });
    ui.label(
        egui::RichText::new("Clipping masks the layer to the alpha of the layer below.")
            .size(11.0)
            .color(MUTED),
    );
    ui.separator();
    if ui.button("Done").clicked() {
        app.close_dialog();
    }
}

fn color_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Color");
    ui.horizontal(|ui| {
        if ui
            .selectable_label(!app.color_target_secondary, "Primary")
            .clicked()
        {
            app.color_target_secondary = false;
            app.sync_color_from_target();
        }
        if ui
            .selectable_label(app.color_target_secondary, "Secondary")
            .clicked()
        {
            app.color_target_secondary = true;
            app.sync_color_from_target();
        }
    });

    let hue = app.color_hsv[0];
    let mut new_s = app.color_hsv[1];
    let mut new_v = app.color_hsv[2];
    let avail = ui.available_width();
    let sv_w = avail.min(320.0).max(120.0);
    let (sv_rect, sv_resp) =
        ui.allocate_exact_size(egui::vec2(sv_w, 150.0), egui::Sense::click_and_drag());
    let pure = Color::from_hsv(hue, 1.0, 1.0);
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(sv_rect.left_top(), egui::Color32::WHITE);
    mesh.colored_vertex(
        sv_rect.right_top(),
        egui::Color32::from_rgb(pure.r, pure.g, pure.b),
    );
    mesh.colored_vertex(
        sv_rect.left_bottom(),
        egui::Color32::from_rgb(0, 0, 0),
    );
    mesh.colored_vertex(
        sv_rect.right_bottom(),
        egui::Color32::from_rgb(0, 0, 0),
    );
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
    if sv_resp.clicked() || sv_resp.dragged() {
        if let Some(pos) = sv_resp.interact_pointer_pos() {
            new_s = ((pos.x - sv_rect.min.x) / sv_rect.width()).clamp(0.0, 1.0);
            new_v = (1.0 - (pos.y - sv_rect.min.y) / sv_rect.height()).clamp(0.0, 1.0);
        }
    }
    app.color_hsv[1] = new_s;
    app.color_hsv[2] = new_v;
    let marker = egui::pos2(
        sv_rect.min.x + new_s * sv_rect.width(),
        sv_rect.min.y + (1.0 - new_v) * sv_rect.height(),
    );
    ui.painter().circle_stroke(
        marker,
        7.0,
        egui::Stroke::new(2.0, egui::Color32::WHITE),
    );
    ui.painter().circle_stroke(
        marker,
        8.6,
        egui::Stroke::new(1.0, egui::Color32::from_black_alpha(190)),
    );

    let bar_w = avail.min(320.0).max(120.0);
    let (hue_rect, hue_resp) =
        ui.allocate_exact_size(egui::vec2(bar_w, 22.0), egui::Sense::click_and_drag());
    let segments = 48;
    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;
        let c = Color::from_hsv(t0 * 360.0, 1.0, 1.0);
        let r = egui::Rect::from_min_max(
            egui::pos2(
                hue_rect.min.x + hue_rect.width() * t0,
                hue_rect.min.y,
            ),
            egui::pos2(
                hue_rect.min.x + hue_rect.width() * t1 + 0.5,
                hue_rect.max.y,
            ),
        );
        ui.painter().rect_filled(r, 0.0, to_color32(c));
    }
    if hue_resp.clicked() || hue_resp.dragged() {
        if let Some(pos) = hue_resp.interact_pointer_pos() {
            let t = ((pos.x - hue_rect.min.x) / hue_rect.width()).clamp(0.0, 1.0);
            app.color_hsv[0] = (t * 360.0).clamp(0.0, 359.9);
        }
    }
    let hue_x = hue_rect.min.x + (app.color_hsv[0] / 360.0) * hue_rect.width();
    ui.painter().line_segment(
        [
            egui::pos2(hue_x, hue_rect.min.y - 2.0),
            egui::pos2(hue_x, hue_rect.max.y + 2.0),
        ],
        egui::Stroke::new(2.5, egui::Color32::WHITE),
    );

    let base = Color::from_hsv(
        app.color_hsv[0],
        app.color_hsv[1],
        app.color_hsv[2],
    );
    let (alpha_rect, alpha_resp) =
        ui.allocate_exact_size(egui::vec2(bar_w, 20.0), egui::Sense::click_and_drag());
    ui.painter().rect_filled(
        alpha_rect,
        egui::CornerRadius::same(3),
        egui::Color32::from_rgb(190, 194, 202),
    );
    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;
        let a = (((t0 + t1) * 0.5) * 255.0).round() as u8;
        let c = egui::Color32::from_rgba_unmultiplied(base.r, base.g, base.b, a);
        let r = egui::Rect::from_min_max(
            egui::pos2(
                alpha_rect.min.x + alpha_rect.width() * t0,
                alpha_rect.min.y,
            ),
            egui::pos2(
                alpha_rect.min.x + alpha_rect.width() * t1 + 0.5,
                alpha_rect.max.y,
            ),
        );
        ui.painter().rect_filled(r, 0.0, c);
    }
    if alpha_resp.clicked() || alpha_resp.dragged() {
        if let Some(pos) = alpha_resp.interact_pointer_pos() {
            app.color_alpha =
                ((pos.x - alpha_rect.min.x) / alpha_rect.width()).clamp(0.0, 1.0);
        }
    }
    let ax = alpha_rect.min.x + app.color_alpha.clamp(0.0, 1.0) * alpha_rect.width();
    ui.painter().line_segment(
        [
            egui::pos2(ax, alpha_rect.min.y - 2.0),
            egui::pos2(ax, alpha_rect.max.y + 2.0),
        ],
        egui::Stroke::new(2.5, egui::Color32::WHITE),
    );

    ui.horizontal(|ui| {
        let c = app.color_result();
        let (r, _) = ui.allocate_exact_size(egui::vec2(54.0, 30.0), egui::Sense::hover());
        paint_swatch(ui, r, c, MUTED);
        ui.label(egui::RichText::new(c.to_hex()).size(13.0));
        ui.label(
            egui::RichText::new(format!("Alpha {:.2}", app.color_alpha))
                .size(11.0)
                .color(MUTED),
        );
    });

    ui.label(
        egui::RichText::new("Palette / recent")
            .size(11.0)
            .color(MUTED),
    );
    let mut picked: Option<Color> = None;
    ui.horizontal_wrapped(|ui| {
        for c in &app.recent_colors {
            if swatch_button(
                ui,
                *c,
                egui::vec2(24.0, 24.0),
                false,
                egui::Color32::from_rgb(72, 78, 96),
            )
            .clicked()
            {
                picked = Some(*c);
            }
        }
    });
    if let Some(c) = picked {
        app.set_color_edit(c);
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Apply Color").clicked() {
            app.accept_color();
        }
        if ui.button("Cancel").clicked() {
            app.close_dialog();
        }
    });
}

fn brush_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Brush Settings");
    let mut chosen_kind: Option<BrushKind> = None;
    ui.horizontal_wrapped(|ui| {
        for kind in BrushKind::ALL {
            if ui
                .selectable_label(app.brush == kind, kind.label())
                .clicked()
            {
                chosen_kind = Some(kind);
            }
        }
    });
    if let Some(kind) = chosen_kind {
        app.brush = kind;
        app.brush_params = BrushParams::for_kind(kind);
        app.tool = Tool::from_brush(kind);
        app.rebuild_stroke_runtime();
    }

    ui.separator();
    let mut changed = false;
    changed |= ui
        .add(egui::Slider::new(&mut app.brush_params.size, 1.0..=200.0).text("Size").fixed_decimals(0))
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.opacity, 0.0..=1.0)
                .text("Opacity")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.hardness, 0.0..=1.0)
                .text("Hardness")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.spacing, 0.02..=1.0)
                .text("Spacing")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.flow, 0.0..=1.0)
                .text("Flow")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.stabilizer, 0.0..=0.95)
                .text("Stabilizer")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .add(
            egui::Slider::new(&mut app.brush_params.grain, 0.0..=1.0)
                .text("Grain")
                .fixed_decimals(2),
        )
        .changed();
    changed |= ui
        .checkbox(&mut app.brush_params.pressure, "Pressure dynamics")
        .changed();
    if changed {
        app.brush_params = app.brush_params.clamped();
        app.rebuild_stroke_runtime();
    }

    ui.separator();
    ui.label(egui::RichText::new("Symmetry").strong().size(13.0));
    let mut new_sym = app.symmetry;
    let mut new_radial = app.radial_count.clamp(2, 12) as i32;
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(matches!(new_sym, Symmetry::None), "Off")
            .clicked()
        {
            new_sym = Symmetry::None;
        }
        if ui
            .selectable_label(matches!(new_sym, Symmetry::Vertical), "Vertical")
            .clicked()
        {
            new_sym = Symmetry::Vertical;
        }
        if ui
            .selectable_label(matches!(new_sym, Symmetry::Horizontal), "Horizontal")
            .clicked()
        {
            new_sym = Symmetry::Horizontal;
        }
        if ui
            .selectable_label(matches!(new_sym, Symmetry::Both), "Both")
            .clicked()
        {
            new_sym = Symmetry::Both;
        }
        if ui
            .selectable_label(matches!(new_sym, Symmetry::Radial(_)), "Radial")
            .clicked()
        {
            new_sym = Symmetry::Radial(new_radial.clamp(2, 12) as u8);
        }
    });
    if matches!(new_sym, Symmetry::Radial(_)) {
        ui.horizontal(|ui| {
            ui.label("Radial copies");
            let _ = ui.add(egui::Slider::new(&mut new_radial, 2..=12));
        });
        new_sym = Symmetry::Radial(new_radial.clamp(2, 12) as u8);
    }
    if new_sym != app.symmetry || new_radial as u8 != app.radial_count {
        app.symmetry = new_sym;
        app.radial_count = new_radial.clamp(2, 12) as u8;
        app.rebuild_stroke_runtime();
    }
    ui.separator();
    if ui.button("Done").clicked() {
        app.close_dialog();
    }
}

fn filters_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Filters");
    ui.label(
        egui::RichText::new("Live preview on the active layer. Apply to commit, Cancel to revert.")
            .size(11.0)
            .color(MUTED),
    );
    let mut kind = app.filter_kind;
    egui::ComboBox::from_id_salt("filter_kind")
        .selected_text(kind.label())
        .width(220.0)
        .show_ui(ui, |ui| {
            for k in FilterKind::ALL {
                if ui.selectable_label(kind == k, k.label()).clicked() {
                    kind = k;
                    ui.close_menu();
                }
            }
        });
    if kind != app.filter_kind {
        app.filter_kind = kind;
        app.filter_params = kind.params();
        app.preview_filter();
    }

    let (a_min, a_max) = app.filter_kind.range_a();
    let label_a = app.filter_kind.label_a();
    let mut a_val = app.filter_params.a;
    if ui
        .add(
            egui::Slider::new(&mut a_val, a_min..=a_max)
                .text(label_a)
                .fixed_decimals(2),
        )
        .changed()
    {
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
        if ui
            .add(
                egui::Slider::new(&mut b_val, b_min..=b_max)
                    .text(label_b)
                    .fixed_decimals(2),
            )
            .changed()
        {
            app.filter_params.b = b_val;
            app.preview_filter();
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Apply").clicked() {
            app.filter_action = Some(DialogAction::Apply);
        }
        if ui.button("Cancel").clicked() {
            app.filter_action = Some(DialogAction::Cancel);
        }
        if ui.button("Reset").clicked() {
            app.filter_params = app.filter_kind.params();
            app.preview_filter();
        }
    });
}

fn canvas_setup_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Canvas & View");
    ui.label(egui::RichText::new("New canvas").strong().size(13.0));
    let mut nw = app.new_w.clamp(64, 4096) as i32;
    let mut nh = app.new_h.clamp(64, 4096) as i32;
    ui.horizontal_wrapped(|ui| {
        for (w, h, label) in [
            (1080i32, 1920i32, "Portrait"),
            (1920, 1080, "Landscape"),
            (2048, 2048, "Square"),
            (1600, 2560, "2:3 Tall"),
            (1280, 720, "16:9"),
            (800, 1280, "Small"),
        ] {
            if ui.small_button(label).clicked() {
                nw = w;
                nh = h;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Width");
        let _ = ui.add(egui::Slider::new(&mut nw, 64..=4096).fixed_decimals(0));
        ui.label("Height");
        let _ = ui.add(egui::Slider::new(&mut nh, 64..=4096).fixed_decimals(0));
    });
    app.new_w = nw.clamp(64, 4096) as u32;
    app.new_h = nh.clamp(64, 4096) as u32;
    let (cw, ch) = (app.new_w, app.new_h);
    let full_w = ui.available_width();
    if ui
        .add_sized(
            egui::vec2(full_w, 32.0),
            egui::Button::new(
                egui::RichText::new(format!("Create New Canvas ({} x {})", cw, ch)).strong(),
            ),
        )
        .clicked()
    {
        app.create_project(cw, ch);
        return;
    }
    ui.label(
        egui::RichText::new("The current project is saved automatically first.")
            .size(11.0)
            .color(MUTED),
    );

    ui.separator();
    ui.label(egui::RichText::new("View").strong().size(13.0));
    ui.label(
        egui::RichText::new(format!(
            "Zoom {:.0}%   Rotation {:.0} deg",
            app.view.zoom * 100.0,
            app.view.rotation.to_degrees()
        ))
        .size(12.0)
        .color(MUTED),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Fit / Reset").clicked() {
            app.reset_view();
        }
        if ui.button("Zoom In").clicked() {
            app.zoom_by(1.25);
        }
        if ui.button("Zoom Out").clicked() {
            app.zoom_by(0.8);
        }
        if ui.button("Rotate 90").clicked() {
            app.rotate_view_90();
        }
    });
    ui.separator();
    if ui.button("Done").clicked() {
        app.close_dialog();
    }
}

fn import_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Import Image");
    ui.label(
        egui::RichText::new(format!("Folder: {}", app.import_dir.display()))
            .size(11.0)
            .color(MUTED),
    );
    ui.horizontal(|ui| {
        if ui.button("Refresh").clicked() {
            app.refresh_imports();
        }
        if ui.button("Close").clicked() {
            app.close_dialog();
        }
    });
    ui.separator();
    if app.import_files.is_empty() {
        ui.label("No PNG or JPEG images found.");
        ui.label(
            egui::RichText::new("Copy images into the folder above, then tap Refresh.")
                .size(11.0)
                .color(MUTED),
        );
    } else {
        ui.label(
            egui::RichText::new("Tap an image to import it as a new layer (fitted and centered):")
                .size(11.0)
                .color(MUTED),
        );
        let files: Vec<String> = app.import_files.iter().map(|f| f.name.clone()).collect();
        let mut chosen: Option<usize> = None;
        for (i, name) in files.iter().enumerate() {
            let w = ui.available_width();
            if ui
                .add_sized(
                    egui::vec2(w, 30.0),
                    egui::Button::new(name.as_str()),
                )
                .clicked()
            {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen {
            app.import_as_layer(i);
        }
    }
}

fn help_dialog(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("DoodleX Help");
    let lines = [
        "Canvas gestures:",
        "- One finger: use the selected tool (paint, fill, select...).",
        "- Two fingers: pinch to zoom, twist to rotate, drag to pan.",
        "- Second finger cancels the current stroke and starts transforming.",
        "- Back button: close dialog, else reset the view.",
        "",
        "Top bar: Menu, Undo/Redo, Fit view, Layers, Filters, Save, and the",
        "primary/secondary color swatches.",
        "",
        "Tools: Pen, Pencil, Marker, Brush, Airbrush, Eraser, Smudge, Blur,",
        "Bucket, Gradient, Eyedropper, Rectangle/Lasso selection, Magic Wand.",
        "",
        "Layers: blend modes, opacity, visibility, alpha lock, clipping mask,",
        "merge down, duplicate, reorder, clear.",
        "",
        "Menu: export PNG/JPEG, gallery and new canvases, image import,",
        "canvas/view setup, filters with live preview.",
        "",
        "Projects autosave when the app is paused and when you switch projects.",
    ];
    for line in lines {
        if line.is_empty() {
            ui.add_space(4.0);
        } else {
            ui.label(egui::RichText::new(line).size(12.0));
        }
    }
    ui.separator();
    if ui.button("Close").clicked() {
        app.close_dialog();
    }
}
