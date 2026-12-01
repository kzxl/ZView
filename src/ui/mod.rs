mod context_menu;
mod exif_drawer;
mod filmstrip;
mod rename_modal;
mod settings_drawer;
mod statusbar;
mod titlebar;
mod toolbar;
mod viewport;
pub mod widgets;

use crate::app::command::AppCommand;
use crate::app::state::{ActiveOverlay, RightDrawer};
use crate::app::ZViewApp;
use zero_ui::{col, row, z_splitter_v, z_toast, Element, UiContext};

pub fn view_app(app: &ZViewApp, ctx: &UiContext) -> Element {
    let t = &ctx.theme;
    let mut root = col()
        .fill()
        .bg(t.bg_primary)
        .child(titlebar::view_titlebar(app, ctx))
        .child(toolbar::view_toolbar(app, ctx))
        .child(
            row()
                .flex_1()
                .w_full()
                .child(viewport::view_viewport(app, ctx))
                .when(app.right_drawer.is_open(), |r| {
                    r.child(z_splitter_v(AppCommand::DrawerSplit.to_id(), t))
                })
                .when(app.right_drawer == RightDrawer::Exif, |r| {
                    r.child(exif_drawer::view_exif_drawer(app, ctx))
                })
                .when(app.right_drawer == RightDrawer::Settings, |r| {
                    r.child(settings_drawer::view_settings_drawer(app, ctx))
                }),
        )
        .when(app.filmstrip.open, |c| {
            c.child(filmstrip::view_filmstrip(app, ctx))
        })
        .child(statusbar::view_statusbar(app, ctx));

    match &app.overlay {
        ActiveOverlay::None => {}
        ActiveOverlay::ContextMenu(menu_st) => {
            root = root.child(context_menu::view_context_menu(app, menu_st, ctx));
        }
        ActiveOverlay::Rename(rename_st) => {
            root = root.child(rename_modal::view_rename_modal(app, rename_st, ctx));
        }
    }

    if let Some((msg, tone)) = app.active_notice_with_tone() {
        root = root.child(
            z_toast("ZView", msg, tone, Some(AppCommand::DismissNotice.to_id()), t)
                .absolute()
                .right(14.0)
                .bottom(38.0)
                .portal(),
        );
    }

    root
}
