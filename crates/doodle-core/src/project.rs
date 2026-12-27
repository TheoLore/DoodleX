use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use serde::{Deserialize, Serialize};

use crate::blend::BlendMode;
use crate::canvas::Canvas;
use crate::color::Color;
use crate::layer::Layer;
use crate::vector::VectorElement;

pub const PROJECT_VERSION: u32 = 1;
const META_FILE: &str = "project.json";
const THUMB_FILE: &str = "thumb.png";
const COMPOSITE_FILE: &str = "composite.png";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LayerMeta {
    pub id: u64,
    pub name: String,
    pub opacity: f32,
    pub blend: BlendMode,
    pub visible: bool,
    pub alpha_locked: bool,
    pub clipping: bool,
    #[serde(default)]
    pub vectors: Option<Vec<VectorElement>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub active: usize,
    pub next_layer_id: u64,
    pub layers: Vec<LayerMeta>,
    #[serde(default)]
    pub next_vector_id: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct ProjectInfo {
    pub id: String,
    pub meta: ProjectMeta,
    pub thumbnail: Option<Thumbnail>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectSort {
    Recent,
    Oldest,
    Name,
    Size,
}

impl ProjectInfo {
    pub fn display_name(&self) -> &str {
        let name = self.meta.name.trim();
        if name.is_empty() {
            &self.id
        } else {
            name
        }
    }

    pub fn pixel_count(&self) -> u64 {
        self.meta.width as u64 * self.meta.height as u64
    }
}

pub fn sort_projects(list: &mut [ProjectInfo], mode: ProjectSort) {
    match mode {
        ProjectSort::Recent => list.sort_by(|a, b| {
            b.meta
                .updated_at
                .cmp(&a.meta.updated_at)
                .then_with(|| a.display_name().cmp(b.display_name()))
        }),
        ProjectSort::Oldest => list.sort_by(|a, b| {
            a.meta
                .updated_at
                .cmp(&b.meta.updated_at)
                .then_with(|| a.display_name().cmp(b.display_name()))
        }),
        ProjectSort::Name => list.sort_by(|a, b| {
            a.display_name()
                .to_lowercase()
                .cmp(&b.display_name().to_lowercase())
                .then_with(|| b.meta.updated_at.cmp(&a.meta.updated_at))
        }),
        ProjectSort::Size => list.sort_by(|a, b| {
            b.pixel_count()
                .cmp(&a.pixel_count())
                .then_with(|| b.meta.updated_at.cmp(&a.meta.updated_at))
        }),
    }
}

fn layer_file(id: u64) -> String {
    format!("layer_{}.png", id)
}

fn err_str<E: std::fmt::Display>(ctx: &str, e: E) -> String {
    format!("{}: {}", ctx, e)
}

/// Encode straight-alpha RGBA pixels as PNG.
pub fn encode_png(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    if pixels.len() != width as usize * height as usize * 4 {
        return Err(format!(
            "pixel buffer has {} bytes, expected {}",
            pixels.len(),
            width as usize * height as usize * 4
        ));
    }
    let mut out = Vec::new();
    let encoder = PngEncoder::new(&mut out);
    encoder
        .write_image(pixels, width, height, ExtendedColorType::Rgba8)
        .map_err(|e| err_str("encode png", e))?;
    Ok(out)
}

/// Decode PNG or JPEG bytes into straight-alpha RGBA.
pub fn decode_image(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::load_from_memory(bytes).map_err(|e| err_str("decode image", e))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw()))
}

pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| err_str("decode png", e))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw()))
}

/// Encode RGBA pixels as JPEG after flattening onto `background`.
pub fn encode_jpeg(
    pixels: &[u8],
    width: u32,
    height: u32,
    quality: u8,
    background: Color,
) -> Result<Vec<u8>, String> {
    if pixels.len() != width as usize * height as usize * 4 {
        return Err(format!(
            "pixel buffer has {} bytes, expected {}",
            pixels.len(),
            width as usize * height as usize * 4
        ));
    }
    let mut rgb = vec![0u8; width as usize * height as usize * 3];
    let bg = [background.r as f32, background.g as f32, background.b as f32];
    for (i, px) in pixels.chunks_exact(4).enumerate() {
        let a = px[3] as f32 / 255.0;
        for c in 0..3 {
            rgb[i * 3 + c] = (px[c] as f32 * a + bg[c] * (1.0 - a))
                .clamp(0.0, 255.0)
                .round() as u8;
        }
    }
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    encoder
        .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(|e| err_str("encode jpeg", e))?;
    Ok(out)
}

