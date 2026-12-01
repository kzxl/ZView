use super::command::AppCommand;
use super::state::RightDrawer;
use super::ZViewApp;
use zero_ui::{KeyCode, KeyModifiers, UiContext};

pub fn map_key_to_command(
    key: KeyCode,
    mods: KeyModifiers,
    app: &ZViewApp,
    ctx: &UiContext,
) -> Option<AppCommand> {
    match key {
        KeyCode::ArrowRight | KeyCode::Space => Some(AppCommand::NextImage),
        KeyCode::ArrowLeft | KeyCode::Backspace => Some(AppCommand::PrevImage),
        KeyCode::KeyC if mods.ctrl && mods.shift => Some(AppCommand::CopyPath),
        KeyCode::KeyC if mods.ctrl => Some(AppCommand::CopyImage),
        KeyCode::KeyC => Some(AppCommand::CycleChannel),
        KeyCode::KeyV if mods.ctrl => Some(AppCommand::PasteImage),
        KeyCode::Delete => Some(AppCommand::DeleteFile),
        KeyCode::KeyP => Some(AppCommand::AnimPlayPause),
        KeyCode::Period => Some(AppCommand::AnimNextFrame),
        KeyCode::Comma => Some(AppCommand::AnimPrevFrame),
        KeyCode::KeyZ => Some(AppCommand::ToggleLoupe),
        KeyCode::KeyX => Some(AppCommand::ToggleCompare),
        KeyCode::BracketLeft => Some(AppCommand::CompareStepLeft),
        KeyCode::BracketRight => Some(AppCommand::CompareStepRight),
        KeyCode::F5 => Some(AppCommand::ToggleSlideshow),
        KeyCode::F2 => Some(AppCommand::OpenRename),
        KeyCode::KeyF if mods.ctrl => Some(AppCommand::FocusFilter),
        KeyCode::Slash => Some(AppCommand::FocusFilter),
        KeyCode::KeyF | KeyCode::Digit0 => Some(AppCommand::ZoomFit),
        KeyCode::Digit1 => Some(AppCommand::ZoomActual),
        KeyCode::KeyA => Some(AppCommand::ToggleCheckerboard),
        KeyCode::KeyB => Some(AppCommand::ToggleFilmstrip),
        KeyCode::KeyI => Some(AppCommand::ToggleExif),
        KeyCode::KeyS => Some(AppCommand::ToggleSettings),
        KeyCode::KeyT => Some(AppCommand::ToggleTheme),
        KeyCode::KeyR => Some(AppCommand::RotateCw),
        KeyCode::KeyL => Some(AppCommand::RotateCcw),
        KeyCode::KeyH => Some(AppCommand::FlipH),
        KeyCode::KeyV => Some(AppCommand::FlipV),
        KeyCode::KeyG => Some(AppCommand::ToggleGrid),
        KeyCode::F11 => Some(AppCommand::ToggleFullscreen),
        KeyCode::Equal => Some(AppCommand::ZoomIn),
        KeyCode::Minus => Some(AppCommand::ZoomOut),
        KeyCode::Escape => map_escape(app, ctx),
        _ => None,
    }
}

fn map_escape(app: &ZViewApp, ctx: &UiContext) -> Option<AppCommand> {
    if !app.overlay.is_none() {
        return Some(AppCommand::CloseOverlay);
    }
    if app.pro.slideshow.is_active() {
        return Some(AppCommand::ToggleSlideshow);
    }
    if app.pro.compare.active {
        return Some(AppCommand::ToggleCompare);
    }
    if ctx.fullscreen {
        return Some(AppCommand::ToggleFullscreen);
    }
    if app.right_drawer != RightDrawer::None {
        return match app.right_drawer {
            RightDrawer::Exif => Some(AppCommand::ToggleExif),
            RightDrawer::Settings => Some(AppCommand::ToggleSettings),
            RightDrawer::None => None,
        };
    }
    if app.filmstrip.open {
        return Some(AppCommand::ToggleFilmstrip);
    }
    None
}
