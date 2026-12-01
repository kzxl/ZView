use crate::ZViewApp;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;
use zero_ui::{
    box_el, col, compute_image_rect, image_el, row, spacer, text, z_badge, z_button_ghost,
    ChannelMode, CursorKind, Element, ImageFit, ImageHandle, UiContext, UiWaker,
};

pub const ACT_CYCLE_CHANNEL: u64 = 47;
pub const ACT_TOGGLE_LOUPE: u64 = 48;
pub const ACT_TOGGLE_COMPARE: u64 = 49;
pub const ACT_COMPARE_DRAG: u64 = 50;
pub const ACT_COMPARE_LEFT: u64 = 51;
pub const ACT_COMPARE_RIGHT: u64 = 52;
pub const ACT_TOGGLE_SLIDESHOW: u64 = 53;
pub const ACT_SET_SLIDE_2S: u64 = 54;
pub const ACT_SET_SLIDE_3S: u64 = 55;
pub const ACT_SET_SLIDE_5S: u64 = 56;
pub const ACT_SET_SLIDE_10S: u64 = 57;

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

struct SlideTimerInner {
    shutdown: bool,
    active: bool,
    interval_secs: u32,
    pending_tick: bool,
}

pub struct SlideshowTimer {
    state: Arc<(Mutex<SlideTimerInner>, Condvar)>,
    waker: Arc<OnceLock<UiWaker>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for SlideshowTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl SlideshowTimer {
    pub fn new() -> Self {
        let state = Arc::new((
            Mutex::new(SlideTimerInner {
                shutdown: false,
                active: false,
                interval_secs: 3,
                pending_tick: false,
            }),
            Condvar::new(),
        ));
        let waker = Arc::new(OnceLock::<UiWaker>::new());

        let st_bg = Arc::clone(&state);
        let wk_bg = Arc::clone(&waker);
        let thread = std::thread::Builder::new()
            .name("zview-slideshow".to_string())
            .spawn(move || {
                let (lock, cvar) = &*st_bg;
                let mut st = lock.lock().unwrap();
                loop {
                    if st.shutdown {
                        break;
                    }
                    if !st.active {
                        st = cvar.wait(st).unwrap();
                        continue;
                    }
                    let wait = Duration::from_secs(st.interval_secs.clamp(1, 60) as u64);
                    let (mut g, res) = cvar.wait_timeout(st, wait).unwrap();
                    if res.timed_out() && g.active && !g.shutdown {
                        g.pending_tick = true;
                        if let Some(w) = wk_bg.get() {
                            w.wake();
                        }
                    }
                    st = g;
                }
            })
            .ok();

        Self {
            state,
            waker,
            thread,
        }
    }

    pub fn attach_waker(&self, waker: UiWaker) {
        let _ = self.waker.set(waker);
    }

    pub fn set_active(&self, active: bool, interval_secs: u32) {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.active = active;
        st.interval_secs = interval_secs.clamp(1, 60);
        if !active {
            st.pending_tick = false;
        }
        cvar.notify_all();
    }

    pub fn is_active(&self) -> bool {
        self.state.0.lock().unwrap().active
    }

    pub fn take_tick(&self) -> bool {
        let mut st = self.state.0.lock().unwrap();
        if st.pending_tick {
            st.pending_tick = false;
            true
        } else {
            false
        }
    }
}

impl Drop for SlideshowTimer {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.state;
        if let Ok(mut st) = lock.lock() {
            st.shutdown = true;
        }
        cvar.notify_all();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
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

impl ZViewApp {
    pub(crate) fn handle_pro_action(&mut self, action: u64, ctx: &mut UiContext) -> bool {
        match action {
            ACT_CYCLE_CHANNEL => {
                self.pro.channel = self.pro.channel.cycle();
            }
            ACT_TOGGLE_LOUPE => {
                self.pro.loupe_open = !self.pro.loupe_open;
            }
            ACT_TOGGLE_COMPARE => self.toggle_compare(ctx),
            ACT_COMPARE_LEFT => {
                if self.pro.compare.active {
                    self.pro.compare.split_ratio = (self.pro.compare.split_ratio - 0.05).clamp(0.05, 0.95);
                }
            }
            ACT_COMPARE_RIGHT => {
                if self.pro.compare.active {
                    self.pro.compare.split_ratio = (self.pro.compare.split_ratio + 0.05).clamp(0.05, 0.95);
                }
            }
            ACT_TOGGLE_SLIDESHOW => {
                let next = !self.pro.slideshow.is_active();
                self.pro.slideshow.set_active(next, self.pro.slideshow_secs);
                let msg = if next {
                    self.tr().notice_slide_on
                } else {
                    self.tr().notice_slide_off
                };
                self.set_notice(msg);
            }
            ACT_SET_SLIDE_2S => self.set_slideshow_secs(2, ctx),
            ACT_SET_SLIDE_3S => self.set_slideshow_secs(3, ctx),
            ACT_SET_SLIDE_5S => self.set_slideshow_secs(5, ctx),
            ACT_SET_SLIDE_10S => self.set_slideshow_secs(10, ctx),
            _ => return false,
        }
        true
    }