/// Bilinear resize on premultiplied alpha, returns straight-alpha RGBA.
pub fn resize_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let sw = sw.max(1);
    let sh = sh.max(1);
    let dw = dw.max(1);
    let dh = dh.max(1);
    if src.len() != sw as usize * sh as usize * 4 {
        return vec![0u8; dw as usize * dh as usize * 4];
    }
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut out = vec![0u8; dw as usize * dh as usize * 4];
    let sx = sw as f32 / dw as f32;
    let sy = sh as f32 / dh as f32;
    let sample = |x: i32, y: i32| -> [f32; 4] {
        let x = x.clamp(0, sw as i32 - 1) as usize;
        let y = y.clamp(0, sh as i32 - 1) as usize;
        let i = (y * sw as usize + x) * 4;
        let a = src[i + 3] as f32 / 255.0;
        [
            src[i] as f32 * a,
            src[i + 1] as f32 * a,
            src[i + 2] as f32 * a,
            a,
        ]
    };
    for dy in 0..dh {
        let fy = ((dy as f32 + 0.5) * sy - 0.5).clamp(0.0, sh as f32 - 1.0);
        let y0 = fy.floor() as i32;
        let ty = fy - y0 as f32;
        for dx in 0..dw {
            let fx = ((dx as f32 + 0.5) * sx - 0.5).clamp(0.0, sw as f32 - 1.0);
            let x0 = fx.floor() as i32;
            let tx = fx - x0 as f32;
            let c00 = sample(x0, y0);
            let c10 = sample(x0 + 1, y0);
            let c01 = sample(x0, y0 + 1);
            let c11 = sample(x0 + 1, y0 + 1);
            let mut c = [0.0f32; 4];
            for k in 0..4 {
                let top = c00[k] + (c10[k] - c00[k]) * tx;
                let bot = c01[k] + (c11[k] - c01[k]) * tx;
                c[k] = top + (bot - top) * ty;
            }
            let o = (dy as usize * dw as usize + dx as usize) * 4;
            if c[3] > 1e-5 {
                out[o] = (c[0] / c[3]).clamp(0.0, 255.0).round() as u8;
                out[o + 1] = (c[1] / c[3]).clamp(0.0, 255.0).round() as u8;
                out[o + 2] = (c[2] / c[3]).clamp(0.0, 255.0).round() as u8;
                out[o + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    out
}

/// Scale an imported image to fit inside the canvas (preserving aspect ratio) and
/// center it on a transparent canvas-sized buffer.
pub fn fit_center_rgba(src: &[u8], sw: u32, sh: u32, cw: u32, ch: u32) -> Vec<u8> {
    let mut out = vec![0u8; cw as usize * ch as usize * 4];
    if sw == 0 || sh == 0 || src.len() != sw as usize * sh as usize * 4 {
        return out;
    }
    let scale = (cw as f32 / sw as f32).min(ch as f32 / sh as f32);
    let tw = ((sw as f32 * scale).round() as u32).clamp(1, cw);
    let th = ((sh as f32 * scale).round() as u32).clamp(1, ch);
    let scaled = resize_rgba(src, sw, sh, tw, th);
    let ox = (cw - tw) / 2;
    let oy = (ch - th) / 2;
    for y in 0..th {
        let src_start = (y * tw * 4) as usize;
        let dst_start = (((oy + y) * cw + ox) * 4) as usize;
        out[dst_start..dst_start + tw as usize * 4]
            .copy_from_slice(&scaled[src_start..src_start + tw as usize * 4]);
    }
    out
}

pub fn make_thumbnail(pixels: &[u8], width: u32, height: u32, max_dim: u32) -> Thumbnail {
    let max_dim = max_dim.max(16);
    let longest = width.max(height).max(1);
    let scale = (max_dim as f32 / longest as f32).min(1.0);
    let tw = ((width as f32 * scale).round() as u32).max(1);
    let th = ((height as f32 * scale).round() as u32).max(1);
    Thumbnail {
        width: tw,
        height: th,
        pixels: resize_rgba(pixels, width, height, tw, th),
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn project_dir(root: &Path, id: &str) -> Option<PathBuf> {
    if valid_id(id) {
        Some(root.join(id))
    } else {
        None
    }
}

pub fn new_project_id(now_ms: u64) -> String {
    format!("p_{}", now_ms)
}

pub fn project_exists(root: &Path, id: &str) -> bool {
    project_dir(root, id)
        .map(|d| d.join(META_FILE).is_file())
        .unwrap_or(false)
}

fn clean_project_name(name: &str, fallback: &str) -> String {
    let trimmed: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let trimmed = trimmed.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Save a project (layer PNGs, flattened composite, thumbnail and metadata).
pub fn save_project(root: &Path, id: &str, canvas: &mut Canvas, updated_at: u64) -> Result<(), String> {
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    let name = load_meta(&dir)
        .ok()
        .map(|m| m.name)
        .unwrap_or_else(|| id.to_string());
    save_project_named(root, id, canvas, updated_at, &name)
}

fn staged_dir(root: &Path, id: &str, tag: &str) -> PathBuf {
    root.join(format!(".{}.{}", id, tag))
}

fn valid_project_dir(dir: &Path) -> bool {
    match load_meta(dir) {
        Ok(meta) => {
            if meta.width == 0 || meta.height == 0 || meta.layers.is_empty() {
                return false;
            }
            meta.layers
                .iter()
                .all(|lm| dir.join(layer_file(lm.id)).is_file())
        }
        Err(_) => false,
    }
}

/// Finish a save that was interrupted after the project directory was moved aside.
/// Returns `true` when an interrupted save was committed or rolled back.
fn repair_project(root: &Path, id: &str) -> Result<bool, String> {
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    let tmp = staged_dir(root, id, "tmp");
    let bak = staged_dir(root, id, "bak");
    if valid_project_dir(&dir) {
        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_dir_all(&bak);
        return Ok(false);
    }
    if valid_project_dir(&tmp) {
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| err_str("replace invalid project", e))?;
        }
        fs::rename(&tmp, &dir).map_err(|e| err_str("commit staged project", e))?;
        let _ = fs::remove_dir_all(&bak);
        return Ok(true);
    }
    if valid_project_dir(&bak) {
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| err_str("remove partial project", e))?;
        }
        fs::rename(&bak, &dir).map_err(|e| err_str("restore project backup", e))?;
        let _ = fs::remove_dir_all(&tmp);
        return Ok(true);
    }
    let _ = fs::remove_dir_all(&tmp);
    Ok(false)
}

/// Promote fully written staging directories or roll back to last good backups.
/// Returns the ids of projects whose interrupted save was recovered.
pub fn recover_projects(root: &Path) -> Vec<String> {
    let mut ids = HashSet::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = match entry.file_name().into_string() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let Some(rest) = name.strip_prefix('.') else {
                continue;
            };
            let id = rest
                .strip_suffix(".tmp")
                .or_else(|| rest.strip_suffix(".bak"));
            if let Some(id) = id {
                if valid_id(id) {
                    ids.insert(id.to_string());
                }
            }
        }
    }
    let mut recovered = Vec::new();
    for id in ids {
        if matches!(repair_project(root, &id), Ok(true)) {
            recovered.push(id);
        }
    }
    recovered.sort();
    recovered
}

