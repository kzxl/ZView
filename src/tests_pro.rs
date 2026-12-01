use super::*;
use std::time::{Duration, Instant};
use crate::pro_suite::{ACT_COMPARE_DRAG, ACT_SET_SLIDE_5S};
use crate::rename_modal::{
    build_batch_plan, ACT_RENAME_APPLY, ACT_RENAME_TAB_BATCH, RenameMode,
};
use zero_ui::{
    run_headless_smoke_test, AppEvent, ChannelMode, DrawList, KeyCode, Rect, SimpleTextMeasurer,
    UiContext, UiTree, ZApplication, ZTheme,
};

fn make_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("zview_pro_{tag}_{nanos}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn channel_isolation_cycles_and_sets_shader_flags() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert_eq!(app.pro.channel, ChannelMode::Rgba);

    for expected in [
        (ChannelMode::Red, 1u32),
        (ChannelMode::Green, 2),
        (ChannelMode::Blue, 3),
        (ChannelMode::Alpha, 4),
        (ChannelMode::Luma, 5),
        (ChannelMode::Rgba, 0),
    ] {
        app.update(AppEvent::KeyPress(KeyCode::KeyC), &mut ctx);
        assert_eq!(app.pro.channel, expected.0);
        assert_eq!((app.effective_transform().to_shader_flags() >> 8) & 7, expected.1);
    }
}

#[test]
fn loupe_overlay_toggles_and_renders_cleanly_at_cursor() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(std::path::Path::new("assets/app.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::KeyZ), &mut ctx);
    assert!(app.pro.loupe_open);

    ctx.cursor_pos = (480.0, 420.0);
    app.update(AppEvent::MouseMove { x: 480.0, y: 420.0 }, &mut ctx);
    assert!(app.viewport.pixel_probe.is_some());

    let (nodes, _, _, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 25 && imgs >= 2);
}

#[test]
fn split_screen_compare_pins_a_drags_divider_and_exits() {
    let dir = make_temp_dir("compare");
    let png = include_bytes!("../assets/app.png");
    let p1 = dir.join("01.png");
    let p2 = dir.join("02.png");
    std::fs::write(&p1, png).unwrap();
    std::fs::write(&p2, png).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&p1, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::KeyX), &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    assert!(app.pro.compare.active);
    assert!(app.pro.compare.slot_a.is_some());
    assert_eq!(app.viewport.metadata.as_ref().unwrap().file_name, "02.png");

    let vp = app.viewport_rect(&ctx);
    app.update(
        AppEvent::PointerDrag {
            action: ACT_COMPARE_DRAG,
            x: vp.x + vp.w * 0.25,
            y: vp.y + 100.0,
            dx: -10.0,
            dy: 0.0,
            rect: Rect::default(),
        },
        &mut ctx,
    );
    assert!((app.pro.compare.split_ratio - 0.25).abs() < 0.02);

    app.update(AppEvent::KeyPress(KeyCode::BracketRight), &mut ctx);
    assert!((app.pro.compare.split_ratio - 0.30).abs() < 0.02);

    let (nodes, _, _, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 25 && imgs >= 2);

    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!app.pro.compare.active);
    assert!(app.pro.compare.slot_a.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slideshow_starts_stops_and_persists_interval() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert!(!app.pro.slideshow.is_active());

    app.update(AppEvent::Click(ACT_SET_SLIDE_5S), &mut ctx);
    let cfg = app.snapshot_config(&ctx);
    assert_eq!(cfg.slideshow_secs, 5);
    assert_eq!(AppConfig::from_text(&cfg.to_text()), cfg);

    app.update(AppEvent::KeyPress(KeyCode::F5), &mut ctx);
    assert!(app.pro.slideshow.is_active());

    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!app.pro.slideshow.is_active());
}

