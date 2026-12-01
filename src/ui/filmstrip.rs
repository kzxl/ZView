use crate::app::command::AppCommand;
use crate::app::state::ThumbFitMode;
use crate::app::ZViewApp;
use crate::engine::forensics::FILMSTRIP_HEIGHT;
use zero_image::{SortBy, SortDirection};
use zero_ui::{
    box_el, col, image_el, row, spacer, text, z_badge, z_button_ghost, z_icon,
    z_text_input_styled, CursorKind, Element, ImageFit, InputStyle, UiContext, ZIcon,
};

pub fn view_filmstrip(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let total_files = app.viewport.folder_files.len();
    let s = app.tr();
    let matched = app.filmstrip.filtered_indices.len();
    let count_badge = if app.filmstrip.filter_input.value.trim().is_empty() {
        format!("{total_files} {}", s.images_suffix)
    } else {
        format!("{matched}/{total_files} {}", s.matched_suffix)
    };
    let sort_label = match app.filmstrip.sort_by {
        SortBy::Name => s.sort_name,
        SortBy::DateModified => s.sort_date,
        SortBy::FileSize => s.sort_size,
        SortBy::Extension => s.sort_ext,
    };
    let dir_label = match app.filmstrip.sort_dir {
        SortDirection::Ascending => s.sort_asc,
        SortDirection::Descending => s.sort_desc,
    };

    let clear_btn = if !app.filmstrip.filter_input.value.is_empty() {
        Some(
            box_el()
                .w(18.0)
                .h(18.0)
                .rounded(4.0)
                .items_center()
                .justify_center()
                .hover_bg(t.bg_hover)
                .cursor(CursorKind::Pointer)
                .on_click(AppCommand::ClearFilter.to_id())
                .child(z_icon(ZIcon::Close, 10.0, t.text_muted)),
        )
    } else {
        None
    };

    let header = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .child(
            z_text_input_styled(
                &app.filmstrip.filter_input,
                s.filter_placeholder,
                AppCommand::FocusFilter.to_id(),
                Some(z_icon(ZIcon::Search, 12.0, t.text_muted)),
                clear_btn,
                &InputStyle::standard(t),
                t,
            )
            .w(220.0),
        )
        .child(z_badge(&count_badge, t.bg_input, t.text_primary))
        .child(z_button_ghost(
            app.filmstrip.thumb_fit.localized_label(s),
            AppCommand::CycleThumbFit.to_id(),
            t,
        ))
        .child(z_button_ghost(sort_label, AppCommand::CycleSort.to_id(), t))
        .child(z_button_ghost(dir_label, AppCommand::ToggleSortDir.to_id(), t))
        .child(spacer())
        .child(z_button_ghost(
            "<",
            AppCommand::FilmstripPagePrev.to_id(),
            t,
        ))
        .child(z_button_ghost(
            ">",
            AppCommand::FilmstripPageNext.to_id(),
            t,
        ))
        .child(z_button_ghost(
            s.close,
            AppCommand::ToggleFilmstrip.to_id(),
            t,
        ));

    col()
        .w_full()
        .h(FILMSTRIP_HEIGHT)
        .bg(t.bg_card)
        .border_top(1.0, t.border_subtle)
        .child(header)
        .child(view_filmstrip_rail(app, ctx))
}

fn view_filmstrip_rail(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    if app.viewport.folder_files.is_empty() {
        return row()
            .w_full()
            .h(72.0)
            .px(12.0)
            .items_center()
            .justify_center()
            .child(text(s.filmstrip_empty).font_size(12.0).color(t.text_muted));
    }

    if app.filmstrip.filtered_indices.is_empty() {
        let query = app.filmstrip.filter_input.value.trim();
        return row()
            .w_full()
            .h(72.0)
            .px(12.0)
            .gap(10.0)
            .items_center()
            .justify_center()
            .child(
                text(format!("{} \"{query}\"", s.no_matches_prefix))
                    .font_size(12.0)
                    .color(t.text_secondary),
            )
            .child(z_button_ghost(
                s.clear_filter,
                AppCommand::ClearFilter.to_id(),
                t,
            ));
    }

    let total = app.filmstrip.filtered_indices.len();
    let visible = app.visible_tile_count(ctx);
    let start = app.filmstrip.scroll_offset.min(total.saturating_sub(1));
    let end = (start + visible).min(total);

    let mut strip = row().w_full().h(72.0).px(10.0).gap(8.0).items_center();
    for pos in start..end {
        let folder_idx = app.filmstrip.filtered_indices[pos];
        let path = &app.viewport.folder_files[folder_idx];
        let is_active = folder_idx == app.viewport.folder_index;
        let raw_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image");

        let thumb = app.filmstrip.thumbs.peek_handle(path);
        let preview_w = match app.filmstrip.thumb_fit {
            ThumbFitMode::Fill | ThumbFitMode::Fit => 72.0,
            ThumbFitMode::Strip => match thumb {
                Some((_, (tw, th))) if th > 0 => {
                    (44.0 * (tw as f32 / th as f32)).clamp(36.0, 128.0)
                }
                _ => 72.0,
            },
        };
        let tile_w = preview_w + 8.0;
        let fit_mode = match app.filmstrip.thumb_fit {
            ThumbFitMode::Fill => ImageFit::Cover,
            ThumbFitMode::Fit | ThumbFitMode::Strip => ImageFit::ContainTight,
        };

        let preview = if let Some((handle, (tw, th))) = thumb {
            box_el()
                .w(preview_w)
                .h(44.0)
                .clip()
                .rounded(4.0)
                .bg(t.bg_primary)
                .child(image_el(handle, tw, th).fill().rounded(4.0).fit(fit_mode))
        } else {
            box_el()
                .w(preview_w)
                .h(44.0)
                .rounded(4.0)
                .bg(t.bg_input)
                .border(1.0, t.border_subtle)
        };

        let tile_bg = if is_active { t.bg_input } else { t.bg_card };
        let (bw, bc) = if is_active {
            (2.0, t.primary_accent)
        } else {
            (1.0, t.border_subtle)
        };

        let tile = col()
            .w(tile_w)
            .h(66.0)
            .p(3.0)
            .gap(2.0)
            .rounded(6.0)
            .bg(tile_bg)
            .border(bw, bc)
            .hover_border(t.primary_accent)
            .items_center()
            .on_click(AppCommand::OpenFilmstripSlot(pos).to_id())
            .child(preview)
            .child(
                text(raw_name)
                    .w_full()
                    .font_size(10.0)
                    .mono()
                    .text_center()
                    .truncate()
                    .color(if is_active {
                        t.primary_accent
                    } else {
                        t.text_secondary
                    }),
            );
        strip = strip.child(tile);
    }
    strip
}
