use super::zext_host::ZextCodecHost;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use zero_concurrency::{channel, DedicatedWorker, GenerationGate, WorkerMode, ZeroReceiver};
use zero_image::{
    compute_histogram_bgra, decode_file, decode_thumbnail, scan_directory_fast, DecodeError,
    DecodedImage, HistogramData, ImageLruCache, PixelBuffer, SortBy, SortDirection,
};
use zero_ui::UiWaker;

pub const DEFAULT_CACHE_CAPACITY: usize = 16;
pub const DEFAULT_CACHE_MAX_BYTES: usize = 512 * 1024 * 1024;
const FAST_PREVIEW_MIN_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Default)]
pub struct CacheStats {
    pub items: usize,
    pub capacity: usize,
    pub memory_bytes: usize,
    #[cfg(test)]
    pub hits: u64,
}

pub struct DecodeResponse {
    pub generation: u64,
    pub path: PathBuf,
    pub result: Result<Arc<DecodedImage>, String>,
    pub from_cache: bool,
}

pub struct PreviewResponse {
    pub generation: u64,
    pub path: PathBuf,
    pub buffer: Arc<PixelBuffer>,
}

pub struct HistogramResponse {
    pub generation: u64,
    pub path: PathBuf,
    pub histogram: HistogramData,
}

pub struct DirScanResponse {
    pub generation: u64,
    pub target_file: PathBuf,
    pub files: Vec<PathBuf>,
}

struct DecodeRequest {
    generation: u64,
    path: PathBuf,
    include_histogram: bool,
}

struct PrefetchRequest {
    generation: u64,
    paths: Vec<PathBuf>,
    include_histogram: bool,
}

struct HistogramRequest {
    generation: u64,
    path: PathBuf,
    decoded: Arc<DecodedImage>,
}

struct DirScanRequest {
    generation: u64,
    dir: PathBuf,
    target_file: PathBuf,
    sort_by: SortBy,
    sort_dir: SortDirection,
}

/// Normalizes path separators and dot components so cache keys match across CLI and directory scans.
#[inline]
pub fn normalize_path_key(path: &Path) -> PathBuf {
    path.components().collect()
}

pub struct ImagePipeline {
    cache: Arc<ImageLruCache>,
    zext_host: Arc<ZextCodecHost>,
    capacity: usize,
    gate: GenerationGate,
    dir_gate: GenerationGate,
    waker: Arc<OnceLock<UiWaker>>,
    decode_worker: DedicatedWorker<DecodeRequest>,
    prefetch_worker: DedicatedWorker<PrefetchRequest>,
    hist_worker: DedicatedWorker<HistogramRequest>,
    dir_worker: DedicatedWorker<DirScanRequest>,
    resp_rx: ZeroReceiver<DecodeResponse>,
    preview_rx: ZeroReceiver<PreviewResponse>,
    hist_rx: ZeroReceiver<HistogramResponse>,
    dir_rx: ZeroReceiver<DirScanResponse>,
    #[cfg(test)]
    hits: u64,
}

impl Default for ImagePipeline {
    fn default() -> Self {
        Self::new(DEFAULT_CACHE_CAPACITY, DEFAULT_CACHE_MAX_BYTES)
    }
}