    fn set_slideshow_secs(&mut self, secs: u32, ctx: &UiContext) {
        self.pro.slideshow_secs = secs;
        let active = self.pro.slideshow.is_active();
        self.pro.slideshow.set_active(active, secs);
        self.save_config_if_enabled(ctx);
    }

    pub(crate) fn handle_compare_drag(&mut self, x: f32, ctx: &UiContext) {
        if !self.pro.compare.active {
            return;
        }
        let vp = self.viewport_rect(ctx);
        self.pro.compare.split_ratio = ((x - vp.x) / vp.w.max(1.0)).clamp(0.05, 0.95);
    }

    pub(crate) fn toggle_compare(&mut self, ctx: &mut UiContext) {
        if self.pro.compare.active {
            self.pro.compare.active = false;
            if let Some(slot) = self.pro.compare.slot_a.take() {
                ctx.remove_image(slot.handle);
            }
            self.set_notice(self.tr().notice_compare_off);
            return;
        }
        let Some(ref decoded) = self.viewport.current_decoded else {
            return;
        };
        let handle_a = ctx.upload_decoded_arc(Arc::clone(decoded));
        let label = self
            .viewport
            .metadata
            .as_ref()
            .map(|m| m.file_name.clone())
            .unwrap_or_else(|| "A".to_string());
        self.pro.compare.slot_a = Some(CompareSlot {
            handle: handle_a,
            size: (decoded.buffer.width, decoded.buffer.height),
            label,
        });
        self.pro.compare.active = true;
        self.pro.compare.split_ratio = 0.5;
        self.set_notice(self.tr().notice_compare_on);
        if self.viewport.folder_files.len() > 1 {
            self.step_folder(1, ctx);
        }
    }

    pub(crate) fn poll_slideshow_tick(&mut self, ctx: &mut UiContext) {
        if self.pro.slideshow.take_tick() {
            self.step_folder(1, ctx);
        }
    }

    pub(crate) fn channel_label(&self) -> &'static str {
        let s = self.tr();
        match self.pro.channel {
            ChannelMode::Rgba => s.channel_rgba,
            ChannelMode::Red => s.channel_r,
            ChannelMode::Green => s.channel_g,
            ChannelMode::Blue => s.channel_b,
            ChannelMode::Alpha => s.channel_a,
            ChannelMode::Luma => s.channel_luma,
        }
    }

