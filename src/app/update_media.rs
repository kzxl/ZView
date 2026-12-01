use super::state::{
    LoadedImage, PendingPreview, RightDrawer, ViewportContent, LOADING_OVERLAY_DELAY_MS,
};
use super::ZViewApp;
use crate::engine::gpu_cache::LoadSource;
use crate::engine::image_pipeline::{normalize_path_key, DecodeResponse, DirScanResponse};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_image::{compute_histogram_bgra, DecodedImage};
use zero_ui::{ImageHandle, StatusTone, UiContext};

impl ZViewApp {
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

    pub fn open_path(&mut self, path: &Path, ctx: &mut UiContext) {
        let target = normalize_path_key(path);
        if target.is_dir() {
            self.viewport.current_dir = Some(target.clone());
            self.viewport.folder_files.clear();
            self.viewport.folder_index = 0;
            self.viewport.dir_scan_pending = true;
            self.filmstrip.thumbs.invalidate_pending();
            self.viewport.active_dir_gen = self.viewport.pipeline.request_dir_scan(
                target,
                PathBuf::new(),
                self.filmstrip.sort_by,
                self.filmstrip.sort_dir,
            );
            return;
        }

        self.load_single_file(&target, ctx);

        if let Some(parent) = target.parent() {
            let parent_norm = normalize_path_key(parent);
            let same_dir = self
                .viewport
                .current_dir
                .as_ref()
                .is_some_and(|d| d == &parent_norm);
            if !same_dir || self.viewport.folder_files.is_empty() {
                self.viewport.current_dir = Some(parent_norm.clone());
                self.viewport.folder_files.clear();
                self.viewport.folder_index = 0;
                self.viewport.dir_scan_pending = true;
                self.filmstrip.thumbs.invalidate_pending();
                self.viewport.active_dir_gen = self.viewport.pipeline.request_dir_scan(
                    parent_norm,
                    target,
                    self.filmstrip.sort_by,
                    self.filmstrip.sort_dir,
                );
            } else {
                self.viewport.folder_index = self
                    .viewport
                    .folder_files
                    .iter()
                    .position(|p| p == &target)
                    .unwrap_or(0);
                self.sync_filmstrip_to_active(ctx);
                self.schedule_neighbor_prefetch();
            }
        }
    }

    pub(crate) fn load_single_file(&mut self, path: &Path, ctx: &mut UiContext) {
        let t0 = Instant::now();
        if let Some(decoded) = self.viewport.pipeline.try_get_cached(path) {
            let (handle, size, source) = if let Some((h, sz)) = self.viewport.gpu_cache.get(path) {
                (h, sz, LoadSource::GpuCache)
            } else {
                let h = ctx.upload_decoded_arc(Arc::clone(&decoded));
                let sz = (decoded.buffer.width, decoded.buffer.height);
                self.viewport
                    .gpu_cache
                    .insert(path.to_path_buf(), h, sz, ctx);
                (h, sz, LoadSource::RamCache)
            };
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            self.apply_ready_image(
                path.to_path_buf(),
                handle,
                size,
                &decoded,
                source,
                elapsed_ms,
                ctx,
            );
            self.viewport.pending_load = None;
            self.viewport.pending_load_started = None;
            self.viewport.clear_pending_preview(ctx);
            self.viewport.active_generation = self.viewport.pipeline.current_generation();
            self.schedule_neighbor_prefetch();
            return;
        }

        let include_hist = self.right_drawer == RightDrawer::Exif;
        let gen = self
            .viewport
            .pipeline
            .request_decode(path.to_path_buf(), include_hist);
        self.viewport.active_generation = gen;
        self.viewport.pending_load = Some(path.to_path_buf());
        self.viewport.pending_load_started = Some(Instant::now());
        if let Some((handle, size)) = self.filmstrip.thumbs.peek_handle(path) {
            self.viewport.set_pending_preview(
                PendingPreview {
                    handle,
                    size,
                    ephemeral: false,
                },
                ctx,
            );
        } else {
            self.viewport.clear_pending_preview(ctx);
        }
        ctx.request_redraw_after(Duration::from_millis(LOADING_OVERLAY_DELAY_MS + 10));
        if self.viewport.ready().is_none() {
            self.viewport.replace_content(
                ViewportContent::Loading {
                    path: path.to_path_buf(),
                },
                ctx,
            );
        }
    }

