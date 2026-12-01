use super::command::AppCommand;
use super::state::{ActiveOverlay, CompareSlot, ContextMenuState, RightDrawer};
use super::ZViewApp;
use crate::platform::shell_menu;
use std::sync::Arc;
use zero_image::{SortBy, SortDirection};
use zero_ui::{
    clamp_overlay_pos, clipboard, splitter_size_from_pointer, StatusTone, UiContext, ZTheme,
};

const CONTEXT_MENU_WIDTH: f32 = 248.0;
const CONTEXT_MENU_EST_HEIGHT: f32 = 560.0;

impl ZViewApp {
    pub(crate) fn dispatch_drag(&mut self, cmd: AppCommand, x: f32, ctx: &UiContext) {
        match cmd {
            AppCommand::CompareDrag if self.pro.compare.active => {
                let vp = self.viewport_rect(ctx);
                self.pro.compare.split_ratio = ((x - vp.x) / vp.w.max(1.0)).clamp(0.05, 0.95);
            }
            AppCommand::DrawerSplit => {
                self.drawer_width =
                    splitter_size_from_pointer(ctx.window_size.0 - x, 0.0, 240.0, 520.0);
            }
            _ => {}
        }
    }

    pub fn dispatch(&mut self, cmd: AppCommand, ctx: &mut UiContext) {
        if self.overlay.is_context_menu() {
            self.overlay = ActiveOverlay::None;
        }
        if cmd != AppCommand::ToggleLangSelect {
            self.settings_ui.lang_dropdown_open = false;
        }
        if cmd != AppCommand::FocusFilter && self.filmstrip.filter_input.focused {
            self.filmstrip.filter_input.set_focused(false);
        }

        match cmd {
            AppCommand::CloseOverlay => {
                if self.overlay.is_rename() {
                    self.close_rename_modal(ctx);
                } else {
                    self.overlay = ActiveOverlay::None;
                }
            }
            AppCommand::DismissNotice => self.viewport.status_notice = None,
            AppCommand::OpenFile => {
                if let Some(path) = ctx.open_image_dialog() {
                    self.open_path(&path, ctx);
                }
            }
            AppCommand::PrevImage => self.step_folder(-1, ctx),
            AppCommand::NextImage => self.step_folder(1, ctx),
            AppCommand::ZoomIn => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(1.25, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            AppCommand::ZoomOut => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(0.8, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            AppCommand::ZoomFit => {
                self.viewport.zoom = 1.0;
                self.viewport.pan = (0.0, 0.0);
            }
            AppCommand::ZoomActual => self.zoom_actual_pixels(ctx),
            AppCommand::RotateCw => {
                self.viewport.transform.rotate_cw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            AppCommand::RotateCcw => {
                self.viewport.transform.rotate_ccw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            AppCommand::FlipH => {
                self.viewport.transform.toggle_flip_h();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            AppCommand::FlipV => {
                self.viewport.transform.toggle_flip_v();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            AppCommand::ToggleGrid => {
                let current = self.effective_transform().pixel_grid;
                self.viewport.grid_override = Some(!current);
            }
            AppCommand::ToggleCheckerboard => {
                self.viewport.checkerboard = !self.viewport.checkerboard;
                self.save_config_if_enabled(ctx);
            }
            AppCommand::ToggleFullscreen => ctx.toggle_fullscreen(),
            AppCommand::ToggleExif => self.toggle_drawer(RightDrawer::Exif, ctx),
            AppCommand::ToggleSettings => self.toggle_drawer(RightDrawer::Settings, ctx),
            AppCommand::ToggleTheme => {
                ctx.theme = if ctx.theme.is_dark {
                    ZTheme::clean_light()
                } else {
                    ZTheme::obsidian_dark()
                };
                self.save_config_if_enabled(ctx);
            }
            AppCommand::ToggleInspector => ctx.inspector_enabled = !ctx.inspector_enabled,
            AppCommand::ToggleLangSelect => {
                self.settings_ui.lang_dropdown_open = !self.settings_ui.lang_dropdown_open;
            }
            AppCommand::SetLanguage(lang) => {
                self.language = lang;
                self.settings_ui.lang_dropdown_open = false;
                self.save_config_if_enabled(ctx);
            }
            AppCommand::SetThemeDark(dark) => {
                ctx.theme = if dark {
                    ZTheme::obsidian_dark()
                } else {
                    ZTheme::clean_light()
                };
                self.save_config_if_enabled(ctx);
            }
            AppCommand::SetThumbFit(mode) => {
                self.filmstrip.thumb_fit = mode;
                self.save_config_if_enabled(ctx);
            }
            AppCommand::CopyPath => {
                if let Some(p) = self.viewport.current_path() {
                    clipboard::set_text(&p.to_string_lossy());
                }
            }
            AppCommand::RevealExplorer => {
                if let Some(p) = self.viewport.current_path() {
                    shell_menu::reveal_in_explorer(p);
                }
            }
            AppCommand::ToggleShellMenu => {
                if shell_menu::is_registered() {
                    let _ = shell_menu::unregister();
                } else {
                    let _ = shell_menu::register(None);
                }
                self.settings_ui.shell_registered = shell_menu::is_registered();
            }
            AppCommand::CycleChannel => self.pro.channel = self.pro.channel.cycle(),
            AppCommand::ToggleLoupe => self.pro.loupe_open = !self.pro.loupe_open,
            AppCommand::ToggleCompare => self.toggle_compare(ctx),
            AppCommand::CompareStepLeft if self.pro.compare.active => {
                self.pro.compare.split_ratio = (self.pro.compare.split_ratio - 0.05).clamp(0.05, 0.95);
            }
            AppCommand::CompareStepRight if self.pro.compare.active => {
                self.pro.compare.split_ratio = (self.pro.compare.split_ratio + 0.05).clamp(0.05, 0.95);
            }
            AppCommand::ToggleSlideshow => {
                let next = !self.pro.slideshow.is_active();
                self.pro.slideshow.set_active(next, self.pro.slideshow_secs, ctx);
                let msg = if next {
                    self.tr().notice_slide_on
                } else {
                    self.tr().notice_slide_off
                };
                self.set_notice_tone(msg, StatusTone::Info, ctx);
            }
            AppCommand::SetSlideshowSecs(secs) => {
                self.pro.slideshow_secs = secs;
                let active = self.pro.slideshow.is_active();
                self.pro.slideshow.set_active(active, secs, ctx);
                self.save_config_if_enabled(ctx);
            }
            AppCommand::CycleThumbFit => {
                self.filmstrip.thumb_fit = self.filmstrip.thumb_fit.cycle();
                self.save_config_if_enabled(ctx);
            }
            AppCommand::CycleSort => {
                self.filmstrip.sort_by = match self.filmstrip.sort_by {
                    SortBy::Name => SortBy::DateModified,
                    SortBy::DateModified => SortBy::FileSize,
                    SortBy::FileSize => SortBy::Extension,
                    SortBy::Extension => SortBy::Name,
                };
                self.rescan_current_folder();
                self.save_config_if_enabled(ctx);
            }
            AppCommand::ToggleSortDir => {
                self.filmstrip.sort_dir = match self.filmstrip.sort_dir {
                    SortDirection::Ascending => SortDirection::Descending,
                    SortDirection::Descending => SortDirection::Ascending,
                };
                self.rescan_current_folder();
                self.save_config_if_enabled(ctx);
            }
            AppCommand::FocusFilter => {
                if !self.filmstrip.open {
                    self.filmstrip.open = true;
                    self.sync_filmstrip_to_active(ctx);
                }
                self.filmstrip.filter_input.set_focused(true);
                ctx.set_focus(Some(AppCommand::FocusFilter.to_id()));
            }
            AppCommand::ToggleFilmstrip => {
                self.filmstrip.open = !self.filmstrip.open;
                if self.filmstrip.open {
                    self.sync_filmstrip_to_active(ctx);
                } else {
                    self.filmstrip.filter_input.set_focused(false);
                }
                self.save_config_if_enabled(ctx);
            }
            AppCommand::FilmstripPagePrev => self.scroll_filmstrip(-1, ctx),
            AppCommand::FilmstripPageNext => self.scroll_filmstrip(1, ctx),
            AppCommand::ClearFilter => {
                self.filmstrip.filter_input.clear();
                self.rebuild_filmstrip_filter(ctx);
            }
            AppCommand::OpenFilmstripSlot(pos) => self.open_filtered_slot(pos, ctx),
            AppCommand::CopyImage => self.copy_current_image(ctx),
            AppCommand::PasteImage => self.paste_clipboard_image(ctx),
            AppCommand::DeleteFile => self.delete_current_file(ctx),
            AppCommand::AnimPlayPause => self.viewport.animation.toggle_play(ctx),
            AppCommand::AnimNextFrame => {
                if let Some((h, sz)) = self.viewport.animation.step_frame(1, ctx) {
                    if let Some(ready) = self.viewport.ready_mut() {
                        ready.handle = h;
                        ready.size = sz;
                    }
                }
            }
            AppCommand::AnimPrevFrame => {
                if let Some((h, sz)) = self.viewport.animation.step_frame(-1, ctx) {
                    if let Some(ready) = self.viewport.ready_mut() {
                        ready.handle = h;
                        ready.size = sz;
                    }
                }
            }
            AppCommand::ToggleAutoReload => {
                self.viewport.auto_reload = !self.viewport.auto_reload;
                self.viewport.watcher.set_enabled(self.viewport.auto_reload);
                self.save_config_if_enabled(ctx);
            }
            AppCommand::OpenRename => self.open_rename_modal(ctx),
            AppCommand::CloseRename => self.close_rename_modal(ctx),
            AppCommand::FocusRenameInput => {
                if let Some(r) = self.overlay.rename_mut() {
                    r.input.set_focused(true);
                    ctx.set_focus(Some(AppCommand::FocusRenameInput.to_id()));
                }
            }
            AppCommand::SetRenameMode(mode) => self.switch_rename_mode(mode),
            AppCommand::RenameApply => self.apply_rename(ctx),
            AppCommand::CompareDrag
            | AppCommand::DrawerSplit
            | AppCommand::CompareStepLeft
            | AppCommand::CompareStepRight => {}
        }
    }

    fn toggle_drawer(&mut self, target: RightDrawer, ctx: &mut UiContext) {
        self.right_drawer = if self.right_drawer == target {
            RightDrawer::None
        } else {
            target
        };
        if self.right_drawer == RightDrawer::Exif {
            self.settings_ui.lang_dropdown_open = false;
            self.ensure_histogram_computed();
        } else if self.right_drawer == RightDrawer::Settings {
            self.settings_ui.shell_registered = shell_menu::is_registered();
        } else {
            self.settings_ui.lang_dropdown_open = false;
        }
        self.save_config_if_enabled(ctx);
    }

    pub(crate) fn open_context_menu(&mut self, x: f32, y: f32, ctx: &UiContext) {
        let (cx, cy) = clamp_overlay_pos(
            x,
            y,
            CONTEXT_MENU_WIDTH,
            CONTEXT_MENU_EST_HEIGHT,
            ctx.window_size.0,
            ctx.window_size.1,
        );
        self.overlay = ActiveOverlay::ContextMenu(ContextMenuState {
            x: cx,
            y: cy,
            shell_registered: shell_menu::is_registered(),
        });
    }

    pub(crate) fn toggle_compare(&mut self, ctx: &mut UiContext) {
        if self.pro.compare.active {
            self.pro.compare.active = false;
            if let Some(slot) = self.pro.compare.slot_a.take() {
                ctx.remove_image(slot.handle);
            }
            self.set_notice_tone(self.tr().notice_compare_off, StatusTone::Info, ctx);
            return;
        }
        let Some(ready) = self.viewport.ready() else {
            return;
        };
        let handle_a = ctx.upload_decoded_arc(Arc::clone(&ready.decoded));
        let label = ready.metadata.file_name.clone();
        let size = (ready.decoded.buffer.width, ready.decoded.buffer.height);
        self.pro.compare.slot_a = Some(CompareSlot {
            handle: handle_a,
            size,
            label,
        });
        self.pro.compare.active = true;
        self.pro.compare.split_ratio = 0.5;
        self.set_notice_tone(self.tr().notice_compare_on, StatusTone::Info, ctx);
        if self.viewport.folder_files.len() > 1 {
            self.step_folder(1, ctx);
        }
    }
}
