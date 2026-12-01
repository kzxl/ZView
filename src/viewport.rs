use crate::gpu_cache::{GpuTextureCache, LoadSource};
use crate::image_pipeline::{
    normalize_path_key, DecodeResponse, DirScanResponse, ImagePipeline,
};
use crate::{ZViewApp, ACT_OPEN_FILE};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_image::{compute_histogram_bgra, DecodedImage, HistogramData, ImageMetadata};
use zero_ui::{
    box_el, col, compute_image_rect, image_el, text, z_button_primary, Element, ImageFit,
    ImageHandle, ImageTransform, Rect, UiContext,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelProbe {
    pub x: u32,
    pub y: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub struct ViewportState {
    pub image_handle: Option<ImageHandle>,
    pub image_size: (u32, u32),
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
    pub grid_override: Option<bool>,
    pub pixel_probe: Option<PixelProbe>,
    pub folder_files: Vec<PathBuf>,
    pub folder_index: usize,
    pub pipeline: ImagePipeline,
    pub gpu_cache: GpuTextureCache,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            image_handle: None,
            image_size: (0, 0),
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
            grid_override: None,
            pixel_probe: None,
            folder_files: Vec::new(),
            folder_index: 0,
            pipeline: ImagePipeline::default(),
            gpu_cache: GpuTextureCache::default(),
        }
    }
}

impl ZViewApp {
    pub(super) fn viewport_rect(&self, ctx: &UiContext) -> Rect {
        let drawer_w = if self.exif.open { 310.0 } else { 0.0 };
        Rect::new(
            0.0,
            80.0,
            (ctx.window_size.0 - drawer_w).max(1.0),
            (ctx.window_size.1 - 106.0).max(1.0),
        )
    }

    pub(super) fn effective_transform(&self) -> ImageTransform {
        let mut t = self.viewport.transform;
        let grid_on = self
            .viewport
            .grid_override
            .unwrap_or(self.viewport.zoom >= 8.0);
        t.pixel_grid = grid_on;
        t.nearest = self.viewport.zoom >= 4.0 || grid_on;
        t
    }

    pub(super) fn zoom_at_cursor(&mut self, factor: f32, mx: f32, my: f32, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        let vx = rect.x + rect.w * 0.5;
        let vy = rect.y + rect.h * 0.5;
        let old_zoom = self.viewport.zoom.max(0.05);
        let new_zoom = (old_zoom * factor).clamp(0.05, 32.0);
        let ratio = new_zoom / old_zoom;
        self.viewport.pan.0 = self.viewport.pan.0 * ratio + (mx - vx) * (1.0 - ratio);
        self.viewport.pan.1 = self.viewport.pan.1 * ratio + (my - vy) * (1.0 - ratio);
        self.viewport.zoom = new_zoom;
    }

    pub(super) fn zoom_actual_pixels(&mut self, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        let eff = self
            .viewport
            .transform
            .effective_size(self.viewport.image_size);
        let iw = eff.0.max(1) as f32;
        let ih = eff.1.max(1) as f32;
        let cw = (rect.w - 32.0).max(1.0);
        let ch = (rect.h - 32.0).max(1.0);
        let base_scale = (cw / iw).min(ch / ih);
        self.viewport.zoom = (1.0 / base_scale.max(0.001)).clamp(0.05, 32.0);
        self.viewport.pan = (0.0, 0.0);
    }

    pub(super) fn update_pixel_probe(&mut self, mx: f32, my: f32, ctx: &UiContext) {
        let Some(ref decoded) = self.viewport.current_decoded else {
            self.viewport.pixel_probe = None;
            return;
        };
        let vp = self.viewport_rect(ctx);
        if !vp.contains(mx, my) {
            self.viewport.pixel_probe = None;
            return;
        }

        let buf = &decoded.buffer;
        let eff_size = self
            .viewport
            .transform
            .effective_size((buf.width, buf.height));
        let draw_rect = compute_image_rect(
            vp,
            eff_size,
            ImageFit::Contain,
            self.viewport.zoom,
            self.viewport.pan,
        );
        if mx < draw_rect.x
            || my < draw_rect.y
            || mx >= draw_rect.x + draw_rect.w
            || my >= draw_rect.y + draw_rect.h
            || draw_rect.w <= 0.0
            || draw_rect.h <= 0.0
        {
            self.viewport.pixel_probe = None;
            return;
        }

        let mut cx = ((mx - draw_rect.x) / draw_rect.w).clamp(0.0, 0.999_999);
        let mut cy = ((my - draw_rect.y) / draw_rect.h).clamp(0.0, 0.999_999);
        if self.viewport.transform.flip_h {
            cx = 1.0 - cx;
        }
        if self.viewport.transform.flip_v {
            cy = 1.0 - cy;
        }
        let (u, v) = match self.viewport.transform.quarter_turns & 3 {
            1 => (cy, 1.0 - cx),
            2 => (1.0 - cx, 1.0 - cy),
            3 => (1.0 - cy, cx),
            _ => (cx, cy),
        };

        let px = ((u * buf.width as f32).floor() as u32).min(buf.width.saturating_sub(1));
        let py = ((v * buf.height as f32).floor() as u32).min(buf.height.saturating_sub(1));
        let offset = (py as usize) * (buf.stride as usize) + (px as usize) * 4;
        if offset + 3 >= buf.bgra_pixels.len() {
            self.viewport.pixel_probe = None;
            return;
        }

        self.viewport.pixel_probe = Some(PixelProbe {
            x: px,
            y: py,
            b: buf.bgra_pixels[offset],
            g: buf.bgra_pixels[offset + 1],
            r: buf.bgra_pixels[offset + 2],
            a: buf.bgra_pixels[offset + 3],
        });
    }

