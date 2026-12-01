use crate::filmstrip::ThumbFitMode;
use crate::i18n::Language;
use crate::ZViewApp;
use std::path::PathBuf;
use zero_image::{SortBy, SortDirection};
use zero_ui::UiContext;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub dark_theme: bool,
    pub exif_open: bool,
    pub filmstrip_open: bool,
    pub thumb_fit: ThumbFitMode,
    pub checkerboard: bool,
    pub sort_by: SortBy,
    pub sort_dir: SortDirection,
    pub language: Language,
    pub auto_reload: bool,
    pub slideshow_secs: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_theme: true,
            exif_open: true,
            filmstrip_open: false,
            thumb_fit: ThumbFitMode::Fill,
            checkerboard: true,
            sort_by: SortBy::Name,
            sort_dir: SortDirection::Ascending,
            language: Language::En,
            auto_reload: true,
            slideshow_secs: 3,
        }
    }
}

impl AppConfig {
    pub fn to_text(&self) -> String {
        let sort_name = match self.sort_by {
            SortBy::Name => "name",
            SortBy::DateModified => "date",
            SortBy::FileSize => "size",
            SortBy::Extension => "ext",
        };
        let sort_dir = match self.sort_dir {
            SortDirection::Ascending => "asc",
            SortDirection::Descending => "desc",
        };
        format!(
            "dark_theme={}\nexif_open={}\nfilmstrip_open={}\nthumb_fit={}\ncheckerboard={}\nsort_by={}\nsort_dir={}\nlanguage={}\nauto_reload={}\nslideshow_secs={}\n",
            self.dark_theme,
            self.exif_open,
            self.filmstrip_open,
            self.thumb_fit.as_str(),
            self.checkerboard,
            sort_name,
            sort_dir,
            self.language.code(),
            self.auto_reload,
            self.slideshow_secs,
        )
    }

    pub fn from_text(raw: &str) -> Self {
        let mut cfg = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "dark_theme" => cfg.dark_theme = parse_bool(val, cfg.dark_theme),
                "exif_open" => cfg.exif_open = parse_bool(val, cfg.exif_open),
                "filmstrip_open" => cfg.filmstrip_open = parse_bool(val, cfg.filmstrip_open),
                "thumb_fit" => cfg.thumb_fit = ThumbFitMode::from_str_lossy(val),
                "checkerboard" => cfg.checkerboard = parse_bool(val, cfg.checkerboard),
                "sort_by" => {
                    cfg.sort_by = match val {
                        "date" => SortBy::DateModified,
                        "size" => SortBy::FileSize,
                        "ext" => SortBy::Extension,
                        _ => SortBy::Name,
                    };
                }
                "sort_dir" => {
                    cfg.sort_dir = if val == "desc" {
                        SortDirection::Descending
                    } else {
                        SortDirection::Ascending
                    };
                }
                "language" => cfg.language = Language::from_str_lossy(val),
                "auto_reload" => cfg.auto_reload = parse_bool(val, cfg.auto_reload),
                "slideshow_secs" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.slideshow_secs = n.clamp(1, 60);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn config_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("ZView").join("config.cfg"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
                })
                .map(|dir| dir.join("zview").join("config.cfg"))
        }
    }

    pub fn load_from_disk() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(path) {
            Ok(raw) => Self::from_text(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to_disk(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, self.to_text());
    }
}

fn parse_bool(val: &str, fallback: bool) -> bool {
    match val {
        "true" | "1" => true,
        "false" | "0" => false,
        _ => fallback,
    }
}

impl ZViewApp {
    pub fn from_config(initial_path: Option<PathBuf>, cfg: &AppConfig, persist: bool) -> Self {
        let mut app = Self::new(initial_path);
        app.persist_config = persist;
        app.start_dark_theme = cfg.dark_theme;
        app.language = cfg.language;
        app.exif.open = cfg.exif_open;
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
            exif_open: self.exif.open,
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
}
