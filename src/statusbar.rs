use crate::gpu_cache::LoadSource;
use crate::ZViewApp;
use zero_ui::{box_el, row, spacer, text, z_badge, Color, Element, UiContext};

impl ZViewApp {
    pub(super) fn view_statusbar(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let left = if let Some(ref loading) = self.viewport.loading_path {
            let name = loading
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image");
            format!("{} {name}...", s.loading_prefix)
        } else if let Some(m) = &self.viewport.metadata {
            match self.viewport.load_source {
                LoadSource::GpuCache => format!(
                    "{} x {} ({})  ·  {}  ·  gpu-cache {:.3} ms",
                    m.pixel_width,
                    m.pixel_height,
                    m.aspect_ratio,
                    m.file_size_formatted,
                    self.viewport.last_load_ms
                ),
                LoadSource::RamCache => format!(
                    "{} x {} ({})  ·  {}  ·  ram-cache {:.2} ms",
                    m.pixel_width,
                    m.pixel_height,
                    m.aspect_ratio,
                    m.file_size_formatted,
                    self.viewport.last_load_ms
                ),
                LoadSource::Decoded => format!(
                    "{} x {} ({})  ·  {}  ·  {:.2} ms",
                    m.pixel_width,
                    m.pixel_height,
                    m.aspect_ratio,
                    m.file_size_formatted,
                    m.decode_latency_ms
                ),
            }
        } else {
            s.ready_prompt.to_string()
        };

        let ram = self.viewport.pipeline.stats();
        let gpu = &self.viewport.gpu_cache;
        let cache_info = format!(
            "RAM: {}/{} ({:.1} MB)  ·  GPU: {}/{} ({:.1} MB)",
            ram.items,
            ram.capacity,
            ram.memory_bytes as f64 / (1024.0 * 1024.0),
            gpu.len(),
            gpu.capacity(),
            gpu.vram_bytes() as f64 / (1024.0 * 1024.0)
        );
        let telemetry = format!(
            "{}  ·  Nodes: {} (Culled: {})  ·  {:.0} FPS",
            cache_info, ctx.node_count, ctx.culled_count, ctx.fps
        );

        let mut bar = row()
            .w_full()
            .h(26.0)
            .px(12.0)
            .gap(10.0)
            .items_center()
            .bg(t.bg_card)
            .border(1.0, t.border_subtle)
            .child(text(left).font_size(11.0).mono().color(t.text_secondary));

        if let Some(msg) = self.active_notice() {
            bar = bar.child(z_badge(msg, t.selection_bg, t.primary_accent));
        }

        if let Some(p) = self.viewport.pixel_probe {
            let probe_text = if p.a == 255 {
                format!(
                    "({},{})  #{:02X}{:02X}{:02X}  RGB({},{},{})",
                    p.x, p.y, p.r, p.g, p.b, p.r, p.g, p.b
                )
            } else {
                format!(
                    "({},{})  #{:02X}{:02X}{:02X}  RGBA({},{},{},{})",
                    p.x, p.y, p.r, p.g, p.b, p.r, p.g, p.b, p.a
                )
            };
            bar = bar
                .child(
                    box_el()
                        .w(12.0)
                        .h(12.0)
                        .rounded(3.0)
                        .bg(Color::rgb_u8(p.r, p.g, p.b))
                        .border(1.0, t.border_default),
                )
                .child(text(probe_text).font_size(11.0).mono().color(t.text_primary));
        }

        bar.child(spacer())
            .child(text(telemetry).font_size(11.0).mono().color(t.text_muted))
            .child(z_badge("wgpu SDF", t.bg_input, t.primary_accent))
    }
}
