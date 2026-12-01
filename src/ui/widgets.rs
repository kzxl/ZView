use zero_image::HistogramData;
use zero_ui::{box_el, z_canvas, Color, Element, ZTheme, ZWidget};

const SCOPE_BINS: usize = 64;

/// 64-bin GPU vector RGB + Luminance histogram scope rendered via `CustomPaint`.
pub struct RgbHistogramScope<'a> {
    pub hist: &'a HistogramData,
}

impl ZWidget for RgbHistogramScope<'_> {
    fn render(self, t: &ZTheme) -> Element {
        let mut luma = downsample_channel(&self.hist.luminance_bins);
        let mut red = downsample_channel(&self.hist.red_bins);
        let mut green = downsample_channel(&self.hist.green_bins);
        let mut blue = downsample_channel(&self.hist.blue_bins);

        let peak = luma
            .iter()
            .chain(red.iter())
            .chain(green.iter())
            .chain(blue.iter())
            .copied()
            .fold(1.0f32, f32::max);

        for arr in [&mut luma, &mut red, &mut green, &mut blue] {
            for v in arr.iter_mut() {
                *v = (*v / peak).clamp(0.0, 1.0);
            }
        }

        let grid_col = t.border_default.with_alpha(0.35);
        let luma_fill = t.text_primary.with_alpha(0.14);
        let luma_stroke = t.text_secondary.with_alpha(0.75);

        box_el()
            .w_full()
            .h(96.0)
            .rounded(t.radius_md)
            .bg(t.bg_input)
            .border(1.0, t.border_subtle)
            .clip()
            .custom_paint(move |p| {
                if p.rect.w <= 12.0 || p.rect.h <= 12.0 {
                    return;
                }
                let pad_x = 4.0;
                let pad_y = 6.0;
                let inner_w = (p.rect.w - pad_x * 2.0).max(1.0);
                let inner_h = (p.rect.h - pad_y * 2.0).max(1.0);
                let baseline = p.rect.h - pad_y;

                for frac in [0.25f32, 0.5, 0.75] {
                    let gx = pad_x + inner_w * frac;
                    p.line((gx, pad_y), (gx, baseline), 1.0, grid_col);
                }
                let mid_y = pad_y + inner_h * 0.5;
                p.line((pad_x, mid_y), (p.rect.w - pad_x, mid_y), 1.0, grid_col);

                let map_pts = |vals: &[f32; SCOPE_BINS]| -> Vec<(f32, f32)> {
                    vals.iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let x = pad_x + (i as f32 / (SCOPE_BINS - 1) as f32) * inner_w;
                            let y = baseline - v * inner_h;
                            (x, y)
                        })
                        .collect()
                };

                let luma_pts = map_pts(&luma);
                p.area_chart(&luma_pts, baseline, luma_fill, 1.2, luma_stroke);
                p.polyline(
                    &map_pts(&red),
                    1.35,
                    Color::hex(0xEF4444).with_alpha(0.85),
                    false,
                );
                p.polyline(
                    &map_pts(&green),
                    1.35,
                    Color::hex(0x22C55E).with_alpha(0.85),
                    false,
                );
                p.polyline(
                    &map_pts(&blue),
                    1.35,
                    Color::hex(0x3B82F6).with_alpha(0.90),
                    false,
                );
            })
    }
}

/// Circular SDF grip handle with left/right arrows for the A/B split-screen divider.
pub struct CompareDividerGrip;

impl ZWidget for CompareDividerGrip {
    fn render(self, t: &ZTheme) -> Element {
        let grip_bg = t.bg_card;
        let grip_accent = t.primary_accent;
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
        .hit_circle()
    }
}

/// SDF crosshair reticle + center ring overlay for the 8x pixel loupe.
pub struct LoupeReticle {
    pub size: f32,
}

impl ZWidget for LoupeReticle {
    fn render(self, t: &ZTheme) -> Element {
        let size = self.size;
        let reticle_line = t.primary_accent.with_alpha(0.6);
        let reticle_accent = t.primary_accent;
        box_el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .w(size)
            .h(size)
            .custom_paint(move |p| {
                let mid = size * 0.5;
                let gap = 8.0;
                p.line((4.0, mid), (mid - gap, mid), 1.0, reticle_line);
                p.line((mid + gap, mid), (size - 4.0, mid), 1.0, reticle_line);
                p.line((mid, 4.0), (mid, mid - gap), 1.0, reticle_line);
                p.line((mid, mid + gap), (mid, size - 4.0), 1.0, reticle_line);
                p.circle_stroke((mid, mid), 6.0, 1.4, reticle_accent);
            })
    }
}

fn downsample_channel(bins: &[i32; 256]) -> [f32; SCOPE_BINS] {
    let mut out = [0.0f32; SCOPE_BINS];
    for (i, slot) in out.iter_mut().enumerate() {
        let base = i * 4;
        let sum = bins[base] + bins[base + 1] + bins[base + 2] + bins[base + 3];
        *slot = sum.max(0) as f32;
    }
    out
}
