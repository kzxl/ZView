# ZeroApps Rust Desktop Architecture Standard

This document defines the canonical engineering and architectural standard for pure-Rust desktop applications built on `ZeroRust` (`zero-ui`, `zero-image`, `zero-concurrency`) across `ZeroApps` (with `ZView` as the reference implementation).

---

## 1. Core Architectural Paradigm: MVU + Async Worker Engine

`ZeroUI` is a declarative retained-arena GPU framework (`ZApplication::update` + `ZApplication::view`). Rather than importing OOP/DI patterns from C#/Java (`class` hierarchies, `Rc<RefCell<...>>` two-way observers, or single-implementation `IService` wrappers), all `ZeroApps` Rust desktop applications follow **Model–View–Update (MVU)** coupled with an **Isolated Async Worker Engine**:

```mermaid
flowchart LR
    OS["OS / Window Events (AppEvent)"] --> Keymap["Keymap / ActionId Codec"]
    Keymap --> Cmd["Typed enum AppCommand"]
    Cmd --> Update["app::update (&mut State, &mut Engine, ctx)"]
    Update -->|"send_latest / Gate"| Engine["engine::* (Background Workers & Cache)"]
    Engine -->|"UiWaker + Tick"| Update
    Update --> State["Algebraic State (ViewportContent, Drawers, Overlays)"]
    State -->|"Immutable &State"| View["ui::* (Pure Declarative Views & ZWidget)"]
    View -->|"ActionId"| Keymap
```

---

## 2. Five Architectural Invariants (`A1`–`A5`)

### `A1` — Unidirectional Data Flow & Typed `AppCommand`
- Every UI interaction (button click, context menu item, hotkey, drag handle, toast dismiss) MUST resolve to a single `enum AppCommand`.
- Ad-hoc scattered numeric constants (`ACT_* = 1..N`) across view modules are forbidden. `ActionId` (`u64`) exists solely as a bijective transport key via `AppCommand::to_id(self) -> ActionId` and `AppCommand::from_id(id: ActionId) -> Option<Self>`.

### `A2` — Strict 4-Layer Module Boundaries
Source code MUST be partitioned into four layers under `src/`:

| Layer | Directory | Responsibility | Allowed Dependencies | Forbidden Dependencies |
| --- | --- | --- | --- | --- |
| **Application Core** | `src/app/` | `ZViewApp` state, `AppCommand`, pure keybindings, MVU `update` dispatch | `engine`, `platform`, `ui` (via `view_app`), `zero_ui` | Direct raw GPU/rendering internals |
| **Domain & Async Engine** | `src/engine/` | Background workers, LRU caches, pure math/forensics, atomic FS operations | `zero_image`, `zero_concurrency`, `zero_ui::{ImageHandle, ImageTransform, UiContext, UiWaker}` | `app`, `ui`, declarative widgets (`Element`, `ZButton`) |
| **Platform & Persistence** | `src/platform/` | Config serialization, OS shell/registry/recycle-bin, localization tables (`i18n`) | `std`, `zero_image::{SortBy, SortDirection}` | `app`, `ui`, `engine` |
| **Pure Declarative UI** | `src/ui/` | Stateless view functions `(&ZViewApp, &UiContext) -> Element` and `ZWidget` components | `app::{command, state}`, `platform::i18n`, `engine::forensics` (read-only), `zero_ui` | `&mut ZViewApp`, `std::fs`, `std::thread`, OS/registry calls |

### `A3` — Algebraic State Machines (Zero Boolean Soup)
- Mutually exclusive UI modes and lifecycle states MUST be modeled as sum types (`enum`), making illegal states unrepresentable at compile time:
  - Example: `RightDrawer { None, Exif, Settings }` instead of `exif_open: bool` + `settings_open: bool`.
  - Example: `ActiveOverlay { None, ContextMenu(..), Rename(..) }` instead of separate `open: bool` flags.
  - Example: `ViewportContent { Empty, Loading { path }, Ready(Box<LoadedImage>), Error { message } }` instead of parallel `Option<Handle>`, `Option<String>`, and `Option<PathBuf>` fields that can drift out of sync.

