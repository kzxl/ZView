use crate::app::command::AppCommand;
use crate::app::ZViewApp;
use zero_ui::{
    row, spacer, text, z_badge, z_button_ghost, z_toggle_button, Element, UiContext, ZButton,
    ZIcon,
};

pub fn view_titlebar(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let title = app
        .viewport
        .metadata()
        .map(|m| {
            if app.viewport.folder_files.is_empty() {
                format!("{} — ZView Rust", m.file_name)
            } else {
                format!(
                    "{} ({}/{}) — ZView Rust",
                    m.file_name,
                    app.viewport.folder_index + 1,
                    app.viewport.folder_files.len()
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
            AppCommand::ToggleInspector.to_id(),
            t,
        ))
        .child(z_button_ghost(
            app.language.short_label(),
            AppCommand::ToggleSettings.to_id(),
            t,
        ))
        .child(
            ZButton::new(theme_label, AppCommand::ToggleTheme.to_id(), t)
                .variant_ghost(t)
                .icon_left(theme_icon)
                .build(),
        )
}
