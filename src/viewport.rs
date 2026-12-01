use crate::animation_player::AnimationPlayer;
use crate::file_watcher::FileWatcher;
use crate::forensics::PixelProbe;
use crate::gpu_cache::{GpuTextureCache, LoadSource};
use crate::image_pipeline::{
    normalize_path_key, DecodeResponse, DirScanResponse, ImagePipeline,
};
use crate::{ZViewApp, ACT_OPEN_FILE};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_image::{DecodedImage, HistogramData, ImageMetadata};
use zero_ui::{
    box_el, col, image_el, text, z_button_primary, Element, ImageHandle, ImageTransform, UiContext,
};

pub struct ViewportState {
    pub image_handle: Option<ImageHandle>,
    pub image_size: (u32, u32),
    pub current_path: Option<PathBuf>,
    pub current_decoded: Option<Arc<DecodedImage>>,
    pub metadata: Option<ImageMetadata>,
    pub histogram: Option<HistogramData>,
    pub error_msg: Option<String>,
    pub loading_path: Option<PathBuf>,
    pub active_generation: u64,
    pub active_dir_gen: u64,
    pub dir_scan_pending: bool,
    pub current_dir: Option<PathBuf>,
    pub load_source: LoadSource,
    pub last_load_ms: f64,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub transform: ImageTransform,
    pub checkerboard: bool,
    pub grid_override: Option<bool>,
    pub pixel_probe: Option<PixelProbe>,
    pub folder_files: Vec<PathBuf>,
    pub folder_index: usize,
    pub pipeline: ImagePipeline,
    pub gpu_cache: GpuTextureCache,
    pub auto_reload: bool,
    pub preserve_view_on_reload: bool,
    pub ephemeral_handle: Option<ImageHandle>,
    pub status_notice: Option<(String, Instant)>,
    pub watcher: FileWatcher,
    pub animation: AnimationPlayer,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            image_handle: None,
            image_size: (0, 0),
            current_path: None,
            current_decoded: None,
            metadata: None,
            histogram: None,
            error_msg: None,
            loading_path: None,
            active_generation: 0,
            active_dir_gen: 0,
            dir_scan_pending: false,
            current_dir: None,
            load_source: LoadSource::Decoded,
            last_load_ms: 0.0,
            zoom: 1.0,
            pan: (0.0, 0.0),
            transform: ImageTransform::default(),
            checkerboard: true,
            grid_override: None,
            pixel_probe: None,
            folder_files: Vec::new(),
            folder_index: 0,
            pipeline: ImagePipeline::default(),
            gpu_cache: GpuTextureCache::default(),
            auto_reload: true,
            preserve_view_on_reload: false,
            ephemeral_handle: None,
            status_notice: None,
            watcher: FileWatcher::default(),
            animation: AnimationPlayer::default(),
        }
    }
}

impl ZViewApp {
    pub(super) fn open_path(&mut self, path: &Path, ctx: &mut UiContext) {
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
            self.viewport.loading_path = None;
            self.viewport.active_generation = self.viewport.pipeline.current_generation();
            self.schedule_neighbor_prefetch();
            return;
        }

