use crate::gpu_cache::LoadSource;
use crate::{shell_menu, ZViewApp};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_image::{DecodedImage, ImageMetadata, PixelBuffer};
use zero_ui::{clipboard, StatusTone, UiContext};

pub const ACT_COPY_IMAGE: u64 = 40;
pub const ACT_PASTE_IMAGE: u64 = 41;
pub const ACT_DELETE_FILE: u64 = 42;
pub const ACT_ANIM_PLAY_PAUSE: u64 = 43;
pub const ACT_ANIM_NEXT_FRAME: u64 = 44;
pub const ACT_ANIM_PREV_FRAME: u64 = 45;
pub const ACT_TOGGLE_AUTO_RELOAD: u64 = 46;

impl ZViewApp {
    pub(crate) fn set_notice(&mut self, msg: impl Into<String>, ctx: &mut UiContext) {
        self.set_notice_tone(msg, StatusTone::Info, ctx);
    }

    pub(crate) fn set_notice_tone(
        &mut self,
        msg: impl Into<String>,
        tone: StatusTone,
        ctx: &mut UiContext,
    ) {
        self.viewport.status_notice = Some((
            msg.into(),
            tone,
            Instant::now() + Duration::from_secs(3),
        ));
        ctx.request_redraw_after(Duration::from_millis(3050));
    }

    #[cfg(test)]
    pub(crate) fn active_notice(&self) -> Option<&str> {
        self.active_notice_with_tone().map(|(msg, _)| msg)
    }

    pub(crate) fn active_notice_with_tone(&self) -> Option<(&str, StatusTone)> {
        let (ref msg, tone, until) = self.viewport.status_notice.as_ref()?;
        if Instant::now() <= *until {
            Some((msg.as_str(), *tone))
        } else {
            None
        }
    }

