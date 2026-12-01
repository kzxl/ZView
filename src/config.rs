use crate::filmstrip::ThumbFitMode;
use std::path::PathBuf;
use zero_image::{SortBy, SortDirection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub dark_theme: bool,
    pub exif_open: bool,
    pub filmstrip_open: bool,
    pub thumb_fit: ThumbFitMode,
    pub checkerboard: bool,
    pub sort_by: SortBy,
    pub sort_dir: SortDirection,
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
            "dark_theme={}\nexif_open={}\nfilmstrip_open={}\nthumb_fit={}\ncheckerboard={}\nsort_by={}\nsort_dir={}\n",
            self.dark_theme,
            self.exif_open,
            self.filmstrip_open,
            self.thumb_fit.as_str(),
            self.checkerboard,
            sort_name,
            sort_dir,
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