impl ImagePipeline {
    pub fn new(capacity: usize, max_memory_bytes: usize) -> Self {
        let capacity = capacity.max(2);
        let cache = Arc::new(ImageLruCache::new(capacity, max_memory_bytes));
        let zext_host = Arc::new(ZextCodecHost::discover_default());
        let gate = GenerationGate::new();
        let dir_gate = GenerationGate::new();
        let waker = Arc::new(OnceLock::<UiWaker>::new());
        let (resp_tx, resp_rx) = channel::<DecodeResponse>(64);
        let (preview_tx, preview_rx) = channel::<PreviewResponse>(16);
        let (hist_tx, hist_rx) = channel::<HistogramResponse>(8);
        let (dir_tx, dir_rx) = channel::<DirScanResponse>(16);

        let decode_cache = Arc::clone(&cache);
        let decode_zext = Arc::clone(&zext_host);
        let decode_gate = gate.clone();
        let decode_waker = Arc::clone(&waker);
        let decode_worker = DedicatedWorker::spawn(
            "zview-decode",
            64,
            WorkerMode::LatestWins,
            move |req: DecodeRequest| {
                if !decode_gate.is_current(req.generation) {
                    return;
                }
                let (result, from_cache) = if let Some(cached) = decode_cache.get(&req.path) {
                    (Ok(cached), true)
                } else {
                    let file_len = std::fs::metadata(&req.path).map(|m| m.len()).unwrap_or(0);
                    if file_len >= FAST_PREVIEW_MIN_BYTES {
                        let preview_buf = match decode_thumbnail(&req.path, 512) {
                            Ok(buf) => Some(buf),
                            Err(
                                DecodeError::Unsupported(_) | DecodeError::NeedsPlatformCodec(_),
                            ) => decode_zext.decode_thumbnail_fallback(&req.path, 512),
                            Err(_) => None,
                        };
                        if let Some(buf) = preview_buf {
                            if decode_gate.is_current(req.generation) {
                                let _ = preview_tx.send_drop_oldest(PreviewResponse {
                                    generation: req.generation,
                                    path: req.path.clone(),
                                    buffer: Arc::new(buf),
                                });
                                if let Some(w) = decode_waker.get() {
                                    w.wake();
                                }
                            }
                        }
                    }
                    if !decode_gate.is_current(req.generation) {
                        return;
                    }
                    let decoded_res = match decode_file(&req.path, true, req.include_histogram) {
                        Ok(decoded) => Ok(decoded),
                        Err(
                            DecodeError::Unsupported(_) | DecodeError::NeedsPlatformCodec(_),
                        ) => decode_zext.decode_file_fallback(&req.path, req.include_histogram),
                        Err(e) => Err(e.to_string()),
                    };
                    match decoded_res {
                        Ok(decoded) => {
                            let arc = Arc::new(decoded);
                            decode_cache.put(req.path.clone(), Arc::clone(&arc));
                            (Ok(arc), false)
                        }
                        Err(e) => (Err(e), false),
                    }
                };
                if decode_gate.is_current(req.generation) {
                    let _ = resp_tx.send_drop_oldest(DecodeResponse {
                        generation: req.generation,
                        path: req.path,
                        result,
                        from_cache,
                    });
                    if let Some(w) = decode_waker.get() {
                        w.wake();
                    }
                }
            },
        );

        let prefetch_cache = Arc::clone(&cache);
        let prefetch_zext = Arc::clone(&zext_host);
        let prefetch_gate = gate.clone();
        let prefetch_worker = DedicatedWorker::spawn(
            "zview-prefetch",
            32,
            WorkerMode::LatestWins,
            move |req: PrefetchRequest| {
                for path in &req.paths {
                    if !prefetch_gate.is_current(req.generation) {
                        break;
                    }
                    if prefetch_cache.get(path).is_some() {
                        continue;
                    }
                    let decoded_opt = match decode_file(path, true, req.include_histogram) {
                        Ok(decoded) => Some(decoded),
                        Err(
                            DecodeError::Unsupported(_) | DecodeError::NeedsPlatformCodec(_),
                        ) => prefetch_zext
                            .decode_file_fallback(path, req.include_histogram)
                            .ok(),
                        Err(_) => None,
                    };
                    if let Some(decoded) = decoded_opt {
                        if prefetch_gate.is_current(req.generation) {
                            prefetch_cache.put(path.clone(), Arc::new(decoded));
                        }
                    }
                }
            },
        );

        let hist_gate = gate.clone();
        let hist_waker = Arc::clone(&waker);
        let hist_worker = DedicatedWorker::spawn(
            "zview-hist",
            8,
            WorkerMode::LatestWins,
            move |req: HistogramRequest| {
                if !hist_gate.is_current(req.generation) {
                    return;
                }
                let buf = &req.decoded.buffer;
                let histogram = compute_histogram_bgra(
                    &buf.bgra_pixels,
                    buf.width,
                    buf.height,
                    buf.stride,
                    500_000,
                );
                if hist_gate.is_current(req.generation) {
                    let _ = hist_tx.send_drop_oldest(HistogramResponse {
                        generation: req.generation,
                        path: req.path,
                        histogram,
                    });
                    if let Some(w) = hist_waker.get() {
                        w.wake();
                    }
                }
            },
        );

        let scan_gate = dir_gate.clone();
        let scan_waker = Arc::clone(&waker);
        let dir_worker = DedicatedWorker::spawn(
            "zview-dirscan",
            8,
            WorkerMode::LatestWins,
            move |req: DirScanRequest| {
                if !scan_gate.is_current(req.generation) {
                    return;
                }
                let raw = scan_directory_fast(&req.dir, req.sort_by, req.sort_dir);
                let files: Vec<PathBuf> = raw.into_iter().map(|p| normalize_path_key(&p)).collect();
                if scan_gate.is_current(req.generation) {
                    let _ = dir_tx.send_drop_oldest(DirScanResponse {
                        generation: req.generation,
                        target_file: req.target_file,
                        files,
                    });
                    if let Some(w) = scan_waker.get() {
                        w.wake();
                    }
                }
            },
        );

        Self {
            cache,
            zext_host,
            capacity,
            gate,
            dir_gate,
            waker,
            decode_worker,
            prefetch_worker,
            hist_worker,
            dir_worker,
            resp_rx,
            preview_rx,
            hist_rx,
            dir_rx,
            #[cfg(test)]
            hits: 0,
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn cache_arc(&self) -> Arc<ImageLruCache> {
        Arc::clone(&self.cache)
    }

    pub fn zext_host_arc(&self) -> Arc<ZextCodecHost> {
        Arc::clone(&self.zext_host)
    }

    pub fn zext_host(&self) -> &ZextCodecHost {
        &self.zext_host
    }

    pub fn try_get_cached(&mut self, path: &Path) -> Option<Arc<DecodedImage>> {
        let hit = self.cache.get(path)?;
        #[cfg(test)]
        {
            self.hits += 1;
        }
        self.gate.advance();
        Some(hit)
    }

    pub fn evict(&self, path: &Path) {
        self.cache.remove(path);
    }

    pub fn request_decode(&mut self, path: PathBuf, include_histogram: bool) -> u64 {
        let generation = self.gate.advance();
        let _ = self.decode_worker.send_latest(DecodeRequest {
            generation,
            path,
            include_histogram,
        });
        generation
    }

    pub fn request_prefetch(&self, generation: u64, paths: Vec<PathBuf>, include_histogram: bool) {
        if !paths.is_empty() {
            let _ = self.prefetch_worker.send_latest(PrefetchRequest {
                generation,
                paths,
                include_histogram,
            });
        }
    }

    pub fn request_histogram(&self, generation: u64, path: PathBuf, decoded: Arc<DecodedImage>) {
        let _ = self.hist_worker.send_latest(HistogramRequest {
            generation,
            path,
            decoded,
        });
    }

    pub fn request_dir_scan(
        &self,
        dir: PathBuf,
        target_file: PathBuf,
        sort_by: SortBy,
        sort_dir: SortDirection,
    ) -> u64 {
        let generation = self.dir_gate.advance();
        let _ = self.dir_worker.send_latest(DirScanRequest {
            generation,
            dir,
            target_file,
            sort_by,
            sort_dir,
        });
        generation
    }

    pub fn current_generation(&self) -> u64 {
        self.gate.current()
    }

    pub fn poll_latest(&self) -> Option<DecodeResponse> {
        drain_latest_matching(&self.resp_rx, |r| r.generation, self.gate.current())
    }

    pub fn poll_preview(&self) -> Option<PreviewResponse> {
        drain_latest_matching(&self.preview_rx, |r| r.generation, self.gate.current())
    }

    pub fn poll_histogram(&self) -> Option<HistogramResponse> {
        drain_latest_matching(&self.hist_rx, |r| r.generation, self.gate.current())
    }

    pub fn poll_dir_scan(&self) -> Option<DirScanResponse> {
        drain_latest_matching(&self.dir_rx, |r| r.generation, self.dir_gate.current())
    }

    pub fn wait_for_generation(&self, generation: u64, timeout: Duration) -> Option<DecodeResponse> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            match self.resp_rx.recv_timeout(deadline - now) {
                Ok(resp) if resp.generation == generation => return Some(resp),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
    }

    pub fn wait_for_dir_scan(&self, generation: u64, timeout: Duration) -> Option<DirScanResponse> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            match self.dir_rx.recv_timeout(deadline - now) {
                Ok(resp) if resp.generation == generation => return Some(resp),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            items: self.cache.len(),
            capacity: self.capacity,
            memory_bytes: self.cache.memory_usage_bytes(),
            #[cfg(test)]
            hits: self.hits,
        }
    }
}

fn drain_latest_matching<T>(
    rx: &ZeroReceiver<T>,
    get_gen: impl Fn(&T) -> u64,
    active: u64,
) -> Option<T> {
    let mut latest = None;
    while let Ok(item) = rx.try_recv() {
        if get_gen(&item) == active {
            latest = Some(item);
        }
    }
    latest
}
