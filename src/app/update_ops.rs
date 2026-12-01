use super::command::AppCommand;
use super::state::{ActiveOverlay, LoadedImage, RenameModalState, RenameMode, RightDrawer, ViewportContent};
use super::ZViewApp;
use crate::engine::gpu_cache::LoadSource;
use crate::engine::rename_ops::{build_batch_plan, build_single_target, execute_two_phase_rename};
use crate::platform::shell_menu;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use zero_image::{DecodedImage, ImageMetadata, PixelBuffer};
use zero_ui::{clipboard, AppEvent, KeyCode, StatusTone, TextInputState, UiContext};

impl ZViewApp {
    pub(crate) fn copy_current_image(&mut self, ctx: &mut UiContext) {
        let s = self.tr();
        let Some(decoded) = self.viewport.current_decoded() else {
            return;
        };
        let buf = &decoded.buffer;
        if clipboard::set_image_bgra(buf.width, buf.height, &buf.bgra_pixels) {
            self.set_notice_tone(s.notice_copied_image, StatusTone::Success, ctx);
        } else {
            self.set_notice_tone(s.notice_copy_failed, StatusTone::Danger, ctx);
        }
    }

    pub(crate) fn paste_clipboard_image(&mut self, ctx: &mut UiContext) {
        if let Some((w, h, bgra)) = clipboard::get_image_bgra() {
            self.load_clipboard_buffer(w, h, bgra, ctx);
        } else {
            let msg = self.tr().notice_clipboard_empty;
            self.set_notice_tone(msg, StatusTone::Info, ctx);
        }
    }

    pub fn load_clipboard_buffer(&mut self, w: u32, h: u32, bgra: Vec<u8>, ctx: &mut UiContext) {
        let s = self.tr();
        self.viewport.watcher.clear();
        self.viewport.animation.clear(ctx);
        self.viewport.pending_load = None;
        self.viewport.pending_load_started = None;
        self.viewport.clear_pending_preview(ctx);

        let byte_len = bgra.len();
        let meta = ImageMetadata {
            file_name: format!("{} ({w}x{h})", s.clipboard_title),
            pixel_width: w,
            pixel_height: h,
            color_format: "Bgra32".to_string(),
            bits_per_pixel: 32,
            decode_engine_info: "Win32 CF_DIB".to_string(),
            decode_latency_ms: 0.0,
            file_size_bytes: byte_len as u64,
            file_size_formatted: format_byte_size(byte_len),
            aspect_ratio: format_aspect(w, h),
            ..Default::default()
        };

        let decoded = Arc::new(DecodedImage {
            buffer: PixelBuffer {
                width: w,
                height: h,
                stride: w * 4,
                bgra_pixels: bgra,
            },
            metadata: meta.clone(),
            histogram: None,
        });
        let handle = ctx.upload_decoded_arc(Arc::clone(&decoded));
        self.viewport.zoom = 1.0;
        self.viewport.pan = (0.0, 0.0);
        self.viewport.transform.reset();
        self.viewport.pixel_probe = None;
        ctx.set_title(format!("{} — ZView Rust", s.clipboard_title));

        let ready = LoadedImage {
            handle,
            size: (w, h),
            path: None,
            decoded,
            metadata: meta,
            histogram: None,
            load_source: LoadSource::Decoded,
            load_ms: 0.0,
            ephemeral: true,
        };
        self.viewport
            .replace_content(ViewportContent::Ready(Box::new(ready)), ctx);
        if self.right_drawer == RightDrawer::Exif {
            self.ensure_histogram_computed();
        }
        self.set_notice_tone(s.notice_pasted_image, StatusTone::Success, ctx);
    }

    pub(crate) fn remove_path_from_folder(&mut self, path: &Path, ctx: &mut UiContext) {
        self.viewport.pipeline.evict(path);
        self.viewport.gpu_cache.remove(path, ctx);
        self.filmstrip.thumbs.evict(path, ctx);

        let pos = self.viewport.folder_files.iter().position(|p| p == path);
        if let Some(i) = pos {
            self.viewport.folder_files.remove(i);
        }
        self.rebuild_filmstrip_filter(ctx);

        if self.viewport.folder_files.is_empty() {
            self.viewport.watcher.clear();
            self.viewport.animation.clear(ctx);
            self.viewport.pixel_probe = None;
            self.viewport.pending_load = None;
            self.viewport.pending_load_started = None;
            self.viewport.clear_pending_preview(ctx);
            self.viewport.replace_content(ViewportContent::Empty, ctx);
            ctx.set_title(self.tr().app_idle_title.to_string());
        } else {
            let next = pos.unwrap_or(0).min(self.viewport.folder_files.len() - 1);
            self.load_folder_index(next, ctx);
        }
    }

