use super::widgets::{CompareDividerGrip, LoupeReticle};
use crate::app::command::AppCommand;
use crate::app::state::{LoadedImage, ViewportContent};
use crate::app::ZViewApp;
use std::path::Path;
use zero_ui::{
    box_el, col, compute_image_rect, image_el, row, spacer, text, z_badge, z_button_ghost,
    z_error_state, z_progress_bar, z_skeleton_rows, CardStyle, CursorKind, Element, ImageFit,
    ImageHandle, StatusTone, UiContext, ZButton, ZCard, ZIcon, ZTheme,
};

pub fn view_viewport(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let compare_active = app.pro.compare.active && app.pro.compare.slot_a.is_some();
    let loading_pill = app
        .viewport
        .loading_overlay_info()
        .map(|(p, secs)| (p, secs, app.viewport.pending_preview.is_some()));

    if !compare_active {
        if let Some(ref preview) = app.viewport.pending_preview {
            let mut root = box_el()
                .flex_1()
                .h_full()
                .clip()
                .bg(t.bg_primary)
                .child(
                    image_el(preview.handle, preview.size.0, preview.size.1)
                        .fill()
                        .image_transform(app.effective_transform()),
                );
            if let Some((p, secs, is_prev)) = loading_pill {
                root = root.child(view_loading_pill(p, secs, is_prev, app, t));
            }
            return root;
        }
    }

    match &app.viewport.content {
        ViewportContent::Ready(ready) => {
            if compare_active {
                return view_compare_overlay(app, ready, ctx);
            }
            let show_loupe = app.pro.loupe_open && app.viewport.pixel_probe.is_some();
            let mut root = box_el()
                .flex_1()
                .h_full()
                .clip()
                .bg(t.bg_primary)
                .child(
                    image_el(ready.handle, ready.size.0, ready.size.1)
                        .fill()
                        .zoom_pan(app.viewport.zoom, app.viewport.pan.0, app.viewport.pan.1)
                        .image_transform(app.effective_transform()),
                )
                .when(show_loupe, |b| b.child(view_loupe_overlay(app, ready.handle, ctx)));
            if let Some((p, secs, is_prev)) = loading_pill {
                root = root.child(view_loading_pill(p, secs, is_prev, app, t));
            }
            root
        }
        ViewportContent::Loading { path } => {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image");
            let title = format!("{} {name}...", s.decoding_prefix);
            let elapsed_secs = app
                .viewport
                .pending_load_started
                .map(|st| st.elapsed().as_secs_f32())
                .unwrap_or(0.0);
            let ratio = ((elapsed_secs * 0.6) % 0.8) + 0.15;
            let card = ZCard::new(t)
                .style(CardStyle::elevated(t))
                .title(&title)
                .subtitle(s.decoding_sub)
                .child(
                    z_progress_bar(
                        &format!("{elapsed_secs:.1}s"),
                        ratio,
                        StatusTone::Info,
                        t,
                    ),
                )
                .child(z_skeleton_rows(2, t))
                .build()
                .w(380.0);
            box_el()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .child(card)
        }
        ViewportContent::Error { message } => box_el()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .child(
                z_error_state(
                    s.decode_error,
                    message,
                    Some((s.open_another, AppCommand::OpenFile.to_id())),
                    t,
                )
                .w(440.0),
            ),
        ViewportContent::Empty => {
            let empty_card = ZCard::new(t)
                .style(CardStyle::elevated(t))
                .title(s.empty_title)
                .subtitle(s.empty_subtitle)
                .footer(
                    row().w_full().justify_center().child(
                        ZButton::new(s.open_image, AppCommand::OpenFile.to_id(), t)
                            .icon_left(ZIcon::Folder)
                            .build(),
                    ),
                )
                .build()
                .w(460.0);
            box_el()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .child(empty_card)
        }
    }
}

fn view_loading_pill(
    path: &Path,
    elapsed_secs: f32,
    is_preview: bool,
    app: &ZViewApp,
    t: &ZTheme,
) -> Element {
    let s = app.tr();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
    let label = if is_preview {
        format!("{name} · {}", s.loading_full_res)
    } else {
        format!("{} {name}...", s.decoding_prefix)
    };
    let ratio = ((elapsed_secs * 0.55) % 0.85) + 0.12;
    row()
        .absolute()
        .top(14.0)
        .left(0.0)
        .right(0.0)
        .justify_center()
        .child(
            col()
                .w(320.0)
                .p(8.0)
                .gap(4.0)
                .rounded(t.radius_md)
                .bg(t.bg_card)
                .border(1.0, t.border_default)
                .child(z_progress_bar(
                    &format!("{label} ({elapsed_secs:.1}s)"),
                    ratio,
                    StatusTone::Info,
                    t,
                )),
        )
}

fn view_compare_overlay(app: &ZViewApp, ready: &LoadedImage, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let vp = app.viewport_rect(ctx);
    let xf = app.effective_transform();
    let Some(slot_a) = app.pro.compare.slot_a.as_ref() else {
        return box_el().flex_1().h_full().bg(t.bg_primary);
    };
    let split_px = (vp.w * app.pro.compare.split_ratio).clamp(8.0, (vp.w - 8.0).max(8.0));
    let b_name = ready.metadata.file_name.as_str();

    box_el()
        .flex_1()
        .h_full()
        .clip()
        .bg(t.bg_primary)
        .child(
            image_el(ready.handle, ready.size.0, ready.size.1)
                .fill()
                .zoom_pan(app.viewport.zoom, app.viewport.pan.0, app.viewport.pan.1)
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
                            .zoom_pan(app.viewport.zoom, app.viewport.pan.0, app.viewport.pan.1)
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
                .on_drag(AppCommand::CompareDrag.to_id())
                .items_center()
                .justify_center()
                .child(
                    box_el()
                        .absolute()
                        .left(11.0)
                        .top(0.0)
                        .w(2.0)
                        .h(vp.h)
                        .bg(t.primary_accent),
                )
                .child_widget(CompareDividerGrip, t),
        )
        .child(
            row()
                .absolute()
                .left(12.0)
                .top(10.0)
                .right(12.0)
                .items_center()
                .child(z_badge(
                    &format!("A: {}", slot_a.label),
                    t.bg_card,
                    t.primary_accent,
                ))
                .child(spacer())
                .child(z_badge(&format!("B: {b_name}"), t.bg_card, t.text_primary))
                .child(z_button_ghost(
                    s.compare_exit,
                    AppCommand::ToggleCompare.to_id(),
                    t,
                )),
        )
}

fn view_loupe_overlay(app: &ZViewApp, handle: ImageHandle, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let vp = app.viewport_rect(ctx);
    let img_size = app.viewport.image_size();
    let eff = app.viewport.transform.effective_size(img_size);
    let draw_rect = compute_image_rect(
        vp,
        eff,
        ImageFit::Contain,
        app.viewport.zoom,
        app.viewport.pan,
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

    let mut xf = app.effective_transform();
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
    let caption = if let Some(p) = app.viewport.pixel_probe {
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
                    image_el(handle, img_size.0, img_size.1)
                        .fill()
                        .rounded(6.0)
                        .fit(ImageFit::ContainTight)
                        .zoom_pan(loupe_zoom, pan_x, pan_y)
                        .image_transform(xf),
                )
                .child_widget(LoupeReticle { size: lens_size }, t),
        )
        .child(text(caption).font_size(10.0).mono().color(t.text_primary))
}
