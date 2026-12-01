use crate::app::command::AppCommand;
use crate::app::state::{RightDrawer, ThumbFitMode};
use crate::app::ZViewApp;
use crate::platform::i18n::Language;
use zero_ui::{
    col, row, spacer, text, z_badge, z_button_ghost, z_button_secondary, z_divider_h,
    z_segmented_control, z_select, z_switch, Element, UiContext, ZTheme,
};

pub fn view_settings_drawer(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let grid_on = app.effective_transform().pixel_grid;
    let shell_status = if app.settings_ui.shell_registered {
        s.shell_status_on
    } else {
        s.shell_status_off
    };
    let shell_btn = if app.settings_ui.shell_registered {
        s.shell_btn_unregister
    } else {
        s.shell_btn_register
    };
    let slide_idx = match app.pro.slideshow_secs {
        2 => 0,
        5 => 2,
        10 => 3,
        _ => 1,
    };

    let exts = app.viewport.pipeline.zext_host().list_extensions();
    let mut ext_list = col().w_full().gap(4.0);
    if exts.is_empty() {
        ext_list = ext_list.child(text(s.ext_none).font_size(11.0).color(t.text_muted));
    } else {
        for ext in exts {
            let (badge_txt, badge_fg) = if ext.loaded {
                (s.ext_loaded, t.success)
            } else {
                (s.ext_idle, t.text_muted)
            };
            ext_list = ext_list.child(
                row()
                    .w_full()
                    .p(6.0)
                    .gap(6.0)
                    .items_center()
                    .rounded(t.radius_sm)
                    .bg(t.bg_primary)
                    .border(1.0, t.border_subtle)
                    .child(
                        col()
                            .gap(2.0)
                            .child(text(ext.name).font_size(11.5).color(t.text_primary))
                            .child(
                                text(format!("v{} · {} ext", ext.version, ext.ext_count))
                                    .font_size(10.5)
                                    .mono()
                                    .color(t.text_muted),
                            ),
                    )
                    .child(spacer())
                    .child(z_badge(badge_txt, t.bg_input, badge_fg)),
            );
        }
    }

    col()
        .w((app.drawer_width - 6.0).max(200.0))
        .h_full()
        .p(14.0)
        .gap(7.0)
        .bg(t.bg_card)
        .border_left(1.0, t.border_default)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    text(s.settings_header)
                        .font_size(11.0)
                        .bold()
                        .color(t.primary_accent),
                )
                .child(spacer())
                .child(z_button_ghost(
                    s.close,
                    AppCommand::ToggleSettings.to_id(),
                    t,
                )),
        )
        .child(z_divider_h(t))
        .child(
            col()
                .w_full()
                .gap(5.0)
                .z_index(20)
                .child(section_label(s.sec_language, t))
                .child(
                    z_select(
                        s.lang_label,
                        app.language.display_name(),
                        app.settings_ui.lang_dropdown_open,
                        AppCommand::ToggleLangSelect.to_id(),
                        &[
                            ("English", AppCommand::SetLanguage(Language::En).to_id()),
                            ("Tiếng Việt", AppCommand::SetLanguage(Language::Vi).to_id()),
                            ("日本語", AppCommand::SetLanguage(Language::Ja).to_id()),
                        ],
                        t,
                    )
                    .w_full(),
                ),
        )
        .child(z_divider_h(t))
        .child(section_label(s.sec_appearance, t))
        .child(z_segmented_control(
            &[
                (s.theme_dark, AppCommand::SetThemeDark(true).to_id()),
                (s.theme_light, AppCommand::SetThemeDark(false).to_id()),
            ],
            usize::from(!t.is_dark),
            t,
        ))
        .child(z_divider_h(t))
        .child(section_label(s.sec_filmstrip, t))
        .child(z_segmented_control(
            &[
                (
                    s.thumb_fill_short,
                    AppCommand::SetThumbFit(ThumbFitMode::Fill).to_id(),
                ),
                (
                    s.thumb_fit_short,
                    AppCommand::SetThumbFit(ThumbFitMode::Fit).to_id(),
                ),
                (
                    s.thumb_strip_short,
                    AppCommand::SetThumbFit(ThumbFitMode::Strip).to_id(),
                ),
            ],
            app.filmstrip.thumb_fit.index(),
            t,
        ))
        .child(z_divider_h(t))
        .child(section_label(s.sec_display, t))
        .child(z_switch(
            s.opt_checkerboard,
            app.viewport.checkerboard,
            AppCommand::ToggleCheckerboard.to_id(),
            t,
        ))
        .child(z_switch(
            s.opt_pixel_grid,
            grid_on,
            AppCommand::ToggleGrid.to_id(),
            t,
        ))
        .child(z_switch(
            s.opt_filmstrip,
            app.filmstrip.open,
            AppCommand::ToggleFilmstrip.to_id(),
            t,
        ))
        .child(z_switch(
            s.opt_exif,
            app.right_drawer == RightDrawer::Exif,
            AppCommand::ToggleExif.to_id(),
            t,
        ))
        .child(z_switch(
            s.opt_auto_reload,
            app.viewport.auto_reload,
            AppCommand::ToggleAutoReload.to_id(),
            t,
        ))
        .child(z_divider_h(t))
        .child(section_label(s.sec_slideshow, t))
        .child(z_segmented_control(
            &[
                ("2s", AppCommand::SetSlideshowSecs(2).to_id()),
                ("3s", AppCommand::SetSlideshowSecs(3).to_id()),
                ("5s", AppCommand::SetSlideshowSecs(5).to_id()),
                ("10s", AppCommand::SetSlideshowSecs(10).to_id()),
            ],
            slide_idx,
            t,
        ))
        .child(z_divider_h(t))
        .child(section_label(s.sec_extensions, t))
        .child(ext_list)
        .child(z_divider_h(t))
        .child(section_label(s.sec_system, t))
        .child(text(shell_status).font_size(11.5).color(t.text_secondary))
        .child(z_button_secondary(
            shell_btn,
            AppCommand::ToggleShellMenu.to_id(),
            t,
        ))
        .child(spacer())
        .child(text(s.settings_hint).font_size(11.0).color(t.text_muted))
}

fn section_label(label: &str, t: &ZTheme) -> Element {
    text(label).font_size(10.5).bold().color(t.text_muted)
}
