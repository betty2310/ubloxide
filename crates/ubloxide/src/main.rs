//! Viewer for u-blox ZED-F9P and ZED-F9K receivers.
//!
//! `docs/ARCHITECTURE.md` says how the parts fit and which file belongs to
//! which feature.

// A release build on Windows opens no console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod harness;
mod panels;
mod settings;
mod theme;
mod widgets;

use std::time::Instant;

use gpui_kit::component::TitleBar;
use gpui_kit::*;

actions!(ubloxide, [Quit]);

fn main() {
    // The first statement, so that the startup time includes all of the app.
    let process_start = Instant::now();
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(settings::Settings::load(), cx);
            app::bind_keys(cx);
            bind_quit(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // The app draws its own title bar, as Zed does.
                    titlebar: Some(TitlebarOptions {
                        title: Some("ubloxide".into()),
                        ..TitleBar::title_bar_options()
                    }),
                    // Linux desktops match the window to ubloxide.desktop
                    // and its icon by this ID.
                    app_id: Some("ubloxide".into()),
                    ..TitleBar::window_options()
                },
                cx,
                move |window, cx| {
                    cx.new(|cx| app::Workspace::new(options, process_start, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}

/// Cmd-Q on macOS and Ctrl-Q on Linux quit the app. macOS also gets the
/// app menu with Quit, as every Mac app has. Windows closes the window with
/// Alt-F4, and closing the window quits the app.
fn bind_quit(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        cx.set_menus([Menu::new("ubloxide").items([MenuItem::action("Quit ubloxide", Quit)])]);
    } else if cfg!(target_os = "linux") {
        cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
    }
}
