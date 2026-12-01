use crate::settings_drawer::ACT_TOGGLE_SETTINGS;
use crate::{ZViewApp, ACT_TOGGLE_INSPECTOR, ACT_TOGGLE_THEME};
use zero_ui::{
    row, spacer, text, z_badge, z_button_ghost, z_toggle_button, Element, UiContext, ZButton,
    ZIcon,
};

impl ZViewApp {
    pub(super) fn view_titlebar(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let title = self
            .viewport
            .metadata
            .as_ref()
            .map(|m| {
                if self.viewport.folder_files.is_empty() {
                    format!("{} — ZView Rust", m.file_name)
                } else {
                    format!(
                        "{} ({}/{}) — ZView Rust",
                        m.file_name,
                        self.viewport.folder_index + 1,
                        self.viewport.folder_files.len()
                    )
                }
            })
            .unwrap_or_else(|| s.app_idle_title.to_string());

        let (theme_label, theme_icon) = if t.is_dark {
            (s.theme_light, ZIcon::Sun)
        } else {
            (s.theme_dark, ZIcon::Moon)
        };

        row()
            .w_full()
            .h(38.0)
            .px(12.0)
            .gap(8.0)
            .items_center()
            .bg(t.bg_card)
            .border_bottom(1.0, t.border_subtle)
            .child(z_badge("ZEROUI RUST", t.primary_accent, t.selection_fg))
            .child(
                text(title)
                    .font_size(12.0)
                    .bold()
                    .flex_1()
                    .truncate()
                    .color(t.text_primary),
            )
            .child(spacer())
            .child(z_toggle_button(
                s.inspector,
                ctx.inspector_enabled,
                ACT_TOGGLE_INSPECTOR,
                t,
            ))
            .child(z_button_ghost(
                self.language.short_label(),
                ACT_TOGGLE_SETTINGS,
                t,
            ))
            .child(
                ZButton::new(theme_label, ACT_TOGGLE_THEME, t)
                    .variant_ghost(t)
                    .icon_left(theme_icon)
                    .build(),
            )
    }
}
