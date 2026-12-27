use std::collections::HashMap;
use std::f32::consts::PI;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use doodle_core::brush::{BrushKind, BrushParams, StrokeRuntime, Symmetry};
use doodle_core::canvas::{Canvas, CanvasSnapshot, TileDiff};
use doodle_core::color::Color;
use doodle_core::comic::{self, FrameOptions, MaterialOptions};
use doodle_core::filter::{apply_filter, FilterKind, FilterParams};
use doodle_core::history::{History, HistoryEntry};
use doodle_core::ops::{self, Clipboard};
use doodle_core::playback::PlaybackRecorder;
use doodle_core::project::{
    cleanup_stale_artifacts, delete_project, duplicate_project, export_canvas, fit_center_rgba,
    import_image_file, list_projects, load_project, make_thumbnail, new_project_id, project_exists,
    recover_projects, rename_project, save_project, save_project_named, sort_projects,
    ExportFormat, ExportOptions, ProjectInfo, ProjectSort,
};
use doodle_core::ruler::Ruler;
use doodle_core::selection::{Selection, SelectionMode};
use doodle_core::settings::{load_settings, save_settings, ThemeMode, UserSettings};
use doodle_core::shape::ShapeKind;
use doodle_core::text::{self, TextOptions};
use doodle_core::tools::{self, FillOptions};
use doodle_core::transform::{self, TransformParams};

use crate::input::TouchState;

pub const TOP_H: f32 = 52.0;
pub const BOTTOM_H: f32 = 160.0;
pub const GALLERY_PAGE_SIZE: usize = 6;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Pencil,
    Marker,
    Brush,
    Airbrush,
    Ink,
    Calligraphy,
    Chalk,
    Charcoal,
    Pastel,
    Watercolor,
    Neon,
    Pixel,
    Eraser,
    Smudge,
    Blur,
    Bucket,
    Gradient,
    Eyedropper,
    Move,
    SelectRect,
    SelectLasso,
    MagicWand,
    ShapeLine,
    ShapeRect,
    ShapeEllipse,
    Vector,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolGroup {
    Brush,
    Eraser,
    Smudge,
    Blur,
    Bucket,
    Gradient,
    Picker,
    Move,
    Select,
    Shape,
}

impl ToolGroup {
    pub const ALL: [ToolGroup; 10] = [
        ToolGroup::Brush,
        ToolGroup::Eraser,
        ToolGroup::Smudge,
        ToolGroup::Blur,
        ToolGroup::Bucket,
        ToolGroup::Gradient,
        ToolGroup::Picker,
        ToolGroup::Move,
        ToolGroup::Select,
        ToolGroup::Shape,
    ];