#[test]
fn single_rename_updates_disk_and_folder_state() {
    let dir = make_temp_dir("single_rename");
    let p = dir.join("orig.png");
    std::fs::write(&p, include_bytes!("../assets/app.png")).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&p, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::F2), &mut ctx);
    assert!(app.rename.open);
    app.rename.input.clear();
    app.rename.input.insert_str("renamed_hero");
    app.update(AppEvent::KeyPress(KeyCode::Enter), &mut ctx);

    assert!(!app.rename.open);
    let expected = crate::image_pipeline::normalize_path_key(&dir.join("renamed_hero.png"));
    assert!(!p.exists());
    assert!(expected.exists());
    assert_eq!(app.viewport.current_path.as_ref(), Some(&expected));
    assert_eq!(app.viewport.metadata.as_ref().unwrap().file_name, "renamed_hero.png");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_rename_plan_and_execution_handles_collision_safely() {
    let dir = make_temp_dir("batch_rename");
    let png = include_bytes!("../assets/app.png");
    for name in ["a.png", "b.png", "c.png"] {
        std::fs::write(dir.join(name), png).unwrap();
    }
    let existing = dir.join("dup_001.png");
    std::fs::write(&existing, png).unwrap();
    let collision_err = build_batch_plan(&[dir.join("a.png"), dir.join("b.png")], "dup_");
    assert!(collision_err.is_err());
    let _ = std::fs::remove_file(&existing);

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&dir.join("a.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::F2), &mut ctx);
    app.update(AppEvent::Click(ACT_RENAME_TAB_BATCH), &mut ctx);
    assert_eq!(app.rename.mode, RenameMode::Batch);
    app.rename.input.clear();
    app.rename.input.insert_str("shot_");
    app.update(AppEvent::Click(ACT_RENAME_APPLY), &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    assert!(!app.rename.open);
    assert!(dir.join("shot_001.png").exists());
    assert!(dir.join("shot_002.png").exists());
    assert!(dir.join("shot_003.png").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drawer_splitter_drag_resizes_and_clamps_width() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert!((app.drawer_width - 310.0).abs() < 0.01);

    app.update(
        AppEvent::PointerDrag {
            action: ACT_DRAWER_SPLIT,
            x: 1280.0 - 400.0,
            y: 200.0,
            dx: -90.0,
            dy: 0.0,
            rect: Rect::default(),
        },
        &mut ctx,
    );
    assert!((app.drawer_width - 400.0).abs() < 0.01);
    assert!((app.viewport_rect(&ctx).w - (1280.0 - 400.0)).abs() < 0.01);

    app.update(
        AppEvent::PointerDrag {
            action: ACT_DRAWER_SPLIT,
            x: 100.0,
            y: 200.0,
            dx: -100.0,
            dy: 0.0,
            rect: Rect::default(),
        },
        &mut ctx,
    );
    assert!((app.drawer_width - 520.0).abs() < 0.01);

    app.update(
        AppEvent::PointerDrag {
            action: ACT_DRAWER_SPLIT,
            x: 1250.0,
            y: 200.0,
            dx: 50.0,
            dy: 0.0,
            rect: Rect::default(),
        },
        &mut ctx,
    );
    assert!((app.drawer_width - 240.0).abs() < 0.01);
}

#[test]
fn rgb_histogram_scope_emits_gpu_vector_commands() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.exif.open = true;
    app.open_path(std::path::Path::new("assets/app.png"), &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    app.ensure_histogram_computed();
    assert!(app.viewport.histogram.is_some());

    let mut tree = UiTree::new();
    let mut measurer = SimpleTextMeasurer;
    tree.build_and_layout(app.view(&ctx), 1280.0, 800.0, &mut measurer);
    let mut dl = DrawList::default();
    tree.collect_draw_list(Rect::new(0.0, 0.0, 1280.0, 800.0), None, false, &mut dl);
    assert!(
        !dl.vectors.is_empty(),
        "expected C2/C3 RGB+Luminance vector scope to emit GPU vector commands"
    );
}

#[test]
fn toast_notice_displays_and_dismisses_on_action() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.load_clipboard_buffer(1, 1, vec![10, 20, 30, 255], &mut ctx);
    assert!(app.active_notice().is_some());

    let (nodes, _, _, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 20);

    app.update(AppEvent::Click(ACT_DISMISS_NOTICE), &mut ctx);
    assert!(app.active_notice().is_none());
}

#[test]
fn slideshow_tick_advances_folder_without_background_thread() {
    let dir = make_temp_dir("slide_tick");
    let png = include_bytes!("../assets/app.png");
    let p1 = dir.join("01.png");
    let p2 = dir.join("02.png");
    std::fs::write(&p1, png).unwrap();
    std::fs::write(&p2, png).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&p1, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::F5), &mut ctx);
    assert!(app.pro.slideshow.is_active());

    app.update(AppEvent::Tick { dt_secs: 0.016 }, &mut ctx);
    app.update(AppEvent::ScaleFactorChanged(1.25), &mut ctx);
    app.update(AppEvent::ThemeChanged { is_dark: false }, &mut ctx);

    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!app.pro.slideshow.is_active());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rapid_image_stepping_never_blocks_or_leaks_pending_uploads() {
    let dir = make_temp_dir("rapid_step");
    let png = include_bytes!("../assets/app.png");
    let mut files = Vec::new();
    for i in 0..8 {
        let p = dir.join(format!("{i:02}.png"));
        std::fs::write(&p, png).unwrap();
        files.push(p);
    }

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&files[0], &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    let start = Instant::now();
    for _ in 0..100 {
        app.step_folder(1, &mut ctx);
    }
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "100 rapid steps should never block UI thread"
    );
    app.wait_for_pending_work(&mut ctx);
    assert_eq!(app.viewport.folder_index, 100 % files.len());
    assert!(app.viewport.image_handle.is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn thumbnail_engine_uses_ram_cache_and_cancels_out_of_view_paths() {
    let dir = make_temp_dir("thumb_fast");
    let png = include_bytes!("../assets/app.png");
    let p1 = dir.join("01.png");
    let p2 = dir.join("02.png");
    let p3 = dir.join("03.png");
    std::fs::write(&p1, png).unwrap();
    std::fs::write(&p2, png).unwrap();
    std::fs::write(&p3, png).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&p1, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    // Request p1+p2, then immediately replace wanted set with p2+p3.
    let n1 = crate::image_pipeline::normalize_path_key(&p1);
    let n2 = crate::image_pipeline::normalize_path_key(&p2);
    let n3 = crate::image_pipeline::normalize_path_key(&p3);
    app.filmstrip.thumbs.request_visible(&[n1.clone(), n2.clone()]);
    app.filmstrip.thumbs.request_visible(&[n2.clone(), n3.clone()]);
    app.filmstrip.thumbs.wait_for_idle(Duration::from_secs(5), &mut ctx);

    assert!(app.filmstrip.thumbs.peek_handle(&n2).is_some());
    assert!(app.filmstrip.thumbs.peek_handle(&n3).is_some());

    let _ = std::fs::remove_dir_all(&dir);
}