    pub(crate) fn handle_media_action(&mut self, action: u64, ctx: &mut UiContext) -> bool {
        match action {
            ACT_COPY_IMAGE => self.copy_current_image(ctx),
            ACT_PASTE_IMAGE => self.paste_clipboard_image(ctx),
            ACT_DELETE_FILE => self.delete_current_file(ctx),
            ACT_ANIM_PLAY_PAUSE => self.viewport.animation.toggle_play(ctx),
            ACT_ANIM_NEXT_FRAME => {
                if let Some((h, sz)) = self.viewport.animation.step_frame(1, ctx) {
                    self.viewport.image_handle = Some(h);
                    self.viewport.image_size = sz;
                }
            }
            ACT_ANIM_PREV_FRAME => {
                if let Some((h, sz)) = self.viewport.animation.step_frame(-1, ctx) {
                    self.viewport.image_handle = Some(h);
                    self.viewport.image_size = sz;
                }
            }
            ACT_TOGGLE_AUTO_RELOAD => {
                self.viewport.auto_reload = !self.viewport.auto_reload;
                self.viewport.watcher.set_enabled(self.viewport.auto_reload);
                self.save_config_if_enabled(ctx);
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn copy_current_image(&mut self, ctx: &mut UiContext) {
        let s = self.tr();
        let Some(ref decoded) = self.viewport.current_decoded else {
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

    pub(crate) fn load_clipboard_buffer(
        &mut self,
        w: u32,
        h: u32,
        bgra: Vec<u8>,
        ctx: &mut UiContext,
    ) {
        let s = self.tr();
        if let Some(old) = self.viewport.ephemeral_handle.take() {
            ctx.remove_image(old);
        }
        self.viewport.watcher.clear();
        self.viewport.animation.clear(ctx);
        self.viewport.loading_path = None;
        self.viewport.error_msg = None;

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
        self.viewport.ephemeral_handle = Some(handle);
        self.viewport.image_handle = Some(handle);
        self.viewport.image_size = (w, h);
        self.viewport.current_path = None;
        self.viewport.current_decoded = Some(decoded);
        self.viewport.metadata = Some(meta);
        self.viewport.histogram = None;
        self.viewport.zoom = 1.0;
        self.viewport.pan = (0.0, 0.0);
        self.viewport.transform.reset();
        self.viewport.pixel_probe = None;
        self.viewport.load_source = LoadSource::Decoded;
        self.viewport.last_load_ms = 0.0;
        ctx.set_title(format!("{} — ZView Rust", s.clipboard_title));
        if self.exif.open {
            self.ensure_histogram_computed();
        }
        self.set_notice_tone(s.notice_pasted_image, StatusTone::Success, ctx);
    }

    pub(crate) fn delete_current_file(&mut self, ctx: &mut UiContext) {
        let Some(path) = self.viewport.current_path.clone() else {
            return;
        };
        let s = self.tr();
        match shell_menu::move_to_recycle_bin(&path) {
            Ok(()) => {
                self.remove_path_from_folder(&path, ctx);
                self.set_notice_tone(self.tr().notice_deleted_file, StatusTone::Success, ctx);
            }
            Err(_) => {
                self.set_notice_tone(s.notice_delete_failed, StatusTone::Danger, ctx);
            }
        }
    }

    pub(crate) fn remove_path_from_folder(&mut self, path: &Path, ctx: &mut UiContext) {
        self.viewport.pipeline.evict(path);
        self.viewport.gpu_cache.remove(path, ctx);
        self.filmstrip.thumbs.evict(path, ctx);

        let pos = self
            .viewport
            .folder_files
            .iter()
            .position(|p| p == path);
        if let Some(i) = pos {
            self.viewport.folder_files.remove(i);
        }
        self.rebuild_filmstrip_filter(ctx);

        if self.viewport.folder_files.is_empty() {
            if let Some(old) = self.viewport.ephemeral_handle.take() {
                ctx.remove_image(old);
            }
            self.viewport.watcher.clear();
            self.viewport.animation.clear(ctx);
            self.viewport.image_handle = None;
            self.viewport.current_path = None;
            self.viewport.current_decoded = None;
            self.viewport.metadata = None;
            self.viewport.histogram = None;
            self.viewport.pixel_probe = None;
            self.viewport.loading_path = None;
            self.viewport.error_msg = None;
            ctx.set_title(self.tr().app_idle_title.to_string());
        } else {
            let next = pos.unwrap_or(0).min(self.viewport.folder_files.len() - 1);
            self.load_folder_index(next, ctx);
        }
    }

    pub(crate) fn rescan_current_folder(&mut self) {
        if let Some(dir) = self.viewport.current_dir.clone() {
            let target = self.viewport.current_path.clone().unwrap_or_default();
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

    pub(crate) fn step_folder(&mut self, delta: isize, ctx: &mut UiContext) {
        let len = self.viewport.folder_files.len();
        if len <= 1 {
            return;
        }
        let next = ((self.viewport.folder_index as isize + delta).rem_euclid(len as isize)) as usize;
        self.load_folder_index(next, ctx);
    }

    pub(crate) fn load_folder_index(&mut self, idx: usize, ctx: &mut UiContext) {
        let Some(path) = self.viewport.folder_files.get(idx).cloned() else {
            return;
        };
        self.viewport.folder_index = idx;
        self.load_single_file(&path, ctx);
        self.sync_filmstrip_to_active(ctx);
    }

    pub(crate) fn poll_media_ticks(&mut self, ctx: &mut UiContext) {
        if let Some(changed_path) = self.viewport.watcher.take_changed() {
            if self.viewport.auto_reload && self.viewport.current_path.as_ref() == Some(&changed_path)
            {
                self.reload_current_preserving_view(ctx);
            }
        }
        if let Some((handle, size)) = self.viewport.animation.poll_and_tick(ctx) {
            self.viewport.image_handle = Some(handle);
            self.viewport.image_size = size;
        }
        self.poll_slideshow_tick(ctx);
    }

    pub(crate) fn reload_current_preserving_view(&mut self, ctx: &mut UiContext) {
        let Some(path) = self.viewport.current_path.clone() else {
            return;
        };
        self.viewport.pipeline.evict(&path);
        self.viewport.gpu_cache.remove(&path, ctx);
        self.filmstrip.thumbs.evict(&path, ctx);
        self.viewport.preserve_view_on_reload = true;
        let gen = self
            .viewport
            .pipeline
            .request_decode(path.clone(), self.exif.open);
        self.viewport.active_generation = gen;
        self.viewport.loading_path = Some(path);
        self.set_notice_tone(self.tr().notice_reloaded, StatusTone::Success, ctx);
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
