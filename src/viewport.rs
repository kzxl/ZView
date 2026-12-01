use crate::image_pipeline::{
    normalize_path_key, DecodeResponse, DirScanResponse, ImagePipeline,
};
use crate::{ZViewApp, ACT_OPEN_FILE};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_image::{DecodedImage, HistogramData, ImageMetadata};
use zero_ui::{box_el, col, image_el, text, z_button_primary, Element, ImageHandle, UiContext};

pub const DEFAULT_GPU_CACHE_ITEMS: usize = 6;
pub const DEFAULT_GPU_CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoadSource {
    #[default]
    Decoded,
    RamCache,
    GpuCache,
}

struct GpuCacheEntry {
    path: PathBuf,
    handle: ImageHandle,
    size: (u32, u32),
    bytes: usize,
}

pub struct GpuTextureCache {
    entries: Vec<GpuCacheEntry>,
    max_items: usize,
    max_bytes: usize,
    current_bytes: usize,
    hits: u64,
}

impl Default for GpuTextureCache {
    fn default() -> Self {
        Self::new(DEFAULT_GPU_CACHE_ITEMS, DEFAULT_GPU_CACHE_MAX_BYTES)
    }
}

impl GpuTextureCache {
    pub fn new(max_items: usize, max_bytes: usize) -> Self {
        Self {
            entries: Vec::with_capacity(max_items.max(2)),
            max_items: max_items.max(2),
            max_bytes: max_bytes.max(1024),
            current_bytes: 0,
            hits: 0,
        }
    }

    pub fn get(&mut self, path: &Path) -> Option<(ImageHandle, (u32, u32))> {
        let pos = self.entries.iter().position(|e| e.path == path)?;
        let entry = self.entries.remove(pos);
        let result = (entry.handle, entry.size);
        self.entries.push(entry);
        self.hits += 1;
        Some(result)
    }

    pub fn insert(
        &mut self,
        path: PathBuf,
        handle: ImageHandle,
        size: (u32, u32),
        ctx: &mut UiContext,
    ) {
        if let Some(pos) = self.entries.iter().position(|e| e.path == path) {
            let old = self.entries.remove(pos);
            self.current_bytes = self.current_bytes.saturating_sub(old.bytes);
            if old.handle != handle {
                ctx.remove_image(old.handle);
            }
        }

        let bytes = (size.0 as usize).saturating_mul(size.1 as usize).saturating_mul(4);
        self.current_bytes += bytes;
        self.entries.push(GpuCacheEntry {
            path,
            handle,
            size,
            bytes,
        });

        while (self.entries.len() > self.max_items || self.current_bytes > self.max_bytes)
            && self.entries.len() > 1
        {
            let evicted = self.entries.remove(0);
            self.current_bytes = self.current_bytes.saturating_sub(evicted.bytes);
            ctx.remove_image(evicted.handle);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn capacity(&self) -> usize {
        self.max_items
    }

    pub fn vram_bytes(&self) -> usize {
        self.current_bytes
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }
}

pub struct ViewportState {
    pub image_handle: Option<ImageHandle>,
    pub image_size: (u32, u32),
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
            folder_files: Vec::new(),
            folder_index: 0,
            pipeline: ImagePipeline::default(),
            gpu_cache: GpuTextureCache::default(),
        }
    }
}

impl ZViewApp {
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

        let gen = self.viewport.pipeline.request_decode(path.to_path_buf());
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
        decoded: &DecodedImage,
        source: LoadSource,
        load_ms: f64,
        ctx: &mut UiContext,
    ) {
        self.viewport.image_size = size;
        self.viewport.image_handle = Some(handle);
        self.viewport.error_msg = None;
        self.viewport.zoom = 1.0;
        self.viewport.pan = (0.0, 0.0);
        self.viewport.load_source = source;
        self.viewport.last_load_ms = load_ms;
        ctx.set_title(format!("{} — ZView Rust", decoded.metadata.file_name));
        self.viewport.metadata = Some(decoded.metadata.clone());
        self.viewport.histogram = decoded.histogram.clone();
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
                        ),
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
