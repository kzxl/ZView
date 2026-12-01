use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use zero_image::{decode_file, DecodedImage, ImageLruCache};

pub const DEFAULT_CACHE_CAPACITY: usize = 16;
pub const DEFAULT_CACHE_MAX_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Default)]
pub struct CacheStats {
    pub items: usize,
    pub capacity: usize,
    pub memory_bytes: usize,
    pub hits: u64,
    pub misses: u64,
}

pub struct DecodeResponse {
    pub generation: u64,
    pub path: PathBuf,
    pub result: Result<Arc<DecodedImage>, String>,
    pub from_cache: bool,
}

struct DecodeRequest {
    generation: u64,
    path: PathBuf,
}

struct PrefetchRequest {
    generation: u64,
    paths: Vec<PathBuf>,
}

pub struct ImagePipeline {
    cache: Arc<ImageLruCache>,
    capacity: usize,
    latest_gen: Arc<AtomicU64>,
    decode_tx: mpsc::Sender<DecodeRequest>,
    prefetch_tx: mpsc::Sender<PrefetchRequest>,
    resp_rx: mpsc::Receiver<DecodeResponse>,
    hits: u64,
    misses: u64,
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
        let latest_gen = Arc::new(AtomicU64::new(0));
        let (decode_tx, decode_rx) = mpsc::channel::<DecodeRequest>();
        let (prefetch_tx, prefetch_rx) = mpsc::channel::<PrefetchRequest>();
        let (resp_tx, resp_rx) = mpsc::channel::<DecodeResponse>();

        let decode_cache = Arc::clone(&cache);
        let decode_gen = Arc::clone(&latest_gen);
        thread::spawn(move || {
            run_decode_worker(decode_rx, resp_tx, decode_cache, decode_gen);
        });

        let prefetch_cache = Arc::clone(&cache);
        let prefetch_gen = Arc::clone(&latest_gen);
        thread::spawn(move || {
            run_prefetch_worker(prefetch_rx, prefetch_cache, prefetch_gen);
        });

        Self {
            cache,
            capacity,
            latest_gen,
            decode_tx,
            prefetch_tx,
            resp_rx,
            hits: 0,
            misses: 0,
        }
    }

    pub fn try_get_cached(&mut self, path: &Path) -> Option<Arc<DecodedImage>> {
        let hit = self.cache.get(path)?;
        self.hits += 1;
        // Bump generation so any older in-flight background decode is superseded.
        self.latest_gen.fetch_add(1, Ordering::AcqRel);
        Some(hit)
    }

    pub fn request_decode(&mut self, path: PathBuf) -> u64 {
        self.misses += 1;
        let generation = self.latest_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = self.decode_tx.send(DecodeRequest { generation, path });
        generation
    }

    pub fn request_prefetch(&self, generation: u64, paths: Vec<PathBuf>) {
        if !paths.is_empty() {
            let _ = self.prefetch_tx.send(PrefetchRequest { generation, paths });
        }
    }

    pub fn current_generation(&self) -> u64 {
        self.latest_gen.load(Ordering::Acquire)
    }

    pub fn poll_latest(&self) -> Option<DecodeResponse> {
        let active_gen = self.latest_gen.load(Ordering::Acquire);
        let mut latest = None;
        for resp in self.resp_rx.try_iter() {
            if resp.generation == active_gen {
                latest = Some(resp);
            }
        }
        latest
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

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            items: self.cache.len(),
            capacity: self.capacity,
            memory_bytes: self.cache.memory_usage_bytes(),
            hits: self.hits,
            misses: self.misses,
        }
    }
}

fn run_decode_worker(
    rx: mpsc::Receiver<DecodeRequest>,
    tx: mpsc::Sender<DecodeResponse>,
    cache: Arc<ImageLruCache>,
    latest_gen: Arc<AtomicU64>,
) {
    while let Ok(mut req) = rx.recv() {
        for newer in rx.try_iter() {
            req = newer;
        }
        if req.generation != latest_gen.load(Ordering::Acquire) {
            continue;
        }

        let (result, from_cache) = if let Some(cached) = cache.get(&req.path) {
            (Ok(cached), true)
        } else {
            match decode_file(&req.path, true, true) {
                Ok(decoded) => {
                    let arc = Arc::new(decoded);
                    cache.put(req.path.clone(), Arc::clone(&arc));
                    (Ok(arc), false)
                }
                Err(e) => (Err(e.to_string()), false),
            }
        };

        if req.generation == latest_gen.load(Ordering::Acquire) {
            let _ = tx.send(DecodeResponse {
                generation: req.generation,
                path: req.path,
                result,
                from_cache,
            });
        }
    }
}

fn run_prefetch_worker(
    rx: mpsc::Receiver<PrefetchRequest>,
    cache: Arc<ImageLruCache>,
    latest_gen: Arc<AtomicU64>,
) {
    while let Ok(mut req) = rx.recv() {
        for newer in rx.try_iter() {
            req = newer;
        }

        for batch in req.paths.chunks(2) {
            if req.generation != latest_gen.load(Ordering::Acquire) {
                break;
            }
            cache.prefetch_parallel(batch);
        }
    }
}
