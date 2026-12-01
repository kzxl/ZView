use crate::app::command::AppCommand;
use crate::app::state::RightDrawer;
use crate::app::ZViewApp;
use zero_ui::{
    row, spacer, z_badge, z_button_ghost, z_divider_v, z_toggle_button, ChannelMode, Element,
    UiContext, ZButton, ZIcon,
};

pub fn view_toolbar(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let zoom_str = format!("{:.0}%", app.viewport.zoom * 100.0);
    let grid_active = app.effective_transform().pixel_grid;

    let mut bar = row()
        .w_full()
        .h(42.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .bg(t.bg_card)
        .border_bottom(1.0, t.border_subtle)
        .child(
            ZButton::new(s.open_image, AppCommand::OpenFile.to_id(), t)
                .icon_left(ZIcon::Folder)
                .build(),
        )
        .child(z_divider_v(t))
        .child(
            ZButton::new(s.prev, AppCommand::PrevImage.to_id(), t)
                .variant_ghost(t)
                .icon_left(ZIcon::ChevronLeft)
                .build(),
        )
        .child(
            ZButton::new(s.next, AppCommand::NextImage.to_id(), t)
                .variant_ghost(t)
                .icon_right(ZIcon::ChevronRight)
                .build(),
        )
        .child(z_divider_v(t))
        .child(z_button_ghost(s.fit, AppCommand::ZoomFit.to_id(), t))
        .child(z_button_ghost("1:1", AppCommand::ZoomActual.to_id(), t))
        .child(
            ZButton::new("", AppCommand::ZoomOut.to_id(), t)
                .variant_ghost(t)
                .icon_left(ZIcon::Minus)
                .build(),
        )
        .child(
            ZButton::new("", AppCommand::ZoomIn.to_id(), t)
                .variant_ghost(t)
                .icon_left(ZIcon::Plus)
                .build(),
        )
        .child(z_divider_v(t))
        .child(z_button_ghost(s.rot_90, AppCommand::RotateCw.to_id(), t))
        .child(z_button_ghost(s.flip_h, AppCommand::FlipH.to_id(), t))
        .child(z_button_ghost(s.flip_v, AppCommand::FlipV.to_id(), t))
        .child(z_toggle_button(
            s.grid_btn,
            grid_active,
            AppCommand::ToggleGrid.to_id(),
            t,
        ))
        .child(z_toggle_button(
            app.channel_label(),
            app.pro.channel != ChannelMode::Rgba,
            AppCommand::CycleChannel.to_id(),
            t,
        ))
        .child(z_toggle_button(
            s.loupe_btn,
            app.pro.loupe_open,
            AppCommand::ToggleLoupe.to_id(),
            t,
        ))
        .child(z_toggle_button(
            s.compare_btn,
            app.pro.compare.active,
            AppCommand::ToggleCompare.to_id(),
            t,
        ))
        .child(spacer());

    if app.pro.slideshow.is_active() {
        let slide_label = format!("{} {}s", s.slide_active, app.pro.slideshow_secs);
        bar = bar.child(z_toggle_button(
            &slide_label,
            true,
            AppCommand::ToggleSlideshow.to_id(),
            t,
        ));
    }

    if let Some((cur, total, playing)) = app.viewport.animation.frame_info() {
        let anim_label = if playing {
            format!("{} {cur}/{total}", s.anim_pause)
        } else {
            format!("{} {cur}/{total}", s.anim_play)
        };
        bar = bar.child(z_toggle_button(
            &anim_label,
            playing,
            AppCommand::AnimPlayPause.to_id(),
            t,
        ));
    }

    bar.child(z_badge(&zoom_str, t.bg_input, t.primary_accent))
        .child(z_divider_v(t))
        .child(z_toggle_button(
            s.filmstrip_btn,
            app.filmstrip.open,
            AppCommand::ToggleFilmstrip.to_id(),
            t,
        ))
        .child(z_toggle_button(
            s.exif_btn,
            app.right_drawer == RightDrawer::Exif,
            AppCommand::ToggleExif.to_id(),
            t,
        ))
        .child(z_toggle_button(
            s.settings_btn,
            app.right_drawer == RightDrawer::Settings,
            AppCommand::ToggleSettings.to_id(),
            t,
        ))
}
