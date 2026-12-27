# DoodleX

Full-featured native Rust drawing app for Android (ibisPaint X-class), built with native **Vulkan** + automatic **EGL/GLES3** fallback behind a common `Renderer` trait, `ash`, `glow`, `egui`, and a platform-independent pure-Rust paint engine. No WebView, no Java/Kotlin app code.

## Features

- Original Material 3 studio UI (Dark, Light & OLED Black themes with palette tokens, persistent settings): Home / My Gallery launch screen with quick-create canvas presets, recent artwork cards and New Canvas sheet; Project Manager with thumbnail rows, on-screen rename keyboard, duplicate, delete confirmation and per-project export; compact canvas top bar with Home, Ruler & Fullscreen toggles, 10 tool groups, contextual action strip, dual size/opacity sliders, overlapping primary/secondary color chips, and modal dialogs.
- 16 pressure-sensitive brushes: pen, pencil, marker, paint brush, airbrush, ink, calligraphy, chalk, charcoal, pastel, watercolor, neon, pixel, eraser, smudge, blur; brush search, recently used brushes, stroke previews, per-brush parameter memory, pressure dynamics, stabilizer, grain, and symmetry (vertical, horizontal, both, radial).
- Drawing rulers with exact mathematical snapping: Straight, Parallel, Circle, and Ellipse guides with live canvas overlays, angle/radius/center controls, and quick presets.
- Tools: bucket fill (contiguous/global, tolerance, all-layer sampling, alpha lock), linear/radial gradient, eyedropper, move tool, **Layer Transform** dialog (premultiplied bilinear scale, rotate, offset, flip H/V with live preview), **Shape tools** (line, rectangle, ellipse with outline/filled & live preview), **editable Vector tools** (line, rectangle, ellipse on automatic Vector layers: drag to create, tap/drag to select and move, apply style, duplicate, delete, rasterize; elements persist in project metadata and render into exports/thumbnails), **Vector Text tool** (pure-Rust anti-aliased ASCII stroke font, multi-line, alignment, weight, rotation, on-screen keypad, live canvas preview, new-layer option), rectangle/lasso selection, magic wand with boolean modes (Replace/Add/Subtract/Intersect), select all, invert, fill, copy/cut/paste, and delete selection.
- **Comic Frame Divider**: 7 panel layouts (2 Side, 2 Stack, 3 Tier, 4-Koma, 2x2, Hero + 2, 2x3) with adjustable margin, gutter, border width, primary border color, and optional gutter fill.
- **Procedural Material Library**: Halftone, Tone Lines, Crosshatch, Checker, Speed Lines, Speech Bubble, and Burst Bubble (respecting selection & primary color).
- **Floating Reference Window**: draggable, resizable live canvas overview or imported reference image with tap-to-sample color picking.
- **Drawing Playback**: memory-bounded session timelapse recorder with Play/Pause, Restart, 1x/2x/4x speed, and timeline scrubbing.
- Color dialog with HSV square, RGB/hue/alpha sliders, hex input, primary/secondary targets, recent colors, and an editable preset palette.
- 17 filters across five categories with live preview: brightness/contrast, hue/saturation, vibrance, temperature, invert, grayscale, sepia, blur, sharpen, emboss, edge detect, posterize, threshold, vignette, noise, pixelate, chromatic shift.
- Layer stack with thumbnails, vector-layer badge, opacity, 18 blend modes, visibility, alpha lock, clipping masks, flip horizontal/vertical, duplicate, reorder, merge down, merge visible, clear, and delete.
- Canvas operations: resize, rotate 90, flip horizontal/vertical, trim transparent edges, presets, custom size, grid overlay, and five background styles (white, paper, blueprint, dark, transparent).
- My Gallery home screen and multi-project manager: recent artwork cards, quick presets (9:16, 1:1, 16:9), per-project thumbnails, paging, sorted rows, on-screen-keyboard rename, copy/duplicate, delete confirmation, per-project export, and image import as a fitted new layer or floating reference.
- Starts on My Gallery; a canvas opens only when you create one or pick an artwork. Back from a canvas returns Home, and active projects autosave before leaving.
- Export dialog with PNG/JPEG format, 10-200% output scale, JPEG quality, transparent or flattened background, and destination confirmation.
- Undo/redo history (plus configurable 2-finger tap undo & 3-finger tap redo), transactional project saves with staged directory swaps and automatic recovery of interrupted saves, periodic autosave plus save on pause/destroy and before project/filter transitions, persistent `settings.json` (including selectable brush cursor, cache cleanup and reset), fullscreen canvas mode, and view pan/zoom/rotation with two-finger gestures.

## Controls

- One finger on canvas: draw or use the selected tool; drag with Move to reposition the active layer or selection; tap or drag with Vector to select/move an element, or drag empty canvas to create one; tap with Text to place text.
- Two fingers on canvas: pan, pinch zoom, and twist to rotate; a second finger cancels the current stroke and starts transforming. A Reset pill appears at top right whenever the view is panned, zoomed, or rotated.
- Quick taps: two-finger tap to undo, three-finger tap to redo (configurable in Settings).
- Top bar: Home/Gallery, Undo, Redo, project summary/menu, Rulers, Fullscreen, Layers with count badge, and More menu.
- Bottom dock: tool groups, contextual chips/actions, quick sliders, brush tuning, and primary/secondary color chips.
- Home / My Gallery: tap a recent artwork to reopen it, tap a quick format to create a canvas, or use the + button for custom size. Project Manager, Import and Settings are available from the top bar and bottom navigation.
- Hardware back closes a dialog, exits fullscreen, returns Home from the canvas, or resets the view.

## Project layout

- `crates/doodle-core/` - platform-independent engine: canvas tiles, layers, vector elements/renderer, blending, brushes, rulers, shapes, text rasterizer, affine transform, comic panels & materials, tools, selections, filters, ops, history, persistent settings, and atomic project/import/export IO. Includes host unit tests.
- `crates/doodle-app/` - Android entrypoint (`android_main`), Vulkan (`ash` + hand-written SPIR-V) + EGL/GLES3 (`glow`) renderers behind a common `Renderer` trait, egui UI, floating reference window, state/actions, and touch/key input.
- `android/` - NativeActivity manifest and resources/icons.
- `.github/workflows/android.yml` - runs core tests, cross-compiles `doodle-app` for arm64-v8a/armeabi-v7a/x86_64 with `cargo-ndk`, packages/signs the APK, and updates the rolling `latest` prerelease.

## Build

Local builds on-device are intentionally not used; CI is the build/test environment.

```bash
gh run list --workflow android.yml
gh run watch
gh run view --log-failed
```

Download the latest CI APK:

```bash
gh release download latest --pattern DoodleX.apk
adb install -r DoodleX.apk
```

Requires Android 8.0 (API 26)+ with OpenGL ES 3.0. CI uses an ephemeral signing key unless repository secrets `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, and optional `ANDROID_KEY_ALIAS` are configured; set them (base64 PKCS12/JKS) for update-compatible APKs across runs.
