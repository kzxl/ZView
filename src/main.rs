mod exif_drawer;
mod gpu_cache;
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
pub const ACT_ROTATE_CW: u64 = 11;
pub const ACT_ROTATE_CCW: u64 = 12;
pub const ACT_FLIP_H: u64 = 13;
pub const ACT_FLIP_V: u64 = 14;
pub const ACT_TOGGLE_GRID: u64 = 15;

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
            ACT_ZOOM_IN => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(1.25, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            ACT_ZOOM_OUT => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(0.8, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            ACT_ZOOM_FIT => {
                self.viewport.zoom = 1.0;
                self.viewport.pan = (0.0, 0.0);
            }
            ACT_ZOOM_100 => self.zoom_actual_pixels(ctx),
            ACT_TOGGLE_EXIF => {
                self.exif.open = !self.exif.open;
                if self.exif.open {
                    self.ensure_histogram_computed();
                }
            }
            ACT_TOGGLE_THEME => {
                ctx.theme = if ctx.theme.is_dark {
                    ZTheme::clean_light()
                } else {
                    ZTheme::obsidian_dark()
                };
            }
            ACT_TOGGLE_INSPECTOR => ctx.inspector_enabled = !ctx.inspector_enabled,
            ACT_ROTATE_CW => {
                self.viewport.transform.rotate_cw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_ROTATE_CCW => {
                self.viewport.transform.rotate_ccw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_FLIP_H => {
                self.viewport.transform.toggle_flip_h();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_FLIP_V => {
                self.viewport.transform.toggle_flip_v();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_TOGGLE_GRID => {
                let current = self.effective_transform().pixel_grid;
                self.viewport.grid_override = Some(!current);
            }
            _ => {}
        }
    }
}

impl ZApplication for ZViewApp {
    fn on_init(&mut self, ctx: &mut UiContext) {
        ctx.set_track_mouse_move(true);
        self.viewport.pipeline.attach_waker(ctx.waker());
        if let Some(path) = self.initial_path.clone() {
            self.open_path(&path, ctx);
        }
    }

    fn update(&mut self, event: AppEvent, ctx: &mut UiContext) {
        match event {
            AppEvent::Click(id) => self.handle_action(id, ctx),
            AppEvent::DroppedFile(path) => self.open_path(&path, ctx),
            AppEvent::MouseWheel { delta_y, x, y } => {
                if delta_y > 0.0 {
                    self.zoom_at_cursor(1.15, x, y, ctx);
                } else if delta_y < 0.0 {
                    self.zoom_at_cursor(0.87, x, y, ctx);
                }
                self.update_pixel_probe(x, y, ctx);
            }
            AppEvent::MouseDrag { dx, dy } => {
                self.viewport.pan.0 += dx;
                self.viewport.pan.1 += dy;
            }
            AppEvent::MouseMove { x, y } => self.update_pixel_probe(x, y, ctx),
            AppEvent::KeyPress(key) => match key {
                KeyCode::ArrowRight | KeyCode::Space => self.step_folder(1, ctx),
                KeyCode::ArrowLeft | KeyCode::Backspace => self.step_folder(-1, ctx),
                KeyCode::KeyF | KeyCode::Digit0 => self.handle_action(ACT_ZOOM_FIT, ctx),
                KeyCode::Digit1 => self.handle_action(ACT_ZOOM_100, ctx),
                KeyCode::KeyI => self.handle_action(ACT_TOGGLE_EXIF, ctx),
                KeyCode::KeyT => self.handle_action(ACT_TOGGLE_THEME, ctx),
                KeyCode::KeyR => self.handle_action(ACT_ROTATE_CW, ctx),
                KeyCode::KeyL => self.handle_action(ACT_ROTATE_CCW, ctx),
                KeyCode::KeyH => self.handle_action(ACT_FLIP_H, ctx),
                KeyCode::KeyV => self.handle_action(ACT_FLIP_V, ctx),
                KeyCode::KeyG => self.handle_action(ACT_TOGGLE_GRID, ctx),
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
        app.ensure_histogram_computed();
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
    use crate::gpu_cache::LoadSource;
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

    fn write_quadrant_png(path: &Path) {
        // Write uncompressed zlib-stored 2x2 RGBA PNG: TL=red, TR=green, BL=blue, BR=white.
        let mut png = Vec::new();
        png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
        fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(tag);
            out.extend_from_slice(data);
            let mut crc: u32 = 0xffff_ffff;
            for &b in tag.iter().chain(data.iter()) {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if (crc & 1) != 0 {
                        (crc >> 1) ^ 0xedb8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            out.extend_from_slice(&(!crc).to_be_bytes());
        }
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        push_chunk(&mut png, b"IHDR", &ihdr);

        let scanlines: [u8; 18] = [
            0, 255, 0, 0, 255, 0, 255, 0, 255, // row 0: Red, Green
            0, 0, 0, 255, 255, 255, 255, 255, 255, // row 1: Blue, White
        ];
        let mut zlib = vec![0x78, 0x01, 0x01];
        let len = scanlines.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&scanlines);
        let mut s1: u32 = 1;
        let mut s2: u32 = 0;
        for &b in &scanlines {
            s1 = (s1 + b as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
        push_chunk(&mut png, b"IDAT", &zlib);
        push_chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png).expect("write quadrant png");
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
        app.update(AppEvent::Click(ACT_ZOOM_FIT), &mut ctx);
        assert_eq!(app.viewport.zoom, 1.0);

        let was_open = app.exif.open;
        app.update(AppEvent::Click(ACT_TOGGLE_EXIF), &mut ctx);
        assert_eq!(app.exif.open, !was_open);
        let was_dark = ctx.theme.is_dark;
        app.update(AppEvent::Click(ACT_TOGGLE_THEME), &mut ctx);
        assert_eq!(ctx.theme.is_dark, !was_dark);
    }

    #[test]
    fn cache_hit_is_instant_without_background_decode() {
        let guard = create_temp_png_set("cache_hit", &["01.png", "02.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        app.wait_for_pending_work(&mut ctx);
        assert_eq!(app.viewport.load_source, LoadSource::Decoded);

        app.step_folder(1, &mut ctx);
        app.wait_for_pending_work(&mut ctx);

        app.step_folder(-1, &mut ctx);
        assert!(app.viewport.loading_path.is_none());
        assert_eq!(app.viewport.load_source, LoadSource::GpuCache);
        assert!(app.viewport.pipeline.stats().hits >= 1);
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
        assert!(app.viewport.pipeline.stats().items >= 3);
        app.step_folder(1, &mut ctx);
        assert_eq!(app.viewport.load_source, LoadSource::RamCache);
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

        assert_eq!(app.viewport.metadata.as_ref().unwrap().file_name, "04.png");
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
        app.step_folder(-1, &mut ctx);
        assert_eq!(app.viewport.image_handle, Some(first_handle));
        assert_eq!(app.viewport.load_source, LoadSource::GpuCache);
    }

    #[test]
    fn first_frame_first_async_dir_scan_populates_folder() {
        let guard = create_temp_png_set("dir_async", &["01.png", "02.png", "03.png", "04.png"]);
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.open_path(&guard.0.join("01.png"), &mut ctx);
        assert!(app.viewport.dir_scan_pending);
        app.wait_for_pending_work(&mut ctx);
        assert_eq!(app.viewport.folder_files.len(), 4);
        assert_eq!(app.viewport.folder_index, 0);
    }

    #[test]
    fn gpu_transform_rotate_flip_and_flags() {
        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());

        app.update(AppEvent::Click(ACT_ROTATE_CW), &mut ctx);
        assert_eq!(app.viewport.transform.quarter_turns, 1);
        assert_eq!(app.viewport.transform.effective_size((800, 600)), (600, 800));

        app.update(AppEvent::Click(ACT_ROTATE_CCW), &mut ctx);
        assert_eq!(app.viewport.transform.quarter_turns, 0);

        app.update(AppEvent::Click(ACT_FLIP_H), &mut ctx);
        app.update(AppEvent::Click(ACT_FLIP_V), &mut ctx);
        app.viewport.zoom = 8.0;
        let eff = app.effective_transform();
        assert!(eff.nearest && eff.pixel_grid);
        let flags = eff.to_shader_flags();
        assert_eq!(flags & 8, 8);
        assert_eq!(flags & 16, 16);
        assert_eq!(flags & 32, 32);
        assert_eq!(flags & 64, 64);
    }

    #[test]
    fn zoom_to_cursor_preserves_cursor_anchor() {
        let mut app = ZViewApp::new(None);
        let ctx = UiContext::new(ZTheme::obsidian_dark());
        let mx = 620.0;
        let my = 510.0;
        let rect = app.viewport_rect(&ctx);
        let vx = rect.x + rect.w * 0.5;
        let vy = rect.y + rect.h * 0.5;

        let offset_before_x = (mx - (vx + app.viewport.pan.0)) / app.viewport.zoom;
        let offset_before_y = (my - (vy + app.viewport.pan.1)) / app.viewport.zoom;

        app.zoom_at_cursor(1.5, mx, my, &ctx);

        let offset_after_x = (mx - (vx + app.viewport.pan.0)) / app.viewport.zoom;
        let offset_after_y = (my - (vy + app.viewport.pan.1)) / app.viewport.zoom;
        assert!((offset_before_x - offset_after_x).abs() < 1e-3);
        assert!((offset_before_y - offset_after_y).abs() < 1e-3);
    }

    #[test]
    fn pixel_probe_samples_exact_rgb_through_rotation() {
        let guard = create_temp_png_set("probe", &[]);
        let path = guard.0.join("quad.png");
        write_quadrant_png(&path);

        let mut app = ZViewApp::new(None);
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        app.exif.open = false;
        app.open_path(&path, &mut ctx);
        app.wait_for_pending_work(&mut ctx);

        let vp = app.viewport_rect(&ctx);
        let rect = zero_ui::compute_image_rect(
            vp,
            (2, 2),
            zero_ui::ImageFit::Contain,
            app.viewport.zoom,
            app.viewport.pan,
        );
        // Sample top-left quadrant -> Red (255, 0, 0).
        let tl_x = rect.x + rect.w * 0.25;
        let tl_y = rect.y + rect.h * 0.25;
        app.update_pixel_probe(tl_x, tl_y, &ctx);
        let p = app.viewport.pixel_probe.expect("probe tl");
        assert_eq!((p.x, p.y, p.r, p.g, p.b), (0, 0, 255, 0, 0));

        // Rotate 90 CW: top-left now shows original bottom-left -> Blue (0, 0, 255).
        app.update(AppEvent::Click(ACT_ROTATE_CW), &mut ctx);
        app.update_pixel_probe(tl_x, tl_y, &ctx);
        let p_rot = app.viewport.pixel_probe.expect("probe tl rotated");
        assert_eq!((p_rot.r, p_rot.g, p_rot.b), (0, 0, 255));

        // Flip H after 90 CW: top-left flips with top-right (original TL Red).
        app.update(AppEvent::Click(ACT_FLIP_H), &mut ctx);
        app.update_pixel_probe(tl_x, tl_y, &ctx);
        let p_flip = app.viewport.pixel_probe.expect("probe tl flipped");
        assert_eq!((p_flip.r, p_flip.g, p_flip.b), (255, 0, 0));
    }

    #[test]
    fn lazy_histogram_computes_on_drawer_open() {
        let asset = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("app.png");
        let mut app = ZViewApp::new(Some(asset));
        app.exif.open = false;
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        app.on_init(&mut ctx);
        app.wait_for_pending_work(&mut ctx);

        assert!(app.viewport.histogram.is_none());
        app.update(AppEvent::Click(ACT_TOGGLE_EXIF), &mut ctx);
        assert!(app.exif.open);
        assert!(app.viewport.histogram.is_some());
    }
}
