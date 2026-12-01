mod animation_player;
mod config;
mod context_menu;
mod exif_drawer;
mod file_watcher;
mod filmstrip;
mod forensics;
mod gpu_cache;
mod i18n;
mod i18n_locales;
mod image_pipeline;
mod media_ops;
mod settings_drawer;
mod shell_menu;
mod statusbar;
mod thumbnail_engine;
mod titlebar;
mod toolbar;
mod viewport;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_i18n;
#[cfg(test)]
mod tests_media;

use config::AppConfig;
use context_menu::{
    ACT_CLOSE_CONTEXT_MENU, ACT_COPY_PATH, ACT_CYCLE_SORT, ACT_CYCLE_THUMB_FIT,
    ACT_REVEAL_EXPLORER, ACT_TOGGLE_CHECKERBOARD, ACT_TOGGLE_FULLSCREEN, ACT_TOGGLE_SHELL_MENU,
    ACT_TOGGLE_SORT_DIR,
};
use filmstrip::{
    ACT_FILMSTRIP_BASE, ACT_FILMSTRIP_PAGE_NEXT, ACT_FILMSTRIP_PAGE_PREV, ACT_FILTER_CLEAR,
    ACT_FILTER_INPUT, ACT_TOGGLE_FILMSTRIP,
};
use std::path::PathBuf;
use zero_image::{SortBy, SortDirection};
use zero_ui::{
    clipboard, col, row, run, run_headless_smoke_test, AppEvent, Element, KeyCode, UiContext,
    ZApplication, ZTheme,
};

pub const ACT_OPEN_FILE: u64 = 1;
pub const ACT_PREV_IMG: u64 = 2;
pub const ACT_NEXT_IMG: u64 = 3;
pub const ACT_ZOOM_IN: u64 = 4;
pub const ACT_ZOOM_OUT: u64 = 5;
pub const ACT_ZOOM_FIT: u64 = 6;
pub const ACT_ZOOM_100: u64 = 7;
pub const ACT_TOGGLE_EXIF: u64 = 8;
pub const ACT_TOGGLE_THEME: u64 = 9;
pub const ACT_TOGGLE_INSPECTOR: u64 = 10;
pub const ACT_ROTATE_CW: u64 = 11;
pub const ACT_ROTATE_CCW: u64 = 12;
pub const ACT_FLIP_H: u64 = 13;
pub const ACT_FLIP_V: u64 = 14;
pub const ACT_TOGGLE_GRID: u64 = 15;

pub struct ZViewApp {
    pub initial_path: Option<PathBuf>,
    pub persist_config: bool,
    pub start_dark_theme: bool,
    pub language: i18n::Language,
    pub viewport: viewport::ViewportState,
    pub exif: exif_drawer::ExifDrawerState,
    pub settings: settings_drawer::SettingsDrawerState,
    pub filmstrip: filmstrip::FilmstripState,
    pub context_menu: context_menu::ContextMenuState,
}

impl ZViewApp {
    pub fn new(initial_path: Option<PathBuf>) -> Self {
        Self {
            initial_path,
            persist_config: false,
            start_dark_theme: true,
            language: i18n::Language::default(),
            viewport: viewport::ViewportState::default(),
            exif: exif_drawer::ExifDrawerState::default(),
            settings: settings_drawer::SettingsDrawerState::default(),
            filmstrip: filmstrip::FilmstripState::default(),
            context_menu: context_menu::ContextMenuState::default(),
        }
    }

