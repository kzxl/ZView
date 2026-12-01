use crate::context_menu::{ACT_CYCLE_SORT, ACT_CYCLE_THUMB_FIT, ACT_TOGGLE_SORT_DIR};
use crate::thumbnail_engine::ThumbnailEngine;
use crate::ZViewApp;
use std::path::PathBuf;
use zero_image::{SortBy, SortDirection};
use zero_ui::{
    box_el, col, image_el, row, spacer, text, z_badge, z_button_ghost, z_icon,
    z_text_input_styled, CursorKind, Element, ImageFit, InputStyle, TextInputState, UiContext,
    ZIcon,
};

pub const FILMSTRIP_HEIGHT: f32 = 104.0;
const TILE_SLOT_WIDTH: f32 = 88.0;

pub const ACT_FILTER_INPUT: u64 = 16;
pub const ACT_TOGGLE_FILMSTRIP: u64 = 17;
pub const ACT_FILMSTRIP_PAGE_PREV: u64 = 18;
pub const ACT_FILMSTRIP_PAGE_NEXT: u64 = 19;
pub const ACT_FILTER_CLEAR: u64 = 20;
pub const ACT_FILMSTRIP_BASE: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThumbFitMode {
    #[default]
    Fill,
    Fit,
    Strip,
}

impl ThumbFitMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Fill => Self::Fit,
            Self::Fit => Self::Strip,
            Self::Strip => Self::Fill,
        }
    }

    pub fn localized_label(self, s: &crate::i18n::Strings) -> &'static str {
        match self {
            Self::Fill => s.thumb_fill,
            Self::Fit => s.thumb_fit,
            Self::Strip => s.thumb_strip,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Fill => 0,
            Self::Fit => 1,
            Self::Strip => 2,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::Fit => "fit",
            Self::Strip => "strip",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "fit" => Self::Fit,
            "strip" => Self::Strip,
            _ => Self::Fill,
        }
    }
}

pub struct FilmstripState {
    pub open: bool,
    pub filter_input: TextInputState,
    pub filtered_indices: Vec<usize>,
    pub scroll_offset: usize,
    pub thumb_fit: ThumbFitMode,
    pub sort_by: SortBy,
    pub sort_dir: SortDirection,
    pub thumbs: ThumbnailEngine,
}

impl Default for FilmstripState {
    fn default() -> Self {
        Self {
            open: false,
            filter_input: TextInputState::default(),
            filtered_indices: Vec::new(),
            scroll_offset: 0,
            thumb_fit: ThumbFitMode::Fill,
            sort_by: SortBy::Name,
            sort_dir: SortDirection::Ascending,
            thumbs: ThumbnailEngine::default(),
        }
    }
}

impl ZViewApp {
    pub(super) fn visible_tile_count(&self, ctx: &UiContext) -> usize {
        ((ctx.window_size.0 - 96.0) / TILE_SLOT_WIDTH)
            .floor()
            .clamp(3.0, 24.0) as usize
    }

    pub(super) fn rebuild_filmstrip_filter(&mut self, ctx: &UiContext) {
        let query = self.filmstrip.filter_input.value.trim().to_ascii_lowercase();
        self.filmstrip.filtered_indices.clear();

        for (idx, path) in self.viewport.folder_files.iter().enumerate() {
            if query.is_empty() {
                self.filmstrip.filtered_indices.push(idx);
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().contains(&query) {
                    self.filmstrip.filtered_indices.push(idx);
                }
            }
        }

        self.sync_filmstrip_to_active(ctx);
    }

    pub(super) fn sync_filmstrip_to_active(&mut self, ctx: &UiContext) {
        let total = self.filmstrip.filtered_indices.len();
        if total == 0 {
            self.filmstrip.scroll_offset = 0;
            return;
        }
        let visible = self.visible_tile_count(ctx);
        let max_offset = total.saturating_sub(visible);

        if let Some(pos) = self
            .filmstrip
            .filtered_indices
            .iter()
            .position(|&idx| idx == self.viewport.folder_index)
        {
            if pos < self.filmstrip.scroll_offset {
                self.filmstrip.scroll_offset = pos;
            } else if pos >= self.filmstrip.scroll_offset + visible {
                self.filmstrip.scroll_offset = (pos + 1).saturating_sub(visible);
            }
        }
        self.filmstrip.scroll_offset = self.filmstrip.scroll_offset.min(max_offset);
        self.request_visible_thumbs(ctx);
    }

