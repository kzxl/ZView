mod exif_drawer;
mod image_pipeline;
mod statusbar;
mod titlebar;
mod toolbar;
mod viewport;

use std::path::PathBuf;
use zero_ui::{
    col, row, run, run_headless_smoke_test, AppEvent, Element, KeyCode, UiContext, ZApplication,
    ZTheme,
};

pub const ACT_OPEN_FILE: u64 = 1;
pub const ACT_PREV_IMG: u64 = 2;
pub const ACT_NEXT_IMG: u64 = 3;
pub const ACT_ZOOM_IN: u64 = 4;
pub const ACT_ZOOM_OUT: u64 = 5;
pub const ACT_ZOOM_FIT: u64 = 6;
pub const ACT_ZOOM_100: u64 = 7;
pub const ACT_TOGGLE_EXIF: u64 = 8;
pub const ACT_TOGGLE_THEME: u64 = 9;
pub const ACT_TOGGLE_INSPECTOR: u64 = 10;

pub struct ZViewApp {
    pub initial_path: Option<PathBuf>,
    pub viewport: viewport::ViewportState,
    pub exif: exif_drawer::ExifDrawerState,
}

impl ZViewApp {
    pub fn new(initial_path: Option<PathBuf>) -> Self {
        Self {
            initial_path,
            viewport: viewport::ViewportState::default(),
            exif: exif_drawer::ExifDrawerState::default(),
        }
    }

    fn handle_action(&mut self, action: u64, ctx: &mut UiContext) {
        match action {
            ACT_OPEN_FILE => {
                if let Some(path) = ctx.open_image_dialog() {
                    self.open_path(&path, ctx);
                }
            }
            ACT_PREV_IMG => self.step_folder(-1, ctx),
            ACT_NEXT_IMG => self.step_folder(1, ctx),
            ACT_ZOOM_IN => self.viewport.zoom = (self.viewport.zoom * 1.25).min(16.0),
            ACT_ZOOM_OUT => self.viewport.zoom = (self.viewport.zoom * 0.8).max(0.05),
            ACT_ZOOM_FIT => {
                self.viewport.zoom = 1.0;
                self.viewport.pan = (0.0, 0.0);
            }
            ACT_ZOOM_100 => {
                self.viewport.zoom = 2.0;
                self.viewport.pan = (0.0, 0.0);
            }
            ACT_TOGGLE_EXIF => self.exif.open = !self.exif.open,
            ACT_TOGGLE_THEME => {
                ctx.theme = if ctx.theme.is_dark {
                    ZTheme::clean_light()
                } else {
                    ZTheme::obsidian_dark()
                };
            }
            ACT_TOGGLE_INSPECTOR => ctx.inspector_enabled = !ctx.inspector_enabled,
            _ => {}
        }
    }
}

impl ZApplication for ZViewApp {
    fn on_init(&mut self, ctx: &mut UiContext) {
        self.viewport.pipeline.attach_waker(ctx.waker());
        if let Some(path) = self.initial_path.clone() {
            self.open_path(&path, ctx);
        }
    }

    fn update(&mut self, event: AppEvent, ctx: &mut UiContext) {
        match event {
            AppEvent::Click(id) => self.handle_action(id, ctx),
            AppEvent::DroppedFile(path) => self.open_path(&path, ctx),
            AppEvent::MouseWheel { delta_y, .. } => {
                if delta_y > 0.0 {
                    self.viewport.zoom = (self.viewport.zoom * 1.15).min(16.0);
                } else if delta_y < 0.0 {
                    self.viewport.zoom = (self.viewport.zoom * 0.87).max(0.05);
                }
            }
            AppEvent::MouseDrag { dx, dy } => {
                self.viewport.pan.0 += dx;
                self.viewport.pan.1 += dy;
            }
            AppEvent::KeyPress(key) => match key {
                KeyCode::ArrowRight | KeyCode::Space => self.step_folder(1, ctx),
                KeyCode::ArrowLeft | KeyCode::Backspace => self.step_folder(-1, ctx),
                KeyCode::KeyF => self.handle_action(ACT_ZOOM_FIT, ctx),
                KeyCode::KeyI => self.handle_action(ACT_TOGGLE_EXIF, ctx),
                KeyCode::KeyT => self.handle_action(ACT_TOGGLE_THEME, ctx),
                KeyCode::Equal => self.handle_action(ACT_ZOOM_IN, ctx),
                KeyCode::Minus => self.handle_action(ACT_ZOOM_OUT, ctx),
                _ => {}
            },
            AppEvent::Wake | AppEvent::FrameRendered { .. } => self.poll_async_results(ctx),
            AppEvent::TextInput(_)
            | AppEvent::ImePreedit { .. }
            | AppEvent::ImeCommit(_) => {}
        }
    }