        let gen = self
            .viewport
            .pipeline
            .request_decode(path.to_path_buf(), self.exif.open);
        self.viewport.active_generation = gen;
        self.viewport.loading_path = Some(path.to_path_buf());
        self.viewport.error_msg = None;
        self.schedule_neighbor_prefetch();
    }

    fn schedule_neighbor_prefetch(&self) {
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
        self.viewport
            .pipeline
            .request_prefetch(self.viewport.active_generation, neighbors);
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_ready_image(
        &mut self,
        path: PathBuf,
        handle: ImageHandle,
        size: (u32, u32),
        decoded: &Arc<DecodedImage>,
        source: LoadSource,
        load_ms: f64,
        ctx: &mut UiContext,
    ) {
        if let Some(old) = self.viewport.ephemeral_handle.take() {
            ctx.remove_image(old);
        }
        let preserve = self.viewport.preserve_view_on_reload;
        self.viewport.preserve_view_on_reload = false;
        self.viewport.image_size = size;
        self.viewport.image_handle = Some(handle);
        self.viewport.current_path = Some(path.clone());
        self.viewport.current_decoded = Some(Arc::clone(decoded));
        self.viewport.error_msg = None;
        if !preserve {
            self.viewport.zoom = 1.0;
            self.viewport.pan = (0.0, 0.0);
            self.viewport.transform.reset();
        }
        self.viewport.pixel_probe = None;
        self.viewport.load_source = source;
        self.viewport.last_load_ms = load_ms;
        ctx.set_title(format!("{} — ZView Rust", decoded.metadata.file_name));
        self.viewport.metadata = Some(decoded.metadata.clone());
        self.viewport.histogram = decoded.histogram.clone();
        if self.exif.open {
            self.ensure_histogram_computed();
        }
        self.viewport.watcher.watch(path.clone());
        self.viewport.animation.request_for_path(&path, ctx);
    }

    fn apply_decode_response(&mut self, resp: DecodeResponse, ctx: &mut UiContext) {
        self.viewport.loading_path = None;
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
            }
            Err(err) => {
                self.viewport.image_handle = None;
                self.viewport.current_path = None;
                self.viewport.current_decoded = None;
                self.viewport.pixel_probe = None;
                self.viewport.error_msg = Some(format!("{err} ({})", resp.path.display()));
                self.viewport.metadata = None;
                self.viewport.histogram = None;
                self.viewport.load_source = LoadSource::Decoded;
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

    pub(super) fn poll_async_results(&mut self, ctx: &mut UiContext) {
        if let Some(resp) = self.viewport.pipeline.poll_latest() {
            self.apply_decode_response(resp, ctx);
        }
        if let Some(dir_resp) = self.viewport.pipeline.poll_dir_scan() {
            self.apply_dir_scan_response(dir_resp, ctx);
        }
        self.poll_media_ticks(ctx);
        self.filmstrip.thumbs.poll_uploads(ctx);
    }

    pub(super) fn wait_for_pending_work(&mut self, ctx: &mut UiContext) {
        if self.viewport.loading_path.is_some() {
            if let Some(resp) = self
                .viewport
                .pipeline
                .wait_for_generation(self.viewport.active_generation, Duration::from_secs(10))
            {
                self.apply_decode_response(resp, ctx);
            }
            self.viewport.loading_path = None;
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

    pub(super) fn view_viewport(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        if let Some(handle) = self.viewport.image_handle {
            if self.pro.compare.active && self.pro.compare.slot_a.is_some() {
                return self.view_compare_overlay(handle, ctx);
            }
            let show_loupe = self.pro.loupe_open && self.viewport.pixel_probe.is_some();
            return box_el()
                .flex_1()
                .h_full()
                .clip()
                .bg(t.bg_primary)
                .child(
                    image_el(handle, self.viewport.image_size.0, self.viewport.image_size.1)
                        .fill()
                        .zoom_pan(
                            self.viewport.zoom,
                            self.viewport.pan.0,
                            self.viewport.pan.1,
                        )
                        .image_transform(self.effective_transform()),
                )
                .when(show_loupe, |b| b.child(self.view_loupe_overlay(handle, ctx)));
        }

        if let Some(ref loading) = self.viewport.loading_path {
            let name = loading
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image");
            return box_el()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .child(
                    col()
                        .w(380.0)
                        .p(24.0)
                        .gap(10.0)
                        .rounded(10.0)
                        .bg(t.bg_card)
                        .border(1.0, t.border_default)
                        .items_center()
                        .child(
                            text(format!("{} {name}...", s.decoding_prefix))
                                .font_size(14.0)
                                .bold()
                                .color(t.text_primary),
                        )
                        .child(
                            text(s.decoding_sub)
                                .font_size(12.0)
                                .color(t.text_secondary),
                        ),
                );
        }

        if let Some(ref err) = self.viewport.error_msg {
            return box_el()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .child(
                    col()
                        .w(420.0)
                        .p(24.0)
                        .gap(12.0)
                        .rounded(10.0)
                        .bg(t.bg_card)
                        .border(1.0, t.danger)
                        .items_center()
                        .child(text(s.decode_error).font_size(15.0).bold().color(t.danger))
                        .child(text(err.clone()).font_size(12.0).color(t.text_secondary))
                        .child(z_button_primary(s.open_another, ACT_OPEN_FILE, t)),
                );
        }

        box_el()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .child(
                col()
                    .w(460.0)
                    .p(28.0)
                    .gap(12.0)
                    .rounded(12.0)
                    .bg(t.bg_card)
                    .border(1.0, t.border_default)
                    .items_center()
                    .child(
                        text(s.empty_title)
                            .font_size(16.0)
                            .bold()
                            .color(t.text_primary),
                    )
                    .child(
                        text(s.empty_subtitle)
                            .font_size(12.0)
                            .color(t.text_secondary),
                    )
                    .child(z_button_primary(s.open_image, ACT_OPEN_FILE, t)),
            )
    }
}