    pub(crate) fn rescan_current_folder(&mut self) {
        if let Some(dir) = self.viewport.current_dir.clone() {
            let target = self
                .viewport
                .current_path()
                .map(Path::to_path_buf)
                .unwrap_or_default();
            self.viewport.dir_scan_pending = true;
            self.filmstrip.thumbs.invalidate_pending();
            self.viewport.active_dir_gen = self.viewport.pipeline.request_dir_scan(
                dir,
                target,
                self.filmstrip.sort_by,
                self.filmstrip.sort_dir,
            );
        }
    }

    pub(crate) fn reload_current_preserving_view(&mut self, ctx: &mut UiContext) {
        let Some(path) = self.viewport.current_path().map(Path::to_path_buf) else {
            return;
        };
        self.viewport.pipeline.evict(&path);
        self.viewport.gpu_cache.remove(&path, ctx);
        self.filmstrip.thumbs.evict(&path, ctx);
        self.viewport.preserve_view_on_reload = true;
        let gen = self
            .viewport
            .pipeline
            .request_decode(path.clone(), self.right_drawer == RightDrawer::Exif);
        self.viewport.active_generation = gen;
        self.viewport.pending_load = Some(path);
        self.viewport.pending_load_started = Some(Instant::now());
        self.viewport.clear_pending_preview(ctx);
        self.set_notice_tone(self.tr().notice_reloaded, StatusTone::Success, ctx);
    }

    pub(crate) fn delete_current_file(&mut self, ctx: &mut UiContext) {
        let Some(path) = self.viewport.current_path().map(Path::to_path_buf) else {
            return;
        };
        let s = self.tr();
        match shell_menu::move_to_recycle_bin(&path) {
            Ok(()) => {
                self.remove_path_from_folder(&path, ctx);
                self.set_notice_tone(self.tr().notice_deleted_file, StatusTone::Success, ctx);
            }
            Err(_) => self.set_notice_tone(s.notice_delete_failed, StatusTone::Danger, ctx),
        }
    }

    pub(crate) fn open_rename_modal(&mut self, ctx: &mut UiContext) {
        let Some(path) = self.viewport.current_path() else {
            return;
        };
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let mut input = TextInputState::default();
        input.insert_str(name);
        input.set_focused(true);
        self.overlay = ActiveOverlay::Rename(RenameModalState {
            mode: RenameMode::Single,
            input,
            error: None,
        });
        ctx.set_focus(Some(AppCommand::FocusRenameInput.to_id()));
    }

    pub(crate) fn close_rename_modal(&mut self, ctx: &mut UiContext) {
        if let Some(r) = self.overlay.rename_mut() {
            r.input.set_focused(false);
        }
        self.overlay = ActiveOverlay::None;
        ctx.set_focus(None);
    }

    pub(crate) fn switch_rename_mode(&mut self, mode: RenameMode) {
        let current_name = self
            .viewport
            .current_path()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(r) = self.overlay.rename_mut() {
            r.mode = mode;
            r.error = None;
            r.input.clear();
            match mode {
                RenameMode::Single => r.input.insert_str(&current_name),
                RenameMode::Batch => r.input.insert_str("img_"),
            }
        }
    }

