use super::gpu_cache::GpuTextureCache;
use super::zext_host::ZextCodecHost;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;
#[cfg(test)]
use std::time::Instant;
use zero_concurrency::{channel, GenerationGate, WorkStealingPool, ZeroReceiver, ZeroSender};
use zero_image::{decode_thumbnail, resize_pixel_buffer, ImageLruCache, PixelBuffer};
use zero_ui::{ImageHandle, UiContext, UiWaker};

pub const THUMB_SIZE_PX: u32 = 128;
pub const MAX_THUMB_VRAM_ITEMS: usize = 96;
pub const MAX_THUMB_VRAM_BYTES: usize = 24 * 1024 * 1024;
const MAX_THUMB_IN_FLIGHT: usize = 48;
const MAX_UPLOADS_PER_FRAME: usize = 4;

struct ThumbResult {
    generation: u64,
    path: PathBuf,
    buffer: Option<Arc<PixelBuffer>>,
}

pub struct ThumbnailEngine {
    pool: WorkStealingPool,
    gate: GenerationGate,
    waker: Arc<OnceLock<UiWaker>>,
    ram_cache: Option<Arc<ImageLruCache>>,
    zext_host: Option<Arc<ZextCodecHost>>,
    wanted: Arc<RwLock<HashSet<PathBuf>>>,
    tx: ZeroSender<ThumbResult>,
    rx: ZeroReceiver<ThumbResult>,
    in_flight: HashSet<PathBuf>,
    gpu_thumbs: GpuTextureCache,
}

impl Default for ThumbnailEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbnailEngine {
    pub fn new() -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(2);
        let (tx, rx) = channel::<ThumbResult>(256);
        Self {
            pool: WorkStealingPool::new(threads),
            gate: GenerationGate::new(),
            waker: Arc::new(OnceLock::new()),
            ram_cache: None,
            zext_host: None,
            wanted: Arc::new(RwLock::new(HashSet::new())),
            tx,
            rx,
            in_flight: HashSet::new(),
            gpu_thumbs: GpuTextureCache::new(MAX_THUMB_VRAM_ITEMS, MAX_THUMB_VRAM_BYTES),
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn attach_ram_cache(&mut self, cache: Arc<ImageLruCache>) {
        self.ram_cache = Some(cache);
    }

    pub fn attach_zext_host(&mut self, host: Arc<ZextCodecHost>) {
        self.zext_host = Some(host);
    }

    pub fn invalidate_pending(&mut self) {
        self.gate.advance();
        self.in_flight.clear();
        self.wanted.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    #[inline]
    pub fn peek_handle(&self, path: &Path) -> Option<(ImageHandle, (u32, u32))> {
        self.gpu_thumbs.peek(path)
    }

    #[cfg(test)]
    pub fn cached_count(&self) -> usize {
        self.gpu_thumbs.len()
    }

    pub fn evict(&mut self, path: &Path, ctx: &mut UiContext) {
        self.in_flight.remove(path);
        self.gpu_thumbs.remove(path, ctx);
    }

    pub fn request_visible(&mut self, paths: &[PathBuf]) {
        {
            let mut w = self.wanted.write().unwrap_or_else(|e| e.into_inner());
            w.clear();
            w.extend(paths.iter().cloned());
        }

        let gen_token = self.gate.current();
        for path in paths {
            if self.in_flight.len() >= MAX_THUMB_IN_FLIGHT {
                break;
            }
            if self.gpu_thumbs.peek(path).is_some() || self.in_flight.contains(path) {
                continue;
            }
            self.in_flight.insert(path.clone());
            let job_path = path.clone();
            let tx = self.tx.clone();
            let waker = Arc::clone(&self.waker);
            let gate_ref = self.gate.clone();
            let ram_ref = self.ram_cache.clone();
            let zext_ref = self.zext_host.clone();
            let wanted_ref = Arc::clone(&self.wanted);

            self.pool.execute_if_current(&self.gate, gen_token, move || {
                let still_wanted = wanted_ref
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains(&job_path);
                if !still_wanted {
                    let _ = tx.send_drop_oldest(ThumbResult {
                        generation: 0,
                        path: job_path,
                        buffer: None,
                    });
                    return;
                }

                let buffer = if let Some(decoded) = ram_ref.as_ref().and_then(|c| c.get(&job_path)) {
                    resize_pixel_buffer(&decoded.buffer, THUMB_SIZE_PX)
                        .ok()
                        .map(Arc::new)
                } else if let Ok(buf) = decode_thumbnail(&job_path, THUMB_SIZE_PX) {
                    Some(Arc::new(buf))
                } else {
                    zext_ref
                        .as_ref()
                        .and_then(|h| h.decode_thumbnail_fallback(&job_path, THUMB_SIZE_PX))
                        .map(Arc::new)
                };

                let out_gen = if gate_ref.is_current(gen_token) {
                    gen_token
                } else {
                    0
                };
                let out_buf = if out_gen == gen_token { buffer } else { None };
                let _ = tx.send_drop_oldest(ThumbResult {
                    generation: out_gen,
                    path: job_path,
                    buffer: out_buf,
                });
                if let Some(w) = waker.get() {
                    w.wake();
                }
            });
        }
    }

    pub fn poll_uploads(&mut self, ctx: &mut UiContext) -> usize {
        let active_gen = self.gate.current();
        let mut uploaded = 0usize;
        while uploaded < MAX_UPLOADS_PER_FRAME {
            match self.rx.try_recv() {
                Ok(res) => {
                    self.in_flight.remove(&res.path);
                    if res.generation == active_gen {
                        if let Some(buf) = res.buffer {
                            let handle = ctx.upload_buffer_arc(Arc::clone(&buf));
                            let size = (buf.width, buf.height);
                            self.gpu_thumbs.insert(res.path, handle, size, ctx);
                            uploaded += 1;
                        }
                    }
                }
                Err(_) => break,
            }
        }
        if uploaded >= MAX_UPLOADS_PER_FRAME {
            ctx.request_redraw_after(Duration::from_millis(4));
        }
        uploaded
    }

    #[cfg(test)]
    pub fn wait_for_idle(&mut self, timeout: Duration, ctx: &mut UiContext) {
        let deadline = Instant::now() + timeout;
        while !self.in_flight.is_empty() {
            self.poll_uploads(ctx);
            if self.in_flight.is_empty() {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let wait = (deadline - now).min(Duration::from_millis(50));
            if let Ok(res) = self.rx.recv_timeout(wait) {
                self.in_flight.remove(&res.path);
                if res.generation == self.gate.current() {
                    if let Some(buf) = res.buffer {
                        let handle = ctx.upload_buffer_arc(Arc::clone(&buf));
                        let size = (buf.width, buf.height);
                        self.gpu_thumbs.insert(res.path, handle, size, ctx);
                    }
                }
            }
        }
    }
}
