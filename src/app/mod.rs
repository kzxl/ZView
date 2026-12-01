pub mod command;
pub mod keybindings;
pub mod state;
mod update;
mod update_filmstrip;
mod update_media;
mod update_ops;

use crate::engine::forensics::{
    compute_actual_pixels_zoom, compute_effective_transform, compute_viewport_rect,
    compute_zoom_at_cursor, sample_pixel_probe,
};
use crate::platform::config::AppConfig;
use crate::platform::i18n::{self, Language, Strings};
use command::AppCommand;
use keybindings::map_key_to_command;
use state::{
    ActiveOverlay, FilmstripState, ProSuiteState, RightDrawer, SettingsUiState, ViewportState,
};
use std::path::PathBuf;
use zero_ui::{
    AppEvent, ChannelMode, Element, ImageTransform, Rect, UiContext, ZApplication, ZTheme,
};

pub struct ZViewApp {
    pub initial_path: Option<PathBuf>,
    pub persist_config: bool,
    pub start_dark_theme: bool,
    pub language: Language,
    pub drawer_width: f32,
    pub right_drawer: RightDrawer,
    pub overlay: ActiveOverlay,
    pub settings_ui: SettingsUiState,
    pub viewport: ViewportState,
    pub filmstrip: FilmstripState,
    pub pro: ProSuiteState,
}

impl ZViewApp {
    pub fn new(initial_path: Option<PathBuf>) -> Self {
        let viewport = ViewportState::default();
        let mut filmstrip = FilmstripState::default();
        filmstrip.thumbs.attach_ram_cache(viewport.pipeline.cache_arc());
        filmstrip
            .thumbs
            .attach_zext_host(viewport.pipeline.zext_host_arc());
        Self {
            initial_path,
            persist_config: false,
            start_dark_theme: true,
            language: Language::default(),
            drawer_width: 310.0,
            right_drawer: RightDrawer::default(),
            overlay: ActiveOverlay::None,
            settings_ui: SettingsUiState::default(),
            viewport,
            filmstrip,
            pro: ProSuiteState::default(),
        }
    }

    pub fn from_config(initial_path: Option<PathBuf>, cfg: &AppConfig, persist: bool) -> Self {
        let mut app = Self::new(initial_path);
        app.persist_config = persist;
        app.start_dark_theme = cfg.dark_theme;
        app.language = cfg.language;
        app.right_drawer = if cfg.exif_open {
            RightDrawer::Exif
        } else {
            RightDrawer::None
        };
        app.filmstrip.open = cfg.filmstrip_open;
        app.filmstrip.thumb_fit = cfg.thumb_fit;
        app.filmstrip.sort_by = cfg.sort_by;
        app.filmstrip.sort_dir = cfg.sort_dir;
        app.viewport.checkerboard = cfg.checkerboard;
        app.viewport.auto_reload = cfg.auto_reload;
        app.pro.slideshow_secs = cfg.slideshow_secs.clamp(1, 60);
        app
    }

    pub fn snapshot_config(&self, ctx: &UiContext) -> AppConfig {
        AppConfig {
            dark_theme: ctx.theme.is_dark,
            exif_open: self.right_drawer == RightDrawer::Exif,
            filmstrip_open: self.filmstrip.open,
            thumb_fit: self.filmstrip.thumb_fit,
            checkerboard: self.viewport.checkerboard,
            sort_by: self.filmstrip.sort_by,
            sort_dir: self.filmstrip.sort_dir,
            language: self.language,
            auto_reload: self.viewport.auto_reload,
            slideshow_secs: self.pro.slideshow_secs,
        }
    }

    pub(crate) fn save_config_if_enabled(&self, ctx: &UiContext) {
        if self.persist_config {
            self.snapshot_config(ctx).save_to_disk();
        }
    }

