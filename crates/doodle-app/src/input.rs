use std::f32::consts::TAU;

use android_activity::input::{KeyAction, Keycode, KeyEvent, MotionAction, MotionEvent};
use doodle_core::brush::StrokeRuntime;
use doodle_core::history::HistoryEntry;
use doodle_core::selection::Selection;
use doodle_core::shape::{draw_shape, ShapeKind};
use doodle_core::vector::VectorKind;
use doodle_core::tools;

use crate::state::{App, Dialog, Screen, Tool};

#[derive(Clone, Debug, PartialEq)]
pub enum TouchMode {
    Idle,
    Egui {
        pointer_id: i32,
        down: bool,
    },
    Stroke {
        pointer_id: i32,
    },
    Gesture {
        p1: i32,
        p2: i32,
        last_dist: f32,
        last_angle: f32,
        last_mid: [f32; 2],
    },
    RectSelect {
        pointer_id: i32,
        start: [f32; 2],
        current: [f32; 2],
    },
    Lasso {
        pointer_id: i32,
        points: Vec<(f32, f32)>,
    },
    Gradient {
        pointer_id: i32,
        start: [f32; 2],
        current: [f32; 2],
    },
    Shape {
        pointer_id: i32,
        start: [f32; 2],
        current: [f32; 2],
    },
    Move {
        pointer_id: i32,
        start: [f32; 2],
        last_delta: (i32, i32),
    },
    VectorMove {
        pointer_id: i32,
        start: [f32; 2],
        last_delta: (f32, f32),
        element_id: u64,
    },
    CanvasNoop {
        pointer_id: i32,
    },
}

#[derive(Clone, Debug)]
pub struct TouchState {
    pub mode: TouchMode,
    pub egui_pos_px: Option<[f32; 2]>,
    pub cursor_canvas: Option<[f32; 2]>,
    pub tap_start_time: f64,
    pub tap_max_pointers: usize,
    pub tap_start_positions: Vec<(i32, [f32; 2])>,
    pub tap_moved: bool,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            mode: TouchMode::Idle,
            egui_pos_px: None,
            cursor_canvas: None,
            tap_start_time: 0.0,
            tap_max_pointers: 0,
            tap_start_positions: Vec::new(),
            tap_moved: false,
        }
    }
}

impl TouchState {
    pub fn reset(&mut self) {
        self.mode = TouchMode::Idle;
        self.egui_pos_px = None;
        self.cursor_canvas = None;
        self.tap_start_time = 0.0;
        self.tap_max_pointers = 0;
        self.tap_start_positions.clear();
        self.tap_moved = false;
    }

    pub fn clear_tap(&mut self) {
        self.tap_start_time = 0.0;
        self.tap_max_pointers = 0;
        self.tap_start_positions.clear();
        self.tap_moved = false;
    }
}

fn rect_contains(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3]
}

fn pointer_by_id(me: &MotionEvent<'_>, id: i32) -> Option<([f32; 2], f32)> {
    for i in 0..me.pointer_count() {
        let p = me.pointer_at_index(i);
        if p.pointer_id() == id {
            return Some(([p.x(), p.y()], p.pressure()));
        }
    }
    None
}

fn norm_angle(mut a: f32) -> f32 {
    while a > TAU * 0.5 {
        a -= TAU;
    }
    while a < -TAU * 0.5 {
        a += TAU;
    }
    a
}

impl App {
    fn ev_pt(&self, p_px: [f32; 2]) -> [f32; 2] {
        [p_px[0] / self.ppp, p_px[1] / self.ppp]
    }

    fn canvas_pt(&self, p_px: [f32; 2]) -> [f32; 2] {
        let pt = self.ev_pt(p_px);
        self.screen_to_canvas_pt(pt)
    }

    fn push_egui_pos(&mut self, p_px: [f32; 2]) {
        let pt = self.ev_pt(p_px);
        self.egui_events
            .push(egui::Event::PointerMoved(egui::pos2(pt[0], pt[1])));
    }

