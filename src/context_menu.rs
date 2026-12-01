use crate::filmstrip::ACT_TOGGLE_FILMSTRIP;
use crate::media_ops::{ACT_ANIM_PLAY_PAUSE, ACT_COPY_IMAGE, ACT_DELETE_FILE, ACT_PASTE_IMAGE};
use crate::pro_suite::{ACT_CYCLE_CHANNEL, ACT_TOGGLE_COMPARE, ACT_TOGGLE_LOUPE, ACT_TOGGLE_SLIDESHOW};
use crate::rename_modal::ACT_OPEN_RENAME;
use crate::settings_drawer::ACT_TOGGLE_SETTINGS;
use crate::{
    shell_menu, ZViewApp, ACT_FLIP_H, ACT_FLIP_V, ACT_OPEN_FILE, ACT_ROTATE_CCW, ACT_ROTATE_CW,
    ACT_TOGGLE_EXIF, ACT_TOGGLE_GRID, ACT_ZOOM_100, ACT_ZOOM_FIT,
};
use zero_ui::{box_el, col, row, spacer, text, z_divider_h, ChannelMode, Element, UiContext, ZTheme};

pub const ACT_CLOSE_CONTEXT_MENU: u64 = 21;
pub const ACT_CYCLE_THUMB_FIT: u64 = 22;
pub const ACT_CYCLE_SORT: u64 = 23;
pub const ACT_TOGGLE_SORT_DIR: u64 = 24;
pub const ACT_TOGGLE_CHECKERBOARD: u64 = 25;
pub const ACT_TOGGLE_FULLSCREEN: u64 = 26;
pub const ACT_COPY_PATH: u64 = 27;
pub const ACT_REVEAL_EXPLORER: u64 = 28;
pub const ACT_TOGGLE_SHELL_MENU: u64 = 29;

const MENU_WIDTH: f32 = 248.0;
const MENU_EST_HEIGHT: f32 = 560.0;

#[derive(Default)]
pub struct ContextMenuState {
    pub open: bool,
    pub x: f32,
    pub y: f32,
    pub shell_registered: bool,
}

impl ZViewApp {
    pub(super) fn open_context_menu(&mut self, x: f32, y: f32, ctx: &UiContext) {
        let max_x = (ctx.window_size.0 - MENU_WIDTH - 8.0).max(4.0);
        let max_y = (ctx.window_size.1 - MENU_EST_HEIGHT - 8.0).max(4.0);
        self.context_menu.x = x.clamp(4.0, max_x);
        self.context_menu.y = y.clamp(4.0, max_y);
        self.context_menu.shell_registered = shell_menu::is_registered();
        self.context_menu.open = true;
    }