/// Remove leftover staging/backup directories (e.g. from crashed saves).
pub fn cleanup_stale_artifacts(root: &Path) -> usize {
    let mut removed = 0;
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = match entry.file_name().into_string() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let hidden = name.starts_with('.')
                && (name.ends_with(".tmp") || name.ends_with(".bak"));
            if hidden && fs::remove_dir_all(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "invalid target filename".to_string())?;
    let tmp = path.with_file_name(format!("{file_name}.tmp"));
    fs::write(&tmp, bytes).map_err(|e| err_str("write temp file", e))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err_str("rename temp file", e));
    }
    Ok(())
}

fn write_project_stage(
    stage: &Path,
    id: &str,
    canvas: &mut Canvas,
    updated_at: u64,
    name: &str,
) -> Result<(), String> {
    fs::create_dir_all(stage).map_err(|e| err_str("create staging dir", e))?;
    canvas.recomposite_all();
    let mut metas = Vec::with_capacity(canvas.layers.len());
    for layer in &canvas.layers {
        let fname = layer_file(layer.id);
        let bytes = encode_png(&layer.pixels, canvas.width, canvas.height)?;
        fs::write(stage.join(&fname), &bytes).map_err(|e| err_str("write layer", e))?;
        metas.push(LayerMeta {
            id: layer.id,
            name: layer.name.clone(),
            opacity: layer.opacity,
            blend: layer.blend,
            visible: layer.visible,
            alpha_locked: layer.alpha_locked,
            clipping: layer.clipping,
            vectors: layer.vectors.clone(),
        });
    }
    let composite_bytes = encode_png(&canvas.composite, canvas.width, canvas.height)?;
    fs::write(stage.join(COMPOSITE_FILE), &composite_bytes).map_err(|e| err_str("write composite", e))?;
    let thumb = make_thumbnail(&canvas.composite, canvas.width, canvas.height, 256);
    let thumb_bytes = encode_png(&thumb.pixels, thumb.width, thumb.height)?;
    fs::write(stage.join(THUMB_FILE), &thumb_bytes).map_err(|e| err_str("write thumbnail", e))?;
    let meta = ProjectMeta {
        version: PROJECT_VERSION,
        width: canvas.width,
        height: canvas.height,
        active: canvas.active,
        next_layer_id: canvas.next_layer_id,
        layers: metas,
        next_vector_id: canvas.next_vector_id,
        updated_at,
        name: clean_project_name(name, id),
    };
    let json = serde_json::to_string_pretty(&meta).map_err(|e| err_str("serialize meta", e))?;
    fs::write(stage.join(META_FILE), json.as_bytes()).map_err(|e| err_str("write meta", e))?;
    Ok(())
}