    pub(super) fn ensure_histogram_computed(&mut self) {
        if self.viewport.histogram.is_some() {
            return;
        }
        if let Some(ref decoded) = self.viewport.current_decoded {
            let buf = &decoded.buffer;
            self.viewport.histogram = Some(compute_histogram_bgra(
                &buf.bgra_pixels,
                buf.width,
                buf.height,
                buf.stride,
                500_000,
            ));
        }
    }

    pub(super) fn open_path(&mut self, path: &Path, ctx: &mut UiContext) {
        let target = normalize_path_key(path);
        // First-Frame-First: start decoding target image immediately before scanning directory.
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
                self.viewport.active_dir_gen = self
                    .viewport
                    .pipeline
                    .request_dir_scan(parent_norm, target);
            } else {
                self.viewport.folder_index = self
                    .viewport
                    .folder_files
                    .iter()
                    .position(|p| p == &target)
                    .unwrap_or(0);
                self.schedule_neighbor_prefetch();
            }
        }
    }

    pub(super) fn step_folder(&mut self, delta: isize, ctx: &mut UiContext) {
        let len = self.viewport.folder_files.len();
        if len <= 1 {
            return;
        }
        let next = ((self.viewport.folder_index as isize + delta).rem_euclid(len as isize)) as usize;
        self.viewport.folder_index = next;
        let path = self.viewport.folder_files[next].clone();
        self.load_single_file(&path, ctx);
    }

    fn load_single_file(&mut self, path: &Path, ctx: &mut UiContext) {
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
            self.apply_ready_image(handle, size, &decoded, source, elapsed_ms, ctx);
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

    fn apply_ready_image(
        &mut self,
        handle: ImageHandle,
        size: (u32, u32),
        decoded: &Arc<DecodedImage>,
        source: LoadSource,
        load_ms: f64,
        ctx: &mut UiContext,
    ) {
        self.viewport.image_size = size;
        self.viewport.image_handle = Some(handle);
        self.viewport.current_decoded = Some(Arc::clone(decoded));
        self.viewport.error_msg = None;
        self.viewport.zoom = 1.0;
        self.viewport.pan = (0.0, 0.0);
        self.viewport.transform.reset();
        self.viewport.pixel_probe = None;
        self.viewport.load_source = source;
        self.viewport.last_load_ms = load_ms;
        ctx.set_title(format!("{} — ZView Rust", decoded.metadata.file_name));
        self.viewport.metadata = Some(decoded.metadata.clone());
        self.viewport.histogram = decoded.histogram.clone();
        if self.exif.open {
            self.ensure_histogram_computed();
        }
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
                        self.viewport.gpu_cache.insert(resp.path, h, sz, ctx);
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
                self.apply_ready_image(handle, size, &decoded, source, load_ms, ctx);
            }
            Err(err) => {
                self.viewport.image_handle = None;
                self.viewport.current_decoded = None;
                self.viewport.pixel_probe = None;
                self.viewport.error_msg = Some(format!("{err} ({})", resp.path.display()));
                self.viewport.metadata = None;
                self.viewport.histogram = None;
                self.viewport.load_source = LoadSource::Decoded;
            }
        }
    }

    fn apply_dir_scan_response(&mut self, resp: DirScanResponse) {
        self.viewport.dir_scan_pending = false;
        self.viewport.folder_files = resp.files;
        self.viewport.folder_index = self
            .viewport
            .folder_files
            .iter()
            .position(|p| p == &resp.target_file || p.file_name() == resp.target_file.file_name())
            .unwrap_or(0);
        self.schedule_neighbor_prefetch();
    }

    pub(super) fn poll_async_results(&mut self, ctx: &mut UiContext) {
        if let Some(resp) = self.viewport.pipeline.poll_latest() {
            self.apply_decode_response(resp, ctx);
        }
        if let Some(dir_resp) = self.viewport.pipeline.poll_dir_scan() {
            self.apply_dir_scan_response(dir_resp);
        }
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
                self.apply_dir_scan_response(dir_resp);
            }
            self.viewport.dir_scan_pending = false;
        }
    }

    pub(super) fn view_viewport(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        if let Some(handle) = self.viewport.image_handle {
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
                );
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
                            text(format!("Decoding {name}..."))
                                .font_size(14.0)
                                .bold()
                                .color(t.text_primary),
                        )
                        .child(
                            text("Running zero-image background decode")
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
                        .child(text("Unable to decode image").font_size(15.0).bold().color(t.danger))
                        .child(text(err.clone()).font_size(12.0).color(t.text_secondary))
                        .child(z_button_primary("Open Another Image", ACT_OPEN_FILE, t)),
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
                        text("ZView — ZeroUI Pure Rust")
                            .font_size(16.0)
                            .bold()
                            .color(t.text_primary),
                    )
                    .child(
                        text("Drag & drop an image or click Open Image (36+ formats via zero-image)")
                            .font_size(12.0)
                            .color(t.text_secondary),
                    )
                    .child(z_button_primary("Open Image", ACT_OPEN_FILE, t)),
            )
    }
}