    pub(super) fn view_context_menu(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let has_image = self.viewport.current_path.is_some();
        let has_decoded = self.viewport.current_decoded.is_some();
        let grid_on = self.effective_transform().pixel_grid;

        let mut menu = col()
            .absolute()
            .left(self.context_menu.x)
            .top(self.context_menu.y)
            .w(MENU_WIDTH)
            .p(6.0)
            .gap(2.0)
            .rounded(8.0)
            .bg(t.bg_card)
            .border(1.0, t.border_default)
            .z_index(100)
            .child(menu_row(s.ctx_open, "Ctrl+O", false, ACT_OPEN_FILE, t))
            .child(menu_row(s.ctx_paste_image, "Ctrl+V", false, ACT_PASTE_IMAGE, t));

        if has_decoded {
            menu = menu.child(menu_row(s.ctx_copy_image, "Ctrl+C", false, ACT_COPY_IMAGE, t));
        }
        if has_image {
            menu = menu
                .child(menu_row(s.ctx_rename, "F2", false, ACT_OPEN_RENAME, t))
                .child(menu_row(s.ctx_reveal, "", false, ACT_REVEAL_EXPLORER, t))
                .child(menu_row(
                    s.ctx_copy_path,
                    "Ctrl+Shift+C",
                    false,
                    ACT_COPY_PATH,
                    t,
                ))
                .child(menu_row(s.ctx_delete_file, "Del", false, ACT_DELETE_FILE, t));
        }

        if let Some((_, _, playing)) = self.viewport.animation.frame_info() {
            let anim_label = if playing {
                s.ctx_anim_pause
            } else {
                s.ctx_anim_play
            };
            menu = menu.child(menu_row(anim_label, "P", playing, ACT_ANIM_PLAY_PAUSE, t));
        }

        let shell_label = if self.context_menu.shell_registered {
            s.ctx_shell_unreg
        } else {
            s.ctx_shell_reg
        };

        menu = menu
            .child(z_divider_h(t))
            .child(menu_row(s.ctx_fit, "F", false, ACT_ZOOM_FIT, t))
            .child(menu_row(s.ctx_actual, "1", false, ACT_ZOOM_100, t))
            .child(menu_row(s.ctx_rot_cw, "R", false, ACT_ROTATE_CW, t))
            .child(menu_row(s.ctx_rot_ccw, "L", false, ACT_ROTATE_CCW, t))
            .child(menu_row(s.ctx_flip_h, "H", false, ACT_FLIP_H, t))
            .child(menu_row(s.ctx_flip_v, "V", false, ACT_FLIP_V, t))
            .child(z_divider_h(t))
            .child(menu_row(
                s.ctx_channel,
                "C",
                self.pro.channel != ChannelMode::Rgba,
                ACT_CYCLE_CHANNEL,
                t,
            ))
            .child(menu_row(s.ctx_loupe, "Z", self.pro.loupe_open, ACT_TOGGLE_LOUPE, t))
            .child(menu_row(
                s.ctx_compare,
                "X",
                self.pro.compare.active,
                ACT_TOGGLE_COMPARE,
                t,
            ))
            .child(menu_row(
                s.ctx_slideshow,
                "F5",
                self.pro.slideshow.is_active(),
                ACT_TOGGLE_SLIDESHOW,
                t,
            ))
            .child(menu_row(s.ctx_grid, "G", grid_on, ACT_TOGGLE_GRID, t))
            .child(menu_row(
                s.ctx_checkerboard,
                "A",
                self.viewport.checkerboard,
                ACT_TOGGLE_CHECKERBOARD,
                t,
            ))
            .child(menu_row(
                s.ctx_filmstrip,
                "B",
                self.filmstrip.open,
                ACT_TOGGLE_FILMSTRIP,
                t,
            ))
            .child(menu_row(
                s.ctx_exif,
                "I",
                self.exif.open,
                ACT_TOGGLE_EXIF,
                t,
            ))
            .child(menu_row(
                s.ctx_settings,
                "S",
                self.settings.open,
                ACT_TOGGLE_SETTINGS,
                t,
            ))
            .child(menu_row(
                s.ctx_fullscreen,
                "F11",
                ctx.fullscreen,
                ACT_TOGGLE_FULLSCREEN,
                t,
            ))
            .child(z_divider_h(t))
            .child(menu_row(
                shell_label,
                "",
                self.context_menu.shell_registered,
                ACT_TOGGLE_SHELL_MENU,
                t,
            ));

        box_el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .fill()
            .z_index(90)
            .on_click(ACT_CLOSE_CONTEXT_MENU)
            .child(menu)
    }
}

fn menu_row(label: &str, shortcut: &str, active: bool, action: u64, t: &ZTheme) -> Element {
    let prefix = if active { "✓ " } else { "  " };
    let text_color = if active {
        t.primary_accent
    } else {
        t.text_primary
    };
    row()
        .w_full()
        .h(24.0)
        .px(8.0)
        .rounded(4.0)
        .items_center()
        .hover_bg(t.bg_input)
        .on_click(action)
        .child(
            text(format!("{prefix}{label}"))
                .font_size(11.0)
                .color(text_color),
        )
        .child(spacer())
        .when(!shortcut.is_empty(), |r| {
            r.child(text(shortcut).font_size(10.0).mono().color(t.text_muted))
        })
}
