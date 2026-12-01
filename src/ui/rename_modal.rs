use crate::app::command::AppCommand;
use crate::app::state::{RenameModalState, RenameMode};
use crate::app::ZViewApp;
use crate::engine::rename_ops::build_single_target;
use zero_ui::{
    col, row, text, z_button_ghost, z_button_primary, z_modal, z_tabs, z_text_input_state, Element,
    UiContext,
};

pub fn view_rename_modal(
    app: &ZViewApp,
    rename: &RenameModalState,
    ctx: &UiContext,
) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let active_tab = match rename.mode {
        RenameMode::Single => 0,
        RenameMode::Batch => 1,
    };
    let placeholder = match rename.mode {
        RenameMode::Single => s.rename_single_ph,
        RenameMode::Batch => s.rename_batch_ph,
    };
    let preview = match rename.mode {
        RenameMode::Single => app
            .viewport
            .current_path()
            .and_then(|p| build_single_target(p, &rename.input.value).ok())
            .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
            .unwrap_or_else(|| "-".to_string()),
        RenameMode::Batch => {
            let n = app.filmstrip.filtered_indices.len();
            let pfx = rename.input.value.trim();
            if pfx.is_empty() {
                "-".to_string()
            } else {
                format!("{pfx}001.. ({n})")
            }
        }
    };

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(z_tabs(
            &[
                (
                    s.rename_tab_single,
                    AppCommand::SetRenameMode(RenameMode::Single).to_id(),
                ),
                (
                    s.rename_tab_batch,
                    AppCommand::SetRenameMode(RenameMode::Batch).to_id(),
                ),
            ],
            active_tab,
            t,
        ))
        .child(
            z_text_input_state(
                &rename.input,
                placeholder,
                AppCommand::FocusRenameInput.to_id(),
                t,
            )
            .w_full(),
        )
        .child(
            text(format!("{} {preview}", s.rename_preview_prefix))
                .font_size(11.5)
                .mono()
                .color(t.text_secondary),
        );

    if let Some(ref err) = rename.error {
        body = body.child(text(err.clone()).font_size(11.5).color(t.danger));
    }

    let footer = row()
        .gap(8.0)
        .child(z_button_ghost(
            s.rename_cancel,
            AppCommand::CloseRename.to_id(),
            t,
        ))
        .child(z_button_primary(
            s.rename_apply,
            AppCommand::RenameApply.to_id(),
            t,
        ));

    z_modal(
        s.rename_title,
        body,
        footer,
        AppCommand::CloseRename.to_id(),
        t,
    )
    .portal()
}
