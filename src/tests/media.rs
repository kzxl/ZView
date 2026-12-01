use crate::app::command::AppCommand;
use crate::app::ZViewApp;
use crate::engine::image_pipeline::normalize_path_key;
use crate::platform::shell_menu;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zero_ui::{run_headless_smoke_test, AppEvent, UiContext, ZApplication, ZTheme};

fn create_temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("zview_media_{label}_{nanos}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn make_3frame_gif_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&[1, 0, 1, 0, 0x91, 0, 0]);
    out.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0]);
    out.extend_from_slice(&[0x21, 0xFF, 11]);
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[3, 1, 0, 0, 0]);
    for idx in 0..3u8 {
        out.extend_from_slice(&[0x21, 0xF9, 4, 0x04, 5, 0, 0, 0]);
        out.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
        out.extend_from_slice(&[2, 2, 0x44 + idx * 8, 0x01, 0]);
    }
    out.push(0x3B);
    out
}

#[test]
fn clipboard_paste_buffer_renders_and_replaces_ephemeral_handle() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    let bgra = vec![20, 40, 200, 255, 20, 40, 200, 255, 20, 40, 200, 255, 20, 40, 200, 255];
    app.load_clipboard_buffer(2, 2, bgra, &mut ctx);

    let first_handle = app.viewport.image_handle().expect("first handle");
    assert!(app.viewport.ready().unwrap().ephemeral);
    assert_eq!(app.viewport.image_size(), (2, 2));
    assert!(app.viewport.current_path().is_none());
    assert!(app.active_notice().is_some());

    let (nodes, _, _, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 20 && imgs >= 1);

    app.load_clipboard_buffer(1, 1, vec![1, 2, 3, 255], &mut ctx);
    let second_handle = app.viewport.image_handle().expect("second handle");
    assert_ne!(first_handle, second_handle);
    assert_eq!(app.viewport.image_size(), (1, 1));
    assert_eq!(
        app.viewport.metadata().unwrap().decode_engine_info,
        "Win32 CF_DIB"
    );
}

#[test]
fn remove_path_from_folder_advances_and_evicts_caches() {
    let dir = create_temp_dir("remove_advance");
    let png = include_bytes!("../../assets/app.png");
    let p1 = dir.join("01.png");
    let p2 = dir.join("02.png");
    std::fs::write(&p1, png).unwrap();
    std::fs::write(&p2, png).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&p1, &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    assert_eq!(app.viewport.folder_files.len(), 2);

    let norm1 = normalize_path_key(&p1);
    app.remove_path_from_folder(&norm1, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    assert_eq!(app.viewport.folder_files.len(), 1);
    assert!(app.viewport.gpu_cache.peek(&norm1).is_none());
    assert!(app.viewport.pipeline.try_get_cached(&norm1).is_none());
    assert_eq!(app.viewport.metadata().unwrap().file_name, "02.png");

    let norm2 = normalize_path_key(&p2);
    app.remove_path_from_folder(&norm2, &mut ctx);
    assert!(app.viewport.folder_files.is_empty());
    assert!(app.viewport.image_handle().is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shell_menu_recycle_bin_encodes_double_null_utf16() {
    let wide = shell_menu::encode_double_null_utf16(Path::new(r"\\?\C:\Temp\a.png"));
    assert!(wide.ends_with(&[0, 0]));
    let text = String::from_utf16_lossy(&wide[..wide.len() - 2]);
    assert_eq!(text, r"C:\Temp\a.png");
}

#[test]
fn file_watcher_detects_modification_and_preserves_zoom_pan() {
    let dir = create_temp_dir("watcher_reload");
    let p = dir.join("live.png");
    std::fs::write(&p, include_bytes!("../../assets/app.png")).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.on_init(&mut ctx);
    app.open_path(&p, &mut ctx);
    app.wait_for_pending_work(&mut ctx);

    app.viewport.zoom = 2.5;
    app.viewport.pan = (42.0, -18.0);
    app.viewport.transform.rotate_cw();

    let mut modified_bytes = include_bytes!("../../assets/app.png").to_vec();
    modified_bytes.extend_from_slice(&[0u8; 32]);
    std::fs::write(&p, modified_bytes).unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        app.poll_async_results(&mut ctx);
        if app.viewport.pending_load.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(
        app.viewport.pending_load.is_some(),
        "watcher did not trigger reload"
    );
    app.wait_for_pending_work(&mut ctx);

    assert!((app.viewport.zoom - 2.5).abs() < 0.01);
    assert!((app.viewport.pan.0 - 42.0).abs() < 0.01);
    assert_eq!(app.viewport.transform.quarter_turns, 1);

    app.update(
        AppEvent::Click(AppCommand::ToggleAutoReload.to_id()),
        &mut ctx,
    );
    assert!(!app.viewport.auto_reload);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn animated_gif_loads_plays_pauses_and_steps_frames() {
    let dir = create_temp_dir("anim_gif");
    let gif_path = dir.join("tri.gif");
    std::fs::write(&gif_path, make_3frame_gif_bytes()).unwrap();

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    app.open_path(&gif_path, &mut ctx);
    app.wait_for_pending_work(&mut ctx);
    assert!(app
        .viewport
        .animation
        .wait_for_load(Duration::from_secs(3), &mut ctx));

    assert_eq!(app.viewport.animation.frame_info(), Some((1, 3, true)));

    app.update(
        AppEvent::Click(AppCommand::AnimNextFrame.to_id()),
        &mut ctx,
    );
    assert_eq!(app.viewport.animation.frame_info(), Some((2, 3, false)));

    app.update(
        AppEvent::Click(AppCommand::AnimPrevFrame.to_id()),
        &mut ctx,
    );
    assert_eq!(app.viewport.animation.frame_info(), Some((1, 3, false)));

    app.update(
        AppEvent::Click(AppCommand::AnimPlayPause.to_id()),
        &mut ctx,
    );
    assert_eq!(app.viewport.animation.frame_info(), Some((1, 3, true)));

    let (nodes, _, _, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 20 && imgs >= 1);

    let _ = std::fs::remove_dir_all(&dir);
}