    pub fn default_tool(self) -> Tool {
        match self {
            ToolGroup::Brush => Tool::Pen,
            ToolGroup::Eraser => Tool::Eraser,
            ToolGroup::Smudge => Tool::Smudge,
            ToolGroup::Blur => Tool::Blur,
            ToolGroup::Bucket => Tool::Bucket,
            ToolGroup::Gradient => Tool::Gradient,
            ToolGroup::Picker => Tool::Eyedropper,
            ToolGroup::Move => Tool::Move,
            ToolGroup::Select => Tool::SelectRect,
            ToolGroup::Shape => Tool::ShapeLine,
        }
    }
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Pen => "Pen",
            Tool::Pencil => "Pencil",
            Tool::Marker => "Marker",
            Tool::Brush => "Brush",
            Tool::Airbrush => "Airbrush",
            Tool::Ink => "Ink",
            Tool::Calligraphy => "Calligraphy",
            Tool::Chalk => "Chalk",
            Tool::Charcoal => "Charcoal",
            Tool::Pastel => "Pastel",
            Tool::Watercolor => "Watercolor",
            Tool::Neon => "Neon",
            Tool::Pixel => "Pixel",
            Tool::Eraser => "Eraser",
            Tool::Smudge => "Smudge",
            Tool::Blur => "Blur",
            Tool::Bucket => "Fill",
            Tool::Gradient => "Gradient",
            Tool::Eyedropper => "Picker",
            Tool::Move => "Move",
            Tool::SelectRect => "Rect Select",
            Tool::SelectLasso => "Lasso",
            Tool::MagicWand => "Magic Wand",
            Tool::ShapeLine => "Line",
            Tool::ShapeRect => "Rectangle",
            Tool::ShapeEllipse => "Ellipse",
            Tool::Vector => "Vector",
            Tool::Text => "Text",
        }
    }

    pub fn group(self) -> ToolGroup {
        match self {
            Tool::Pen
            | Tool::Pencil
            | Tool::Marker
            | Tool::Brush
            | Tool::Airbrush
            | Tool::Ink
            | Tool::Calligraphy
            | Tool::Chalk
            | Tool::Charcoal
            | Tool::Pastel
            | Tool::Watercolor
            | Tool::Neon
            | Tool::Pixel => ToolGroup::Brush,
            Tool::Eraser => ToolGroup::Eraser,
            Tool::Smudge => ToolGroup::Smudge,
            Tool::Blur => ToolGroup::Blur,
            Tool::Bucket => ToolGroup::Bucket,
            Tool::Gradient => ToolGroup::Gradient,
            Tool::Eyedropper => ToolGroup::Picker,
            Tool::Move => ToolGroup::Move,
            Tool::SelectRect | Tool::SelectLasso | Tool::MagicWand => ToolGroup::Select,
            Tool::ShapeLine | Tool::ShapeRect | Tool::ShapeEllipse | Tool::Vector | Tool::Text => ToolGroup::Shape,
        }
    }

    pub fn brush_kind(self) -> Option<BrushKind> {
        match self {
            Tool::Pen => Some(BrushKind::Pen),
            Tool::Pencil => Some(BrushKind::Pencil),
            Tool::Marker => Some(BrushKind::Marker),
            Tool::Brush => Some(BrushKind::Brush),
            Tool::Airbrush => Some(BrushKind::Airbrush),
            Tool::Ink => Some(BrushKind::Ink),
            Tool::Calligraphy => Some(BrushKind::Calligraphy),
            Tool::Chalk => Some(BrushKind::Chalk),
            Tool::Charcoal => Some(BrushKind::Charcoal),
            Tool::Pastel => Some(BrushKind::Pastel),
            Tool::Watercolor => Some(BrushKind::Watercolor),
            Tool::Neon => Some(BrushKind::Neon),
            Tool::Pixel => Some(BrushKind::Pixel),
            Tool::Eraser => Some(BrushKind::Eraser),
            Tool::Smudge => Some(BrushKind::Smudge),
            Tool::Blur => Some(BrushKind::Blur),
            _ => None,
        }
    }

    pub fn from_brush(kind: BrushKind) -> Tool {
        match kind {
            BrushKind::Pen => Tool::Pen,
            BrushKind::Pencil => Tool::Pencil,
            BrushKind::Marker => Tool::Marker,
            BrushKind::Brush => Tool::Brush,
            BrushKind::Airbrush => Tool::Airbrush,
            BrushKind::Ink => Tool::Ink,
            BrushKind::Calligraphy => Tool::Calligraphy,
            BrushKind::Chalk => Tool::Chalk,
            BrushKind::Charcoal => Tool::Charcoal,
            BrushKind::Pastel => Tool::Pastel,
            BrushKind::Watercolor => Tool::Watercolor,
            BrushKind::Neon => Tool::Neon,
            BrushKind::Pixel => Tool::Pixel,
            BrushKind::Eraser => Tool::Eraser,
            BrushKind::Smudge => Tool::Smudge,
            BrushKind::Blur => Tool::Blur,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasBg {
    White,
    Paper,
    Blueprint,
    Dark,
    Transparent,
}

impl CanvasBg {
    pub const ALL: [CanvasBg; 5] = [
        CanvasBg::White,
        CanvasBg::Paper,
        CanvasBg::Blueprint,
        CanvasBg::Dark,
        CanvasBg::Transparent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CanvasBg::White => "White",
            CanvasBg::Paper => "Paper",
            CanvasBg::Blueprint => "Blueprint",
            CanvasBg::Dark => "Dark",
            CanvasBg::Transparent => "Clear",
        }
    }

    pub fn fill(self) -> Option<Color> {
        match self {
            CanvasBg::White => Some(Color::WHITE),
            CanvasBg::Paper => Some(Color::rgb(247, 241, 227)),
            CanvasBg::Blueprint => Some(Color::rgb(23, 48, 74)),
            CanvasBg::Dark => Some(Color::rgb(22, 26, 31)),
            CanvasBg::Transparent => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    Menu,
    Gallery,
    NewCanvas,
    Layers,
    Color,
    Brush,
    Filters,
    CanvasSetup,
    Import,
    Export,
    Selection,
    Ruler,
    Text,
    Transform,
    Panels,
    Materials,
    Playback,
    Settings,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAction {
    Apply,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Canvas,
}

#[derive(Clone, Copy, Debug)]
pub struct ViewState {
    pub zoom: f32,
    pub offset: [f32; 2],
    pub rotation: f32,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset: [0.0, 0.0],
            rotation: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CanvasTransform {
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub vp_center: [f32; 2],
    pub vp_rect: [f32; 4],
    pub fit_scale: f32,
    pub zoom: f32,
    pub rotation: f32,
    pub offset: [f32; 2],
}

impl CanvasTransform {
    pub fn canvas_to_screen_pt(&self, c: [f32; 2]) -> [f32; 2] {
        let s = self.fit_scale * self.zoom;
        let dx = (c[0] - self.canvas_w * 0.5) * s;
        let dy = (c[1] - self.canvas_h * 0.5) * s;
        let (sin, cos) = self.rotation.sin_cos();
        [
            self.vp_center[0] + self.offset[0] + dx * cos - dy * sin,
            self.vp_center[1] + self.offset[1] + dx * sin + dy * cos,
        ]
    }

    pub fn screen_to_canvas_pt(&self, p: [f32; 2]) -> [f32; 2] {
        let dx = p[0] - self.vp_center[0] - self.offset[0];
        let dy = p[1] - self.vp_center[1] - self.offset[1];
        let (sin, cos) = self.rotation.sin_cos();
        let rx = dx * cos + dy * sin;
        let ry = -dx * sin + dy * cos;
        let s = (self.fit_scale * self.zoom).max(1e-6);
        [
            rx / s + self.canvas_w * 0.5,
            ry / s + self.canvas_h * 0.5,
        ]
    }

    pub fn viewport_contains_pt(&self, p: [f32; 2]) -> bool {
        p[0] >= self.vp_rect[0]
            && p[0] <= self.vp_rect[2]
            && p[1] >= self.vp_rect[1]
            && p[1] <= self.vp_rect[3]
    }
}

pub struct GalleryEntry {
    pub info: ProjectInfo,
    pub thumb: Option<egui::TextureHandle>,
}

pub struct ImportFile {
    pub name: String,
    pub path: PathBuf,
}

pub struct App {
    pub canvas: Canvas,
    pub history: History,
    pub project_id: String,
    pub screen: Screen,
    pub projects_dir: PathBuf,
    pub export_dir: PathBuf,
    pub import_dir: PathBuf,

    pub tool: Tool,
    pub last_paint_tool: Tool,
    pub brush: BrushKind,
    pub brush_params: BrushParams,
    pub brush_cache: HashMap<BrushKind, BrushParams>,
    pub recent_brushes: Vec<BrushKind>,
    pub brush_search: String,
    pub brush_searching: bool,
    pub primary: Color,
    pub secondary: Color,
    pub recent_colors: Vec<Color>,
    pub symmetry: Symmetry,
    pub radial_count: u8,
    pub ruler: Ruler,
    pub ruler_anchor: Option<(f32, f32)>,
    pub stroke: StrokeRuntime,
    pub fill_opts: FillOptions,
    pub gradient_radial: bool,
    pub gradient_opacity: f32,
    pub pick_sample_all: bool,
    pub clipboard: Option<Clipboard>,
    pub move_base: Option<CanvasSnapshot>,
    pub move_sel_base: Option<Selection>,
    pub move_delta: (i32, i32),
    pub selection_mode: SelectionMode,

    pub screen_px: (u32, u32),
    pub screen_pt: [f32; 2],
    pub ppp: f32,
    pub view: ViewState,

    pub dialog: Dialog,
    pub modal_last_dialog: Dialog,
    pub modal_serial: u64,
    pub gallery: Vec<GalleryEntry>,
    pub gallery_page: usize,
    pub gallery_sort: ProjectSort,
    pub gallery_focus: Option<String>,
    pub rename_target: Option<String>,
    pub rename_buf: String,
    pub rename_upper: bool,
    pub new_w: u32,
    pub new_h: u32,
    pub new_bg: CanvasBg,
    pub resize_w: u32,
    pub resize_h: u32,
    pub layer_thumbs: HashMap<u64, egui::TextureHandle>,
    pub layer_edit_before: Option<CanvasSnapshot>,
    pub import_files: Vec<ImportFile>,
    pub confirm_delete: Option<String>,
    pub status: String,
    pub status_time: f64,
    pub dirty: bool,
    pub time: f64,

    pub filter_kind: FilterKind,
    pub filter_params: FilterParams,
    pub filter_orig: Option<CanvasSnapshot>,
    pub filter_action: Option<DialogAction>,
    pub filter_dirty: bool,

    pub color_target_secondary: bool,
    pub color_edit: Color,
    pub color_hue: f32,
    pub palette: Vec<Color>,
    pub hex_buf: String,
    pub hex_editing: bool,
    pub palette_sel: Option<usize>,

    pub settings_multi_touch: bool,
    pub settings_rotation: bool,
    pub settings_pressure: bool,
    pub settings_grid: bool,
    pub settings_grid_step: u32,
    pub settings_autosave: bool,
    pub settings_compact: bool,
    pub settings_two_finger_undo: bool,
    pub settings_three_finger_redo: bool,
    pub settings_theme: ThemeMode,
    pub settings_show_cursor: bool,
    pub settings_path: PathBuf,
    pub last_autosave: f64,
    pub export_format: ExportFormat,
    pub export_scale: f32,
    pub export_quality: f32,
    pub export_transparent: bool,
    pub export_background: Color,
    pub show_reference: bool,
    pub ref_pos: [f32; 2],
    pub ref_large: bool,
    pub ref_use_image: bool,
    pub ref_dirty: bool,
    pub ref_rgba: Option<(u32, u32, Vec<u8>)>,
    pub ref_tex: Option<egui::TextureHandle>,
    pub playback: PlaybackRecorder,
    pub playback_index: usize,
    pub playback_playing: bool,
    pub playback_speed: f32,
    pub playback_last_tick: f64,
    pub playback_tex: Option<egui::TextureHandle>,
    pub playback_tex_idx: Option<usize>,
    pub fullscreen: bool,
    pub shape_filled: bool,
    pub vector_kind: ShapeKind,
    pub vector_selected: Option<u64>,
    pub vector_orig: Option<CanvasSnapshot>,
    pub text_buf: String,
    pub text_opts: TextOptions,
    pub text_pos: (f32, f32),
    pub text_new_layer: bool,
    pub text_upper: bool,
    pub transform_params: TransformParams,
    pub transform_orig: Option<CanvasSnapshot>,
    pub transform_uniform: bool,
    pub transform_dirty: bool,
    pub frame_opts: FrameOptions,
    pub frame_new_layer: bool,
    pub material_opts: MaterialOptions,
    pub material_new_layer: bool,

    pub egui_events: Vec<egui::Event>,
    pub touch: TouchState,
}

impl App {
    pub fn top_h(&self) -> f32 {
        if self.fullscreen {
            0.0
        } else {
            TOP_H
        }
    }

    pub fn bottom_h(&self) -> f32 {
        if self.fullscreen {
            0.0
        } else if self.settings_compact {
            132.0
        } else {
            BOTTOM_H
        }
    }

    pub fn fullscreen_exit_rect(&self) -> [f32; 4] {
        let w = self.screen_pt[0].max(120.0);
        [w - 94.0, 12.0, w - 12.0, 44.0]
    }

    pub fn view_is_custom(&self) -> bool {
        (self.view.zoom - 1.0).abs() > 0.005
            || self.view.rotation.abs() > 0.005
            || self.view.offset != [0.0, 0.0]
    }

    pub fn view_pill_rect(&self) -> [f32; 4] {
        let y = if self.fullscreen { 50.0 } else { self.top_h() + 10.0 };
        let x1 = self.screen_pt[0].max(180.0) - 12.0;
        [x1 - 156.0, y, x1, y + 28.0]
    }

    pub fn ref_rect(&self) -> [f32; 4] {
        let rw = if self.ref_large { 172.0 } else { 118.0 };
        let rh = if self.ref_large { 196.0 } else { 142.0 };
        let max_x = (self.screen_pt[0] - rw - 6.0).max(6.0);
        let max_y = (self.screen_pt[1] - self.bottom_h() - rh - 6.0).max(self.top_h() + 6.0);
        let x0 = self.ref_pos[0].clamp(6.0, max_x);
        let y0 = self.ref_pos[1].clamp(self.top_h() + 6.0, max_y);
        [x0, y0, x0 + rw, y0 + rh]
    }

    pub fn current_settings(&self) -> UserSettings {
        UserSettings {
            theme: self.settings_theme,
            multi_touch: self.settings_multi_touch,
            rotation: self.settings_rotation,
            two_finger_undo: self.settings_two_finger_undo,
            three_finger_redo: self.settings_three_finger_redo,
            pressure: self.settings_pressure,
            grid: self.settings_grid,
            grid_step: self.settings_grid_step,
            autosave: self.settings_autosave,
            compact_toolbar: self.settings_compact,
            show_cursor: self.settings_show_cursor,
        }
    }

    pub fn save_user_settings(&self) {
        let _ = save_settings(&self.settings_path, &self.current_settings());
    }

    pub fn toggle_reference(&mut self) {
        self.show_reference = !self.show_reference;
        if self.show_reference && !self.ref_use_image {
            self.ref_dirty = true;
        }
    }

    pub fn load_reference_from_import(&mut self, idx: usize) {
        let Some(file) = self.import_files.get(idx) else {
            return;
        };
        match import_image_file(&file.path) {
            Ok((w, h, pixels)) => {
                let thumb = make_thumbnail(&pixels, w, h, 384);
                self.ref_rgba = Some((thumb.width, thumb.height, thumb.pixels));
                self.ref_tex = None;
                self.ref_use_image = true;
                self.ref_dirty = false;
                self.show_reference = true;
                self.dialog = Dialog::None;
                if self.project_id.is_empty() {
                    self.create_project(1080, 1920);
                } else {
                    self.screen = Screen::Canvas;
                }
                self.notify("Reference image loaded");
            }
            Err(e) => self.notify(format!("Reference failed: {e}")),
        }
    }

    pub fn ensure_reference_tex(&mut self, ctx: &egui::Context) {
        if !self.show_reference {
            return;
        }
        if !self.ref_use_image && (self.ref_dirty || self.ref_tex.is_none()) {
            self.canvas.refresh_dirty();
            let thumb = make_thumbnail(
                &self.canvas.composite,
                self.canvas.width,
                self.canvas.height,
                256,
            );
            self.ref_rgba = Some((thumb.width, thumb.height, thumb.pixels));
            self.ref_tex = None;
            self.ref_dirty = false;
        }
        if self.ref_tex.is_none() {
            if let Some((w, h, pixels)) = self.ref_rgba.as_ref() {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [*w as usize, *h as usize],
                    pixels,
                );
                self.ref_tex = Some(ctx.load_texture(
                    "doodle_ref_window",
                    img,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }

    pub fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        if self.fullscreen && self.dialog != Dialog::None {
            self.close_dialog();
        }
    }

    pub fn snap_with_ruler(&self, x: f32, y: f32) -> (f32, f32) {
        if self.ruler.is_active() {
            self.ruler.snap(x, y, self.ruler_anchor)
        } else {
            (x, y)
        }
    }

    pub fn stamp_text(&mut self) {
        let trimmed = self.text_buf.trim();
        if trimmed.is_empty() {
            self.notify("Enter some text first");
            return;
        }
        let content = self.text_buf.clone();
        let mut opts = self.text_opts;
        opts.color = self.primary;
        let (cx, cy) = self.text_pos;
        if self.text_new_layer {
            let short: String = trimmed.lines().next().unwrap_or("Text").chars().take(18).collect();
            let layer_name = format!("Text: {short}");
            self.structural(|canvas| {
                canvas.add_layer_above();
                canvas.active_layer_mut().name = layer_name;
                let _ = text::render_text(canvas, &content, cx, cy, &opts);
            });
            self.notify("Text added on new layer");
        } else {
            let diff = text::render_text(&mut self.canvas, &content, cx, cy, &opts);
            if diff.is_some() {
                self.push_tiles(diff);
                self.notify("Text stamped");
            } else {
                self.notify("Text fell outside canvas or selection");
            }
        }
        self.close_dialog();
    }

    pub fn apply_panels(&mut self) {
        let mut opts = self.frame_opts;
        opts.border_color = self.primary;
        if self.frame_new_layer {
            let name = format!("Panels: {}", opts.layout.label());
            self.structural(|canvas| {
                canvas.add_layer_above();
                canvas.active_layer_mut().name = name;
                let _ = comic::render_frame_layout(canvas, &opts);
            });
            self.notify("Comic panels added");
        } else {
            let diff = comic::render_frame_layout(&mut self.canvas, &opts);
            self.push_tiles(diff);
            self.notify("Comic panels drawn");
        }
        self.close_dialog();
    }

    pub fn apply_material(&mut self) {
        let mut opts = self.material_opts;
        opts.color = self.primary;
        if self.material_new_layer {
            let name = format!("Mat: {}", opts.kind.label());
            self.structural(|canvas| {
                canvas.add_layer_above();
                canvas.active_layer_mut().name = name;
                let _ = comic::render_material(canvas, &opts);
            });
            self.notify(format!("{} added on new layer", opts.kind.label()));
        } else {
            let diff = comic::render_material(&mut self.canvas, &opts);
            if diff.is_some() {
                self.push_tiles(diff);
                self.notify(format!("{} applied", opts.kind.label()));
            } else {
                self.notify("Nothing drawn (check selection or opacity)");
            }
        }
        self.close_dialog();
    }

    pub fn preview_transform(&mut self) {
        if self.dialog != Dialog::Transform {
            return;
        }
        let Some(orig) = self.transform_orig.clone() else {
            return;
        };
        self.canvas.restore(&orig);
        let _ = transform::transform_active(&mut self.canvas, &self.transform_params);
        self.transform_dirty = false;
    }

    pub fn cancel_transform(&mut self) {
        if let Some(orig) = self.transform_orig.take() {
            self.canvas.restore(&orig);
        }
        self.transform_params = TransformParams::default();
        self.transform_dirty = false;
        self.dialog = Dialog::None;
    }

    pub fn apply_transform(&mut self) {
        let Some(orig) = self.transform_orig.take() else {
            self.dialog = Dialog::None;
            return;
        };
        self.canvas.restore(&orig);
        let params = self.transform_params;
        if !params.is_identity() {
            let before = self.canvas.snapshot();
            let changed = transform::transform_active(&mut self.canvas, &params);
            if changed {
                let after = self.canvas.snapshot();
                self.history.push(HistoryEntry::Structural { before, after });
                self.vector_selected = None;
                self.mark_dirty();
                self.notify("Transform applied");
            }
        }
        self.transform_params = TransformParams::default();
        self.transform_dirty = false;
        self.dialog = Dialog::None;
    }

    pub fn new_from_paths(
        projects_dir: PathBuf,
        export_dir: PathBuf,
        import_dir: PathBuf,
    ) -> Self {
        let _ = fs::create_dir_all(&projects_dir);
        let _ = fs::create_dir_all(&export_dir);
        let _ = fs::create_dir_all(&import_dir);

        let settings_path = projects_dir
            .parent()
            .map(|p| p.join("settings.json"))
            .unwrap_or_else(|| projects_dir.join("settings.json"));
        let loaded_settings = load_settings(&settings_path);
        let recovered = recover_projects(&projects_dir);

        let canvas = blank_canvas(1080, 1920);
        let project_id = String::new();

        let primary = Color::BLACK;
        let secondary = Color::WHITE;
        let brush = BrushKind::Pen;
        let brush_params = BrushParams::for_kind(brush);
        let (canvas_w, canvas_h) = (canvas.width, canvas.height);
        let mut fill_opts = FillOptions::default();
        fill_opts.tolerance = 24;

        let mut playback = PlaybackRecorder::default();
        let mut canvas = canvas;
        playback.record_canvas(&mut canvas, "Start");
        let (status, status_time) = if recovered.is_empty() {
            (String::new(), -100.0)
        } else {
            (
                format!("Recovered {} interrupted project save(s)", recovered.len()),
                0.0,
            )
        };

        let mut app = Self {
            canvas,
            history: History::new(),
            project_id,
            screen: Screen::Home,
            projects_dir,
            export_dir,
            import_dir,
            tool: Tool::Pen,
            last_paint_tool: Tool::Pen,
            brush,
            brush_params,
            brush_cache: HashMap::new(),
            recent_brushes: vec![BrushKind::Pen],
            brush_search: String::new(),
            brush_searching: false,
            primary,
            secondary,
            recent_colors: default_recent(),
            symmetry: Symmetry::None,
            radial_count: 6,
            ruler: Ruler::centered(canvas_w, canvas_h),
            ruler_anchor: None,
            stroke: StrokeRuntime::new(brush, brush_params, primary, Symmetry::None),
            fill_opts,
            gradient_radial: false,
            gradient_opacity: 1.0,
            pick_sample_all: true,
            clipboard: None,
            move_base: None,
            move_sel_base: None,
            move_delta: (0, 0),
            selection_mode: SelectionMode::Replace,
            screen_px: (1, 1),
            screen_pt: [420.0, 747.0],
            ppp: 1.0,
            view: ViewState::default(),
            dialog: Dialog::None,
            modal_last_dialog: Dialog::None,
            modal_serial: 0,
            gallery: Vec::new(),
            gallery_page: 0,
            gallery_sort: ProjectSort::Recent,
            gallery_focus: None,
            rename_target: None,
            rename_buf: String::new(),
            rename_upper: false,
            new_w: 1080,
            new_h: 1920,
            new_bg: CanvasBg::White,
            resize_w: canvas_w,
            resize_h: canvas_h,
            layer_thumbs: HashMap::new(),
            layer_edit_before: None,
            import_files: Vec::new(),
            confirm_delete: None,
            status,
            status_time,
            dirty: false,
            time: 0.0,
            filter_kind: FilterKind::BrightnessContrast,
            filter_params: FilterKind::BrightnessContrast.params(),
            filter_orig: None,
            filter_action: None,
            filter_dirty: false,
            color_target_secondary: false,
            color_edit: primary,
            color_hue: 0.0,
            palette: default_palette(),
            hex_buf: String::new(),
            hex_editing: false,
            palette_sel: None,
            settings_multi_touch: loaded_settings.multi_touch,
            settings_rotation: loaded_settings.rotation,
            settings_pressure: loaded_settings.pressure,
            settings_grid: loaded_settings.grid,
            settings_grid_step: loaded_settings.grid_step,
            settings_autosave: loaded_settings.autosave,
            settings_compact: loaded_settings.compact_toolbar,
            settings_two_finger_undo: loaded_settings.two_finger_undo,
            settings_three_finger_redo: loaded_settings.three_finger_redo,
            settings_theme: loaded_settings.theme,
            settings_show_cursor: loaded_settings.show_cursor,
            settings_path,
            last_autosave: 0.0,
            export_format: ExportFormat::Png,
            export_scale: 1.0,
            export_quality: 92.0,
            export_transparent: true,
            export_background: Color::WHITE,
            show_reference: false,
            ref_pos: [12.0, TOP_H + 12.0],
            ref_large: false,
            ref_use_image: false,
            ref_dirty: true,
            ref_rgba: None,
            ref_tex: None,
            playback,
            playback_index: 0,
            playback_playing: false,
            playback_speed: 2.0,
            playback_last_tick: 0.0,
            playback_tex: None,
            playback_tex_idx: None,
            fullscreen: false,
            shape_filled: false,
            vector_kind: ShapeKind::Rectangle,
            vector_selected: None,
            vector_orig: None,
            text_buf: String::from("DoodleX"),
            text_opts: TextOptions::default(),
            text_pos: (canvas_w as f32 * 0.5, canvas_h as f32 * 0.5),
            text_new_layer: true,
            text_upper: false,
            transform_params: TransformParams::default(),
            transform_orig: None,
            transform_uniform: true,
            transform_dirty: false,
            frame_opts: FrameOptions::default(),
            frame_new_layer: true,
            material_opts: MaterialOptions::default(),
            material_new_layer: true,
            egui_events: Vec::new(),
            touch: TouchState::default(),
        };
        app.reload_gallery();
        app
    }

    // ------------------------------------------------------------------
    // Notifications / save / screen
    // ------------------------------------------------------------------

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_time = self.time;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.layer_thumbs.clear();
        if !self.ref_use_image {
            self.ref_dirty = true;
        }
        if !self.canvas.edit_active() && self.dialog != Dialog::Filters && self.dialog != Dialog::Transform {
            self.playback.record_canvas(&mut self.canvas, "Edit");
            self.playback_tex_idx = None;
        }
    }

    pub fn ensure_playback_tex(&mut self, ctx: &egui::Context) {
        let len = self.playback.len();
        if len == 0 {
            self.playback_tex = None;
            self.playback_tex_idx = None;
            return;
        }
        let idx = self.playback_index.min(len - 1);
        self.playback_index = idx;
        if self.playback_tex_idx == Some(idx) && self.playback_tex.is_some() {
            return;
        }
        if let Some(frame) = self.playback.get(idx) {
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.pixels,
            );
            self.playback_tex = Some(ctx.load_texture(
                "doodle_playback_frame",
                img,
                egui::TextureOptions::LINEAR,
            ));
            self.playback_tex_idx = Some(idx);
        }
    }

    pub fn reset_render_caches(&mut self) {
        self.egui_events.clear();
        self.canvas.mark_all_dirty();
        self.layer_thumbs.clear();
        self.ref_tex = None;
        self.playback_tex = None;
        self.playback_tex_idx = None;
        for entry in &mut self.gallery {
            entry.thumb = None;
        }
    }

    pub fn set_screen(&mut self, sw: u32, sh: u32) {
        if sw == 0 || sh == 0 {
            return;
        }
        if self.screen_px == (sw, sh) {
            return;
        }
        self.screen_px = (sw, sh);
        let ppp = ((sw.min(sh) as f32) / 380.0).clamp(1.25, 5.0);
        self.ppp = ppp;
        self.screen_pt = [sw as f32 / ppp, sh as f32 / ppp];
    }

    pub fn save_now(&mut self, announce: bool) {
        if self.project_id.is_empty() {
            return;
        }
        if !self.dirty && !announce {
            return;
        }
        if self.canvas.edit_active() {
            if announce {
                self.notify("Finish the current stroke first");
            }
            return;
        }
        self.last_autosave = self.time;
        let now = now_ms();
        match save_project(&self.projects_dir, &self.project_id, &mut self.canvas, now) {
            Ok(()) => {
                self.dirty = false;
                if announce {
                    self.notify("Saved");
                }
            }
            Err(e) => {
                self.notify(format!("Save failed: {e}"));
            }
        }
    }

    pub fn maybe_autosave(&mut self) {
        if self.project_id.is_empty() || !self.settings_autosave || !self.dirty || self.canvas.edit_active() {
            return;
        }
        if matches!(self.dialog, Dialog::Filters | Dialog::Transform) {
            return;
        }
        if self.time - self.last_autosave < 6.0 {
            return;
        }
        self.save_now(false);
    }

    pub fn open_export(&mut self, jpeg: bool) {
        self.export_format = if jpeg {
            ExportFormat::Jpeg
        } else {
            ExportFormat::Png
        };
        self.dialog = Dialog::Export;
    }

    pub fn export_now(&mut self) {
        let now = now_ms();
        let _ = fs::create_dir_all(&self.export_dir);
        let fmt = self.export_format;
        let path = self
            .export_dir
            .join(format!("Doodle_{}_{}.{}", self.project_id, now, fmt.extension()));
        let opts = ExportOptions {
            format: fmt,
            scale: self.export_scale,
            quality: self.export_quality.round().clamp(1.0, 100.0) as u8,
            background: self.export_background,
            transparent: self.export_transparent,
        };
        match export_canvas(&mut self.canvas, &path, &opts) {
            Ok((w, h)) => {
                self.notify(format!("Exported {} x {} {} to {}", w, h, fmt.label(), path.display()));
                self.dialog = Dialog::None;
            }
            Err(e) => self.notify(format!("Export failed: {e}")),
        }
    }

    pub fn cleanup_caches(&mut self) {
        let removed = cleanup_stale_artifacts(&self.projects_dir);
        self.layer_thumbs.clear();
        self.ref_tex = None;
        self.playback_tex = None;
        self.playback_tex_idx = None;
        if removed > 0 {
            self.notify(format!("Cleared {removed} temporary project file(s)"));
        } else {
            self.notify("Cleared in-memory texture caches");
        }
    }

    pub fn reset_settings(&mut self) {
        let defaults = UserSettings::default();
        self.settings_multi_touch = defaults.multi_touch;
        self.settings_rotation = defaults.rotation;
        self.settings_two_finger_undo = defaults.two_finger_undo;
        self.settings_three_finger_redo = defaults.three_finger_redo;
        self.settings_pressure = defaults.pressure;
        self.settings_grid = defaults.grid;
        self.settings_grid_step = defaults.grid_step;
        self.settings_autosave = defaults.autosave;
        self.settings_compact = defaults.compact_toolbar;
        self.settings_show_cursor = defaults.show_cursor;
        self.settings_theme = defaults.theme;
        self.save_user_settings();
        self.notify("Settings reset to defaults");
    }

    // ------------------------------------------------------------------
    // Canvas / projects
    // ------------------------------------------------------------------

    pub fn install_canvas(&mut self, canvas: Canvas, id: String) {
        self.canvas = canvas;
        self.project_id = id;
        self.screen = Screen::Canvas;
        self.history.clear();
        self.dialog = Dialog::None;
        self.view = ViewState::default();
        self.stroke = StrokeRuntime::new(self.brush, self.brush_params, self.primary, self.symmetry);
        self.filter_orig = None;
        self.filter_action = None;
        self.filter_dirty = false;
        self.transform_orig = None;
        self.transform_params = TransformParams::default();
        self.transform_dirty = false;
        self.confirm_delete = None;
        self.move_base = None;
        self.move_sel_base = None;
        self.move_delta = (0, 0);
        self.layer_edit_before = None;
        self.layer_thumbs.clear();
        self.resize_w = self.canvas.width;
        self.resize_h = self.canvas.height;
        self.ruler.center_on(self.canvas.width, self.canvas.height);
        self.ruler_anchor = None;
        self.text_pos = (self.canvas.width as f32 * 0.5, self.canvas.height as f32 * 0.5);
        self.vector_selected = None;
        self.vector_orig = None;
        self.playback.clear();
        self.playback.record_canvas(&mut self.canvas, "Start");
        self.playback_index = 0;
        self.playback_playing = false;
        self.playback_tex = None;
        self.playback_tex_idx = None;
        self.dirty = false;
        self.touch.reset();
    }

    pub fn go_home(&mut self) {
        if self.dialog == Dialog::Filters {
            self.cancel_filter_preview();
        }
        if self.dialog == Dialog::Transform {
            self.cancel_transform();
        }
        if !self.project_id.is_empty() {
            self.save_now(false);
        }
        self.fullscreen = false;
        self.dialog = Dialog::None;
        self.touch.reset();
        self.screen = Screen::Home;
        self.reload_gallery();
        self.gallery_page = 0;
    }

    pub fn enter_canvas(&mut self) {
        self.screen = Screen::Canvas;
        self.dialog = Dialog::None;
    }

    pub fn create_project(&mut self, w: u32, h: u32) {
        if self.dialog == Dialog::Filters {
            self.cancel_filter_preview();
        }
        self.save_now(false);
        let now = now_ms();
        let mut id = new_project_id(now);
        let mut n = 1u64;
        while project_exists(&self.projects_dir, &id) {
            id = format!("p_{}_{}", now, n);
            n += 1;
        }
        let mut canvas = blank_canvas_with_bg(w.clamp(64, 4096), h.clamp(64, 4096), self.new_bg);
        let display = format!("Artwork {}", now % 100000);
        match save_project_named(&self.projects_dir, &id, &mut canvas, now, &display) {
            Ok(()) => {
                self.install_canvas(canvas, id);
                self.notify("New canvas created");
            }
            Err(e) => self.notify(format!("New canvas failed: {e}")),
        }
    }

    pub fn open_project(&mut self, id: String) {
        if self.dialog == Dialog::Filters {
            self.cancel_filter_preview();
        }
        if id == self.project_id && !id.is_empty() {
            self.enter_canvas();
            return;
        }
        self.save_now(false);
        match load_project(&self.projects_dir, &id) {
            Ok(canvas) => {
                self.install_canvas(canvas, id);
                self.notify("Project opened");
            }
            Err(e) => self.notify(format!("Open failed: {e}")),
        }
    }

    pub fn delete_gallery_project(&mut self, id: &str) {
        let current = self.project_id == id;
        let screen_before = self.screen;
        let dialog_before = self.dialog;
        if current {
            self.dirty = false;
            if self.dialog == Dialog::Filters {
                self.filter_orig = None;
                self.filter_action = None;
            }
        }
        if let Err(e) = delete_project(&self.projects_dir, id) {
            self.notify(format!("Delete failed: {e}"));
            return;
        }
        if current {
            self.install_canvas(blank_canvas(1080, 1920), String::new());
            self.screen = screen_before;
            self.dialog = if dialog_before == Dialog::Gallery { Dialog::Gallery } else { Dialog::None };
        }
        if self.gallery_focus.as_deref() == Some(id) {
            self.gallery_focus = None;
        }
        if self.rename_target.as_deref() == Some(id) {
            self.rename_target = None;
            self.rename_buf.clear();
            self.rename_upper = false;
        }
        self.reload_gallery();
        self.confirm_delete = None;
        self.notify("Project deleted");
    }

    pub fn rename_gallery_project(&mut self, id: &str, name: &str) {
        if let Err(e) = rename_project(&self.projects_dir, id, name) {
            self.notify(format!("Rename failed: {e}"));
        } else {
            self.notify("Project renamed");
        }
        self.rename_target = None;
        self.rename_buf.clear();
        self.rename_upper = false;
        self.reload_gallery();
    }

    pub fn duplicate_gallery_project(&mut self, id: &str) {
        let now = now_ms();
        let mut dst = new_project_id(now);
        let mut n = 1u64;
        while project_exists(&self.projects_dir, &dst) {
            dst = format!("p_{}_{}", now, n);
            n += 1;
        }
        if let Err(e) = duplicate_project(&self.projects_dir, id, &dst) {
            self.notify(format!("Duplicate failed: {e}"));
        } else {
            self.notify("Project duplicated");
        }
        self.reload_gallery();
    }

    pub fn set_gallery_sort(&mut self, mode: ProjectSort) {
        self.gallery_sort = mode;
        self.reload_gallery();
    }

    pub fn reload_gallery(&mut self) {
        let mut list = list_projects(&self.projects_dir);
        sort_projects(&mut list, self.gallery_sort);
        self.gallery = list
            .into_iter()
            .map(|info| GalleryEntry { info, thumb: None })
            .collect();
        if let Some(focus) = &self.gallery_focus {
            if !self.gallery.iter().any(|g| &g.info.id == focus) {
                self.gallery_focus = None;
            }
        }
        self.confirm_delete = None;
        let pages = self.gallery_pages();
        if self.gallery_page >= pages {
            self.gallery_page = pages.saturating_sub(1);
        }
    }

    pub fn gallery_pages(&self) -> usize {
        ((self.gallery.len() + GALLERY_PAGE_SIZE - 1) / GALLERY_PAGE_SIZE).max(1)
    }

    pub fn ensure_gallery_thumb(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(entry) = self.gallery.get_mut(idx) else {
            return;
        };
        if entry.thumb.is_some() {
            return;
        }
        let Some(thumb) = entry.info.thumbnail.as_ref() else {
            return;
        };
        let mut pixels =
            Vec::with_capacity(thumb.width as usize * thumb.height as usize);
        for c in thumb.pixels.chunks_exact(4) {
            pixels.push(egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
        }
        if pixels.len() != thumb.width as usize * thumb.height as usize {
            return;
        }
        let image = egui::ColorImage {
            size: [thumb.width as usize, thumb.height as usize],
            pixels,
        };
        let tex = ctx.load_texture(
            format!("thumb_{}", entry.info.id),
            image,
            egui::TextureOptions::LINEAR,
        );
        entry.thumb = Some(tex);
    }

    pub fn refresh_imports(&mut self) {
        self.import_files.clear();
        let _ = fs::create_dir_all(&self.import_dir);
        if let Ok(rd) = fs::read_dir(&self.import_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                    let name = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("image")
                        .to_string();
                    self.import_files.push(ImportFile { name, path: p });
                }
            }
        }
        self.import_files.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub fn import_as_layer(&mut self, index: usize) {
        let Some(file) = self.import_files.get(index) else {
            return;
        };
        let name = file.name.clone();
        match import_image_file(&file.path) {
            Ok((w, h, pixels)) => {
                if self.project_id.is_empty() {
                    self.create_project(w.clamp(64, 4096), h.clamp(64, 4096));
                }
                let fitted = fit_center_rgba(&pixels, w, h, self.canvas.width, self.canvas.height);
                let before = self.canvas.snapshot();
                match self
                    .canvas
                    .add_layer_with_pixels(format!("Import: {name}"), fitted)
                {
                    Ok(_) => {
                        self.canvas.mark_all_dirty();
                        let after = self.canvas.snapshot();
                        self.history
                            .push(HistoryEntry::Structural { before, after });
                        self.mark_dirty();
                        self.dialog = Dialog::None;
                        self.screen = Screen::Canvas;
                        self.notify(format!("Imported {name}"));
                    }
                    Err(e) => self.notify(format!("Import failed: {e}")),
                }
            }
            Err(e) => self.notify(format!("Import failed: {e}")),
        }
    }

    // ------------------------------------------------------------------
    // History / layers
    // ------------------------------------------------------------------

    pub fn push_structural_snapshot(&mut self, before: CanvasSnapshot) {
        let after = self.canvas.snapshot();
        self.history
            .push(HistoryEntry::Structural { before, after });
        self.mark_dirty();
    }

    pub fn push_tiles(&mut self, diff: Option<TileDiff>) {
        if let Some(d) = diff {
            if !d.is_empty() {
                self.history.push(HistoryEntry::Tiles(d));
                self.mark_dirty();
            }
        }
    }

    pub fn structural<F: FnOnce(&mut Canvas)>(&mut self, f: F) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        f(&mut self.canvas);
        let after = self.canvas.snapshot();
        self.history
            .push(HistoryEntry::Structural { before, after });
        self.mark_dirty();
    }

    pub fn undo(&mut self) {
        if self.canvas.edit_active() {
            self.notify("Finish the current stroke first");
            return;
        }
        self.finish_layer_edit();
        if self.history.undo(&mut self.canvas) {
            self.mark_dirty();
            self.layer_thumbs.clear();
            self.vector_selected = None;
            self.notify("Undo");
        }
    }

    pub fn redo(&mut self) {
        if self.canvas.edit_active() {
            self.notify("Finish the current stroke first");
            return;
        }
        self.finish_layer_edit();
        if self.history.redo(&mut self.canvas) {
            self.mark_dirty();
            self.layer_thumbs.clear();
            self.vector_selected = None;
            self.notify("Redo");
        }
    }

    pub fn modify_layer<F: FnOnce(&mut doodle_core::layer::Layer)>(&mut self, id: u64, f: F) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        if let Some(idx) = self.canvas.layer_index_by_id(id) {
            f(&mut self.canvas.layers[idx]);
            self.canvas.mark_all_dirty();
            let after = self.canvas.snapshot();
            self.history
                .push(HistoryEntry::Structural { before, after });
            self.mark_dirty();
        }
    }

    pub fn begin_layer_edit(&mut self) {
        if self.layer_edit_before.is_none() {
            self.layer_edit_before = Some(self.canvas.snapshot());
        }
    }

    pub fn set_layer_opacity_live(&mut self, id: u64, opacity: f32) {
        if let Some(idx) = self.canvas.layer_index_by_id(id) {
            self.canvas.layers[idx].opacity = opacity.clamp(0.0, 1.0);
            self.canvas.mark_all_dirty();
            self.dirty = true;
        }
    }

    pub fn finish_layer_edit(&mut self) {
        if let Some(before) = self.layer_edit_before.take() {
            let after = self.canvas.snapshot();
            self.history
                .push(HistoryEntry::Structural { before, after });
            self.mark_dirty();
        }
    }

    pub fn set_active_layer(&mut self, idx: usize) {
        if idx < self.canvas.layers.len() {
            self.finish_layer_edit();
            if self.canvas.active != idx {
                self.canvas.active = idx;
                self.mark_dirty();
            }
        }
    }

    pub fn refresh_layer_thumbs(&mut self, ctx: &egui::Context) {
        let ids: Vec<u64> = self.canvas.layers.iter().map(|l| l.id).collect();
        self.layer_thumbs.retain(|id, _| ids.contains(id));
        let mut missing: Vec<(u64, egui::ColorImage)> = Vec::new();
        for layer in &self.canvas.layers {
            if self.layer_thumbs.contains_key(&layer.id) {
                continue;
            }
            let lw = layer.width.max(1);
            let lh = layer.height.max(1);
            let max_side = 96.0f32;
            let scale = (max_side / lw.max(lh) as f32).min(1.0);
            let tw = ((lw as f32 * scale).round() as usize).clamp(1, 96);
            let th = ((lh as f32 * scale).round() as usize).clamp(1, 96);
            let mut pixels = Vec::with_capacity(tw * th);
            for ty in 0..th {
                let sy = (((ty as f32 + 0.5) * lh as f32 / th as f32) as usize).min(lh as usize - 1);
                for tx in 0..tw {
                    let sx = (((tx as f32 + 0.5) * lw as f32 / tw as f32) as usize)
                        .min(lw as usize - 1);
                    let i = (sy * lw as usize + sx) * 4;
                    let p = &layer.pixels[i..i + 4];
                    pixels.push(egui::Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]));
                }
            }
            missing.push((
                layer.id,
                egui::ColorImage {
                    size: [tw, th],
                    pixels,
                },
            ));
        }
        for (id, image) in missing {
            let tex = ctx.load_texture(
                format!("layer_thumb_{id}"),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.layer_thumbs.insert(id, tex);
        }
    }

    pub fn vector_duplicate_selected(&mut self) {
        let Some(id) = self.vector_selected else {
            self.notify("Select a vector element first");
            return;
        };
        let before = self.canvas.snapshot();
        if let Some(new_id) = self.canvas.duplicate_vector(id) {
            let after = self.canvas.snapshot();
            self.history.push(HistoryEntry::Structural { before, after });
            self.vector_selected = Some(new_id);
            self.mark_dirty();
            self.notify("Vector element duplicated");
        }
    }

    pub fn vector_delete_selected(&mut self) {
        let Some(id) = self.vector_selected else {
            self.notify("Select a vector element first");
            return;
        };
        let before = self.canvas.snapshot();
        if self.canvas.remove_vector(id) {
            let after = self.canvas.snapshot();
            self.history.push(HistoryEntry::Structural { before, after });
            self.vector_selected = None;
            self.mark_dirty();
            self.notify("Vector element deleted");
        }
    }

    pub fn vector_restyle_selected(&mut self) {
        let Some(id) = self.vector_selected else {
            self.notify("Select a vector element first");
            return;
        };
        let before = self.canvas.snapshot();
        if self.canvas.restyle_vector(
            id,
            self.primary,
            self.brush_params.size,
            self.shape_filled,
        ) {
            let after = self.canvas.snapshot();
            self.history.push(HistoryEntry::Structural { before, after });
            self.mark_dirty();
            self.notify("Vector style updated");
        }
    }

    pub fn vector_rasterize_active(&mut self) {
        let idx = self.canvas.active.min(self.canvas.layers.len().saturating_sub(1));
        if self.canvas.layers[idx].vectors.is_none() {
            self.notify("Active layer is already raster");
            return;
        }
        let before = self.canvas.snapshot();
        if self.canvas.rasterize_vector_layer(idx) {
            let after = self.canvas.snapshot();
            self.history.push(HistoryEntry::Structural { before, after });
            self.vector_selected = None;
            self.mark_dirty();
            self.notify("Vector layer rasterized");
        }
    }

    pub fn layer_add(&mut self) {
        self.structural(|c| {
            c.add_layer_above();
        });
        self.notify("Layer added");
    }

    pub fn layer_duplicate(&mut self) {
        self.structural(|c| {
            c.duplicate_active();
        });
        self.notify("Layer duplicated");
    }

    pub fn layer_delete(&mut self) {
        if self.canvas.layers.len() <= 1 {
            self.notify("Cannot delete the only layer");
            return;
        }
        self.structural(|c| {
            c.delete_active();
        });
        self.vector_selected = None;
        self.notify("Layer deleted");
    }

    pub fn layer_move_up(&mut self) {
        let before = self.canvas.snapshot();
        if self.canvas.move_layer_up() {
            let after = self.canvas.snapshot();
            self.history
                .push(HistoryEntry::Structural { before, after });
            self.mark_dirty();
        }
    }

    pub fn layer_move_down(&mut self) {
        let before = self.canvas.snapshot();
        if self.canvas.move_layer_down() {
            let after = self.canvas.snapshot();
            self.history
                .push(HistoryEntry::Structural { before, after });
            self.mark_dirty();
        }
    }

    pub fn layer_merge_down(&mut self) {
        let before = self.canvas.snapshot();
        if self.canvas.merge_down() {
            let after = self.canvas.snapshot();
            self.history
                .push(HistoryEntry::Structural { before, after });
            self.vector_selected = None;
            self.mark_dirty();
            self.notify("Merged down");
        } else {
            self.notify("Nothing below to merge into");
        }
    }

    pub fn layer_clear(&mut self) {
        let idx = self.canvas.active.min(self.canvas.layers.len().saturating_sub(1));
        if self.canvas.layers[idx].vectors.is_some() {
            self.finish_layer_edit();
            let before = self.canvas.snapshot();
            self.canvas.clear_active();
            let after = self.canvas.snapshot();
            self.history.push(HistoryEntry::Structural { before, after });
            self.vector_selected = None;
            self.mark_dirty();
            self.notify("Vector layer cleared");
            return;
        }
        if let Some(diff) = tools::clear_layer(&mut self.canvas) {
            self.push_tiles(Some(diff));
            self.notify("Layer cleared");
        } else {
            self.notify("Layer already empty");
        }
    }

    pub fn layer_flip(&mut self, horizontal: bool) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        let changed = if horizontal {
            ops::flip_layer_horizontal(&mut self.canvas)
        } else {
            ops::flip_layer_vertical(&mut self.canvas)
        };
        if changed {
            self.push_structural_snapshot(before);
            self.notify(if horizontal {
                "Layer flipped horizontally"
            } else {
                "Layer flipped vertically"
            });
        }
    }

    pub fn layer_merge_visible(&mut self) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        if ops::merge_visible(&mut self.canvas) {
            self.push_structural_snapshot(before);
            self.notify("Merged visible layers");
        } else {
            self.notify("Need at least two visible layers");
        }
    }

    pub fn fill_selection_with_primary(&mut self) {
        let color = self.primary;
        if let Some(diff) = tools::fill_selection(&mut self.canvas, color, 1.0) {
            self.push_tiles(Some(diff));
            self.notify("Filled");
        }
    }

    pub fn delete_selection(&mut self) {
        if let Some(diff) = ops::delete_selection(&mut self.canvas) {
            self.push_tiles(Some(diff));
            self.notify("Cleared selection");
        }
    }

    pub fn copy_selection(&mut self) {
        match ops::copy_selection(&self.canvas) {
            Some(clip) => {
                let (w, h) = (clip.width, clip.height);
                self.clipboard = Some(clip);
                self.notify(format!("Copied {} x {}", w, h));
            }
            None => self.notify("Nothing to copy"),
        }
    }

    pub fn cut_selection(&mut self) {
        let Some(clip) = ops::copy_selection(&self.canvas) else {
            self.notify("Nothing to cut");
            return;
        };
        self.clipboard = Some(clip);
        if let Some(diff) = ops::delete_selection(&mut self.canvas) {
            self.push_tiles(Some(diff));
            self.notify("Cut");
        } else {
            self.notify("Selection is locked or empty");
        }
    }

    pub fn paste_clipboard(&mut self) {
        let Some(clip) = self.clipboard.clone() else {
            self.notify("Clipboard is empty - copy a selection first");
            return;
        };
        self.finish_layer_edit();
        let x = ((self.canvas.width as i32 - clip.width as i32) / 2).max(0);
        let y = ((self.canvas.height as i32 - clip.height as i32) / 2).max(0);
        let before = self.canvas.snapshot();
        if ops::paste_clipboard(&mut self.canvas, &clip, x, y).is_none() {
            self.notify("Paste failed");
            return;
        }
        let x1 = (x + clip.width as i32).min(self.canvas.width as i32);
        let y1 = (y + clip.height as i32).min(self.canvas.height as i32);
        self.canvas.selection = Selection::rect(
            self.canvas.width,
            self.canvas.height,
            x as f32,
            y as f32,
            x1 as f32,
            y1 as f32,
        );
        self.push_structural_snapshot(before);
        self.select_tool(Tool::Move);
        self.notify("Pasted - drag to position");
    }

    pub fn apply_selection(&mut self, sel: Option<Selection>) {
        match (self.canvas.selection.take(), sel) {
            (Some(prev), Some(next)) => {
                self.canvas.selection = prev.combine(&next, self.selection_mode);
            }
            (_, next) => {
                self.canvas.selection = next;
            }
        }
    }

    pub fn clear_selection(&mut self) {
        self.canvas.selection = None;
        self.notify("Deselected");
    }

    pub fn select_all(&mut self) {
        let (w, h) = (self.canvas.width, self.canvas.height);
        self.canvas.selection = Some(Selection::all(w, h));
        self.notify("Selected all");
    }

    pub fn invert_selection(&mut self) {
        let (w, h) = (self.canvas.width, self.canvas.height);
        match self.canvas.selection.take() {
            Some(sel) => self.canvas.selection = Some(sel.inverted()),
            None => self.canvas.selection = Some(Selection::all(w, h)),
        }
        self.notify("Inverted selection");
    }

    // ------------------------------------------------------------------
    // Tool / color / brush
    // ------------------------------------------------------------------

    fn cancel_vector_drag(&mut self) {
        if let Some(orig) = self.vector_orig.take() {
            self.canvas.restore(&orig);
            self.mark_dirty();
        }
    }

    pub fn select_tool(&mut self, tool: Tool) {
        if let Some(kind) = tool.brush_kind() {
            self.select_brush_kind(kind);
            return;
        }
        if self.tool == tool {
            return;
        }
        self.finish_layer_edit();
        self.cancel_vector_drag();
        if tool != Tool::Vector {
            self.vector_selected = None;
        }
        self.tool = tool;
        self.touch.reset();
    }

    pub fn select_group(&mut self, group: ToolGroup) {
        let tool = match group {
            ToolGroup::Brush => self.last_paint_tool,
            _ => group.default_tool(),
        };
        self.select_tool(tool);
    }

    pub fn select_brush_kind(&mut self, kind: BrushKind) {
        self.finish_layer_edit();
        self.cancel_vector_drag();
        self.vector_selected = None;
        if self.brush != kind {
            self.brush_cache.insert(self.brush, self.brush_params);
            let params = self
                .brush_cache
                .get(&kind)
                .copied()
                .unwrap_or_else(|| BrushParams::for_kind(kind));
            self.brush = kind;
            self.brush_params = params;
        }
        let tool = Tool::from_brush(kind);
        if kind.is_paint() {
            self.last_paint_tool = tool;
        }
        self.tool = tool;
        self.recent_brushes.retain(|b| *b != kind);
        self.recent_brushes.insert(0, kind);
        self.recent_brushes.truncate(8);
        self.rebuild_stroke_runtime();
        self.touch.reset();
    }

    pub fn rebuild_stroke_runtime(&mut self) {
        self.stroke = StrokeRuntime::new(self.brush, self.brush_params, self.primary, self.symmetry);
    }

    pub fn add_recent(&mut self, color: Color) {
        self.recent_colors.retain(|c| *c != color);
        self.recent_colors.insert(0, color);
        if self.recent_colors.len() > 14 {
            self.recent_colors.truncate(14);
        }
    }

    pub fn set_primary_from_pick(&mut self, color: Color) {
        self.primary = color;
        self.add_recent(color);
        if self.dialog == Dialog::Color && !self.color_target_secondary {
            self.set_color_edit(color);
        }
    }

    pub fn swap_colors(&mut self) {
        std::mem::swap(&mut self.primary, &mut self.secondary);
        self.sync_color_from_target();
    }

    pub fn sync_color_from_target(&mut self) {
        self.color_edit = if self.color_target_secondary {
            self.secondary
        } else {
            self.primary
        };
        self.hex_editing = false;
        self.palette_sel = None;
    }

    pub fn color_result(&self) -> Color {
        self.color_edit
    }

    pub fn set_color_edit(&mut self, c: Color) {
        self.color_edit = c;
        let (h, s, v) = c.to_hsv();
        if s > 0.01 && v > 0.01 {
            self.color_hue = h;
        }
        self.hex_editing = false;
        self.palette_sel = None;
    }

    pub fn accept_color(&mut self) {
        let c = self.color_result();
        if self.color_target_secondary {
            self.secondary = c;
        } else {
            self.primary = c;
        }
        self.add_recent(c);
        self.notify("Color set");
        self.close_dialog();
    }

    // ------------------------------------------------------------------
    // Dialogs / filters
    // ------------------------------------------------------------------

    pub fn open_dialog(&mut self, dialog: Dialog) {
        if self.dialog == Dialog::Filters && dialog != Dialog::Filters {
            self.cancel_filter_preview();
        }
        if self.dialog == Dialog::Transform && dialog != Dialog::Transform {
            self.cancel_transform();
        }
        self.confirm_delete = None;
        self.dialog = dialog;
        match dialog {
            Dialog::Gallery => self.reload_gallery(),
            Dialog::Import => self.refresh_imports(),
            Dialog::Color => {
                self.sync_color_from_target();
            }
            Dialog::Filters => {
                self.save_now(false);
                if self.filter_orig.is_none() {
                    self.filter_orig = Some(self.canvas.snapshot());
                }
                self.filter_params = self.filter_kind.params();
                self.preview_filter();
            }
            Dialog::Transform => {
                self.save_now(false);
                if self.transform_orig.is_none() {
                    self.transform_orig = Some(self.canvas.snapshot());
                }
                self.transform_params = TransformParams::default();
                self.transform_dirty = false;
            }
            Dialog::Playback => {
                self.playback.record_canvas(&mut self.canvas, "Current");
                self.playback_index = self.playback.len().saturating_sub(1);
                self.playback_playing = false;
                self.playback_last_tick = self.time;
                self.playback_tex_idx = None;
            }
            _ => {}
        }
    }

    pub fn close_dialog(&mut self) {
        self.finish_layer_edit();
        if self.dialog == Dialog::Filters {
            self.cancel_filter_preview();
        }
        if self.dialog == Dialog::Transform {
            self.cancel_transform();
        }
        if self.dialog == Dialog::Settings {
            self.save_user_settings();
        }
        if self.dialog == Dialog::Playback {
            self.playback_playing = false;
        }
        if self.dialog == Dialog::Gallery {
            self.gallery_focus = None;
            self.rename_target = None;
            self.rename_buf.clear();
            self.rename_upper = false;
        }
        self.confirm_delete = None;
        self.dialog = Dialog::None;
    }

    pub fn preview_filter(&mut self) {
        if self.dialog != Dialog::Filters {
            return;
        }
        let Some(orig) = self.filter_orig.clone() else {
            return;
        };
        self.canvas.restore(&orig);
        let _ = apply_filter(&mut self.canvas, self.filter_kind, self.filter_params);
        self.filter_dirty = false;
    }

    pub fn cancel_filter_preview(&mut self) {
        if let Some(orig) = self.filter_orig.take() {
            self.canvas.restore(&orig);
        }
        self.filter_action = None;
        self.filter_dirty = false;
        self.dialog = Dialog::None;
    }

    pub fn apply_filters(&mut self) {
        let orig = self.filter_orig.take();
        if let Some(orig) = orig {
            self.canvas.restore(&orig);
        }
        let diff = apply_filter(&mut self.canvas, self.filter_kind, self.filter_params);
        let had_change = diff.as_ref().map(|d| !d.is_empty()).unwrap_or(false);
        self.push_tiles(diff);
        self.filter_action = None;
        self.filter_dirty = false;
        self.dialog = Dialog::None;
        if had_change {
            self.notify("Filter applied");
        } else {
            self.notify("No change");
        }
    }

    // ------------------------------------------------------------------
    // Canvas operations and move preview
    // ------------------------------------------------------------------

    pub fn canvas_rotate(&mut self, clockwise: bool) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        if ops::rotate_canvas(&mut self.canvas, clockwise) {
            self.view = ViewState::default();
            self.touch.reset();
            self.resize_w = self.canvas.width;
            self.resize_h = self.canvas.height;
            self.push_structural_snapshot(before);
            self.notify(if clockwise {
                "Rotated canvas 90 deg clockwise"
            } else {
                "Rotated canvas 90 deg counter-clockwise"
            });
        }
    }

    pub fn canvas_flip(&mut self, horizontal: bool) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        let changed = if horizontal {
            ops::flip_canvas_horizontal(&mut self.canvas)
        } else {
            ops::flip_canvas_vertical(&mut self.canvas)
        };
        if changed {
            self.push_structural_snapshot(before);
            self.notify(if horizontal {
                "Flipped canvas horizontally"
            } else {
                "Flipped canvas vertically"
            });
        }
    }

    pub fn canvas_trim(&mut self) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        if ops::trim_transparent(&mut self.canvas) {
            self.view = ViewState::default();
            self.touch.reset();
            self.resize_w = self.canvas.width;
            self.resize_h = self.canvas.height;
            self.push_structural_snapshot(before);
            self.notify("Trimmed transparent edges");
        } else {
            self.notify("Nothing to trim");
        }
    }

    pub fn canvas_resize(&mut self, w: u32, h: u32) {
        self.finish_layer_edit();
        let before = self.canvas.snapshot();
        if ops::resize_canvas(&mut self.canvas, w, h) {
            self.view = ViewState::default();
            self.touch.reset();
            self.resize_w = self.canvas.width;
            self.resize_h = self.canvas.height;
            self.push_structural_snapshot(before);
            self.notify(format!("Resized canvas to {} x {}", w, h));
        } else {
            self.notify("Enter a different size between 1 and 8192");
        }
    }

    pub fn begin_move(&mut self) {
        self.finish_layer_edit();
        self.move_base = Some(self.canvas.snapshot());
        self.move_sel_base = self.canvas.selection.clone();
        self.move_delta = (0, 0);
    }

    pub fn update_move(&mut self, dx: i32, dy: i32) {
        if self.move_delta == (dx, dy) {
            return;
        }
        let Some(base) = self.move_base.clone() else {
            return;
        };
        let sel_base = self.move_sel_base.clone();
        self.canvas.restore(&base);
        if let Some(sel) = sel_base.clone() {
            self.canvas.selection = Some(sel);
        }
        ops::translate_active(&mut self.canvas, dx, dy);
        self.canvas.selection = sel_base
            .as_ref()
            .and_then(|s| s.translated(dx, dy));
        self.move_delta = (dx, dy);
        self.dirty = true;
    }

    pub fn finish_move(&mut self) -> bool {
        let before = self.move_base.take();
        let delta = self.move_delta;
        self.move_sel_base = None;
        self.move_delta = (0, 0);
        if let Some(before) = before {
            if delta != (0, 0) {
                let after = self.canvas.snapshot();
                self.history
                    .push(HistoryEntry::Structural { before, after });
                self.mark_dirty();
                self.notify("Moved");
                return true;
            }
        }
        false
    }

    pub fn cancel_move(&mut self) {
        let Some(base) = self.move_base.take() else {
            self.move_delta = (0, 0);
            self.move_sel_base = None;
            return;
        };
        let sel_base = self.move_sel_base.take();
        self.move_delta = (0, 0);
        self.canvas.restore(&base);
        self.canvas.selection = sel_base;
    }

    // ------------------------------------------------------------------
    // View transform
    // ------------------------------------------------------------------

    pub fn transform(&self) -> CanvasTransform {
        let vp_x0 = 0.0f32;
        let vp_y0 = self.top_h();
        let vp_x1 = self.screen_pt[0].max(1.0);
        let vp_y1 = (self.screen_pt[1] - self.bottom_h()).max(vp_y0 + 1.0);
        let vw = (vp_x1 - vp_x0).max(1.0);
        let vh = (vp_y1 - vp_y0).max(1.0);
        let avail_w = (vw - 16.0).max(8.0);
        let avail_h = (vh - 16.0).max(8.0);
        let fit_scale = (avail_w / self.canvas.width as f32)
            .min(avail_h / self.canvas.height as f32)
            .max(1e-5);
        CanvasTransform {
            canvas_w: self.canvas.width as f32,
            canvas_h: self.canvas.height as f32,
            vp_center: [vp_x0 + vw * 0.5, vp_y0 + vh * 0.5],
            vp_rect: [vp_x0, vp_y0, vp_x1, vp_y1],
            fit_scale,
            zoom: self.view.zoom,
            rotation: self.view.rotation,
            offset: self.view.offset,
        }
    }

    pub fn screen_to_canvas_pt(&self, p: [f32; 2]) -> [f32; 2] {
        self.transform().screen_to_canvas_pt(p)
    }

    pub fn zoom_rotate_about(&mut self, anchor_pt: [f32; 2], new_zoom: f32, new_rotation: f32) {
        let ct = self.transform();
        let c = ct.screen_to_canvas_pt(anchor_pt);
        let zoom = new_zoom.clamp(0.05, 64.0);
        let s = ct.fit_scale * zoom;
        let dx = (c[0] - ct.canvas_w * 0.5) * s;
        let dy = (c[1] - ct.canvas_h * 0.5) * s;
        let (sin, cos) = new_rotation.sin_cos();
        let nx = ct.vp_center[0] + dx * cos - dy * sin;
        let ny = ct.vp_center[1] + dx * sin + dy * cos;
        self.view.zoom = zoom;
        self.view.rotation = new_rotation;
        self.view.offset = [anchor_pt[0] - nx, anchor_pt[1] - ny];
    }

    pub fn gesture_transform(
        &mut self,
        old_mid: [f32; 2],
        new_mid: [f32; 2],
        new_zoom: f32,
        new_rotation: f32,
    ) {
        self.zoom_rotate_about(old_mid, new_zoom, new_rotation);
        self.view.offset[0] += new_mid[0] - old_mid[0];
        self.view.offset[1] += new_mid[1] - old_mid[1];
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let top = self.top_h();
        let center = [
            self.screen_pt[0] * 0.5,
            top + (self.screen_pt[1] - top - self.bottom_h()).max(1.0) * 0.5,
        ];
        let z = self.view.zoom * factor;
        let r = self.view.rotation;
        self.zoom_rotate_about(center, z, r);
    }

    pub fn reset_view(&mut self) {
        self.view = ViewState::default();
    }

    pub fn rotate_view_90(&mut self) {
        self.view.rotation += PI * 0.5;
        self.view.offset = [0.0, 0.0];
    }
}

