use crate::{ZViewApp, ACT_TOGGLE_EXIF};
use zero_image::HistogramData;
use zero_ui::{
    box_el, col, row, spacer, text, z_button_ghost, z_divider_h, Color, Element, UiContext, ZTheme,
};

const SCOPE_BINS: usize = 64;

pub struct ExifDrawerState {
    pub open: bool,
}

impl Default for ExifDrawerState {
    fn default() -> Self {
        Self { open: true }
    }
}

impl ZViewApp {
    pub(super) fn view_exif_drawer(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let mut panel = col()
            .w((self.drawer_width - 6.0).max(200.0))
            .h_full()
            .p(16.0)
            .gap(10.0)
            .bg(t.bg_card)
            .border_left(1.0, t.border_default)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(
                        text(s.exif_header)
                            .font_size(11.0)
                            .bold()
                            .color(t.primary_accent),
                    )
                    .child(spacer())
                    .child(z_button_ghost(s.close, ACT_TOGGLE_EXIF, t)),
            )
            .child(z_divider_h(t));

        if let Some(ref hist) = self.viewport.histogram {
            panel = panel
                .child(view_rgb_histogram_scope(hist, t))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(
                            text(format!("{}: {:.1}", s.luma, hist.average_luminance))
                                .font_size(11.0)
                                .mono()
                                .color(t.text_secondary),
                        )
                        .child(
                            text(format!("{}: {:.1}%", s.shadow, hist.shadow_clip_percent))
                                .font_size(11.0)
                                .mono()
                                .color(t.text_secondary),
                        )
                        .child(
                            text(format!("{}: {:.1}%", s.highlight, hist.highlight_clip_percent))
                                .font_size(11.0)
                                .mono()
                                .color(t.text_secondary),
                        ),
                )
                .child(z_divider_h(t));
        }

        if let Some(ref m) = self.viewport.metadata {
            panel = panel
                .child(kv_row(s.file, &m.file_name, t))
                .child(kv_row(
                    s.resolution,
                    &format!("{} x {}", m.pixel_width, m.pixel_height),
                    t,
                ))
                .child(kv_row(s.aspect, &m.aspect_ratio, t))
                .child(kv_row(s.size, &m.file_size_formatted, t))
                .child(kv_row(s.decoder, &m.decode_engine_info, t))
                .child(kv_row(
                    s.latency,
                    &format!("{:.2} ms", m.decode_latency_ms),
                    t,
                ));
            if m.has_exif {
                panel = panel
                    .child(z_divider_h(t))
                    .child(kv_row(s.camera, &m.camera_model, t))
                    .child(kv_row(s.lens, &m.lens_model, t))
                    .child(kv_row(s.iso, &m.iso, t))
                    .child(kv_row(s.aperture, &m.f_number, t))
                    .child(kv_row(s.shutter, &m.exposure_time, t));
            }
        } else {
            panel = panel.child(text(s.exif_empty).font_size(12.0).color(t.text_muted));
        }

        panel
    }
}

fn kv_row(label: &str, value: &str, t: &ZTheme) -> Element {
    let display = if value.is_empty() { "-" } else { value };
    row()
        .w_full()
        .justify_between()
        .gap(8.0)
        .child(text(label).font_size(11.0).color(t.text_muted))
        .child(
            text(display)
                .font_size(11.0)
                .mono()
                .bold()
                .flex_1()
                .text_right()
                .truncate()
                .color(t.text_primary),
        )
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

fn view_rgb_histogram_scope(hist: &HistogramData, t: &ZTheme) -> Element {
    let mut luma = downsample_channel(&hist.luminance_bins);
    let mut red = downsample_channel(&hist.red_bins);
    let mut green = downsample_channel(&hist.green_bins);
    let mut blue = downsample_channel(&hist.blue_bins);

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
