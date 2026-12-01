use super::*;
use crate::i18n::Language;
use crate::settings_drawer::{
    ACT_SET_LANG_EN, ACT_SET_LANG_JA, ACT_SET_LANG_VI, ACT_SET_THEME_LIGHT, ACT_SET_THUMB_STRIP,
    ACT_TOGGLE_LANG_SELECT, ACT_TOGGLE_SETTINGS,
};
use zero_ui::{run_headless_smoke_test, AppEvent, KeyCode, UiContext, ZTheme};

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

    app.update(AppEvent::Click(ACT_TOGGLE_LANG_SELECT), &mut ctx);
    assert!(app.settings.lang_dropdown_open);

    app.update(AppEvent::Click(ACT_SET_LANG_VI), &mut ctx);
    assert_eq!(app.language, Language::Vi);
    assert!(!app.settings.lang_dropdown_open);
    assert_eq!(app.tr().settings_header, "CÀI ĐẶT");

    app.update(AppEvent::Click(ACT_SET_LANG_JA), &mut ctx);
    assert_eq!(app.language, Language::Ja);
    assert_eq!(app.tr().settings_header, "設定");

    app.update(AppEvent::Click(ACT_SET_THEME_LIGHT), &mut ctx);
    app.update(AppEvent::Click(ACT_SET_THUMB_STRIP), &mut ctx);
    let snap = app.snapshot_config(&ctx);
    assert_eq!(snap.language, Language::Ja);
    assert!(!snap.dark_theme);
    assert_eq!(AppConfig::from_text(&snap.to_text()), snap);

    let restored = ZViewApp::from_config(None, &snap, false);
    assert_eq!(restored.language, Language::Ja);
    assert_eq!(restored.filmstrip.thumb_fit, filmstrip::ThumbFitMode::Strip);

    app.update(AppEvent::Click(ACT_SET_LANG_EN), &mut ctx);
    assert_eq!(app.language, Language::En);
}

#[test]
fn settings_drawer_opens_closes_and_mutually_excludes_exif() {
    let mut app = ZViewApp::new(None);
    let mut ctx = UiContext::new(ZTheme::obsidian_dark());
    assert!(app.exif.open);
    assert!(!app.settings.open);

    app.update(AppEvent::KeyPress(KeyCode::KeyS), &mut ctx);
    assert!(app.settings.open);
    assert!(!app.exif.open);
    assert!((app.viewport_rect(&ctx).w - (1280.0 - 310.0)).abs() < 0.01);

    app.update(AppEvent::Click(ACT_TOGGLE_EXIF), &mut ctx);
    assert!(app.exif.open);
    assert!(!app.settings.open);

    app.update(AppEvent::Click(ACT_TOGGLE_SETTINGS), &mut ctx);
    app.update(AppEvent::Click(ACT_TOGGLE_LANG_SELECT), &mut ctx);
    assert!(app.settings.open);
    assert!(app.settings.lang_dropdown_open);

    app.update(AppEvent::KeyPress(KeyCode::Escape), &mut ctx);
    assert!(!app.settings.open);
    assert!(!app.settings.lang_dropdown_open);
    assert!((app.viewport_rect(&ctx).w - 1280.0).abs() < 0.01);
}

#[test]
fn settings_drawer_renders_cleanly_in_all_languages() {
    let mut app = ZViewApp::new(None);
    let ctx = UiContext::new(ZTheme::obsidian_dark());
    app.exif.open = false;
    app.settings.open = true;
    app.settings.lang_dropdown_open = true;

    for lang in [Language::En, Language::Vi, Language::Ja] {
        app.language = lang;
        let (nodes, quads, texts, _) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        assert!(nodes > 40, "expected >40 nodes for {lang:?}, got {nodes}");
        assert!(quads > 10, "expected >10 quads for {lang:?}, got {quads}");
        assert!(texts > 15, "expected >15 texts for {lang:?}, got {texts}");
    }
}