    pub(crate) fn handle_rename_event(&mut self, event: &AppEvent, ctx: &mut UiContext) -> bool {
        match event {
            AppEvent::KeyPress(KeyCode::Escape) => {
                self.close_rename_modal(ctx);
                true
            }
            AppEvent::KeyPress(KeyCode::Enter) => {
                self.apply_rename(ctx);
                true
            }
            AppEvent::KeyPress(_)
            | AppEvent::TextInput(_)
            | AppEvent::ImePreedit { .. }
            | AppEvent::ImeCommit(_) => {
                if let Some(r) = self.overlay.rename_mut() {
                    if r.input.focused {
                        r.input.handle_event(event, ctx.modifiers);
                        r.error = None;
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub(crate) fn apply_rename(&mut self, ctx: &mut UiContext) {
        let Some(mode) = self.overlay.rename_ref().map(|r| r.mode) else {
            return;
        };
        match mode {
            RenameMode::Single => self.apply_single_rename(ctx),
            RenameMode::Batch => self.apply_batch_rename(ctx),
        }
    }

    fn apply_single_rename(&mut self, ctx: &mut UiContext) {
        let Some(old_path) = self.viewport.current_path().map(Path::to_path_buf) else {
            return;
        };
        let Some(raw_name) = self.overlay.rename_ref().map(|r| r.input.value.clone()) else {
            return;
        };
        let target = match build_single_target(&old_path, &raw_name) {
            Ok(p) => p,
            Err(e) => {
                if let Some(r) = self.overlay.rename_mut() {
                    r.error = Some(e);
                }
                return;
            }
        };
        if target == old_path {
            self.close_rename_modal(ctx);
            return;
        }
        if target.exists() {
            if let Some(r) = self.overlay.rename_mut() {
                r.error = Some("File already exists".to_string());
            }
            return;
        }
        if let Err(e) = std::fs::rename(&old_path, &target) {
            if let Some(r) = self.overlay.rename_mut() {
                r.error = Some(e.to_string());
            }
            return;
        }

        self.viewport.pipeline.evict(&old_path);
        self.viewport.gpu_cache.remove(&old_path, ctx);
        self.filmstrip.thumbs.evict(&old_path, ctx);
        for slot in &mut self.viewport.folder_files {
            if *slot == old_path {
                *slot = target.clone();
            }
        }
        let fname = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(ready) = self.viewport.ready_mut() {
            ready.path = Some(target.clone());
            ready.metadata.file_name = fname.clone();
        }
        ctx.set_title(format!("{fname} — ZView Rust"));
        self.viewport.watcher.watch(target);
        self.rebuild_filmstrip_filter(ctx);
        self.close_rename_modal(ctx);
        self.set_notice_tone(self.tr().notice_renamed, StatusTone::Success, ctx);
    }

    fn apply_batch_rename(&mut self, ctx: &mut UiContext) {
        let targets: Vec<PathBuf> = self
            .filmstrip
            .filtered_indices
            .iter()
            .filter_map(|&idx| self.viewport.folder_files.get(idx).cloned())
            .collect();
        if targets.is_empty() {
            if let Some(r) = self.overlay.rename_mut() {
                r.error = Some("No files to rename".to_string());
            }
            return;
        }
        let Some(prefix) = self.overlay.rename_ref().map(|r| r.input.value.clone()) else {
            return;
        };
        let plan = match build_batch_plan(&targets, &prefix) {
            Ok(p) => p,
            Err(e) => {
                if let Some(r) = self.overlay.rename_mut() {
                    r.error = Some(e);
                }
                return;
            }
        };
        if let Err(e) = execute_two_phase_rename(&plan) {
            if let Some(r) = self.overlay.rename_mut() {
                r.error = Some(e);
            }
            return;
        }

        let current_old = self.viewport.current_path().map(Path::to_path_buf);
        let mut new_active = None;
        for (src, dst) in &plan {
            self.viewport.pipeline.evict(src);
            self.viewport.gpu_cache.remove(src, ctx);
            self.filmstrip.thumbs.evict(src, ctx);
            if current_old.as_ref() == Some(src) {
                new_active = Some(dst.clone());
            }
        }
        if let (Some(next_path), Some(ready)) = (new_active, self.viewport.ready_mut()) {
            ready.path = Some(next_path);
        }
        self.rescan_current_folder();
        self.close_rename_modal(ctx);
        self.set_notice_tone(self.tr().notice_batch_renamed, StatusTone::Success, ctx);
    }
}

fn format_byte_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_aspect(w: u32, h: u32) -> String {
    if w == 0 || h == 0 {
        return "-".to_string();
    }
    let (mut a, mut b) = (w, h);
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    format!("{}:{}", w / a.max(1), h / a.max(1))
}
