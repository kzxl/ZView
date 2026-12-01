use crate::app::command::AppCommand;
use crate::app::state::{RightDrawer, ThumbFitMode};
use crate::app::ZViewApp;
use crate::platform::config::AppConfig;
use crate::platform::i18n::Language;
use zero_ui::{run_headless_smoke_test, AppEvent, KeyCode, UiContext, ZApplication, ZTheme};

#[test]
fn language_switch_updates_localized_strings_and_config() {
    assert_eq!(Language::from_str_lossy("vi"), Language::Vi);
    assert_eq!(Language::from_str_lossy("vi-VN"), Language::Vi);
    assert_eq!(Language::from_str_lossy("ja-JP"), Language::Ja);
    assert_eq!(Language::from_str_lossy("unknown"), Language::En);

    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert_eq!(app.language, Language::En);
    assert_eq!(app.tr().settings_header, "SETTINGS");

    app.update(
        AppEvent::Click(AppCommand::ToggleLangSelect.to_id()),
        &mut ctx,
    );
    assert!(app.settings_ui.lang_dropdown_open);

    app.update(
        AppEvent::Click(AppCommand::SetLanguage(Language::Vi).to_id()),
        &mut ctx,
    );
    assert_eq!(app.language, Language::Vi);
    assert!(!app.settings_ui.lang_dropdown_open);
    assert_eq!(app.tr().settings_header, "CÀI ĐẶT");

    app.update(
        AppEvent::Click(AppCommand::SetLanguage(Language::Ja).to_id()),
        &mut ctx,
    );
    assert_eq!(app.language, Language::Ja);
    assert_eq!(app.tr().settings_header, "設定");

    app.update(
        AppEvent::Click(AppCommand::SetThemeDark(false).to_id()),
        &mut ctx,
    );
    app.update(
        AppEvent::Click(AppCommand::SetThumbFit(ThumbFitMode::Strip).to_id()),
        &mut ctx,
    );
    let snap = app.snapshot_config(&ctx);
    assert_eq!(snap.language, Language::Ja);
    assert!(!snap.dark_theme);
    assert_eq!(AppConfig::from_text(&snap.to_text()), snap);

    let restored = ZViewApp::from_config(None, &snap, false);
    assert_eq!(restored.language, Language::Ja);
    assert_eq!(restored.filmstrip.thumb_fit, ThumbFitMode::Strip);

    app.update(
        AppEvent::Click(AppCommand::SetLanguage(Language::En).to_id()),
        &mut ctx,
    );
    assert_eq!(app.language, Language::En);
}

#[test]
fn settings_drawer_opens_closes_and_mutually_excludes_exif() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert_eq!(app.right_drawer, RightDrawer::Exif);

    app.update(AppEvent::KeyPress(KeyCode::KeyS), &mut ctx);
    assert_eq!(app.right_drawer, RightDrawer::Settings);
    assert!((app.viewport_rect(&ctx).w - (1280.0 - 310.0)).abs() < 0.01);

    app.update(AppEvent::Click(AppCommand::ToggleExif.to_id()), &mut ctx);
    assert_eq!(app.right_drawer, RightDrawer::Exif);

    app.update(
        AppEvent::Click(AppCommand::ToggleSettings.to_id()),
        &mut ctx,
    );
    app.update(
        AppEvent::Click(AppCommand::ToggleLangSelect.to_id()),
        &mut ctx,
    );
    assert_eq!(app.right_drawer, RightDrawer::Settings);
    assert!(app.settings_ui.lang_dropdown_open);

    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert_eq!(app.right_drawer, RightDrawer::None);
    assert!(!app.settings_ui.lang_dropdown_open);
    assert!((app.viewport_rect(&ctx).w - 1280.0).abs() < 0.01);
}

#[test]
fn settings_drawer_renders_cleanly_in_all_languages() {
    let mut app = ZViewApp::new(None);
    let ctx = UiContext::new(ZTheme::obsidian_dark());
    app.right_drawer = RightDrawer::Settings;
    app.settings_ui.lang_dropdown_open = true;

    for lang in [Language::En, Language::Vi, Language::Ja] {
        app.language = lang;
        let (nodes, quads, texts, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        assert!(nodes > 40, "expected >40 nodes for {lang:?}, got {nodes}");
        assert!(quads > 10, "expected >10 quads for {lang:?}, got {quads}");
        assert!(texts > 15, "expected >15 texts for {lang:?}, got {texts}");
    }
}
