mod input;
mod render;
mod state;
mod ui;

use std::ffi::c_void;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use android_activity::input::InputEvent;
use android_activity::ndk::native_window::NativeWindow;
use android_activity::{
    AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags,
};

use state::App;

struct Gfx {
    renderer: Box<dyn render::Renderer>,
    window: NativeWindow,
}

impl Gfx {
    fn new(window: NativeWindow) -> Result<Self, String> {
        let window_ptr = window.ptr().as_ptr() as *mut c_void;
        let renderer = render::create_renderer(window_ptr)?;
        Ok(Self { renderer, window })
    }
}

fn suspend_and_save(state: &mut App) {
    if let Some(p) = state.touch.egui_pos_px {
        let scale = state.ppp.max(0.01);
        let pos = egui::pos2(p[0] / scale, p[1] / scale);
        state
            .egui_events
            .push(egui::Event::PointerMoved(pos));
        state.egui_events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        state.egui_events.push(egui::Event::PointerGone);
    }
    state.stroke.cancel(&mut state.canvas);
    state.touch.reset();
    state.save_user_settings();
    if state.settings_autosave {
        state.save_now(false);
    }
}

fn process_input(app: &AndroidApp, state: &mut App, now: f64) {
    let Ok(mut iter) = app.input_events_iter() else {
        return;
    };
    loop {
        let read = iter.next(|event| match event {
            InputEvent::MotionEvent(me) => {
                state.handle_motion(me, now);
                InputStatus::Handled
            }
            InputEvent::KeyEvent(key) => {
                if state.handle_key(key) {
                    InputStatus::Handled
                } else {
                    InputStatus::Unhandled
                }
            }
            _ => InputStatus::Unhandled,
        });
        if !read {
            break;
        }
    }
}

fn render_frame(
    gfx: &mut Gfx,
    egui_ctx: &egui::Context,
    state: &mut App,
    now: f64,
) -> Result<(), String> {
    let width = gfx.window.width();
    let height = gfx.window.height();
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let screen_px = [width as f32, height as f32];
    state.set_screen(width as u32, height as u32);
    state.time = now;

    let ppp = state.ppp.max(0.01);
    let screen_rect = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(state.screen_pt[0].max(1.0), state.screen_pt[1].max(1.0)),
    );
    let mut raw = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(now),
        predicted_dt: 1.0 / 60.0,
        events: std::mem::take(&mut state.egui_events),
        focused: true,
        ..Default::default()
    };
    if let Some(viewport) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
        viewport.native_pixels_per_point = Some(ppp);
        viewport.inner_rect = Some(screen_rect);
        viewport.outer_rect = Some(screen_rect);
        viewport.focused = Some(true);
    }

    let output = egui_ctx.run(raw, |ctx| {
        ui::show_ui(ctx, &mut *state);
    });
    let primitives = egui_ctx.tessellate(output.shapes, ppp);

    let ct = state.transform();
    let params = render::PaintParams {
        canvas_w: state.canvas.width,
        canvas_h: state.canvas.height,
        vp_center_px: [ct.vp_center[0] * ppp, ct.vp_center[1] * ppp],
        offset_px: [ct.offset[0] * ppp, ct.offset[1] * ppp],
        fit_px: ct.fit_scale * ppp,
        zoom: ct.zoom,
        rotation: ct.rotation,
    };

    gfx.renderer.render(
        &mut state.canvas,
        &params,
        screen_px,
        ppp,
        &primitives,
        &output.textures_delta,
    )?;
    gfx.renderer.present()
}

#[no_mangle]
pub fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("DoodleX"),
    );
    log::info!("DoodleX starting");

    app.set_window_flags(WindowManagerFlags::KEEP_SCREEN_ON, WindowManagerFlags::empty());

    let internal = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/doodlex"));
    let shared = app.external_data_path().unwrap_or_else(|| internal.clone());
    let mut state = App::new_from_paths(
        internal.join("projects"),
        shared.join("exports"),
        shared.join("imports"),
    );

    let mut egui_ctx = egui::Context::default();
    let mut gfx: Option<Gfx> = None;
    let start = Instant::now();
    let mut resumed = false;

    loop {
        let mut initialize_window = false;
        let mut drop_window = false;
        let mut suspend = false;
        let mut exit = false;

        let timeout = if resumed && gfx.is_some() {
            Some(Duration::from_millis(0))
        } else {
            Some(Duration::from_millis(200))
        };
        app.poll_events(timeout, |event| match event {
            PollEvent::Main(main) => match main {
                MainEvent::InitWindow { .. } => {
                    initialize_window = true;
                }
                MainEvent::TerminateWindow { .. } => {
                    drop_window = true;
                    suspend = true;
                }
                MainEvent::Resume { .. } => {
                    resumed = true;
                    initialize_window = true;
                }
                MainEvent::Pause | MainEvent::Stop => {
                    resumed = false;
                    suspend = true;
                }
                MainEvent::Destroy => {
                    resumed = false;
                    suspend = true;
                    exit = true;
                }
                MainEvent::WindowResized { .. }
                | MainEvent::RedrawNeeded { .. }
                | MainEvent::ContentRectChanged { .. }
                | MainEvent::InsetsChanged { .. } => {}
                MainEvent::LowMemory => {
                    log::warn!("Android reports low memory");
                }
                _ => {}
            },
            PollEvent::Wake | PollEvent::Timeout => {}
            _ => {}
        });

        if suspend {
            suspend_and_save(&mut state);
        }
        if exit {
            break;
        }
        if drop_window {
            gfx = None;
        }
        if initialize_window && gfx.is_none() {
            if let Some(window) = app.native_window() {
                match Gfx::new(window) {
                    Ok(g) => {
                        log::info!("Graphics initialized");
                        gfx = Some(g);
                        egui_ctx = egui::Context::default();
                        state.reset_render_caches();
                    }
                    Err(e) => {
                        log::error!("Graphics initialization failed: {e}");
                    }
                }
            }
        }

        let now = start.elapsed().as_secs_f64();
        state.time = now;
        process_input(&app, &mut state, now);

        if resumed {
            let err = if let Some(g) = gfx.as_mut() {
                render_frame(g, &egui_ctx, &mut state, now).err()
            } else {
                None
            };
            if let Some(e) = err {
                log::error!("Renderer error ({e}); falling back to GLES3");
                gfx = None;
                if let Some(window) = app.native_window() {
                    match render::gl::GlBackend::new(window.ptr().as_ptr() as *mut c_void) {
                        Ok(renderer) => {
                            log::info!("GLES3 fallback initialized");
                            gfx = Some(Gfx {
                                renderer: Box::new(renderer),
                                window,
                            });
                            egui_ctx = egui::Context::default();
                            state.reset_render_caches();
                        }
                        Err(gl_err) => {
                            log::error!("GLES3 fallback failed: {gl_err}");
                        }
                    }
                }
            }
        }

        if resumed {
            state.maybe_autosave();
        }
    }

    log::info!("DoodleX exiting");
}
