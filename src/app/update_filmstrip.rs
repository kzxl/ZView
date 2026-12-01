use super::ZViewApp;
use std::path::PathBuf;
use zero_ui::UiContext;

impl ZViewApp {
    pub(crate) fn visible_tile_count(&self, ctx: &UiContext) -> usize {
        ((ctx.window_size.0 - 96.0) / 88.0)
            .floor()
            .clamp(3.0, 24.0) as usize
    }

    pub(crate) fn rebuild_filmstrip_filter(&mut self, ctx: &UiContext) {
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

    pub(crate) fn sync_filmstrip_to_active(&mut self, ctx: &UiContext) {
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

    pub(crate) fn scroll_filmstrip(&mut self, delta: isize, ctx: &UiContext) {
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

    pub(crate) fn request_visible_thumbs(&mut self, ctx: &UiContext) {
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

    pub(crate) fn open_filtered_slot(&mut self, filtered_pos: usize, ctx: &mut UiContext) {
        if let Some(&folder_idx) = self.filmstrip.filtered_indices.get(filtered_pos) {
            self.load_folder_index(folder_idx, ctx);
        }
    }
}