    fn push_egui_button(&mut self, p_px: [f32; 2], pressed: bool) {
        let pt = self.ev_pt(p_px);
        self.egui_events.push(egui::Event::PointerButton {
            pos: egui::pos2(pt[0], pt[1]),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }

    fn push_egui_gone(&mut self) {
        self.egui_events.push(egui::Event::PointerGone);
    }

    fn cancel_current_mode(&mut self) {
        let old = std::mem::replace(&mut self.touch.mode, TouchMode::Idle);
        self.touch.cursor_canvas = None;
        match old {
            TouchMode::Egui { down, .. } => {
                if down {
                    if let Some(p) = self.touch.egui_pos_px {
                        self.push_egui_button(p, false);
                    }
                    self.push_egui_gone();
                }
                self.touch.egui_pos_px = None;
            }
            TouchMode::Stroke { .. } => {
                self.stroke.cancel(&mut self.canvas);
                self.ruler_anchor = None;
            }
            TouchMode::Move { .. } => {
                self.cancel_move();
            }
            TouchMode::VectorMove { .. } => {
                if let Some(orig) = self.vector_orig.take() {
                    self.canvas.restore(&orig);
                    self.mark_dirty();
                }
            }
            TouchMode::Shape { .. } => {
                self.vector_orig = None;
            }
            _ => {}
        }
    }

    pub fn handle_motion(&mut self, me: &MotionEvent<'_>, time: f64) {
        self.time = time;
        let action = me.action();
        let n = me.pointer_count();
        let action_index = me.pointer_index().min(n.saturating_sub(1));
        let action_pid = if n > 0 {
            me.pointer_at_index(action_index).pointer_id()
        } else {
            -1
        };
        let action_pos = if n > 0 {
            let p = me.pointer_at_index(action_index);
            Some(([p.x(), p.y()], p.pressure()))
        } else {
            None
        };

        match action {
            MotionAction::Down => {
                if let Some((pos_px, pressure)) = action_pos {
                    self.cancel_current_mode();
                    self.touch.mode = TouchMode::Idle;
                    self.touch.tap_start_time = time;
                    self.touch.tap_max_pointers = n.max(1);
                    self.touch.tap_start_positions = vec![(action_pid, pos_px)];
                    self.touch.tap_moved = false;
                    let pt = self.ev_pt(pos_px);
                    let exit_hit = self.fullscreen && rect_contains(self.fullscreen_exit_rect(), pt);
                    let ref_hit = self.show_reference
                        && self.dialog == Dialog::None
                        && rect_contains(self.ref_rect(), pt);
                    let pill_hit = self.view_is_custom()
                        && rect_contains(self.view_pill_rect(), pt);
                    let outside = self.screen == Screen::Home
                        || self.dialog != Dialog::None
                        || exit_hit
                        || pill_hit
                        || ref_hit
                        || !self.transform().viewport_contains_pt(pt);
                    if outside {
                        self.touch.clear_tap();
                        self.push_egui_pos(pos_px);
                        self.push_egui_button(pos_px, true);
                        self.touch.egui_pos_px = Some(pos_px);
                        self.touch.mode = TouchMode::Egui {
                            pointer_id: action_pid,
                            down: true,
                        };
                    } else {
                        self.begin_canvas_pointer(action_pid, pos_px, pressure);
                    }
                }
            }
            MotionAction::PointerDown => {
                if self.dialog != Dialog::None {
                    return;
                }
                if !matches!(self.touch.mode, TouchMode::Egui { .. }) {
                    self.touch.tap_max_pointers = self.touch.tap_max_pointers.max(n);
                    if let Some((pos_px, _)) = action_pos {
                        if !self
                            .touch
                            .tap_start_positions
                            .iter()
                            .any(|(id, _)| *id == action_pid)
                        {
                            self.touch.tap_start_positions.push((action_pid, pos_px));
                        }
                    }
                }
                if self.settings_multi_touch
                    && !matches!(
                        self.touch.mode,
                        TouchMode::Egui { .. } | TouchMode::Idle | TouchMode::Gesture { .. }
                    )
                {
                    if matches!(self.touch.mode, TouchMode::Stroke { .. }) {
                        self.stroke.cancel(&mut self.canvas);
                        self.ruler_anchor = None;
                    }
                    if matches!(self.touch.mode, TouchMode::Move { .. }) {
                        self.cancel_move();
                    }
                    self.start_gesture(me);
                }
            }
            MotionAction::Move => {
                if !matches!(
                    self.touch.mode,
                    TouchMode::Egui { .. } | TouchMode::Gesture { .. } | TouchMode::Idle
                ) {
                    if let Some((pos_px, _)) = action_pos {
                        self.touch.cursor_canvas = Some(self.canvas_pt(pos_px));
                    }
                }
                if self.touch.tap_max_pointers >= 2 && !self.touch.tap_moved {
                    let threshold = (16.0 * self.ppp).max(12.0);
                    let th2 = threshold * threshold;
                    for &(id, start_px) in &self.touch.tap_start_positions {
                        if let Some((cur_px, _)) = pointer_by_id(me, id) {
                            let dx = cur_px[0] - start_px[0];
                            let dy = cur_px[1] - start_px[1];
                            if dx * dx + dy * dy > th2 {
                                self.touch.tap_moved = true;
                                break;
                            }
                        }
                    }
                }
                let mode = self.touch.mode.clone();
                match mode {
                    TouchMode::Idle => {}
                    TouchMode::CanvasNoop { .. } => {}
                    TouchMode::Egui { pointer_id, down } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            if down {
                                self.push_egui_pos(pos_px);
                                self.touch.egui_pos_px = Some(pos_px);
                            }
                        }
                    }
                    TouchMode::Stroke { pointer_id } => {
                        if let Some(idx) = (0..n).find(|&i| me.pointer_at_index(i).pointer_id() == pointer_id) {
                            let p = me.pointer_at_index(idx);
                            for h in p.history() {
                                if h.pointer_index() == idx {
                                    let c = self.canvas_pt([h.x(), h.y()]);
                                    let (sx, sy) = self.snap_with_ruler(c[0], c[1]);
                                    let pr = if self.settings_pressure && h.pressure() > 0.0 { h.pressure() } else { 1.0 };
                                    self.stroke.extend(&mut self.canvas, sx, sy, pr);
                                }
                            }
                            let c = self.canvas_pt([p.x(), p.y()]);
                            let (sx, sy) = self.snap_with_ruler(c[0], c[1]);
                            let pr = if self.settings_pressure && p.pressure() > 0.0 { p.pressure() } else { 1.0 };
                            self.stroke.extend(&mut self.canvas, sx, sy, pr);
                        }
                    }
                    TouchMode::RectSelect { pointer_id, start, .. } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            self.touch.mode = TouchMode::RectSelect {
                                pointer_id,
                                start,
                                current: c,
                            };
                        }
                    }
                    TouchMode::Lasso { pointer_id, mut points } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            let add = match points.last() {
                                Some(&(lx, ly)) => {
                                    (c[0] - lx) * (c[0] - lx) + (c[1] - ly) * (c[1] - ly) > 4.0
                                }
                                None => true,
                            };
                            if add && points.len() < 4096 {
                                points.push((c[0], c[1]));
                            }
                            self.touch.mode = TouchMode::Lasso { pointer_id, points };
                        }
                    }
                    TouchMode::Gradient { pointer_id, start, .. } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            self.touch.mode = TouchMode::Gradient {
                                pointer_id,
                                start,
                                current: c,
                            };
                        }
                    }
                    TouchMode::Shape { pointer_id, start, .. } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            self.touch.mode = TouchMode::Shape {
                                pointer_id,
                                start,
                                current: c,
                            };
                        }
                    }
                    TouchMode::VectorMove {
                        pointer_id,
                        start,
                        last_delta,
                        element_id,
                    } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            let delta = (c[0] - start[0], c[1] - start[1]);
                            if delta != last_delta {
                                if let Some(orig) = self.vector_orig.as_ref() {
                                    let orig = orig.clone();
                                    self.canvas.restore(&orig);
                                }
                                self.canvas.translate_vector(element_id, delta.0, delta.1);
                                self.mark_dirty();
                                self.touch.mode = TouchMode::VectorMove {
                                    pointer_id,
                                    start,
                                    last_delta: delta,
                                    element_id,
                                };
                            }
                        }
                    }
                    TouchMode::Move {
                        pointer_id,
                        start,
                        last_delta,
                    } => {
                        if let Some((pos_px, _)) = pointer_by_id(me, pointer_id) {
                            let c = self.canvas_pt(pos_px);
                            let delta = (
                                (c[0] - start[0]).round() as i32,
                                (c[1] - start[1]).round() as i32,
                            );
                            if delta != last_delta {
                                self.update_move(delta.0, delta.1);
                                self.touch.mode = TouchMode::Move {
                                    pointer_id,
                                    start,
                                    last_delta: delta,
                                };
                            }
                        }
                    }
                    TouchMode::Gesture {
                        p1,
                        p2,
                        last_dist,
                        last_angle,
                        last_mid,
                    } => {
                        let Some((pos1, _)) = pointer_by_id(me, p1) else {
                            return;
                        };
                        let Some((pos2, _)) = pointer_by_id(me, p2) else {
                            return;
                        };
                        let pt1 = self.ev_pt(pos1);
                        let pt2 = self.ev_pt(pos2);
                        let dx = pt2[0] - pt1[0];
                        let dy = pt2[1] - pt1[1];
                        let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                        let angle = dy.atan2(dx);
                        let d_angle = norm_angle(angle - last_angle);
                        let factor = if last_dist > 0.01 {
                            (dist / last_dist).clamp(0.5, 2.0)
                        } else {
                            1.0
                        };
                        let mid = [(pt1[0] + pt2[0]) * 0.5, (pt1[1] + pt2[1]) * 0.5];
                        let new_zoom = (self.view.zoom * factor).clamp(0.05, 64.0);
                        let new_rot = if self.settings_rotation {
                            self.view.rotation + d_angle
                        } else {
                            self.view.rotation
                        };
                        self.gesture_transform(last_mid, mid, new_zoom, new_rot);
                        self.touch.mode = TouchMode::Gesture {
                            p1,
                            p2,
                            last_dist: dist,
                            last_angle: angle,
                            last_mid: mid,
                        };
                    }
                }
            }
            MotionAction::Up | MotionAction::PointerUp => {
                let mode = self.touch.mode.clone();
                let is_last_finger = action == MotionAction::Up || n <= 1;
                match mode {
                    TouchMode::Gesture { p1, p2, .. } => {
                        if action_pid == p1 || action_pid == p2 {
                            let mut rem: Vec<(i32, [f32; 2])> = Vec::new();
                            for i in 0..n {
                                let p = me.pointer_at_index(i);
                                if p.pointer_id() != action_pid {
                                    rem.push((p.pointer_id(), [p.x(), p.y()]));
                                }
                            }
                            if rem.len() >= 2 {
                                let pt1 = self.ev_pt(rem[0].1);
                                let pt2 = self.ev_pt(rem[1].1);
                                let dx = pt2[0] - pt1[0];
                                let dy = pt2[1] - pt1[1];
                                self.touch.mode = TouchMode::Gesture {
                                    p1: rem[0].0,
                                    p2: rem[1].0,
                                    last_dist: (dx * dx + dy * dy).sqrt().max(0.001),
                                    last_angle: dy.atan2(dx),
                                    last_mid: [
                                        (pt1[0] + pt2[0]) * 0.5,
                                        (pt1[1] + pt2[1]) * 0.5,
                                    ],
                                };
                            } else if let Some((id, _)) = rem.first() {
                                self.touch.mode = TouchMode::CanvasNoop { pointer_id: *id };
                            } else {
                                self.touch.mode = TouchMode::Idle;
                            }
                        }
                    }
                    TouchMode::Egui { pointer_id, down } => {
                        if action_pid == pointer_id && down {
                            if let Some((pos, _)) = action_pos {
                                self.push_egui_pos(pos);
                                self.push_egui_button(pos, false);
                            }
                            self.push_egui_gone();
                            self.touch.egui_pos_px = None;
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Stroke { pointer_id } => {
                        if action_pid == pointer_id {
                            if let Some((pos_px, pressure)) = action_pos {
                                let c = self.canvas_pt(pos_px);
                                let (sx, sy) = self.snap_with_ruler(c[0], c[1]);
                                let pr = if self.settings_pressure && pressure > 0.0 { pressure } else { 1.0 };
                                self.stroke.extend(&mut self.canvas, sx, sy, pr);
                            }
                            let diff = self.stroke.finish(&mut self.canvas);
                            self.ruler_anchor = None;
                            self.push_tiles(diff);
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::RectSelect {
                        pointer_id,
                        start,
                        current,
                    } => {
                        if action_pid == pointer_id {
                            let cur = action_pos.map(|(p, _)| self.canvas_pt(p)).unwrap_or(current);
                            let sel = Selection::rect(
                                self.canvas.width,
                                self.canvas.height,
                                start[0],
                                start[1],
                                cur[0],
                                cur[1],
                            );
                            self.apply_selection(sel);
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Lasso {
                        pointer_id,
                        mut points,
                    } => {
                        if action_pid == pointer_id {
                            if let Some((pos_px, _)) = action_pos {
                                let c = self.canvas_pt(pos_px);
                                if points.len() < 4096 {
                                    points.push((c[0], c[1]));
                                }
                            }
                            let sel = Selection::lasso(self.canvas.width, self.canvas.height, &points);
                            self.apply_selection(sel);
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Gradient {
                        pointer_id,
                        start,
                        current,
                    } => {
                        if action_pid == pointer_id {
                            let cur = action_pos.map(|(p, _)| self.canvas_pt(p)).unwrap_or(current);
                            let dist = ((cur[0] - start[0]).powi(2) + (cur[1] - start[1]).powi(2)).sqrt();
                            if dist > 2.0 {
                                let diff = tools::gradient_fill(
                                    &mut self.canvas,
                                    start[0],
                                    start[1],
                                    cur[0],
                                    cur[1],
                                    self.primary,
                                    self.secondary,
                                    self.gradient_radial,
                                    self.gradient_opacity,
                                );
                                self.push_tiles(diff);
                            }
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Shape {
                        pointer_id,
                        start,
                        current,
                    } => {
                        if action_pid == pointer_id {
                            let cur = action_pos.map(|(p, _)| self.canvas_pt(p)).unwrap_or(current);
                            if self.tool == Tool::Vector {
                                let before = self.vector_orig.take();
                                let dx = cur[0] - start[0];
                                let dy = cur[1] - start[1];
                                if dx * dx + dy * dy >= 4.0 {
                                    let kind = VectorKind::from_shape(self.vector_kind);
                                    let element = self.canvas.add_vector_element(
                                        kind,
                                        (start[0], start[1]),
                                        (cur[0], cur[1]),
                                        self.primary,
                                        self.brush_params.size,
                                        self.shape_filled,
                                        self.brush_params.opacity,
                                    );
                                    if let Some(before) = before {
                                        let after = self.canvas.snapshot();
                                        self.history.push(HistoryEntry::Structural { before, after });
                                    }
                                    self.vector_selected = Some(element.id);
                                    self.mark_dirty();
                                    self.notify(format!("Vector {} added", kind.label()));
                                }
                            } else {
                                let shape = match self.tool {
                                    Tool::ShapeLine => Some(ShapeKind::Line),
                                    Tool::ShapeRect => Some(ShapeKind::Rectangle),
                                    Tool::ShapeEllipse => Some(ShapeKind::Ellipse),
                                    _ => None,
                                };
                                if let Some(shape) = shape {
                                    self.canvas.edit_start();
                                    let diff = draw_shape(
                                        &mut self.canvas,
                                        shape,
                                        (start[0], start[1]),
                                        (cur[0], cur[1]),
                                        self.primary,
                                        self.brush_params.size,
                                        self.brush_params.opacity,
                                        self.shape_filled,
                                    );
                                    self.push_tiles(diff);
                                }
                            }
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::VectorMove {
                        pointer_id,
                        last_delta,
                        element_id,
                        ..
                    } => {
                        if action_pid == pointer_id {
                            let before = self.vector_orig.take();
                            if last_delta != (0.0, 0.0) {
                                if let Some(before) = before {
                                    let after = self.canvas.snapshot();
                                    self.history.push(HistoryEntry::Structural { before, after });
                                    self.mark_dirty();
                                    self.notify("Vector element moved");
                                }
                            }
                            let _ = element_id;
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Move { pointer_id, start, .. } => {
                        if action_pid == pointer_id {
                            if let Some((pos_px, _)) = action_pos {
                                let c = self.canvas_pt(pos_px);
                                let delta = (
                                    (c[0] - start[0]).round() as i32,
                                    (c[1] - start[1]).round() as i32,
                                );
                                self.update_move(delta.0, delta.1);
                            }
                            self.finish_move();
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::CanvasNoop { pointer_id } => {
                        if action_pid == pointer_id || is_last_finger {
                            self.touch.mode = TouchMode::Idle;
                        }
                    }
                    TouchMode::Idle => {}
                }
                if is_last_finger {
                    self.touch.cursor_canvas = None;
                    let elapsed = time - self.touch.tap_start_time;
                    let max_p = self.touch.tap_max_pointers;
                    let moved = self.touch.tap_moved;
                    self.touch.clear_tap();
                    if self.dialog == Dialog::None && !moved && elapsed >= 0.0 && elapsed <= 0.30 {
                        if max_p == 2 && self.settings_two_finger_undo {
                            self.undo();
                        } else if max_p == 3 && self.settings_three_finger_redo {
                            self.redo();
                        }
                    }
                }
            }
            MotionAction::Cancel | MotionAction::Outside => {
                self.cancel_current_mode();
                self.touch.cursor_canvas = None;
                if self.canvas.edit_active() {
                    self.canvas.edit_cancel();
                }
            }
            _ => {}
        }
    }

    fn start_gesture(&mut self, me: &MotionEvent<'_>) {
        self.touch.cursor_canvas = None;
        if matches!(self.touch.mode, TouchMode::VectorMove { .. }) {
            if let Some(orig) = self.vector_orig.take() {
                self.canvas.restore(&orig);
                self.mark_dirty();
            }
        } else if matches!(self.touch.mode, TouchMode::Shape { .. }) {
            self.vector_orig = None;
        }
        if self.canvas.edit_active() {
            self.stroke.cancel(&mut self.canvas);
            self.ruler_anchor = None;
        }
        let n = me.pointer_count();
        if n < 2 {
            self.touch.mode = TouchMode::Idle;
            return;
        }
        let p1 = me.pointer_at_index(0);
        let p2 = me.pointer_at_index(1);
        let pt1 = self.ev_pt([p1.x(), p1.y()]);
        let pt2 = self.ev_pt([p2.x(), p2.y()]);
        let dx = pt2[0] - pt1[0];
        let dy = pt2[1] - pt1[1];
        self.touch.mode = TouchMode::Gesture {
            p1: p1.pointer_id(),
            p2: p2.pointer_id(),
            last_dist: (dx * dx + dy * dy).sqrt().max(0.001),
            last_angle: dy.atan2(dx),
            last_mid: [(pt1[0] + pt2[0]) * 0.5, (pt1[1] + pt2[1]) * 0.5],
        };
    }

    fn begin_canvas_pointer(&mut self, pointer_id: i32, pos_px: [f32; 2], pressure: f32) {
        let c = self.canvas_pt(pos_px);
        let cw = self.canvas.width as f32;
        let ch = self.canvas.height as f32;
        let inside = c[0] >= 0.0 && c[1] >= 0.0 && c[0] < cw && c[1] < ch;
        let pr = if self.settings_pressure && pressure > 0.0 { pressure } else { 1.0 };
        let mut mode = TouchMode::CanvasNoop { pointer_id };
        self.touch.cursor_canvas = Some(c);

        if let Some(kind) = self.tool.brush_kind() {
            self.ruler_anchor = Some((c[0], c[1]));
            let (sx, sy) = self.snap_with_ruler(c[0], c[1]);
            self.stroke = StrokeRuntime::new(kind, self.brush_params, self.primary, self.symmetry);
            self.stroke.begin(&mut self.canvas, sx, sy, pr);
            mode = TouchMode::Stroke { pointer_id };
        } else {
            match self.tool {
                Tool::Bucket => {
                    if inside {
                        let x = c[0].floor() as u32;
                        let y = c[1].floor() as u32;
                        let color = self.primary;
                        let opts = self.fill_opts;
                        let diff = tools::bucket_fill(&mut self.canvas, x, y, color, &opts);
                        self.push_tiles(diff);
                    }
                }
                Tool::Gradient => {
                    if inside {
                        mode = TouchMode::Gradient {
                            pointer_id,
                            start: c,
                            current: c,
                        };
                    }
                }
                Tool::Move => {
                    self.begin_move();
                    mode = TouchMode::Move {
                        pointer_id,
                        start: c,
                        last_delta: (0, 0),
                    };
                }
                Tool::Eyedropper => {
                    if inside {
                        let x = c[0].floor() as u32;
                        let y = c[1].floor() as u32;
                        let sample_all = self.pick_sample_all;
                        if let Some(color) = tools::pick_color(&mut self.canvas, x, y, sample_all) {
                            self.set_primary_from_pick(color);
                            let hex = color.to_hex();
                            self.notify(format!("Picked {hex}"));
                        }
                    }
                }
                Tool::SelectRect => {
                    mode = TouchMode::RectSelect {
                        pointer_id,
                        start: c,
                        current: c,
                    };
                }
                Tool::SelectLasso => {
                    mode = TouchMode::Lasso {
                        pointer_id,
                        points: vec![(c[0], c[1])],
                    };
                }
                Tool::MagicWand => {
                    if inside {
                        let x = c[0].floor() as u32;
                        let y = c[1].floor() as u32;
                        let tol = self.fill_opts.tolerance;
                        let contiguous = self.fill_opts.contiguous;
                        let sample_all = self.fill_opts.sample_all_layers;
                        let sel = tools::magic_wand(&mut self.canvas, x, y, tol, contiguous, sample_all);
                        self.apply_selection(sel);
                    }
                }
                Tool::ShapeLine | Tool::ShapeRect | Tool::ShapeEllipse => {
                    mode = TouchMode::Shape {
                        pointer_id,
                        start: c,
                        current: c,
                    };
                }
                Tool::Vector => {
                    if inside {
                        let ct = self.transform();
                        let scale = (ct.fit_scale * ct.zoom).max(1e-4);
                        let tol = 12.0 / scale;
                        self.vector_orig = Some(self.canvas.snapshot());
                        if let Some(id) = self.canvas.hit_test_vector(c[0], c[1], tol) {
                            self.vector_selected = Some(id);
                            mode = TouchMode::VectorMove {
                                pointer_id,
                                start: c,
                                last_delta: (0.0, 0.0),
                                element_id: id,
                            };
                        } else {
                            self.vector_selected = None;
                            mode = TouchMode::Shape {
                                pointer_id,
                                start: c,
                                current: c,
                            };
                        }
                    }
                }
                Tool::Text => {
                    self.text_pos = (c[0], c[1]);
                    self.open_dialog(Dialog::Text);
                }
                _ => {}
            }
        }
        self.touch.mode = mode;
    }

    pub fn handle_key(&mut self, event: &KeyEvent<'_>) -> bool {
        if event.action() != KeyAction::Down {
            return false;
        }
        match event.key_code() {
            Keycode::Back => {
                if self.dialog != Dialog::None {
                    if self.dialog == Dialog::Gallery {
                        if self.confirm_delete.is_some() {
                            self.confirm_delete = None;
                            return true;
                        }
                        if self.rename_target.is_some() {
                            self.rename_target = None;
                            self.rename_buf.clear();
                            self.rename_upper = false;
                            return true;
                        }
                        if self.gallery_focus.is_some() {
                            self.gallery_focus = None;
                            return true;
                        }
                    }
                    self.close_dialog();
                    true
                } else if self.screen == Screen::Home {
                    false
                } else if self.fullscreen {
                    self.fullscreen = false;
                    true
                } else if self.vector_selected.is_some() {
                    self.vector_selected = None;
                    self.notify("Vector selection cleared");
                    true
                } else if self.view.zoom != 1.0
                    || self.view.offset != [0.0, 0.0]
                    || self.view.rotation != 0.0
                {
                    self.reset_view();
                    true
                } else {
                    self.go_home();
                    true
                }
            }
            _ => false,
        }
    }
}