pub fn blank_canvas(w: u32, h: u32) -> Canvas {
    blank_canvas_with_bg(w, h, CanvasBg::White)
}

pub fn blank_canvas_with_bg(w: u32, h: u32, bg: CanvasBg) -> Canvas {
    let mut c = Canvas::new(w, h);
    if let Some(color) = bg.fill() {
        c.active_layer_mut().fill(color);
    }
    c.mark_all_dirty();
    c
}

fn default_palette() -> Vec<Color> {
    vec![
        Color::BLACK,
        Color::WHITE,
        Color::rgb(116, 116, 116),
        Color::rgb(66, 44, 36),
        Color::rgb(242, 78, 66),
        Color::rgb(255, 146, 54),
        Color::rgb(255, 215, 78),
        Color::rgb(130, 214, 90),
        Color::rgb(56, 196, 170),
        Color::rgb(74, 190, 255),
        Color::rgb(66, 112, 255),
        Color::rgb(146, 96, 255),
        Color::rgb(236, 112, 196),
        Color::rgb(255, 168, 196),
        Color::rgb(255, 236, 216),
        Color::rgb(182, 146, 110),
        Color::rgb(32, 60, 84),
        Color::rgb(22, 112, 122),
        Color::rgb(28, 84, 42),
        Color::rgb(124, 36, 32),
        Color::rgb(48, 36, 74),
        Color::rgb(22, 22, 26),
        Color::rgb(210, 220, 230),
        Color::rgb(254, 246, 156),
    ]
}

fn default_recent() -> Vec<Color> {
    vec![
        Color::BLACK,
        Color::WHITE,
        Color::new(239, 68, 68, 255),
        Color::new(249, 115, 22, 255),
        Color::new(250, 204, 21, 255),
        Color::new(34, 197, 94, 255),
        Color::new(34, 211, 238, 255),
        Color::new(59, 130, 246, 255),
        Color::new(168, 85, 247, 255),
        Color::new(236, 72, 153, 255),
        Color::new(146, 64, 14, 255),
        Color::new(128, 128, 128, 255),
    ]
}