    fn view(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        col()
            .fill()
            .bg(t.bg_primary)
            .child(self.view_titlebar(ctx))
            .child(self.view_toolbar(ctx))
            .child(
                row()
                    .flex_1()
                    .w_full()
                    .child(self.view_viewport(ctx))
                    .when(self.exif.open, |r| r.child(self.view_exif_drawer(ctx))),
            )
            .child(self.view_statusbar(ctx))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    let path_arg = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);

    let mut app = ZViewApp::new(path_arg.clone());

    if smoke_test {
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        if let Some(ref p) = path_arg {
            app.open_path(p, &mut ctx);
            app.wait_for_pending_work(&mut ctx);
        }
        app.exif.open = true;
        let (nodes, quads, texts, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        println!(
            "zview smoke-test OK: nodes={nodes}, quads={quads}, texts={texts}, images={imgs}, loaded={}",
            app.viewport.image_handle.is_some()
        );
        assert!(nodes > 10 && quads > 3 && texts > 3);
        return;
    }

    if let Err(e) = run("ZView — ZeroUI Rust GPU", 1280, 800, app) {
        eprintln!("Failed to launch zview: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::{Duration, Instant};

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn create_temp_png_set(label: &str, names: &[&str]) -> TempDirGuard {
        let dir = std::env::temp_dir().join(format!("zview_{label}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("app.png");
        for name in names {
            std::fs::copy(&src, dir.join(name)).expect("copy sample png");
        }
        TempDirGuard(dir)
    }

    #[test]
    fn headless_smoke_test_empty_state() {
        let app = ZViewApp::new(None);
        let ctx = UiContext::new(ZTheme::obsidian_dark());
        let (nodes, quads, texts, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        assert!(nodes > 10 && quads > 3 && texts > 3);
        assert_eq!(imgs, 0);
        assert!(app.viewport.image_handle.is_none());
    }

    #[test]
    fn headless_smoke_test_loads_app_png() {
        let asset = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("app.png");
        let mut app = ZViewApp::new(Some(asset));
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        app.on_init(&mut ctx);
        app.wait_for_pending_work(&mut ctx);

        assert!(app.viewport.image_handle.is_some());
        assert!(app.viewport.metadata.is_some());
        assert!(app.viewport.histogram.is_some());

        let (nodes, quads, texts, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        assert!(nodes > 10 && quads > 3 && texts > 3);
        assert!(imgs >= 1);
    }

    #[test]
    fn actions_update_viewport_and_drawers() {
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.update(AppEvent::Click(ACT_ZOOM_IN), &mut ctx);
        assert!((app.viewport.zoom - 1.25).abs() < 1e-5);

        app.update(AppEvent::Click(ACT_ZOOM_OUT), &mut ctx);
        assert!((app.viewport.zoom - 1.0).abs() < 1e-5);

        app.update(AppEvent::Click(ACT_ZOOM_100), &mut ctx);
        assert!((app.viewport.zoom - 2.0).abs() < 1e-5);

        app.update(
            AppEvent::MouseDrag {
                dx: 12.5,
                dy: -7.0,
            },
            &mut ctx,
        );
        assert_eq!(app.viewport.pan, (12.5, -7.0));

        app.update(
            AppEvent::MouseWheel {
                delta_y: 1.0,
                x: 0.0,
                y: 0.0,
            },
            &mut ctx,
        );
        assert!(app.viewport.zoom > 2.0);

        app.update(AppEvent::Click(ACT_ZOOM_FIT), &mut ctx);
        assert_eq!(app.viewport.zoom, 1.0);
        assert_eq!(app.viewport.pan, (0.0, 0.0));

        let was_open = app.exif.open;
        app.update(AppEvent::Click(ACT_TOGGLE_EXIF), &mut ctx);
        assert_eq!(app.exif.open, !was_open);

        let was_dark = ctx.theme.is_dark;
        app.update(AppEvent::Click(ACT_TOGGLE_THEME), &mut ctx);
        assert_eq!(ctx.theme.is_dark, !was_dark);

        let was_inspector = ctx.inspector_enabled;
        app.update(AppEvent::Click(ACT_TOGGLE_INSPECTOR), &mut ctx);
        assert_eq!(ctx.inspector_enabled, !was_inspector);
    }

    #[test]
    fn cache_hit_is_instant_without_background_decode() {
        let guard = create_temp_png_set("cache_hit", &["01.png", "02.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        app.wait_for_pending_work(&mut ctx);
        assert_eq!(app.viewport.load_source, viewport::LoadSource::Decoded);
        let miss_ms = app.viewport.last_load_ms;

        app.step_folder(1, &mut ctx);
        app.wait_for_pending_work(&mut ctx);

        app.step_folder(-1, &mut ctx);
        assert!(app.viewport.loading_path.is_none());
        assert_eq!(app.viewport.load_source, viewport::LoadSource::GpuCache);
        assert!(app.viewport.pipeline.stats().hits >= 1);
        assert!(app.viewport.image_handle.is_some());
        println!(
            "cache benchmark: miss={miss_ms:.2} ms, gpu-cache-hit={:.3} ms",
            app.viewport.last_load_ms
        );
    }

    #[test]
    fn prefetch_populates_adjacent_images_in_cache() {
        let guard = create_temp_png_set("prefetch", &["01.png", "02.png", "03.png", "04.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        app.wait_for_pending_work(&mut ctx);

        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && app.viewport.pipeline.stats().items < 3 {
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(
            app.viewport.pipeline.stats().items >= 3,
            "expected prefetch to cache >= 3 items, got {}",
            app.viewport.pipeline.stats().items
        );

        app.step_folder(1, &mut ctx);
        assert!(app.viewport.loading_path.is_none());
        assert_eq!(app.viewport.load_source, viewport::LoadSource::RamCache);
    }

    #[test]
    fn stale_generation_response_is_ignored() {
        let guard = create_temp_png_set("stale_gen", &["01.png", "02.png", "03.png", "04.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        app.wait_for_pending_work(&mut ctx);
        app.step_folder(1, &mut ctx);
        app.step_folder(1, &mut ctx);
        app.step_folder(1, &mut ctx);
        app.wait_for_pending_work(&mut ctx);

        let meta = app.viewport.metadata.as_ref().expect("metadata loaded");
        assert_eq!(meta.file_name, "04.png");
    }

    #[test]
    fn gpu_texture_cache_reuses_handle_without_reupload() {
        let guard = create_temp_png_set("gpu_reuse", &["01.png", "02.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        app.wait_for_pending_work(&mut ctx);
        let first_handle = app.viewport.image_handle.expect("first handle");

        app.step_folder(1, &mut ctx);
        app.wait_for_pending_work(&mut ctx);
        let second_handle = app.viewport.image_handle.expect("second handle");
        assert_ne!(first_handle, second_handle);

        app.step_folder(-1, &mut ctx);
        assert_eq!(app.viewport.image_handle, Some(first_handle));
        assert_eq!(app.viewport.load_source, viewport::LoadSource::GpuCache);
        assert!(app.viewport.gpu_cache.hits() >= 1);
    }

    #[test]
    fn first_frame_first_async_dir_scan_populates_folder() {
        let guard = create_temp_png_set("dir_async", &["01.png", "02.png", "03.png", "04.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        assert!(app.viewport.dir_scan_pending);

        app.wait_for_pending_work(&mut ctx);
        assert!(!app.viewport.dir_scan_pending);
        assert_eq!(app.viewport.folder_files.len(), 4);
        assert_eq!(app.viewport.folder_index, 0);
    }
}