    pub fn tr(&self) -> &'static Strings {
        i18n::strings(self.language)
    }

    pub fn viewport_rect(&self, ctx: &UiContext) -> Rect {
        compute_viewport_rect(
            ctx.window_size,
            self.right_drawer.is_open(),
            self.drawer_width,
            self.filmstrip.open,
        )
    }

    pub fn effective_transform(&self) -> ImageTransform {
        compute_effective_transform(
            self.viewport.transform,
            self.viewport.zoom,
            self.viewport.grid_override,
            self.viewport.checkerboard,
            self.pro.channel,
        )
    }

    pub fn channel_label(&self) -> &'static str {
        let s = self.tr();
        match self.pro.channel {
            ChannelMode::Rgba => s.channel_rgba,
            ChannelMode::Red => s.channel_r,
            ChannelMode::Green => s.channel_g,
            ChannelMode::Blue => s.channel_b,
            ChannelMode::Alpha => s.channel_a,
            ChannelMode::Luma => s.channel_luma,
        }
    }

    pub(crate) fn update_pixel_probe(&mut self, mx: f32, my: f32, ctx: &UiContext) {
        let vp = self.viewport_rect(ctx);
        self.viewport.pixel_probe = self.viewport.current_decoded().and_then(|decoded| {
            sample_pixel_probe(
                &decoded.buffer,
                self.viewport.transform,
                vp,
                self.viewport.zoom,
                self.viewport.pan,
                mx,
                my,
            )
        });
    }

    pub(crate) fn zoom_at_cursor(&mut self, factor: f32, mx: f32, my: f32, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        let (z, p) =
            compute_zoom_at_cursor(rect, self.viewport.zoom, self.viewport.pan, factor, mx, my);
        self.viewport.zoom = z;
        self.viewport.pan = p;
    }

    pub(crate) fn zoom_actual_pixels(&mut self, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        self.viewport.zoom =
            compute_actual_pixels_zoom(rect, self.viewport.transform, self.viewport.image_size());
        self.viewport.pan = (0.0, 0.0);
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
        self.viewport.watcher.set_enabled(self.viewport.auto_reload);
        self.viewport.animation.attach_waker(waker.clone());
        self.filmstrip.thumbs.attach_waker(waker);
        if let Some(path) = self.initial_path.clone() {
            self.open_path(&path, ctx);
        }
    }

    fn update(&mut self, event: AppEvent, ctx: &mut UiContext) {
        if self.overlay.is_rename() && self.handle_rename_event(&event, ctx) {
            return;
        }
        if self.filmstrip.filter_input.focused {
            match &event {
                AppEvent::KeyPress(zero_ui::KeyCode::Escape) => {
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
            AppEvent::Click(id) => {
                if let Some(cmd) = AppCommand::from_id(id) {
                    self.dispatch(cmd, ctx);
                }
            }
            AppEvent::RightClick { x, y, .. } => self.open_context_menu(x, y, ctx),
            AppEvent::DoubleClick { action: None, .. } => {
                if (self.viewport.zoom - 1.0).abs() < 0.05 {
                    self.dispatch(AppCommand::ZoomActual, ctx);
                } else {
                    self.dispatch(AppCommand::ZoomFit, ctx);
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
            AppEvent::PointerDrag { action, x, .. } => {
                if let Some(cmd) = AppCommand::from_id(action) {
                    self.dispatch_drag(cmd, x, ctx);
                }
            }
            AppEvent::KeyPress(key) => {
                if let Some(cmd) = map_key_to_command(key, ctx.modifiers, self, ctx) {
                    self.dispatch(cmd, ctx);
                }
            }
            AppEvent::Wake | AppEvent::Tick { .. } | AppEvent::FrameRendered { .. } => {
                self.poll_async_results(ctx);
            }
            AppEvent::DoubleClick { .. }
            | AppEvent::PointerDown { .. }
            | AppEvent::PointerUp { .. }
            | AppEvent::TextInput(_)
            | AppEvent::ImePreedit { .. }
            | AppEvent::ImeCommit(_)
            | AppEvent::ScaleFactorChanged(_)
            | AppEvent::ThemeChanged { .. } => {}
        }
    }

    fn view(&self, ctx: &UiContext) -> Element {
        crate::ui::view_app(self, ctx)
    }
}