/// Save a project with an explicit display name using a staged directory swap so
/// an interrupted save can never leave mismatched layers and metadata.
pub fn save_project_named(
    root: &Path,
    id: &str,
    canvas: &mut Canvas,
    updated_at: u64,
    name: &str,
) -> Result<(), String> {
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    fs::create_dir_all(root).map_err(|e| err_str("create projects dir", e))?;
    let stage = staged_dir(root, id, "tmp");
    let backup = staged_dir(root, id, "bak");
    let _ = fs::remove_dir_all(&stage);
    if let Err(e) = write_project_stage(&stage, id, canvas, updated_at, name) {
        let _ = fs::remove_dir_all(&stage);
        return Err(e);
    }
    // `dir` is the committed project, so any leftover backup is stale.
    if dir.exists() {
        let _ = fs::remove_dir_all(&backup);
        if let Err(e) = fs::rename(&dir, &backup) {
            let _ = fs::remove_dir_all(&stage);
            return Err(err_str("move previous project aside", e));
        }
    }
    if let Err(e) = fs::rename(&stage, &dir) {
        if backup.exists() && !dir.exists() {
            let _ = fs::rename(&backup, &dir);
        }
        let _ = fs::remove_dir_all(&stage);
        return Err(err_str("commit project", e));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

pub fn load_meta(dir: &Path) -> Result<ProjectMeta, String> {
    let text = fs::read_to_string(dir.join(META_FILE)).map_err(|e| err_str("read meta", e))?;
    serde_json::from_str(&text).map_err(|e| err_str("parse meta", e))
}

/// Load a saved project into a fresh canvas, recovering an interrupted save if needed.
pub fn load_project(root: &Path, id: &str) -> Result<Canvas, String> {
    let _ = repair_project(root, id);
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    let meta = load_meta(&dir)?;
    if meta.width == 0 || meta.height == 0 {
        return Err("invalid project dimensions".into());
    }
    let mut layers = Vec::with_capacity(meta.layers.len());
    for lm in &meta.layers {
        let bytes = fs::read(dir.join(layer_file(lm.id))).map_err(|e| err_str("read layer", e))?;
        let (w, h, pixels) = decode_png(&bytes)?;
        if w != meta.width || h != meta.height {
            return Err(format!(
                "layer {} is {}x{}, expected {}x{}",
                lm.id, w, h, meta.width, meta.height
            ));
        }
        let mut layer = Layer::from_pixels(lm.id, lm.name.clone(), w, h, pixels)?;
        layer.opacity = lm.opacity.clamp(0.0, 1.0);
        layer.blend = lm.blend;
        layer.visible = lm.visible;
        layer.alpha_locked = lm.alpha_locked;
        layer.clipping = lm.clipping;
        layer.vectors = lm.vectors.clone();
        layers.push(layer);
    }
    if layers.is_empty() {
        return Err("project has no layers".into());
    }
    let max_id = layers.iter().map(|l| l.id).max().unwrap_or(0);
    let next_id = meta.next_layer_id.max(max_id + 1);
    let mut canvas = Canvas::with_layers(
        meta.width,
        meta.height,
        layers,
        meta.active,
        next_id,
    );
    canvas.next_vector_id = canvas.next_vector_id.max(meta.next_vector_id.max(1));
    Ok(canvas)
}

fn load_thumbnail(dir: &Path) -> Option<Thumbnail> {
    let bytes = fs::read(dir.join(THUMB_FILE)).ok()?;
    let (w, h, pixels) = decode_png(&bytes).ok()?;
    Some(Thumbnail {
        width: w,
        height: h,
        pixels,
    })
}

/// List all valid projects, newest first.
pub fn list_projects(root: &Path) -> Vec<ProjectInfo> {
    let _ = recover_projects(root);
    let mut out = Vec::new();
    let rd = match fs::read_dir(root) {
        Ok(rd) => rd,
        Err(_) => return out,
    };
    for entry in rd.flatten() {
        let name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(_) => continue,
        };
        if !valid_id(&name) {
            continue;
        }
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let meta = match load_meta(&dir) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let thumbnail = load_thumbnail(&dir);
        out.push(ProjectInfo {
            id: name,
            meta,
            thumbnail,
        });
    }
    out.sort_by(|a, b| {
        b.meta
            .updated_at
            .cmp(&a.meta.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

pub fn delete_project(root: &Path, id: &str) -> Result<(), String> {
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    if !dir.exists() {
        return Ok(());
    }
    fs::remove_dir_all(&dir).map_err(|e| err_str("delete project", e))
}

pub fn rename_project(root: &Path, id: &str, name: &str) -> Result<(), String> {
    let dir = project_dir(root, id).ok_or_else(|| "invalid project id".to_string())?;
    let mut meta = load_meta(&dir)?;
    meta.name = clean_project_name(name, id);
    let json = serde_json::to_string_pretty(&meta).map_err(|e| err_str("serialize meta", e))?;
    write_atomic(&dir.join(META_FILE), json.as_bytes())?;
    Ok(())
}

pub fn duplicate_project(root: &Path, src_id: &str, dst_id: &str) -> Result<(), String> {
    let src = project_dir(root, src_id).ok_or_else(|| "invalid source project id".to_string())?;
    let dst = project_dir(root, dst_id).ok_or_else(|| "invalid destination project id".to_string())?;
    if !src.join(META_FILE).is_file() {
        return Err("source project does not exist".into());
    }
    if dst.exists() {
        return Err("destination project already exists".into());
    }
    let mut meta = load_meta(&src)?;
    fs::create_dir_all(&dst).map_err(|e| err_str("create project dir", e))?;
    for entry in fs::read_dir(&src).map_err(|e| err_str("read project dir", e))? {
        let entry = entry.map_err(|e| err_str("read project entry", e))?;
        let name = entry.file_name();
        if name == "project.json.tmp" {
            continue;
        }
        if entry.path().is_file() {
            fs::copy(entry.path(), dst.join(&name)).map_err(|e| err_str("copy project file", e))?;
        }
    }
    let base = if meta.name.trim().is_empty() {
        src_id.to_string()
    } else {
        meta.name.clone()
    };
    meta.name = clean_project_name(&format!("{} copy", base), dst_id);
    meta.updated_at = now_ms_u64();
    let json = serde_json::to_string_pretty(&meta).map_err(|e| err_str("serialize meta", e))?;
    fs::write(dst.join(META_FILE), json).map_err(|e| err_str("write meta", e))?;
    Ok(())
}

fn now_ms_u64() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| err_str("create export dir", e))?;
    }
    Ok(())
}

/// Flatten the canvas to a fresh straight-alpha buffer.
pub fn flatten(canvas: &mut Canvas) -> Vec<u8> {
    canvas.recomposite_all();
    canvas.composite.clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Png,
    Jpeg,
}

impl ExportFormat {
    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Png => "PNG",
            ExportFormat::Jpeg => "JPEG",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Jpeg => "jpg",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub scale: f32,
    pub quality: u8,
    pub background: Color,
    /// For PNG: keep alpha instead of flattening onto `background`.
    pub transparent: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: ExportFormat::Png,
            scale: 1.0,
            quality: 92,
            background: Color::WHITE,
            transparent: true,
        }
    }
}