    pub(crate) fn schedule_neighbor_prefetch(&self) {
        let len = self.viewport.folder_files.len();
        if len <= 1 {
            return;
        }
        let cur = self.viewport.folder_index;
        let mut neighbors = Vec::with_capacity(4);
        for offset in [1isize, -1, 2, -2] {
            let idx = ((cur as isize + offset).rem_euclid(len as isize)) as usize;
            if idx == cur {
                continue;
            }
            let candidate = &self.viewport.folder_files[idx];
            if !neighbors.iter().any(|p| p == candidate) {
                neighbors.push(candidate.clone());
            }
        }
        self.viewport.pipeline.request_prefetch(
            self.viewport.active_generation,
            neighbors,
            self.right_drawer == RightDrawer::Exif,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_ready_image(
        &mut self,
        path: PathBuf,
        handle: ImageHandle,
        size: (u32, u32),
        decoded: &Arc<DecodedImage>,
        load_source: LoadSource,
        load_ms: f64,
        ctx: &mut UiContext,
    ) {
        let preserve = self.viewport.preserve_view_on_reload;
        self.viewport.preserve_view_on_reload = false;
        if !preserve {
            self.viewport.zoom = 1.0;
            self.viewport.pan = (0.0, 0.0);
            self.viewport.transform.reset();
        }
        self.viewport.pixel_probe = None;
        ctx.set_title(format!("{} — ZView Rust", decoded.metadata.file_name));

        let ready = LoadedImage {
            handle,
            size,
            path: Some(path.clone()),
            decoded: Arc::clone(decoded),
            metadata: decoded.metadata.clone(),
            histogram: decoded.histogram.clone(),
            load_source,
            load_ms,
            ephemeral: false,
        };
        self.viewport
            .replace_content(ViewportContent::Ready(Box::new(ready)), ctx);
        if self.right_drawer == RightDrawer::Exif {
            self.ensure_histogram_computed();
        }
        self.viewport.watcher.watch(path.clone());
        self.viewport.animation.request_for_path(&path, ctx);
    }

    fn apply_decode_response(&mut self, resp: DecodeResponse, ctx: &mut UiContext) {
        self.viewport.pending_load = None;
        self.viewport.pending_load_started = None;
        self.viewport.clear_pending_preview(ctx);
        match resp.result {
            Ok(decoded) => {
                let (handle, size, vram_hit) =
                    if let Some((h, sz)) = self.viewport.gpu_cache.get(&resp.path) {
                        (h, sz, true)
                    } else {
                        let h = ctx.upload_decoded_arc(Arc::clone(&decoded));
                        let sz = (decoded.buffer.width, decoded.buffer.height);
                        self.viewport
                            .gpu_cache
                            .insert(resp.path.clone(), h, sz, ctx);
                        (h, sz, false)
                    };
                let source = if vram_hit {
                    LoadSource::GpuCache
                } else if resp.from_cache {
                    LoadSource::RamCache
                } else {
                    LoadSource::Decoded
                };
                let load_ms = decoded.metadata.decode_latency_ms;
                self.apply_ready_image(resp.path, handle, size, &decoded, source, load_ms, ctx);
                self.schedule_neighbor_prefetch();
            }
            Err(err) => {
                self.viewport.pixel_probe = None;
                self.viewport.replace_content(
                    ViewportContent::Error {
                        message: format!("{err} ({})", resp.path.display()),
                    },
                    ctx,
                );
            }
        }
    }

    fn apply_dir_scan_response(&mut self, resp: DirScanResponse, ctx: &mut UiContext) {
        self.viewport.dir_scan_pending = false;
        self.viewport.folder_files = resp.files;
        if resp.target_file.as_os_str().is_empty() {
            self.viewport.folder_index = 0;
            if let Some(first) = self.viewport.folder_files.first().cloned() {
                self.load_single_file(&first, ctx);
            }
        } else {
            self.viewport.folder_index = self
                .viewport
                .folder_files
                .iter()
                .position(|p| {
                    p == &resp.target_file || p.file_name() == resp.target_file.file_name()
                })
                .unwrap_or(0);
        }
        self.filmstrip.thumbs.invalidate_pending();
        self.rebuild_filmstrip_filter(ctx);
        self.schedule_neighbor_prefetch();
    }

    pub(crate) fn poll_async_results(&mut self, ctx: &mut UiContext) {
        if let Some(prev) = self.viewport.pipeline.poll_preview() {
            if self.viewport.pending_load.as_ref() == Some(&prev.path) {
                let size = (prev.buffer.width, prev.buffer.height);
                let handle = ctx.upload_buffer_arc(prev.buffer);
                self.viewport.set_pending_preview(
                    PendingPreview {
                        handle,
                        size,
                        ephemeral: true,
                    },
                    ctx,
                );
            }
        }
        if let Some(resp) = self.viewport.pipeline.poll_latest() {
            self.apply_decode_response(resp, ctx);
        }
        if let Some(hist) = self.viewport.pipeline.poll_histogram() {
            if let Some(ready) = self.viewport.ready_mut() {
                if ready.path.as_ref() == Some(&hist.path) {
                    ready.histogram = Some(hist.histogram);
                }
            }
        }
        if let Some(dir_resp) = self.viewport.pipeline.poll_dir_scan() {
            self.apply_dir_scan_response(dir_resp, ctx);
        }
        if let Some(changed_path) = self.viewport.watcher.take_changed() {
            if self.viewport.auto_reload && self.viewport.current_path() == Some(&changed_path) {
                self.reload_current_preserving_view(ctx);
            }
        }
        if let Some((handle, size)) = self.viewport.animation.poll_and_tick(ctx) {
            if let Some(ready) = self.viewport.ready_mut() {
                ready.handle = handle;
                ready.size = size;
            }
        }
        if self.pro.slideshow.poll_due(ctx) {
            self.step_folder(1, ctx);
        }
        if let Some(started) = self.viewport.pending_load_started {
            if started.elapsed() >= Duration::from_millis(LOADING_OVERLAY_DELAY_MS) {
                ctx.request_redraw_after(Duration::from_millis(120));
            }
        }
        self.filmstrip.thumbs.poll_uploads(ctx);
    }

    pub fn wait_for_pending_work(&mut self, ctx: &mut UiContext) {
        if self.viewport.pending_load.is_some() {
            if let Some(resp) = self
                .viewport
                .pipeline
                .wait_for_generation(self.viewport.active_generation, Duration::from_secs(10))
            {
                self.apply_decode_response(resp, ctx);
            }
            self.viewport.pending_load = None;
            self.viewport.pending_load_started = None;
            self.viewport.clear_pending_preview(ctx);
        }
        if self.viewport.dir_scan_pending {
            if let Some(dir_resp) = self
                .viewport
                .pipeline
                .wait_for_dir_scan(self.viewport.active_dir_gen, Duration::from_secs(10))
            {
                self.apply_dir_scan_response(dir_resp, ctx);
            }
            self.viewport.dir_scan_pending = false;
        }
        self.filmstrip.thumbs.poll_uploads(ctx);
    }

    pub fn ensure_histogram_computed(&mut self) {
        let Some(ready) = self.viewport.ready_mut() else {
            return;
        };
        if ready.histogram.is_some() {
            return;
        }
        let buf = &ready.decoded.buffer;
        let pixel_count = (buf.width as u64).saturating_mul(buf.height as u64);
        if pixel_count <= 2_000_000 {
            ready.histogram = Some(compute_histogram_bgra(
                &buf.bgra_pixels,
                buf.width,
                buf.height,
                buf.stride,
                500_000,
            ));
        } else if let Some(path) = ready.path.clone() {
            let decoded = Arc::clone(&ready.decoded);
            self.viewport.pipeline.request_histogram(
                self.viewport.active_generation,
                path,
                decoded,
            );
        } else {
            ready.histogram = Some(compute_histogram_bgra(
                &buf.bgra_pixels,
                buf.width,
                buf.height,
                buf.stride,
                500_000,
            ));
        }
    }

    pub fn step_folder(&mut self, delta: isize, ctx: &mut UiContext) {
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
}
