# ZView — Pure-Rust GPU Image Workstation & Telemetry Inspector

[![Platform](https://img.shields.io/badge/Platform-Pure%20Rust%20ZeroUI-orange.svg)]()
[![Architecture](https://img.shields.io/badge/Architecture-Universe%20v4.0-purple.svg)]()
[![License](https://img.shields.io/badge/License-MIT-green.svg)]()

**ZView** is a standalone, pure-Rust GPU-accelerated desktop image viewer and forensic telemetry workstation built on ZeroUniverse's sovereign Rust stack (`zero-ui` + `zero-image` + `zero-concurrency`).

---

## Demo Screenshots

| Obsidian Dark Workstation & RGB Histogram | Forensic 8x Pixel Loupe |
| :---: | :---: |
| ![Obsidian Dark Workstation](docs/screenshots/01-workstation-dark.png) | ![Forensic 8x Loupe](docs/screenshots/02-forensic-loupe.png) |
| **Split-Screen Compare A/B** | **Clean Light & Lazy `ZEXT v1` Settings** |
| ![Split-Screen Compare](docs/screenshots/03-compare-ab.png) | ![Clean Light Settings ZEXT](docs/screenshots/04-settings-zext-light.png) |

---

## Architecture & Capabilities

- **GPU Rendering (`zero-ui`)**: `winit` + `wgpu` SDF renderer + `taffy` layout + `cosmic-text` typography with Obsidian Dark and Clean Light themes, event-driven `UiWaker` wakeups, zero-copy `Arc` GPU uploads, live UI inspector toggle (`F12`), and frame telemetry status bar.
- **Multi-Format Image Decoding (`zero-image`)**: Pure-Rust decoding across 36+ formats (PNG, JPEG, WebP, JXL, SVG, PSD, RAW/DNG, DDS, EXR, HDR, QOI, TIFF, GIF, BMP, ICO, TGA, PNM, etc.) with EXIF metadata parsing and parallel row-stripe luminance histogram analysis.
- **Dual-Tier Caching & Lock-Free Concurrency (`zero-concurrency`)**: Progressive 2-stage async decoding (`512px`/cached-thumb preview while `>= 2 MB` full-res decodes off-thread), `>= 150 ms` anti-flicker loading pill with tabular progress, background `> 2 MP` histogram worker, and fast directory scanning (`scan_directory_fast`) via `DedicatedWorker` (`LatestWins`) + `GenerationGate`, backed by RAM `ImageLruCache` (parallel neighbor prefetch) and VRAM `GpuTextureCache` for zero-upload flips.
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

## Project Structure (4-Layer MVU Architecture)

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and `.project-rule.md` for full architectural invariants (`A1`–`A6`).

```text
ZView/
├── .project-rule.md            # Project rules & R_RUST constraints
├── Cargo.toml                  # Feature-gated dependencies & lean LTO release profile
├── publish.ps1                 # Release build and ZIP packaging script
├── docs/ARCHITECTURE.md        # ZeroApps Rust desktop MVU architecture standard
├── assets/                     # Application icons (app.ico, app.png)
└── src/
    ├── main.rs                 # Panic-free crate denies, CLI/smoke-test bootstrap
    ├── platform/               # Layer 1: Pure OS, config & localization
    │   ├── config.rs           # AppConfig & ThumbFitMode persistence
    │   ├── i18n.rs             # Static Strings table & English locale
    │   ├── i18n_locales.rs     # Vietnamese & Japanese locales
    │   └── shell_menu.rs       # Windows HKCU Explorer menu, Reveal & Recycle Bin
    ├── engine/                 # Layer 2: Non-blocking workers, caches & math
    │   ├── image_pipeline.rs   # Async decode, prefetch & dir scan workers + RAM cache
    │   ├── thumbnail_engine.rs # WorkStealingPool parallel 128px thumbnailer
    │   ├── zext_host.rs        # Lazy ZEXT v1 C-ABI codec plugin loader (`ZextCodecHost`)
    │   ├── gpu_cache.rs        # VRAM GpuTextureCache with byte-budgeted LRU
    │   ├── animation_player.rs # Multi-frame GIF/WebP decoder & timer playback
    │   ├── file_watcher.rs     # Background file-change watcher
    │   ├── slideshow.rs        # Auto-advance slideshow controller
    │   ├── rename_ops.rs       # Single/batch two-phase rename engine
    │   └── forensics.rs        # Zoom-to-cursor, 1:1 scale & O(1) color probe math
    ├── app/                    # Layer 3: Unidirectional MVU state & dispatch
    │   ├── command.rs          # Bijective typed enum AppCommand <-> ActionId
    │   ├── state.rs            # Algebraic state ADTs (RightDrawer, ActiveOverlay, ViewportContent)
    │   ├── keybindings.rs      # Pure keymap (KeyCode, Modifiers) -> Option<AppCommand>
    │   ├── mod.rs              # ZViewApp struct & ZApplication implementation
    │   ├── update.rs           # Central AppCommand dispatcher
    │   ├── update_media.rs     # Async result polling, stepping & reload
    │   ├── update_filmstrip.rs # Filmstrip paging, filtering & thumbnail requests
    │   └── update_ops.rs       # Clipboard copy/paste, Recycle Bin delete & rename flows
    ├── ui/                     # Layer 4: Pure views (&ZViewApp, &UiContext) -> Element
    │   ├── mod.rs              # Top-level view_app composition
    │   ├── widgets.rs          # Reusable ZWidget GPU vector components
    │   ├── titlebar.rs         # Frameless title bar
    │   ├── toolbar.rs          # Main action toolbar
    │   ├── viewport.rs         # Image surface, loupe & compare A/B split view
    │   ├── filmstrip.rs        # Virtualized thumbnail strip & filter bar
    │   ├── exif_drawer.rs      # EXIF metadata & RgbHistogramScope drawer
    │   ├── settings_drawer.rs  # Settings drawer
    │   ├── context_menu.rs     # Right-click context menu overlay
    │   ├── rename_modal.rs     # Single/batch rename modal overlay
    │   └── statusbar.rs        # Load source, pixel probe, RAM/GPU cache & FPS bar
    └── tests/                  # Unit, invariant & headless UI smoke-test suite
        ├── mod.rs              # Core viewer, pipeline & filmstrip tests
        ├── arch.rs             # AppCommand bijection, ADT exclusion & ZWidget tests
        ├── i18n.rs             # Localization & Settings drawer tests
        ├── media.rs            # Clipboard, Recycle Bin, animation & watcher tests
        └── pro.rs              # Pro workstation, rename & stepping tests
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
cargo clippy --no-deps --all-targets -- -D warnings
cargo test
cargo test --no-default-features
```

### Release Builds (Full Static vs Modular `ZEXT v1` Core)
- **Full Static Edition (default, 36+ formats in 1 file, `10.06 MB` win-x64)**:
  ```powershell
  cargo build --release
  .\publish.ps1 -Version "v2.0.0" -Mode Full
  ```
- **Modular Core + Lazy `ZEXT` Plugin Edition (`zview.exe` `6.57 MB` Core + `zext_codec_pro.dll` `5.39 MB` + `zext_codec_wic.dll` `107 KB` for HEIC/AVIF)**:
  ```powershell
  cargo build --release --no-default-features
  .\publish.ps1 -Version "v2.0.0" -Mode Modular
  ```
  `ZextCodecHost` scans `extensions/*/manifest.json` (or `$env:ZVIEW_EXTENSIONS_DIR`) at startup with zero DLL loads, displays discovered plugin states (`Idle` / `Loaded`) in the Settings drawer (`S`), and dynamically loads plugins on demand for specialty (`SVG`, `JXL`, `RAW`, `EXR`, `PSD`) and OS-backed (`HEIC`, `HEIF`, `AVIF`, `JXR`) formats.
Outputs `publish/zview/zview.exe` and `publish/release/ZView-v2.0.0-win-x64[-modular].zip`.

---

## License
Released under the [MIT License](LICENSE).
