# ZView — Pure-Rust GPU Image Workstation & Telemetry Inspector

[![Platform](https://img.shields.io/badge/Platform-Pure%20Rust%20ZeroUI-orange.svg)]()
[![Architecture](https://img.shields.io/badge/Architecture-Universe%20v4.0-purple.svg)]()
[![License](https://img.shields.io/badge/License-MIT-green.svg)]()

**ZView** is a standalone, pure-Rust GPU-accelerated desktop image viewer and forensic telemetry workstation built on ZeroUniverse's sovereign Rust stack (`zero-ui` + `zero-image` + `zero-concurrency`).

---

## Architecture & Capabilities

- **GPU Rendering (`zero-ui`)**: `winit` + `wgpu` SDF renderer + `taffy` layout + `cosmic-text` typography with Obsidian Dark and Clean Light themes, event-driven `UiWaker` wakeups, zero-copy `Arc` GPU uploads, live UI inspector toggle (`F12`), and frame telemetry status bar.
- **Multi-Format Image Decoding (`zero-image`)**: Pure-Rust decoding across 36+ formats (PNG, JPEG, WebP, JXL, SVG, PSD, RAW/DNG, DDS, EXR, HDR, QOI, TIFF, GIF, BMP, ICO, TGA, PNM, etc.) with EXIF metadata parsing and parallel row-stripe luminance histogram analysis.
- **Dual-Tier Caching & Lock-Free Concurrency (`zero-concurrency`)**: First-Frame-First asynchronous decoding and fast directory scanning (`scan_directory_fast`) via `DedicatedWorker` (`LatestWins`) + `GenerationGate`, backed by a `zero-image` RAM `ImageLruCache` (parallel neighbor prefetch) and a VRAM `GpuTextureCache` for zero-upload flips.
- **GPU Shader Transforms & Forensic Inspection**: Zero-cost WGSL rotation (`90° CW/CCW`), horizontal/vertical flip, automatic Nearest texel snapping (`>=400%`), sub-pixel grid overlay (`>=800%` or `G`), alpha checkerboard backdrop (`A`), zoom-to-cursor, real `1:1` pixel scale (`1`), `O(1)` live RGB/Hex color probe, and lazy histogram computation.
- **Virtualized Filmstrip & Parallel Thumbnail Engine**: Bottom filmstrip (`B`) with **`Fill` / `Fit` / `Strip`** thumbnail sizing, `SortBy` + direction controls (`Name`, `Date`, `Size`, `Ext`), instant filename filter (`Ctrl+F` / `/`), and parallel 128px thumbnail decoding via `WorkStealingPool`.
- **Dual Context Menus, Fullscreen & Persistent Config**: In-app right-click context menu (`Reveal in Explorer`, `Copy Path`, transforms, display toggles, Windows shell registration), HKCU Windows Explorer integration (`--register-context` / `--unregister-context`), borderless fullscreen (`F11`), and automatic preference persistence (`config.cfg`).
- **Settings Drawer & Multi-Language UI (`S`)**: Slide-in right-hand Settings drawer (`S`) with live language switching (**English / Tiếng Việt / 日本語**), theme selector, filmstrip thumbnail fit controls, display overlay switches, and Windows Explorer menu registration status.
- **Clipboard, Recycle Bin, Live Auto-Reload & Animation**: Copy/paste decoded DIB images (`Ctrl+C` / `Ctrl+V`), safe Recycle Bin deletion (`Del` via `SHFileOperationW`), zero-CPU idle live file auto-reload preserving zoom/pan/rotation, and async frame-accurate playback for animated **GIF & WebP** (`P`, `.`, `,`).
- **Pro GPU Workstation Suite**: Single-pass WGSL channel isolation (`RGBA` / `R` / `G` / `B` / `Alpha` / `Luma` via `C`), real-time 8x cursor Loupe (`Z`), interactive Split-Screen Compare A/B (`X` + draggable divider / `[` `]`), automatic Slideshow (`F5`), and Single/Batch File Rename (`F2`).

---

## Keyboard & Mouse Controls

| Input | Action |
| :--- | :--- |
| **`Right` / `Space`** | Next image in current folder |
| **`Left` / `Backspace`** | Previous image in current folder |
| **`MouseWheel`** | Zoom in / out anchored at cursor |
| **`MouseDrag`** | Pan image inside viewport |
| **`=` / `-`** | Zoom in / out |
| **`F` / `0`** | Fit image and reset pan |
| **`1`** | Actual pixel size (`1:1`) |
| **`R` / `L`** | Rotate 90° Clockwise / Counter-Clockwise (GPU) |
| **`H` / `V`** | Flip Horizontally / Vertically (GPU) |
| **`RightClick`** | Open in-app context menu |
| **`DoubleClick`** | Toggle Fit / `1:1` actual pixels |
| **`A`** | Toggle alpha checkerboard backdrop |
| **`G`** | Toggle forensic sub-pixel grid |
| **`B`** | Toggle virtualized bottom filmstrip |
| **`F11`** | Toggle borderless fullscreen |
| **`Ctrl+Shift+C`** | Copy current file path to clipboard |
| **`Ctrl+C` / `Ctrl+V`** | Copy current image / Paste image from clipboard |
| **`Del`** | Move current image file to Windows Recycle Bin |
| **`P` / `.` / `,`** | Play/pause animation, next frame, previous frame (GIF/WebP) |
| **`C`** | Cycle GPU shader channel (`RGBA` / `Red` / `Green` / `Blue` / `Alpha` / `Luma`) |
| **`Z`** | Toggle 8x pixel-snapped cursor Loupe |
| **`X` / `[` `]`** | Toggle Split-Screen Compare A/B and adjust divider |
| **`F5`** | Start / stop Slideshow |
| **`F2`** | Open Single / Batch Rename modal |
| **`Ctrl+F` / `/`** | Open filmstrip and focus filename filter |
| **`I`** | Toggle EXIF & Histogram drawer |
| **`S`** | Toggle Settings drawer (language, theme, filmstrip, display, Explorer menu) |
| **`T`** | Toggle Obsidian Dark / Clean Light theme |
| **`Esc`** | Close context menu, Settings drawer, exit fullscreen, or close filmstrip |

---

## Project Structure

```text
ZView/
├── .project-rule.md        # Project rules and architecture metadata
├── Cargo.toml              # Rust package manifest (zero-ui + zero-image + zero-concurrency)
├── publish.ps1             # Release build and ZIP packaging script
├── assets/
│   ├── app.ico             # Application icon
│   └── app.png             # Application icon PNG
└── src/
    ├── main.rs             # ZViewApp state machine, event loop, CLI entry point
    ├── config.rs           # Zero-dependency configuration persistence
    ├── i18n.rs             # Static localization engine & English table
    ├── i18n_locales.rs     # Vietnamese and Japanese localization tables
    ├── settings_drawer.rs  # Right-hand Settings drawer (language, theme, display, shell)
    ├── media_ops.rs        # Clipboard image, Recycle Bin delete, folder navigation & reload
    ├── file_watcher.rs     # Background file-change watcher for live auto-reload
    ├── animation_player.rs # Multi-frame GIF/WebP decoder & timer playback engine
    ├── pro_suite.rs        # GPU channel isolation, 8x Loupe, Compare A/B & Slideshow
    ├── rename_modal.rs     # Single file & collision-safe batch rename modal
    ├── keybindings.rs      # Global keyboard shortcut dispatcher
    ├── context_menu.rs     # In-app right-click floating context menu
    ├── shell_menu.rs       # Windows HKCU Explorer context menu & file reveal
    ├── image_pipeline.rs   # Async decode, neighbor prefetch, and dir scan workers
    ├── thumbnail_engine.rs # WorkStealingPool parallel 128px thumbnail generator
    ├── gpu_cache.rs        # VRAM GpuTextureCache with LRU eviction
    ├── forensics.rs        # Zoom-to-cursor, 1:1 scale, O(1) color probe, lazy histogram
    ├── viewport.rs         # Viewport state, cache lookup, and image canvas rendering
    ├── filmstrip.rs        # Virtualized bottom filmstrip carousel & filename filter
    ├── titlebar.rs         # Top title bar with theme & inspector toggles
    ├── toolbar.rs          # Action toolbar (navigation, zoom, GPU transforms, drawers)
    ├── exif_drawer.rs      # Luminance histogram and EXIF metadata side drawer
    ├── statusbar.rs        # Load telemetry, RGB/Hex probe, RAM/GPU cache & FPS bar
    └── tests.rs            # Unit & integration test suite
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
