use std::f32::consts::PI;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use doodle_core::brush::{BrushKind, BrushParams, StrokeRuntime, Symmetry};
use doodle_core::canvas::{Canvas, CanvasSnapshot, TileDiff};
use doodle_core::color::Color;
use doodle_core::filter::{apply_filter, FilterKind, FilterParams};
use doodle_core::history::{History, HistoryEntry};
use doodle_core::project::{
    delete_project, export_jpeg, export_png, fit_center_rgba, import_image_file, list_projects,
    load_project, new_project_id, project_exists, save_project, ProjectInfo,
};
use doodle_core::tools::{self, FillOptions};

use crate::input::TouchState;

pub const TOP_H: f32 = 40.0;
pub const BOTTOM_H: f32 = 176.0;
pub const GALLERY_PAGE_SIZE: usize = 4;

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
    Eraser,
    Smudge,
    Blur,
    Bucket,
    Gradient,
    Eyedropper,
    SelectRect,
    SelectLasso,
    MagicWand,
}

impl Tool {
    pub const ALL: [Tool; 14] = [
        Tool::Pen,
        Tool::Pencil,
        Tool::Marker,
        Tool::Brush,
        Tool::Airbrush,
        Tool::Eraser,
        Tool::Smudge,
        Tool::Blur,
        Tool::Bucket,
        Tool::Gradient,
        Tool::Eyedropper,
        Tool::SelectRect,
        Tool::SelectLasso,
        Tool::MagicWand,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pen => "Pen",
            Tool::Pencil => "Pencil",
            Tool::Marker => "Marker",
            Tool::Brush => "Brush",
            Tool::Airbrush => "Airbrush",
            Tool::Eraser => "Eraser",
            Tool::Smudge => "Smudge",
            Tool::Blur => "Blur",
            Tool::Bucket => "Bucket",
            Tool::Gradient => "Gradient",
            Tool::Eyedropper => "Pick",
            Tool::SelectRect => "Rect Sel",
            Tool::SelectLasso => "Lasso",
            Tool::MagicWand => "Wand",
        }
    }

    pub fn brush_kind(self) -> Option<BrushKind> {
        match self {
            Tool::Pen => Some(BrushKind::Pen),
            Tool::Pencil => Some(BrushKind::Pencil),
            Tool::Marker => Some(BrushKind::Marker),
            Tool::Brush => Some(BrushKind::Brush),
            Tool::Airbrush => Some(BrushKind::Airbrush),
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
            BrushKind::Ink
            | BrushKind::Calligraphy
            | BrushKind::Chalk
            | BrushKind::Charcoal
            | BrushKind::Pastel
            | BrushKind::Watercolor
            | BrushKind::Neon
            | BrushKind::Pixel => Tool::Brush,
            BrushKind::Eraser => Tool::Eraser,
            BrushKind::Smudge => Tool::Smudge,
            BrushKind::Blur => Tool::Blur,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    Menu,
    Gallery,
    Layers,
    Color,
    Brush,
    Filters,
    CanvasSetup,
    Import,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAction {
    Apply,
    Cancel,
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
    pub projects_dir: PathBuf,
    pub export_dir: PathBuf,
    pub import_dir: PathBuf,

    pub tool: Tool,
    pub brush: BrushKind,
    pub brush_params: BrushParams,
    pub primary: Color,
    pub secondary: Color,
    pub recent_colors: Vec<Color>,
    pub symmetry: Symmetry,
    pub radial_count: u8,
    pub stroke: StrokeRuntime,
    pub fill_opts: FillOptions,
    pub gradient_radial: bool,
    pub gradient_opacity: f32,
    pub pick_sample_all: bool,

    pub screen_px: (u32, u32),
    pub screen_pt: [f32; 2],
    pub ppp: f32,
    pub view: ViewState,

    pub dialog: Dialog,
    pub gallery: Vec<GalleryEntry>,
    pub gallery_page: usize,
    pub new_w: u32,
    pub new_h: u32,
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
    pub color_hsv: [f32; 3],
    pub color_alpha: f32,

    pub egui_events: Vec<egui::Event>,
    pub touch: TouchState,
}

impl App {
    pub fn new_from_paths(
        projects_dir: PathBuf,
        export_dir: PathBuf,
        import_dir: PathBuf,
    ) -> Self {
        let _ = fs::create_dir_all(&projects_dir);
        let _ = fs::create_dir_all(&export_dir);
        let _ = fs::create_dir_all(&import_dir);

        let now = now_ms();
        let mut canvas: Option<Canvas> = None;
        let mut project_id = String::new();
        for info in list_projects(&projects_dir) {
            if let Ok(c) = load_project(&projects_dir, &info.id) {
                canvas = Some(c);
                project_id = info.id;
                break;
            }
        }
        let canvas = match canvas {
            Some(c) => c,
            None => {
                let mut id = new_project_id(now);
                let mut n = 1u64;
                while project_exists(&projects_dir, &id) {
                    id = format!("p_{}_{}", now, n);
                    n += 1;
                }
                let mut c = blank_canvas(1080, 1920);
                let _ = save_project(&projects_dir, &id, &mut c, now);
                project_id = id;
                c
            }
        };

        let primary = Color::BLACK;
        let secondary = Color::WHITE;
        let brush = BrushKind::Pen;
        let brush_params = BrushParams::for_kind(brush);
        let (h, s, v) = primary.to_hsv();
        let mut fill_opts = FillOptions::default();
        fill_opts.tolerance = 24;

        Self {
            canvas,
            history: History::new(),
            project_id,
            projects_dir,
            export_dir,
            import_dir,
            tool: Tool::Pen,
            brush,
            brush_params,
            primary,
            secondary,
            recent_colors: default_recent(),
            symmetry: Symmetry::None,
            radial_count: 6,
            stroke: StrokeRuntime::new(brush, brush_params, primary, Symmetry::None),
            fill_opts,
            gradient_radial: false,
            gradient_opacity: 1.0,
            pick_sample_all: true,
            screen_px: (1, 1),
            screen_pt: [420.0, 747.0],
            ppp: 1.0,
            view: ViewState::default(),
            dialog: Dialog::None,
            gallery: Vec::new(),
            gallery_page: 0,
            new_w: 1080,
            new_h: 1920,
            import_files: Vec::new(),
            confirm_delete: None,
            status: String::new(),
            status_time: -100.0,
            dirty: false,
            time: 0.0,
            filter_kind: FilterKind::BrightnessContrast,
            filter_params: FilterKind::BrightnessContrast.params(),
            filter_orig: None,
            filter_action: None,
            filter_dirty: false,
            color_target_secondary: false,
            color_hsv: [h, s, v],
            color_alpha: 1.0,
            egui_events: Vec::new(),
            touch: TouchState::default(),
        }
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
    }

    pub fn set_screen(&mut self, sw: u32, sh: u32) {
        if sw == 0 || sh == 0 {
            return;
        }
        if self.screen_px == (sw, sh) {
            return;
        }
        self.screen_px = (sw, sh);
        let ppp = ((sw.min(sh) as f32) / 420.0).clamp(1.2, 3.6);
        self.ppp = ppp;
        self.screen_pt = [sw as f32 / ppp, sh as f32 / ppp];
    }

    pub fn save_now(&mut self, announce: bool) {
        if !self.dirty && !announce {
            return;
        }
        if self.canvas.edit_active() {
            if announce {
                self.notify("Finish the current stroke first");
            }
            return;
        }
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

    pub fn export_image(&mut self, jpeg: bool) {
        let now = now_ms();
        let _ = fs::create_dir_all(&self.export_dir);
        let ext = if jpeg { "jpg" } else { "png" };
        let path = self
            .export_dir
            .join(format!("Doodle_{}_{}.{}", self.project_id, now, ext));
        let res = if jpeg {
            export_jpeg(&mut self.canvas, &path, 92, Color::WHITE)
        } else {
            export_png(&mut self.canvas, &path)
        };
        match res {
            Ok(()) => self.notify(format!("Exported {}", path.display())),
            Err(e) => self.notify(format!("Export failed: {e}")),
        }
    }

    // ------------------------------------------------------------------
    // Canvas / projects
    // ------------------------------------------------------------------

    pub fn install_canvas(&mut self, canvas: Canvas, id: String) {
        self.canvas = canvas;
        self.project_id = id;
        self.history.clear();
        self.dialog = Dialog::None;
        self.view = ViewState::default();
        self.stroke = StrokeRuntime::new(self.brush, self.brush_params, self.primary, self.symmetry);
        self.filter_orig = None;
        self.filter_action = None;
        self.filter_dirty = false;
        self.confirm_delete = None;
        self.dirty = false;
        self.touch.reset();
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
        let mut canvas = blank_canvas(w.clamp(64, 4096), h.clamp(64, 4096));
        match save_project(&self.projects_dir, &id, &mut canvas, now) {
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
        if id == self.project_id {
            self.dialog = Dialog::None;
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
        self.reload_gallery();
        self.confirm_delete = None;
        if current {
            if let Some(next) = self.gallery.first().map(|g| g.info.id.clone()) {
                match load_project(&self.projects_dir, &next) {
                    Ok(canvas) => self.install_canvas(canvas, next),
                    Err(_) => {
                        self.dirty = false;
                        self.create_project(self.new_w, self.new_h);
                    }
                }
            } else {
                self.dirty = false;
                self.create_project(self.new_w, self.new_h);
            }
        }
        self.notify("Project deleted");
    }

    pub fn reload_gallery(&mut self) {
        self.gallery = list_projects(&self.projects_dir)
            .into_iter()
            .map(|info| GalleryEntry { info, thumb: None })
            .collect();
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

    pub fn push_tiles(&mut self, diff: Option<TileDiff>) {
        if let Some(d) = diff {
            if !d.is_empty() {
                self.history.push(HistoryEntry::Tiles(d));
                self.mark_dirty();
            }
        }
    }

    pub fn structural<F: FnOnce(&mut Canvas)>(&mut self, f: F) {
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
        if self.history.undo(&mut self.canvas) {
            self.mark_dirty();
            self.notify("Undo");
        }
    }

    pub fn redo(&mut self) {
        if self.canvas.edit_active() {
            self.notify("Finish the current stroke first");
            return;
        }
        if self.history.redo(&mut self.canvas) {
            self.mark_dirty();
            self.notify("Redo");
        }
    }

    pub fn modify_layer<F: FnOnce(&mut doodle_core::layer::Layer)>(&mut self, id: u64, f: F) {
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
            self.mark_dirty();
            self.notify("Merged down");
        } else {
            self.notify("Nothing below to merge into");
        }
    }

    pub fn layer_clear(&mut self) {
        if let Some(diff) = tools::clear_layer(&mut self.canvas) {
            self.push_tiles(Some(diff));
            self.notify("Layer cleared");
        } else {
            self.notify("Layer already empty");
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
        if let Some(diff) = tools::delete_selection(&mut self.canvas) {
            self.push_tiles(Some(diff));
            self.notify("Cleared selection");
        }
    }

    pub fn clear_selection(&mut self) {
        self.canvas.selection = None;
        self.notify("Deselected");
    }

    pub fn select_all(&mut self) {
        let (w, h) = (self.canvas.width, self.canvas.height);
        self.canvas.selection = Some(doodle_core::selection::Selection::all(w, h));
        self.notify("Selected all");
    }

    pub fn invert_selection(&mut self) {
        let (w, h) = (self.canvas.width, self.canvas.height);
        match self.canvas.selection.take() {
            Some(sel) => self.canvas.selection = Some(sel.inverted()),
            None => self.canvas.selection = Some(doodle_core::selection::Selection::all(w, h)),
        }
        self.notify("Inverted selection");
    }

    // ------------------------------------------------------------------
    // Tool / color / brush
    // ------------------------------------------------------------------

    pub fn select_tool(&mut self, tool: Tool) {
        if self.tool == tool {
            return;
        }
        self.tool = tool;
        if let Some(kind) = tool.brush_kind() {
            self.brush = kind;
            self.brush_params = BrushParams::for_kind(kind);
            self.stroke = StrokeRuntime::new(kind, self.brush_params, self.primary, self.symmetry);
        }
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
            let (h, s, v) = color.to_hsv();
            self.color_hsv = [h, s, v];
            self.color_alpha = color.a as f32 / 255.0;
        }
    }

    pub fn swap_colors(&mut self) {
        std::mem::swap(&mut self.primary, &mut self.secondary);
        self.sync_color_from_target();
    }

    pub fn sync_color_from_target(&mut self) {
        let c = if self.color_target_secondary {
            self.secondary
        } else {
            self.primary
        };
        let (h, s, v) = c.to_hsv();
        self.color_hsv = [h, s, v];
        self.color_alpha = c.a as f32 / 255.0;
    }

    pub fn color_result(&self) -> Color {
        let base = Color::from_hsv(self.color_hsv[0], self.color_hsv[1], self.color_hsv[2]);
        let a = (self.color_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::new(base.r, base.g, base.b, a)
    }

    pub fn set_color_edit(&mut self, c: Color) {
        let (h, s, v) = c.to_hsv();
        self.color_hsv = [h, s, v];
        self.color_alpha = c.a as f32 / 255.0;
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
            _ => {}
        }
    }

    pub fn close_dialog(&mut self) {
        if self.dialog == Dialog::Filters {
            self.cancel_filter_preview();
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
    // View transform
    // ------------------------------------------------------------------

    pub fn transform(&self) -> CanvasTransform {
        let vp_x0 = 0.0f32;
        let vp_y0 = TOP_H;
        let vp_x1 = self.screen_pt[0].max(1.0);
        let vp_y1 = (self.screen_pt[1] - BOTTOM_H).max(vp_y0 + 1.0);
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

    pub fn canvas_to_screen_pt(&self, x: f32, y: f32) -> [f32; 2] {
        self.transform().canvas_to_screen_pt([x, y])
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

    pub fn zoom_by(&mut self, factor: f32) {
        let center = [
            self.screen_pt[0] * 0.5,
            TOP_H + (self.screen_pt[1] - TOP_H - BOTTOM_H).max(1.0) * 0.5,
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

    pub fn flush_input_events(&mut self) {
        self.egui_events.clear();
    }
}

pub fn blank_canvas(w: u32, h: u32) -> Canvas {
    let mut c = Canvas::new(w, h);
    c.active_layer_mut().fill(Color::WHITE);
    c.mark_all_dirty();
    c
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
