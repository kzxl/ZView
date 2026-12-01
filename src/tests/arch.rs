use crate::app::command::AppCommand;
use crate::app::state::{ActiveOverlay, RenameMode, RightDrawer, ThumbFitMode};
use crate::app::ZViewApp;
use crate::platform::config::AppConfig;
use crate::platform::i18n::Language;
use crate::platform::shell_menu;
use crate::ui::widgets::{CompareDividerGrip, LoupeReticle, RgbHistogramScope};
use std::collections::HashSet;
use std::path::Path;
use zero_image::{HistogramData, SortBy, SortDirection};
use zero_ui::{
    box_el, run_headless_smoke_test, AppEvent, DrawList, KeyCode, Rect, SimpleTextMeasurer,
    UiContext, UiTree, ZApplication, ZTheme,
};

#[test]
fn context_menu_opens_clamps_and_closes_on_action() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    let ev = AppEvent::RightClick {
        action: None,
        x: 1275.0,
        y: 795.0,
    };
    app.update(ev, &mut ctx);
    match &app.overlay {
        ActiveOverlay::ContextMenu(m) => {
            assert!(m.x <= 1280.0 - 228.0);
            assert!(m.y <= 800.0 - 410.0);
        }
        _ => panic!("expected ContextMenu overlay"),
    }

    let (nodes, _, _, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
    assert!(nodes > 30);
    app.update(
        AppEvent::Click(AppCommand::CloseOverlay.to_id()),
        &mut ctx,
    );
    assert!(app.overlay.is_none());
}

#[test]
fn config_roundtrip_preserves_all_preferences() {
    let cfg = AppConfig {
        dark_theme: false,
        exif_open: false,
        filmstrip_open: true,
        thumb_fit: ThumbFitMode::Strip,
        checkerboard: false,
        sort_by: SortBy::DateModified,
        sort_dir: SortDirection::Descending,
        language: Language::Vi,
        auto_reload: false,
        slideshow_secs: 5,
    };
    assert_eq!(AppConfig::from_text(&cfg.to_text()), cfg);
}

#[test]
fn shell_menu_builds_valid_hkcu_registry_entries() {
    let entries = shell_menu::build_registration_entries(Path::new(r"C:\Apps\zview.exe"));
    assert_eq!(entries.len(), 9);
    assert!(entries
        .iter()
        .all(|(k, _, _)| k.starts_with(r"HKCU\Software\Classes\")));
    assert!(entries
        .iter()
        .any(|(k, _, v)| k.ends_with(r"\command") && v.contains("\"%1\"")));
}

#[test]
fn checkerboard_and_fullscreen_toggle_state() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert!(app.viewport.checkerboard);
    assert_ne!(app.effective_transform().to_shader_flags() & 128, 0);
    app.update(
        AppEvent::Click(AppCommand::ToggleCheckerboard.to_id()),
        &mut ctx,
    );
    assert!(!app.viewport.checkerboard);
    assert_eq!(app.effective_transform().to_shader_flags() & 128, 0);
    app.update(
        AppEvent::Click(AppCommand::ToggleFullscreen.to_id()),
        &mut ctx,
    );
    assert!(ctx.fullscreen);
    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!ctx.fullscreen);
}

#[test]
fn app_command_action_id_roundtrip_is_bijective() {
    let all = [
        AppCommand::OpenFile,
        AppCommand::PrevImage,
        AppCommand::NextImage,
        AppCommand::ZoomIn,
        AppCommand::ZoomOut,
        AppCommand::ZoomFit,
        AppCommand::ZoomActual,
        AppCommand::ToggleExif,
        AppCommand::ToggleTheme,
        AppCommand::ToggleInspector,
        AppCommand::RotateCw,
        AppCommand::RotateCcw,
        AppCommand::FlipH,
        AppCommand::FlipV,
        AppCommand::ToggleGrid,
        AppCommand::FocusFilter,
        AppCommand::ToggleFilmstrip,
        AppCommand::FilmstripPagePrev,
        AppCommand::FilmstripPageNext,
        AppCommand::ClearFilter,
        AppCommand::CloseOverlay,
        AppCommand::CycleThumbFit,
        AppCommand::CycleSort,
        AppCommand::ToggleSortDir,
        AppCommand::ToggleCheckerboard,
        AppCommand::ToggleFullscreen,
        AppCommand::CopyPath,
        AppCommand::RevealExplorer,
        AppCommand::ToggleShellMenu,
        AppCommand::ToggleSettings,
        AppCommand::ToggleLangSelect,
        AppCommand::SetLanguage(Language::En),
        AppCommand::SetLanguage(Language::Vi),
        AppCommand::SetLanguage(Language::Ja),
        AppCommand::SetThemeDark(true),
        AppCommand::SetThemeDark(false),
        AppCommand::SetThumbFit(ThumbFitMode::Fill),
        AppCommand::SetThumbFit(ThumbFitMode::Fit),
        AppCommand::SetThumbFit(ThumbFitMode::Strip),
        AppCommand::CopyImage,
        AppCommand::PasteImage,
        AppCommand::DeleteFile,
        AppCommand::AnimPlayPause,
        AppCommand::AnimNextFrame,
        AppCommand::AnimPrevFrame,
        AppCommand::ToggleAutoReload,
        AppCommand::CycleChannel,
        AppCommand::ToggleLoupe,
        AppCommand::ToggleCompare,
        AppCommand::CompareDrag,
        AppCommand::CompareStepLeft,
        AppCommand::CompareStepRight,
        AppCommand::ToggleSlideshow,
        AppCommand::SetSlideshowSecs(2),
        AppCommand::SetSlideshowSecs(3),
        AppCommand::SetSlideshowSecs(5),
        AppCommand::SetSlideshowSecs(10),
        AppCommand::OpenRename,
        AppCommand::CloseRename,
        AppCommand::FocusRenameInput,
        AppCommand::RenameApply,
        AppCommand::SetRenameMode(RenameMode::Single),
        AppCommand::SetRenameMode(RenameMode::Batch),
        AppCommand::DrawerSplit,
        AppCommand::DismissNotice,
        AppCommand::OpenFilmstripSlot(0),
        AppCommand::OpenFilmstripSlot(42),
    ];

    let mut seen_ids = HashSet::new();
    for cmd in all {
        let id = cmd.to_id();
        assert!(seen_ids.insert(id), "duplicate ActionId {id} for {cmd:?}");
        assert_eq!(AppCommand::from_id(id), Some(cmd));
    }
    assert_eq!(AppCommand::from_id(9_999_999), None);
}

#[test]
fn algebraic_drawers_and_overlays_enforce_mutual_exclusion() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert_eq!(app.right_drawer, RightDrawer::Exif);

    app.dispatch(AppCommand::ToggleSettings, &mut ctx);
    assert_eq!(app.right_drawer, RightDrawer::Settings);

    app.open_context_menu(100.0, 100.0, &ctx);
    assert!(app.overlay.is_context_menu());
    app.dispatch(AppCommand::ToggleExif, &mut ctx);
    assert_eq!(app.right_drawer, RightDrawer::Exif);
    assert!(app.overlay.is_none());
}

