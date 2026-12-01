use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};
use zero_ui::UiWaker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: SystemTime,
    pub len: u64,
}

pub fn stamp_for(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    Some(FileStamp {
        modified,
        len: meta.len(),
    })
}

struct WatchInner {
    enabled: bool,
    shutdown: bool,
    target: Option<PathBuf>,
    last_stamp: Option<FileStamp>,
    pending_reload: Option<PathBuf>,
}

pub struct FileWatcher {
    state: Arc<(Mutex<WatchInner>, Condvar)>,
    waker: Arc<OnceLock<UiWaker>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for FileWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FileWatcher {
    pub fn new() -> Self {
        let state = Arc::new((
            Mutex::new(WatchInner {
                enabled: true,
                shutdown: false,
                target: None,
                last_stamp: None,
                pending_reload: None,
            }),
            Condvar::new(),
        ));
        let waker = Arc::new(OnceLock::<UiWaker>::new());

        let state_bg = Arc::clone(&state);
        let waker_bg = Arc::clone(&waker);
        let handle = std::thread::Builder::new()
            .name("zview-watch".to_string())
            .spawn(move || {
                let (lock, cvar) = &*state_bg;
                let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if inner.shutdown {
                        break;
                    }
                    if !inner.enabled || inner.target.is_none() {
                        inner = cvar.wait(inner).unwrap_or_else(|e| e.into_inner());
                        continue;
                    }
                    let target = inner.target.clone();
                    let last = inner.last_stamp;
                    drop(inner);

                    if let Some(ref path) = target {
                        if let Some(new_stamp) = stamp_for(path) {
                            if new_stamp.len > 0 && Some(new_stamp) != last {
                                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                                if guard.target.as_ref() == Some(path) {
                                    guard.last_stamp = Some(new_stamp);
                                    guard.pending_reload = Some(path.clone());
                                    if let Some(w) = waker_bg.get() {
                                        w.wake();
                                    }
                                }
                                inner = guard;
                                let (g, _) = cvar
                                    .wait_timeout(inner, Duration::from_millis(250))
                                    .unwrap_or_else(|e| e.into_inner());
                                inner = g;
                                continue;
                            }
                        }
                    }

                    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    let (g, _) = cvar
                        .wait_timeout(guard, Duration::from_millis(250))
                        .unwrap_or_else(|e| e.into_inner());
                    inner = g;
                }
            })
            .ok();

        Self {
            state,
            waker,
            thread: handle,
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn watch(&self, path: PathBuf) {
        let stamp = stamp_for(&path);
        let (lock, cvar) = &*self.state;
        let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
        inner.target = Some(path);
        inner.last_stamp = stamp;
        inner.pending_reload = None;
        cvar.notify_all();
    }

    pub fn clear(&self) {
        let (lock, cvar) = &*self.state;
        let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
        inner.target = None;
        inner.last_stamp = None;
        inner.pending_reload = None;
        cvar.notify_all();
    }

    pub fn set_enabled(&self, enabled: bool) {
        let (lock, cvar) = &*self.state;
        let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
        inner.enabled = enabled;
        if !enabled {
            inner.pending_reload = None;
        } else if let Some(ref p) = inner.target {
            inner.last_stamp = stamp_for(p);
        }
        cvar.notify_all();
    }

    pub fn take_changed(&self) -> Option<PathBuf> {
        let (lock, _) = &*self.state;
        lock.lock().unwrap_or_else(|e| e.into_inner()).pending_reload.take()
    }
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.state;
        if let Ok(mut inner) = lock.lock() {
            inner.shutdown = true;
        }
        cvar.notify_all();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
