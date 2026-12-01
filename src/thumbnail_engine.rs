use crate::gpu_cache::GpuTextureCache;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
#[cfg(test)]
use std::time::{Duration, Instant};
use zero_concurrency::{channel, GenerationGate, WorkStealingPool, ZeroReceiver, ZeroSender};
use zero_image::{decode_thumbnail, PixelBuffer};
use zero_ui::{ImageHandle, UiContext, UiWaker};

pub const THUMB_SIZE_PX: u32 = 128;
pub const MAX_THUMB_VRAM_ITEMS: usize = 96;
pub const MAX_THUMB_VRAM_BYTES: usize = 24 * 1024 * 1024;

struct ThumbResult {
    generation: u64,
    path: PathBuf,
    buffer: Option<Arc<PixelBuffer>>,
}

pub struct ThumbnailEngine {
    pool: WorkStealingPool,
    gate: GenerationGate,
    waker: Arc<OnceLock<UiWaker>>,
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
            tx,
            rx,
            in_flight: HashSet::new(),
            gpu_thumbs: GpuTextureCache::new(MAX_THUMB_VRAM_ITEMS, MAX_THUMB_VRAM_BYTES),
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn invalidate_pending(&mut self) {
        self.gate.advance();
        self.in_flight.clear();
    }

    #[inline]
    pub fn peek_handle(&self, path: &Path) -> Option<(ImageHandle, (u32, u32))> {
        self.gpu_thumbs.peek(path)
    }

    pub fn cached_count(&self) -> usize {
        self.gpu_thumbs.len()
    }

    pub fn evict(&mut self, path: &Path, ctx: &mut UiContext) {
        self.in_flight.remove(path);
        self.gpu_thumbs.remove(path, ctx);
    }

    pub fn request_visible(&mut self, paths: &[PathBuf]) {
        let gen_token = self.gate.current();
        for path in paths {
            if self.gpu_thumbs.peek(path).is_some() || self.in_flight.contains(path) {
                continue;
            }
            self.in_flight.insert(path.clone());
            let job_path = path.clone();
            let tx = self.tx.clone();
            let waker = Arc::clone(&self.waker);
            let gate_ref = self.gate.clone();

            self.pool.execute_if_current(&gate_ref, gen_token, move || {
                let buffer = decode_thumbnail(&job_path, THUMB_SIZE_PX).ok().map(Arc::new);
                let _ = tx.send(ThumbResult {
                    generation: gen_token,
                    path: job_path,
                    buffer,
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
        while uploaded < 16 {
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