/// Maximum edge length produced by the export pipeline.
pub const MAX_EXPORT_EDGE: u32 = 8192;

/// Export the flattened canvas with explicit size, format and background options.
/// Returns the pixel dimensions of the written file.
pub fn export_canvas(
    canvas: &mut Canvas,
    path: &Path,
    opts: &ExportOptions,
) -> Result<(u32, u32), String> {
    ensure_parent(path)?;
    let pixels = flatten(canvas);
    let scale = if opts.scale.is_finite() {
        opts.scale.clamp(0.05, 4.0)
    } else {
        1.0
    };
    let mut ow = ((canvas.width as f32 * scale).round() as u32).max(1);
    let mut oh = ((canvas.height as f32 * scale).round() as u32).max(1);
    if ow > MAX_EXPORT_EDGE || oh > MAX_EXPORT_EDGE {
        let fit = (MAX_EXPORT_EDGE as f32 / ow as f32).min(MAX_EXPORT_EDGE as f32 / oh as f32);
        ow = ((ow as f32 * fit).round() as u32).max(1);
        oh = ((oh as f32 * fit).round() as u32).max(1);
    }
    let scaled: Vec<u8>;
    let out_pixels: &[u8] = if ow == canvas.width && oh == canvas.height {
        &pixels
    } else {
        scaled = resize_rgba(&pixels, canvas.width, canvas.height, ow, oh);
        &scaled
    };
    let bytes = match opts.format {
        ExportFormat::Png => {
            if opts.transparent {
                encode_png(out_pixels, ow, oh)?
            } else {
                let flat = flatten_on(out_pixels, opts.background);
                encode_png(&flat, ow, oh)?
            }
        }
        ExportFormat::Jpeg => encode_jpeg(out_pixels, ow, oh, opts.quality, opts.background)?,
    };
    write_atomic(path, &bytes)?;
    Ok((ow, oh))
}

