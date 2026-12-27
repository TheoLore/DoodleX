//! Pure Rust painting engine used by the DoodleX Android app.
//!
//! Everything here is platform independent (no Android / GL dependencies) so it can be
//! unit-tested on any host.

pub mod blend;
pub mod brush;
pub mod canvas;
pub mod color;
pub mod comic;
pub mod filter;
pub mod history;
pub mod layer;
pub mod ops;
pub mod playback;
pub mod project;
pub mod ruler;
pub mod selection;
pub mod settings;
pub mod shape;
pub mod text;
pub mod tools;
pub mod vector;
pub mod transform;

pub use blend::BlendMode;
pub use brush::{BrushKind, BrushParams, StrokeRuntime, Symmetry};
pub use canvas::{Canvas, CanvasSnapshot, TileDiff};
pub use color::Color;
pub use comic::{
    render_frame_layout, render_material, FrameLayout, FrameOptions, MaterialKind, MaterialOptions,
};
pub use history::{History, HistoryEntry};
pub use layer::Layer;
pub use playback::{PlaybackFrame, PlaybackRecorder};
pub use ruler::{Ruler, RulerKind};
pub use selection::{Selection, SelectionMode};
pub use settings::{load_settings, save_settings, ThemeMode, UserSettings};
pub use shape::{draw_shape, ShapeKind};
pub use vector::{VectorElement, VectorKind};
pub use text::{layout_text_segments, render_text, TextAlign, TextOptions};
pub use transform::{transform_active, TransformParams};