    pub(crate) fn view_compare_overlay(&self, handle_b: ImageHandle, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let vp = self.viewport_rect(ctx);
        let xf = self.effective_transform();
        let slot_a = self.pro.compare.slot_a.as_ref().unwrap();
        let split_px = (vp.w * self.pro.compare.split_ratio).clamp(8.0, (vp.w - 8.0).max(8.0));
        let b_name = self
            .viewport
            .metadata
            .as_ref()
            .map(|m| m.file_name.as_str())
            .unwrap_or("B");

        box_el()
            .flex_1()
            .h_full()
            .clip()
            .bg(t.bg_primary)
            .child(
                image_el(handle_b, self.viewport.image_size.0, self.viewport.image_size.1)
                    .fill()
                    .zoom_pan(self.viewport.zoom, self.viewport.pan.0, self.viewport.pan.1)
                    .image_transform(xf),
            )
            .child(
                box_el()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(split_px)
                    .h(vp.h)
                    .clip()
                    .child(
                        box_el().w(vp.w).h(vp.h).child(
                            image_el(slot_a.handle, slot_a.size.0, slot_a.size.1)
                                .fill()
                                .zoom_pan(self.viewport.zoom, self.viewport.pan.0, self.viewport.pan.1)
                                .image_transform(xf),
                        ),
                    ),
            )
            .child(
                box_el()
                    .absolute()
                    .left((split_px - 6.0).max(0.0))
                    .top(0.0)
                    .w(12.0)
                    .h(vp.h)
                    .cursor(CursorKind::EwResize)
                    .on_drag(ACT_COMPARE_DRAG)
                    .items_center()
                    .justify_center()
                    .child(box_el().w(2.0).h_full().bg(t.primary_accent)),
            )
            .child(
                row()
                    .absolute()
                    .left(12.0)
                    .top(10.0)
                    .right(12.0)
                    .items_center()
                    .child(z_badge(&format!("A: {}", slot_a.label), t.bg_card, t.primary_accent))
                    .child(spacer())
                    .child(z_badge(&format!("B: {b_name}"), t.bg_card, t.text_primary))
                    .child(z_button_ghost(s.compare_exit, ACT_TOGGLE_COMPARE, t)),
            )
    }

    pub(crate) fn view_loupe_overlay(&self, handle: ImageHandle, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let vp = self.viewport_rect(ctx);
        let eff = self.viewport.transform.effective_size(self.viewport.image_size);
        let draw_rect = compute_image_rect(
            vp,
            eff,
            ImageFit::Contain,
            self.viewport.zoom,
            self.viewport.pan,
        );
        let (mx, my) = ctx.cursor_pos;
        let cx = ((mx - draw_rect.x) / draw_rect.w.max(1.0)).clamp(0.0, 1.0);
        let cy = ((my - draw_rect.y) / draw_rect.h.max(1.0)).clamp(0.0, 1.0);

        let lens_size = 168.0f32;
        let box_w = lens_size + 8.0;
        let box_h = lens_size + 28.0;
        let base_scale = (lens_size / eff.0.max(1) as f32).min(lens_size / eff.1.max(1) as f32);
        let loupe_zoom = (8.0 / base_scale.max(0.001)).clamp(1.0, 64.0);
        let pan_x = -(cx - 0.5) * (eff.0 as f32) * 8.0;
        let pan_y = -(cy - 0.5) * (eff.1 as f32) * 8.0;

        let mut xf = self.effective_transform();
        xf.nearest = true;
        xf.pixel_grid = true;

        let rel_x = mx - vp.x;
        let rel_y = my - vp.y;
        let left = if rel_x + 22.0 + box_w <= vp.w {
            rel_x + 22.0
        } else {
            (rel_x - box_w - 14.0).max(8.0)
        };
        let top = if rel_y + 22.0 + box_h <= vp.h {
            rel_y + 22.0
        } else {
            (rel_y - box_h - 14.0).max(8.0)
        };
        let caption = if let Some(p) = self.viewport.pixel_probe {
            format!("8x  ({},{}) #{:02X}{:02X}{:02X}", p.x, p.y, p.r, p.g, p.b)
        } else {
            "8x".to_string()
        };

        col()
            .absolute()
            .left(left)
            .top(top)
            .w(box_w)
            .h(box_h)
            .p(4.0)
            .gap(4.0)
            .rounded(8.0)
            .bg(t.bg_card)
            .border(1.5, t.primary_accent)
            .z_index(40)
            .child(
                box_el()
                    .w(lens_size)
                    .h(lens_size)
                    .clip()
                    .rounded(4.0)
                    .bg(t.bg_primary)
                    .child(
                        image_el(handle, self.viewport.image_size.0, self.viewport.image_size.1)
                            .fill()
                            .fit(ImageFit::ContainTight)
                            .zoom_pan(loupe_zoom, pan_x, pan_y)
                            .image_transform(xf),
                    )
                    .child(
                        box_el()
                            .absolute()
                            .left(lens_size * 0.5 - 6.0)
                            .top(lens_size * 0.5 - 6.0)
                            .w(12.0)
                            .h(12.0)
                            .border(1.0, t.primary_accent),
                    ),
            )
            .child(
                text(caption)
                    .font_size(10.0)
                    .mono()
                    .color(t.text_primary),
            )
    }
}
