use crate::context_menu::{
    ACT_TOGGLE_CHECKERBOARD, ACT_TOGGLE_SHELL_MENU,
};
use crate::filmstrip::{ThumbFitMode, ACT_TOGGLE_FILMSTRIP};
use crate::i18n::Language;
use crate::media_ops::ACT_TOGGLE_AUTO_RELOAD;
use crate::pro_suite::{ACT_SET_SLIDE_10S, ACT_SET_SLIDE_2S, ACT_SET_SLIDE_3S, ACT_SET_SLIDE_5S};
use crate::{shell_menu, ZViewApp, ACT_TOGGLE_EXIF, ACT_TOGGLE_GRID};
use zero_ui::{
    col, row, spacer, text, z_button_ghost, z_button_secondary, z_divider_h,
    z_segmented_control, z_select, z_switch, Element, UiContext, ZTheme,
};

pub const ACT_TOGGLE_SETTINGS: u64 = 30;
pub const ACT_TOGGLE_LANG_SELECT: u64 = 31;
pub const ACT_SET_LANG_EN: u64 = 32;
pub const ACT_SET_LANG_VI: u64 = 33;
pub const ACT_SET_LANG_JA: u64 = 34;
pub const ACT_SET_THEME_DARK: u64 = 35;
pub const ACT_SET_THEME_LIGHT: u64 = 36;
pub const ACT_SET_THUMB_FILL: u64 = 37;
pub const ACT_SET_THUMB_FIT: u64 = 38;
pub const ACT_SET_THUMB_STRIP: u64 = 39;

#[derive(Default)]
pub struct SettingsDrawerState {
    pub open: bool,
    pub lang_dropdown_open: bool,
    pub shell_registered: bool,
}

impl ZViewApp {
    pub(super) fn handle_settings_action(&mut self, action: u64, ctx: &mut UiContext) -> bool {
        match action {
            ACT_TOGGLE_SETTINGS => {
                self.settings.open = !self.settings.open;
                if self.settings.open {
                    self.exif.open = false;
                    self.settings.shell_registered = shell_menu::is_registered();
                } else {
                    self.settings.lang_dropdown_open = false;
                }
            }
            ACT_TOGGLE_LANG_SELECT => {
                self.settings.lang_dropdown_open = !self.settings.lang_dropdown_open;
            }
            ACT_SET_LANG_EN => self.apply_language(Language::En, ctx),
            ACT_SET_LANG_VI => self.apply_language(Language::Vi, ctx),
            ACT_SET_LANG_JA => self.apply_language(Language::Ja, ctx),
            ACT_SET_THEME_DARK => {
                ctx.theme = ZTheme::obsidian_dark();
                self.save_config_if_enabled(ctx);
            }
            ACT_SET_THEME_LIGHT => {
                ctx.theme = ZTheme::clean_light();
                self.save_config_if_enabled(ctx);
            }
            ACT_SET_THUMB_FILL => self.apply_thumb_fit(ThumbFitMode::Fill, ctx),
            ACT_SET_THUMB_FIT => self.apply_thumb_fit(ThumbFitMode::Fit, ctx),
            ACT_SET_THUMB_STRIP => self.apply_thumb_fit(ThumbFitMode::Strip, ctx),
            _ => return false,
        }
        true
    }

    fn apply_language(&mut self, lang: Language, ctx: &UiContext) {
        self.language = lang;
        self.settings.lang_dropdown_open = false;
        self.save_config_if_enabled(ctx);
    }

    fn apply_thumb_fit(&mut self, mode: ThumbFitMode, ctx: &UiContext) {
        self.filmstrip.thumb_fit = mode;
        self.save_config_if_enabled(ctx);
    }

    pub(super) fn view_settings_drawer(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let grid_on = self.effective_transform().pixel_grid;
        let shell_status = if self.settings.shell_registered {
            s.shell_status_on
        } else {
            s.shell_status_off
        };
        let shell_btn = if self.settings.shell_registered {
            s.shell_btn_unregister
        } else {
            s.shell_btn_register
        };
        let slide_idx = match self.pro.slideshow_secs {
            2 => 0,
            5 => 2,
            10 => 3,
            _ => 1,
        };

        col()
            .w((self.drawer_width - 6.0).max(200.0))
            .h_full()
            .p(16.0)
            .gap(10.0)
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
                    .child(z_button_ghost(s.close, ACT_TOGGLE_SETTINGS, t)),
            )
            .child(z_divider_h(t))
            .child(
                col()
                    .w_full()
                    .gap(6.0)
                    .z_index(20)
                    .child(section_label(s.sec_language, t))
                    .child(
                        z_select(
                            s.lang_label,
                            self.language.display_name(),
                            self.settings.lang_dropdown_open,
                            ACT_TOGGLE_LANG_SELECT,
                            &[
                                ("English", ACT_SET_LANG_EN),
                                ("Tiếng Việt", ACT_SET_LANG_VI),
                                ("日本語", ACT_SET_LANG_JA),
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
                    (s.theme_dark, ACT_SET_THEME_DARK),
                    (s.theme_light, ACT_SET_THEME_LIGHT),
                ],
                if t.is_dark { 0 } else { 1 },
                t,
            ))
            .child(z_divider_h(t))
            .child(section_label(s.sec_filmstrip, t))
            .child(z_segmented_control(
                &[
                    (s.thumb_fill_short, ACT_SET_THUMB_FILL),
                    (s.thumb_fit_short, ACT_SET_THUMB_FIT),
                    (s.thumb_strip_short, ACT_SET_THUMB_STRIP),
                ],
                self.filmstrip.thumb_fit.index(),
                t,
            ))
            .child(z_divider_h(t))
            .child(section_label(s.sec_display, t))
            .child(z_switch(
                s.opt_checkerboard,
                self.viewport.checkerboard,
                ACT_TOGGLE_CHECKERBOARD,
                t,
            ))
            .child(z_switch(s.opt_pixel_grid, grid_on, ACT_TOGGLE_GRID, t))
            .child(z_switch(
                s.opt_filmstrip,
                self.filmstrip.open,
                ACT_TOGGLE_FILMSTRIP,
                t,
            ))
            .child(z_switch(s.opt_exif, self.exif.open, ACT_TOGGLE_EXIF, t))
            .child(z_switch(
                s.opt_auto_reload,
                self.viewport.auto_reload,
                ACT_TOGGLE_AUTO_RELOAD,
                t,
            ))
            .child(z_divider_h(t))
            .child(section_label(s.sec_slideshow, t))
            .child(z_segmented_control(
                &[
                    ("2s", ACT_SET_SLIDE_2S),
                    ("3s", ACT_SET_SLIDE_3S),
                    ("5s", ACT_SET_SLIDE_5S),
                    ("10s", ACT_SET_SLIDE_10S),
                ],
                slide_idx,
                t,
            ))
            .child(z_divider_h(t))
            .child(section_label(s.sec_system, t))
            .child(text(shell_status).font_size(11.5).color(t.text_secondary))
            .child(z_button_secondary(shell_btn, ACT_TOGGLE_SHELL_MENU, t))
            .child(spacer())
            .child(text(s.settings_hint).font_size(11.0).color(t.text_muted))
    }
}

fn section_label(label: &str, t: &ZTheme) -> Element {
    text(label).font_size(10.5).bold().color(t.text_muted)
}
