use std::path::{Path, PathBuf};
use zero_ui::{ImageHandle, UiContext};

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

    pub fn peek(&self, path: &Path) -> Option<(ImageHandle, (u32, u32))> {
        self.entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| (e.handle, e.size))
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

    pub fn remove(&mut self, path: &Path, ctx: &mut UiContext) -> bool {
        let Some(pos) = self.entries.iter().position(|e| e.path == path) else {
            return false;
        };
        let entry = self.entries.remove(pos);
        self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
        ctx.remove_image(entry.handle);
        true
    }
}
