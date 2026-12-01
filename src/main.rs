#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented
    )
)]

mod app;
mod engine;
mod platform;
mod ui;

#[cfg(test)]
mod tests;

use app::ZViewApp;
use platform::config::AppConfig;
use platform::shell_menu;
use std::path::PathBuf;
use zero_ui::{run, run_headless_smoke_test, UiContext, ZTheme};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = shell_menu::handle_cli_flags(&args) {
        if code != 0 {
            std::process::exit(code);
        }
        return;
    }

    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    let path_arg = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);

    if smoke_test {
        let mut app = ZViewApp::new(path_arg.clone());
        let mut ctx = UiContext::new(ZTheme::obsidian_dark());
        if let Some(ref p) = path_arg {
            app.open_path(p, &mut ctx);
            app.wait_for_pending_work(&mut ctx);
        }
        app.right_drawer = app::state::RightDrawer::Exif;
        app.ensure_histogram_computed();
        let (nodes, quads, texts, imgs) = run_headless_smoke_test(&app, &ctx, 1280.0, 800.0);
        println!(
            "zview smoke-test OK: nodes={nodes}, quads={quads}, texts={texts}, images={imgs}, loaded={}",
            app.viewport.image_handle().is_some()
        );
        if !(nodes > 10 && quads > 3 && texts > 3) {
            eprintln!("zview smoke-test failed threshold check");
            std::process::exit(1);
        }
        return;
    }

    let cfg = AppConfig::load_from_disk();
    let app = ZViewApp::from_config(path_arg, &cfg, true);
    if let Err(e) = run("ZView — ZeroUI Rust GPU", 1280, 800, app) {
        eprintln!("Failed to launch zview: {e}");
        std::process::exit(1);
    }
}
