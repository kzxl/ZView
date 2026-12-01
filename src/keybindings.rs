use crate::context_menu::{
    ACT_COPY_PATH, ACT_TOGGLE_CHECKERBOARD, ACT_TOGGLE_FULLSCREEN,
};
use crate::filmstrip::{ACT_FILTER_INPUT, ACT_TOGGLE_FILMSTRIP};
use crate::{
    media_ops, pro_suite, rename_modal, settings_drawer, ZViewApp, ACT_FLIP_H, ACT_FLIP_V,
    ACT_TOGGLE_EXIF, ACT_TOGGLE_GRID, ACT_TOGGLE_THEME, ACT_ROTATE_CCW, ACT_ROTATE_CW,
    ACT_ZOOM_100, ACT_ZOOM_FIT, ACT_ZOOM_IN, ACT_ZOOM_OUT,
};
use zero_ui::{KeyCode, UiContext};

impl ZViewApp {
    pub(crate) fn handle_key_press(&mut self, key: KeyCode, ctx: &mut UiContext) {
        match key {
            KeyCode::ArrowRight | KeyCode::Space => self.step_folder(1, ctx),
            KeyCode::ArrowLeft | KeyCode::Backspace => self.step_folder(-1, ctx),
            KeyCode::KeyC if ctx.modifiers.ctrl && ctx.modifiers.shift => {
                self.handle_action(ACT_COPY_PATH, ctx);
            }
            KeyCode::KeyC if ctx.modifiers.ctrl => {
                self.handle_action(media_ops::ACT_COPY_IMAGE, ctx);
            }
            KeyCode::KeyC => self.handle_action(pro_suite::ACT_CYCLE_CHANNEL, ctx),
            KeyCode::KeyV if ctx.modifiers.ctrl => {
                self.handle_action(media_ops::ACT_PASTE_IMAGE, ctx);
            }
            KeyCode::Delete => self.handle_action(media_ops::ACT_DELETE_FILE, ctx),
            KeyCode::KeyP => self.handle_action(media_ops::ACT_ANIM_PLAY_PAUSE, ctx),
            KeyCode::Period => self.handle_action(media_ops::ACT_ANIM_NEXT_FRAME, ctx),
            KeyCode::Comma => self.handle_action(media_ops::ACT_ANIM_PREV_FRAME, ctx),
            KeyCode::KeyZ => self.handle_action(pro_suite::ACT_TOGGLE_LOUPE, ctx),
            KeyCode::KeyX => self.handle_action(pro_suite::ACT_TOGGLE_COMPARE, ctx),
            KeyCode::BracketLeft => self.handle_action(pro_suite::ACT_COMPARE_LEFT, ctx),
            KeyCode::BracketRight => self.handle_action(pro_suite::ACT_COMPARE_RIGHT, ctx),
            KeyCode::F5 => self.handle_action(pro_suite::ACT_TOGGLE_SLIDESHOW, ctx),
            KeyCode::F2 => self.handle_action(rename_modal::ACT_OPEN_RENAME, ctx),
            KeyCode::KeyF if ctx.modifiers.ctrl => {
                self.filmstrip.open = true;
                self.sync_filmstrip_to_active(ctx);
                self.filmstrip.filter_input.set_focused(true);
                ctx.set_focus(Some(ACT_FILTER_INPUT));
            }
            KeyCode::Slash => {
                self.filmstrip.open = true;
                self.sync_filmstrip_to_active(ctx);
                self.filmstrip.filter_input.set_focused(true);
                ctx.set_focus(Some(ACT_FILTER_INPUT));
            }
            KeyCode::KeyF | KeyCode::Digit0 => self.handle_action(ACT_ZOOM_FIT, ctx),
            KeyCode::Digit1 => self.handle_action(ACT_ZOOM_100, ctx),
            KeyCode::KeyA => self.handle_action(ACT_TOGGLE_CHECKERBOARD, ctx),
            KeyCode::KeyB => self.handle_action(ACT_TOGGLE_FILMSTRIP, ctx),
            KeyCode::KeyI => self.handle_action(ACT_TOGGLE_EXIF, ctx),
            KeyCode::KeyS => self.handle_action(settings_drawer::ACT_TOGGLE_SETTINGS, ctx),
            KeyCode::KeyT => self.handle_action(ACT_TOGGLE_THEME, ctx),
            KeyCode::KeyR => self.handle_action(ACT_ROTATE_CW, ctx),
            KeyCode::KeyL => self.handle_action(ACT_ROTATE_CCW, ctx),
            KeyCode::KeyH => self.handle_action(ACT_FLIP_H, ctx),
            KeyCode::KeyV => self.handle_action(ACT_FLIP_V, ctx),
            KeyCode::KeyG => self.handle_action(ACT_TOGGLE_GRID, ctx),
            KeyCode::F11 => self.handle_action(ACT_TOGGLE_FULLSCREEN, ctx),
            KeyCode::Equal => self.handle_action(ACT_ZOOM_IN, ctx),
            KeyCode::Minus => self.handle_action(ACT_ZOOM_OUT, ctx),
            KeyCode::Escape => {
                if self.rename.open {
                    self.close_rename_modal(ctx);
                } else if self.context_menu.open {
                    self.context_menu.open = false;
                } else if self.pro.slideshow.is_active() {
                    self.pro
                        .slideshow
                        .set_active(false, self.pro.slideshow_secs, ctx);
                    self.set_notice(self.tr().notice_slide_off, ctx);
                } else if self.pro.compare.active {
                    self.toggle_compare(ctx);
                } else if self.settings.open {
                    self.settings.open = false;
                    self.settings.lang_dropdown_open = false;
                } else if ctx.fullscreen {
                    ctx.set_fullscreen(false);
                } else if self.filmstrip.open {
                    self.filmstrip.open = false;
                }
            }
            _ => {}
        }
    }
}
