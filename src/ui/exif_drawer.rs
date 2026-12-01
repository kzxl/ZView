use super::widgets::RgbHistogramScope;
use crate::app::command::AppCommand;
use crate::app::ZViewApp;
use zero_ui::{
    col, row, spacer, text, z_button_ghost, z_divider_h, z_skeleton_rows, Element, UiContext,
    ZTheme,
};

pub fn view_exif_drawer(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let mut panel = col()
        .w((app.drawer_width - 6.0).max(200.0))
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
                .child(z_button_ghost(
                    s.close,
                    AppCommand::ToggleExif.to_id(),
                    t,
                )),
        )
        .child(z_divider_h(t));

    if let Some(hist) = app.viewport.histogram() {
        panel = panel
            .child_widget(RgbHistogramScope { hist }, t)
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
                        text(format!(
                            "{}: {:.1}%",
                            s.highlight, hist.highlight_clip_percent
                        ))
                        .font_size(11.0)
                        .mono()
                        .color(t.text_secondary),
                    ),
            )
            .child(z_divider_h(t));
    } else if app.viewport.ready().is_some() {
        panel = panel
            .child(text(s.computing_histogram).font_size(11.0).color(t.text_muted))
            .child(z_skeleton_rows(2, t))
            .child(z_divider_h(t));
    }

    if let Some(m) = app.viewport.metadata() {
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
