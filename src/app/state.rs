use crate::engine::animation_player::AnimationPlayer;
use crate::engine::file_watcher::FileWatcher;
use crate::engine::forensics::PixelProbe;
use crate::engine::gpu_cache::{GpuTextureCache, LoadSource};
use crate::engine::image_pipeline::ImagePipeline;
use crate::engine::slideshow::SlideshowTimer;
use crate::engine::thumbnail_engine::ThumbnailEngine;
pub use crate::platform::config::ThumbFitMode;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use zero_image::{DecodedImage, HistogramData, ImageMetadata, SortBy, SortDirection};
use zero_ui::{ChannelMode, ImageHandle, ImageTransform, StatusTone, TextInputState, UiContext};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightDrawer {
    #[default]
    Exif,
    Settings,
    None,
}

impl RightDrawer {
    #[inline]
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenameMode {
    #[default]
    Single,
    Batch,
}

#[derive(Default)]
pub struct RenameModalState {
    pub mode: RenameMode,
    pub input: TextInputState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ContextMenuState {
    pub x: f32,
    pub y: f32,
    pub shell_registered: bool,
}

#[derive(Default)]
pub enum ActiveOverlay {
    #[default]
    None,
    ContextMenu(ContextMenuState),
    Rename(RenameModalState),
}

impl ActiveOverlay {
    #[inline]
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    #[inline]
    pub fn is_context_menu(&self) -> bool {
        matches!(self, Self::ContextMenu(_))
    }

    #[inline]
    pub fn is_rename(&self) -> bool {
        matches!(self, Self::Rename(_))
    }

    pub fn rename_ref(&self) -> Option<&RenameModalState> {
        match self {
            Self::Rename(st) => Some(st),
            _ => None,
        }
    }

    pub fn rename_mut(&mut self) -> Option<&mut RenameModalState> {
        match self {
            Self::Rename(st) => Some(st),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct SettingsUiState {
    pub lang_dropdown_open: bool,
    pub shell_registered: bool,
}

pub struct LoadedImage {
    pub handle: ImageHandle,
    pub size: (u32, u32),
    pub path: Option<PathBuf>,
    pub decoded: Arc<DecodedImage>,
    pub metadata: ImageMetadata,
    pub histogram: Option<HistogramData>,
    pub load_source: LoadSource,
    pub load_ms: f64,
    pub ephemeral: bool,
}

pub const LOADING_OVERLAY_DELAY_MS: u64 = 150;

pub struct PendingPreview {
    pub handle: ImageHandle,
    pub size: (u32, u32),
    pub ephemeral: bool,
}

#[derive(Default)]
pub enum ViewportContent {
    #[default]
    Empty,
    Loading {
        path: PathBuf,
    },
    Ready(Box<LoadedImage>),
    Error {
        message: String,
    },
}

pub struct ViewportState {
    pub content: ViewportContent,
    pub pending_load: Option<PathBuf>,
    pub pending_load_started: Option<Instant>,
    pub pending_preview: Option<PendingPreview>,
    pub active_generation: u64,
    pub active_dir_gen: u64,
    pub dir_scan_pending: bool,
    pub current_dir: Option<PathBuf>,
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
    pub status_notice: Option<(String, StatusTone, Instant)>,
    pub watcher: FileWatcher,
    pub animation: AnimationPlayer,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            content: ViewportContent::Empty,
            pending_load: None,
            pending_load_started: None,
            pending_preview: None,
            active_generation: 0,
            active_dir_gen: 0,
            dir_scan_pending: false,
            current_dir: None,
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
            status_notice: None,
            watcher: FileWatcher::default(),
            animation: AnimationPlayer::default(),
        }
    }
}

impl ViewportState {
    pub fn ready(&self) -> Option<&LoadedImage> {
        match &self.content {
            ViewportContent::Ready(img) => Some(img),
            _ => None,
        }
    }

    pub fn ready_mut(&mut self) -> Option<&mut LoadedImage> {
        match &mut self.content {
            ViewportContent::Ready(img) => Some(img),
            _ => None,
        }
    }

    pub fn image_handle(&self) -> Option<ImageHandle> {
        self.ready().map(|r| r.handle)
    }

    pub fn image_size(&self) -> (u32, u32) {
        self.ready().map_or((0, 0), |r| r.size)
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.ready().and_then(|r| r.path.as_deref())
    }

    pub fn current_decoded(&self) -> Option<&Arc<DecodedImage>> {
        self.ready().map(|r| &r.decoded)
    }

    pub fn metadata(&self) -> Option<&ImageMetadata> {
        self.ready().map(|r| &r.metadata)
    }

    pub fn histogram(&self) -> Option<&HistogramData> {
        self.ready().and_then(|r| r.histogram.as_ref())
    }

    pub fn replace_content(&mut self, next: ViewportContent, ctx: &mut UiContext) {
        let old = std::mem::replace(&mut self.content, next);
        if let ViewportContent::Ready(prev) = old {
            if prev.ephemeral {
                ctx.remove_image(prev.handle);
            }
        }
    }

    pub fn set_pending_preview(&mut self, preview: PendingPreview, ctx: &mut UiContext) {
        self.clear_pending_preview(ctx);
        self.pending_preview = Some(preview);
    }

    pub fn clear_pending_preview(&mut self, ctx: &mut UiContext) {
        if let Some(prev) = self.pending_preview.take() {
            if prev.ephemeral {
                ctx.remove_image(prev.handle);
            }
        }
    }

    pub fn loading_overlay_info(&self) -> Option<(&Path, f32)> {
        let path = self.pending_load.as_deref()?;
        let started = self.pending_load_started?;
        let elapsed = started.elapsed();
        if elapsed.as_millis() >= u128::from(LOADING_OVERLAY_DELAY_MS) {
            Some((path, elapsed.as_secs_f32()))
        } else {
            None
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

pub struct CompareSlot {
    pub handle: ImageHandle,
    pub size: (u32, u32),
    pub label: String,
}

pub struct CompareState {
    pub active: bool,
    pub split_ratio: f32,
    pub slot_a: Option<CompareSlot>,
}

impl Default for CompareState {
    fn default() -> Self {
        Self {
            active: false,
            split_ratio: 0.5,
            slot_a: None,
        }
    }
}

pub struct ProSuiteState {
    pub channel: ChannelMode,
    pub loupe_open: bool,
    pub compare: CompareState,
    pub slideshow: SlideshowTimer,
    pub slideshow_secs: u32,
}

impl Default for ProSuiteState {
    fn default() -> Self {
        Self {
            channel: ChannelMode::Rgba,
            loupe_open: false,
            compare: CompareState::default(),
            slideshow: SlideshowTimer::new(),
            slideshow_secs: 3,
        }
    }
}
