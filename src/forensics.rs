use crate::filmstrip::FILMSTRIP_HEIGHT;
use crate::ZViewApp;
use zero_image::compute_histogram_bgra;
use zero_ui::{compute_image_rect, ImageFit, ImageTransform, Rect, UiContext};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelProbe {
    pub x: u32,
    pub y: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ZViewApp {
    pub(super) fn viewport_rect(&self, ctx: &UiContext) -> Rect {
        let drawer_w = if self.exif.open || self.settings.open {
            self.drawer_width
        } else {
            0.0
        };
        let strip_h = if self.filmstrip.open {
            FILMSTRIP_HEIGHT
        } else {
            0.0
        };
        Rect::new(
            0.0,
            80.0,
            (ctx.window_size.0 - drawer_w).max(1.0),
            (ctx.window_size.1 - 106.0 - strip_h).max(1.0),
        )
    }

    pub(super) fn effective_transform(&self) -> ImageTransform {
        let mut t = self.viewport.transform;
        let grid_on = self
            .viewport
            .grid_override
            .unwrap_or(self.viewport.zoom >= 8.0);
        t.pixel_grid = grid_on;
        t.nearest = self.viewport.zoom >= 4.0 || grid_on;
        t.checkerboard = self.viewport.checkerboard;
        t.channel = self.pro.channel;
        t
    }

    pub(super) fn zoom_at_cursor(&mut self, factor: f32, mx: f32, my: f32, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        let vx = rect.x + rect.w * 0.5;
        let vy = rect.y + rect.h * 0.5;
        let old_zoom = self.viewport.zoom.max(0.05);
        let new_zoom = (old_zoom * factor).clamp(0.05, 32.0);
        let ratio = new_zoom / old_zoom;
        self.viewport.pan.0 = self.viewport.pan.0 * ratio + (mx - vx) * (1.0 - ratio);
        self.viewport.pan.1 = self.viewport.pan.1 * ratio + (my - vy) * (1.0 - ratio);
        self.viewport.zoom = new_zoom;
    }

    pub(super) fn zoom_actual_pixels(&mut self, ctx: &UiContext) {
        let rect = self.viewport_rect(ctx);
        let eff = self
            .viewport
            .transform
            .effective_size(self.viewport.image_size);
        let iw = eff.0.max(1) as f32;
        let ih = eff.1.max(1) as f32;
        let cw = (rect.w - 32.0).max(1.0);
        let ch = (rect.h - 32.0).max(1.0);
        let base_scale = (cw / iw).min(ch / ih);
        self.viewport.zoom = (1.0 / base_scale.max(0.001)).clamp(0.05, 32.0);
        self.viewport.pan = (0.0, 0.0);
    }

    pub(super) fn update_pixel_probe(&mut self, mx: f32, my: f32, ctx: &UiContext) {
        let Some(ref decoded) = self.viewport.current_decoded else {
            self.viewport.pixel_probe = None;
            return;
        };
        let vp = self.viewport_rect(ctx);
        if !vp.contains(mx, my) {
            self.viewport.pixel_probe = None;
            return;
        }

        let buf = &decoded.buffer;
        let eff_size = self
            .viewport
            .transform
            .effective_size((buf.width, buf.height));
        let draw_rect = compute_image_rect(
            vp,
            eff_size,
            ImageFit::Contain,
            self.viewport.zoom,
            self.viewport.pan,
        );
        if mx < draw_rect.x
            || my < draw_rect.y
            || mx >= draw_rect.x + draw_rect.w
            || my >= draw_rect.y + draw_rect.h
            || draw_rect.w <= 0.0
            || draw_rect.h <= 0.0
        {
            self.viewport.pixel_probe = None;
            return;
        }

        let mut cx = ((mx - draw_rect.x) / draw_rect.w).clamp(0.0, 0.999_999);
        let mut cy = ((my - draw_rect.y) / draw_rect.h).clamp(0.0, 0.999_999);
        if self.viewport.transform.flip_h {
            cx = 1.0 - cx;
        }
        if self.viewport.transform.flip_v {
            cy = 1.0 - cy;
        }
        let (u, v) = match self.viewport.transform.quarter_turns & 3 {
            1 => (cy, 1.0 - cx),
            2 => (1.0 - cx, 1.0 - cy),
            3 => (1.0 - cy, cx),
            _ => (cx, cy),
        };

        let px = ((u * buf.width as f32).floor() as u32).min(buf.width.saturating_sub(1));
        let py = ((v * buf.height as f32).floor() as u32).min(buf.height.saturating_sub(1));
        let offset = (py as usize) * (buf.stride as usize) + (px as usize) * 4;
        if offset + 3 >= buf.bgra_pixels.len() {
            self.viewport.pixel_probe = None;
            return;
        }

        self.viewport.pixel_probe = Some(PixelProbe {
            x: px,
            y: py,
            b: buf.bgra_pixels[offset],
            g: buf.bgra_pixels[offset + 1],
            r: buf.bgra_pixels[offset + 2],
            a: buf.bgra_pixels[offset + 3],
        });
    }

    pub(super) fn ensure_histogram_computed(&mut self) {
        if self.viewport.histogram.is_some() {
            return;
        }
        if let Some(ref decoded) = self.viewport.current_decoded {
            let buf = &decoded.buffer;
            self.viewport.histogram = Some(compute_histogram_bgra(
                &buf.bgra_pixels,
                buf.width,
                buf.height,
                buf.stride,
                500_000,
            ));
        }
    }
}