/// Export the flattened canvas as PNG.
pub fn export_png(canvas: &mut Canvas, path: &Path) -> Result<(), String> {
    ensure_parent(path)?;
    let pixels = flatten(canvas);
    let bytes = encode_png(&pixels, canvas.width, canvas.height)?;
    fs::write(path, bytes).map_err(|e| err_str("write png", e))
}

/// Export the flattened canvas as JPEG (alpha flattened onto `background`).
pub fn export_jpeg(
    canvas: &mut Canvas,
    path: &Path,
    quality: u8,
    background: Color,
) -> Result<(), String> {
    ensure_parent(path)?;
    let pixels = flatten(canvas);
    let bytes = encode_jpeg(&pixels, canvas.width, canvas.height, quality, background)?;
    fs::write(path, bytes).map_err(|e| err_str("write jpeg", e))
}

/// Import PNG/JPEG pixels from a file.
pub fn import_image_file(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = fs::read(path).map_err(|e| err_str("read image", e))?;
    decode_image(&bytes)
}

/// Overlay straight RGBA pixels over an opaque color (useful for tests/thumbnails).
pub fn flatten_on(pixels: &[u8], background: Color) -> Vec<u8> {
    let mut out = vec![0u8; pixels.len()];
    for (src, dst) in pixels.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = src[3] as u32;
        let inv = 255 - a;
        dst[0] = ((src[0] as u32 * a + background.r as u32 * inv) / 255) as u8;
        dst[1] = ((src[1] as u32 * a + background.g as u32 * inv) / 255) as u8;
        dst[2] = ((src[2] as u32 * a + background.b as u32 * inv) / 255) as u8;
        dst[3] = 255;
    }
    out
}

