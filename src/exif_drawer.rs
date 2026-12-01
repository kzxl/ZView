use crate::{ZViewApp, ACT_TOGGLE_EXIF};
use zero_ui::{col, row, spacer, text, z_button_ghost, z_divider_h, z_histogram_bars, Element, UiContext};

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
            .w(310.0)
            .h_full()
            .p(16.0)
            .gap(10.0)
            .bg(t.bg_card)
            .border(1.0, t.border_default)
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
                .child(z_histogram_bars(&hist.luminance_bins, 84.0, t))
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

fn kv_row(label: &str, value: &str, t: &zero_ui::ZTheme) -> Element {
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
                .color(t.text_primary),
        )
}