    pub(super) fn scroll_filmstrip(&mut self, delta: isize, ctx: &UiContext) {
        let total = self.filmstrip.filtered_indices.len();
        if total == 0 {
            return;
        }
        let visible = self.visible_tile_count(ctx);
        let max_offset = total.saturating_sub(visible) as isize;
        let step = (visible / 2).max(1) as isize;
        let next = (self.filmstrip.scroll_offset as isize + delta * step).clamp(0, max_offset);
        self.filmstrip.scroll_offset = next as usize;
        self.request_visible_thumbs(ctx);
    }

    pub(super) fn request_visible_thumbs(&mut self, ctx: &UiContext) {
        if !self.filmstrip.open || self.filmstrip.filtered_indices.is_empty() {
            return;
        }
        let total = self.filmstrip.filtered_indices.len();
        let visible = self.visible_tile_count(ctx);
        let start = self.filmstrip.scroll_offset.min(total.saturating_sub(1));
        let end = (start + visible).min(total);
        let lookahead_start = start.saturating_sub(2);
        let lookahead_end = (end + 2).min(total);

        let mut paths: Vec<PathBuf> = Vec::with_capacity(lookahead_end - lookahead_start);
        for &folder_idx in &self.filmstrip.filtered_indices[lookahead_start..lookahead_end] {
            if let Some(p) = self.viewport.folder_files.get(folder_idx) {
                paths.push(p.clone());
            }
        }
        self.filmstrip.thumbs.request_visible(&paths);
    }

    pub(super) fn open_filtered_slot(&mut self, filtered_pos: usize, ctx: &mut UiContext) {
        if let Some(&folder_idx) = self.filmstrip.filtered_indices.get(filtered_pos) {
            self.load_folder_index(folder_idx, ctx);
        }
    }

    pub(super) fn view_filmstrip(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let total_files = self.viewport.folder_files.len();
        let s = self.tr();
        let matched = self.filmstrip.filtered_indices.len();
        let count_badge = if self.filmstrip.filter_input.value.trim().is_empty() {
            format!("{total_files} {}", s.images_suffix)
        } else {
            format!("{matched}/{total_files} {}", s.matched_suffix)
        };
        let sort_label = match self.filmstrip.sort_by {
            SortBy::Name => s.sort_name,
            SortBy::DateModified => s.sort_date,
            SortBy::FileSize => s.sort_size,
            SortBy::Extension => s.sort_ext,
        };
        let dir_label = match self.filmstrip.sort_dir {
            SortDirection::Ascending => s.sort_asc,
            SortDirection::Descending => s.sort_desc,
        };

        let clear_btn = if !self.filmstrip.filter_input.value.is_empty() {
            Some(
                box_el()
                    .w(18.0)
                    .h(18.0)
                    .rounded(4.0)
                    .items_center()
                    .justify_center()
                    .hover_bg(t.bg_hover)
                    .cursor(CursorKind::Pointer)
                    .on_click(ACT_FILTER_CLEAR)
                    .child(z_icon(ZIcon::Close, 10.0, t.text_muted)),
            )
        } else {
            None
        };

        let header = row()
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .items_center()
            .child(
                z_text_input_styled(
                    &self.filmstrip.filter_input,
                    s.filter_placeholder,
                    ACT_FILTER_INPUT,
                    Some(z_icon(ZIcon::Search, 12.0, t.text_muted)),
                    clear_btn,
                    &InputStyle::standard(t),
                    t,
                )
                .w(220.0),
            )
            .child(z_badge(&count_badge, t.bg_input, t.text_primary))
            .child(z_button_ghost(
                self.filmstrip.thumb_fit.localized_label(s),
                ACT_CYCLE_THUMB_FIT,
                t,
            ))
            .child(z_button_ghost(sort_label, ACT_CYCLE_SORT, t))
            .child(z_button_ghost(dir_label, ACT_TOGGLE_SORT_DIR, t))
            .child(spacer())
            .child(z_button_ghost("<", ACT_FILMSTRIP_PAGE_PREV, t))
            .child(z_button_ghost(">", ACT_FILMSTRIP_PAGE_NEXT, t))
            .child(z_button_ghost(s.close, ACT_TOGGLE_FILMSTRIP, t));

        let rail = self.view_filmstrip_rail(ctx);

        col()
            .w_full()
            .h(FILMSTRIP_HEIGHT)
            .bg(t.bg_card)
            .border_top(1.0, t.border_subtle)
            .child(header)
            .child(rail)
    }

