use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zero_ext_abi::{ZextDecodedImage, ZextHostApi, ZextRegistry, ZextSlice, ZEXT_OK};
use zero_image::{
    compute_histogram_bgra, DecodedImage, ImageMetadata, PixelBuffer,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZextExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub ext_count: usize,
    pub loaded: bool,
}

pub struct ZextCodecHost {
    registry: Mutex<ZextRegistry>,
}

impl Default for ZextCodecHost {
    fn default() -> Self {
        Self::discover_default()
    }
}

impl ZextCodecHost {
    /// Discovers installed `extensions/*/manifest.json` without loading any native DLLs.
    pub fn discover_default() -> Self {
        let dir = std::env::var_os("ZVIEW_EXTENSIONS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("extensions")))
                    .unwrap_or_else(|| PathBuf::from("extensions"))
            });
        Self::from_dir(&dir)
    }

    pub fn from_dir(dir: &Path) -> Self {
        Self {
            registry: Mutex::new(ZextRegistry::discover(dir)),
        }
    }

    #[cfg(test)]
    pub fn supports_extension(&self, ext: &str) -> bool {
        let guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        guard.supports_extension(ext)
    }

    #[cfg(test)]
    pub fn loaded_count(&self) -> usize {
        let guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        guard.loaded_count()
    }

    pub fn list_extensions(&self) -> Vec<ZextExtensionInfo> {
        let guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .entries()
            .values()
            .map(|entry| ZextExtensionInfo {
                id: entry.manifest.id.clone(),
                name: entry.manifest.name.clone(),
                version: entry.manifest.version.clone(),
                ext_count: entry.manifest.extensions.len(),
                loaded: guard.is_loaded(&entry.manifest.id),
            })
            .collect()
    }

    pub fn decode_file_fallback(
        &self,
        path: &Path,
        include_histogram: bool,
    ) -> Result<DecodedImage, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .ok_or_else(|| "Unsupported image extension".to_string())?;
        let path_str = path
            .to_str()
            .ok_or_else(|| "Non-UTF-8 file path".to_string())?;

        let mut guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        let host = ZextHostApi::empty();
        let (plugin_name, vt_ptrs) = {
            let loaded = guard
                .get_or_load_by_extension(ext, &host)
                .ok_or_else(|| format!("Unsupported format `.{ext}` (no ZEXT codec installed)"))?
                .map_err(|e| e.to_string())?;
            let vt = loaded
                .as_image_codec()
                .ok_or_else(|| "ZEXT extension is not an ImageCodec".to_string())?;
            (loaded.manifest().name.clone(), vt)
        };

        let mut out = ZextDecodedImage::default();
        let rc = unsafe {
            (vt_ptrs.decode_file)(ZextSlice::from_bytes(path_str.as_bytes()), 0, 0, &mut out)
        };
        if rc != ZEXT_OK {
            unsafe { (vt_ptrs.free_decoded)(&mut out) };
            return Err(format!("ZEXT decode failed (code {rc})"));
        }

        let pixels = copy_raw_slice(out.buffer.pixels_ptr, out.buffer.pixels_len);
        let meta_bytes = copy_raw_slice(out.metadata_json_ptr, out.metadata_json_len);
        let (width, height, stride, latency_ms) = (
            out.buffer.width,
            out.buffer.height,
            out.buffer.stride,
            out.decode_latency_ms,
        );
        unsafe { (vt_ptrs.free_decoded)(&mut out) };

        let mut metadata = if !meta_bytes.is_empty() {
            serde_json::from_slice::<ImageMetadata>(&meta_bytes).unwrap_or_default()
        } else {
            let file_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            ImageMetadata {
                file_name: path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string(),
                file_path: path_str.to_string(),
                file_size_bytes: file_bytes,
                file_size_formatted: format_bytes_short(file_bytes),
                pixel_width: width,
                pixel_height: height,
                aspect_ratio: format_aspect_ratio(width, height),
                color_format: "Bgra32".to_string(),
                bits_per_pixel: 32,
                decode_latency_ms: latency_ms,
                decode_engine_info: plugin_name.clone(),
                ..Default::default()
            }
        };
        if !metadata.decode_engine_info.contains("ZEXT") {
            metadata.decode_engine_info = if metadata.decode_engine_info.is_empty() {
                "ZEXT Codec".to_string()
            } else {
                format!("{} · ZEXT", metadata.decode_engine_info)
            };
        }

        let histogram = if include_histogram {
            Some(compute_histogram_bgra(
                &pixels,
                width,
                height,
                stride,
                500_000,
            ))
        } else {
            None
        };

        Ok(DecodedImage {
            buffer: PixelBuffer {
                width,
                height,
                stride,
                bgra_pixels: pixels,
            },
            metadata,
            histogram,
        })
    }

    pub fn decode_thumbnail_fallback(&self, path: &Path, target_size: u32) -> Option<PixelBuffer> {
        let ext = path.extension().and_then(|e| e.to_str())?;
        let path_str = path.to_str()?;

        let mut guard = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        let host = ZextHostApi::empty();
        let loaded = guard.get_or_load_by_extension(ext, &host)?.ok()?;
        let vt = loaded.as_image_codec()?;

        let mut out = ZextDecodedImage::default();
        let rc = unsafe {
            (vt.decode_file)(
                ZextSlice::from_bytes(path_str.as_bytes()),
                target_size.clamp(32, 1024),
                0,
                &mut out,
            )
        };
        if rc != ZEXT_OK {
            unsafe { (vt.free_decoded)(&mut out) };
            return None;
        }

        let bgra_pixels = copy_raw_slice(out.buffer.pixels_ptr, out.buffer.pixels_len);
        let (width, height, stride) = (out.buffer.width, out.buffer.height, out.buffer.stride);
        unsafe { (vt.free_decoded)(&mut out) };

        Some(PixelBuffer {
            width,
            height,
            stride,
            bgra_pixels,
        })
    }
}

fn copy_raw_slice(ptr: *const u8, len: usize) -> Vec<u8> {
    if ptr.is_null() || len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
    }
}

fn format_bytes_short(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_aspect_ratio(w: u32, h: u32) -> String {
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