pub fn encode_png_with_cursor(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cursor = Cursor::new(&mut out);
    PngEncoder::new(&mut cursor)
        .write_image(pixels, width, height, ExtendedColorType::Rgba8)
        .map_err(|e| err_str("encode png", e))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!(
                "doodlex_core_test_{}_{}",
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn png_roundtrip() {
        let px = vec![255u8, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 255];
        let bytes = encode_png(&px, 2, 2).unwrap();
        let (w, h, out) = decode_png(&bytes).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(out, px);
    }

    #[test]
    fn project_save_load_list_delete() {
        let tmp = TempDir::new();
        let root = tmp.0.join("projects");
        let mut c = Canvas::new(32, 24);
        c.active_layer_mut().fill(Color::rgb(255, 0, 0));
        c.layers[0].opacity = 0.5;
        let idx = c.add_layer_above();
        c.layers[idx].fill(Color::rgb(0, 0, 255));
        c.layers[idx].blend = BlendMode::Multiply;
        c.layers[idx].name = "Blue".into();
        save_project(&root, "p_1", &mut c, 1000).unwrap();

        assert!(project_exists(&root, "p_1"));
        let list = list_projects(&root);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "p_1");
        assert_eq!(list[0].meta.width, 32);
        assert_eq!(list[0].meta.layers.len(), 2);
        let thumb = list[0].thumbnail.as_ref().unwrap();
        assert!(thumb.width <= 256 && thumb.height <= 256);

        let mut loaded = load_project(&root, "p_1").unwrap();
        assert_eq!(loaded.layers.len(), 2);
        assert_eq!(loaded.layers[0].pixel(1, 1), Color::rgb(255, 0, 0));
        assert!((loaded.layers[0].opacity - 0.5).abs() < 1e-6);
        assert_eq!(loaded.layers[1].pixel(1, 1), Color::rgb(0, 0, 255));
        assert_eq!(loaded.layers[1].blend, BlendMode::Multiply);
        assert_eq!(loaded.layers[1].name, "Blue");
        assert_eq!(loaded.active, 1);
        // Composite of red under blue multiply = black-ish.
        let comp = loaded.composite_color(2, 2);
        assert_eq!(comp.a, 255);
        assert!(comp.r < 5 && comp.b < 130);

        delete_project(&root, "p_1").unwrap();
        assert!(!project_exists(&root, "p_1"));
        assert!(list_projects(&root).is_empty());
        assert!(delete_project(&root, "../evil").is_err());
    }

    #[test]
    fn rename_duplicate_and_sort_projects() {
        let tmp = TempDir::new();
        let root = tmp.0.join("projects");
        let mut c = Canvas::new(32, 24);
        c.active_layer_mut().fill(Color::rgb(10, 20, 30));
        save_project_named(&root, "p_1", &mut c, 1000, "Zebra").unwrap();
        save_project_named(&root, "p_2", &mut c, 2000, "Apple").unwrap();

        rename_project(&root, "p_1", "Sunset").unwrap();
        let list = list_projects(&root);
        assert_eq!(list.iter().find(|p| p.id == "p_1").unwrap().display_name(), "Sunset");
        assert!(rename_project(&root, "../evil", "X").is_err());

        duplicate_project(&root, "p_1", "p_3").unwrap();
        assert!(project_exists(&root, "p_3"));
        assert!(duplicate_project(&root, "p_1", "p_3").is_err());
        let loaded = load_project(&root, "p_3").unwrap();
        assert_eq!(loaded.width, 32);
        assert_eq!(loaded.active_layer().pixel(1, 1), Color::rgb(10, 20, 30));
        assert_eq!(
            list_projects(&root).iter().find(|p| p.id == "p_3").unwrap().display_name(),
            "Sunset copy"
        );

        let mut list = list_projects(&root);
        sort_projects(&mut list, ProjectSort::Name);
        assert_eq!(list[0].display_name(), "Apple");
        assert_eq!(list[1].display_name(), "Sunset");
        assert_eq!(list[2].display_name(), "Sunset copy");
        sort_projects(&mut list, ProjectSort::Oldest);
        assert_eq!(list[0].id, "p_1");
    }

    #[test]
    fn exports_write_valid_files() {
        let tmp = TempDir::new();
        let mut c = Canvas::new(16, 16);
        c.active_layer_mut().fill(Color::rgb(20, 120, 220));
        let png_path = tmp.0.join("out/a.png");
        export_png(&mut c, &png_path).unwrap();
        let bytes = fs::read(&png_path).unwrap();
        let (w, h, px) = decode_image(&bytes).unwrap();
        assert_eq!((w, h), (16, 16));
        assert_eq!(&px[0..4], &[20, 120, 220, 255]);

        let jpg_path = tmp.0.join("out/a.jpg");
        export_jpeg(&mut c, &jpg_path, 90, Color::WHITE).unwrap();
        let bytes = fs::read(&jpg_path).unwrap();
        assert_eq!(&bytes[0..2], &[0xFF, 0xD8]);
        let (w, h, _) = decode_image(&bytes).unwrap();
        assert_eq!((w, h), (16, 16));
    }

    #[test]
    fn fit_center_scales_and_centers() {
        let src = vec![
            255u8, 0, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255,
        ];
        let out = fit_center_rgba(&src, 2, 2, 10, 6);
        assert_eq!(out.len(), 10 * 6 * 4);
        // Scale = min(10/2, 6/2) = 3 -> 6x6 centered with x offset 2.
        assert_eq!(out[(0 * 10 + 0) * 4 + 3], 0);
        assert_eq!(out[(0 * 10 + 2) * 4], 255);
        assert_eq!(out[(5 * 10 + 7) * 4 + 1], 255);
    }

    #[test]
    fn thumbnail_keeps_aspect() {
        let px = vec![128u8; 100 * 50 * 4];
        let t = make_thumbnail(&px, 100, 50, 64);
        assert_eq!((t.width, t.height), (64, 32));
        assert_eq!(t.pixels.len(), 64 * 32 * 4);
    }

    #[test]
    fn flatten_on_blends_alpha() {
        let px = [255, 0, 0, 128, 0, 0, 255, 0];
        let out = flatten_on(&px, Color::WHITE);
        assert_eq!(out[3], 255);
        assert!(out[0] == 255 && out[1] > 120 && out[1] < 135);
        assert_eq!(&out[4..8], &[255, 255, 255, 255]);
    }

    #[test]
    fn interrupted_save_commits_staged_project_and_rolls_back_partial() {
        let tmp = TempDir::new();
        let root = tmp.0.join("projects");
        let mut old = Canvas::new(16, 16);
        old.active_layer_mut().fill(Color::rgb(255, 0, 0));
        save_project_named(&root, "p_1", &mut old, 100, "Old").unwrap();
        let dir = root.join("p_1");
        let bak = root.join(".p_1.bak");
        let staged = root.join(".p_1.tmp");

        // Crash after moving the committed project aside but with a complete staged save.
        fs::rename(&dir, &bak).unwrap();
        let mut new_canvas = Canvas::new(32, 24);
        new_canvas.active_layer_mut().fill(Color::rgb(0, 0, 255));
        write_project_stage(&staged, "p_1", &mut new_canvas, 200, "New").unwrap();
        assert_eq!(recover_projects(&root), vec!["p_1".to_string()]);
        assert!(!staged.exists() && !bak.exists());
        let loaded = load_project(&root, "p_1").unwrap();
        assert_eq!((loaded.width, loaded.height), (32, 24));
        assert_eq!(loaded.layers[0].pixel(2, 2), Color::rgb(0, 0, 255));
        assert_eq!(load_meta(&dir).unwrap().name, "New");

        // Crash with only a partial staged directory: roll back to the last good save.
        fs::rename(&dir, &bak).unwrap();
        fs::create_dir_all(&staged).unwrap();
        fs::write(staged.join(META_FILE), "{partial").unwrap();
        assert_eq!(recover_projects(&root), vec!["p_1".to_string()]);
        assert!(!staged.exists() && !bak.exists());
        let loaded = load_project(&root, "p_1").unwrap();
        assert_eq!((loaded.width, loaded.height), (32, 24));
        assert_eq!(loaded.layers[0].pixel(2, 2), Color::rgb(0, 0, 255));

        // Leftover staging folders are cleaned up on demand.
        fs::create_dir_all(root.join(".orphan.tmp")).unwrap();
        fs::create_dir_all(root.join(".other.bak")).unwrap();
        assert_eq!(cleanup_stale_artifacts(&root), 2);
        assert!(!root.join(".orphan.tmp").exists());
    }

    #[test]
    fn export_options_scale_transparency_and_jpeg_quality() {
        let tmp = TempDir::new();
        let mut c = Canvas::new(8, 8);
        c.active_layer_mut().fill(Color::new(255, 0, 0, 128));

        let png_path = tmp.0.join("scaled.png");
        let png_opts = ExportOptions {
            format: ExportFormat::Png,
            scale: 0.5,
            transparent: true,
            ..Default::default()
        };
        let dims = export_canvas(&mut c, &png_path, &png_opts).unwrap();
        assert_eq!(dims, (4, 4));
        let bytes = fs::read(&png_path).unwrap();
        let (w, h, px) = decode_image(&bytes).unwrap();
        assert_eq!((w, h), (4, 4));
        assert!(px[0] > 230 && px[3] > 120 && px[3] < 136);

        let opaque_path = tmp.0.join("opaque.png");
        let opaque_opts = ExportOptions {
            format: ExportFormat::Png,
            scale: 1.0,
            transparent: false,
            background: Color::rgb(0, 0, 255),
            ..Default::default()
        };
        let dims = export_canvas(&mut c, &opaque_path, &opaque_opts).unwrap();
        assert_eq!(dims, (8, 8));
        let (_, _, px) = decode_image(&fs::read(&opaque_path).unwrap()).unwrap();
        assert_eq!(px[3], 255);
        assert!(px[2] > 100 && px[0] > 100);

        let jpg_path = tmp.0.join("big.jpg");
        let jpg_opts = ExportOptions {
            format: ExportFormat::Jpeg,
            scale: 2.0,
            quality: 60,
            background: Color::WHITE,
            transparent: false,
        };
        let dims = export_canvas(&mut c, &jpg_path, &jpg_opts).unwrap();
        assert_eq!(dims, (16, 16));
        let bytes = fs::read(&jpg_path).unwrap();
        assert_eq!(&bytes[0..2], &[0xFF, 0xD8]);
        let (w, h, _) = decode_image(&bytes).unwrap();
        assert_eq!((w, h), (16, 16));
    }
    #[test]
    fn vector_layers_roundtrip_and_keep_editable_elements() {
        let tmp = TempDir::new();
        let root = tmp.0.join("projects");
        let mut c = Canvas::new(96, 96);
        let el = c.add_vector_element(
            crate::vector::VectorKind::Ellipse,
            (12.0, 12.0),
            (72.0, 52.0),
            Color::rgb(255, 0, 0),
            6.0,
            true,
            1.0,
        );
        assert_eq!(c.layers.len(), 2);
        assert!(c.layers[0].vectors.is_none());
        assert_eq!(c.layers[1].vectors.as_ref().map(|v| v.len()), Some(1));
        assert_eq!(c.composite_color(42, 32), Color::rgb(255, 0, 0));
        let other = c
            .add_vector_element(
                crate::vector::VectorKind::Line,
                (4.0, 84.0),
                (90.0, 84.0),
                Color::rgb(0, 0, 255),
                4.0,
                false,
                1.0,
            );
        assert_eq!(other.id, 2);
        assert!(c.translate_vector(el.id, 6.0, 4.0));
        assert_eq!(c.composite_color(42, 32), Color::rgb(255, 0, 0));
        assert!(c.duplicate_vector(el.id).is_some());
        save_project_named(&root, "vec", &mut c, 42, "Vector test").unwrap();
        let mut loaded = load_project(&root, "vec").unwrap();
        assert_eq!(loaded.layers.len(), 2);
        assert_eq!(loaded.layers[1].vectors.as_ref().map(|v| v.len()), Some(3));
        assert_eq!(loaded.next_vector_id, 4);
        let rect = loaded.vector_element(1).unwrap();
        assert_eq!(rect.start, [18.0, 16.0]);
        assert!(loaded.hit_test_vector(48.0, 36.0, 3.0) == Some(3));
        save_project_named(&root, "vec2", &mut loaded, 43, "Copy").unwrap();
    }

}
