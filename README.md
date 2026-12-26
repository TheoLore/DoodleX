# DoodleX

Full-featured native Rust drawing app for Android (ibisPaint X-class), built with custom EGL/GLES3 rendering, `glow`, `egui`, and a platform-independent pure-Rust paint engine. No WebView, no Java/Kotlin app code.

## Features

- Original Material 3 dark studio UI: compact top bar, 9 tool groups, contextual action strip, dual size/opacity sliders, overlapping primary/secondary color chips, and modal dialogs.
- 16 pressure-sensitive brushes: pen, pencil, marker, paint brush, airbrush, ink, calligraphy, chalk, charcoal, pastel, watercolor, neon, pixel, eraser, smudge, blur; per-brush parameter memory, pressure dynamics, stabilizer, grain, and symmetry (vertical, horizontal, both, radial).
- Tools: bucket fill (contiguous/global, tolerance, all-layer sampling, alpha lock), linear/radial gradient, eyedropper, move tool for layers and selections, rectangle/lasso selection, magic wand, select all, invert, fill, copy/cut/paste, and delete selection.
- Color dialog with HSV square, hue and alpha sliders, primary/secondary targets, recent colors, and a preset palette.
- 17 filters across five categories with live preview: brightness/contrast, hue/saturation, vibrance, temperature, invert, grayscale, sepia, blur, sharpen, emboss, edge detect, posterize, threshold, vignette, noise, pixelate, chromatic shift.
- Layer stack with thumbnails, opacity, 18 blend modes, visibility, alpha lock, clipping masks, flip horizontal/vertical, duplicate, reorder, merge down, merge visible, clear, and delete.
- Canvas operations: resize, rotate 90, flip horizontal/vertical, trim transparent edges, presets, custom size, and five background styles (white, paper, blueprint, dark, transparent).
- Multi-project gallery with thumbnails and paging, save/delete project, PNG/JPEG export, and image import as a fitted new layer.
- Undo/redo history, autosave on pause/destroy and before project/filter transitions, and view pan/zoom/rotation with two-finger gestures.

## Controls

- One finger on canvas: draw or use the selected tool; drag with Move to reposition the active layer or selection.
- Two fingers on canvas: pan, pinch zoom, and twist to rotate; a second finger cancels the current stroke and starts transforming.
- Top bar: Home/Gallery, Undo, Redo, project summary/menu, Layers with count badge, and More menu.
- Bottom dock: tool groups, contextual chips/actions, quick sliders, brush tuning, and primary/secondary color chips.
- Hardware back closes a dialog, else resets the view.

## Project layout

- `crates/doodle-core/` - platform-independent engine: canvas tiles, layers, blending, brushes, tools, selections, filters, ops, history, project/import/export. Includes host unit tests.
- `crates/doodle-app/` - Android entrypoint (`android_main`), EGL/GLES3 + glow renderer, egui UI, state/actions, touch/key input.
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