    pub(crate) fn tr(&self) -> &'static i18n::Strings {
        i18n::strings(self.language)
    }

    pub(crate) fn save_config_if_enabled(&self, ctx: &UiContext) {
        if self.persist_config {
            self.snapshot_config(ctx).save_to_disk();
        }
    }

    fn handle_action(&mut self, action: u64, ctx: &mut UiContext) {
        self.context_menu.open = false;
        if action != settings_drawer::ACT_TOGGLE_LANG_SELECT {
            self.settings.lang_dropdown_open = false;
        }
        if action != ACT_FILTER_INPUT && self.filmstrip.filter_input.focused {
            self.filmstrip.filter_input.set_focused(false);
        }
        if action >= ACT_FILMSTRIP_BASE {
            self.open_filtered_slot((action - ACT_FILMSTRIP_BASE) as usize, ctx);
            return;
        }
        if self.handle_settings_action(action, ctx) || self.handle_media_action(action, ctx) {
            return;
        }
        match action {
            ACT_CLOSE_CONTEXT_MENU => {}
            ACT_OPEN_FILE => {
                if let Some(path) = ctx.open_image_dialog() {
                    self.open_path(&path, ctx);
                }
            }
            ACT_PREV_IMG => self.step_folder(-1, ctx),
            ACT_NEXT_IMG => self.step_folder(1, ctx),
            ACT_ZOOM_IN => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(1.25, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            ACT_ZOOM_OUT => {
                let rect = self.viewport_rect(ctx);
                self.zoom_at_cursor(0.8, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, ctx);
            }
            ACT_ZOOM_FIT => {
                self.viewport.zoom = 1.0;
                self.viewport.pan = (0.0, 0.0);
            }
            ACT_ZOOM_100 => self.zoom_actual_pixels(ctx),
            ACT_TOGGLE_EXIF => {
                self.exif.open = !self.exif.open;
                if self.exif.open {
                    self.settings.open = false;
                    self.settings.lang_dropdown_open = false;
                    self.ensure_histogram_computed();
                }
                self.save_config_if_enabled(ctx);
            }
            ACT_TOGGLE_THEME => {
                ctx.theme = if ctx.theme.is_dark {
                    ZTheme::clean_light()
                } else {
                    ZTheme::obsidian_dark()
                };
                self.save_config_if_enabled(ctx);
            }
            ACT_TOGGLE_INSPECTOR => ctx.inspector_enabled = !ctx.inspector_enabled,
            ACT_ROTATE_CW => {
                self.viewport.transform.rotate_cw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_ROTATE_CCW => {
                self.viewport.transform.rotate_ccw();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_FLIP_H => {
                self.viewport.transform.toggle_flip_h();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_FLIP_V => {
                self.viewport.transform.toggle_flip_v();
                self.update_pixel_probe(ctx.cursor_pos.0, ctx.cursor_pos.1, ctx);
            }
            ACT_TOGGLE_GRID => {
                let current = self.effective_transform().pixel_grid;
                self.viewport.grid_override = Some(!current);
            }
            ACT_TOGGLE_CHECKERBOARD => {
                self.viewport.checkerboard = !self.viewport.checkerboard;
                self.save_config_if_enabled(ctx);
            }
            ACT_TOGGLE_FULLSCREEN => ctx.toggle_fullscreen(),
            ACT_COPY_PATH => {
                if let Some(ref p) = self.viewport.current_path {
                    clipboard::set_text(&p.to_string_lossy());
                }
            }
            ACT_REVEAL_EXPLORER => {
                if let Some(ref p) = self.viewport.current_path {
                    shell_menu::reveal_in_explorer(p);
                }
            }
            ACT_TOGGLE_SHELL_MENU => {
                if shell_menu::is_registered() {
                    let _ = shell_menu::unregister();
                } else {
                    let _ = shell_menu::register(None);
                }
                let reg = shell_menu::is_registered();
                self.context_menu.shell_registered = reg;
                self.settings.shell_registered = reg;
            }
            ACT_CYCLE_THUMB_FIT => {
                self.filmstrip.thumb_fit = self.filmstrip.thumb_fit.cycle();
                self.save_config_if_enabled(ctx);
            }
            ACT_CYCLE_SORT => {
                self.filmstrip.sort_by = match self.filmstrip.sort_by {
                    SortBy::Name => SortBy::DateModified,
                    SortBy::DateModified => SortBy::FileSize,
                    SortBy::FileSize => SortBy::Extension,
                    SortBy::Extension => SortBy::Name,
                };
                self.rescan_current_folder();
                self.save_config_if_enabled(ctx);
            }
            ACT_TOGGLE_SORT_DIR => {
                self.filmstrip.sort_dir = match self.filmstrip.sort_dir {
                    SortDirection::Ascending => SortDirection::Descending,
                    SortDirection::Descending => SortDirection::Ascending,
                };
                self.rescan_current_folder();
                self.save_config_if_enabled(ctx);
            }
            ACT_FILTER_INPUT => {
                self.filmstrip.filter_input.set_focused(true);
                ctx.set_focus(Some(ACT_FILTER_INPUT));
            }
            ACT_TOGGLE_FILMSTRIP => {
                self.filmstrip.open = !self.filmstrip.open;
                if self.filmstrip.open {
                    self.sync_filmstrip_to_active(ctx);
                } else {
                    self.filmstrip.filter_input.set_focused(false);
                }
                self.save_config_if_enabled(ctx);
            }
            ACT_FILMSTRIP_PAGE_PREV => self.scroll_filmstrip(-1, ctx),
            ACT_FILMSTRIP_PAGE_NEXT => self.scroll_filmstrip(1, ctx),
            ACT_FILTER_CLEAR => {
                self.filmstrip.filter_input.clear();
                self.rebuild_filmstrip_filter(ctx);
            }
            _ => {}
        }
    }
}

impl ZApplication for ZViewApp {
    fn on_init(&mut self, ctx: &mut UiContext) {
        ctx.theme = if self.start_dark_theme {
            ZTheme::obsidian_dark()
        } else {
            ZTheme::clean_light()
        };
        ctx.set_track_mouse_move(true);
        let waker = ctx.waker();
        self.viewport.pipeline.attach_waker(waker.clone());
        self.viewport.watcher.attach_waker(waker.clone());
        self.viewport
            .watcher
            .set_enabled(self.viewport.auto_reload);
        self.viewport.animation.attach_waker(waker.clone());
        self.filmstrip.thumbs.attach_waker(waker);
        if let Some(path) = self.initial_path.clone() {
            self.open_path(&path, ctx);
        }
    }

    fn update(&mut self, event: AppEvent, ctx: &mut UiContext) {
        if self.filmstrip.filter_input.focused {
            match &event {
                AppEvent::KeyPress(KeyCode::Escape) => {
                    self.filmstrip.filter_input.set_focused(false);
                    ctx.set_focus(None);
                    return;
                }
                AppEvent::KeyPress(_)
                | AppEvent::TextInput(_)
                | AppEvent::ImePreedit { .. }
                | AppEvent::ImeCommit(_) => {
                    if self
                        .filmstrip
                        .filter_input
                        .handle_event(&event, ctx.modifiers)
                    {
                        self.rebuild_filmstrip_filter(ctx);
                    }
                    return;
                }
                _ => {}
            }
        }

        match event {
            AppEvent::Click(id) => self.handle_action(id, ctx),
            AppEvent::RightClick { x, y, .. } => self.open_context_menu(x, y, ctx),
            AppEvent::DoubleClick { action: None, .. } => {
                if (self.viewport.zoom - 1.0).abs() < 0.05 {
                    self.handle_action(ACT_ZOOM_100, ctx);
                } else {
                    self.handle_action(ACT_ZOOM_FIT, ctx);
                }
            }
            AppEvent::DroppedFile(path) => self.open_path(&path, ctx),
            AppEvent::MouseWheel { delta_y, x, y } => {
                if delta_y > 0.0 {
                    self.zoom_at_cursor(1.15, x, y, ctx);
                } else if delta_y < 0.0 {
                    self.zoom_at_cursor(0.87, x, y, ctx);
                }
                self.update_pixel_probe(x, y, ctx);
            }
            AppEvent::MouseDrag { dx, dy } => {
                self.viewport.pan.0 += dx;
                self.viewport.pan.1 += dy;
            }
            AppEvent::MouseMove { x, y } => self.update_pixel_probe(x, y, ctx),
            AppEvent::KeyPress(key) => match key {
                KeyCode::ArrowRight | KeyCode::Space => self.step_folder(1, ctx),
                KeyCode::ArrowLeft | KeyCode::Backspace => self.step_folder(-1, ctx),
                KeyCode::KeyC if ctx.modifiers.ctrl && ctx.modifiers.shift => {
                    self.handle_action(ACT_COPY_PATH, ctx);
                }
                KeyCode::KeyC if ctx.modifiers.ctrl => {
                    self.handle_action(media_ops::ACT_COPY_IMAGE, ctx);
                }
                KeyCode::KeyV if ctx.modifiers.ctrl => {
                    self.handle_action(media_ops::ACT_PASTE_IMAGE, ctx);
                }
                KeyCode::Delete => self.handle_action(media_ops::ACT_DELETE_FILE, ctx),
                KeyCode::KeyP => self.handle_action(media_ops::ACT_ANIM_PLAY_PAUSE, ctx),
                KeyCode::Period => self.handle_action(media_ops::ACT_ANIM_NEXT_FRAME, ctx),
                KeyCode::Comma => self.handle_action(media_ops::ACT_ANIM_PREV_FRAME, ctx),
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
                    if self.context_menu.open {
                        self.context_menu.open = false;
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
            },
            AppEvent::Wake | AppEvent::FrameRendered { .. } => self.poll_async_results(ctx),
            AppEvent::DoubleClick { .. }
            | AppEvent::PointerDown { .. }
            | AppEvent::PointerDrag { .. }
            | AppEvent::PointerUp { .. }
            | AppEvent::TextInput(_)
            | AppEvent::ImePreedit { .. }
            | AppEvent::ImeCommit(_) => {}
        }
    }

    fn view(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        col()
            .fill()
            .bg(t.bg_primary)
            .child(self.view_titlebar(ctx))
            .child(self.view_toolbar(ctx))
            .child(
                row()
                    .flex_1()
                    .w_full()
                    .child(self.view_viewport(ctx))
                    .when(self.exif.open, |r| r.child(self.view_exif_drawer(ctx)))
                    .when(self.settings.open, |r| {
                        r.child(self.view_settings_drawer(ctx))
                    }),
            )
            .when(self.filmstrip.open, |c| c.child(self.view_filmstrip(ctx)))
            .child(self.view_statusbar(ctx))
            .when(self.context_menu.open, |c| {
                c.child(self.view_context_menu(ctx))
            })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = shell_menu::handle_cli_flags(&args) {
        if code != 0 {
            std::process::exit(code);
        }
        return;
    }

    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    let path_arg = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);

    if smoke_test {
        let mut app = ZViewApp::new(path_arg.clone());
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        if let Some(ref p) = path_arg {
            app.open_path(p, &mut ctx);
            app.wait_for_pending_work(&mut ctx);
        }
        app.exif.open = true;
        app.ensure_histogram_computed();
        let (nodes, quads, texts, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        println!(
            "zview smoke-test OK: nodes={nodes}, quads={quads}, texts={texts}, images={imgs}, loaded={}",
            app.viewport.image_handle.is_some()
        );
        assert!(nodes > 10 && quads > 3 && texts > 3);
        return;
    }

    let cfg = AppConfig::load_from_disk();
    let app = ZViewApp::from_config(path_arg, &cfg, true);
    if let Err(e) = run("ZView — ZeroUI Rust GPU", 1280, 800, app) {
        eprintln!("Failed to launch zview: {e}");
        std::process::exit(1);
    }
}
