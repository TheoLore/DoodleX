# DoodleX

Full-featured native Rust drawing app for Android (ibisPaint X-class), built with custom EGL/GLES3 rendering, `glow`, `egui`, and a platform-independent pure-Rust paint engine. No WebView, no Java/Kotlin app code.

## Features

- Layered raster canvas with blend modes, opacity, clipping masks, alpha lock, visibility, duplicate/merge/reorder/delete/clear.
- Pressure-sensitive brushes: pen, pencil, marker, brush, airbrush, eraser, smudge, and blur; symmetry (vertical, horizontal, radial).
- Tools: bucket fill (global, contiguous, all-layer sampling), linear/radial gradient, eyedropper, rectangle/lasso selection, magic wand, invert, select all, fill selection, delete selection.
- Color picker with HSV/square picker, alpha, primary/secondary swatches, hex entry, recent colors, and color picking from canvas.
- Filters with live preview: brightness/contrast, hue/saturation, grayscale, sepia, invert, threshold, blur, sharpen, posterize.
- Multi-project gallery with thumbnails, new canvas presets/custom size, save/delete project, PNG/JPEG export, and image import as a new layer.
- Undo/redo history, autosave on pause/destroy and before project/filter transitions, and view pan/zoom/rotation with two-finger gestures.
- Hardware back closes dialogs, resets the view, or leaves the activity.

## Controls

- One finger on canvas: draw/tool action.
- Two fingers on canvas: pan, pinch zoom, and rotate.
- Buttons: Menu, Undo, Redo, Fit, Layers, Filter, Save, and primary/secondary color swatches.

## Project layout

- `crates/doodle-core/` - platform-independent engine: canvas tiles, layers, blending, brushes, tools, selections, filters, history, project/import/export. Includes host unit tests.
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
