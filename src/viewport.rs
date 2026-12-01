use crate::image_pipeline::{DecodeResponse, ImagePipeline};
use crate::{ZViewApp, ACT_OPEN_FILE};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zero_image::{
    scan_directory, DecodedImage, HistogramData, ImageMetadata, SortBy, SortDirection,
};
use zero_ui::{
    box_el, col, image_el, text, z_button_primary, Element, ImageHandle, UiContext,
};

pub struct ViewportState {
    pub image_handle: Option<ImageHandle>,
    pub image_size: (u32, u32),
    pub metadata: Option<ImageMetadata>,
    pub histogram: Option<HistogramData>,
    pub error_msg: Option<String>,
    pub loading_path: Option<PathBuf>,
    pub active_generation: u64,
    pub last_from_cache: bool,
    pub last_load_ms: f64,
    pub pending_redraw_frames: u8,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub folder_files: Vec<PathBuf>,
    pub folder_index: usize,
    pub pipeline: ImagePipeline,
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
            last_from_cache: false,
            last_load_ms: 0.0,
            pending_redraw_frames: 0,
            zoom: 1.0,
            pan: (0.0, 0.0),
            folder_files: Vec::new(),
            folder_index: 0,
            pipeline: ImagePipeline::default(),
        }
    }
}

impl ZViewApp {
    pub(super) fn open_path(&mut self, path: &Path, ctx: &mut UiContext) {
        let mut target_path = path.to_path_buf();
        if let Some(parent) = path.parent() {
            let entries = scan_directory(parent, SortBy::Name, SortDirection::Ascending);
            self.viewport.folder_files = entries
                .into_iter()
                .map(|e| PathBuf::from(e.file_path))
                .collect();
            if let Some(idx) = self
                .viewport
                .folder_files
                .iter()
                .position(|p| p == path || p.file_name() == path.file_name())
            {
                self.viewport.folder_index = idx;
                target_path = self.viewport.folder_files[idx].clone();
            } else {
                self.viewport.folder_index = 0;
            }
        }
        self.load_single_file(&target_path, ctx);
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
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            self.apply_decoded(&decoded, true, elapsed_ms, ctx);
            self.viewport.loading_path = None;
            self.viewport.active_generation = self.viewport.pipeline.current_generation();
            self.schedule_neighbor_prefetch();
            return;
        }

        let gen = self.viewport.pipeline.request_decode(path.to_path_buf());
        self.viewport.active_generation = gen;
        self.viewport.loading_path = Some(path.to_path_buf());
        self.viewport.error_msg = None;
        ctx.set_continuous_redraw(true);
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

    fn apply_decoded(
        &mut self,
        decoded: &DecodedImage,
        from_cache: bool,
        load_ms: f64,
        ctx: &mut UiContext,
    ) {
        if let Some(old) = self.viewport.image_handle.take() {
            ctx.remove_image(old);
        }
        let handle = ctx.upload_image(&decoded.buffer);
        self.viewport.image_size = (decoded.buffer.width, decoded.buffer.height);
        self.viewport.image_handle = Some(handle);
        self.viewport.error_msg = None;
        self.viewport.zoom = 1.0;
        self.viewport.pan = (0.0, 0.0);
        self.viewport.last_from_cache = from_cache;
        self.viewport.last_load_ms = load_ms;
        ctx.set_title(format!("{} — ZView Rust", decoded.metadata.file_name));
        self.viewport.metadata = Some(decoded.metadata.clone());
        self.viewport.histogram = decoded.histogram.clone();
    }

    fn apply_decode_response(&mut self, resp: DecodeResponse, ctx: &mut UiContext) {
        self.viewport.loading_path = None;
        match resp.result {
            Ok(decoded) => {
                let load_ms = decoded.metadata.decode_latency_ms;
                self.apply_decoded(&decoded, resp.from_cache, load_ms, ctx);
            }
            Err(err) => {
                if let Some(old) = self.viewport.image_handle.take() {
                    ctx.remove_image(old);
                }
                self.viewport.error_msg = Some(format!("{err} ({})", resp.path.display()));
                self.viewport.metadata = None;
                self.viewport.histogram = None;
                self.viewport.last_from_cache = false;
            }
        }
    }

    pub(super) fn poll_decode_results(&mut self, ctx: &mut UiContext) {
        if let Some(resp) = self.viewport.pipeline.poll_latest() {
            self.apply_decode_response(resp, ctx);
            // Keep continuous redraw active for 1 extra frame so ZeroUI paints the uploaded image.
            self.viewport.pending_redraw_frames = 1;
            ctx.set_continuous_redraw(true);
            return;
        }

        if self.viewport.loading_path.is_none() {
            if self.viewport.pending_redraw_frames > 0 {
                self.viewport.pending_redraw_frames -= 1;
                if self.viewport.pending_redraw_frames == 0 {
                    ctx.set_continuous_redraw(false);
                }
            } else {
                ctx.set_continuous_redraw(false);
            }
        }
    }

    pub(super) fn wait_for_pending_decode(&mut self, ctx: &mut UiContext) {
        if self.viewport.loading_path.is_some() {
            if let Some(resp) = self
                .viewport
                .pipeline
                .wait_for_generation(self.viewport.active_generation, Duration::from_secs(10))
            {
                self.apply_decode_response(resp, ctx);
            }
            self.viewport.loading_path = None;
            self.viewport.pending_redraw_frames = 0;
            ctx.set_continuous_redraw(false);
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