    fn view_filmstrip_rail(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        if self.viewport.folder_files.is_empty() {
            return row()
                .w_full()
                .h(72.0)
                .px(12.0)
                .items_center()
                .justify_center()
                .child(text(s.filmstrip_empty).font_size(12.0).color(t.text_muted));
        }

        if self.filmstrip.filtered_indices.is_empty() {
            let query = self.filmstrip.filter_input.value.trim();
            return row()
                .w_full()
                .h(72.0)
                .px(12.0)
                .gap(10.0)
                .items_center()
                .justify_center()
                .child(
                    text(format!("{} \"{query}\"", s.no_matches_prefix))
                        .font_size(12.0)
                        .color(t.text_secondary),
                )
                .child(z_button_ghost(s.clear_filter, ACT_FILTER_CLEAR, t));
        }

        let total = self.filmstrip.filtered_indices.len();
        let visible = self.visible_tile_count(ctx);
        let start = self.filmstrip.scroll_offset.min(total.saturating_sub(1));
        let end = (start + visible).min(total);

        let mut strip = row().w_full().h(72.0).px(10.0).gap(8.0).items_center();
        for pos in start..end {
            let folder_idx = self.filmstrip.filtered_indices[pos];
            let path = &self.viewport.folder_files[folder_idx];
            let is_active = folder_idx == self.viewport.folder_index;
            let raw_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image");

            let thumb = self.filmstrip.thumbs.peek_handle(path);
            let preview_w = match self.filmstrip.thumb_fit {
                ThumbFitMode::Fill | ThumbFitMode::Fit => 72.0,
                ThumbFitMode::Strip => match thumb {
                    Some((_, (tw, th))) if th > 0 => {
                        (44.0 * (tw as f32 / th as f32)).clamp(36.0, 128.0)
                    }
                    _ => 72.0,
                },
            };
            let tile_w = preview_w + 8.0;
            let fit_mode = match self.filmstrip.thumb_fit {
                ThumbFitMode::Fill => ImageFit::Cover,
                ThumbFitMode::Fit | ThumbFitMode::Strip => ImageFit::ContainTight,
            };

            let preview = if let Some((handle, (tw, th))) = thumb {
                box_el()
                    .w(preview_w)
                    .h(44.0)
                    .clip()
                    .rounded(4.0)
                    .bg(t.bg_primary)
                    .child(image_el(handle, tw, th).fill().rounded(4.0).fit(fit_mode))
            } else {
                box_el()
                    .w(preview_w)
                    .h(44.0)
                    .rounded(4.0)
                    .bg(t.bg_input)
                    .border(1.0, t.border_subtle)
            };

            let tile_bg = if is_active { t.bg_input } else { t.bg_card };
            let (bw, bc) = if is_active {
                (2.0, t.primary_accent)
            } else {
                (1.0, t.border_subtle)
            };

            let tile = col()
                .w(tile_w)
                .h(66.0)
                .p(3.0)
                .gap(2.0)
                .rounded(6.0)
                .bg(tile_bg)
                .border(bw, bc)
                .hover_border(t.primary_accent)
                .items_center()
                .on_click(ACT_FILMSTRIP_BASE + pos as u64)
                .child(preview)
                .child(
                    text(raw_name)
                        .w_full()
                        .font_size(10.0)
                        .mono()
                        .text_center()
                        .truncate()
                        .color(if is_active {
                            t.primary_accent
                        } else {
                            t.text_secondary
                        }),
                );
            strip = strip.child(tile);
        }
        strip
    }
}
