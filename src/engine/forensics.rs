use zero_image::PixelBuffer;
use zero_ui::{compute_image_rect, ChannelMode, ImageFit, ImageTransform, Rect};

pub const FILMSTRIP_HEIGHT: f32 = 104.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelProbe {
    pub x: u32,
    pub y: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub fn compute_viewport_rect(
    window_size: (f32, f32),
    drawer_open: bool,
    drawer_width: f32,
    filmstrip_open: bool,
) -> Rect {
    let drawer_w = if drawer_open { drawer_width } else { 0.0 };
    let strip_h = if filmstrip_open { FILMSTRIP_HEIGHT } else { 0.0 };
    Rect::new(
        0.0,
        80.0,
        (window_size.0 - drawer_w).max(1.0),
        (window_size.1 - 106.0 - strip_h).max(1.0),
    )
}

pub fn compute_effective_transform(
    base: ImageTransform,
    zoom: f32,
    grid_override: Option<bool>,
    checkerboard: bool,
    channel: ChannelMode,
) -> ImageTransform {
    let mut t = base;
    let grid_on = grid_override.unwrap_or(zoom >= 8.0);
    t.pixel_grid = grid_on;
    t.nearest = zoom >= 4.0 || grid_on;
    t.checkerboard = checkerboard;
    t.channel = channel;
    t
}

pub fn compute_zoom_at_cursor(
    rect: Rect,
    old_zoom: f32,
    old_pan: (f32, f32),
    factor: f32,
    mx: f32,
    my: f32,
) -> (f32, (f32, f32)) {
    let vx = rect.x + rect.w * 0.5;
    let vy = rect.y + rect.h * 0.5;
    let oz = old_zoom.max(0.05);
    let new_zoom = (oz * factor).clamp(0.05, 32.0);
    let ratio = new_zoom / oz;
    let pan_x = old_pan.0 * ratio + (mx - vx) * (1.0 - ratio);
    let pan_y = old_pan.1 * ratio + (my - vy) * (1.0 - ratio);
    (new_zoom, (pan_x, pan_y))
}

pub fn compute_actual_pixels_zoom(
    rect: Rect,
    base_transform: ImageTransform,
    image_size: (u32, u32),
) -> f32 {
    let eff = base_transform.effective_size(image_size);
    let iw = eff.0.max(1) as f32;
    let ih = eff.1.max(1) as f32;
    let cw = (rect.w - 32.0).max(1.0);
    let ch = (rect.h - 32.0).max(1.0);
    let base_scale = (cw / iw).min(ch / ih);
    (1.0 / base_scale.max(0.001)).clamp(0.05, 32.0)
}

pub fn sample_pixel_probe(
    buf: &PixelBuffer,
    transform: ImageTransform,
    vp: Rect,
    zoom: f32,
    pan: (f32, f32),
    mx: f32,
    my: f32,
) -> Option<PixelProbe> {
    if !vp.contains(mx, my) {
        return None;
    }
    let eff_size = transform.effective_size((buf.width, buf.height));
    let draw_rect = compute_image_rect(vp, eff_size, ImageFit::Contain, zoom, pan);
    if mx < draw_rect.x
        || my < draw_rect.y
        || mx >= draw_rect.x + draw_rect.w
        || my >= draw_rect.y + draw_rect.h
        || draw_rect.w <= 0.0
        || draw_rect.h <= 0.0
    {
        return None;
    }

    let mut cx = ((mx - draw_rect.x) / draw_rect.w).clamp(0.0, 0.999_999);
    let mut cy = ((my - draw_rect.y) / draw_rect.h).clamp(0.0, 0.999_999);
    if transform.flip_h {
        cx = 1.0 - cx;
    }
    if transform.flip_v {
        cy = 1.0 - cy;
    }
    let (u, v) = match transform.quarter_turns & 3 {
        1 => (cy, 1.0 - cx),
        2 => (1.0 - cx, 1.0 - cy),
        3 => (1.0 - cy, cx),
        _ => (cx, cy),
    };

    let px = ((u * buf.width as f32).floor() as u32).min(buf.width.saturating_sub(1));
    let py = ((v * buf.height as f32).floor() as u32).min(buf.height.saturating_sub(1));
    let offset = (py as usize) * (buf.stride as usize) + (px as usize) * 4;
    if offset + 3 >= buf.bgra_pixels.len() {
        return None;
    }

    Some(PixelProbe {
        x: px,
        y: py,
        b: buf.bgra_pixels[offset],
        g: buf.bgra_pixels[offset + 1],
        r: buf.bgra_pixels[offset + 2],
        a: buf.bgra_pixels[offset + 3],
    })
}
