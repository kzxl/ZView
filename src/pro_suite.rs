use crate::ZViewApp;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zero_ui::{
    box_el, col, compute_image_rect, image_el, row, spacer, text, z_badge, z_button_ghost,
    z_canvas, ChannelMode, Color, CursorKind, Element, ImageFit, ImageHandle, StatusTone,
    UiContext,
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

pub struct SlideshowTimer {
    active: bool,
    interval_secs: u32,
    next_tick_at: Option<Instant>,
}

impl Default for SlideshowTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl SlideshowTimer {
    pub fn new() -> Self {
        Self {
            active: false,
            interval_secs: 3,
            next_tick_at: None,
        }
    }

    pub fn set_active(&mut self, active: bool, interval_secs: u32, ctx: &mut UiContext) {
        self.active = active;
        self.interval_secs = interval_secs.clamp(1, 60);
        if active {
            let delay = Duration::from_secs(self.interval_secs as u64);
            self.next_tick_at = Some(Instant::now() + delay);
            ctx.request_redraw_after(delay);
        } else {
            self.next_tick_at = None;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn poll_due(&mut self, ctx: &mut UiContext) -> bool {
        if !self.active {
            return false;
        }
        let delay = Duration::from_secs(self.interval_secs.clamp(1, 60) as u64);
        let now = Instant::now();
        match self.next_tick_at {
            Some(target) if now >= target => {
                self.next_tick_at = Some(now + delay);
                ctx.request_redraw_after(delay);
                true
            }
            Some(target) => {
                ctx.request_redraw_after(target.saturating_duration_since(now));
                false
            }
            None => {
                self.next_tick_at = Some(now + delay);
                ctx.request_redraw_after(delay);
                false
            }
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
                self.pro
                    .slideshow
                    .set_active(next, self.pro.slideshow_secs, ctx);
                let msg = if next {
                    self.tr().notice_slide_on
                } else {
                    self.tr().notice_slide_off
                };
                self.set_notice_tone(msg, StatusTone::Info, ctx);
            }
            ACT_SET_SLIDE_2S => self.set_slideshow_secs(2, ctx),
            ACT_SET_SLIDE_3S => self.set_slideshow_secs(3, ctx),
            ACT_SET_SLIDE_5S => self.set_slideshow_secs(5, ctx),
            ACT_SET_SLIDE_10S => self.set_slideshow_secs(10, ctx),
            _ => return false,
        }
        true
    }

    fn set_slideshow_secs(&mut self, secs: u32, ctx: &mut UiContext) {
        self.pro.slideshow_secs = secs;
        let active = self.pro.slideshow.is_active();
        self.pro.slideshow.set_active(active, secs, ctx);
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
            self.set_notice_tone(self.tr().notice_compare_off, StatusTone::Info, ctx);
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
        self.set_notice_tone(self.tr().notice_compare_on, StatusTone::Info, ctx);
        if self.viewport.folder_files.len() > 1 {
            self.step_folder(1, ctx);
        }
    }

    pub(crate) fn poll_slideshow_tick(&mut self, ctx: &mut UiContext) {
        if self.pro.slideshow.poll_due(ctx) {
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
        let Some(slot_a) = self.pro.compare.slot_a.as_ref() else {
            return box_el().flex_1().h_full().bg(t.bg_primary);
        };
        let split_px = (vp.w * self.pro.compare.split_ratio).clamp(8.0, (vp.w - 8.0).max(8.0));
        let b_name = self
            .viewport
            .metadata
            .as_ref()
            .map(|m| m.file_name.as_str())
            .unwrap_or("B");

        let grip_bg = t.bg_card;
        let grip_accent = t.primary_accent;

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
                    .left((split_px - 12.0).max(0.0))
                    .top(0.0)
                    .w(24.0)
                    .h(vp.h)
                    .cursor(CursorKind::EwResize)
                    .on_drag(ACT_COMPARE_DRAG)
                    .items_center()
                    .justify_center()
                    .child(
                        box_el()
                            .absolute()
                            .left(11.0)
                            .top(0.0)
                            .w(2.0)
                            .h(vp.h)
                            .bg(grip_accent),
                    )
                    .child(
                        z_canvas(move |p| {
                            p.circle((12.0, 12.0), 10.0, grip_bg, 1.5, grip_accent);
                            p.triangle(
                                (9.5, 8.5),
                                (6.0, 12.0),
                                (9.5, 15.5),
                                grip_accent,
                                0.0,
                                Color::TRANSPARENT,
                            );
                            p.triangle(
                                (14.5, 8.5),
                                (18.0, 12.0),
                                (14.5, 15.5),
                                grip_accent,
                                0.0,
                                Color::TRANSPARENT,
                            );
                        })
                        .w(24.0)
                        .h(24.0)
                        .hit_circle(),
                    ),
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

        let reticle_line = t.primary_accent.with_alpha(0.6);
        let reticle_accent = t.primary_accent;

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
            .elevation_overlay(t.is_dark)
            .z_index(40)
            .child(
                box_el()
                    .w(lens_size)
                    .h(lens_size)
                    .clip()
                    .rounded(6.0)
                    .bg(t.bg_primary)
                    .child(
                        image_el(handle, self.viewport.image_size.0, self.viewport.image_size.1)
                            .fill()
                            .rounded(6.0)
                            .fit(ImageFit::ContainTight)
                            .zoom_pan(loupe_zoom, pan_x, pan_y)
                            .image_transform(xf),
                    )
                    .child(
                        box_el()
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .w(lens_size)
                            .h(lens_size)
                            .custom_paint(move |p| {
                                let mid = lens_size * 0.5;
                                let gap = 8.0;
                                p.line((4.0, mid), (mid - gap, mid), 1.0, reticle_line);
                                p.line((mid + gap, mid), (lens_size - 4.0, mid), 1.0, reticle_line);
                                p.line((mid, 4.0), (mid, mid - gap), 1.0, reticle_line);
                                p.line((mid, mid + gap), (mid, lens_size - 4.0), 1.0, reticle_line);
                                p.circle_stroke((mid, mid), 6.0, 1.4, reticle_accent);
                            }),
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
