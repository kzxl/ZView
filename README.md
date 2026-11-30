# ZView — Pure-Rust GPU Image Workstation & Telemetry Inspector

[![Platform](https://img.shields.io/badge/Platform-Pure%20Rust%20ZeroUI-orange.svg)]()
[![Architecture](https://img.shields.io/badge/Architecture-Universe%20v4.0-purple.svg)]()
[![License](https://img.shields.io/badge/License-MIT-green.svg)]()

**ZView** is a standalone, pure-Rust GPU-accelerated desktop image viewer and telemetry workstation built on ZeroUniverse's sovereign Rust stack (`zero-ui` + `zero-image`).

---

## Architecture & Capabilities

- **GPU Rendering (`zero-ui`)**: `winit` + `wgpu` SDF renderer + `taffy` layout + `cosmic-text` typography with Obsidian Dark and Clean Light themes, live UI inspector toggle (`F12 Inspector`), and frame telemetry status bar.
- **Multi-Format Image Decoding (`zero-image`)**: Pure-Rust decoding across 36+ formats (PNG, JPEG, WebP, JXL, SVG, PSD, RAW/DNG, DDS, EXR, HDR, QOI, TIFF, GIF, BMP, ICO, TGA, PNM, etc.) with EXIF metadata parsing and luminance histogram analysis.
- **Folder Navigation & Viewport Controls**: Natural filename sorting via `scan_directory`, smooth mouse-wheel zoom, drag-to-pan, fit-to-window (`1.0x`), `1:1` zoom (`2.0x`), drag-and-drop file loading, and CLI path launch.
- **Metadata & Histogram Drawer**: Toggleable side panel displaying luminance histogram bars, average luma, shadow/highlight clipping percentages, decode latency, resolution, aspect ratio, and EXIF camera telemetry.

---

## Keyboard & Mouse Controls

| Input | Action |
| :--- | :--- |
| **`Right` / `Space`** | Next image in current folder |
| **`Left` / `Backspace`** | Previous image in current folder |
| **`MouseWheel`** | Zoom in / out |
| **`MouseDrag`** | Pan image inside viewport |
| **`=` / `-`** | Zoom in / out |
| **`F`** | Fit image and reset pan |
| **`I`** | Toggle EXIF & Histogram drawer |
| **`T`** | Toggle Obsidian Dark / Clean Light theme |

---

## Project Structure

```text
ZView/
├── .project-rule.md    # Project rules and architecture metadata
├── Cargo.toml          # Rust package manifest (zero-ui + zero-image)
├── publish.ps1         # Release build and ZIP packaging script
├── assets/
│   ├── app.ico         # Application icon
│   └── app.png         # Application icon PNG
└── src/
    ├── main.rs         # ZViewApp state machine, event loop, CLI & unit tests
    ├── titlebar.rs     # Top title bar with theme & inspector toggles
    ├── toolbar.rs      # Action toolbar (open, folder step, zoom, drawer toggle)
    ├── viewport.rs     # Image decoding, folder stepping, zoom/pan canvas
    ├── exif_drawer.rs  # Luminance histogram and EXIF metadata side drawer
    └── statusbar.rs    # Image summary and GPU node/FPS telemetry bar
```

---

## Building, Testing & Running

### Run Application
```bash
cargo run
cargo run -- path/to/image.png
```

### Run Headless Smoke Test
```bash
cargo run -- --smoke-test assets/app.png
```

### Lint & Unit Tests
```bash
cargo clippy --all-targets -- -D warnings
cargo test
```

### Package Release Build
```powershell
.\publish.ps1 -Version "v0.1.0"
```
Outputs `publish/zview/zview.exe` and `publish/release/ZView-v0.1.0-win-x64.zip`.

---

## License
Released under the [MIT License](LICENSE).
