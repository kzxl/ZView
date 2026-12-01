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
                crc = if (crc & 1) != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
    }
    let ihdr = [0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0];
    push_chunk(&mut png, b"IHDR", &ihdr);
    let scanlines: [u8; 18] = [
        0, 255, 0, 0, 255, 0, 255, 0, 255,
        0, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let mut zlib = vec![0x78, 0x01, 0x01];
    let len = scanlines.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&scanlines);
    let (mut s1, mut s2) = (1u32, 0u32);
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
    let tl_x = rect.x + rect.w * 0.25;
    let tl_y = rect.y + rect.h * 0.25;
    app.update_pixel_probe(tl_x, tl_y, &ctx);
    let p = app.viewport.pixel_probe.expect("probe tl");
    assert_eq!((p.x, p.y, p.r, p.g, p.b), (0, 0, 255, 0, 0));

    app.update(AppEvent::Click(ACT_ROTATE_CW), &mut ctx);
    app.update_pixel_probe(tl_x, tl_y, &ctx);
    let p_rot = app.viewport.pixel_probe.expect("probe tl rotated");
    assert_eq!((p_rot.r, p_rot.g, p_rot.b), (0, 0, 255));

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

#[test]
fn filmstrip_virtualization_caps_dom_nodes_for_5k_files() {
    let mut app = ZViewApp::new(None);
    let ctx = UiContext::new(ZTheme::obsidian_dark());
    app.viewport.folder_files = (0..5_000)
        .map(|i| PathBuf::from(format!("img_{i:04}.png")))
        .collect();
    app.filmstrip.open = true;
    app.rebuild_filmstrip_filter(&ctx);

    assert_eq!(app.filmstrip.filtered_indices.len(), 5_000);
    let (nodes, _, _, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes < 200, "expected virtualized DOM < 200 nodes, got {nodes}");
}

#[test]
fn filmstrip_filter_narrows_and_clears_results() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.viewport.folder_files = vec![
        PathBuf::from("sunset_01.jpg"),
        PathBuf::from("portrait_02.png"),
        PathBuf::from("sunset_02.webp"),
        PathBuf::from("macro_03.png"),
    ];
    app.filmstrip.open = true;
    app.rebuild_filmstrip_filter(&ctx);
    assert_eq!(app.filmstrip.filtered_indices.len(), 4);

    app.filmstrip.filter_input.set_focused(true);
    app.update(AppEvent::TextInput("sunset".to_string()), &mut ctx);
    assert_eq!(app.filmstrip.filtered_indices, vec![0, 2]);

    // Typing 'r' into focused filter must NOT trigger rotate hotkey.
    app.update(AppEvent::TextInput("r".to_string()), &mut ctx);
    assert_eq!(app.viewport.transform.quarter_turns, 0);

    app.update(AppEvent::Click(ACT_FILTER_CLEAR), &mut ctx);
    assert_eq!(app.filmstrip.filtered_indices.len(), 4);
}

#[test]
fn filmstrip_parallel_thumbnail_engine_decodes_visible_tiles() {
    let guard = create_temp_png_set("thumb_pool", &["01.png", "02.png", "03.png"]);
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.filmstrip.open = true;
    app.open_path(&guard.0.join("01.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.filmstrip
        .thumbs
        .wait_for_idle(Duration::from_secs(5), &mut ctx);
    assert_eq!(app.filmstrip.thumbs.cached_count(), 3);
    for name in ["01.png", "02.png", "03.png"] {
        assert!(app.filmstrip.thumbs.peek_handle(&guard.0.join(name)).is_some());
    }
}

#[test]
fn filmstrip_tile_click_opens_selected_image() {
    let guard = create_temp_png_set("tile_click", &["01.png", "02.png", "03.png"]);
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.filmstrip.open = true;
    app.open_path(&guard.0.join("01.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::Click(ACT_FILMSTRIP_BASE + 2), &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    assert_eq!(app.viewport.folder_index, 2);
    assert_eq!(app.viewport.metadata.as_ref().unwrap().file_name, "03.png");
}

#[test]
fn filmstrip_thumb_fit_modes_cycle_and_render() {
    let guard = create_temp_png_set("thumb_modes", &["01.png", "02.png"]);
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.filmstrip.open = true;
    app.open_path(&guard.0.join("01.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    app.filmstrip.thumbs.wait_for_idle(Duration::from_secs(5), &mut ctx);

    assert_eq!(app.filmstrip.thumb_fit, filmstrip::ThumbFitMode::Fill);
    app.update(AppEvent::Click(ACT_CYCLE_THUMB_FIT), &mut ctx);
    assert_eq!(app.filmstrip.thumb_fit, filmstrip::ThumbFitMode::Fit);
    app.update(AppEvent::Click(ACT_CYCLE_THUMB_FIT), &mut ctx);
    assert_eq!(app.filmstrip.thumb_fit, filmstrip::ThumbFitMode::Strip);
    let (nodes, _, _, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 20 && imgs >= 3);

    let tight = zero_ui::compute_image_rect(
        zero_ui::Rect::new(0.0, 0.0, 72.0, 44.0),
        (100, 100),
        zero_ui::ImageFit::ContainTight,
        1.0,
        (0.0, 0.0),
    );
    assert!((tight.h - 44.0).abs() < 0.01);
}

#[test]
fn context_menu_opens_clamps_and_closes_on_action() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    let ev = AppEvent::RightClick { action: None, x: 1275.0, y: 795.0 };
    app.update(ev, &mut ctx);
    assert!(app.context_menu.open);
    assert!(app.context_menu.x <= 1280.0 - 228.0);
    assert!(app.context_menu.y <= 800.0 - 410.0);

    let (nodes, _, _, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 30);
    app.update(AppEvent::Click(ACT_CLOSE_CONTEXT_MENU), &mut ctx);
    assert!(!app.context_menu.open);
}
#[test]
fn config_roundtrip_preserves_all_preferences() {
    let cfg = AppConfig {
        dark_theme: false,
        exif_open: false,
        filmstrip_open: true,
        thumb_fit: filmstrip::ThumbFitMode::Strip,
        checkerboard: false,
        sort_by: SortBy::DateModified,
        sort_dir: SortDirection::Descending,
        language: i18n::Language::Vi,
        auto_reload: false,
        slideshow_secs: 5,
    };
    assert_eq!(AppConfig::from_text(&cfg.to_text()), cfg);
}
#[test]
fn shell_menu_builds_valid_hkcu_registry_entries() {
    let entries = shell_menu::build_registration_entries(Path::new(r"C:\Apps\zview.exe"));
    assert_eq!(entries.len(), 9);
    assert!(entries.iter().all(|(k, _, _)| k.starts_with(r"HKCU\Software\Classes\")));
    assert!(entries.iter().any(|(k, _, v)| k.ends_with(r"\command") && v.contains("\"%1\"")));
}
#[test]
fn checkerboard_and_fullscreen_toggle_state() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert!(app.viewport.checkerboard);
    assert_ne!(app.effective_transform().to_shader_flags() & 128, 0);
    app.update(AppEvent::Click(ACT_TOGGLE_CHECKERBOARD), &mut ctx);
    assert!(!app.viewport.checkerboard);
    assert_eq!(app.effective_transform().to_shader_flags() & 128, 0);
    app.update(AppEvent::Click(ACT_TOGGLE_FULLSCREEN), &mut ctx);
    assert!(ctx.fullscreen);
    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!ctx.fullscreen);
}