### `A4` — Non-Blocking UI Thread & Bounded Workers
- The UI thread MUST never block on disk I/O, image decoding, heavy histogram computation (`> 2 MP` runs on `hist_worker`), or full channels.
- UI-to-worker channels use non-blocking coalescing (`DedicatedWorker::send_latest`); worker-to-UI channels use non-blocking drop-oldest (`ZeroSender::send_drop_oldest`) guarded by monotonic `GenerationGate` tokens.
- Heavy files (`>= 2 MB`) emit a progressive 2-stage preview (`512px` fast-path / cached filmstrip thumbnail) while full-res decodes in the background; floating loading progress overlays delay by `150 ms` (`LOADING_OVERLAY_DELAY_MS`) to eliminate flicker on fast switches.
- Per-frame GPU uploads are budgeted (e.g., max 4 thumbnails/frame) and continue smoothly via `UiContext::request_redraw_after(...)` + `AppEvent::Tick` rather than spawning redundant OS timer threads.

### `A5` — Panic-Free Production Code & Pragmatic Traits (`R_RUST`, `R_NEV`)
- Non-test crate code MUST enforce compile-time panic hygiene:
  ```rust
  #![cfg_attr(
      not(test),
      deny(
          clippy::unwrap_used,
          clippy::expect_used,
          clippy::panic,
          clippy::todo,
          clippy::unimplemented
      )
  )]
  ```
- Mutex locks recover safely via `.unwrap_or_else(|e| e.into_inner())`; fallible operations return `Result<T, E>` or `Option<T>`.
- `trait` abstractions are introduced **only** at genuine polymorphism seams (`zero_ui::ZWidget` for composable GPU controls, or cross-OS platform backends) — never speculative single-implementation `IFoo` wrappers.
- Every source file MUST stay modular and concise (`< 450 LOC`).

### `A6` — Binary Size, Feature Gating & Distribution Packaging
Synced with the upstream workspace standard in `ZeroRust/docs/DESKTOP_APP_ARCHITECTURE.md`:
- **Static Single Binary Default**: Standalone desktop apps like `ZView` ship as a single static executable (`opt-level = "s"`, Fat LTO, `strip = true`, `panic = "abort"`) paired with `opt-level = 3` overrides on `zero-simd`, `zero-image`, and `fast_image_resize` hot paths (avoid pure Rust `dylib` for single-app delivery because losing cross-crate LTO increases total footprint; reserve `dylib` for multi-app `ZeroSuite` bundles or `ZEXT v1` C-ABI plugins via `zero-ext-abi` for heavy lazy-loaded codecs per `ZeroRust/docs/EXTENSION_STANDARD.md`).
- **OS-Scoped Backends & Modular Codec Features**: `zero-ui-render` disables unused `wgpu` backends via OS-scoped features (`dx12` + `wgsl` on Windows, retaining Vulkan-first + DX12 fallback), while `ZView` exposes `formats-all` (default **10.06 MB** static release binary) alongside slim Modular Core (`--no-default-features`, **6.57 MB** release binary with `src/engine/zext_host.rs` routing both `Unsupported` and `NeedsPlatformCodec` lazily to `zext_codec_pro.dll` (`5.39 MB` `zext-release`) and `zext_codec_wic.dll` (`107 KB`)).

---

## 3. Rust API & Idiomatic Conventions

- **Conversion Naming**: `as_*` (cheap borrow), `to_*` (allocating/converting), `into_*` (consumes `self`).
- **Newtype Safety**: Prefer domain newtypes (`PixelProbe`, `LoadedImage`) and typed enums over raw tuples or magic integers.
- **Builders & Widgets**: Encapsulate multi-primitive GPU vector visuals (`CustomPaint` / `z_canvas` / `HitRegion`) behind `zero_ui::ZWidget` structs (`src/ui/widgets.rs`).
- **Pure Keymapping**: Keyboard handling maps `(KeyCode, KeyModifiers, &AppState, &UiContext) -> Option<AppCommand>` as a pure function with zero side effects.

---

## 4. Pre-Commit Verification Checklist

Every architectural or feature change MUST pass all 4 gates with exit code `0`:
1. `cargo test` — 100% unit & headless UI smoke tests pass.
2. `cargo clippy --no-deps --all-targets -- -D warnings` — 0 warnings, 0 panic/unwrap lint violations.
3. `cargo run -- --smoke-test assets/app.png` — headless layout + image decode verified (`loaded=true`).
4. File size audit — all `src/**/*.rs` files strictly `< 450 LOC`.
