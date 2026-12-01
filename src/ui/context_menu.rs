use crate::app::command::AppCommand;
use crate::app::state::{ContextMenuState, RightDrawer};
use crate::app::ZViewApp;
use zero_ui::{z_context_menu, ActionId, ChannelMode, Element, MenuItem, UiContext};

struct OwnedMenuEntry {
    label: String,
    shortcut: Option<&'static str>,
    action: ActionId,
    danger: bool,
}

fn entry(
    label: &str,
    shortcut: &'static str,
    active: bool,
    cmd: AppCommand,
    danger: bool,
) -> Option<OwnedMenuEntry> {
    let prefix = if active { "✓ " } else { "  " };
    Some(OwnedMenuEntry {
        label: format!("{prefix}{label}"),
        shortcut: if shortcut.is_empty() {
            None
        } else {
            Some(shortcut)
        },
        action: cmd.to_id(),
        danger,
    })
}

pub fn view_context_menu(
    app: &ZViewApp,
    menu_state: &ContextMenuState,
    ctx: &UiContext,
) -> Element {
    let t = &ctx.theme;
    let s = app.tr();
    let has_image = app.viewport.current_path().is_some();
    let has_decoded = app.viewport.current_decoded().is_some();
    let grid_on = app.effective_transform().pixel_grid;

    let mut entries: Vec<Option<OwnedMenuEntry>> = vec![
        entry(s.ctx_open, "Ctrl+O", false, AppCommand::OpenFile, false),
        entry(
            s.ctx_paste_image,
            "Ctrl+V",
            false,
            AppCommand::PasteImage,
            false,
        ),
    ];

    if has_decoded {
        entries.push(entry(
            s.ctx_copy_image,
            "Ctrl+C",
            false,
            AppCommand::CopyImage,
            false,
        ));
    }
    if has_image {
        entries.push(entry(
            s.ctx_rename,
            "F2",
            false,
            AppCommand::OpenRename,
            false,
        ));
        entries.push(entry(
            s.ctx_reveal,
            "",
            false,
            AppCommand::RevealExplorer,
            false,
        ));
        entries.push(entry(
            s.ctx_copy_path,
            "Ctrl+Shift+C",
            false,
            AppCommand::CopyPath,
            false,
        ));
        entries.push(entry(
            s.ctx_delete_file,
            "Del",
            false,
            AppCommand::DeleteFile,
            true,
        ));
    }

    if let Some((_, _, playing)) = app.viewport.animation.frame_info() {
        let anim_label = if playing {
            s.ctx_anim_pause
        } else {
            s.ctx_anim_play
        };
        entries.push(entry(
            anim_label,
            "P",
            playing,
            AppCommand::AnimPlayPause,
            false,
        ));
    }

    let shell_label = if menu_state.shell_registered {
        s.ctx_shell_unreg
    } else {
        s.ctx_shell_reg
    };

    entries.extend([
        None,
        entry(s.ctx_fit, "F", false, AppCommand::ZoomFit, false),
        entry(s.ctx_actual, "1", false, AppCommand::ZoomActual, false),
        entry(s.ctx_rot_cw, "R", false, AppCommand::RotateCw, false),
        entry(s.ctx_rot_ccw, "L", false, AppCommand::RotateCcw, false),
        entry(s.ctx_flip_h, "H", false, AppCommand::FlipH, false),
        entry(s.ctx_flip_v, "V", false, AppCommand::FlipV, false),
        None,
        entry(
            s.ctx_channel,
            "C",
            app.pro.channel != ChannelMode::Rgba,
            AppCommand::CycleChannel,
            false,
        ),
        entry(
            s.ctx_loupe,
            "Z",
            app.pro.loupe_open,
            AppCommand::ToggleLoupe,
            false,
        ),
        entry(
            s.ctx_compare,
            "X",
            app.pro.compare.active,
            AppCommand::ToggleCompare,
            false,
        ),
        entry(
            s.ctx_slideshow,
            "F5",
            app.pro.slideshow.is_active(),
            AppCommand::ToggleSlideshow,
            false,
        ),
        entry(s.ctx_grid, "G", grid_on, AppCommand::ToggleGrid, false),
        entry(
            s.ctx_checkerboard,
            "A",
            app.viewport.checkerboard,
            AppCommand::ToggleCheckerboard,
            false,
        ),
        entry(
            s.ctx_filmstrip,
            "B",
            app.filmstrip.open,
            AppCommand::ToggleFilmstrip,
            false,
        ),
        entry(
            s.ctx_exif,
            "I",
            app.right_drawer == RightDrawer::Exif,
            AppCommand::ToggleExif,
            false,
        ),
        entry(
            s.ctx_settings,
            "S",
            app.right_drawer == RightDrawer::Settings,
            AppCommand::ToggleSettings,
            false,
        ),
        entry(
            s.ctx_fullscreen,
            "F11",
            ctx.fullscreen,
            AppCommand::ToggleFullscreen,
            false,
        ),
        None,
        entry(
            shell_label,
            "",
            menu_state.shell_registered,
            AppCommand::ToggleShellMenu,
            false,
        ),
    ]);

    let items: Vec<Option<MenuItem<'_>>> = entries
        .iter()
        .map(|opt| {
            opt.as_ref().map(|e| MenuItem {
                label: e.label.as_str(),
                shortcut: e.shortcut,
                action: e.action,
                danger: e.danger,
                disabled: false,
            })
        })
        .collect();

    z_context_menu(
        &items,
        menu_state.x,
        menu_state.y,
        ctx.window_size,
        AppCommand::CloseOverlay.to_id(),
        t,
    )
    .portal()
}
