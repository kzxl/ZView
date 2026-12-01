use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use zero_concurrency::{channel, DedicatedWorker, GenerationGate, WorkerMode, ZeroReceiver};
use zero_image::{decode_animation, AnimationFrame};
use zero_ui::{ImageHandle, UiContext, UiWaker};

struct AnimLoadRequest {
    generation: u64,
    path: PathBuf,
}

struct AnimLoadResponse {
    generation: u64,
    path: PathBuf,
    frames: Vec<AnimationFrame>,
}

struct TimerState {
    shutdown: bool,
    playing: bool,
    wake_at: Instant,
}

pub struct AnimationPlayer {
    gate: GenerationGate,
    worker: DedicatedWorker<AnimLoadRequest>,
    rx: ZeroReceiver<AnimLoadResponse>,
    waker: Arc<OnceLock<UiWaker>>,
    timer_state: Arc<(Mutex<TimerState>, Condvar)>,
    timer_thread: Option<JoinHandle<()>>,
    path: Option<PathBuf>,
    frames: Vec<(Arc<zero_image::PixelBuffer>, u32)>,
    handles: Vec<Option<ImageHandle>>,
    frame_index: usize,
    playing: bool,
    next_frame_at: Instant,
}

impl Default for AnimationPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimationPlayer {
    pub fn new() -> Self {
        let gate = GenerationGate::new();
        let waker = Arc::new(OnceLock::<UiWaker>::new());
        let (tx, rx) = channel::<AnimLoadResponse>(8);

        let bg_gate = gate.clone();
        let bg_waker = Arc::clone(&waker);
        let worker = DedicatedWorker::spawn(
            "zview-anim",
            8,
            WorkerMode::LatestWins,
            move |req: AnimLoadRequest| {
                if !bg_gate.is_current(req.generation) {
                    return;
                }
                if let Ok(Some(anim)) = decode_animation(&req.path) {
                    if bg_gate.is_current(req.generation) {
                        let _ = tx.send(AnimLoadResponse {
                            generation: req.generation,
                            path: req.path,
                            frames: anim.frames,
                        });
                        if let Some(w) = bg_waker.get() {
                            w.wake();
                        }
                    }
                }
            },
        );

        let timer_state = Arc::new((
            Mutex::new(TimerState {
                shutdown: false,
                playing: false,
                wake_at: Instant::now(),
            }),
            Condvar::new(),
        ));
        let ts_bg = Arc::clone(&timer_state);
        let waker_bg = Arc::clone(&waker);
        let timer_thread = std::thread::Builder::new()
            .name("zview-anim-tick".to_string())
            .spawn(move || {
                let (lock, cvar) = &*ts_bg;
                let mut st = lock.lock().unwrap();
                loop {
                    if st.shutdown {
                        break;
                    }
                    if !st.playing {
                        st = cvar.wait(st).unwrap();
                        continue;
                    }
                    let now = Instant::now();
                    if now >= st.wake_at {
                        st.playing = false;
                        if let Some(w) = waker_bg.get() {
                            w.wake();
                        }
                        continue;
                    }
                    let wait = st.wake_at.saturating_duration_since(now);
                    let (g, _) = cvar.wait_timeout(st, wait).unwrap();
                    st = g;
                }
            })
            .ok();

        Self {
            gate,
            worker,
            rx,
            waker,
            timer_state,
            timer_thread,
            path: None,
            frames: Vec::new(),
            handles: Vec::new(),
            frame_index: 0,
            playing: false,
            next_frame_at: Instant::now(),
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn request_for_path(&mut self, path: &Path, ctx: &mut UiContext) {
        self.clear(ctx);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "gif" | "webp") {
            return;
        }
        let gen = self.gate.advance();
        self.path = Some(path.to_path_buf());
        let _ = self.worker.send(AnimLoadRequest {
            generation: gen,
            path: path.to_path_buf(),
        });
    }

    pub fn clear(&mut self, ctx: &mut UiContext) {
        self.gate.advance();
        for handle in self.handles.drain(..).flatten() {
            ctx.remove_image(handle);
        }
        self.frames.clear();
        self.path = None;
        self.frame_index = 0;
        self.playing = false;
        self.sync_timer();
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    pub fn frame_info(&self) -> Option<(usize, usize, bool)> {
        if self.frames.len() <= 1 {
            None
        } else {
            Some((self.frame_index + 1, self.frames.len(), self.playing))
        }
    }

    pub fn toggle_play(&mut self) {
        if self.frames.len() <= 1 {
            return;
        }
        self.playing = !self.playing;
        if self.playing {
            let delay = self.frames[self.frame_index].1;
            self.next_frame_at = Instant::now() + Duration::from_millis(delay as u64);
        }
        self.sync_timer();
    }

    pub fn step_frame(
        &mut self,
        delta: isize,
        ctx: &mut UiContext,
    ) -> Option<(ImageHandle, (u32, u32))> {
        let len = self.frames.len();
        if len <= 1 {
            return None;
        }
        self.playing = false;
        self.sync_timer();
        self.frame_index = ((self.frame_index as isize + delta).rem_euclid(len as isize)) as usize;
        Some(self.ensure_current_handle(ctx))
    }

    pub fn poll_and_tick(&mut self, ctx: &mut UiContext) -> Option<(ImageHandle, (u32, u32))> {
        let active_gen = self.gate.current();
        while let Ok(resp) = self.rx.try_recv() {
            if resp.generation == active_gen && self.path.as_ref() == Some(&resp.path) {
                self.install_frames(resp.frames, ctx);
            }
        }

        if !self.playing || self.frames.len() <= 1 {
            return None;
        }
        let now = Instant::now();
        if now < self.next_frame_at {
            return None;
        }
        self.frame_index = (self.frame_index + 1) % self.frames.len();
        let delay = self.frames[self.frame_index].1;
        self.next_frame_at = now + Duration::from_millis(delay as u64);
        self.sync_timer();
        Some(self.ensure_current_handle(ctx))
    }

    fn install_frames(&mut self, frames: Vec<AnimationFrame>, ctx: &mut UiContext) {
        for h in self.handles.drain(..).flatten() {
            ctx.remove_image(h);
        }
        if frames.len() <= 1 {
            self.frames.clear();
            self.playing = false;
            self.sync_timer();
            return;
        }
        self.frames = frames
            .into_iter()
            .map(|f| (Arc::new(f.buffer), f.delay_ms))
            .collect();
        self.handles = vec![None; self.frames.len()];
        self.frame_index = 0;
        self.playing = true;
        self.next_frame_at = Instant::now() + Duration::from_millis(self.frames[0].1 as u64);
        self.sync_timer();
    }

    fn ensure_current_handle(&mut self, ctx: &mut UiContext) -> (ImageHandle, (u32, u32)) {
        let idx = self.frame_index;
        let (ref buf, _) = self.frames[idx];
        let size = (buf.width, buf.height);
        let handle = if let Some(h) = self.handles[idx] {
            h
        } else {
            let h = ctx.upload_buffer_arc(Arc::clone(buf));
            self.handles[idx] = Some(h);
            h
        };
        (handle, size)
    }

    fn sync_timer(&self) {
        let (lock, cvar) = &*self.timer_state;
        if let Ok(mut st) = lock.lock() {
            st.playing = self.playing && self.frames.len() > 1;
            st.wake_at = self.next_frame_at;
        }
        cvar.notify_all();
    }

    #[cfg(test)]
    pub fn wait_for_load(&mut self, timeout: Duration, ctx: &mut UiContext) -> bool {
        let active_gen = self.gate.current();
        let deadline = Instant::now() + timeout;
        while self.frames.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            if let Ok(resp) = self.rx.recv_timeout(deadline - now) {
                if resp.generation == active_gen && self.path.as_ref() == Some(&resp.path) {
                    self.install_frames(resp.frames, ctx);
                    return !self.frames.is_empty();
                }
            }
        }
        true
    }
}

impl Drop for AnimationPlayer {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.timer_state;
        if let Ok(mut st) = lock.lock() {
            st.shutdown = true;
        }
        cvar.notify_all();
        if let Some(h) = self.timer_thread.take() {
            let _ = h.join();
        }
    }
}
