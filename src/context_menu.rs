use crate::filmstrip::ACT_TOGGLE_FILMSTRIP;
use crate::media_ops::{ACT_ANIM_PLAY_PAUSE, ACT_COPY_IMAGE, ACT_DELETE_FILE, ACT_PASTE_IMAGE};
use crate::pro_suite::{ACT_CYCLE_CHANNEL, ACT_TOGGLE_COMPARE, ACT_TOGGLE_LOUPE, ACT_TOGGLE_SLIDESHOW};
use crate::rename_modal::ACT_OPEN_RENAME;
use crate::settings_drawer::ACT_TOGGLE_SETTINGS;
use crate::{
    shell_menu, ZViewApp, ACT_FLIP_H, ACT_FLIP_V, ACT_OPEN_FILE, ACT_ROTATE_CCW, ACT_ROTATE_CW,
    ACT_TOGGLE_EXIF, ACT_TOGGLE_GRID, ACT_ZOOM_100, ACT_ZOOM_FIT,
};
use zero_ui::{clamp_overlay_pos, z_context_menu, ChannelMode, Element, MenuItem, UiContext};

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

struct OwnedMenuEntry {
    label: String,
    shortcut: Option<&'static str>,
    action: u64,
    danger: bool,
}

fn entry(
    label: &str,
    shortcut: &'static str,
    active: bool,
    action: u64,
    danger: bool,
) -> Option<OwnedMenuEntry> {
    let prefix = if active { "✓ " } else { "  " };
    Some(OwnedMenuEntry {
        label: format!("{prefix}{label}"),
        shortcut: if shortcut.is_empty() {
            None
        } else {
            Some(shortcut)
        },
        action,
        danger,
    })
}

impl ZViewApp {
    pub(super) fn open_context_menu(&mut self, x: f32, y: f32, ctx: &UiContext) {
        let (cx, cy) = clamp_overlay_pos(
            x,
            y,
            MENU_WIDTH,
            MENU_EST_HEIGHT,
            ctx.window_size.0,
            ctx.window_size.1,
        );
        self.context_menu.x = cx;
        self.context_menu.y = cy;
        self.context_menu.shell_registered = shell_menu::is_registered();
        self.context_menu.open = true;
    }

    pub(super) fn view_context_menu(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let has_image = self.viewport.current_path.is_some();
        let has_decoded = self.viewport.current_decoded.is_some();
        let grid_on = self.effective_transform().pixel_grid;

        let mut entries: Vec<Option<OwnedMenuEntry>> = vec![
            entry(s.ctx_open, "Ctrl+O", false, ACT_OPEN_FILE, false),
            entry(s.ctx_paste_image, "Ctrl+V", false, ACT_PASTE_IMAGE, false),
        ];

        if has_decoded {
            entries.push(entry(s.ctx_copy_image, "Ctrl+C", false, ACT_COPY_IMAGE, false));
        }
        if has_image {
            entries.push(entry(s.ctx_rename, "F2", false, ACT_OPEN_RENAME, false));
            entries.push(entry(s.ctx_reveal, "", false, ACT_REVEAL_EXPLORER, false));
            entries.push(entry(
                s.ctx_copy_path,
                "Ctrl+Shift+C",
                false,
                ACT_COPY_PATH,
                false,
            ));
            entries.push(entry(
                s.ctx_delete_file,
                "Del",
                false,
                ACT_DELETE_FILE,
                true,
            ));
        }

        if let Some((_, _, playing)) = self.viewport.animation.frame_info() {
            let anim_label = if playing {
                s.ctx_anim_pause
            } else {
                s.ctx_anim_play
            };
            entries.push(entry(anim_label, "P", playing, ACT_ANIM_PLAY_PAUSE, false));
        }

        let shell_label = if self.context_menu.shell_registered {
            s.ctx_shell_unreg
        } else {
            s.ctx_shell_reg
        };

        entries.extend([
            None,
            entry(s.ctx_fit, "F", false, ACT_ZOOM_FIT, false),
            entry(s.ctx_actual, "1", false, ACT_ZOOM_100, false),
            entry(s.ctx_rot_cw, "R", false, ACT_ROTATE_CW, false),
            entry(s.ctx_rot_ccw, "L", false, ACT_ROTATE_CCW, false),
            entry(s.ctx_flip_h, "H", false, ACT_FLIP_H, false),
            entry(s.ctx_flip_v, "V", false, ACT_FLIP_V, false),
            None,
            entry(
                s.ctx_channel,
                "C",
                self.pro.channel != ChannelMode::Rgba,
                ACT_CYCLE_CHANNEL,
                false,
            ),
            entry(s.ctx_loupe, "Z", self.pro.loupe_open, ACT_TOGGLE_LOUPE, false),
            entry(
                s.ctx_compare,
                "X",
                self.pro.compare.active,
                ACT_TOGGLE_COMPARE,
                false,
            ),
            entry(
                s.ctx_slideshow,
                "F5",
                self.pro.slideshow.is_active(),
                ACT_TOGGLE_SLIDESHOW,
                false,
            ),
            entry(s.ctx_grid, "G", grid_on, ACT_TOGGLE_GRID, false),
            entry(
                s.ctx_checkerboard,
                "A",
                self.viewport.checkerboard,
                ACT_TOGGLE_CHECKERBOARD,
                false,
            ),
            entry(
                s.ctx_filmstrip,
                "B",
                self.filmstrip.open,
                ACT_TOGGLE_FILMSTRIP,
                false,
            ),
            entry(s.ctx_exif, "I", self.exif.open, ACT_TOGGLE_EXIF, false),
            entry(
                s.ctx_settings,
                "S",
                self.settings.open,
                ACT_TOGGLE_SETTINGS,
                false,
            ),
            entry(
                s.ctx_fullscreen,
                "F11",
                ctx.fullscreen,
                ACT_TOGGLE_FULLSCREEN,
                false,
            ),
            None,
            entry(
                shell_label,
                "",
                self.context_menu.shell_registered,
                ACT_TOGGLE_SHELL_MENU,
                false,
            ),
        ]);

        let items: Vec<Option<MenuItem<'_>>> = entries
            .iter()
            .map(|opt| {
                opt.as_ref().map(|e| MenuItem {
                    label: e.label.as_str(),
                    shortcut: e.shortcut,
                    action: e.action,
                    danger: e.danger,
                    disabled: false,
                })
            })
            .collect();

        z_context_menu(
            &items,
            self.context_menu.x,
            self.context_menu.y,
            ctx.window_size,
            ACT_CLOSE_CONTEXT_MENU,
            t,
        )
        .portal()
    }
}