#[test]
fn zwidget_components_render_gpu_vectors() {
    let t = ZTheme::obsidian_dark();
    let mut hist = HistogramData::default();
    hist.luminance_bins[64] = 500;
    hist.red_bins[128] = 400;

    let root = box_el()
        .w(320.0)
        .h(240.0)
        .child_widget(RgbHistogramScope { hist: &hist }, &t)
        .child_widget(CompareDividerGrip, &t)
        .child_widget(LoupeReticle { size: 120.0 }, &t);

    let mut tree = UiTree::new();
    let mut measurer = SimpleTextMeasurer;
    tree.build_and_layout(root, 320.0, 240.0, &mut measurer);
    let mut dl = DrawList::default();
    tree.collect_draw_list(Rect::new(0.0, 0.0, 320.0, 240.0), None, false, &mut dl);
    assert!(dl.vectors.len() >= 10);
}

#[test]
fn zext_codec_host_discovers_lazily_and_handles_missing_plugin() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let missing = std::env::temp_dir().join(format!("zview_zext_empty_{nanos}"));
    let host = crate::engine::zext_host::ZextCodecHost::from_dir(&missing);
    assert_eq!(host.loaded_count(), 0);
    assert!(!host.supports_extension(".svg"));
    let err = host
        .decode_file_fallback(Path::new("vector.svg"), false)
        .expect_err("missing codec must fail cleanly");
    assert!(err.contains("Unsupported format"));
    assert!(host.list_extensions().is_empty());

    let ext_root = std::env::temp_dir().join(format!("zview_zext_list_{nanos}"));
    let pkg_dir = ext_root.join("zext.codec.wic");
    std::fs::create_dir_all(&pkg_dir).expect("mkdir");
    std::fs::write(
        pkg_dir.join("manifest.json"),
        r#"{
            "id": "zext.codec.wic",
            "name": "Windows WIC Codec (HEIC/AVIF)",
            "version": "0.1.0",
            "abi": "1.0",
            "runtime": "native",
            "kind": "image_codec",
            "extensions": [".heic", ".avif"],
            "targets": { "windows-x86_64": "bin/win-x64/zext_codec_wic.dll" }
        }"#,
    )
    .expect("write manifest");

    let discovered = crate::engine::zext_host::ZextCodecHost::from_dir(&ext_root);
    let list = discovered.list_extensions();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "zext.codec.wic");
    assert_eq!(list[0].ext_count, 2);
    assert!(!list[0].loaded);
    let _ = std::fs::remove_dir_all(&ext_root);
}

#[test]
fn loading_overlay_delays_until_threshold_to_avoid_flicker() {
    let mut app = ZViewApp::new(None);
    app.viewport.pending_load = Some(Path::new("heavy.raw").to_path_buf());
    app.viewport.pending_load_started = Some(std::time::Instant::now());
    assert!(app.viewport.loading_overlay_info().is_none());

    app.viewport.pending_load_started =
        Some(std::time::Instant::now() - std::time::Duration::from_millis(200));
    let (p, secs) = app
        .viewport
        .loading_overlay_info()
        .expect("loading overlay must show after threshold");
    assert_eq!(p, Path::new("heavy.raw"));
    assert!(secs >= 0.15);
}

#[test]
fn progressive_preview_reuses_thumb_and_cleans_ephemeral_handle() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    let dummy_handle = ctx.upload_buffer_arc(std::sync::Arc::new(zero_image::PixelBuffer {
        width: 2,
        height: 2,
        stride: 8,
        bgra_pixels: vec![255u8; 16],
    }));
    app.viewport.set_pending_preview(
        crate::app::state::PendingPreview {
            handle: dummy_handle,
            size: (2, 2),
            ephemeral: true,
        },
        &mut ctx,
    );
    assert!(app.viewport.pending_preview.is_some());
    app.viewport.clear_pending_preview(&mut ctx);
    assert!(app.viewport.pending_preview.is_none());
}
