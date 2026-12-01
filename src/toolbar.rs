use crate::filmstrip::ACT_TOGGLE_FILMSTRIP;
use crate::media_ops::ACT_ANIM_PLAY_PAUSE;
use crate::pro_suite::{ACT_CYCLE_CHANNEL, ACT_TOGGLE_COMPARE, ACT_TOGGLE_LOUPE, ACT_TOGGLE_SLIDESHOW};
use crate::settings_drawer::ACT_TOGGLE_SETTINGS;
use zero_ui::ChannelMode;
use crate::{
    ZViewApp, ACT_FLIP_H, ACT_FLIP_V, ACT_NEXT_IMG, ACT_OPEN_FILE, ACT_PREV_IMG, ACT_ROTATE_CW,
    ACT_TOGGLE_EXIF, ACT_TOGGLE_GRID, ACT_ZOOM_100, ACT_ZOOM_FIT, ACT_ZOOM_IN, ACT_ZOOM_OUT,
};
use zero_ui::{
    row, spacer, z_badge, z_button_ghost, z_divider_v, z_toggle_button, Element, UiContext,
    ZButton, ZIcon,
};

impl ZViewApp {
    pub(super) fn view_toolbar(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let zoom_str = format!("{:.0}%", self.viewport.zoom * 100.0);
        let grid_active = self.effective_transform().pixel_grid;

        let mut bar = row()
            .w_full()
            .h(42.0)
            .px(10.0)
            .gap(6.0)
            .items_center()
            .bg(t.bg_card)
            .border_bottom(1.0, t.border_subtle)
            .child(
                ZButton::new(s.open_image, ACT_OPEN_FILE, t)
                    .icon_left(ZIcon::Folder)
                    .build(),
            )
            .child(z_divider_v(t))
            .child(
                ZButton::new(s.prev, ACT_PREV_IMG, t)
                    .variant_ghost(t)
                    .icon_left(ZIcon::ChevronLeft)
                    .build(),
            )
            .child(
                ZButton::new(s.next, ACT_NEXT_IMG, t)
                    .variant_ghost(t)
                    .icon_right(ZIcon::ChevronRight)
                    .build(),
            )
            .child(z_divider_v(t))
            .child(z_button_ghost(s.fit, ACT_ZOOM_FIT, t))
            .child(z_button_ghost("1:1", ACT_ZOOM_100, t))
            .child(
                ZButton::new("", ACT_ZOOM_OUT, t)
                    .variant_ghost(t)
                    .icon_left(ZIcon::Minus)
                    .build(),
            )
            .child(
                ZButton::new("", ACT_ZOOM_IN, t)
                    .variant_ghost(t)
                    .icon_left(ZIcon::Plus)
                    .build(),
            )
            .child(z_divider_v(t))
            .child(z_button_ghost(s.rot_90, ACT_ROTATE_CW, t))
            .child(z_button_ghost(s.flip_h, ACT_FLIP_H, t))
            .child(z_button_ghost(s.flip_v, ACT_FLIP_V, t))
            .child(z_toggle_button(s.grid_btn, grid_active, ACT_TOGGLE_GRID, t))
            .child(z_toggle_button(
                self.channel_label(),
                self.pro.channel != ChannelMode::Rgba,
                ACT_CYCLE_CHANNEL,
                t,
            ))
            .child(z_toggle_button(
                s.loupe_btn,
                self.pro.loupe_open,
                ACT_TOGGLE_LOUPE,
                t,
            ))
            .child(z_toggle_button(
                s.compare_btn,
                self.pro.compare.active,
                ACT_TOGGLE_COMPARE,
                t,
            ))
            .child(spacer());

        if self.pro.slideshow.is_active() {
            let slide_label = format!("{} {}s", s.slide_active, self.pro.slideshow_secs);
            bar = bar.child(z_toggle_button(&slide_label, true, ACT_TOGGLE_SLIDESHOW, t));
        }

        if let Some((cur, total, playing)) = self.viewport.animation.frame_info() {
            let anim_label = if playing {
                format!("{} {cur}/{total}", s.anim_pause)
            } else {
                format!("{} {cur}/{total}", s.anim_play)
            };
            bar = bar.child(z_toggle_button(&anim_label, playing, ACT_ANIM_PLAY_PAUSE, t));
        }

        bar.child(z_badge(&zoom_str, t.bg_input, t.primary_accent))
            .child(z_divider_v(t))
            .child(z_toggle_button(
                s.filmstrip_btn,
                self.filmstrip.open,
                ACT_TOGGLE_FILMSTRIP,
                t,
            ))
            .child(z_toggle_button(
                s.exif_btn,
                self.exif.open,
                ACT_TOGGLE_EXIF,
                t,
            ))
            .child(z_toggle_button(
                s.settings_btn,
                self.settings.open,
                ACT_TOGGLE_SETTINGS,
                t,
            ))
    }
}
